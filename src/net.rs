use crate::{
    audio,
    capture::Display,
    codec::{self, Codec, Format, Kind, Media},
    control::Grant,
    session::*,
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use bytes::Bytes;
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, TransportAddr,
    endpoint::{Connection, ConnectionError, QuicTransportConfig, RecvStream, SendStream, presets},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    sync::{Arc, atomic::Ordering::*},
    time::{Duration, Instant},
};
use tokio::{
    sync::{Semaphore, broadcast, mpsc, watch},
    time::timeout,
};
const ALPN: &[u8] = b"telei/studio/1";
const VIDEO_LIMIT: usize = 6 * 1024 * 1024;
/// Starts a video group that describes itself. Larger than any frame, and
/// only sent to viewers that announced `caps::LAYERS`.
const GROUP: u32 = u32::MAX;

/// Optional features, appended to handshake messages. Older versions ignore
/// the extra bytes and are treated as supporting none of them.
mod caps {
    pub const LAYERS: u32 = 1;
    pub const OPUS: u32 = 2;
    pub const AV1: u32 = 4;
}

mod inbox;
mod ladder;
mod pacing;
mod viewer;
use inbox::{Inbox, Incoming};
use viewer::Viewer;

#[derive(Serialize, Deserialize)]
pub struct Ticket {
    addr: EndpointAddr,
    secret: [u8; 24],
}
impl Ticket {
    fn text(&self) -> Result<String> {
        Ok(format!(
            "telei1-{}",
            B64.encode(postcard::to_allocvec(self)?)
        ))
    }
    pub fn read(s: &str) -> Result<Self> {
        let s = s
            .trim()
            .strip_prefix("telei1-")
            .context("Cole o convite completo, incluindo telei1-")?;
        ensure!(s.len() <= 2048, "Convite longo demais");
        let raw = B64.decode(s).context("Convite incompleto")?;
        let (ticket, rest) = postcard::take_from_bytes::<Self>(&raw).context("Convite inválido")?;
        ensure!(
            rest.is_empty() && (1..=16).contains(&ticket.addr.addrs.len()),
            "Convite inválido"
        );
        let trusted = iroh::defaults::prod::default_relay_map().urls::<Vec<_>>();
        for addr in &ticket.addr.addrs {
            ensure!(
                match addr {
                    TransportAddr::Ip(a) =>
                        !a.ip().is_multicast() && !a.ip().is_unspecified() && a.port() != 0,
                    TransportAddr::Relay(r) => trusted.contains(r),
                    _ => false,
                },
                "Destino de convite inválido"
            );
        }
        Ok(ticket)
    }
}
pub enum Role {
    Host(Option<Display>, Format),
    Guest(Ticket, String),
}
pub fn run(l: Arc<Live>, role: Role) {
    spawn_media(move || {
        let res = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .enable_all()
            .build();
        let rt = match res {
            Ok(rt) => rt,
            Err(e) => {
                l.fail(e);
                return;
            }
        };
        let result = rt.block_on(async {
            let ep = endpoint(matches!(role, Role::Host(..))).await?;
            let result = tokio::select! {
                r = async {
                    match role {
                        Role::Host(d, f) => host(&ep, l.clone(), d, f).await,
                        Role::Guest(t, n) => guest(&ep, l.clone(), t, n).await,
                    }
                } => r,
                _ = async {
                    while !l.done() {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                } => Ok(()),
            };
            // Flush connection close packets before the runtime drops its sockets.
            // Otherwise a departing controller can occupy the slot until QUIC times out.
            let _ = timeout(Duration::from_secs(2), ep.close()).await;
            result
        });
        if let Err(e) = result {
            l.fail(format!("{e:#}"));
        }
        rt.shutdown_timeout(Duration::from_millis(300));
    });
}
fn fingerprint(id: EndpointId) -> String {
    id.to_string()
        .chars()
        .take(10)
        .collect::<String>()
        .to_uppercase()
}
fn quality(c: &Connection) -> String {
    c.paths()
        .iter()
        .find(|p| p.is_selected())
        .map(|p| {
            format!(
                "{} · {} ms RTT",
                match p.remote_addr() {
                    TransportAddr::Ip(a) if a.is_ipv6() => "Direta IPv6",
                    TransportAddr::Ip(_) => "Direta IPv4",
                    _ => "Relay",
                },
                p.rtt().as_millis()
            )
        })
        .unwrap_or_else(|| "Negociando rota…".into())
}

// Iroh negotiates additional paths on the authenticated connection. Avoid
// filling the initial relay with a large keyframe while UDP is being probed.
async fn prefer_direct(c: &Connection) {
    let mut paths = c.paths_stream();
    let _ = timeout(
        Duration::from_secs(2),
        paths.wait_any(|p| p.is_ip() && p.is_selected()),
    )
    .await;
}

fn host_route(room: &Room, online: bool) -> String {
    match room.peers.as_slice() {
        [] if online => "Internet".into(),
        [] => "Rede local".into(),
        [peer] => peer.link.clone(),
        peers => {
            let ready = peers.iter().filter(|p| !p.report.codec.is_empty());
            let direct = ready.clone().filter(|p| !p.report.relay).count();
            let relay = ready.filter(|p| p.report.relay).count();
            if direct + relay < peers.len() {
                "Negociando rotas…".into()
            } else {
                format!("Direta: {direct} · Relay: {relay}")
            }
        }
    }
}
async fn write<T: Serialize>(s: &mut SendStream, msg: &T) -> Result<()> {
    let mut data = vec![0, 0];
    data.extend(postcard::to_allocvec(msg)?);
    let len = u16::try_from(data.len() - 2)?;
    data[..2].copy_from_slice(&len.to_be_bytes());
    s.write_all(&data).await?;
    Ok(())
}
async fn read<T: DeserializeOwned>(r: &mut RecvStream) -> Result<T> {
    Ok(read_with::<T>(r).await?.0)
}
/// Also returns the optional features appended to the message.
async fn read_with<T: DeserializeOwned>(r: &mut RecvStream) -> Result<(T, u32)> {
    let mut size = [0; 2];
    r.read_exact(&mut size).await?;
    let n = u16::from_be_bytes(size) as usize;
    ensure!((1..=512).contains(&n), "Mensagem inválida");
    let mut data = vec![0; n];
    r.read_exact(&mut data).await?;
    let (value, rest) = postcard::take_from_bytes(&data)?;
    Ok((value, postcard::from_bytes(rest).unwrap_or(0)))
}
async fn endpoint(server: bool) -> Result<Endpoint> {
    // Do not let a slow relay buffer seconds of reliable video in QUIC
    // before the sender sees pressure. Control uses a higher priority.
    let transport = QuicTransportConfig::builder()
        .send_window(640 * 1024)
        .build();
    let builder = Endpoint::builder(presets::Minimal)
        .transport_config(transport)
        .relay_mode(if crate::LOCAL_TEST {
            RelayMode::Disabled
        } else {
            RelayMode::Default
        });
    Ok(if server {
        builder.alpns(vec![ALPN.to_vec()])
    } else {
        builder
    }
    .bind()
    .await?)
}
// Keep public candidates of both families even with many virtual adapters.
pub fn invite_addr(a: EndpointAddr) -> EndpointAddr {
    use std::net::IpAddr;
    let mut ips: Vec<_> = a
        .ip_addrs()
        .copied()
        .filter(|a| !a.ip().is_loopback())
        .collect();
    ips.sort_by_key(|a| match a.ip() {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_link_local()
                || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]))
        }
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local(),
    });
    if let Some(first) = ips.first()
        && let Some(index) = ips.iter().position(|ip| ip.is_ipv6() != first.is_ipv6())
    {
        ips[1..=index].rotate_right(1);
    }
    let addrs = a
        .relay_urls()
        .cloned()
        .map(TransportAddr::Relay)
        .chain(ips.into_iter().map(TransportAddr::Ip))
        .take(16);
    let addr = EndpointAddr::from_parts(a.id, addrs);
    if addr.addrs.is_empty() { a } else { addr }
}

#[test]
fn virtual_adapters_do_not_crowd_out_public_routes() {
    let id = iroh::SecretKey::from_bytes(&[1; 32]).public();
    let public = [
        "203.0.113.42:9999".parse().unwrap(),
        "[2001:db8::1]:9999".parse().unwrap(),
    ];
    let ips = (1..=20)
        .map(|i| std::net::SocketAddr::from(([10, 0, 0, i], 9999)))
        .chain(public);
    let addr = invite_addr(EndpointAddr::from_parts(id, ips.map(TransportAddr::Ip)));
    assert_eq!(addr.addrs.len(), 16);
    assert!(public.iter().all(|p| addr.ip_addrs().any(|a| a == p)));
}

async fn host(ep: &Endpoint, l: Arc<Live>, display: Option<Display>, f: Format) -> Result<()> {
    let mut secret = [0u8; 24];
    getrandom::fill(&mut secret).map_err(|_| anyhow!("Falha ao gerar convite"))?;
    let slots = Arc::new(Semaphore::new(8));
    let mut seq = 0u64;
    let mut ticker = tokio::time::interval(Duration::from_millis(500));
    loop {
        tokio::select! {
            _=ticker.tick()=>{
                let a=ep.addr();
                let online=a.relay_urls().next().is_some();
                if online || crate::LOCAL_TEST || l.since.elapsed()>Duration::from_secs(5){
                    let addr=invite_addr(a);
                    if !addr.addrs.is_empty(){*l.invite.lock().unwrap()=Ticket{addr,secret}.text()?;}
                    let route = host_route(&l.room.lock().unwrap(), online);
                    *l.link.lock().unwrap() = route;
                }
            }
            inc=ep.accept()=>{
                let Some(inc)=inc else{bail!("Sala encerrada")};
                let Ok(slot)=slots.clone().try_acquire_owned() else{inc.refuse();continue};
                seq+=1;let id=seq;
                let l=l.clone();
                tokio::spawn(async move{
                    let _slot=slot;
                    if let Ok(Ok(c))=timeout(Duration::from_secs(8),async{inc.await}).await{
                        let _=serve(&l,&c,id,display,f,secret).await;
                        l.room.lock().unwrap().remove(id);
                        c.close(0u32.into(),b"closed");
                    }
                });
            }
        }
    }
}
async fn serve(
    l: &Arc<Live>,
    c: &Connection,
    id: u64,
    display: Option<Display>,
    f: Format,
    secret: [u8; 24],
) -> Result<()> {
    let (mut tx, mut rx, name, features) = timeout(Duration::from_secs(6), async {
        let (tx, mut rx) = c.accept_bi().await?;
        let ((key, name), features): (([u8; 24], String), u32) = read_with(&mut rx).await?;
        ensure!(
            secret == key
                && name.chars().count() <= 24
                && !name.trim().is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || " ._-".contains(c)),
            "Identificação inválida"
        );
        Ok::<_, anyhow::Error>((tx, rx, name, features))
    })
    .await??;
    let initial = if display.is_some() {
        Access::Allowed(Grant::default())
    } else {
        Access::ViewOnly
    };
    let (access, mut permission) = watch::channel(initial);
    {
        let mut room = l.room.lock().unwrap();
        ensure!(!l.done());
        room.admit_request(
            c.remote_id(),
            Peer {
                id,
                name,
                fingerprint: fingerprint(c.remote_id()),
                link: quality(c),
                access,
                request: false,
                report: Default::default(),
            },
        )?;
    }
    tx.set_priority(10)?;
    // Preserve the two-message handshake for existing viewers.
    write(&mut tx, &Access::Pending).await?;
    write(&mut tx, &initial).await?;
    write(&mut tx, &(f, caps::LAYERS | caps::OPUS)).await?;
    let v = Viewer::new(features);
    let update = async {
        loop {
            permission.changed().await?;
            let next = *permission.borrow_and_update();
            ensure!(matches!(next, Access::Allowed(_) | Access::ViewOnly));
            write(&mut tx, &next).await?;
        }
        #[allow(unreachable_code)]
        Ok::<(), anyhow::Error>(())
    };
    let inputs = async {
        let mut tick = Instant::now();
        let mut count = 0;
        let mut helped = Instant::now() - Duration::from_secs(1);
        loop {
            let cmd: Command = read(&mut rx).await?;
            if tick.elapsed() >= Duration::from_secs(1) {
                tick = Instant::now();
                count = 0;
            }
            count += 1;
            ensure!(count <= 800);
            if l.done() {
                break;
            }
            if matches!(cmd, Command::Refresh) {
                if helped.elapsed() >= Duration::from_millis(500) {
                    helped = Instant::now();
                    v.refresh(l);
                }
                continue;
            }
            if let Some(monitor) = display {
                l.room.lock().unwrap().command(id, monitor, cmd);
            }
        }
        Ok(())
    };
    let monitor = async {
        let mut loss = crate::diagnostics::Loss::default();
        let mut drops = 0;
        while !l.done() {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let stats = c.stats();
            let lost = loss.sample(stats.sent_packets, stats.lost_packets);
            let report = v.report(c, lost, &mut drops);
            if let Some(p) = l.room.lock().unwrap().peers.iter_mut().find(|p| p.id == id) {
                p.link = quality(c);
                p.report = report;
            }
        }
        Ok(())
    };
    tokio::select! {
        r = update => r,
        r = inputs => r,
        r = monitor => r,
        r = viewer::send_audio(c, l, &v) => r,
        r = viewer::guard_input(c, l, id) => r,
        r = async {
            prefer_direct(c).await;
            viewer::send_video(c, l, &v).await
        } => r,
    }
}

async fn guest(ep: &Endpoint, l: Arc<Live>, t: Ticket, name: String) -> Result<()> {
    *l.fingerprint.lock().unwrap() = fingerprint(ep.id());
    // The viewer initiates NAT traversal. Give address discovery a bounded
    // head start in parallel with codec detection. LAN-only invites never wait.
    let probe = tokio::task::spawn_blocking(codec::can_decode_av1);
    if t.addr.relay_urls().next().is_some() && !crate::LOCAL_TEST {
        let _ = timeout(Duration::from_millis(1200), ep.online()).await;
    }
    let av1 = probe.await.unwrap_or(false);
    let features = caps::LAYERS | caps::OPUS | if av1 { caps::AV1 } else { 0 };
    let mut playing = false;
    const RETRIES: usize = 3;
    for attempt in 0..=RETRIES {
        if attempt > 0 {
            *l.link.lock().unwrap() = format!("Reconectando… {attempt}/{RETRIES}");
            l.warn("Conexão perdida. Reconectando sem controle remoto.".into());
            tokio::time::sleep(Duration::from_secs(1 << (attempt - 1))).await;
        }
        let c = match timeout(Duration::from_secs(20), ep.connect(t.addr.clone(), ALPN)).await {
            Ok(Ok(c)) => c,
            _ if attempt > 0 && attempt < RETRIES => continue,
            _ => bail!("Sala indisponível. Confira o convite e a rede."),
        };
        let result = watch_guest(&c, &l, &t, &name, features, &mut playing).await;
        let was_approved = matches!(
            *l.status.lock().unwrap(),
            Access::Allowed(_) | Access::ViewOnly
        );
        clear_guest(&l);
        // Never retry a refusal, explicit removal, invalid stream or normal shutdown.
        let transient = matches!(
            c.close_reason(),
            Some(ConnectionError::TimedOut | ConnectionError::Reset)
        ) || result
            .as_ref()
            .is_err_and(|e| e.is::<tokio::time::error::Elapsed>());
        if !was_approved || !transient || l.done() || attempt == RETRIES {
            return result;
        }
        c.close(0u32.into(), b"reconnect");
    }
    unreachable!()
}

fn clear_guest(l: &Live) {
    *l.status.lock().unwrap() = Access::Pending;
    *l.audio.lock().unwrap() = Default::default();
    *l.frame.lock().unwrap() = None;
    l.stats.lock().unwrap().clear();
    l.diagnostics.reset_viewer();
    l.outbox.clear();
}

async fn watch_guest(
    c: &Connection,
    l: &Arc<Live>,
    t: &Ticket,
    name: &str,
    features: u32,
    playing: &mut bool,
) -> Result<()> {
    let (mut tx, mut rx) = c.open_bi().await?;
    write(&mut tx, &(t.secret, name, features)).await?;
    let initial: Access = timeout(Duration::from_secs(10), read(&mut rx))
        .await?
        .context("Convite recusado ou sala cheia")?;
    ensure!(initial == Access::Pending, "Resposta inválida da sala");
    *l.link.lock().unwrap() = "Conectando à transmissão…".into();
    let approval: Access = read(&mut rx)
        .await
        .context("Entrada recusada ou convite encerrado")?;
    ensure!(matches!(
        approval,
        Access::ViewOnly
            | Access::Allowed(Grant {
                mouse: false,
                keys: false,
                ..
            })
    ));
    let (f, host): (Format, u32) = read_with(&mut rx).await?;
    f.validate()?;
    l.outbox.clear();
    *l.status.lock().unwrap() = approval;
    if !crate::LOCAL_TEST && !*playing {
        *playing = true;
        let play = l.clone();
        spawn_media(move || {
            if let Err(e) = audio::play(play.clone()) {
                play.warn(format!("Saída de áudio indisponível · {e}"));
            }
        });
    }
    let updates = async {
        while !l.done() {
            let rights: Access = read(&mut rx)
                .await
                .context("O anfitrião encerrou a conexão")?;
            *l.status.lock().unwrap() = rights;
        }
        Ok(())
    };
    let control = async {
        let acks = || {
            let heard = c.stats().frame_rx;
            heard.acks + heard.path_acks
        };
        loop {
            write(&mut tx, &l.outbox.next(acks).await).await?;
        }
        #[allow(unreachable_code)]
        Ok(())
    };
    let receive = async {
        while !l.done() {
            let bytes = c.read_datagram().await?;
            l.audio.lock().unwrap().push(&bytes);
        }
        Ok(())
    };
    let stats = async {
        let mut loss = crate::diagnostics::Loss::default();
        while !l.done() {
            *l.link.lock().unwrap() = quality(c);
            let stats = c.stats();
            // Seen from here only acknowledgments and commands are sent.
            let lost = loss.sample(stats.sent_packets, stats.lost_packets);
            let paths = c.paths();
            if let Some(p) = paths.iter().find(|p| p.is_selected()) {
                let mut link = l.diagnostics.link.lock().unwrap();
                (link.relay, link.loss) = (!p.is_ip(), lost);
                link.rtt_ms = p.rtt().as_millis() as u32;
                link.audio_kbps = l.audio.lock().unwrap().kbps();
            }
            tokio::time::sleep(Duration::from_millis(600)).await;
        }
        Ok(())
    };
    tokio::select! {r=updates=>r,r=control=>r,r=receive=>r,r=stats=>r,r=receive_video(c,l,f,host)=>r}
}
async fn receive_video(c: &Connection, l: &Arc<Live>, f: Format, host: u32) -> Result<()> {
    struct Close(Arc<Inbox>);
    impl Drop for Close {
        fn drop(&mut self) {
            self.0.close();
        }
    }
    let inbox = Arc::new(Inbox::default());
    let _close = Close(inbox.clone());
    // Per-connection channel. A decoder finishing after a disconnect cannot
    // replace a new session's frame or stop the next connection.
    let (output, mut decoded) = mpsc::channel::<Result<Arc<eframe::egui::ColorImage>>>(1);
    let (queue, live) = (inbox.clone(), l.clone());
    spawn_media(move || {
        if let Err(e) = decode(&live, &queue, &output) {
            let _ = output.blocking_send(Err(e.context("Decodificação")));
        }
    });
    let display = async {
        let mut epoch = Instant::now();
        let mut count = 0;
        let mut received = c.stats().udp_rx.bytes;
        while !l.done() {
            // Even static sources send a frame every second.
            let rgba = timeout(Duration::from_secs(10), decoded.recv())
                .await
                .context("Sem vídeo do anfitrião")?
                .context("Decodificador encerrado")??;
            let [w, h] = rgba.size;
            l.present(rgba);
            count += 1;
            if epoch.elapsed() >= Duration::from_secs(1) {
                let now = c.stats().udp_rx.bytes;
                let mbps =
                    now.saturating_sub(received) as f32 * 8e-6 / epoch.elapsed().as_secs_f32();
                received = now;
                *l.stats.lock().unwrap() = format!(
                    "{w} × {h}   ·   {:.0} fps   ·   {mbps:.1} Mb/s recebidos",
                    count as f32 / epoch.elapsed().as_secs_f32()
                );
                epoch = Instant::now();
                count = 0;
            }
        }
        Ok(())
    };
    // Ask for a keyframe instead of playing seconds of old video.
    let catch_up = async {
        let mut asked = Instant::now() - Duration::from_secs(1);
        let mut before = 0;
        let mut window = Instant::now();
        while !l.done() {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let count = &l.diagnostics;
            count
                .queue_ms
                .store(inbox.age().as_millis() as u32, Relaxed);
            if host & caps::LAYERS != 0
                && inbox.stale()
                && asked.elapsed() >= Duration::from_secs(1)
            {
                asked = Instant::now();
                l.outbox.push(Command::Refresh);
            }
            if window.elapsed() >= Duration::from_secs(3) {
                window = Instant::now();
                let total = count.skipped.load(Relaxed);
                let mut link = count.link.lock().unwrap();
                link.drops = (total - before) as u32;
                link.total_drops = total;
                link.queue_ms = count.queue_ms.load(Relaxed);
                before = total;
            }
        }
        Ok(())
    };
    tokio::select! {r=display=>r, r=catch_up=>r, r=read_video(c,l,&inbox,f)=>r}
}

fn decode(
    l: &Live,
    inbox: &Inbox,
    output: &mpsc::Sender<Result<Arc<eframe::egui::ColorImage>>>,
) -> Result<()> {
    let _media = Media::start()?;
    let mut decoder: Option<(Format, Kind, Codec)> = None;
    let mut skipped = 0;
    while let Some((frame, left)) = inbox.pop() {
        let same = matches!(&decoder, Some((f, k, _)) if (*f, *k) == (frame.format, frame.kind));
        if !same {
            // A new shape or codec always starts with its own keyframe.
            if !frame.idr {
                continue;
            }
            // Release the old hardware session first.
            drop(decoder.take());
            let codec = Codec::decoder_of(frame.format, frame.kind)?;
            decoder = Some((frame.format, frame.kind, codec));
        }
        let (_, _, dec) = decoder.as_mut().unwrap();
        // Preserve predictive references, but avoid converting frames
        // that are already obsolete when the GPU is catching up.
        // Never starve display or its timeout watchdog on a slow CPU.
        let present = left < 5 || skipped >= 2;
        skipped = if present { 0 } else { skipped + 1 };
        let start = Instant::now();
        let image = dec.decode(&frame.data, present)?;
        l.diagnostics.queued.store(left as u32, Relaxed);
        if let Some(rgba) = image {
            l.diagnostics.decode.record(start.elapsed());
            let mut link = l.diagnostics.link.lock().unwrap();
            link.size = (frame.format.w, frame.format.h);
            link.codec = frame.kind.name();
            link.hardware = dec.decoding_on_gpu();
            drop(link);
            if output.blocking_send(Ok(rgba)).is_err() {
                break;
            }
        }
    }
    Ok(())
}

async fn read_video(c: &Connection, l: &Live, inbox: &Inbox, f: Format) -> Result<()> {
    while !l.done() {
        let mut s = c.accept_uni().await?;
        let (mut format, mut kind) = (f, Kind::H264);
        let mut size = [0; 4];
        while s.read_exact(&mut size).await.is_ok() {
            let n = u32::from_be_bytes(size);
            if n == GROUP {
                let mut len = [0];
                s.read_exact(&mut len).await?;
                let mut body = vec![0; len[0] as usize];
                s.read_exact(&mut body).await?;
                (format, kind) = postcard::from_bytes(&body)?;
                format.validate()?;
                l.diagnostics.link.lock().unwrap().light =
                    (format.w, format.h, format.fps) != (f.w, f.h, f.fps);
                continue;
            }
            let n = n as usize;
            ensure!((1..=VIDEO_LIMIT).contains(&n));
            let mut data = vec![0; n];
            if s.read_exact(&mut data).await.is_err() {
                break;
            }
            let skipped = inbox
                .push(Incoming {
                    idr: kind.is_key(&data),
                    data,
                    at: Instant::now(),
                    format,
                    kind,
                })
                .await;
            l.diagnostics.skipped.fetch_add(skipped as u64, Relaxed);
        }
    }
    Ok(())
}

#[test]
fn invalid_ticket() {
    for t in ["", "telei1-", "telei1-a", "https://example.com"] {
        assert!(Ticket::read(t).is_err());
    }
}

#[tokio::test]
async fn local_video_selects_direct_in_both_directions() -> Result<()> {
    let a = endpoint(true).await?;
    let b = endpoint(true).await?;
    for (sender, viewer) in [(&a, &b), (&b, &a)] {
        let (tx, rx) = timeout(Duration::from_secs(5), async {
            tokio::try_join!(
                async { Ok::<_, anyhow::Error>(sender.accept().await.context("closed")?.await?) },
                async { Ok::<_, anyhow::Error>(viewer.connect(sender.addr(), ALPN).await?) },
            )
        })
        .await??;
        timeout(Duration::from_millis(500), prefer_direct(&tx)).await?;
        for connection in [&tx, &rx] {
            let label = quality(connection);
            assert!(label.starts_with("Direta IPv"), "{label}");
            assert!(!label.contains("127.0.0.1") && !label.contains("::1"));
        }
        tx.close(0u32.into(), b"done");
        timeout(Duration::from_secs(3), rx.closed()).await?;
    }
    a.close().await;
    b.close().await;
    Ok(())
}
