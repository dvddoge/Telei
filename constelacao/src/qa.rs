//! Native QA goes through eframe's swap-chain capture, including GPU callbacks.
use super::*;
const FRAMES: &[(&str, u32, u32)] = &[
    ("chamada", 1440, 900),
    ("ampla", 1600, 990),
    ("media", 1000, 700),
    ("compacta", 720, 620),
    ("minima", 560, 520),
    ("inicio", 1320, 820),
    ("amigos", 1040, 740),
    ("convites", 960, 720),
    ("comunidades", 1320, 820),
    ("mensagens", 1220, 780),
    ("vazio", 780, 590),
    ("perfil", 1160, 740),
    ("configuracoes", 1240, 800),
    ("fonte", 1320, 820),
    ("qualidade", 1100, 730),
    ("audio", 1180, 790),
    ("previa", 1160, 740),
    ("ao-vivo", 1320, 820),
    ("acesso", 1160, 740),
    ("permissoes", 1130, 740),
    ("assistir", 1050, 700),
    ("falha", 940, 660),
    ("reconectar", 800, 640),
    ("painel", 680, 620),
    ("foco", 1320, 820),
    ("editar", 980, 680),
    ("participantes", 1320, 820),
    ("movimento-reduzido", 1120, 720),
    ("inicio-estreito", 560, 520),
    ("assistir-estreito", 560, 520),
    ("texto-longo", 1000, 680),
    ("canal-novo", 840, 630),
    ("sem-voz", 560, 520),
    ("controle-ativo", 1000, 720),
    ("convite", 1100, 700),
    ("fonte-pequena", 560, 520),
    ("convite-invalido", 940, 680),
    ("busca", 1150, 740),
    ("presenca", 1400, 850),
    ("audio-estreito", 560, 520),
    ("resumo", 560, 520),
    ("musica", 1320, 810),
    ("direta", 1060, 740),
    ("bilhete", 560, 520),
    ("ajustes", 560, 520),
    ("mapa", 560, 520),
    ("voz", 1100, 760),
    ("microfone", 560, 520),
    ("atalhos", 980, 720),
    ("mix", 1100, 720),
    ("online", 1280, 820),
    ("login", 1320, 820),
    ("cadastro", 1320, 820),
    ("confirmacao", 1320, 820),
    ("login-menor", 720, 620),
    ("login-limite", 870, 600),
    ("login-erro", 560, 520),
    ("login-privado", 1320, 820),
    ("cadastro-menor", 560, 520),
    ("conta-inicio", 1320, 820),
    ("conta-vazia", 1040, 740),
    ("conta-amigos", 1320, 820),
    ("conta-amigos-media", 1040, 740),
    ("conta-amigos-pequena", 560, 520),
    ("conta-pedidos", 1000, 700),
    ("conta-busca", 1150, 740),
    ("conta-servidores", 1320, 820),
    ("conta-servidor", 1160, 740),
    ("conta-convite", 1120, 710),
    ("conta-voz", 1440, 900),
    ("conta-oito", 560, 520),
    ("conta-ao-vivo", 1320, 820),
    ("conta-ajustes", 1100, 780),
    ("conta-solo", 1320, 820),
    ("conta-aguardando", 1050, 700),
];
pub struct Review {
    step: usize,
    count: usize,
    started: Instant,
    flow: bool,
}
impl Review {
    pub fn new(ctx: &Context) -> Self {
        ctx.set_pixels_per_point(1.);
        Self {
            step: if std::env::args().any(|s| s == "--qa-conta") {
                FRAMES.iter().position(|frame| frame.0 == "login").unwrap()
            } else {
                0
            },
            count: 0,
            started: Instant::now(),
            flow: std::env::args().any(|s| s == "--fluxos"),
        }
    }
    pub fn input(&self, raw: &mut RawInput) {
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        if !self.flow {
            raw.events.push(Event::PointerGone);
            return;
        }
        raw.focused = true;
        let Some(gesture) = FLOW.get(self.step) else {
            return;
        };
        let modifiers = Modifiers::default();
        match *gesture {
            Click(x, y) if (6..=9).contains(&self.count) => {
                let pos = pos2(x, y);
                raw.events.push(Event::PointerMoved(pos));
                if self.count >= 8 {
                    raw.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: self.count == 8,
                        modifiers,
                    });
                }
            }
            Type(msg) if self.count == 8 => raw.events.push(Event::Text(msg.into())),
            Press(key) if (8..=9).contains(&self.count) => raw.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed: self.count == 8,
                repeat: false,
                modifiers,
            }),
            _ => {}
        }
    }
    pub fn advance(&mut self, app: &mut App, ctx: &Context) {
        ctx.request_repaint();
        if self.flow {
            if self.step == 0 && self.count == 0 {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1320., 820.)));
            }
            self.count += 1;
            if self.count >= 25 {
                if self.step == 32 && !app.m.connected()
                    || self.step == 44 && matches!(app.m.guest, Guest::Asked(_))
                {
                    assert!(self.count < 800);
                    return;
                }
                let m = &app.m;
                eprintln!(
                    "{} {:?}  {:?} {:?}  {:?}",
                    self.step, FLOW[self.step], m.page, m.panel, m.guest
                );
                verify(self.step, m, ctx);
                self.step += 1;
                self.count = 0;
                if self.step == FLOW.len() {
                    eprintln!("Fluxo validado");
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                }
            }
            return;
        }
        let Some(&(name, w, h)) = FRAMES.get(self.step) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        if self.count == 0 {
            self.started = Instant::now();
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w as f32, h as f32)));
            app.drawer = false;
            app.sidebar = true;
            app.m = Model::demo();
            app.m.step(app.previous);
            app.motion = Default::default();
            let m = &mut app.m;
            use Action::*;
            match name {
                "inicio" | "inicio-estreito" => m.act(Go(Page::Home)),
                "sem-voz" => {
                    m.act(Disconnect);
                    m.toast = None
                }
                "voz" => m.act(Open(Panel::Devices)),
                "microfone" => m.act(Open(Panel::Mic)),
                "atalhos" => m.act(Open(Panel::Help)),
                "mix" => m.act(Open(Panel::MixSettings)),
                s if s.starts_with("login")
                    || s.starts_with("cadastro")
                    || s == "confirmacao"
                    || s.starts_with("conta-") =>
                {
                    app.bridge.configure(m);
                    m.act(Go(Page::Home));
                    app.online = Default::default();
                    app.online.preview(s, m, &mut app.bridge);
                }
                "online" => {
                    m.act(Go(Page::Friends));
                    app.friend_tab = 1;
                    app.spotlight = 2
                }
                "convite" => m.act(Open(Panel::Invite)),
                "canal-novo" => {
                    m.act(Open(Panel::Channel(false)));
                    m.field = "Clube do livro".into()
                }
                "controle-ativo" => {
                    m.act(Publish);
                    m.act(Open(Panel::Access(2)));
                    m.act(Keyboard);
                    m.act(Apply(2));
                    m.toast = None
                }
                "texto-longo" => {
                    m.people[0].name = "Davi de Oliveira Almeida".into();
                    m.groups[0].text[0] = "Conversas sobre o evento".into();
                    let t = Thread::Channel((0, 0));
                    m.act(Go(Page::Chat(t)));
                    m.drafts.insert(t,"A gente pode começar pelo Vale das Torres. Depois eu mostro como passar pela ponte estreita e a gente troca de piloto na próxima estação. ".repeat(3));
                    m.act(Send(t));
                }
                "amigos" | "busca" | "presenca" => {
                    m.act(Go(Page::Friends));
                    if name == "busca" {
                        m.query = "procura".into()
                    }
                }
                "musica" => {
                    m.studio.source = 3;
                    m.act(Track(3));
                    m.act(Publish)
                }
                "direta" => m.act(Go(Page::Chat(Thread::Direct(1)))),
                "convites" | "bilhete" => m.act(Go(Page::Invites)),
                "comunidades" | "mapa" => m.act(Go(Page::Explore)),
                "mensagens" => m.act(Go(Page::Chat(Thread::Channel((0, 0))))),
                "vazio" => m.act(Go(Page::Chat(Thread::Direct(4)))),
                "perfil" => m.act(Go(Page::Profile(0))),
                "configuracoes" | "ajustes" => m.act(Go(Page::Settings)),
                "fonte" | "fonte-pequena" => m.act(Open(Panel::Source)),
                "qualidade" => m.act(Open(Panel::Quality)),
                "audio" | "audio-estreito" => {
                    m.act(Track(2));
                    m.act(Track(3));
                    m.act(Open(Panel::Mixer))
                }
                "previa" | "resumo" => {
                    m.studio.source = 2;
                    m.act(Track(2));
                    m.act(Open(Panel::Preview))
                }
                "ao-vivo" | "acesso" | "permissoes" => {
                    m.studio.source = 2;
                    m.act(Publish);
                    if name == "acesso" {
                        m.act(Open(Panel::Controls))
                    }
                    if name == "permissoes" {
                        m.act(Admit(1));
                        m.act(Open(Panel::Access(1)));
                        m.rights.mouse = true
                    }
                }
                "assistir" | "assistir-estreito" => {
                    m.act(Watch);
                    m.connection = Connection::Ready
                }
                "falha" => m.act(Interrupt),
                "reconectar" => {
                    m.act(Interrupt);
                    m.act(Retry)
                }
                "painel" => app.drawer = true,
                "foco" => m.act(Focus(2)),
                "editar" => m.act(Open(Panel::Edit)),
                "participantes" => m.act(Open(Panel::People)),
                "movimento-reduzido" => m.act(Reduce),
                "convite-invalido" => {
                    m.act(Open(Panel::Join));
                    m.field = "incorreto".into();
                    m.act(Watch)
                }
                _ => {}
            }
        }
        self.count += 1;
        if self.step == 0 && self.count == 30 {
            self.started = Instant::now();
        }
        if self.count == if self.step == 0 { 210 } else { 26 } {
            if self.step == 0 {
                eprintln!(
                    "180 quadros a 1440x900 em {:.3} s ({:.1} quadros/s)",
                    self.started.elapsed().as_secs_f64(),
                    180. / self.started.elapsed().as_secs_f64()
                );
            }
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        if let Some(pic) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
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
            eprintln!(
                "{name} {}x{} frames={} {:?}",
                pic.width(),
                pic.height(),
                self.count,
                self.started.elapsed()
            );
            self.step += 1;
            self.count = 0;
        }
        assert!(self.count < 500, "Tempo esgotado ao capturar {name}");
    }
}
// End-to-end checks. Events enter this window's egui input queue, never the OS.
#[derive(Copy, Clone, Debug)]
enum Gesture {
    Click(f32, f32),
    Type(&'static str),
    Key(Key),
    Idle,
}
use Gesture::{Click, Idle, Key as Press, Type};
const FLOW: &[Gesture] = &[
    Click(784., 760.),
    Click(773., 490.),
    Click(1001., 658.),
    Click(750., 448.),
    Click(1001., 658.),
    Click(1082., 440.),
    Click(1001., 658.),
    Click(1001., 658.),
    Click(741., 538.),
    Click(864., 401.),
    Click(864., 401.),
    Click(896., 403.),
    Click(822., 599.),
    Press(Key::F8),
    Click(795., 760.),
    Click(822., 523.),
    Click(155., 236.),
    Click(630., 766.),
    Type("Cheguei à Órbita"),
    Press(Key::Enter),
    Click(38., 117.),
    Click(168., 154.),
    Click(705., 239.),
    Type("zzzzz"),
    Click(157., 205.),
    Click(1196., 262.),
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Click(1092., 760.),
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Idle,
    Click(1092., 760.),
    Press(Key::Escape),
    Press(Key::Escape),
    Click(140., 700.),
    Press(Key::Num2),
    Press(Key::Num3),
    Press(Key::Escape),
    Click(546., 759.),
    Press(Key::Escape),
    Press(Key::Tab),
    Click(319., 782.),
    Click(1263., 349.),
    Click(1263., 349.),
    Click(540., 661.),
    Click(822., 555.),
    Click(758., 556.),
];
fn verify(step: usize, m: &Model, ctx: &Context) {
    let expect = |p| assert_eq!(m.panel, Some(p), "passo {step}");
    match step {
        0 => expect(Panel::Source),
        1 => assert_eq!(m.studio.source, 2),
        2 => expect(Panel::Quality),
        3 => assert_eq!(m.studio.fps, 30),
        4 => expect(Panel::Mixer),
        5 => assert!(m.studio.tracks[2].on),
        6 => expect(Panel::Preview),
        7 => assert!(m.live.is_some()),
        8 => expect(Panel::Controls),
        9 => assert_eq!(m.access[1], Access::Watching(Rights::default())),
        10 => expect(Panel::Access(1)),
        11 => assert!(m.rights.mouse && !m.rights.keys),
        12 => assert_eq!(m.controller(), Some(1)),
        13 => assert!(m.controller().is_none() && m.panel.is_none()),
        14 => expect(Panel::End),
        15 => assert!(m.live.is_none()),
        16 => assert_eq!(m.page, Page::Chat(Thread::Channel((0, 0)))),
        19 => assert_eq!(
            m.messages[&Thread::Channel((0, 0))].last().unwrap().body,
            "Cheguei à Órbita"
        ),
        20 => assert_eq!(m.page, Page::Home),
        21 => assert_eq!(m.page, Page::Friends),
        23 => assert_eq!(m.query, "zzzzz"),
        24 => assert_eq!(m.page, Page::Invites),
        25 => assert_eq!(m.page, Page::Watch),
        33 => assert!(matches!(m.guest, Guest::Asked(_))),
        45 => assert_eq!(m.guest, Guest::Using),
        46 => assert_eq!(m.guest, Guest::Granted),
        47 => assert_eq!(m.page, Page::Home),
        48 => assert_eq!(m.page, Page::Call),
        49 => assert_eq!(m.focus, Some(1)),
        50 => assert_eq!(m.focus, Some(2)),
        51 => assert!(m.focus.is_none()),
        52 => expect(Panel::Mic),
        53 => assert!(!m.mic && m.panel.is_none()),
        54 => assert!(ctx.memory(|mem| mem.focused()).is_some()),
        55 => assert_eq!(m.page, Page::Settings),
        56 => assert!(m.reduced),
        57 => assert!(!m.reduced),
        58 => expect(Panel::Link),
        59 => assert_eq!(m.connection, Connection::Failed),
        60 => assert!(matches!(m.connection, Connection::Retrying(_))),
        _ => {}
    }
}
