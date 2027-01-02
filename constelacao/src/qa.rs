//! Pictures and walkthroughs of the demonstration. Frames come from eframe's
//! swap chain, including GPU callbacks. Clicks enter this window's own queue,
//! never the system, and find each control by its accessible name.
use super::*;
use gate::Face;

const FRAMES: &[(&str, u32, u32)] = &[
    ("chamada", 1440, 900),
    ("chamada-pessoas", 1440, 900),
    ("chamada-grade", 1440, 900),
    ("chamada-livre", 1440, 900),
    ("chamada-propria", 1440, 900),
    ("chamada-propria-oculta", 1320, 820),
    ("chamada-propria-livre", 1440, 900),
    ("chamada-propria-pessoas", 1440, 900),
    ("chamada-sinal", 1440, 900),
    ("chamada-porta", 1440, 900),
    ("chamada-porta-sinal", 1440, 900),
    ("chamada-controle", 1440, 900),
    ("chamada-repouso", 1440, 900),
    ("chamada-transmitindo", 1440, 900),
    ("chamada-pedido", 1440, 900),
    ("chamada-aviso", 1440, 900),
    ("chamada-menu", 1440, 900),
    ("chamada-abrindo", 1320, 820),
    ("chamada-falha", 1320, 820),
    ("chamada-sozinho", 1320, 820),
    ("chamada-oito", 1320, 820),
    ("chamada-grade-falha", 1320, 820),
    ("chamada-ampla", 1920, 1000),
    ("chamada-media", 1040, 720),
    ("chamada-menor", 720, 620),
    ("chamada-minima", 560, 520),
    ("chamada-minima-pessoas", 560, 520),
    ("chamada-minima-grade", 560, 520),
    ("chamada-minima-propria", 560, 520),
    ("chamada-minima-lateral", 560, 520),
    ("inicio", 1440, 900),
    ("inicio-em-sala", 1320, 820),
    ("inicio-vazio", 1320, 820),
    ("inicio-minimo", 560, 520),
    ("amigos", 1320, 820),
    ("amigos-pedidos", 1040, 720),
    ("amigos-adicionar", 1040, 720),
    ("amigos-ninguem", 1040, 720),
    ("amigos-minimo", 560, 520),
    ("servidor", 1320, 820),
    ("servidor-fantasmas", 1320, 820),
    ("servidor-horizonte", 1320, 820),
    ("servidor-vertice", 1320, 820),
    ("servidor-jardim", 1320, 820),
    ("servidor-remover", 1040, 720),
    ("servidor-minimo", 560, 520),
    ("convidar", 1320, 820),
    ("criar-servidor", 1320, 820),
    ("nova-sala", 1320, 820),
    ("estudio", 1440, 900),
    ("estudio-real", 1440, 900),
    ("estudio-medio", 1040, 720),
    ("estudio-minimo", 560, 520),
    ("som", 1320, 820),
    ("espectadores", 1320, 820),
    ("permissoes", 1320, 820),
    ("conexao", 1320, 820),
    ("sair", 1320, 820),
    ("ajustes-perfil", 1320, 820),
    ("ajustes-som", 1320, 820),
    ("ajustes-geral", 1320, 820),
    ("ajustes-conta", 1320, 820),
    ("atualizacao", 1320, 820),
    ("atualizacao-aviso", 1320, 820),
    ("atualizacao-pronta", 1320, 820),
    ("atualizacao-minima", 560, 520),
    ("ajustes-minimo", 560, 520),
    ("movimento-reduzido", 1320, 820),
    ("login", 1440, 900),
    ("login-preenchido", 1920, 1000),
    ("login-enviando", 1320, 820),
    ("login-guardada", 1320, 820),
    ("login-erro", 1040, 720),
    ("login-atualizacao", 1320, 820),
    ("login-minimo", 560, 520),
    ("cadastro", 1440, 900),
    ("cadastro-conta", 1440, 900),
    ("cadastro-minimo", 560, 520),
    ("cadastro-conta-minimo", 560, 520),
    ("cadastro-media", 720, 820),
    ("confirmacao", 1320, 820),
    ("privado", 1320, 820),
    ("entrando", 1440, 900),
    ("entrando-demora", 1320, 820),
    ("entrando-falha", 1320, 820),
    ("entrando-minimo", 560, 520),
    ("abertura-1", 1440, 900),
    ("abertura-2", 1440, 900),
    ("abertura-3", 1440, 900),
    ("abertura-login", 1440, 900),
];

pub struct Review {
    list: Vec<(&'static str, u32, u32)>,
    step: usize,
    count: usize,
    since: Instant,
    /// Where the pointer is during the walkthrough.
    aim: Option<Pos2>,
    flow: bool,
}

impl Review {
    pub fn new(ctx: &Context) -> Self {
        ctx.set_pixels_per_point(1.);
        // Names after the mode choose only some of the pictures.
        let names: Vec<_> = std::env::args()
            .skip(1)
            .filter(|s| !s.starts_with("--"))
            .collect();
        let account = std::env::args().any(|s| s == "--qa-conta");
        let flow = std::env::args().any(|s| s == "--fluxos");
        if flow {
            *TRACE.lock().unwrap() = Some(vec![]);
        }
        Self {
            list: FRAMES
                .iter()
                .copied()
                .filter(|f| {
                    names.is_empty()
                        || names.iter().any(|n| {
                            if FRAMES.iter().any(|x| x.0 == n) {
                                f.0 == n
                            } else {
                                f.0.starts_with(n.as_str())
                            }
                        })
                })
                .filter(|f| !account || !f.0.starts_with("chamada"))
                .collect(),
            step: 0,
            count: 0,
            since: Instant::now(),
            aim: None,
            flow,
        }
    }
    pub fn input(&self, raw: &mut RawInput) {
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        raw.focused = true;
        if !self.flow {
            // The pointer rests on a frame to show how it opens.
            match self.list.get(self.step).map_or("", |f| f.0) {
                "chamada-porta" => raw.events.push(Event::PointerMoved(pos2(869., 260.))),
                "chamada-porta-sinal" => raw.events.push(Event::PointerMoved(pos2(500., 590.))),
                _ => raw.events.push(Event::PointerGone),
            }
            return;
        }
        let Some((gesture, _)) = FLOW.get(self.step) else {
            return;
        };
        match *gesture {
            Click(_) => {
                let Some(pos) = self.aim else { return };
                raw.events.push(Event::PointerMoved(pos));
                if (4..=5).contains(&self.count) {
                    raw.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: self.count == 4,
                        modifiers: Modifiers::default(),
                    });
                }
            }
            Write(msg) if self.count == 4 => raw.events.push(Event::Text(msg.into())),
            Press(key, modifiers) if (4..=5).contains(&self.count) => {
                raw.modifiers = modifiers;
                raw.events.push(Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: self.count == 4,
                    repeat: false,
                    modifiers,
                });
            }
            _ => {}
        }
    }

    fn walk(&mut self, app: &mut App, ctx: &Context) {
        let seen = TRACE.lock().unwrap().replace(vec![]).unwrap_or_default();
        if self.step == 0 && self.count == 0 && self.since.elapsed() < Duration::from_millis(900) {
            return;
        }
        let Some((gesture, check)) = FLOW.get(self.step) else {
            return;
        };
        self.count += 1;
        if let Click(label) = gesture {
            // Follows the control while it moves into place.
            // The exact name wins, then the largest surface that carries it.
            let found = seen
                .iter()
                .filter(|s| s.0.starts_with(label))
                .max_by_key(|s| (s.0 == *label, s.1.area() as u32));
            if let Some((_, b)) = found {
                let at = b.center();
                let steady = self.aim.is_some_and(|old| old.distance(at) < 0.5);
                self.aim = Some(at);
                if !steady && self.count <= 3 {
                    self.count = 0;
                    return;
                }
            } else if self.count <= 3 {
                assert!(
                    self.since.elapsed() < Duration::from_secs(6),
                    "passo {}: não encontrei {label:?}",
                    self.step
                );
                self.count = 0;
                return;
            }
        }
        if self.count < 8 {
            return;
        }
        if check(app) {
            eprintln!("{:2} {gesture:?}", self.step);
            self.step += 1;
            self.count = 0;
            self.aim = None;
            self.since = Instant::now();
            if self.step == FLOW.len() {
                eprintln!("Fluxo validado");
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        } else {
            assert!(
                self.since.elapsed() < Duration::from_secs(14),
                "passo {} {gesture:?}: {:?} {:?} {:?} {:?}",
                self.step,
                app.m.page,
                app.m.panel,
                app.m.stage,
                app.m.guest
            );
        }
    }

    pub fn advance(&mut self, app: &mut App, ctx: &Context) {
        ctx.request_repaint();
        if self.flow {
            self.walk(app, ctx);
            return;
        }
        let Some(&(name, w, h)) = self.list.get(self.step) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        if self.count == 0 {
            self.since = Instant::now();
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w as f32, h as f32)));
            prepare(app, ctx, name);
        }
        self.count += 1;
        // Long enough for every movement to land.
        let settled = self.since.elapsed() > Duration::from_millis(950);
        let opening = match name {
            "abertura-1" => Some((gate::Face::Wait, 0.62)),
            "abertura-2" => Some((gate::Face::Wait, 0.86)),
            "abertura-3" => Some((gate::Face::Wait, 1.02)),
            "abertura-login" => Some((gate::Face::Login, 0.80)),
            _ => None,
        };
        if let Some((face, at)) = opening {
            let (mark, ..) = gate::places(ctx.content_rect(), face);
            app.gate.freeze(mark, app.previous, at);
        }
        if name == "chamada-repouso" {
            app.moved = app.previous - 9.;
        }
        if settled && self.count < 10_000 {
            self.count = 10_000;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        if let Some(pic) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            std::fs::create_dir_all("previas").unwrap();
            let file = std::fs::File::create(format!("previas/{name}.png")).unwrap();
            let mut encoder = png::Encoder::new(file, pic.width() as u32, pic.height() as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_compression(png::Compression::Fast);
            let bytes: Vec<u8> = pic.pixels.iter().flat_map(|c| c.to_array()).collect();
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&bytes)
                .unwrap();
            eprintln!("{name} {}x{}", pic.width(), pic.height());
            self.step += 1;
            self.count = 0;
        }
        assert!(
            self.since.elapsed() < Duration::from_secs(20),
            "Tempo esgotado ao capturar {name}"
        );
    }
}

fn prepare(app: &mut App, ctx: &Context, name: &str) {
    use Action::*;
    app.side = name != "chamada-propria-livre"
        && !matches!(name, "chamada-minima" | "chamada-livre" | "chamada-repouso");
    app.drawer = name == "chamada-minima-lateral";
    app.menu = false;
    app.moved = app.previous;
    app.heard.clear();
    app.loud.clear();
    app.motion = Default::default();
    app.m = Model::demo();
    app.m.step(app.previous);
    app.bridge = Default::default();
    app.online = Default::default();
    app.presets = Default::default();
    app.updates = update::Updates::rehearsal();
    ctx.style_mut(|s| s.animation_time = 0.15);
    let first = name.split('-').next().unwrap_or(name);
    let now = app.previous;
    if matches!(
        first,
        "login" | "cadastro" | "confirmacao" | "privado" | "entrando"
    ) {
        app.online.pose(name);
        let face = app.online.face();
        let ago = match name {
            "entrando-demora" => 9.,
            "entrando" | "entrando-minimo" => 1.5,
            _ => 0.,
        };
        app.gate.pose(face, false, now - ago);
        let sun = app.online.daylight(face, ago);
        app.gate.breathe(sun, 0., Vec2::ZERO, 9., false);
        if name == "login-atualizacao" {
            app.updates.pose(false);
        }
        return;
    }
    app.gate.pose(gate::Face::Login, true, now);
    let (m, bridge, online) = (&mut app.m, &mut app.bridge, &mut app.online);
    online.rehearse(m, bridge);
    if let Some(demo) = &mut online.demo {
        match name {
            // Real screens have no picture before someone opens them.
            "chamada-sinal" | "chamada-porta-sinal" => demo.stuck = Some(4),
            "chamada-abrindo" | "chamada-falha" => demo.stuck = Some(4),
            "chamada-grade-falha" => {
                demo.stuck = Some(4);
                demo.on_air = 2;
            }
            "chamada-sozinho" | "chamada-oito" => demo.on_air = 0,
            _ => {}
        }
    }
    let room = comms::Room::Channel(1);
    let inside = first == "chamada"
        || matches!(
            first,
            "estudio" | "som" | "espectadores" | "permissoes" | "conexao" | "sair" | "movimento"
        )
        || name == "inicio-em-sala";
    online.stage_view(m, bridge, |v| {
        if inside {
            v.chat.calls.push((1, room));
        }
        match name {
            "chamada-sozinho" => v.chat.calls.retain(|c| c.0 == 1),
            "chamada-oito" => {
                v.chat.calls.extend([(7, room), (8, room)]);
                v.users[2].name = "Nicolas de Oliveira Lima".into();
            }
            "inicio-vazio" => {
                v.chat = Default::default();
                v.friends.clear();
                v.incoming.clear();
            }
            "convidar" => v.chat.groups[0].members.truncate(3),
            _ => {}
        }
    });
    m.tune(online.routes().iter().map(|r| r.0).collect());
    m.started = m.time - 2531.;
    if inside && name != "chamada-sozinho" {
        online.levels[1] = [0.73, 1., 0.6, 0.8];
        online.mic = true;
    }
    m.toast = None;
    match name {
        "chamada-pessoas" | "chamada-minima-pessoas" | "chamada-sozinho" | "chamada-oito" => {}
        "chamada-grade" | "chamada-minima-grade" => {
            m.act(Watch(2));
            m.act(Look(Stage::Grid));
        }
        "chamada-grade-falha" => {
            bridge
                .screens
                .push(bridge::Screen::lost(4, "A conexão com essa tela caiu"));
            m.act(Watch(2));
            m.act(Look(Stage::Grid));
        }
        "chamada-abrindo" => m.act(Watch(4)),
        "chamada-falha" => {
            bridge
                .screens
                .push(bridge::Screen::lost(4, "A conexão com essa tela caiu"));
            m.act(Watch(4));
        }
        "chamada-controle" => {
            m.act(Watch(2));
            m.guest = Guest::Granted;
            m.act(Use);
        }
        "chamada-transmitindo" => {
            m.act(Watch(2));
            m.act(Publish);
        }
        "chamada-propria" | "chamada-propria-livre" | "chamada-minima-propria" => m.act(Publish),
        "chamada-propria-oculta" => {
            m.act(Publish);
            m.act(Veil);
        }
        "chamada-propria-pessoas" => {
            m.act(Publish);
            m.act(Look(Stage::People));
        }
        "chamada-sinal" | "chamada-porta" | "chamada-porta-sinal" => {}
        "chamada-pedido" => {
            m.act(Publish);
            bridge.ask = Some(bridge::Ask {
                id: 2,
                name: "Luna".into(),
                code: "K7-2M".into(),
                busy: false,
                since: Instant::now(),
            });
        }
        "chamada-aviso" => {
            m.act(Watch(2));
            m.toast = Some(Toast {
                text: "Theo começou a transmitir".into(),
                until: m.time + 9.,
                watch: Some(5),
            });
        }
        "chamada-menu" => {
            m.act(Watch(2));
            app.menu = true;
        }
        "movimento-reduzido" => {
            m.act(Watch(2));
            m.act(Reduce);
            ctx.style_mut(|s| s.animation_time = 0.);
        }
        n if n.starts_with("chamada") => m.act(Watch(2)),
        "inicio-em-sala" => m.act(Go(Page::Home)),
        "amigos" | "amigos-minimo" => m.act(Go(Page::Friends)),
        "amigos-pedidos" => {
            online.people.tab = 2;
            m.act(Go(Page::Friends));
        }
        "amigos-adicionar" => {
            online.people.tab = 3;
            m.act(Go(Page::Friends));
        }
        "amigos-ninguem" => {
            online.look_for("zzzz");
            m.act(Go(Page::Friends));
        }
        "servidor" | "servidor-remover" | "servidor-minimo" | "convidar" | "nova-sala" => {
            online.current_server = Some(1);
            m.act(Go(Page::Server));
            match name {
                "servidor-remover" => online.pending_remove = Some(3),
                "convidar" => m.act(Open(Panel::Invite)),
                "nova-sala" => {
                    m.act(Open(Panel::Channel));
                    m.field = "Clube do livro".into();
                }
                _ => {}
            }
        }
        // The other landscapes, each behind its own server.
        "servidor-fantasmas" | "servidor-horizonte" | "servidor-vertice" | "servidor-jardim" => {
            online.current_server = Some(match name {
                "servidor-fantasmas" => 2,
                "servidor-horizonte" => 3,
                "servidor-vertice" => 4,
                _ => 5,
            });
            m.act(Go(Page::Server));
        }
        "criar-servidor" => m.act(Open(Panel::NewGroup)),
        "estudio" | "estudio-medio" | "estudio-minimo" => {
            m.act(ChooseSource(2));
            m.act(Track(2));
            m.act(Open(Panel::Source));
            app.windows = true;
        }
        "estudio-real" => {
            bridge.configure(m);
            for (k, w) in [(0, 2560), (1, 1920)] {
                bridge.targets.push(
                    telei::capture::Display {
                        handle: k,
                        x: k as i32 * 2560,
                        y: 0,
                        w,
                        h: w * 9 / 16,
                    }
                    .into(),
                );
            }
            m.act(Open(Panel::Source));
            bridge.frame = Some(app.art.code(ctx).clone());
            app.presets.sample(m, bridge);
            app.windows = false;
        }
        "som" | "espectadores" | "permissoes" | "sair" => {
            m.act(Publish);
            m.act(Track(0));
            m.act(Open(match name {
                "som" => Panel::Mixer,
                "espectadores" => Panel::Controls,
                "sair" => Panel::Leave,
                _ => Panel::Access(1),
            }));
            m.rights.mouse = name == "permissoes";
        }
        "conexao" => m.act(Open(Panel::Link)),
        "atualizacao" | "atualizacao-aviso" | "atualizacao-pronta" | "atualizacao-minima" => {
            app.updates.pose(name == "atualizacao-pronta");
            if name != "atualizacao-aviso" {
                m.act(Open(Panel::Update));
            }
        }
        "ajustes-perfil" => m.act(Open(Panel::Settings(Tab::Profile))),
        "ajustes-som" | "ajustes-minimo" => m.act(Open(Panel::Settings(Tab::Sound))),
        "ajustes-geral" => m.act(Open(Panel::Settings(Tab::General))),
        "ajustes-conta" => m.act(Open(Panel::Settings(Tab::Account))),
        _ => {}
    }
}

#[derive(Copy, Clone, Debug)]
enum Gesture {
    Click(&'static str),
    Write(&'static str),
    Press(Key, Modifiers),
    Wait,
}
use Gesture::{Click, Press, Wait, Write};
const PLAIN: Modifiers = Modifiers::NONE;
type Step = (Gesture, fn(&App) -> bool);
/// What someone does, and what must be true afterwards.
const FLOW: &[Step] = &[
    (Click("Entrar em Black Hole"), |a| {
        a.m.page == Page::Call && a.m.voice && !a.online.mic && a.m.wanted().is_empty()
    }),
    (Click("Assistir à tela de Luna"), |a| {
        a.m.stage == Stage::Solo && a.m.focus == Some(2) && a.m.sound == Some(2)
    }),
    (Click("Pedir controle"), |a| {
        matches!(a.m.guest, Guest::Asked(_) | Guest::Granted)
    }),
    (Wait, |a| a.m.guest == Guest::Granted),
    (Click("Usar controle"), |a| a.m.guest == Guest::Using),
    (Press(Key::Escape, PLAIN), |a| a.m.guest == Guest::Granted),
    (Click("Lado a lado"), |a| {
        a.m.stage == Stage::Grid && a.m.wanted().len() == 3 && a.m.guest == Guest::Idle
    }),
    (Click("Ouvir esta tela"), |a| {
        a.m.sound.is_some_and(|id| id != 2)
    }),
    (Click("Ver só a tela de Theo"), |a| {
        a.m.focus == Some(5) && a.m.sound == Some(5)
    }),
    (Press(Key::Num3, PLAIN), |a| a.m.stage == Stage::People),
    (Click("Transmitir"), |a| a.m.panel == Some(Panel::Source)),
    (Click("Janelas"), |a| a.windows),
    (Click("Horizonte"), |a| a.m.studio.source == 2),
    (Click("30"), |a| a.m.studio.fps == 30),
    (Click("Sistema"), |a| a.m.studio.tracks[0].on),
    (Click("Transmitir agora"), |a| {
        a.m.live.is_some()
            && a.m.panel.is_none()
            && (a.m.stage, a.m.focus) == (Stage::Solo, Some(1))
            && a.m.mirror() == Mirror::Large
            && a.m.wanted().is_empty()
    }),
    (Click("Ocultar prévia"), |a| {
        a.m.veiled && a.m.live.is_some() && a.m.mirror() == Mirror::Off
    }),
    (Click("Mostrar prévia"), |a| !a.m.veiled),
    (Press(Key::Num3, PLAIN), |a| a.m.stage == Stage::People),
    (Click("Ver sua tela"), |a| a.m.focus == Some(1)),
    (Click("Lado a lado"), |a| {
        a.m.stage == Stage::Grid && a.m.mosaic().len() == 4 && a.m.wanted().len() == 3
    }),
    (Click("Ver só a sua tela"), |a| {
        (a.m.stage, a.m.focus) == (Stage::Solo, Some(1))
    }),
    (Click("Transmitindo"), |a| {
        a.m.panel == Some(Panel::Controls) && a.m.controller().is_none()
    }),
    (Click("Permissões"), |a| {
        a.m.panel == Some(Panel::Access(1)) && !a.m.rights.any()
    }),
    (Click("Mouse"), |a| a.m.rights.mouse && !a.m.rights.keys),
    (Click("Aplicar"), |a| a.m.controller() == Some(1)),
    (Press(Key::F8, PLAIN), |a| a.m.controller().is_none()),
    (Press(Key::Escape, PLAIN), |a| a.m.panel.is_none()),
    (Wait, |a| a.bridge.ask.as_ref().is_some_and(|k| k.armed())),
    (Click("Só o mouse"), |a| {
        a.m.controller() == Some(0) && a.bridge.ask.is_none()
    }),
    (Click("Jogando"), |a| a.m.panel == Some(Panel::Switch)),
    (Click("Trocar de sala"), |a| {
        a.m.live.is_none() && a.m.room == "Jogando" && a.m.controller().is_none()
    }),
    (Click("Ligar microfone"), |a| a.online.mic),
    (Press(Key::M, Modifiers::COMMAND), |a| !a.online.mic),
    (Click("Mais opções"), |a| a.menu),
    (Click("Conexão"), |a| a.m.panel == Some(Panel::Link)),
    (Press(Key::Escape, PLAIN), |a| a.m.panel.is_none()),
    (Press(Key::B, Modifiers::COMMAND), |a| !a.side),
    (Click("Mostrar barra lateral"), |a| a.side),
    (Click("Início"), |a| {
        a.m.page == Page::Home && a.online.in_call()
    }),
    (Click("Voltar à chamada"), |a| a.m.page == Page::Call),
    (Click("Sair da sala"), |a| {
        !a.online.in_call() && a.m.page == Page::Server
    }),
    (Click("Nova sala"), |a| a.m.panel == Some(Panel::Channel)),
    (Write("Cinema"), |a| a.m.field == "Cinema"),
    (Press(Key::Enter, PLAIN), |a| {
        a.m.panel.is_none() && has_room(a, "Cinema")
    }),
    (Click("Criar servidor"), |a| {
        a.m.panel == Some(Panel::NewGroup)
    }),
    (Write("Turma"), |a| a.m.field == "Turma"),
    (Press(Key::Enter, PLAIN), |a| {
        a.m.page == Page::Server && members(a, "Turma") == 1
    }),
    (Click("Convidar amigos"), |a| {
        a.m.panel == Some(Panel::Invite)
    }),
    (Click("Convidar"), |a| members(a, "Turma") == 2),
    (Press(Key::Escape, PLAIN), |a| a.m.panel.is_none()),
    (Click("Início"), |a| a.m.page == Page::Home),
    (Click("Amigos"), |a| {
        a.m.page == Page::Friends && a.online.people.tab == 2
    }),
    (Click("Aceitar"), |a| {
        a.online.view().is_some_and(|v| v.friends.contains(&7))
    }),
    (Click("Adicionar"), |a| a.online.people.tab == 3),
    (Click("Editar perfil"), |a| {
        a.m.panel == Some(Panel::Settings(Tab::Profile))
    }),
    (Click("Personagem 3"), |_| true),
    (Click("Salvar perfil"), |a| a.m.people[0].avatar == 2),
    (Click("Geral"), |a| {
        a.m.panel == Some(Panel::Settings(Tab::General))
    }),
    (Click("Movimento reduzido"), |a| a.m.reduced),
    (Click("Movimento reduzido"), |a| !a.m.reduced),
    (Click("Procurar atualizações"), |a| {
        matches!(a.updates.state(), update::State::Offered(_))
    }),
    (Click("Ver atualização"), |a| {
        a.m.panel == Some(Panel::Update)
    }),
    (Click("Baixar atualização"), |a| {
        matches!(a.updates.state(), update::State::Ready(..))
    }),
    (Click("Instalar ao fechar"), |a| {
        a.updates.leaving == Some(false) && a.m.panel.is_none()
    }),
    (Click("Instala ao fechar"), |a| {
        a.m.panel == Some(Panel::Update)
    }),
    (Click("Reiniciar e atualizar"), |a| {
        a.updates.state() == update::State::Idle && a.m.panel.is_none()
    }),
    (Press(Key::Escape, PLAIN), |a| a.m.panel.is_none()),
    (Click("Editar perfil"), |a| {
        a.m.panel == Some(Panel::Settings(Tab::Profile))
    }),
    (Click("Conta"), |a| {
        a.m.panel == Some(Panel::Settings(Tab::Account))
    }),
    (Click("Sair da conta"), |a| {
        !a.online.signed_in() && a.gate.face == Face::Login && a.m.panel.is_none()
    }),
    (Click("Entrar"), |a| a.online.error.contains("e-mail")),
    (Click("Criar conta"), |a| {
        a.gate.face == Face::Who && a.online.error.is_empty()
    }),
    (Click("Continuar"), |a| {
        a.gate.face == Face::Who && !a.online.error.is_empty()
    }),
    (Click("Personagem 4"), |a| a.online.guest() == 3),
    (Click("Nome"), |_| true),
    (Write("Marina"), |_| true),
    (Press(Key::Enter, PLAIN), |a| a.gate.face == Face::Account),
    (Click("Voltar"), |a| a.gate.face == Face::Who),
    (Click("Continuar"), |a| a.gate.face == Face::Account),
    (Click("E-mail"), |_| true),
    (Write("marina@exemplo.com"), |_| true),
    (Click("Senha"), |_| true),
    (Write("segredo1"), |_| true),
    (Click("Criar conta"), |a| a.online.busy()),
    (Click("Cancelar"), |a| {
        !a.online.busy() && a.gate.face == Face::Account
    }),
    (Click("Senha"), |_| true),
    (Write("segredo1"), |_| true),
    (Press(Key::Enter, PLAIN), |a| a.online.busy()),
    (Wait, |a| a.gate.face == Face::Confirm && !a.online.busy()),
    (Click("Corrigir"), |a| a.gate.face == Face::Account),
    (Click("Entrar"), |a| a.gate.face == Face::Login),
    (Click("Já tenho um código"), |a| {
        a.gate.face == Face::Confirm
    }),
    (Click("Código"), |_| true),
    (Write("123456"), |_| true),
    (Press(Key::Enter, PLAIN), |a| a.online.busy()),
    (Wait, |a| a.online.signed_in() && a.m.page == Page::Home),
    (Click("Amigos"), |a| a.m.page == Page::Friends),
];
fn has_room(a: &App, name: &str) -> bool {
    a.online.view().is_some_and(|v| {
        v.chat
            .groups
            .iter()
            .any(|g| g.channels.iter().any(|c| c.1 == name))
    })
}
fn members(a: &App, name: &str) -> usize {
    a.online.view().map_or(0, |v| {
        v.chat
            .groups
            .iter()
            .find(|g| g.name == name)
            .map_or(0, |g| g.members.len())
    })
}
