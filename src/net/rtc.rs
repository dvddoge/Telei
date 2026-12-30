//! WebRTC is the screen transport. No TURN or protocol downgrade.
use super::*;
use webrtc::{
    api::{APIBuilder, setting_engine::SettingEngine},
    data_channel::{
        RTCDataChannel as Dc, data_channel_init::RTCDataChannelInit,
        data_channel_state::RTCDataChannelState,
    },
    ice_transport::ice_server::RTCIceServer,
    peer_connection::{
        RTCPeerConnection as Pc, configuration::RTCConfiguration,
        peer_connection_state::RTCPeerConnectionState as State,
        sdp::session_description::RTCSessionDescription as Desc,
    },
};
mod media;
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
impl Wire {
    async fn new(stun: bool) -> Result<Self> {
        let mut settings = SettingEngine::default();
        settings.set_include_loopback_candidate(!stun);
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
        let (ctrl, control) = channel(&pc, 0, "control", 256).await?;
        let (video, frames) = channel(&pc, 1, "screen", 64).await?;
        let (audio, sound) = channel(&pc, 2, "audio", 16).await?;
        Ok(Self {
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
        let _ = timeout(Duration::from_secs(6), done.recv()).await;
        let d = self.pc.local_description().await.context(DIRECT)?;
        ensure!(
            d.sdp.contains("a=candidate:"),
            "Nenhuma interface de rede disponível para WebRTC."
        );
        Ok(d)
    }
    async fn ready(&self) -> Result<()> {
        timeout(JOIN, async {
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
        .context(DIRECT)?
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
    let mut signal = connect(i).await?;
    *l.invite.lock().unwrap() = i.text()?;
    *l.fingerprint.lock().unwrap() = short(key.id());
    let mut beat = tokio::time::interval(Duration::from_secs(20));
    let mut status = tokio::time::interval(Duration::from_millis(500));
    let mut jobs = tokio::task::JoinSet::new();
    let mut seen = std::collections::HashSet::new();
    let (tx, mut rx) = mpsc::channel(8);
    loop {
        tokio::select! {
            _=beat.tick()=>signal.heartbeat().await?,
            _=status.tick()=>{
                let room=l.room.lock().unwrap();
                *l.link.lock().unwrap()=match room.peers.as_slice(){
                    []=>"WebRTC · aguardando".to_owned(),
                    [p]=>p.link.clone(),
                    peers=>format!("WebRTC · {} diretas",peers.len())
                };
            }
            Some(v)=rx.recv()=>signal.broadcast(v).await?,
            Some(_)=jobs.join_next(),if !jobs.is_empty()=>(),
            msg=signal.next(&key,i)=>{
                let (from,offer)=msg?;
                if jobs.len()>=8 || seen.len()>=4096 || !seen.insert(from){continue}
                let id=seen.len() as u64;
                let (key,tx,l)=(key.clone(),tx.clone(),l.clone());
                jobs.spawn(async move{
                    let mut wire=Wire::new(!cfg!(feature="local-test")).await?;
                    let result=async{
                        wire.pc.set_remote_description(offer).await?;
                        let answer=wire.local(false).await?;
                        tx.send(key.seal(from,i,&answer)?).await?;
                        wire.ready().await?;
                        media::serve(&l,&mut wire,display,id,short(from)).await
                    }.await;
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
    let mut wire = match negotiate(&l, i).await {
        Ok(wire) => wire,
        Err(_) if !l.done() => {
            *l.link.lock().unwrap() = "WebRTC · tentando outra rota direta…".into();
            sleep(Duration::from_millis(500)).await;
            negotiate(&l, i).await?
        }
        Err(e) => return Err(e),
    };
    let result = media::watch(&l, &mut wire, name).await;
    let _ = wire.pc.close().await;
    result
}

// Each offer needs a fresh identity because the host rejects replayed offers.
async fn negotiate(l: &Live, i: Invite) -> Result<Wire> {
    let key = Identity::new();
    *l.fingerprint.lock().unwrap() = short(key.id());
    let wire = Wire::new(!cfg!(feature = "local-test")).await?;
    let result = async {
        let offer = wire.local(true).await?;
        let mut signal = connect(i).await?;
        signal.broadcast(key.seal(i.host(), i, &offer)?).await?;
        let (_, answer) = timeout(JOIN, signal.next(&key, i))
            .await
            .context("Sem resposta WebRTC. Verifique se a transmissão continua ativa.")??;
        drop(signal);
        wire.pc.set_remote_description(answer).await?;
        wire.ready().await
    }
    .await;
    if let Err(e) = result {
        let _ = wire.pc.close().await;
        return Err(e);
    }
    Ok(wire)
}
