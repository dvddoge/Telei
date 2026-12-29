//! Supabase transport for the existing online shell.
use super::*;
use comms::{Command as Chat, Room};
use mesh::Mesh;
use serde_json::{Value, json};
use telei::supabase::{SocialSession, Supabase};

pub enum LoginAction {
    Password(String, Option<(String, usize)>),
    Confirm(String),
    Resend,
    Restore,
}

fn cancelled(rx: &mut oneshot::Receiver<()>) -> bool {
    !matches!(rx.try_recv(), Err(oneshot::error::TryRecvError::Empty))
}

impl Client {
    pub fn has_saved_session() -> bool {
        storage::SessionFile::path().is_ok_and(|p| p.is_file())
    }

    pub fn cancel_login(&self) -> Result<()> {
        if let Some(file) = &self.saved {
            file.cancel_login()?;
        }
        Ok(())
    }

    pub fn forget_saved(&self) -> Result<()> {
        if let Some(file) = &self.saved {
            file.forget()?;
        }
        Ok(())
    }

    pub fn clear_offline_session() -> Result<()> {
        storage::SessionFile::open(storage::SessionFile::path()?, "")?.forget()
    }

    pub fn hosted(email: String, action: LoginAction, remember: bool) -> Result<Self> {
        let restore = matches!(action, LoginAction::Restore);
        ensure!(restore || email.trim().contains('@'), "Informe seu e-mail.");
        if let LoginAction::Password(password, register) = &action {
            ensure!(!password.is_empty(), "Informe a senha.");
            if let Some((name, avatar)) = register {
                validate_profile(name, "", *avatar)?;
                ensure!(
                    password.chars().count() >= 8,
                    "Escolha uma senha com pelo menos 8 caracteres."
                );
            }
        }
        let api =
            Supabase::load()?.context("Este instalador veio sem a configuração da conta. Peça o instalador completo a quem enviou.")?;
        let remember = remember || restore;
        let saved =
            if !matches!(action, LoginAction::Resend) && (remember || Self::has_saved_session()) {
                Some(Arc::new(storage::SessionFile::open(
                    storage::SessionFile::path()?,
                    api.project_url(),
                )?))
            } else {
                None
            };
        let store = saved.clone();
        let (commands, rx) = mpsc::channel(32);
        let (state, status) = watch::channel(Status::Connecting);
        let (tx, errors) = mpsc::channel(8);
        let (stop, mut cancel) = oneshot::channel();
        let (directory, search) = watch::channel(String::new());
        let (frames, received) = mpsc::channel(64);
        let audio = Voice {
            stage: Default::default(),
            link: Arc::default(),
            received: Arc::new(Mutex::new(received)),
            peers: Default::default(),
        };
        let view = Arc::default();
        let mut worker = Hosted {
            commands: rx,
            search,
            state,
            errors: tx,
            frames,
            view: Arc::clone(&view),
            links: audio.peers.clone(),
            stage: audio.stage.clone(),
        };
        let rt = runtime()?;
        let worker = std::thread::Builder::new()
            .name("telei-supabase".into())
            .spawn(move || {
                let result = rt.block_on(async {
                    let session = match action {
                        LoginAction::Password(password, register) => {
                            SocialSession::connect(api, email, password, register).await?
                        }
                        LoginAction::Confirm(code) => {
                            Some(SocialSession::verify_signup(api, &email, &code).await?)
                        }
                        LoginAction::Restore => {
                            let refresh = store.as_ref().context("Sessão ausente.")?.read()?;
                            let mut retries = 0;
                            loop {
                                if cancelled(&mut cancel) {
                                    return Ok(());
                                }
                                match SocialSession::restore(api.clone(), &refresh).await {
                                    Ok(auth) => break Some(auth),
                                    Err(e) if SocialSession::network_error(&e) && retries < 3 => {
                                        worker.state.send_replace(Status::Retrying);
                                        tokio::select! {
                                            _ = &mut cancel => return Ok(()),
                                            _ = tokio::time::sleep(Duration::from_secs(1 << retries)) => {}
                                        }
                                        retries += 1;
                                    }
                                    Err(e) => return Err(e),
                                }
                            }
                        }
                        LoginAction::Resend => {
                            SocialSession::resend_signup(api, &email).await?;
                            None
                        }
                    };
                    let Some(mut auth) = session else {
                        worker.state.send_replace(Status::ConfirmEmail);
                        return Ok(());
                    };
                    if !restore && cancelled(&mut cancel) {
                        let _ = timeout(Duration::from_secs(3), auth.logout()).await;
                        return Ok(());
                    }
                    if let Some(file) = &store {
                        if remember {
                            let file = file.clone();
                            auth.remember(move |refresh| file.save(refresh))?;
                        } else {
                            file.forget()?;
                        }
                    }
                    let result = tokio::select! {
                        _=cancel=>Ok(()),
                        result=worker.run(&mut auth)=>result,
                    };
                    if remember && store.as_ref().is_some_and(|s| !s.forgotten()) {
                        let _ = timeout(Duration::from_secs(2), auth.disconnect()).await;
                    } else {
                        let _ = timeout(Duration::from_secs(3), auth.logout()).await;
                    }
                    result
                });
                if let Err(e) = result {
                    if SocialSession::revoked(&e) && let Some(file) = &store
                        && let Err(err) = file.forget() {
                        let _ = worker.errors.try_send(err.to_string());
                    }
                    let _ = worker.errors.try_send(e.to_string());
                }
                if *worker.state.borrow() != Status::ConfirmEmail {
                    worker.state.send_replace(Status::Closed);
                }
            })?;
        telei::session::track_worker(worker);
        Ok(Self {
            commands,
            status,
            errors,
            audio,
            view,
            directory: Some(directory),
            saved,
            _stop: stop,
        })
    }

    pub fn is_hosted(&self) -> bool {
        self.directory.is_some()
    }
    pub fn search(&self, name: &str) {
        if let Some(tx) = &self.directory {
            tx.send_if_modified(|old| {
                if old == name {
                    return false;
                }
                *old = name.to_string();
                true
            });
        }
    }
}

struct Hosted {
    commands: mpsc::Receiver<Command>,
    search: watch::Receiver<String>,
    state: watch::Sender<Status>,
    errors: mpsc::Sender<String>,
    frames: mpsc::Sender<AudioFrame>,
    view: Arc<Mutex<Option<View>>>,
    links: mesh::Links,
    stage: comms::stage::Stage,
}

fn encode(cmd: Command) -> Value {
    match cmd {
        Command::Profile(name, bio, avatar) => {
            json!({"op":"profile","value":name,"bio":bio,"avatar":avatar})
        }
        Command::Away(away) => json!({"op":"away","away":away}),
        Command::Request(id) => json!({"op":"request","target":id}),
        Command::Accept(id) => json!({"op":"accept","target":id}),
        Command::Decline(id) => json!({"op":"decline","target":id}),
        Command::Cancel(id) => json!({"op":"cancel","target":id}),
        Command::Chat(c) => match c {
            Chat::CreateGroup(name) => json!({"op":"group","value":name}),
            Chat::AddMember(g, id) => json!({"op":"member","group":g,"target":id}),
            Chat::RemoveMember(g, id) => json!({"op":"remove","group":g,"target":id}),
            Chat::AddChannel(g, name) => json!({"op":"channel","group":g,"value":name}),
            Chat::Send(room, text) => json!({"op":"send","room":room,"value":text}),
            Chat::Invite(room, code) => json!({"op":"invite","room":room,"value":code}),
            Chat::RevokeInvites => json!({"op":"revoke"}),
            Chat::Read(room) => json!({"op":"read","room":room}),
            Chat::Join(room) => json!({"op":"join","room":room}),
            Chat::Leave => json!({"op":"leave"}),
        },
    }
}

struct Update {
    view: View,
    version: String,
    peers: Vec<(u64, String)>,
}

impl Update {
    // Deserialize directly so that serde_json can parse numeric speaker map keys.
    fn decode(mut reply: Value) -> Result<Self> {
        let version = reply["version"]
            .as_str()
            .context("Versão ausente")?
            .to_owned();
        let peers = serde_json::from_value(reply["peers"].take())?;
        let view = serde_json::from_value(reply)?;
        Ok(Self {
            view,
            version,
            peers,
        })
    }
}

impl Hosted {
    async fn run(&mut self, auth: &mut SocialSession) -> Result<()> {
        let mut mesh: Option<Mesh> = None;
        let mut active: Option<Room> = None;
        let mut version = String::new();
        let mut next = json!({"op":"start"});
        let mut failures = 0;
        loop {
            let mut joining = None;
            if next["op"] == "join" {
                match Mesh::start(self.links.clone(), self.frames.clone(), self.stage.clone()).await
                {
                    Ok(m) => {
                        next["endpoint"] = Value::String(m.ticket()?);
                        joining = Some(m);
                    }
                    Err(_) => {
                        let _ = self
                            .errors
                            .try_send("Não foi possível abrir a conexão de voz.".into());
                        next = json!({"op":"poll"});
                    }
                }
            }
            next["active"] = json!(active);
            next["search"] = json!(self.search.borrow_and_update().trim());
            next["version"] = json!(version);
            let poll = next["op"] == "poll";
            let start = next["op"] == "start";
            let leave = next["op"] == "leave";
            let reply = match auth.exchange(next).await {
                Ok(v) => v,
                Err(e) if SocialSession::revoked(&e) => return Err(e),
                Err(e) if SocialSession::network_error(&e) && failures < 5 => {
                    failures += 1;
                    mesh = None;
                    version.clear();
                    self.view.lock().unwrap().take();
                    self.state.send_replace(Status::Retrying);
                    if !poll && !leave && !start {
                        let _ = self.errors.try_send(
                            "Sem confirmação. Confira o servidor antes de repetir.".into(),
                        );
                    }
                    tokio::time::sleep(Duration::from_secs(1 << (failures - 1))).await;
                    while self.commands.try_recv().is_ok() {}
                    next = if start {
                        json!({"op":"start"})
                    } else {
                        json!({"op":"leave"})
                    };
                    continue;
                }
                Err(e) if !poll && !start && !leave && !SocialSession::network_error(&e) => {
                    let _ = self.errors.try_send(e.to_string());
                    next = json!({"op":"poll"});
                    continue;
                }
                Err(e) => return Err(e),
            };
            failures = 0;
            if reply["unchanged"] != true {
                let Update {
                    view,
                    version: new,
                    peers,
                } = Update::decode(reply).context("Resposta social inválida.")?;
                ensure!(
                    view.users.iter().all(|u| u.avatar < 6)
                        && view.users.iter().any(|u| u.id == view.me),
                    "Perfil inválido."
                );
                if let Some(new_mesh) = joining {
                    mesh = Some(new_mesh);
                }
                if let Some(&generation) = view.chat.speakers.get(&view.me) {
                    if let Some(m) = mesh.as_ref() {
                        m.update(generation, peers);
                    }
                } else {
                    mesh = None;
                }
                version = new;
                *self.view.lock().unwrap() = Some(view);
                self.state.send_replace(Status::Online);
            }
            let wait = if mesh.is_some() {
                1
            } else if active.is_some() {
                2
            } else {
                4
            };
            next = tokio::select! {
                cmd=self.commands.recv()=>{
                    let Some(cmd)=cmd else{return Ok(())};
                    if let Command::Chat(Chat::Read(room))=&cmd{active=Some(*room);}
                    encode(cmd)
                },
                _=self.search.changed()=>{
                    tokio::time::sleep(Duration::from_millis(240)).await;
                    json!({"op":"poll"})
                },
                _=tokio::time::sleep(Duration::from_secs(wait))=>json!({"op":"poll"})
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_and_call_wire_format() {
        let value = json!({
            "me":3,"users":[{"id":3,"name":"Ana","status":"","avatar":2,"presence":"Online"}],
            "friends":[4],"incoming":[],"outgoing":[],"version":"v1","peers":[[4,"addr"]],
            "chat":{"groups":[],"calls":[[3,{"Direct":4}]],"unread":[],
                    "speakers":{"3":12,"4":13},
                    "messages":[{"id":1,"room":{"Direct":4},"from":4,"text":"oi","timestamp":12,"invite":null}]}
        });
        let update = Update::decode(value).unwrap();
        assert_eq!(update.view.chat.speakers[&3], 12);
        assert_eq!(
            encode(Command::Chat(Chat::Send(Room::Direct(4), "oi".into()))),
            json!({"op":"send","room":{"Direct":4},"value":"oi"})
        );
    }
}
