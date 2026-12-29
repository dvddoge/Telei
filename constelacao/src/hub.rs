//! Small private social server. Iroh authenticates both endpoints. Each
//! account is bound to the client's public key, never to a name in a packet.
mod client;
mod server;
mod state;
mod storage;

pub use client::{Client, LoginAction, Status, Voice};
pub use server::Server;

use crate::comms;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use iroh::{
    Endpoint, EndpointAddr, RelayMode, SecretKey, TransportAddr,
    endpoint::{RecvStream, SendStream, presets},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::time::Duration;

const ALPN: &[u8] = b"telei/social/1";
const SNAPSHOT: usize = 4 * 1024 * 1024;
const REQUEST: usize = 8192;
const VOICE: usize = 1024;
const IDLE: Duration = Duration::from_secs(20);
const PING: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Presence {
    Online,
    Away,
    Offline,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub avatar: usize,
    pub status: String,
    pub presence: Presence,
}

pub(crate) fn validate_profile(name: &str, status: &str, avatar: usize) -> Result<()> {
    let name = name.trim();
    ensure!(
        !name.is_empty()
            && name.chars().count() <= 24
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || " ._-".contains(c)),
        "Use de 1 a 24 letras, números, espaços, pontos, traços ou sublinhados"
    );
    ensure!(
        avatar < 6 && status.chars().count() <= 96 && !status.chars().any(char::is_control),
        "Perfil inválido"
    );
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
pub struct View {
    pub me: u64,
    pub users: Vec<User>,
    pub friends: Vec<u64>,
    pub incoming: Vec<u64>,
    pub outgoing: Vec<u64>,
    pub chat: comms::View,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Command {
    Profile(String, String, usize),
    Away(bool),
    Request(u64),
    Accept(u64),
    Decline(u64),
    Cancel(u64),
    Chat(comms::Command),
}

#[derive(Serialize, Deserialize)]
struct Ticket {
    addr: EndpointAddr,
    code: [u8; 24],
}

impl Ticket {
    fn encode(&self) -> Result<String> {
        Ok(format!(
            "social1-{}",
            B64.encode(postcard::to_allocvec(self)?)
        ))
    }

    fn read(s: &str) -> Result<Self> {
        let raw = s
            .trim()
            .strip_prefix("social1-")
            .context("Cole o código social1- do servidor")?;
        ensure!(raw.len() <= 2048, "Código longo demais");
        let data = B64.decode(raw)?;
        let (ticket, rest) = postcard::take_from_bytes::<Self>(&data)?;
        ensure!(
            rest.is_empty() && (1..=16).contains(&ticket.addr.addrs.len()),
            "Código de servidor inválido"
        );
        let trusted = iroh::defaults::prod::default_relay_map().urls::<Vec<_>>();
        for addr in &ticket.addr.addrs {
            ensure!(
                match addr {
                    TransportAddr::Ip(ip) =>
                        !ip.ip().is_multicast() && !ip.ip().is_unspecified() && ip.port() != 0,
                    TransportAddr::Relay(r) => trusted.contains(r),
                    _ => false,
                },
                "Endereço do servidor inválido"
            );
        }
        Ok(ticket)
    }
}

#[derive(Serialize, Deserialize)]
struct Login {
    code: [u8; 24],
    register: Option<(String, usize)>,
}

#[derive(Serialize, Deserialize)]
enum Event {
    Update(Box<View>),
    Error(String),
    Ping,
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?)
}

async fn endpoint(key: SecretKey, server: bool) -> Result<Endpoint> {
    let mut builder = Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .relay_mode(if cfg!(test) {
            RelayMode::Disabled
        } else {
            RelayMode::Default
        });
    if server {
        builder = builder.alpns(vec![ALPN.to_owned()]);
    }
    Ok(builder.bind().await?)
}

async fn read<T: DeserializeOwned>(rx: &mut RecvStream, max: usize) -> Result<T> {
    let mut len = [0; 4];
    rx.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    ensure!((1..=max).contains(&len), "Mensagem inválida");
    let mut data = vec![0; len];
    rx.read_exact(&mut data).await?;
    let (value, rest) = postcard::take_from_bytes(&data)?;
    ensure!(rest.is_empty(), "Mensagem incompleta");
    Ok(value)
}

async fn write(tx: &mut SendStream, value: &impl Serialize, max: usize) -> Result<()> {
    write_frame(tx, &postcard::to_allocvec(value)?, max).await
}

async fn write_frame(tx: &mut SendStream, data: &[u8], max: usize) -> Result<()> {
    ensure!(data.len() <= max, "Mensagem grande demais");
    tokio::time::timeout(IDLE, async {
        tx.write_all(&(data.len() as u32).to_be_bytes()).await?;
        tx.write_all(data).await
    })
    .await??;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
