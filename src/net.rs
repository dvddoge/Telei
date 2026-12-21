use crate::{
    audio,
    capture::Display,
    codec::{Codec, Format, Media},
    control::Grant,
    session::*,
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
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
    Guest(Ticket, String, mpsc::Receiver<Command>),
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
                        Role::Guest(t, n, rx) => guest(&ep, l.clone(), t, n, rx).await,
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
                if p.is_ip() { "Direta" } else { "Relay" },
                p.rtt().as_millis()
            )
        })
        .unwrap_or_else(|| "Negociando rota…".into())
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
    let mut size = [0; 2];
    r.read_exact(&mut size).await?;
    let n = u16::from_be_bytes(size) as usize;
    ensure!((1..=512).contains(&n), "Mensagem inválida");
    let mut data = vec![0; n];
    r.read_exact(&mut data).await?;
    Ok(postcard::from_bytes(&data)?)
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
                    let addrs=a.relay_urls().cloned().map(TransportAddr::Relay)
                        .chain(a.ip_addrs().filter(|a|!a.ip().is_loopback()).copied().map(TransportAddr::Ip)).take(12);
                    let mut addr=EndpointAddr::from_parts(ep.id(),addrs);
                    if addr.addrs.is_empty(){addr=a;}
                    if !addr.addrs.is_empty(){*l.invite.lock().unwrap()=Ticket{addr,secret}.text()?;}
                    *l.link.lock().unwrap()=if online{"Internet".into()}else{"Rede local".into()};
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
    let (mut tx, mut rx, name) = timeout(Duration::from_secs(6), async {
        let (tx, mut rx) = c.accept_bi().await?;
        let (key, name): ([u8; 24], String) = read(&mut rx).await?;
        ensure!(
            secret == key
                && name.chars().count() <= 24
                && !name.trim().is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || " ._-".contains(c)),
            "Identificação inválida"
        );
        Ok::<_, anyhow::Error>((tx, rx, name))
    })
    .await??;
    let (access, mut permission) = watch::channel(Access::Pending);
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
            },
        )?;
    }
    tx.set_priority(10)?;
    write(&mut tx, &Access::Pending).await?;
    tokio::select! {
        r=permission.changed()=>r?,
        _=tokio::time::sleep(Duration::from_secs(90))=>bail!("Tempo de aprovação esgotado"),
        _=c.closed()=>bail!("Saiu")
    };
    let state = *permission.borrow_and_update();
    // A fast grant can replace the approval before the watch receiver wakes.
    // Keep the handshake view-only and send control as a separate update.
    let approval = match state {
        Access::Allowed(g) if g.any() => Access::Allowed(Grant::default()),
        Access::Allowed(_) | Access::ViewOnly => state,
        _ => bail!("Entrada recusada"),
    };
    write(&mut tx, &approval).await?;
    write(&mut tx, &f).await?;
    if approval != state {
        write(&mut tx, &state).await?;
    }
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
            if let Some(monitor) = display {
                l.room.lock().unwrap().command(id, monitor, cmd);
            }
        }
        Ok(())
    };
    let datagrams = async {
        let mut audio = l.sound.subscribe();
        while !l.done() {
            match audio.recv().await {
                Ok(p) => {
                    c.send_datagram(p)?;
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                _ => break,
            }
        }
        Ok(())
    };
    let monitor = async {
        while !l.done() {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if let Some(p) = l.room.lock().unwrap().peers.iter_mut().find(|p| p.id == id) {
                p.link = quality(c);
            }
        }
        Ok(())
    };
    tokio::select! {r=update=>r,r=inputs=>r,r=datagrams=>r,r=monitor=>r,r=send_video(c,l)=>r}
}

mod pacing;
use pacing::PathBudget;

// Each GOP is independent. Reset an obsolete stream instead of replaying a backlog.
async fn send_video(c: &Connection, l: &Live) -> Result<()> {
    let mut path = PathBudget::new(c);
    if path.relay {
        l.rate_hint.fetch_min(4, Relaxed);
    }
    let mut frames = l.video.subscribe();
    let mut current: Option<SendStream> = None;
    l.refresh.store(true, Release);
    while !l.done() {
        let (idr, data) = match frames.recv().await {
            Ok(frame) => frame,
            Err(broadcast::error::RecvError::Lagged(_)) => {
                l.congested.store(true, Relaxed);
                if let Some(mut s) = current.take() {
                    let _ = s.reset(1u32.into());
                }
                l.refresh.store(true, Release);
                continue;
            }
            _ => break,
        };
        if idr {
            if let Some(mut s) = current.take() {
                s.finish()?;
            }
            current = Some(c.open_uni().await?);
        }
        let Some(s) = current.as_mut() else { continue };
        ensure!(data.len() <= VIDEO_LIMIT);
        let len = data.len();
        let start = Instant::now();
        let sent = timeout(Duration::from_millis(if idr { 900 } else { 300 }), async {
            #[cfg(test)]
            path.shape(len).await;
            let header = bytes::Bytes::copy_from_slice(&(len as u32).to_be_bytes());
            s.write_all_chunks(&mut [header, data]).await
        })
        .await;
        path.record(c, l, len, start.elapsed());
        match sent {
            Ok(done) => done?,
            Err(_) => {
                l.congested.store(true, Relaxed);
                let _ = s.reset(1u32.into());
                current = None;
                l.refresh.store(true, Release);
            }
        }
    }
    Ok(())
}

async fn guest(
    ep: &Endpoint,
    l: Arc<Live>,
    t: Ticket,
    name: String,
    mut commands: mpsc::Receiver<Command>,
) -> Result<()> {
    *l.fingerprint.lock().unwrap() = fingerprint(ep.id());
    let mut playing = false;
    const RETRIES: usize = 3;
    for attempt in 0..=RETRIES {
        if attempt > 0 {
            *l.link.lock().unwrap() = format!("Reconectando… {attempt}/{RETRIES}");
            l.warn("Conexão perdida. O anfitrião precisa aprovar sua entrada novamente.".into());
            tokio::time::sleep(Duration::from_secs(1 << (attempt - 1))).await;
        }
        let c = match timeout(Duration::from_secs(20), ep.connect(t.addr.clone(), ALPN)).await {
            Ok(Ok(c)) => c,
            _ if attempt > 0 && attempt < RETRIES => continue,
            _ => bail!("Sala indisponível. Confira o convite e a rede."),
        };
        let result = watch_guest(&c, &l, &t, &name, &mut commands, &mut playing).await;
        let was_approved = matches!(
            *l.status.lock().unwrap(),
            Access::Allowed(_) | Access::ViewOnly
        );
        clear_guest(&l, &mut commands);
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

fn clear_guest(l: &Live, commands: &mut mpsc::Receiver<Command>) {
    *l.status.lock().unwrap() = Access::Pending;
    *l.audio.lock().unwrap() = Default::default();
    *l.frame.lock().unwrap() = None;
    l.stats.lock().unwrap().clear();
    while commands.try_recv().is_ok() {}
}

async fn watch_guest(
    c: &Connection,
    l: &Arc<Live>,
    t: &Ticket,
    name: &str,
    commands: &mut mpsc::Receiver<Command>,
    playing: &mut bool,
) -> Result<()> {
    let (mut tx, mut rx) = c.open_bi().await?;
    write(&mut tx, &(t.secret, name)).await?;
    let initial: Access = timeout(Duration::from_secs(10), read(&mut rx))
        .await?
        .context("Convite recusado ou sala cheia")?;
    ensure!(initial == Access::Pending, "Resposta inválida da sala");
    *l.link.lock().unwrap() = "Aguardando aprovação".into();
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
    let f: Format = read(&mut rx).await?;
    f.validate()?;
    while commands.try_recv().is_ok() {}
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
        while let Some(cmd) = commands.recv().await {
            write(&mut tx, &cmd).await?;
        }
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
        while !l.done() {
            *l.link.lock().unwrap() = quality(c);
            tokio::time::sleep(Duration::from_millis(600)).await;
        }
        Ok(())
    };
    tokio::select! {r=updates=>r,r=control=>r,r=receive=>r,r=stats=>r,r=receive_video(c,l,f)=>r}
}
async fn receive_video(c: &Connection, l: &Arc<Live>, f: Format) -> Result<()> {
    let (send, mut recv) = mpsc::channel::<Vec<u8>>(6);
    // Per-connection channel. A decoder finishing after a disconnect cannot
    // replace a new session's frame or stop the next connection.
    let (output, mut decoded) = mpsc::channel::<Result<Arc<eframe::egui::ColorImage>>>(1);
    spawn_media(move || {
        let run = || -> Result<()> {
            let _media = Media::start()?;
            let mut dec = Codec::decoder(f)?;
            let mut skipped = 0;
            while let Some(bytes) = recv.blocking_recv() {
                // Preserve predictive references, but avoid converting frames
                // that are already obsolete when the GPU is catching up.
                // Never starve display or its timeout watchdog on a slow CPU.
                let present = recv.len() < 5 || skipped >= 2;
                skipped = if present { 0 } else { skipped + 1 };
                if let Some(rgba) = dec.decode(&bytes, present)?
                    && output.blocking_send(Ok(rgba)).is_err()
                {
                    break;
                }
            }
            Ok(())
        };
        let mut run = run;
        if let Err(e) = run() {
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
            l.present(rgba);
            count += 1;
            if epoch.elapsed() >= Duration::from_secs(1) {
                let now = c.stats().udp_rx.bytes;
                let mbps =
                    now.saturating_sub(received) as f32 * 8e-6 / epoch.elapsed().as_secs_f32();
                received = now;
                *l.stats.lock().unwrap() = format!(
                    "{} × {}   ·   {:.0} fps   ·   {mbps:.1} Mb/s recebidos",
                    f.w,
                    f.h,
                    count as f32 / epoch.elapsed().as_secs_f32()
                );
                epoch = Instant::now();
                count = 0;
            }
        }
        Ok(())
    };
    tokio::select! {r=display=>r, r=read_video(c,l,send)=>r}
}
async fn read_video(c: &Connection, l: &Live, send: mpsc::Sender<Vec<u8>>) -> Result<()> {
    while !l.done() {
        let mut s = c.accept_uni().await?;
        let mut size = [0; 4];
        while s.read_exact(&mut size).await.is_ok() {
            let n = u32::from_be_bytes(size) as usize;
            ensure!((1..=VIDEO_LIMIT).contains(&n));
            let mut frame = vec![0; n];
            if s.read_exact(&mut frame).await.is_err() {
                break;
            }
            send.send(frame).await?;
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
