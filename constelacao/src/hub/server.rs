use super::{state::State, *};
use anyhow::bail;
use iroh::endpoint::Connection;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::{
    sync::{Semaphore, mpsc, oneshot, watch},
    time::timeout,
};

pub struct Server {
    tickets: mpsc::Receiver<Result<String, String>>,
    _stop: oneshot::Sender<()>,
}

impl Server {
    pub fn start() -> Result<Self> {
        Self::open(storage::directory()?)
    }

    pub(super) fn open(dir: PathBuf) -> Result<Self> {
        let guard = storage::lock(&dir.join("server.lock"))?;
        let (key, code) = storage::identity(&dir.join("server.key"), true)?;
        let (publish, tickets) = mpsc::channel(4);
        let (stop, cancel) = oneshot::channel();
        let rt = runtime()?;
        let worker = std::thread::Builder::new()
            .name("telei-social".into())
            .spawn(move || {
                let _guard = guard;
                let result = rt.block_on(async {
                    let state = State::open(dir.join("social-v1.db"))?;
                    let ep = endpoint(key, true).await?;
                    let result = tokio::select! {
                        r=listen(&ep,code,state,&publish)=>r,
                        _=cancel=>Ok(()),
                    };
                    let _ = timeout(Duration::from_secs(2), ep.close()).await;
                    result
                });
                if let Err(e) = result {
                    let _ = publish.try_send(Err(e.to_string()));
                }
                drop(rt);
            })?;
        telei::session::track_worker(worker);
        Ok(Self {
            tickets,
            _stop: stop,
        })
    }

    pub fn poll(&mut self) -> Option<Result<String, String>> {
        self.tickets.try_recv().ok()
    }
}

struct Hub {
    code: [u8; 24],
    state: Mutex<State>,
    updates: watch::Sender<()>,
}

async fn listen(
    ep: &Endpoint,
    code: [u8; 24],
    state: State,
    publish: &mpsc::Sender<Result<String, String>>,
) -> Result<()> {
    let hub = Arc::new(Hub {
        code,
        state: Mutex::new(state),
        updates: watch::channel(()).0,
    });
    let permits = Arc::new(Semaphore::new(132));
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let mut last = String::new();
    let start = Instant::now();
    loop {
        tokio::select! {
            _=tick.tick()=>{
                let addr=ep.addr();
                if addr.addrs.is_empty() || (!cfg!(test) && addr.relay_urls().next().is_none() && start.elapsed()<Duration::from_secs(4)){continue}
                let addrs=addr.relay_urls().cloned().map(TransportAddr::Relay)
                    .chain(addr.ip_addrs().copied().map(TransportAddr::Ip)).take(16);
                let ticket=Ticket{addr:EndpointAddr::from_parts(ep.id(),addrs),code}.encode()?;
                if ticket!=last && publish.try_send(Ok(ticket.clone())).is_ok(){ last=ticket; }
            }
            incoming=ep.accept()=>{
                let Some(incoming)=incoming else{bail!("Servidor encerrado")};
                let Ok(permit)=permits.clone().try_acquire_owned() else{incoming.refuse();continue};
                let hub=hub.clone();
                tokio::spawn(async move{
                    let _permit=permit;
                    if let Ok(Ok(c))=timeout(IDLE,async{incoming.await}).await{
                        let _=serve(&c,&hub).await;
                        c.close(0u32.into(),b"closed");
                    }
                });
            }
        }
    }
}

async fn serve(c: &Connection, hub: &Hub) -> Result<()> {
    let (mut tx, mut rx) = timeout(IDLE, c.accept_bi()).await??;
    let login: Login = timeout(IDLE, read(&mut rx, REQUEST)).await??;
    ensure!(login.code == hub.code, "Código inválido");
    let result = {
        let mut state = hub.state.lock().unwrap();
        state.login(c.remote_id(), login.register).inspect(|id| {
            state.sessions.insert(*id, c.clone());
        })
    };
    let me = match result {
        Ok(id) => id,
        Err(e) => {
            write(&mut tx, &Event::Error(e.to_string()), SNAPSHOT).await?;
            tx.finish()?;
            let _ = timeout(Duration::from_secs(2), tx.stopped()).await;
            return Ok(());
        }
    };
    let (errors, mut failures) = mpsc::channel(8);
    let mut updates = hub.updates.subscribe();
    hub.updates.send_replace(());
    let mut tick = tokio::time::interval(PING);
    let outgoing = async {
        let mut previous = Vec::new();
        loop {
            let event = tokio::select! {
                _=updates.changed()=>{
                    let view=hub.state.lock().unwrap().view(me);
                    Event::Update(Box::new(view))
                }
                Some(error)=failures.recv()=>Event::Error(error),
                _=tick.tick()=>Event::Ping,
            };
            // A private exchange should not retransmit other users' histories.
            let data = postcard::to_allocvec(&event)?;
            if previous == data {
                continue;
            }
            write_frame(&mut tx, &data, SNAPSHOT).await?;
            if matches!(event, Event::Update(_)) {
                previous = data;
            }
        }
        #[allow(unreachable_code)]
        Ok::<(), anyhow::Error>(())
    };
    let incoming = async {
        let mut limit = Limit::new(24);
        loop {
            let cmd: Option<Command> = timeout(IDLE, read(&mut rx, REQUEST)).await??;
            limit.check()?;
            if let Some(cmd) = cmd {
                let result = hub.state.lock().unwrap().apply(me, cmd);
                if let Err(e) = result {
                    errors.try_send(e.to_string())?;
                } else {
                    hub.updates.send_replace(());
                }
            }
        }
        #[allow(unreachable_code)]
        Ok::<(), anyhow::Error>(())
    };
    let result = tokio::select! {
        r=incoming=>r,r=outgoing=>r,r=relay_voice(c,hub,me)=>r
    };
    hub.state.lock().unwrap().logout(me);
    hub.updates.send_replace(());
    result
}

async fn relay_voice(c: &Connection, hub: &Hub, me: u64) -> Result<()> {
    let mut limit = Limit::new(250);
    loop {
        let frame = c.read_datagram().await?;
        limit.check()?;
        ensure!((1..=VOICE).contains(&frame.len()));
        let mut payload = Vec::with_capacity(frame.len() + 8);
        payload.extend_from_slice(&me.to_be_bytes());
        payload.extend_from_slice(&frame);
        let state = hub.state.lock().unwrap();
        for id in state.calls.recipients(me, &frame) {
            if let Some(peer) = state.sessions.get(&id) {
                let _ = peer.send_datagram(payload.clone().into());
            }
        }
    }
}

struct Limit {
    start: Instant,
    count: u32,
    max: u32,
}
impl Limit {
    fn new(max: u32) -> Self {
        Self {
            start: Instant::now(),
            count: 0,
            max,
        }
    }
    fn check(&mut self) -> Result<()> {
        if self.start.elapsed() >= Duration::from_secs(1) {
            self.start = Instant::now();
            self.count = 0;
        }
        self.count += 1;
        ensure!(self.count <= self.max, "Limite de envio excedido");
        Ok(())
    }
}
