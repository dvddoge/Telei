//! Only account IDs supplied by the authenticated hub can act on a conversation.
//! Permanent records and ephemeral presence, invites and voice have separate lifetimes.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{SystemTime, UNIX_EPOCH},
};

pub mod stage;
mod voice;
pub use voice::Voice;

type Friends<'a> = dyn Fn(u64, u64) -> bool + 'a;
const HISTORY: usize = 100;
const CALL_SIZE: usize = 8;
const HISTORY_BYTES: usize = 20 * 1024 * 1024;

/// Direct always identifies the *other* endpoint from the recipient's perspective.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Room {
    Direct(u64),
    Channel(u64),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Command {
    CreateGroup(String),
    AddMember(u64, u64),
    RemoveMember(u64, u64),
    AddChannel(u64, String),
    Send(Room, String),
    Invite(Room, String),
    RevokeInvites,
    Read(Room),
    Join(Room),
    Leave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub owner: u64,
    pub members: Vec<u64>,
    pub channels: Vec<(u64, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: u64,
    pub room: Room,
    pub from: u64,
    pub text: String,
    pub invite: Option<String>,
    pub timestamp: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct View {
    pub groups: Vec<Group>,
    pub messages: Vec<Message>,
    pub calls: Vec<(u64, Room)>,
    pub unread: Vec<(Room, u32)>,
    // A fresh generation per call entry prevents in-flight audio reaching a new room.
    pub(crate) speakers: BTreeMap<u64, u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
enum Thread {
    Pair(u64, u64),
    Channel(u64),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Data {
    next: u64,
    history_bytes: usize,
    groups: Vec<Group>,
    history: BTreeMap<Thread, VecDeque<Message>>,
    read: BTreeMap<(u64, Thread), u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Calls {
    next: u64,
    active: BTreeMap<u64, Thread>,
    participants: BTreeMap<u64, (Thread, u64)>,
    invites: BTreeMap<(u64, u64), (Message, bool)>,
}

impl Calls {
    pub fn leave(&mut self, me: u64) {
        self.active.remove(&me);
        self.participants.remove(&me);
        self.revoke(me);
    }

    fn revoke(&mut self, me: u64) {
        self.invites.retain(|&(from, _), _| from != me);
    }

    pub fn recipients(&self, me: u64, bytes: &[u8]) -> Vec<u64> {
        let Some(&(thread, generation)) = self.participants.get(&me) else {
            return Vec::new();
        };
        if voice::generation(bytes).or_else(|| stage::generation(bytes)) != Some(generation) {
            return Vec::new();
        }
        self.participants
            .iter()
            .filter_map(|(&id, &(other, _))| (id != me && other == thread).then_some(id))
            .collect()
    }
}

fn name(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > 36 || s.chars().any(char::is_control) {
        return Err("Use um nome de 1 a 36 caracteres.".into());
    }
    Ok(s.to_owned())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Data {
    fn owned(&mut self, me: u64, group: u64) -> Result<&mut Group, String> {
        self.groups
            .iter_mut()
            .find(|g| g.id == group && g.owner == me)
            .ok_or_else(|| "Apenas o dono da comunidade pode fazer isso.".into())
    }

    fn thread(&self, me: u64, room: Room, friends: &Friends<'_>) -> Result<Thread, String> {
        match room {
            Room::Direct(id) if me != id && friends(me, id) => {
                Ok(Thread::Pair(me.min(id), me.max(id)))
            }
            Room::Channel(id)
                if self
                    .groups
                    .iter()
                    .any(|g| g.members.contains(&me) && g.channels.iter().any(|c| c.0 == id)) =>
            {
                Ok(Thread::Channel(id))
            }
            _ => Err("Conversa sem acesso. Confira a amizade ou a comunidade.".into()),
        }
    }

    pub fn apply(
        &mut self,
        calls: &mut Calls,
        me: u64,
        cmd: Command,
        friends: &Friends<'_>,
    ) -> Result<bool, String> {
        use Command::*;
        match cmd {
            CreateGroup(raw) => {
                if self.groups.len() >= 64 {
                    return Err("Limite de comunidades atingido.".into());
                }
                let name = name(&raw)?;
                self.next += 2;
                self.groups.push(Group {
                    id: self.next - 1,
                    name,
                    owner: me,
                    members: vec![me],
                    channels: vec![(self.next, "geral".into())],
                });
            }
            AddMember(group, id) => {
                let g = self.owned(me, group)?;
                if !friends(me, id) || g.members.contains(&id) {
                    return Err("Escolha outro amigo para adicionar.".into());
                }
                g.members.push(id);
            }
            RemoveMember(group, id) => {
                let g = self.owned(me, group)?;
                if me == id || !g.members.contains(&id) {
                    return Err("Escolha outro membro para remover.".into());
                }
                g.members.retain(|&user| user != id);
                for &(channel, _) in &g.channels {
                    let room = Thread::Channel(channel);
                    if calls.participants.get(&id).is_some_and(|p| p.0 == room) {
                        calls.participants.remove(&id);
                    }
                    if calls.active.get(&id) == Some(&room) {
                        calls.active.remove(&id);
                    }
                }
            }
            AddChannel(group, raw) => {
                let name = name(raw.trim().trim_start_matches('#'))?;
                let id = self.next + 1;
                let g = self.owned(me, group)?;
                if g.channels.len() >= 24
                    || g.channels
                        .iter()
                        .any(|c| c.1.to_lowercase() == name.to_lowercase())
                {
                    return Err("Canal já existe ou limite de canais atingido.".into());
                }
                g.channels.push((id, name));
                self.next = id;
            }
            Send(room, text) => {
                let thread = self.thread(me, room, friends)?;
                let text = text.trim();
                if text.is_empty()
                    || text.len() > 2048
                    || text.chars().any(|c| c.is_control() && c != '\n')
                {
                    return Err("Escreva uma mensagem com até 2048 bytes.".into());
                }
                if text.contains("telei1-") || text.contains("social1-") {
                    return Err(
                        "Use o botão de convite para enviar o código sem salvar no histórico."
                            .into(),
                    );
                }
                // The transactional hub serializes the whole DB. Reserve room for
                // metadata, and reject overflow instead of evicting another room.
                let freed = self
                    .history
                    .get(&thread)
                    .filter(|h| h.len() == HISTORY)
                    .and_then(|h| h.front())
                    .map_or(0, |msg| 64 + msg.text.len());
                let next_size = self.history_bytes + 64 + text.len() - freed;
                if next_size > HISTORY_BYTES {
                    return Err("Histórico cheio no servidor.".into());
                }
                self.history_bytes = next_size;
                self.next += 1;
                let history = self.history.entry(thread).or_default();
                history.push_back(Message {
                    id: self.next,
                    from: me,
                    room,
                    text: text.to_owned(),
                    invite: None,
                    timestamp: now(),
                });
                if history.len() > HISTORY {
                    history.pop_front();
                }
            }
            Invite(room, code) => {
                self.thread(me, room, friends)?;
                let Room::Direct(to) = room else {
                    return Err("Envie o convite no privado a um amigo.".into());
                };
                if !code.strip_prefix("telei1-").is_some_and(|s| {
                    (1..=2048).contains(&s.len())
                        && s.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                }) {
                    return Err("Convite inválido.".into());
                }
                calls.next += 1;
                calls.invites.insert(
                    (me, to),
                    (
                        Message {
                            id: u64::MAX / 2 + calls.next,
                            room,
                            from: me,
                            text: "Convite para assistir à transmissão".into(),
                            invite: Some(code),
                            timestamp: now(),
                        },
                        false,
                    ),
                );
                return Ok(false);
            }
            RevokeInvites => {
                calls.revoke(me);
                return Ok(false);
            }
            Read(room) => {
                let thread = self.thread(me, room, friends)?;
                calls.active.insert(me, thread);
                if let Room::Direct(from) = room
                    && let Some((_, seen)) = calls.invites.get_mut(&(from, me))
                {
                    *seen = true;
                }
                let Some(latest) = self.history.get(&thread).and_then(|h| h.back()) else {
                    return Ok(false);
                };
                return Ok(self.read.insert((me, thread), latest.id) != Some(latest.id));
            }
            Join(room) => {
                let thread = self.thread(me, room, friends)?;
                if calls.participants.get(&me).is_some_and(|p| p.0 == thread) {
                    return Ok(false);
                }
                if calls
                    .participants
                    .values()
                    .filter(|p| p.0 == thread)
                    .count()
                    >= CALL_SIZE
                {
                    return Err("A chamada já tem oito participantes.".into());
                }
                calls.next += 1;
                calls.participants.insert(me, (thread, calls.next));
                return Ok(false);
            }
            Leave => {
                calls.participants.remove(&me);
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn view(&self, calls: &Calls, me: u64, friends: &Friends<'_>) -> View {
        let mut view = View {
            groups: self
                .groups
                .iter()
                .filter(|g| g.members.contains(&me))
                .cloned()
                .collect(),
            ..View::default()
        };
        let channels: std::collections::BTreeSet<_> = view
            .groups
            .iter()
            .flat_map(|g| g.channels.iter().map(|c| c.0))
            .collect();
        let visible = |thread| match thread {
            Thread::Pair(a, b) if me == a && friends(me, b) => Some(Room::Direct(b)),
            Thread::Pair(a, b) if me == b && friends(me, a) => Some(Room::Direct(a)),
            Thread::Channel(id) if channels.contains(&id) => Some(Room::Channel(id)),
            _ => None,
        };
        let active = calls.active.get(&me);
        for (&thread, history) in &self.history {
            let Some(room) = visible(thread) else {
                continue;
            };
            let seen = self.read.get(&(me, thread)).copied().unwrap_or(0);
            let count = history
                .iter()
                .rev()
                .take_while(|m| m.id > seen)
                .filter(|m| m.from != me)
                .count();
            if count > 0 {
                view.unread.push((room, count as u32));
            }
            if active == Some(&thread) {
                view.messages.extend(history.iter().map(|msg| Message {
                    room,
                    ..msg.clone()
                }));
            }
        }
        for (&(from, to), (msg, seen)) in &calls.invites {
            let thread = Thread::Pair(from.min(to), from.max(to));
            let Some(room) = visible(thread) else {
                continue;
            };
            if me == to && !seen {
                if let Some((_, count)) = view.unread.iter_mut().find(|(r, _)| *r == room) {
                    *count += 1;
                } else {
                    view.unread.push((room, 1));
                }
            }
            if active == Some(&thread) {
                view.messages.push(Message {
                    room,
                    ..msg.clone()
                });
            }
        }
        view.messages.sort_by_key(|m| (m.timestamp, m.id));
        for (&id, &(thread, generation)) in &calls.participants {
            if let Some(room) = visible(thread) {
                view.calls.push((id, room));
                if calls.participants.get(&me).is_some_and(|p| p.0 == thread) {
                    view.speakers.insert(id, generation);
                }
            }
        }
        view
    }
}

#[cfg(test)]
mod tests;
