//! Fictitious people for the demonstration and the visual review. Commands
//! change only this copy. Nothing here reaches the network.
use super::*;

/// Screens that open by themselves in the first room.
const FEEDS: [(u64, &str, Option<usize>); 3] = [
    (2, "Horizonte", Some(3)),
    (5, "Eclipse", Some(4)),
    (3, "Editor de código", None),
];
const LISTENING: [u64; 2] = [4, 6];

#[derive(Default)]
pub(crate) struct Demo {
    next: u64,
    pending: Option<View>,
    /// How many people start transmitting in the first room.
    pub on_air: usize,
    /// Someone whose picture never arrives.
    pub stuck: Option<u64>,
    asked: bool,
}

fn people() -> View {
    let users = [
        ("Davi", "", Presence::Online),
        ("Luna", "Jogando Horizonte", Presence::Online),
        ("Nico", "Escrevendo um jogo", Presence::Online),
        ("Maya", "Ouvindo Nebulosa", Presence::Online),
        ("Theo", "Noite de cinema", Presence::Online),
        ("Kira", "Volto já", Presence::Away),
        ("Bia", "", Presence::Offline),
        ("Ian", "", Presence::Online),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, status, presence))| hub::User {
        id: i as u64 + 1,
        name: name.into(),
        status: status.into(),
        presence,
        avatar: i % 6,
    })
    .collect();
    let mut v = View {
        me: 1,
        users,
        friends: vec![2, 3, 4, 5, 6],
        incoming: vec![7],
        outgoing: vec![8],
        chat: Default::default(),
    };
    for (i, (name, owner, rooms)) in [
        ("Órbita", 1, "Black Hole|Jogando|Sala de cinema"),
        ("Fantasmas", 6, "Madrugada|RPG"),
        ("Horizonte", 2, "Acampamento|Pôr do sol"),
        ("Vértice", 1, "Treino|Ranked"),
        ("Jardim", 4, "Ateliê|Lo-fi"),
    ]
    .into_iter()
    .enumerate()
    {
        v.chat.groups.push(comms::Group {
            id: i as u64 + 1,
            name: name.into(),
            owner,
            members: (1..=6).collect(),
            channels: rooms
                .split('|')
                .enumerate()
                .map(|(j, name)| ((1 + i * 10 + j) as u64, name.into()))
                .collect(),
        });
    }
    for id in 2..=6 {
        v.chat.calls.push((id, Conversation::Channel(1)));
    }
    v
}

/// What the pretend account service answers.
pub(super) enum Reply {
    Enter,
    Verify,
}

impl Online {
    /// Stands at the door of the demonstration. Nothing leaves this PC.
    pub(crate) fn stand_outside(&mut self, returning: bool) {
        *self = Self {
            staged: true,
            remember: returning,
            ..Default::default()
        };
        if returning {
            self.restore();
        }
    }
    /// Fills the way in before a picture is taken.
    pub(crate) fn pose(&mut self, name: &str) {
        self.stand_outside(false);
        let (first, rest) = name.split_once('-').unwrap_or((name, ""));
        self.signup = first == "cadastro";
        self.verifying = first == "confirmacao";
        self.private = first == "privado";
        self.named = rest.starts_with("conta");
        if self.named || first == "confirmacao" || rest.starts_with("preenchido") {
            self.avatar = 3;
            self.name = "Marina".into();
            self.email = "marina@exemplo.com".into();
            self.password = "segre".into();
        }
        match name {
            "confirmacao" => {
                self.last_request = Some((self.email.clone(), Instant::now()));
            }
            "login-guardada" => self.saved_available = true,
            "login-erro" => self.error = "E-mail ou senha não conferem.".into(),
            "login-enviando" => {
                self.email = "marina@exemplo.com".into();
                self.script = Some((Instant::now() + Duration::from_secs(99), Reply::Enter));
            }
            "entrando-falha" => {
                self.stalled = true;
                self.error = "Não foi possível falar com o servidor.".into();
            }
            _ if first == "entrando" => {
                self.restoring = true;
                self.script = Some((Instant::now() + Duration::from_secs(99), Reply::Enter));
            }
            _ => {}
        }
    }
    pub(super) fn rehearse_answer(&mut self, action: hub::LoginAction) {
        use hub::LoginAction::*;
        let (wait, reply) = match action {
            Restore => (3400, Reply::Enter),
            Password(_, None) => (1700, Reply::Enter),
            Password(_, Some(_)) => (1700, Reply::Verify),
            Confirm(_) => (1500, Reply::Enter),
            Resend => (900, Reply::Verify),
        };
        self.error.clear();
        self.script = Some((Instant::now() + Duration::from_millis(wait), reply));
    }
    pub(super) fn answer(&mut self, m: &mut Model, bridge: &mut bridge::Bridge) {
        if self.script.as_ref().is_none_or(|s| s.0 > Instant::now()) {
            return;
        }
        match self.script.take().map(|s| s.1) {
            Some(Reply::Enter) => {
                self.staged = false;
                self.rehearse(m, bridge);
            }
            Some(Reply::Verify) => {
                self.verifying = true;
                self.signup = false;
                self.last_request = Some((self.email.trim().to_lowercase(), Instant::now()));
            }
            None => {}
        }
    }

    pub(crate) fn rehearse(&mut self, m: &mut Model, bridge: &mut bridge::Bridge) {
        self.demo = Some(Demo {
            next: 900,
            on_air: 3,
            ..Default::default()
        });
        self.received(people(), m, bridge);
        m.toast = None;
    }

    /// Adjusts the fictitious account before a picture is taken.
    pub(crate) fn stage_view(
        &mut self,
        m: &mut Model,
        bridge: &mut bridge::Bridge,
        change: impl FnOnce(&mut View),
    ) {
        let mut v = people();
        change(&mut v);
        self.received(v, m, bridge);
        self.play(m, bridge);
        m.toast = None;
    }

    pub(crate) fn look_for(&mut self, name: &str) {
        self.search = name.into();
    }

    pub(crate) fn feed(&self, id: u64) -> Option<(&'static str, Option<usize>)> {
        self.demo.as_ref()?;
        FEEDS.iter().find(|f| f.0 == id).map(|f| (f.1, f.2))
    }

    pub(super) fn play(&mut self, m: &mut Model, bridge: &mut bridge::Bridge) {
        if let Some(view) = self.demo.as_mut().and_then(|d| d.pending.take()) {
            self.received(view, m, bridge);
        }
        let first = self.room == Some(Conversation::Channel(1));
        let (live, stuck) = self
            .demo
            .as_ref()
            .map_or((0, None), |d| (d.on_air, d.stuck));
        for (i, &id) in self.roster.iter().enumerate().skip(1) {
            self.microphones[i] = !LISTENING.contains(&id);
            self.streams[i] = (stuck == Some(id)
                || first && FEEDS.iter().take(live).any(|f| f.0 == id))
            .then(|| format!("demonstração-{id}"));
        }
        // Two people watch what this PC pretends to send, and one of them
        // asks for the mouse after a while.
        let Some(demo) = &mut self.demo else { return };
        if m.live.is_none() {
            demo.asked = false;
            bridge.ask = None;
        }
        for (slot, id) in bridge.viewers.iter_mut().zip([2, 3]) {
            slot.id = id;
            slot.name = self
                .view
                .as_ref()
                .and_then(|v| person(v, id))
                .map_or(String::new(), |u| u.name.clone());
        }
        if m.live.is_some_and(|t| m.time - t > 7.) && !demo.asked && m.controller().is_none() {
            demo.asked = true;
            bridge.ask = Some(bridge::Ask {
                id: 2,
                name: bridge.viewers[0].name.clone(),
                code: "K7-2M".into(),
                busy: false,
                since: Instant::now(),
            });
        }
    }

    /// Recorded voices move whoever is in the first room.
    pub(crate) fn speak(&mut self, voices: &[[f32; 4]; 6], reduced: bool) {
        self.levels = Default::default();
        if self.room != Some(Conversation::Channel(1)) {
            return;
        }
        for (slot, &id) in self.levels.iter_mut().zip(&self.roster) {
            if id == 1 && !self.mic {
                continue;
            }
            let Some(v) = voices.get(id as usize - 1) else {
                continue;
            };
            *slot = if reduced {
                [0., if v[1] > 0.54 { 1. } else { 0. }, 0., 0.]
            } else {
                *v
            };
        }
    }

    pub(super) fn simulate(&mut self, cmd: Command) {
        let (Some(current), Some(demo)) = (&self.view, &mut self.demo) else {
            return;
        };
        // Two commands can arrive before the next frame.
        let mut v = demo.pending.take().unwrap_or_else(|| (**current).clone());
        let me = v.me;
        let mut fresh = || {
            demo.next += 1;
            demo.next
        };
        match cmd {
            Command::Profile(name, status, avatar) => {
                if let Some(u) = v.users.iter_mut().find(|u| u.id == me) {
                    u.name = name;
                    u.status = status;
                    u.avatar = avatar;
                }
            }
            Command::Away(_) => {}
            Command::Request(id) => v.outgoing.push(id),
            Command::Cancel(id) => v.outgoing.retain(|a| *a != id),
            Command::Accept(id) => {
                v.incoming.retain(|a| *a != id);
                v.friends.push(id);
            }
            Command::Decline(id) => v.incoming.retain(|a| *a != id),
            Command::Chat(chat) => match chat {
                Chat::CreateGroup(name) => {
                    let id = fresh();
                    let room = fresh();
                    v.chat.groups.push(comms::Group {
                        id,
                        name,
                        owner: me,
                        members: vec![me],
                        channels: vec![(room, "geral".into())],
                    });
                }
                Chat::AddChannel(id, name) => {
                    let room = fresh();
                    if let Some(g) = v.chat.groups.iter_mut().find(|g| g.id == id) {
                        g.channels.push((room, name));
                    }
                }
                Chat::AddMember(id, who) => {
                    if let Some(g) = v.chat.groups.iter_mut().find(|g| g.id == id) {
                        g.members.push(who);
                    }
                }
                Chat::RemoveMember(id, who) => {
                    if let Some(g) = v.chat.groups.iter_mut().find(|g| g.id == id) {
                        g.members.retain(|a| *a != who);
                    }
                }
                Chat::Join(room) => {
                    v.chat.calls.retain(|c| c.0 != me);
                    v.chat.calls.push((me, room));
                }
                Chat::Leave => v.chat.calls.retain(|c| c.0 != me),
                _ => {}
            },
        }
        demo.pending = Some(v);
    }
}
