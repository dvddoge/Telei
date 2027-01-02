//! WebRTC is the screen transport. No TURN or protocol downgrade.
use super::*;
use webrtc::{
    api::{APIBuilder, setting_engine::SettingEngine},
    data_channel::{
        RTCDataChannel as Dc, data_channel_init::RTCDataChannelInit,
        data_channel_state::RTCDataChannelState,
    },
    ice_transport::{ice_candidate::RTCIceCandidateInit, ice_server::RTCIceServer},
    peer_connection::{
        RTCPeerConnection as Pc, configuration::RTCConfiguration,
        peer_connection_state::RTCPeerConnectionState as State,
        sdp::session_description::RTCSessionDescription as Desc,
    },
};
mod media;
mod trace;
use trace::Trace;
pub use trace::start_log;
mod signal;
#[cfg(test)]
mod tests;
use signal::Identity;
pub(crate) use signal::Invite;
#[cfg(not(feature = "local-test"))]
use signal::Signal;

// Integration tests use real WebRTC without contacting external services.
#[cfg(feature = "local-test")]
struct Signal(broadcast::Receiver<serde_json::Value>);
#[cfg(feature = "local-test")]
static LOCAL: std::sync::LazyLock<broadcast::Sender<serde_json::Value>> =
    std::sync::LazyLock::new(|| broadcast::channel(64).0);
#[cfg(feature = "local-test")]
impl Signal {
    async fn join(_: Invite) -> Result<Self> {
        Ok(Self(LOCAL.subscribe()))
    }
    async fn next(&mut self, key: &Identity, i: Invite) -> Result<([u8; 32], Desc)> {
        loop {
            if let Some(msg) = key.open(&self.0.recv().await?, i) {
                return Ok(msg);
            }
        }
    }
    async fn broadcast(&mut self, payload: serde_json::Value) -> Result<()> {
        LOCAL.send(payload)?;
        Ok(())
    }
    async fn heartbeat(&mut self) -> Result<()> {
        Ok(())
    }
}
use std::sync::atomic::AtomicU64;
use tokio::time::sleep;

pub(crate) enum Role {
    Host(Option<Display>),
    Guest(Invite, String),
}
const JOIN: Duration = Duration::from_secs(12);
const DIRECT: &str = "WebRTC sem rota direta. Verifique a rede dos dois computadores.";
pub(crate) fn start(l: Arc<Live>, role: Role) {
    spawn_media(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .enable_all()
            .build();
        let Ok(rt) = runtime else {
            l.fail("WebRTC indisponível");
            return;
        };
        *l.link.lock().unwrap() = "WebRTC · negociando…".into();
        let result = rt.block_on(async {
            tokio::select! {
                r=async{match role{
                    Role::Host(d)=>host(l.clone(),d).await,
                    Role::Guest(i,name)=>guest(l.clone(),i,name).await,
                }}=>r,
                _=async{while !l.done(){sleep(Duration::from_millis(40)).await}}=>Ok(())
            }
        });
        if let Err(e) = result {
            clear_guest(&l);
            l.fail(format!("WebRTC · {e}"));
        }
        rt.shutdown_timeout(Duration::from_millis(300));
    });
}

struct Wire {
    trace: Trace,
    pc: Pc,
    ctrl: Arc<Dc>,
    video: Arc<Dc>,
    audio: Arc<Dc>,
    control: mpsc::Receiver<Bytes>,
    frames: mpsc::Receiver<Bytes>,
    sound: mpsc::Receiver<Bytes>,
}
async fn channel(
    pc: &Pc,
    n: u16,
    name: &str,
    capacity: usize,
) -> Result<(Arc<Dc>, mpsc::Receiver<Bytes>)> {
    let dc = pc
        .create_data_channel(
            name,
            Some(RTCDataChannelInit {
                negotiated: Some(n),
                ordered: Some(n != 2),
                max_retransmits: (n == 2).then_some(0),
                ..Default::default()
            }),
        )
        .await?;
    let (tx, rx) = mpsc::channel(capacity);
    dc.on_message(Box::new(move |msg| {
        let tx = tx.clone();
        Box::pin(async move {
            if n == 2 {
                let _ = tx.try_send(msg.data);
            } else {
                let _ = tx.send(msg.data).await;
            }
        })
    }));
    Ok((dc, rx))
}
fn usable_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ![
        "vethernet",
        "wsl",
        "hyper-v",
        "docker",
        "virtualbox",
        "vbox",
        "vmware",
        "vmnet",
        "npcap",
    ]
    .iter()
    .any(|bad| lower.contains(bad))
}

/// `webrtc-util` returns an empty interface name on Windows, so `set_interface_filter`
/// never matches there. Query the real adapter friendly name, description and status
/// via `GetAdaptersAddresses` and exclude their IPs through `set_ip_filter`.
#[cfg(windows)]
fn blocked_local_ips() -> std::collections::HashSet<std::net::IpAddr> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    use windows::Win32::{
        Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS},
        NetworkManagement::{
            IpHelper::{
                GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
                GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
            },
            Ndis::IfOperStatusUp,
        },
        Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6},
    };

    let mut blocked = std::collections::HashSet::new();
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 16 * 1024u32;
    let mut buf = vec![0u8; size as usize];
    for _ in 0..4 {
        let rc = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                flags,
                None,
                Some(buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()),
                &mut size,
            )
        };
        if rc == ERROR_BUFFER_OVERFLOW.0 {
            buf.resize(size as usize, 0);
            continue;
        }
        if rc != ERROR_SUCCESS.0 {
            return blocked;
        }
        let mut ptr = buf.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while !ptr.is_null() {
            let adapter = unsafe { &*ptr };
            let friendly = unsafe { adapter.FriendlyName.to_string() }.unwrap_or_default();
            let desc = unsafe { adapter.Description.to_string() }.unwrap_or_default();
            let skip = adapter.OperStatus != IfOperStatusUp
                || !usable_interface(&friendly)
                || !usable_interface(&desc);
            if skip {
                let mut u = adapter.FirstUnicastAddress;
                while !u.is_null() {
                    let unicast = unsafe { &*u };
                    let sa = unicast.Address.lpSockaddr;
                    if !sa.is_null() {
                        let family = unsafe { (*sa).sa_family };
                        if family == AF_INET {
                            let s4 = unsafe { &*(sa.cast::<SOCKADDR_IN>()) };
                            let octets = unsafe { s4.sin_addr.S_un.S_addr }.to_ne_bytes();
                            blocked.insert(IpAddr::V4(Ipv4Addr::from(octets)));
                        } else if family == AF_INET6 {
                            let s6 = unsafe { &*(sa.cast::<SOCKADDR_IN6>()) };
                            let bytes = unsafe { s6.sin6_addr.u.Byte };
                            blocked.insert(IpAddr::V6(Ipv6Addr::from(bytes)));
                        }
                    }
                    u = unicast.Next;
                }
            }
            ptr = adapter.Next;
        }
        break;
    }
    blocked
}

#[cfg(not(windows))]
fn blocked_local_ips() -> std::collections::HashSet<std::net::IpAddr> {
    std::collections::HashSet::new()
}

async fn add_candidates_ordered(pc: &Pc, cands: Vec<RemoteCandidate>, local_v6: bool) {
    let mut host_added = false;
    for c in &cands {
        if c.srflx || (c.ipv6 && !local_v6) {
            continue;
        }
        host_added = true;
        let _ = pc
            .add_ice_candidate(RTCIceCandidateInit {
                candidate: c.line.clone(),
                ..Default::default()
            })
            .await;
    }
    // `webrtc-ice` spawns each `add_remote_candidate` onto the runtime and fires
    // an immediate connectivity check across the whole checklist. Let host tasks
    // finish before adding srflx so srflx keeps its full 7-request binding budget.
    if host_added && !cfg!(feature = "local-test") {
        sleep(Duration::from_millis(25)).await;
    }
    for c in cands {
        if !c.srflx || (c.ipv6 && !local_v6) {
            continue;
        }
        let _ = pc
            .add_ice_candidate(RTCIceCandidateInit {
                candidate: c.line,
                ..Default::default()
            })
            .await;
    }
}

struct RemoteCandidate {
    line: String,
    ipv6: bool,
    srflx: bool,
}

/// Strips `a=candidate:` lines from an incoming offer so the answerer does not
/// start burning `webrtc-ice`'s 7-request binding budget during local gathering
/// before the answer even reaches the guest.
fn strip_candidates(offer: &Desc) -> (Desc, Vec<RemoteCandidate>) {
    let mut clean = String::with_capacity(offer.sdp.len());
    let mut cands = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for raw in offer.sdp.split_inclusive('\n') {
        let trimmed = raw.trim();
        if let Some(cand) = trimmed.strip_prefix("a=candidate:") {
            let mut fields = cand.split_ascii_whitespace();
            let ip = fields
                .nth(4)
                .and_then(|s| s.parse::<std::net::IpAddr>().ok());
            let port = fields.next().and_then(|s| s.parse::<u16>().ok());
            let typ = fields.nth(1);
            if let (Some(ip), Some(port)) = (ip, port) {
                if seen.insert((ip, port)) {
                    cands.push(RemoteCandidate {
                        line: format!("candidate:{cand}"),
                        ipv6: ip.is_ipv6(),
                        srflx: typ == Some("srflx"),
                    });
                }
            } else if seen.insert((std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED), 0)) {
                cands.push(RemoteCandidate {
                    line: format!("candidate:{cand}"),
                    ipv6: false,
                    srflx: false,
                });
            }
            continue;
        }
        if trimmed == "a=end-of-candidates" {
            continue;
        }
        clean.push_str(raw);
    }
    // Add host candidates first and srflx last so srflx starts at binding_request_count = 0.
    cands.sort_by_key(|c| c.srflx);
    let mut stripped = offer.clone();
    stripped.sdp = clean;
    (stripped, cands)
}

fn sdp_has_ipv6(sdp: &str) -> bool {
    sdp.lines()
        .filter(|s| s.starts_with("a=candidate:"))
        .any(|line| {
            line.split_ascii_whitespace()
                .nth(4)
                .and_then(|s| s.parse::<std::net::IpAddr>().ok())
                .is_some_and(|ip| ip.is_ipv6())
        })
}

impl Wire {
    async fn new(stun: bool, trace: Trace) -> Result<Self> {
        let mut settings = SettingEngine::default();
        settings.set_include_loopback_candidate(!stun);
        if stun {
            settings.set_interface_filter(Box::new(usable_interface));
            let blocked = blocked_local_ips();
            if !blocked.is_empty() {
                settings.set_ip_filter(Box::new(move |ip| !blocked.contains(&ip)));
            }
        }
        let api = APIBuilder::new().with_setting_engine(settings).build();
        let pc = api
            .new_peer_connection(RTCConfiguration {
                ice_servers: if stun {
                    vec![RTCIceServer {
                        urls: vec![
                            "stun:stun.cloudflare.com:3478".into(),
                            "stun:stun.l.google.com:19302".into(),
                        ],
                        ..Default::default()
                    }]
                } else {
                    vec![]
                },
                ..Default::default()
            })
            .await?;
        trace.observe(&pc);
        let (ctrl, control) = channel(&pc, 0, "control", 256).await?;
        let (video, frames) = channel(&pc, 1, "screen", 64).await?;
        let (audio, sound) = channel(&pc, 2, "audio", 16).await?;
        Ok(Self {
            trace,
            pc,
            ctrl,
            video,
            audio,
            control,
            frames,
            sound,
        })
    }
    async fn local(&self, offer: bool) -> Result<Desc> {
        let d = if offer {
            self.pc.create_offer(None).await?
        } else {
            self.pc.create_answer(None).await?
        };
        let mut done = self.pc.gathering_complete_promise().await;
        self.pc.set_local_description(d).await?;
        let gathered = timeout(Duration::from_secs(6), done.recv()).await;
        self.trace.event(if gathered.is_ok() {
            "coleta=concluida"
        } else {
            "coleta=timeout"
        });
        let d = self.pc.local_description().await.context(DIRECT)?;
        self.trace.candidates("local", &d);
        ensure!(
            d.sdp.contains("a=candidate:"),
            "Nenhuma interface de rede disponível para WebRTC."
        );
        Ok(d)
    }
    async fn ready(&self) -> Result<()> {
        let outcome = timeout(JOIN, async {
            while [&self.ctrl, &self.video, &self.audio]
                .iter()
                .any(|d| d.ready_state() != RTCDataChannelState::Open)
            {
                ensure!(
                    !matches!(self.pc.connection_state(), State::Closed | State::Failed),
                    DIRECT
                );
                sleep(Duration::from_millis(20)).await;
            }
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context(DIRECT)
        .and_then(|r| r);
        self.trace.event(if outcome.is_ok() {
            "canais=abertos"
        } else if matches!(self.pc.connection_state(), State::Closed | State::Failed) {
            "canais=falha"
        } else {
            "canais=timeout"
        });
        self.trace.snapshot(self).await;
        outcome
    }
}

fn short(key: [u8; 32]) -> String {
    B64.encode(key)[..10].to_owned()
}
async fn connect(i: Invite) -> Result<Signal> {
    timeout(JOIN, Signal::join(i))
        .await
        .context("Tempo esgotado no Supabase Realtime")?
}

async fn host(l: Arc<Live>, display: Option<Display>) -> Result<()> {
    let key = Arc::new(Identity::new());
    let i = key.invite()?;
    let host_trace = Trace::new("sala", 1);
    let mut signal = host_trace.step("supabase", connect(i).await)?;
    *l.invite.lock().unwrap() = i.text()?;
    *l.fingerprint.lock().unwrap() = short(key.id());
    let mut beat = tokio::time::interval(Duration::from_secs(20));
    let mut status = tokio::time::interval(Duration::from_millis(500));
    let mut jobs = tokio::task::JoinSet::new();
    let mut seen = std::collections::HashSet::new();
    let (tx, mut rx) =
        mpsc::channel::<(Trace, serde_json::Value, tokio::sync::oneshot::Sender<()>)>(8);
    loop {
        tokio::select! {
            _=beat.tick()=>signal.heartbeat().await.inspect_err(|_|host_trace.event("heartbeat=falha"))?,
            _=status.tick()=>{
                let room=l.room.lock().unwrap();
                *l.link.lock().unwrap()=match room.peers.as_slice(){
                    []=>"WebRTC · aguardando".to_owned(),
                    [p]=>p.link.clone(),
                    peers=>format!("WebRTC · {} diretas",peers.len())
                };
            }
            Some((trace,v,sent))=rx.recv()=>{
                trace.step("resposta_enviada",signal.broadcast(v).await)?;
                let _=sent.send(());
            }
            Some(_)=jobs.join_next(),if !jobs.is_empty()=>(),
            msg=signal.next(&key,i)=>{
                let (from,offer)=host_trace.step("oferta_recebida",msg)?;
                if jobs.len()>=8 || seen.len()>=4096 || !seen.insert(from){host_trace.event("oferta_ignorada=limite_ou_repeticao");continue}
                let id=seen.len() as u64;
                let (key,tx,l)=(key.clone(),tx.clone(),l.clone());
                jobs.spawn(async move{
                    let trace=Trace::new("transmissor",id);
                    trace.candidates("remoto",&offer);
                    let mut wire=trace.step("criar_peer",Wire::new(!cfg!(feature="local-test"),trace).await)?;
                    let result=async{
                        let (clean_offer, remote_cands) = strip_candidates(&offer);
                        trace.step("aceitar_oferta",wire.pc.set_remote_description(clean_offer).await)?;
                        let answer=trace.step("criar_resposta",wire.local(false).await)?;
                        let local_v6 = sdp_has_ipv6(&answer.sdp);
                        let (sent_tx, sent_rx) = tokio::sync::oneshot::channel();
                        tx.send((trace,key.seal(from,i,&answer)?,sent_tx)).await?;
                        let _ = sent_rx.await;
                        // Let the signaling server deliver our answer before starting
                        // ICE checks so both NATs punch simultaneously.
                        if !cfg!(feature="local-test") {
                            sleep(Duration::from_millis(100)).await;
                        }
                        add_candidates_ordered(&wire.pc, remote_cands, local_v6).await;
                        wire.ready().await?;
                        media::serve(&l,&mut wire,display,id,short(from)).await
                    }.await;
                    trace.event(if result.is_err() {"fim=falha"} else {"fim=normal"});
                    l.room.lock().unwrap().remove(id);
                    let _=wire.pc.close().await;
                    result
                });
            }
        }
    }
}
async fn guest(l: Arc<Live>, i: Invite, name: String) -> Result<()> {
    // Retry only negotiation. Never reconnect an established control session.
    let mut wire = match negotiate(&l, i, 1).await {
        Ok(wire) => wire,
        Err(_) if !l.done() => {
            *l.link.lock().unwrap() = "WebRTC · tentando outra rota direta…".into();
            sleep(Duration::from_millis(500)).await;
            negotiate(&l, i, 2).await?
        }
        Err(e) => return Err(e),
    };
    let result = media::watch(&l, &mut wire, name).await;
    wire.trace.event(if result.is_err() {
        "midia=falha"
    } else {
        "fim=normal"
    });
    let _ = wire.pc.close().await;
    result
}

// Each offer needs a fresh identity because the host rejects replayed offers.
async fn negotiate(l: &Live, i: Invite, attempt: u64) -> Result<Wire> {
    let trace = Trace::new("espectador", attempt);
    let key = Identity::new();
    *l.fingerprint.lock().unwrap() = short(key.id());
    let wire = trace.step(
        "criar_peer",
        Wire::new(!cfg!(feature = "local-test"), trace).await,
    )?;
    let result = async {
        let offer = trace.step("criar_oferta", wire.local(true).await)?;
        let local_v6 = sdp_has_ipv6(&offer.sdp);
        let mut signal = trace.step("supabase", connect(i).await)?;
        trace.step(
            "oferta_enviada",
            signal.broadcast(key.seal(i.host(), i, &offer)?).await,
        )?;
        let response = timeout(JOIN, signal.next(&key, i))
            .await
            .inspect_err(|_| trace.event("resposta=timeout"))
            .context("Sem resposta WebRTC. Verifique se a transmissão continua ativa.")?;
        let (_, answer) = trace.step("resposta_recebida", response)?;
        trace.candidates("remoto", &answer);
        drop(signal);
        let (clean_answer, remote_cands) = strip_candidates(&answer);
        trace.step(
            "aceitar_resposta",
            wire.pc.set_remote_description(clean_answer).await,
        )?;
        // On retry, stagger slightly in case the host's answer transit took longer.
        if attempt > 1 && !cfg!(feature = "local-test") {
            sleep(Duration::from_millis(150)).await;
        }
        add_candidates_ordered(&wire.pc, remote_cands, local_v6).await;
        wire.ready().await
    }
    .await;
    if let Err(e) = result {
        let _ = wire.pc.close().await;
        return Err(e);
    }
    Ok(wire)
}
