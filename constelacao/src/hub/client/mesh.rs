//! Supabase only distributes call membership. Fresh Iroh identities per join.
//! Production accepts only built-in relay URLs from the roster.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use tokio::task::JoinSet;
const PROTOCOL: &[u8] = b"telei/voice/1";
type Roster = BTreeMap<iroh::EndpointId, (u64, EndpointAddr)>;
#[derive(Default)]
struct Routes {
    generation: Option<u64>,
    active: BTreeMap<iroh::EndpointId, Connection>,
}
#[derive(Clone, Default)]
pub(super) struct Links(Arc<Mutex<Routes>>);
impl Links {
    pub(super) fn send(&self, bytes: &[u8]) {
        let routes = self.0.lock().unwrap();
        if bytes.len() < 8
            || Some(u64::from_le_bytes(bytes[..8].try_into().unwrap())) != routes.generation
        {
            return;
        }
        for c in routes.active.values() {
            let _ = c.send_datagram(bytes.to_vec().into());
        }
    }
    fn reset(&self) {
        let mut routes = self.0.lock().unwrap();
        for c in routes.active.values() {
            c.close(0u32.into(), b"left");
        }
        *routes = Routes::default();
    }
}

pub(super) struct Mesh {
    ep: Endpoint,
    roster: watch::Sender<Roster>,
    links: Links,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Mesh {
    fn drop(&mut self) {
        self.task.abort();
        self.links.reset();
    }
}
impl Mesh {
    pub async fn start(
        links: Links,
        frames: mpsc::Sender<AudioFrame>,
        stage: comms::stage::Stage,
    ) -> Result<Self> {
        let ep = Endpoint::builder(presets::Minimal)
            .alpns(vec![PROTOCOL.to_vec()])
            .relay_mode(if cfg!(test) {
                RelayMode::Disabled
            } else {
                RelayMode::Default
            })
            .bind()
            .await?;
        if !cfg!(test) {
            timeout(Duration::from_secs(9), ep.online())
                .await
                .context("Não foi possível conectar à rede de voz.")?;
        }
        let (roster, rx) = watch::channel(Roster::new());
        let task = tokio::spawn(run(ep.clone(), links.clone(), frames, rx, stage));
        Ok(Self {
            ep,
            roster,
            links,
            task,
        })
    }
    pub fn ticket(&self) -> Result<String> {
        let a = self.ep.addr();
        let addr = if cfg!(test) {
            a
        } else {
            let relays = a.relay_urls().cloned().map(TransportAddr::Relay);
            EndpointAddr::from_parts(self.ep.id(), relays)
        };
        ensure!(!addr.addrs.is_empty(), "Sem endereço de voz");
        Ok(B64.encode(postcard::to_allocvec(&addr)?))
    }
    pub fn update(&self, token: u64, peers: Vec<(u64, String)>) {
        let mut list = Roster::new();
        let trusted = iroh::defaults::prod::default_relay_map().urls::<Vec<_>>();
        for (person, ticket) in peers {
            let Ok(data) = B64.decode(ticket) else {
                continue;
            };
            let Ok(addr) = postcard::from_bytes::<EndpointAddr>(&data) else {
                continue;
            };
            if addr.id == self.ep.id()
                || addr.addrs.is_empty()
                || addr.addrs.len() > 16
                || !addr.addrs.iter().all(|a| match a {
                    TransportAddr::Relay(r) => trusted.contains(r),
                    TransportAddr::Ip(_) => cfg!(test),
                    _ => false,
                })
            {
                continue;
            }
            list.insert(addr.id, (person, addr));
        }
        let mut routes = self.links.0.lock().unwrap();
        routes.generation = Some(token);
        routes.active.retain(|k, c| {
            let keep = list.contains_key(k);
            if !keep {
                c.close(0u32.into(), b"removed");
            }
            keep
        });
        self.roster.send_replace(list);
    }
}

async fn run(
    ep: Endpoint,
    links: Links,
    frames: mpsc::Sender<AudioFrame>,
    mut roster: watch::Receiver<Roster>,
    stage: comms::stage::Stage,
) {
    let mut handshakes = JoinSet::new();
    let mut readers = JoinSet::new();
    let mut pending = BTreeSet::new();
    let mut retry = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _=retry.tick()=>{},
            changed=roster.changed()=>if changed.is_err(){break},
            incoming=ep.accept()=>{
                let Some(inc)=incoming else{break};
                if handshakes.len()>=16 {inc.refuse();continue}
                handshakes.spawn(async move{
                    let conn=timeout(Duration::from_secs(6),async{inc.await}).await.ok().and_then(Result::ok);
                    (None,conn)
                });
                continue
            }
            Some(Ok((expected,conn)))=handshakes.join_next(),if !handshakes.is_empty()=>{
                if let Some(id)=expected{pending.remove(&id);}
                let Some(c):Option<Connection>=conn else{continue};
                let id=c.remote_id();
                let mut routes=links.0.lock().unwrap();
                let list=roster.borrow();
                let Some((person,_))=list.get(&id).filter(|_|(ep.id()<id)==expected.is_some() && !routes.active.contains_key(&id) && routes.generation.is_some()) else {
                    c.close(0u32.into(),b"denied");continue
                };
                let sender=*person;
                routes.active.insert(id,c.clone());
                let out=frames.clone();let stage=stage.clone();
                readers.spawn(async move{
                    while let Ok(bytes)=c.read_datagram().await{
                        if bytes.len()<=VOICE{stage.observe(sender,&bytes);let _=out.try_send((sender,bytes.to_vec()));}
                    }
                    (id,c.stable_id())
                });
                continue
            }
            Some(Ok((id,key)))=readers.join_next(),if !readers.is_empty()=>{
                let mut routes=links.0.lock().unwrap();
                if routes.active.get(&id).is_some_and(|c|c.stable_id()==key){routes.active.remove(&id);}
                continue
            }
        }
        let routes = links.0.lock().unwrap();
        for (&id, (_, addr)) in roster.borrow().iter() {
            if ep.id() >= id || routes.active.contains_key(&id) || !pending.insert(id) {
                continue;
            }
            let dest = addr.clone();
            let endpoint = ep.clone();
            handshakes.spawn(async move {
                let conn = timeout(Duration::from_secs(6), endpoint.connect(dest, PROTOCOL))
                    .await
                    .ok()
                    .and_then(Result::ok);
                (Some(id), conn)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn voice_requires_current_generation_and_membership() {
        let (tx, _) = mpsc::channel(4);
        let (ty, mut rx) = mpsc::channel(4);
        let a = Mesh::start(Links::default(), tx, Default::default())
            .await
            .unwrap();
        let stage = comms::stage::Stage::default();
        let b = Mesh::start(Links::default(), ty, stage.clone())
            .await
            .unwrap();
        a.update(5, vec![(2, b.ticket().unwrap())]);
        b.update(8, vec![(1, a.ticket().unwrap())]);
        let bytes = comms::stage::packet(5, false, Some("telei1-test")).unwrap();
        let packet = timeout(Duration::from_secs(10), async {
            loop {
                a.links.send(&bytes);
                if let Ok(p) = timeout(Duration::from_millis(100), rx.recv()).await {
                    break p.unwrap();
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(packet, (1, bytes.to_vec()));
        assert_eq!(
            stage.snapshot(1, 5),
            (false, Some("telei1-test".into()), 0.)
        );
        assert_eq!(stage.snapshot(1, 6), Default::default());
        a.links.send(&4u64.to_le_bytes());
        a.update(5, vec![]);
        a.links.send(&bytes);
        assert!(
            timeout(Duration::from_millis(300), rx.recv())
                .await
                .is_err()
        );
    }
}
