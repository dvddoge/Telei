//! Local domain model. There are no captures, transport handles or OS input in this module.
use std::collections::{HashMap, HashSet};
pub type Room = (usize, usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thread {
    Direct(usize),
    Channel(Room),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Friends,
    Invites,
    Explore,
    Profile(usize),
    Settings,
    Chat(Thread),
    Call,
    Watch,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Invite,
    Join,
    NewGroup,
    Channel(bool),
    People,
    Controls,
    Access(usize),
    Source,
    Quality,
    Mixer,
    MixSettings,
    Preview,
    Mic,
    Help,
    Edit,
    Add,
    Change(Room),
    Leave,
    End,
    Link,
    Devices,
    Options,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Connection {
    Ready,
    Opening(f64),
    Failed,
    Retrying(f64),
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Guest {
    #[default]
    Idle,
    Asked(f64),
    Granted,
    Using,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rights {
    pub mouse: bool,
    pub keys: bool,
}
impl Rights {
    pub fn any(self) -> bool {
        self.mouse || self.keys
    }
    pub fn label(self) -> &'static str {
        match (self.mouse, self.keys) {
            (true, true) => "Mouse e teclado",
            (true, false) => "Mouse",
            (false, true) => "Teclado",
            _ => "Só assistir",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Access {
    #[default]
    Outside,
    Pending,
    Watching(Rights),
}
#[derive(Clone, Debug)]
pub struct Person {
    pub name: String,
    pub status: String,
    pub avatar: usize,
    pub friend: bool,
}
pub struct Group {
    pub name: String,
    pub text: Vec<String>,
    pub voice: Vec<String>,
    pub member: bool,
    pub world: usize,
}
#[derive(Clone)]
pub struct Message {
    pub author: usize,
    pub body: String,
    pub when: String,
    pub heart: bool,
    pub stream: Option<usize>,
}
#[derive(Clone, Debug)]
pub struct Track {
    pub name: String,
    pub on: bool,
    pub gain: u8,
}
#[derive(Clone, Debug)]
pub struct Studio {
    pub source: usize,
    pub res: u32,
    pub fps: u32,
    pub rate: u32,
    /// 0 jogo, 1 filme, 2 leitura. Decides what a slow viewer gives up first.
    pub profile: usize,
    pub tracks: Vec<Track>,
}
pub const PROFILES: [&str; 3] = ["Jogo", "Filme", "Leitura"];
pub const SOURCES: [(&str, &str, usize); 4] = [
    ("Tela 1", "2560 × 1440", 0),
    ("Tela 2", "1920 × 1080", 2),
    ("Horizonte", "Jogo  ·  1920 × 1080", 3),
    ("Nebulosa", "Música  ·  1280 × 720", 4),
];
impl Studio {
    pub fn format(&self) -> String {
        let h = self.res.min([1440, 1080, 1080, 720][self.source]);
        format!("{}p  ·  {} fps  ·  {} Mb/s", h, self.fps, self.rate)
    }
    pub fn recommend(&mut self) {
        self.rate = match (self.res, self.fps) {
            (720, 30) => 4,
            (720, _) => 8,
            (1080, 30) => 12,
            (1080, _) => 18,
            (_, 30) => 24,
            _ => 36,
        };
    }
    pub fn toggle(&mut self, i: usize) {
        self.tracks[i].on ^= true;
        if self.tracks[i].on {
            if i == 0 {
                for app in &mut self.tracks[2..] {
                    app.on = false
                }
            }
            if i >= 2 {
                self.tracks[0].on = false
            }
        }
    }
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            source: 0,
            res: 1080,
            fps: 60,
            rate: 18,
            profile: 0,
            tracks: ["Sistema", "Microfone", "Horizonte", "Nebulosa", "Navegador"]
                .map(|name| Track {
                    name: name.into(),
                    on: false,
                    gain: 85,
                })
                .into(),
        }
    }
}
pub const ROOM_CODE: &str = "TELEI-DEMO-SALA";
pub const CODE: &str = "TELEI-DEMO-LUNA";
pub enum Action {
    Go(Page),
    Open(Panel),
    Back,
    Close,
    Voice(Room),
    Disconnect,
    ConfirmRoom(Room),
    Send(Thread),
    React(Thread, usize),
    Save,
    CreateGroup,
    CreateChannel(bool),
    JoinGroup(usize),
    AddFriend,
    Accept(usize),
    Decline(usize),
    Invite(usize),
    CancelInvite(usize),
    ChooseSource(usize),
    Resolution(u32),
    FrameRate(u32),
    BitRate(u32),
    SetProfile(usize),
    PublishPreset,
    Gain(usize, u8),
    Volume(u8),
    Mouse,
    Keyboard,
    Publish,
    Stop,
    Admit(usize),
    Refuse(usize),
    Apply(usize),
    Revoke,
    Watch,
    ExitViewer,
    Ask,
    Use,
    Interrupt,
    Retry,
    #[cfg(test)]
    Resume,
    Track(usize),
    Mic,
    Mute,
    Pause,
    Reduce,
    Focus(usize),
    Grid,
}
pub struct Model {
    pub real: bool,
    pub page: Page,
    pub panel: Option<Panel>,
    pub group: Option<usize>,
    pub voice: Option<Room>,
    pub people: Vec<Person>,
    pub groups: Vec<Group>,
    pub messages: HashMap<Thread, Vec<Message>>,
    pub drafts: HashMap<Thread, String>,
    pub unread: HashSet<Thread>,
    pub pending: Vec<usize>,
    pub sent: Vec<usize>,
    pub invited: Vec<usize>,
    pub inbox: bool,
    pub studio: Studio,
    pub live: Option<f64>,
    pub access: [Access; 6],
    pub rights: Rights,
    pub connection: Connection,
    pub guest: Guest,
    pub volume: u8,
    pub mic: bool,
    pub muted: bool,
    pub paused: bool,
    pub reduced: bool,
    pub focus: Option<usize>,
    pub started: f64,
    pub query: String,
    pub field: String,
    pub bio: String,
    pub error: String,
    pub toast: Option<(String, f64)>,
    pub edit_avatar: usize,
    pub time: f64,
}
impl Model {
    pub fn name(&self, i: usize) -> &str {
        &self.people[i].name
    }
    pub fn room_name(&self, key: Room) -> &str {
        &self.groups[key.0].voice[key.1]
    }
    pub fn members(&self) -> Vec<usize> {
        if self.real {
            return (0..self.people.len()).collect();
        }
        match self.voice {
            None => vec![],
            Some((0, 0)) => vec![0, 1, 2, 3, 4, 5],
            Some((0, 1)) => vec![0, 2, 4],
            Some((0, 2)) => vec![0, 1],
            Some((g, c)) if g < 6 && c < 2 => vec![0, 1 + g % 5],
            _ => vec![0],
        }
    }
    pub fn controller(&self) -> Option<usize> {
        self.access
            .iter()
            .position(|a| matches!(a,Access::Watching(g) if g.any()))
    }
    pub fn connected(&self) -> bool {
        self.connection == Connection::Ready
    }
    pub fn notify(&mut self, t: impl Into<String>) {
        self.toast = Some((t.into(), self.time + 2.7))
    }
    pub fn step(&mut self, now: f64) {
        self.time = now;
        if self.toast.as_ref().is_some_and(|t| t.1 < now) {
            self.toast = None
        }
        if matches!(self.connection,Connection::Opening(end)|Connection::Retrying(end) if end<=now)
        {
            self.connection = Connection::Ready;
        }
        if !self.real && matches!(self.guest,Guest::Asked(end) if end<=now) && self.connected() {
            self.guest = Guest::Granted;
            self.notify("Luna autorizou o mouse na demonstração");
        }
    }
    fn go(&mut self, p: Page) {
        if p == Page::Call && self.voice.is_none() {
            return;
        }
        if p != Page::Call {
            self.mic = false
        }
        if self.page == Page::Watch && p != Page::Watch {
            self.guest = Guest::Idle;
            self.connection = Connection::Ready
        }
        self.group = match p {
            Page::Chat(Thread::Channel((g, _))) => Some(g),
            Page::Call => self.voice.map(|k| k.0),
            _ => None,
        };
        if let Page::Chat(t) = p {
            self.unread.remove(&t);
        }
        self.page = p;
        self.panel = None;
        self.query.clear();
        self.error.clear();
    }
    fn show(&mut self, p: Panel) {
        self.panel = Some(p);
        self.error.clear();
        self.field.clear();
        match p {
            Panel::Edit => {
                self.field = self.name(0).to_owned();
                self.bio = self.people[0].status.clone();
                self.edit_avatar = self.people[0].avatar
            }
            Panel::Access(i) => {
                self.rights = if let Access::Watching(g) = self.access[i] {
                    g
                } else {
                    Rights::default()
                }
            }
            _ => {}
        }
    }
    fn clear_access(&mut self) {
        for a in &mut self.access {
            if let Access::Watching(g) = a {
                *g = Rights::default()
            }
        }
        self.guest = Guest::Idle;
        self.rights = Rights::default();
    }
    fn stop(&mut self) {
        self.clear_access();
        self.access = [Access::Outside; 6];
        self.live = None;
        for track in &mut self.studio.tracks {
            track.on = false;
        }
    }
    fn leave(&mut self) {
        self.stop();
        self.voice = None;
        self.mic = false;
        self.focus = None;
        self.invited.clear();
        self.connection = Connection::Ready;
        self.paused = false;
        self.muted = true;
    }
    fn valid(&mut self, limit: usize) -> bool {
        self.field = self.field.trim().to_owned();
        if self.field.is_empty()
            || self.field.chars().count() > limit
            || self.field.chars().any(char::is_control)
        {
            self.error = format!("Digite um nome de 1 a {limit} caracteres.");
            false
        } else {
            true
        }
    }
    pub fn act(&mut self, a: Action) {
        use Action::*;
        match a {
            Watch | Open(Panel::Join) | Go(Page::Chat(_)) if self.real => {}
            Go(p) => self.go(p),
            Open(p) => self.show(p),
            Close => {
                self.panel = None;
                self.error.clear()
            }
            Back => match self.panel {
                Some(Panel::Quality) => self.show(Panel::Source),
                Some(Panel::Mixer) if self.live.is_none() => self.show(Panel::Quality),
                Some(Panel::Preview) => self.show(Panel::Mixer),
                Some(Panel::Access(_)) => self.show(Panel::Controls),
                _ => self.panel = None,
            },
            Voice(r) => {
                if self.voice == Some(r) {
                    self.go(Page::Call)
                } else if self.live.is_some() {
                    self.show(Panel::Change(r))
                } else {
                    self.act(ConfirmRoom(r))
                }
            }
            ConfirmRoom(r) => {
                self.leave();
                self.voice = Some(r);
                self.started = self.time;
                self.go(Page::Call);
                self.connection = Connection::Opening(self.time + 0.65);
            }
            Disconnect => {
                self.leave();
                self.go(Page::Home);
                self.notify("Você saiu da chamada")
            }
            Focus(i) => self.focus = if self.focus == Some(i) { None } else { Some(i) },
            Grid => self.focus = None,
            Send(t) => {
                let msg = self.drafts.entry(t).or_default();
                if msg.trim().is_empty() {
                    return;
                }
                self.messages.entry(t).or_default().push(Message {
                    body: msg.trim().to_string(),
                    author: 0,
                    when: "agora".into(),
                    heart: false,
                    stream: None,
                });
                msg.clear();
            }
            React(t, i) => {
                if let Some(m) = self.messages.get_mut(&t).and_then(|v| v.get_mut(i)) {
                    m.heart ^= true
                }
            }
            Save => {
                if self.valid(24) {
                    if let Some(i) = (1..6).find(|&i| self.people[i].avatar == self.edit_avatar) {
                        self.people[i].avatar = self.people[0].avatar;
                    }
                    self.people[0] = Person {
                        name: self.field.clone(),
                        status: self.bio.trim().to_string(),
                        avatar: self.edit_avatar,
                        friend: false,
                    };
                    self.panel = None;
                    self.notify("Perfil atualizado nesta sessão")
                }
            }
            CreateGroup => {
                if self.valid(24) {
                    let id = self.groups.len();
                    self.groups.push(Group {
                        name: self.field.clone(),
                        text: vec!["geral".into()],
                        voice: vec!["Conversa".into()],
                        member: true,
                        world: id % 6,
                    });
                    self.go(Page::Chat(Thread::Channel((id, 0))));
                }
            }
            JoinGroup(g) => {
                self.groups[g].member = true;
                self.go(Page::Chat(Thread::Channel((g, 0))));
            }
            CreateChannel(voice) => {
                if self.valid(24)
                    && let Some(g) = self.group
                {
                    let list = if voice {
                        &mut self.groups[g].voice
                    } else {
                        &mut self.groups[g].text
                    };
                    if list.iter().any(|n| n.eq_ignore_ascii_case(&self.field)) {
                        self.error = "Esse canal já existe.".into();
                        return;
                    }
                    list.push(self.field.clone());
                    let r = (g, list.len() - 1);
                    if voice {
                        self.act(Voice(r))
                    } else {
                        self.go(Page::Chat(Thread::Channel(r)))
                    }
                }
            }
            AddFriend => {
                if self.valid(24) {
                    if self
                        .people
                        .iter()
                        .any(|x| x.name.eq_ignore_ascii_case(&self.field))
                    {
                        self.error = "Esse nome já está na sua lista.".into();
                        return;
                    }
                    let i = self.people.len();
                    self.people.push(Person {
                        name: self.field.clone(),
                        avatar: i % 6,
                        status: "Convite enviado".into(),
                        friend: false,
                    });
                    self.sent.push(i);
                    self.go(Page::Invites);
                    self.notify("Pedido de amizade simulado");
                }
            }
            Accept(i) => {
                self.pending.retain(|&j| i != j);
                self.people[i].friend = true;
                self.notify("Amizade aceita")
            }
            Decline(i) => {
                self.pending.retain(|&j| i != j);
                self.notify("Pedido recusado")
            }
            CancelInvite(i) => {
                self.sent.retain(|&j| i != j);
                self.invited.retain(|&j| i != j);
                self.notify("Convite cancelado")
            }
            Invite(i) => {
                if !self.invited.contains(&i) {
                    self.invited.push(i);
                    self.notify(format!("Convite simulado para {}", self.name(i)))
                }
            }
            ChooseSource(i) if self.live.is_none() && (self.real || i < SOURCES.len()) => {
                self.studio.source = i
            }
            Resolution(v) if self.live.is_none() && [720, 1080, 1440].contains(&v) => {
                self.studio.res = v;
                self.studio.recommend()
            }
            FrameRate(v) if self.live.is_none() && [30, 60].contains(&v) => {
                self.studio.fps = v;
                self.studio.recommend()
            }
            BitRate(v) if self.live.is_none() && [4, 8, 12, 18, 24, 36, 50].contains(&v) => {
                self.studio.rate = v
            }
            SetProfile(i) if self.live.is_none() && i < PROFILES.len() => self.studio.profile = i,
            Gain(i, v) => {
                if let Some(track) = self.studio.tracks.get_mut(i) {
                    track.gain = v.min(100)
                }
            }
            Volume(v) => self.volume = v.min(100),
            Mouse => self.rights.mouse ^= true,
            Keyboard => self.rights.keys ^= true,
            Publish if self.voice.is_some() && self.connected() && self.live.is_none() => {
                self.live = Some(self.time);
                if !self.real {
                    self.access[1] = Access::Pending;
                    self.access[2] = Access::Watching(Rights::default());
                }
                self.go(Page::Call);
                self.focus = None;
            }
            Stop => {
                self.stop();
                self.panel = None;
                self.notify("Transmissão encerrada e acessos revogados")
            }
            Admit(_) | Refuse(_) | Apply(_) if self.real => {}
            Admit(i) if self.live.is_some() && self.access[i] == Access::Pending => {
                self.access[i] = Access::Watching(Rights::default())
            }
            Refuse(i) => {
                self.access[i] = Access::Outside;
                self.panel = None;
                self.notify("Acesso removido")
            }
            Apply(i)
                if self.live.is_some()
                    && self.connected()
                    && matches!(self.access[i], Access::Watching(_)) =>
            {
                if self.controller().is_some_and(|c| c != i) && self.rights.any() {
                    self.error = "Revogue o controle atual antes de trocar de pessoa.".into();
                    return;
                }
                self.access[i] = Access::Watching(self.rights);
                self.show(Panel::Controls);
                self.notify("Permissões atualizadas na demonstração");
            }
            Revoke => {
                let active = self.controller().is_some() || self.guest != Guest::Idle;
                self.clear_access();
                if matches!(self.panel, Some(Panel::Access(_) | Panel::Controls)) {
                    self.panel = None
                }
                self.notify(if active {
                    "Todo o controle foi revogado"
                } else {
                    "Nenhuma permissão ativa"
                })
            }
            Watch => {
                if self.panel == Some(Panel::Join)
                    && self.field.trim().eq_ignore_ascii_case(ROOM_CODE)
                {
                    self.act(Voice(self.voice.unwrap_or((0, 0))));
                    return;
                }
                if self.live.is_some() {
                    self.panel = None;
                    self.notify("Encerre sua transmissão antes de assistir");
                    return;
                }
                if self.panel == Some(Panel::Join) && !self.field.trim().eq_ignore_ascii_case(CODE)
                {
                    self.error = "Convite inválido. Use o código de demonstração.".into();
                    return;
                }
                self.inbox = false;
                self.go(Page::Watch);
                self.guest = Guest::Idle;
                self.connection = Connection::Opening(self.time + 1.1);
            }
            ExitViewer if self.real && self.voice.is_some() => self.go(Page::Call),
            ExitViewer => self.go(Page::Home),
            Ask if self.page == Page::Watch && self.connected() => {
                self.guest = Guest::Asked(self.time + 1.55)
            }
            Use => {
                self.guest = match self.guest {
                    Guest::Granted => Guest::Using,
                    Guest::Using => Guest::Granted,
                    g => g,
                }
            }
            Interrupt => {
                if self.page != Page::Watch && self.voice.is_some() {
                    self.go(Page::Call)
                }
                self.clear_access();
                self.mic = false;
                self.studio.tracks[1].on = false;
                self.panel = None;
                self.connection = Connection::Failed
            }
            Retry => {
                self.panel = None;
                self.connection = Connection::Retrying(self.time + 1.5)
            }
            #[cfg(test)]
            Resume => {
                self.connection = Connection::Ready;
                self.panel = None
            }
            Track(i) if i < self.studio.tracks.len() => self.studio.toggle(i),
            Mic if self.mic => self.mic = false,
            Mic if self.panel == Some(Panel::Mic) && self.voice.is_some() && self.connected() => {
                self.go(Page::Call);
                self.mic = true;
                self.paused = false;
                self.panel = None;
            }
            Mic if self.voice.is_some() && self.connected() => self.show(Panel::Mic),
            Mic => self.notify("Entre em um canal de voz para testar o microfone"),
            Mute => {
                self.muted ^= true;
                self.notify(if self.muted {
                    "Vozes silenciadas"
                } else {
                    "Som da demonstração ativado"
                })
            }
            Pause => {
                self.paused ^= true;
                self.mic = false
            }
            Reduce => self.reduced ^= true,
            _ => {}
        }
    }
}
