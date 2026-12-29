use super::*;
use crate::diagnostics::Link;

#[derive(Serialize, Deserialize)]
enum Control {
    Hello(String),
    Access(Access),
    Command(Command),
    Ping(u64),
    Pong(u64),
}
async fn send(dc: &Dc, msg: Control) -> Result<()> {
    ensure!(dc.buffered_amount().await < 32768, "Controle congestionado");
    timeout(
        Duration::from_secs(2),
        dc.send(&Bytes::from(postcard::to_allocvec(&msg)?)),
    )
    .await??;
    Ok(())
}
async fn read(rx: &mut mpsc::Receiver<Bytes>) -> Result<Control> {
    let bytes = rx.recv().await.context("Controle encerrado")?;
    ensure!(bytes.len() <= 512);
    Ok(postcard::from_bytes(&bytes)?)
}

const DIRECT_LINK: &str = "WebRTC · Direta";
fn label(ms: u32) -> String {
    format!("{DIRECT_LINK} · {ms} ms RTT")
}
fn millis(start: Instant) -> u64 {
    start.elapsed().as_millis() as u64
}

pub(super) async fn serve(
    l: &Live,
    w: &mut Wire,
    display: Option<Display>,
    id: u64,
    fp: String,
) -> Result<()> {
    let Control::Hello(name) = timeout(Duration::from_secs(5), read(&mut w.control)).await?? else {
        bail!("Identificação ausente")
    };
    ensure!(
        name.chars().count() <= 24
            && !name.trim().is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || " ._-".contains(c))
    );
    let initial = if display.is_some() {
        Access::Allowed(Grant::default())
    } else {
        Access::ViewOnly
    };
    let (access, mut rights) = watch::channel(initial);
    {
        let mut room = l.room.lock().unwrap();
        ensure!(!l.done() && room.peers.len() < 6, "Sala cheia");
        room.peers.push(Peer {
            id,
            name,
            fingerprint: fp,
            access,
            request: false,
            report: Link::default(),
            link: DIRECT_LINK.into(),
        });
    }
    send(&w.ctrl, Control::Access(initial)).await?;
    let monitor = async {
        let start = Instant::now();
        let mut pulse = tokio::time::interval(Duration::from_millis(400));
        let mut guard = tokio::time::interval(Duration::from_millis(25));
        let mut last = Instant::now();
        let mut refresh = start - Duration::from_secs(1);
        let mut window = start;
        let mut count = 0;
        loop {
            tokio::select! {
                _=guard.tick()=>{
                    ensure!(!l.done() && last.elapsed()<Duration::from_millis(2500),"Controle WebRTC interrompido");
                    l.room.lock().unwrap().remote_turn(id);
                }
                _=pulse.tick()=>send(&w.ctrl,Control::Ping(millis(start))).await?,
                r=rights.changed()=>{
                    r?;
                    let next=*rights.borrow_and_update();
                    ensure!(matches!(next,Access::Allowed(_)|Access::ViewOnly));
                    send(&w.ctrl,Control::Access(next)).await?;
                }
                msg=read(&mut w.control)=>{
                    if window.elapsed()>=Duration::from_secs(1){window=Instant::now();count=0;}
                    count+=1;
                    ensure!(count<=800);
                    match msg?{
                        Control::Ping(t)=>send(&w.ctrl,Control::Pong(t)).await?,
                        Control::Pong(t)=>{
                            let ms=millis(start).saturating_sub(t);
                            if ms<2500{
                                last=Instant::now();
                                if let Some(p)=l.room.lock().unwrap().peers.iter_mut().find(|p|p.id==id){
                                    p.link=label(ms as u32);
                                    p.report.rtt_ms=ms as u32;
                                }
                            }
                        }
                        Control::Command(Command::Refresh)=>{
                            if refresh.elapsed()>=Duration::from_secs(1){l.main.refresh.store(true,Release);refresh=Instant::now();}
                        }
                        Control::Command(cmd)=>if let Some(d)=display{l.room.lock().unwrap().command(id,d,cmd)},
                        _=>bail!("Comando inválido")
                    }
                }
            }
        }
    };
    tokio::select! {
        r=monitor=>r,
        r=video(l,&w.video,id)=>r,
        r=audio_packets(l,&w.audio)=>r,
        _=w.frames.recv()=>bail!("Vídeo inesperado"),
        _=w.sound.recv()=>bail!("Áudio inesperado"),
    }
}

// Bounded SCTP messages, independent of negotiated maximum message size.
const CHUNK: usize = 12 * 1024;
async fn video(l: &Live, dc: &Dc, id: u64) -> Result<()> {
    let mut rx = l.main.video.subscribe();
    let mut waiting = true;
    l.main.refresh.store(true, Release);
    loop {
        let p = match rx.recv().await {
            Ok(p) => p,
            Err(broadcast::error::RecvError::Lagged(_)) => {
                waiting = true;
                l.main.refresh.store(true, Release);
                continue;
            }
            Err(_) => bail!("Vídeo encerrado"),
        };
        if waiting && !p.idr {
            if dc.buffered_amount().await < 96 * 1024 {
                l.main.refresh.store(true, Release);
            }
            continue;
        }
        let queued = dc.buffered_amount().await;
        if queued > 384 * 1024 || (!p.idr && p.at.elapsed() > Duration::from_millis(250)) {
            waiting = true;
            l.main.congested.store(true, Relaxed);
            if queued < 384 * 1024 {
                l.main.refresh.store(true, Release);
            }
            if let Some(p) = l.room.lock().unwrap().peers.iter_mut().find(|p| p.id == id) {
                p.report.total_drops += 1;
            }
            continue;
        }
        waiting = false;
        ensure!((1..=VIDEO_LIMIT).contains(&p.data.len()));
        let header = postcard::to_allocvec(&(p.format, p.kind, p.data.len() as u32))?;
        dc.send(&header.into()).await?;
        for offset in (0..p.data.len()).step_by(CHUNK) {
            while dc.buffered_amount().await > 384 * 1024 {
                sleep(Duration::from_millis(2)).await;
            }
            dc.send(&p.data.slice(offset..(offset + CHUNK).min(p.data.len())))
                .await?;
        }
        if let Some(peer) = l.room.lock().unwrap().peers.iter_mut().find(|p| p.id == id) {
            peer.report.size = (p.format.w, p.format.h);
            peer.report.codec = p.kind.name();
            peer.report.audio_kbps = 96;
            peer.report.queue_ms = p.at.elapsed().as_millis() as u32;
        }
    }
}

async fn audio_packets(l: &Live, dc: &Dc) -> Result<()> {
    let mut rx = l.sound.subscribe();
    let mut encoder = crate::opus::Encoder::new(48000, 2, 96)?;
    let mut half = None;
    let mut pcm = Vec::with_capacity(960);
    loop {
        let data = match rx.recv().await {
            Ok(p) => p,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(_) => bail!("Áudio encerrado"),
        };
        let seq = u32::from_le_bytes(data[..4].try_into()?);
        if seq & 1 == 0 {
            half = Some((seq, data));
            continue;
        }
        let Some((n, first)) = half.take() else {
            continue;
        };
        if n.wrapping_add(1) != seq || dc.buffered_amount().await > 4096 {
            continue;
        }
        pcm.clear();
        for part in [&first[4..], &data[4..]] {
            pcm.extend(
                part.as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(i16::from_le_bytes),
            );
        }
        let mut packet = audio::OPUS_TAG.to_vec();
        packet.extend((seq >> 1).to_le_bytes());
        encoder.encode(&pcm, &mut packet)?;
        dc.send(&packet.into()).await?;
    }
}

async fn receive(
    rx: &mut mpsc::Receiver<Bytes>,
    l: &Live,
    inbox: &Inbox,
    bytes: &AtomicU64,
) -> Result<()> {
    loop {
        let header = rx.recv().await.context(DIRECT)?;
        ensure!(header.len() <= 64);
        let (format, kind, n): (Format, Kind, u32) = postcard::from_bytes(&header)?;
        format.validate()?;
        let n = n as usize;
        ensure!((1..=VIDEO_LIMIT).contains(&n));
        let mut data = Vec::with_capacity(n);
        while data.len() < n {
            let part = rx.recv().await.context(DIRECT)?;
            ensure!(part.len() == CHUNK.min(n - data.len()));
            data.extend_from_slice(&part);
        }
        bytes.fetch_add(n as u64, Relaxed);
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

pub(super) async fn watch(l: &Arc<Live>, w: &mut Wire, name: String) -> Result<()> {
    send(&w.ctrl, Control::Hello(name)).await?;
    let Control::Access(initial) = timeout(Duration::from_secs(6), read(&mut w.control)).await??
    else {
        bail!("Sala não respondeu")
    };
    ensure!(matches!(initial,Access::Allowed(g) if !g.any()) || initial == Access::ViewOnly);
    l.outbox.clear();
    *l.status.lock().unwrap() = initial;
    *l.link.lock().unwrap() = DIRECT_LINK.into();
    if !crate::LOCAL_TEST {
        let play = l.clone();
        spawn_media(move || {
            if let Err(e) = audio::play(play.clone()) {
                play.warn(format!("Saída de áudio indisponível · {e}"))
            }
        });
    }
    let ack = AtomicU64::new(0);
    let commands = async {
        loop {
            let cmd = l.outbox.next(|| ack.load(Relaxed)).await;
            send(&w.ctrl, Control::Command(cmd)).await?;
        }
    };
    let monitor = async {
        let start = Instant::now();
        let mut pulse = tokio::time::interval(Duration::from_millis(400));
        let mut last = start;
        loop {
            tokio::select! {
                _=pulse.tick()=>{
                    ensure!(last.elapsed()<Duration::from_secs(3),DIRECT);
                    send(&w.ctrl,Control::Ping(millis(start))).await?;
                }
                msg=read(&mut w.control)=>match msg?{
                    Control::Ping(t)=>send(&w.ctrl,Control::Pong(t)).await?,
                    Control::Pong(t)=>{
                        let ms=millis(start).saturating_sub(t) as u32;
                        last=Instant::now();
                        ack.fetch_add(1,Relaxed);
                        *l.link.lock().unwrap()=label(ms);
                        let kbps=l.audio.lock().unwrap().kbps();
                        let mut link=l.diagnostics.link.lock().unwrap();
                        link.rtt_ms=ms;
                        link.audio_kbps=kbps;
                    }
                    Control::Access(a @ (Access::Allowed(_)|Access::ViewOnly))=>*l.status.lock().unwrap()=a,
                    _=>bail!("Controle encerrado")
                },
                packet=w.sound.recv()=>l.audio.lock().unwrap().push(&packet.context(DIRECT)?),
            }
        }
    };
    let inbox = Arc::new(Inbox::default());
    let bytes = AtomicU64::new(0);
    tokio::select! {
        r=monitor=>r,r=commands=>r,
        r=receive(&mut w.frames,l,&inbox,&bytes)=>r,
        r=show_frames(l,inbox.clone(),caps::LAYERS,||bytes.load(Relaxed))=>r,
    }
}
