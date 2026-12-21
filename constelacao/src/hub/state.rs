use super::{Command, Presence, User, View, storage};
use crate::comms;
use anyhow::{Context, Result, ensure};
use iroh::{EndpointId, endpoint::Connection};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

#[derive(Default, Clone, Serialize, Deserialize)]
struct Database {
    identities: BTreeMap<EndpointId, u64>,
    users: BTreeMap<u64, User>,
    requests: BTreeSet<(u64, u64)>,
    friends: BTreeSet<(u64, u64)>,
    chat: comms::Data,
}

fn pair(a: u64, b: u64) -> (u64, u64) {
    (a.min(b), a.max(b))
}

/// Only durable facts are serialized. Presence, voice, invitations to live
/// streams and the current selection are scoped to connected sessions.
pub(super) struct State {
    path: PathBuf,
    db: Database,
    pub sessions: BTreeMap<u64, Connection>,
    away: BTreeSet<u64>,
    pub calls: comms::Calls,
}

impl State {
    pub fn open(path: PathBuf) -> Result<Self> {
        let db = if path.try_exists()? {
            let raw = fs::read(&path)?;
            let (db, rest) = postcard::take_from_bytes(&raw).context("Banco social inválido")?;
            ensure!(rest.is_empty(), "Banco social inválido");
            db
        } else {
            Database::default()
        };
        Ok(Self {
            path,
            db,
            sessions: BTreeMap::new(),
            away: BTreeSet::new(),
            calls: comms::Calls::default(),
        })
    }

    fn save(&mut self, next: Database) -> Result<()> {
        storage::commit(&self.path, &postcard::to_allocvec(&next)?)
            .context("Falha ao salvar a alteração no servidor")?;
        self.db = next;
        Ok(())
    }

    fn user(&self, id: u64, name: String, status: String, avatar: usize) -> Result<User> {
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
        let normalized = name.to_lowercase();
        ensure!(
            !self
                .db
                .users
                .values()
                .any(|u| u.id != id && u.name.to_lowercase() == normalized),
            "Nome já cadastrado"
        );
        Ok(User {
            id,
            name: name.to_owned(),
            avatar,
            status,
            presence: Presence::Offline,
        })
    }

    pub fn login(&mut self, key: EndpointId, register: Option<(String, usize)>) -> Result<u64> {
        if let Some(&id) = self.db.identities.get(&key) {
            ensure!(register.is_none(), "Identidade já cadastrada. Use Entrar");
            ensure!(
                !self.sessions.contains_key(&id),
                "Este perfil já está conectado"
            );
            return Ok(id);
        }
        let (name, avatar) = register.context("Perfil não registrado neste servidor")?;
        ensure!(self.db.users.len() < 128, "Limite de contas atingido");
        let id = self.db.users.len() as u64 + 1;
        let user = self.user(id, name, String::new(), avatar)?;
        let mut db = self.db.clone();
        db.identities.insert(key, id);
        db.users.insert(id, user);
        self.save(db)?;
        Ok(id)
    }

    pub fn logout(&mut self, me: u64) {
        self.sessions.remove(&me);
        self.away.remove(&me);
        self.calls.leave(me);
    }

    pub fn apply(&mut self, me: u64, cmd: Command) -> Result<()> {
        if let Command::Away(away) = cmd {
            if away {
                self.away.insert(me);
            } else {
                self.away.remove(&me);
            }
            return Ok(());
        }
        let mut db = self.db.clone();
        match cmd {
            Command::Away(_) => unreachable!(),
            Command::Profile(name, status, avatar) => {
                db.users.insert(me, self.user(me, name, status, avatar)?);
            }
            Command::Request(other) => {
                ensure!(
                    me != other && db.users.contains_key(&other),
                    "Usuário inválido"
                );
                ensure!(
                    !db.friends.contains(&pair(me, other)),
                    "Vocês já são amigos"
                );
                ensure!(
                    !db.requests.contains(&(other, me)) && db.requests.insert((me, other)),
                    "Já existe um pedido pendente"
                );
            }
            Command::Accept(other) | Command::Decline(other) => {
                ensure!(db.requests.remove(&(other, me)), "Pedido não encontrado");
                if matches!(cmd, Command::Accept(_)) {
                    db.friends.insert(pair(me, other));
                }
            }
            Command::Cancel(other) => {
                ensure!(db.requests.remove(&(me, other)), "Pedido não encontrado");
            }
            Command::Chat(action) => {
                let mut calls = self.calls.clone();
                if db
                    .chat
                    .apply(&mut calls, me, action, &|a, b| {
                        db.friends.contains(&pair(a, b))
                    })
                    .map_err(anyhow::Error::msg)?
                {
                    self.save(db)?;
                }
                self.calls = calls;
                return Ok(());
            }
        }
        self.save(db)
    }

    pub fn view(&self, me: u64) -> View {
        let db = &self.db;
        let friends = |a, b| db.friends.contains(&pair(a, b));
        let users = db
            .users
            .values()
            .cloned()
            .map(|mut user| {
                if self.sessions.contains_key(&user.id) {
                    user.presence = if self.away.contains(&user.id) {
                        Presence::Away
                    } else {
                        Presence::Online
                    }
                }
                user
            })
            .collect();
        View {
            me,
            users,
            friends: db
                .users
                .keys()
                .copied()
                .filter(|&id| friends(me, id))
                .collect(),
            incoming: db
                .requests
                .iter()
                .filter_map(|&(a, b)| (b == me).then_some(a))
                .collect(),
            outgoing: db
                .requests
                .iter()
                .filter_map(|&(a, b)| (a == me).then_some(b))
                .collect(),
            chat: db.chat.view(&self.calls, me, &friends),
        }
    }
}
