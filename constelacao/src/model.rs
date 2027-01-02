//! Local interface state. There are no captures, transport handles or OS input here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Friends,
    Server,
    Call,
}
/// How the call shows who is on air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Stage {
    Solo,
    Grid,
    #[default]
    People,
}
/// How large my own picture appears in this window now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    Off,
    Small,
    Large,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Profile,
    Sound,
    General,
    Account,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Settings(Tab),
    Invite,
    NewGroup,
    Channel,
    Source,
    Mixer,
    Controls,
    /// Rights of one viewer, open inside the same panel as `Controls`.
    Access(usize),
    Link,
    /// Leaving or changing rooms ends a broadcast, so it asks first.
    Leave,
    Switch,
    Update,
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
            (true, true) => "Controla mouse e teclado",
            (true, false) => "Controla o mouse",
            (false, true) => "Controla o teclado",
            _ => "Só assistindo",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Access {
    #[default]
    Outside,
    Watching(Rights),
}
#[derive(Clone, Debug)]
pub struct Person {
    pub id: u64,
    pub name: String,
    pub avatar: usize,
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
pub const RATES: [u32; 7] = [4, 8, 12, 18, 24, 36, 50];
/// Fictitious sources of the demonstration.
pub const SOURCES: [(&str, u32, u32, usize); 4] = [
    ("Monitor 1", 2560, 1440, 0),
    ("Monitor 2", 1920, 1080, 2),
    ("Horizonte", 1920, 1080, 3),
    ("Nebulosa", 1280, 720, 4),
];
impl Studio {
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
pub enum Action {
    Go(Page),
    Open(Panel),
    Back,
    Close,
    Disconnect,
    CreateGroup,
    CreateChannel,
    ChooseSource(usize),
    Resolution(u32),
    FrameRate(u32),
    BitRate(u32),
    SetProfile(usize),
    PublishPreset,
    Gain(usize, u8),
    Mouse,
    Keyboard,
    Publish,
    Stop,
    Refuse(usize),
    Apply(usize),
    Revoke,
    Look(Stage),
    Watch(u64),
    Listen(u64),
    Ask,
    Use,
    Track(usize),
    Mic,
    Mute,
    Reduce,
    /// Hides or shows my own picture to me. Whoever watches keeps watching.
    Veil,
}
pub struct Toast {
    pub text: String,
    pub until: f64,
    /// A person who just went on air, one click away.
    pub watch: Option<u64>,
}
pub struct Model {
    /// Captures and transmits. The demonstration only draws.
    pub real: bool,
    pub page: Page,
    pub panel: Option<Panel>,
    pub voice: bool,
    pub room: String,
    pub people: Vec<Person>,
    pub studio: Studio,
    pub live: Option<f64>,
    /// I prefer not to see my own picture.
    pub veiled: bool,
    pub access: [Access; 6],
    pub rights: Rights,
    pub guest: Guest,
    pub stage: Stage,
    /// Screens announced in the room, in the order people appear.
    pub on_air: Vec<u64>,
    pub focus: Option<u64>,
    /// Only one screen is heard at a time.
    pub sound: Option<u64>,
    pub volume: u8,
    pub reduced: bool,
    pub started: f64,
    pub field: String,
    pub error: String,
    pub toast: Option<Toast>,
    pub time: f64,
}
impl Model {
    pub fn demo() -> Self {
        Self {
            real: false,
            page: Page::Home,
            panel: None,
            voice: false,
            room: String::new(),
            people: vec![Person {
                id: 0,
                name: "Visitante".into(),
                avatar: 0,
            }],
            studio: Default::default(),
            live: None,
            veiled: false,
            access: Default::default(),
            rights: Default::default(),
            guest: Guest::Idle,
            stage: Stage::People,
            on_air: vec![],
            focus: None,
            sound: None,
            volume: 75,
            reduced: false,
            started: 0.,
            field: String::new(),
            error: String::new(),
            toast: None,
            time: 0.,
        }
    }
    pub fn person(&self, id: u64) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }
    pub fn name_of(&self, id: u64) -> &str {
        self.person(id).map_or("Alguém", |p| p.name.as_str())
    }
    pub fn me(&self) -> u64 {
        self.people.first().map_or(0, |p| p.id)
    }
    /// The screen this PC is sending.
    pub fn mine(&self, id: u64) -> bool {
        self.live.is_some() && self.me() == id
    }
    /// Every screen that can take the stage, mine first.
    pub fn screens(&self) -> Vec<u64> {
        let mine = self.live.map(|_| self.me());
        mine.into_iter()
            .chain(self.on_air.iter().copied())
            .collect()
    }
    pub fn mirror(&self) -> Mirror {
        if self.live.is_none() || self.veiled || self.page != Page::Call {
            return Mirror::Off;
        }
        match self.stage {
            Stage::People => Mirror::Small,
            Stage::Grid => Mirror::Large,
            Stage::Solo if self.focus.is_some_and(|id| self.mine(id)) => Mirror::Large,
            Stage::Solo => Mirror::Off,
        }
    }
    pub fn controller(&self) -> Option<usize> {
        self.access
            .iter()
            .position(|a| matches!(a,Access::Watching(g) if g.any()))
    }
    pub fn audience(&self) -> usize {
        self.access
            .iter()
            .filter(|a| **a != Access::Outside)
            .count()
    }
    /// The screens worth receiving now. Others only cost the network of
    /// whoever is sending them.
    pub fn wanted(&self) -> Vec<u64> {
        if !self.voice {
            return vec![];
        }
        match self.stage {
            Stage::People => vec![],
            Stage::Solo => self
                .focus
                .into_iter()
                .filter(|id| !self.mine(*id))
                .collect(),
            Stage::Grid => self.side_by_side(),
        }
    }
    /// Up to four screens fit without shrinking the text inside them, and
    /// each one costs a whole video. The one being watched always stays.
    pub fn side_by_side(&self) -> Vec<u64> {
        let mut list: Vec<_> = self.on_air.iter().copied().take(4).collect();
        if let Some(id) = self.focus.filter(|id| self.on_air.contains(id))
            && !list.contains(&id)
        {
            list[3] = id;
        }
        list
    }
    /// What the stage shows side by side. Mine costs no network.
    pub fn mosaic(&self) -> Vec<u64> {
        let mine = self.live.map(|_| self.me());
        mine.into_iter().chain(self.side_by_side()).collect()
    }
    pub fn notify(&mut self, t: impl Into<String>) {
        self.toast = Some(Toast {
            text: t.into(),
            until: self.time + 3.2,
            watch: None,
        })
    }
    pub fn step(&mut self, now: f64) {
        self.time = now;
        if self.toast.as_ref().is_some_and(|t| t.until < now) {
            self.toast = None
        }
        if !self.real && matches!(self.guest,Guest::Asked(end) if end<=now) {
            self.guest = Guest::Granted;
            self.notify("Controle liberado na demonstração");
        }
    }
    /// Follows who starts and stops transmitting without opening a screen
    /// that nobody asked to see.
    pub fn tune(&mut self, on_air: Vec<u64>) {
        if on_air == self.on_air {
            return;
        }
        let old = std::mem::replace(&mut self.on_air, on_air);
        if self.sound.is_some_and(|id| !self.on_air.contains(&id)) {
            self.sound = None;
        }
        if let Some(gone) = self
            .focus
            .filter(|id| !self.on_air.contains(id) && !self.mine(*id))
        {
            let name = self.name_of(gone).to_owned();
            self.guest = Guest::Idle;
            // Side by side keeps the others. Alone, there is nothing left to see.
            self.focus = None;
            if self.stage == Stage::Solo {
                self.stage = Stage::People;
            }
            if self.voice {
                self.notify(format!("{name} parou de transmitir"));
            }
        }
        self.settle();
        if let Some(&id) = self.on_air.iter().find(|id| !old.contains(id))
            && self.voice
            && !self.wanted().contains(&id)
        {
            self.toast = Some(Toast {
                text: format!("{} começou a transmitir", self.name_of(id)),
                until: self.time + 7.,
                watch: Some(id),
            });
        }
    }
    /// One screen does not need a place beside it.
    fn settle(&mut self) {
        let left = self.screens();
        if self.stage == Stage::Grid && left.len() < 2 {
            self.stage = Stage::People;
            if let Some(&id) = left.first() {
                self.stage = Stage::Solo;
                self.focus = Some(id);
                if !self.mine(id) {
                    self.sound = Some(id);
                }
            }
        }
    }
    fn show(&mut self, p: Panel) {
        self.panel = Some(p);
        self.error.clear();
        if matches!(p, Panel::NewGroup | Panel::Channel) {
            self.field.clear();
        }
        if let Panel::Access(i) = p {
            self.rights = match self.access[i] {
                Access::Watching(g) => g,
                Access::Outside => Rights::default(),
            }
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
        if self.focus.is_some_and(|id| self.mine(id)) {
            self.focus = None;
            if self.stage == Stage::Solo {
                self.stage = Stage::People;
            }
        }
        self.live = None;
        self.veiled = false;
        self.settle();
        for track in &mut self.studio.tracks {
            track.on = false;
        }
    }
    /// Nothing from one room survives into the next.
    pub fn leave(&mut self) {
        self.stop();
        self.voice = false;
        self.stage = Stage::People;
        self.on_air.clear();
        self.focus = None;
        self.sound = None;
        self.panel = None;
        if self.page == Page::Call {
            self.page = Page::Home;
        }
    }
    pub fn act(&mut self, a: Action) {
        use Action::*;
        match a {
            Go(Page::Call) if !self.voice => {}
            Go(p) => {
                self.page = p;
                self.panel = None;
                self.error.clear();
            }
            Open(p) => self.show(p),
            Close => {
                self.panel = None;
                self.error.clear()
            }
            Back => match self.panel {
                Some(Panel::Access(_)) => self.show(Panel::Controls),
                _ => self.panel = None,
            },
            Disconnect => self.leave(),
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
            BitRate(v) if self.live.is_none() && RATES.contains(&v) => self.studio.rate = v,
            SetProfile(i) if self.live.is_none() && i < PROFILES.len() => self.studio.profile = i,
            Gain(i, v) => {
                if let Some(track) = self.studio.tracks.get_mut(i) {
                    track.gain = v.min(100)
                }
            }
            Mouse => self.rights.mouse ^= true,
            Keyboard => self.rights.keys ^= true,
            Publish | PublishPreset if self.voice && self.live.is_none() => {
                self.live = Some(self.time);
                if !self.real {
                    self.access[0] = Access::Watching(Rights::default());
                    self.access[1] = Access::Watching(Rights::default());
                }
                self.page = Page::Call;
                self.panel = None;
                // My picture takes the center at once, without taking away
                // the screen I was already watching.
                match self.stage {
                    Stage::Solo if self.focus.is_some() => self.act(Look(Stage::Grid)),
                    Stage::Grid => {}
                    _ => self.act(Watch(self.me())),
                }
            }
            Stop => {
                self.stop();
                self.panel = None;
                self.notify("Transmissão encerrada")
            }
            Refuse(_) | Apply(_) if self.real => {}
            Refuse(i) => {
                self.access[i] = Access::Outside;
                self.show(Panel::Controls);
            }
            Apply(i) if self.live.is_some() && self.access[i] != Access::Outside => {
                if self.controller().is_some_and(|c| c != i) && self.rights.any() {
                    self.error =
                        "Outra pessoa está no controle. Retire o acesso dela antes.".into();
                    return;
                }
                self.access[i] = Access::Watching(self.rights);
                self.show(Panel::Controls);
            }
            Revoke => {
                let active = self.controller().is_some() || self.guest != Guest::Idle;
                self.clear_access();
                if matches!(self.panel, Some(Panel::Access(_))) {
                    self.show(Panel::Controls)
                }
                self.notify(if active {
                    "Todo o controle foi retirado"
                } else {
                    "Ninguém está no controle"
                })
            }
            Watch(id) if self.voice && (self.on_air.contains(&id) || self.mine(id)) => {
                if self.focus != Some(id) {
                    self.guest = Guest::Idle;
                }
                self.focus = Some(id);
                // My own sound would only come back as an echo.
                if !self.mine(id) {
                    self.sound = Some(id);
                }
                self.stage = Stage::Solo;
                self.page = Page::Call;
                self.panel = None;
                if self.toast.as_ref().is_some_and(|t| t.watch.is_some()) {
                    self.toast = None;
                }
            }
            Look(Stage::Solo) if self.voice => {
                if let Some(id) = self
                    .focus
                    .filter(|id| self.on_air.contains(id) || self.mine(*id))
                    .or(self.on_air.first().copied())
                    .or(self.screens().first().copied())
                {
                    self.act(Watch(id));
                }
            }
            Look(Stage::Grid) if self.voice && self.screens().len() > 1 => {
                self.guest = Guest::Idle;
                self.stage = Stage::Grid;
                if self.sound.is_none() {
                    self.sound = self
                        .focus
                        .filter(|id| !self.mine(*id))
                        .or(self.on_air.first().copied());
                }
            }
            Look(Stage::People) => {
                self.guest = Guest::Idle;
                self.stage = Stage::People;
            }
            Listen(id) => self.sound = (self.sound != Some(id)).then_some(id),
            Ask if self.focus.is_some_and(|id| !self.mine(id)) && self.stage == Stage::Solo => {
                self.guest = Guest::Asked(self.time + 1.55)
            }
            Use => {
                self.guest = match self.guest {
                    Guest::Granted => Guest::Using,
                    Guest::Using => Guest::Granted,
                    g => g,
                }
            }
            Track(i) if i < self.studio.tracks.len() => self.studio.toggle(i),
            Reduce => self.reduced ^= true,
            Veil if self.live.is_some() => self.veiled ^= true,
            _ => {}
        }
    }
}
