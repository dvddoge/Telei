use super::*;
mod hosted;
pub use hosted::LoginAction;
mod mesh;
use iroh::endpoint::Connection;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    ConfirmEmail,
    Connecting,
    Online,
    Retrying,
    Closed,
}

type AudioFrame = (u64, Vec<u8>);

#[derive(Clone)]
pub struct Voice {
    pub stage: comms::stage::Stage,
    link: Arc<Mutex<Option<Connection>>>,
    peers: mesh::Links,
    received: Arc<Mutex<mpsc::Receiver<AudioFrame>>>,
}

impl Voice {
    pub fn send(&self, bytes: Vec<u8>) {
        if !(1..=VOICE).contains(&bytes.len()) {
            return;
        }
        self.peers.send(&bytes);
        if let Some(c) = self.link.lock().unwrap().as_ref() {
            let _ = c.send_datagram(bytes.into());
        }
    }

    pub fn recv(&self) -> Option<AudioFrame> {
        self.received.lock().unwrap().try_recv().ok()
    }

    pub fn discard_pending(&self) {
        let mut queue = self.received.lock().unwrap();
        for _ in 0..queue.len() {
            let _ = queue.try_recv();
        }
    }
}

pub struct Client {
    commands: mpsc::Sender<Command>,
    directory: Option<watch::Sender<String>>,
    status: watch::Receiver<Status>,
    errors: mpsc::Receiver<String>,
    view: Arc<Mutex<Option<View>>>,
    audio: Voice,
    saved: Option<Arc<storage::SessionFile>>,
    _stop: oneshot::Sender<()>,
}

impl Client {
    pub fn connect(
        ticket: String,
        account: String,
        register: Option<(String, usize)>,
    ) -> Result<Self> {
        Self::open(storage::directory()?, ticket, account, register)
    }

    pub(super) fn open(
        dir: PathBuf,
        ticket: String,
        account: String,
        register: Option<(String, usize)>,
    ) -> Result<Self> {
        let ticket = Ticket::read(&ticket).context("Código social inválido")?;
        let account = account.trim().to_lowercase();
        ensure!(
            (1..=24).contains(&account.len())
                && account
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)),
            "Identificador local de 1 a 24 caracteres sem acentos, usando letras, números, - ou _"
        );
        let path = dir.join(format!("user-{}-{account}.key", ticket.addr.id));
        let guard = storage::lock(&path.with_extension("lock"))?;
        let (key, _) = storage::identity(&path, register.is_some())?;
        let (commands, rx) = mpsc::channel(32);
        let (state, status) = watch::channel(Status::Connecting);
        let (tx, errors) = mpsc::channel(8);
        let (stop, cancel) = oneshot::channel();
        let (frames, received) = mpsc::channel(32);
        let audio = Voice {
            stage: Default::default(),
            link: Arc::default(),
            peers: Default::default(),
            received: Arc::new(Mutex::new(received)),
        };
        let view = Arc::default();
        let mut session = Session {
            commands: rx,
            status: state,
            errors: tx,
            frames,
            view: Arc::clone(&view),
            audio: audio.clone(),
            login: Login {
                code: ticket.code,
                register,
            },
        };
        let rt = runtime()?;
        let worker = std::thread::Builder::new()
            .name("telei-conta".into())
            .spawn(move || {
                let _guard = guard;
                let result = rt.block_on(async {
                    let ep = endpoint(key, false).await?;
                    let result = tokio::select! {
                        _=cancel=>Ok(()),
                        result=session.run(&ep,ticket.addr)=>result,
                    };
                    session.audio.link.lock().unwrap().take();
                    let _ = timeout(Duration::from_secs(2), ep.close()).await;
                    result
                });
                if let Err(e) = result {
                    let _ = session.errors.try_send(e.to_string());
                }
                session.status.send_replace(Status::Closed);
            })?;
        telei::session::track_worker(worker);
        Ok(Self {
            commands,
            status,
            errors,
            audio,
            view,
            directory: None,
            saved: None,
            _stop: stop,
        })
    }

    pub fn status(&self) -> Status {
        *self.status.borrow()
    }

    pub fn audio(&self) -> Voice {
        self.audio.clone()
    }

    pub fn send(&self, command: Command) -> Result<(), String> {
        if self.status() != Status::Online {
            return Err("Aguarde a conexão com o servidor".into());
        }
        self.commands
            .try_send(command)
            .map_err(|_| "Fila cheia. Tente novamente".into())
    }

    pub fn poll(&mut self) -> Option<Result<View, String>> {
        if let Ok(e) = self.errors.try_recv() {
            return Some(Err(e));
        }
        self.view.lock().unwrap().take().map(Ok)
    }
}

struct Session {
    commands: mpsc::Receiver<Command>,
    status: watch::Sender<Status>,
    errors: mpsc::Sender<String>,
    frames: mpsc::Sender<AudioFrame>,
    view: Arc<Mutex<Option<View>>>,
    audio: Voice,
    login: Login,
}

impl Session {
    async fn run(&mut self, ep: &Endpoint, addr: EndpointAddr) -> Result<()> {
        let mut retries = 0;
        loop {
            let mut first = true;
            let result = self.connect_once(ep, addr.clone(), &mut first).await;
            self.audio.link.lock().unwrap().take();
            if result.is_ok() {
                return Ok(());
            }
            if !first {
                retries = 0;
            }
            retries += 1;
            if retries >= 5 {
                anyhow::bail!("Servidor indisponível. Confira a rede e o código social.")
            }
            self.status.send_replace(Status::Retrying);
            self.view.lock().unwrap().take();
            while self.audio.recv().is_some() {}
            tokio::time::sleep(Duration::from_secs(retries)).await;
            // Avoid replaying old writes, including call joins, after reconnect.
            while self.commands.try_recv().is_ok() {}
        }
    }

    async fn connect_once(
        &mut self,
        ep: &Endpoint,
        addr: EndpointAddr,
        first: &mut bool,
    ) -> Result<()> {
        let c = timeout(IDLE, ep.connect(addr, ALPN)).await??;
        let (mut tx, mut rx) = timeout(IDLE, c.open_bi()).await??;
        write(&mut tx, &self.login, REQUEST).await?;
        let send = async {
            let mut tick = tokio::time::interval(PING);
            loop {
                let command = tokio::select! {
                    cmd=self.commands.recv()=>if cmd.is_none(){return Ok(())}else{cmd},
                    _=tick.tick()=>None
                };
                write(&mut tx, &command, REQUEST).await?;
            }
        };
        let receive = async {
            loop {
                match timeout(IDLE, read(&mut rx, SNAPSHOT)).await?? {
                    Event::Update(view) => {
                        ensure!(
                            view.users.iter().all(|u| u.avatar < 6)
                                && view.users.iter().any(|u| u.id == view.me),
                            "Perfil inválido"
                        );
                        if *first {
                            *first = false;
                            self.login.register = None;
                            *self.audio.link.lock().unwrap() = Some(c.clone());
                            self.status.send_replace(Status::Online);
                        }
                        *self.view.lock().unwrap() = Some(*view);
                    }
                    Event::Error(e) => {
                        let _ = self.errors.try_send(e);
                        if *first {
                            return Ok(());
                        }
                    }
                    Event::Ping => {}
                }
            }
        };
        let audio = async {
            loop {
                let frame = c.read_datagram().await?;
                ensure!((9..=VOICE + 8).contains(&frame.len()));
                let sender = u64::from_be_bytes(frame[..8].try_into()?);
                self.audio.stage.observe(sender, &frame[8..]);
                let _ = self.frames.try_send((sender, frame[8..].to_vec()));
            }
            #[allow(unreachable_code)]
            Ok::<(), anyhow::Error>(())
        };
        let result = tokio::select! {r=send=>r,r=receive=>r,r=audio=>r};
        c.close(0u32.into(), b"logout");
        result
    }
}
