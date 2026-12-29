//! Only encrypted session descriptions cross Realtime. The invitation
//! travels over the existing call, never over the public Broadcast topic.
use super::*;
use crypto_box::{
    PublicKey, SalsaBox, SecretKey,
    aead::{Aead, AeadCore, OsRng},
};
#[cfg(not(feature = "local-test"))]
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
#[cfg(not(feature = "local-test"))]
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Invite {
    host: [u8; 32],
    room: [u8; 16],
    proof: [u8; 24],
}

impl Invite {
    pub(crate) fn parse(s: &str) -> Result<Self> {
        ensure!(s.len() == 96, "Convite WebRTC inválido");
        Ok(postcard::from_bytes(&B64.decode(s)?)?)
    }
    pub fn text(self) -> Result<String> {
        Ok(format!(
            "telei1-rtc1-{}",
            B64.encode(postcard::to_allocvec(&self)?)
        ))
    }
}

pub struct Identity(SecretKey);
impl Identity {
    pub fn new() -> Self {
        Self(SecretKey::generate(&mut OsRng))
    }
    pub fn id(&self) -> [u8; 32] {
        self.0.public_key().to_bytes()
    }
    pub fn invite(&self) -> Result<Invite> {
        let mut i = Invite {
            host: self.id(),
            room: [0; 16],
            proof: [0; 24],
        };
        getrandom::fill(&mut i.room).map_err(|_| anyhow!("Sala indisponível"))?;
        getrandom::fill(&mut i.proof).map_err(|_| anyhow!("Convite indisponível"))?;
        Ok(i)
    }
    pub fn seal(&self, to: [u8; 32], invite: Invite, desc: &Desc) -> Result<Value> {
        let cipher = SalsaBox::new(&PublicKey::from(to), &self.0);
        let nonce = SalsaBox::generate_nonce(&mut OsRng);
        let body = serde_json::to_vec(&(invite.proof, desc))?;
        let data = cipher
            .encrypt(&nonce, body.as_slice())
            .map_err(|_| anyhow!("Sinalização indisponível"))?;
        Ok(
            json!({"from":B64.encode(self.id()),"to":B64.encode(to),"nonce":B64.encode(nonce),"data":B64.encode(data)}),
        )
    }
    pub fn open(&self, v: &Value, i: Invite) -> Option<([u8; 32], Desc)> {
        if v["to"].as_str()? != B64.encode(self.id()) {
            return None;
        }
        let from: [u8; 32] = B64.decode(v["from"].as_str()?).ok()?.try_into().ok()?;
        if from == self.id() || (self.id() != i.host && from != i.host) {
            return None;
        }
        let nonce: [u8; 24] = B64.decode(v["nonce"].as_str()?).ok()?.try_into().ok()?;
        let data = v["data"].as_str()?;
        if data.len() > 65536 {
            return None;
        }
        let cipher = SalsaBox::new(&PublicKey::from(from), &self.0);
        let body = cipher
            .decrypt(&nonce.into(), B64.decode(data).ok()?.as_slice())
            .ok()?;
        let (proof, d): ([u8; 24], Desc) = serde_json::from_slice(&body).ok()?;
        (proof == i.proof).then_some((from, d))
    }
}

#[cfg(not(feature = "local-test"))]
pub struct Signal {
    ws: WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
    topic: String,
    seq: u64,
    last: Instant,
}
#[cfg(not(feature = "local-test"))]
impl Signal {
    pub async fn join(i: Invite) -> Result<Self> {
        let api =
            crate::supabase::Supabase::load()?.context("Configure o Supabase para usar WebRTC")?;
        let url = api.realtime_url()?;
        let (ws, _) = connect_async(url.as_str())
            .await
            .map_err(|_| anyhow!("Falha ao abrir o Supabase Realtime"))?;
        let topic = format!("realtime:telei-rtc-{}", B64.encode(i.room));
        let mut s = Self {
            ws,
            topic,
            seq: 0,
            last: Instant::now(),
        };
        s.send("phx_join",json!({"config":{"broadcast":{"self":false,"ack":false},"presence":{"enabled":false},"private":false}})).await?;
        loop {
            let v = s.read().await?;
            if v["event"] == "phx_reply" && v["ref"] == "1" {
                ensure!(
                    v["payload"]["status"] == "ok",
                    "O projeto não aceitou o canal Realtime"
                );
                return Ok(s);
            }
        }
    }
    async fn send(&mut self, event: &str, payload: Value) -> Result<()> {
        self.seq += 1;
        let topic = if event == "heartbeat" {
            "phoenix"
        } else {
            &self.topic
        };
        let v = json!({"topic":topic,"event":event,"payload":payload,"ref":self.seq.to_string(),"join_ref":"1"});
        timeout(
            Duration::from_secs(4),
            self.ws.send(Message::Text(v.to_string().into())),
        )
        .await??;
        Ok(())
    }
    pub async fn broadcast(&mut self, payload: Value) -> Result<()> {
        self.send(
            "broadcast",
            json!({"type":"broadcast","event":"rtc","payload":payload}),
        )
        .await
    }
    pub async fn heartbeat(&mut self) -> Result<()> {
        ensure!(
            self.last.elapsed() < Duration::from_secs(55),
            "Conexão Realtime interrompida"
        );
        self.send("heartbeat", json!({})).await
    }
    async fn read(&mut self) -> Result<Value> {
        loop {
            match self.ws.next().await.context("Realtime encerrado")?? {
                Message::Text(s) => {
                    ensure!(s.len() < 100000);
                    self.last = Instant::now();
                    let v: Value = serde_json::from_str(&s)?;
                    ensure!(
                        !matches!(v["event"].as_str(), Some("phx_error" | "phx_close")),
                        "Canal Realtime encerrado"
                    );
                    return Ok(v);
                }
                Message::Close(_) => bail!("Realtime desconectado"),
                _ => (),
            }
        }
    }
    pub async fn next(&mut self, id: &Identity, i: Invite) -> Result<([u8; 32], Desc)> {
        loop {
            let v = self.read().await?;
            if v["topic"] == self.topic
                && v["event"] == "broadcast"
                && v["payload"]["event"] == "rtc"
                && let Some(pair) = id.open(&v["payload"]["payload"], i)
            {
                return Ok(pair);
            }
        }
    }
}
impl Invite {
    pub fn host(self) -> [u8; 32] {
        self.host
    }
}
