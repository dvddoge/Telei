use super::*;
use crate::diagnostics::Link;
use std::sync::atomic::{AtomicBool, AtomicU32};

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
    let rtt_ms = AtomicU32::new(0);
    let behind = AtomicU32::new(0);
    let active_light = AtomicBool::new(false);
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
                                rtt_ms.store(ms as u32,Relaxed);
                                if let Some(p)=l.room.lock().unwrap().peers.iter_mut().find(|p|p.id==id){
                                    p.link=label(ms as u32);
                                    p.report.rtt_ms=ms as u32;
                                }
                            }
                        }
                        Control::Command(Command::Refresh)=>{
                            if refresh.elapsed()>=Duration::from_secs(1){
                                behind.fetch_add(1,Relaxed);
                                let layer = if active_light.load(Relaxed) { &l.light } else { &l.main };
                                layer.refresh.store(true,Release);
                                refresh=Instant::now();
                            }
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
        r=video(l,&w.video,id,&rtt_ms,&behind,&active_light)=>r,
        r=audio_packets(l,&w.audio)=>r,
        _=w.frames.recv()=>bail!("Vídeo inesperado"),
        _=w.sound.recv()=>bail!("Áudio inesperado"),
    }
}

struct RtcBudget {
    since: Instant,
    rtt_floor: u32,
    written: u64,
    blocked: Duration,
    slow_samples: u8,
}
impl RtcBudget {
    fn new(rtt_ms: u32) -> Self {
        Self {
            since: Instant::now(),
            rtt_floor: rtt_ms,
            written: 0,
            blocked: Duration::ZERO,
            slow_samples: 0,
        }
    }
    fn wrote(&mut self, len: usize, wait: Duration) {
        self.written += len as u64;
        self.blocked += wait;
    }
    /// Samples every 500 ms (or 150 ms under drop strain) and returns the
    /// estimated sustainable rate in Mb/s when the WebRTC path is congested.
    fn sample(&mut self, rtt_ms: u32, queued: usize, strain: bool) -> Option<Option<u32>> {
        let elapsed = self.since.elapsed();
        if elapsed < Duration::from_millis(if strain { 150 } else { 500 }) {
            if strain {
                self.slow_samples = 2;
            }
            return None;
        }
        if rtt_ms > 0 {
            self.rtt_floor = if self.rtt_floor == 0 {
                rtt_ms
            } else {
                self.rtt_floor.min(rtt_ms)
            };
        }
        let sent = self.written.saturating_sub(queued as u64);
        let rtt_bloated = rtt_ms > 0
            && self.rtt_floor > 0
            && rtt_ms > self.rtt_floor.saturating_mul(2).saturating_add(65)
            && self.written > 96 * 1024;
        let slow = self.blocked > elapsed.mul_f32(0.45)
            || (queued > 128 * 1024 && queued as u64 > self.written / 4)
            || rtt_bloated;
        self.slow_samples = if slow {
            self.slow_samples.saturating_add(1)
        } else {
            0
        };
        let result = if strain || self.slow_samples >= 2 || queued > 384 * 1024 {
            self.slow_samples = 0;
            let mbps = (sent as f64 * 8e-6 * 0.85 / elapsed.as_secs_f64()) as u32;
            Some(mbps.max(1))
        } else {
            None
        };
        self.since = Instant::now();
        self.written = 0;
        self.blocked = Duration::ZERO;
        Some(result)
    }
}

// Bounded SCTP messages, independent of negotiated maximum message size.
const CHUNK: usize = 12 * 1024;
const WATCH: Duration = Duration::from_millis(250);
async fn video(
    l: &Live,
    dc: &Dc,
    id: u64,
    rtt_ms: &AtomicU32,
    behind: &AtomicU32,
    active_light: &AtomicBool,
) -> Result<()> {
    use crate::net::ladder::{Ladder, Sample, Step};
    let offered = || l.light_rate.load(Acquire) > 0;
    let company = |light: bool| {
        l.main
            .video
            .receiver_count()
            .saturating_sub(usize::from(!light))
    };
    let mut ladder = Ladder::new(false, Instant::now());
    let mut rx = l.main.video.subscribe();
    let mut next: Option<broadcast::Receiver<Packet>> = None;
    let mut waiting = true;
    let mut budget = RtcBudget::new(rtt_ms.load(Relaxed));
    let mut behind_since = Instant::now();
    l.main.refresh.store(true, Release);
    active_light.store(false, Relaxed);
    loop {
        if ladder.light && !offered() {
            ladder.go(false, Instant::now());
            if active_light.load(Relaxed) {
                if company(true) == 0 {
                    let rate = l.light.rate.load(Relaxed) + 2;
                    l.main.rate_hint.fetch_min(rate, Relaxed);
                }
                l.main.refresh.store(true, Release);
                next = Some(l.main.video.subscribe());
            }
        }
        let received = tokio::select! {
            biased;
            frame = async { next.as_mut().unwrap().recv().await }, if next.is_some() => {
                match frame {
                    Ok(p) if p.idr => {
                        rx = next.take().unwrap();
                        active_light.store(ladder.light, Relaxed);
                        waiting = false;
                        Ok(p)
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(e) => Err(e),
                }
            }
            frame = rx.recv() => frame,
            _ = sleep(WATCH) => continue,
        };
        let layer = if active_light.load(Relaxed) {
            &l.light
        } else {
            &l.main
        };
        let mut strain = false;
        match received {
            Ok(p) => {
                if waiting && !p.idr {
                    if dc.buffered_amount().await < 96 * 1024 {
                        layer.refresh.store(true, Release);
                    }
                    continue;
                }
                let queued = dc.buffered_amount().await;
                if queued > 384 * 1024 || (!p.idr && p.at.elapsed() > Duration::from_millis(250)) {
                    waiting = true;
                    strain = true;
                    if queued < 384 * 1024 {
                        layer.refresh.store(true, Release);
                    }
                    if let Some(peer) = l.room.lock().unwrap().peers.iter_mut().find(|p| p.id == id)
                    {
                        peer.report.total_drops += 1;
                    }
                } else {
                    waiting = false;
                    ensure!((1..=VIDEO_LIMIT).contains(&p.data.len()));
                    let start = Instant::now();
                    let header = postcard::to_allocvec(&(p.format, p.kind, p.data.len() as u32))?;
                    dc.send(&header.into()).await?;
                    let mut blocked = Duration::ZERO;
                    for offset in (0..p.data.len()).step_by(CHUNK) {
                        let wait_start = Instant::now();
                        while dc.buffered_amount().await > 384 * 1024 {
                            sleep(Duration::from_millis(2)).await;
                        }
                        blocked += wait_start.elapsed();
                        dc.send(&p.data.slice(offset..(offset + CHUNK).min(p.data.len())))
                            .await?;
                    }
                    budget.wrote(p.data.len(), blocked.max(start.elapsed().saturating_sub(Duration::from_millis(2))));
                    if let Some(peer) = l.room.lock().unwrap().peers.iter_mut().find(|p| p.id == id)
                    {
                        peer.report.size = (p.format.w, p.format.h);
                        peer.report.codec = p.kind.name();
                        peer.report.audio_kbps = 96;
                        peer.report.light = active_light.load(Relaxed);
                        peer.report.queue_ms = p.at.elapsed().as_millis() as u32;
                    }
                }
            }
            Err(broadcast::error::RecvError::Lagged(_)) => {
                waiting = true;
                strain = true;
                layer.refresh.store(true, Release);
            }
            Err(_) => bail!("Vídeo encerrado"),
        }
        let queued = dc.buffered_amount().await;
        let Some(mut congested) = budget.sample(rtt_ms.load(Relaxed), queued, strain) else {
            continue;
        };
        let floor = l.light_rate.load(Acquire);
        if behind_since.elapsed() > Duration::from_secs(10) {
            behind_since = Instant::now();
            behind.store(0, Relaxed);
        } else if !ladder.light && behind.load(Relaxed) >= 3 && offered() {
            behind.store(0, Relaxed);
            congested = Some(congested.map_or(floor, |rate| rate.min(floor)));
        }
        if next.is_some() {
            continue;
        }
        let step = ladder.update(
            Sample {
                congested,
                full: l.main.rate.load(Relaxed),
                company: company(ladder.light),
                floor,
                available: offered(),
                shared_relay: false,
            },
            Instant::now(),
        );
        match step {
            Step::Stay => (),
            Step::Lower(rate) => {
                layer.rate_hint.fetch_min(rate.max(1), Relaxed);
                layer.congested.store(true, Relaxed);
            }
            Step::Light => {
                if let Some(rate) = congested {
                    l.light.rate_hint.fetch_min(rate, Relaxed);
                }
                l.light.refresh.store(true, Release);
                next = Some(l.light.video.subscribe());
            }
            Step::Full => {
                if company(true) == 0 {
                    l.main.rate_hint.fetch_min(floor + 2, Relaxed);
                }
                l.main.refresh.store(true, Release);
                next = Some(l.main.video.subscribe());
            }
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
