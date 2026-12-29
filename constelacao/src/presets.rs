use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use telei::capture::Target;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
enum SourceKey {
    Monitor(i32, i32, u32, u32),
    Window((isize, u32, u32)),
}

impl From<&Target> for SourceKey {
    fn from(t: &Target) -> Self {
        match t {
            Target::Monitor(d) => Self::Monitor(d.x, d.y, d.w, d.h),
            Target::Window(w) => Self::Window(w.identity()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Preset {
    name: String,
    source: SourceKey,
    res: u32,
    fps: u32,
    rate: u32,
    #[serde(default)]
    profile: usize,
    // System and microphone first, then selected applications by name and PID.
    tracks: Vec<(String, bool, u8)>,
}

impl Preset {
    fn capture(name: String, s: &Studio, bridge: &bridge::Bridge) -> Option<Self> {
        Some(Self {
            name,
            source: bridge.targets.get(s.source)?.into(),
            res: s.res,
            fps: s.fps,
            rate: s.rate,
            profile: s.profile,
            tracks: s
                .tracks
                .iter()
                .enumerate()
                .filter(|(i, t)| *i < 2 || t.on)
                .map(|(_, t)| (t.name.clone(), t.on, t.gain))
                .collect(),
        })
    }
    fn valid(&self) -> bool {
        [720, 1080, 1440].contains(&self.res)
            && [30, 60].contains(&self.fps)
            && [4, 8, 12, 18, 24, 36, 50].contains(&self.rate)
            && self.profile < crate::model::PROFILES.len()
            && self.tracks.len() >= 2
            && self.tracks.iter().all(|(_, _, g)| *g <= 100)
            && (!self.tracks[0].1 || self.tracks.len() == 2)
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 32
    }
    fn source_index(&self, bridge: &bridge::Bridge) -> Option<usize> {
        bridge
            .targets
            .iter()
            .position(|t| SourceKey::from(t) == self.source)
    }
    fn apply(&self, m: &mut Model, bridge: &mut bridge::Bridge) -> Panel {
        if self.tracks.len() > 2 {
            bridge.programs(m);
        }
        let s = &mut m.studio;
        s.res = self.res;
        s.fps = self.fps;
        s.rate = self.rate;
        s.profile = self.profile;
        s.source = self.source_index(bridge).unwrap_or(usize::MAX);
        for t in &mut s.tracks {
            t.on = false;
        }
        let mut missing = false;
        for (i, (name, on, gain)) in self.tracks.iter().enumerate() {
            let track = if i < 2 {
                s.tracks.get_mut(i)
            } else {
                s.tracks[2..].iter_mut().find(|t| t.name == *name)
            };
            if let Some(t) = track {
                t.on = *on;
                t.gain = *gain;
            } else {
                missing = true;
            }
        }
        if s.source == usize::MAX {
            m.notify("Fonte indisponível. Escolha outra para continuar.");
            Panel::Source
        } else if missing {
            m.notify("Um aplicativo de áudio saiu. Confira o mixer.");
            Panel::Mixer
        } else {
            Panel::Preview
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Library {
    last: Option<Preset>,
    named: Vec<Preset>,
}

#[derive(Default)]
pub struct Presets {
    library: Library,
    file: Option<PathBuf>,
    pub visible: bool,
    pub name: String,
    editor: Option<usize>,
}
impl Presets {
    pub fn load(local: Option<&local::Local>, m: &mut Model) -> Self {
        let Some(local) = local else {
            return Self::default();
        };
        let file = local.dir.join("presets-v1.json");
        let mut result = Self {
            file: Some(file.clone()),
            ..Default::default()
        };
        if file.exists() {
            match fs::read(file)
                .ok()
                .and_then(|b| serde_json::from_slice::<Library>(&b).ok())
            {
                Some(lib) if lib.last.iter().chain(&lib.named).all(Preset::valid) => {
                    result.library = lib
                }
                _ => m.notify("Não foi possível ler os presets salvos."),
            }
        }
        result
    }
    fn persist(&self, m: &mut Model) {
        let write = || -> anyhow::Result<()> {
            let file = self
                .file
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Sem pasta local"))?;
            let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&tmp, serde_json::to_vec(&self.library)?)?;
            fs::rename(tmp, file)?;
            Ok(())
        };
        if write().is_err() {
            m.notify("Presets disponíveis apenas nesta sessão. Falha ao salvar no PC.");
        }
    }
    pub fn remember(&mut self, m: &mut Model, b: &bridge::Bridge) {
        self.library.last = Preset::capture("Última transmissão".into(), &m.studio, b);
        self.persist(m);
    }
    pub fn open(&mut self) {
        self.visible = self.library.last.is_some() || !self.library.named.is_empty();
        self.editor = None;
        self.name.clear();
    }
    pub fn editing(&self) -> bool {
        self.editor.is_some()
    }
    pub fn save_named(&mut self, m: &mut Model, b: &bridge::Bridge) -> bool {
        let Some(index) = self.editor else {
            return false;
        };
        let name = self.name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            m.notify("Digite um nome para o preset.");
            return false;
        }
        if self
            .library
            .last
            .iter()
            .any(|p| p.name.to_lowercase() == name.to_lowercase())
            || self
                .library
                .named
                .iter()
                .enumerate()
                .any(|(i, p)| i != index && p.name.to_lowercase() == name.to_lowercase())
        {
            m.notify("Esse nome já está em uso. Escolha outro.");
            return false;
        }
        let Some(preset) = Preset::capture(name.to_owned(), &m.studio, b) else {
            return false;
        };
        if index == self.library.named.len() {
            self.library.named.push(preset);
        } else {
            self.library.named[index] = preset;
        }
        m.notify("Preset salvo");
        self.persist(m);
        true
    }
}

impl App {
    pub fn preset_list(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let x = b.left();
        let y = b.top();
        let w = b.width();
        title(&p, x, y + 38., w - 48., "Presets de transmissão", 24., FG);
        text(
            &p,
            x,
            y + 74.,
            "Clique em Usar para transmitir imediatamente.",
            normal(14.),
            SOFT,
        );
        let area = r(x, y + 103., w, b.height() - 186.);
        let lib = &self.presets.library;
        let mut choice = None;
        scroll(
            ui,
            area,
            "presets",
            (lib.named.len() + usize::from(lib.last.is_some())) as f32 * 99.,
            |u, b| {
                for (i, item) in lib.last.iter().chain(&lib.named).enumerate() {
                    let named = i.checked_sub(usize::from(lib.last.is_some()));
                    let row = r(b.left(), b.top() + i as f32 * 99., b.width() - 12., 90.);
                    let cy = row.center().y;
                    let end = row.right();
                    card(
                        u.painter(),
                        row,
                        13,
                        if i == 0 { rgb(0x302647) } else { PANEL },
                        if i == 0 { rgb(0x675184) } else { LINE },
                    );
                    let label = match item.source_index(&self.bridge) {
                        Some(k) => match &self.bridge.targets[k] {
                            Target::Monitor(_) => format!("Monitor {}", k + 1),
                            Target::Window(t) => t.title.clone(),
                        },
                        None => "Escolher nova fonte".into(),
                    };
                    let audio = item
                        .tracks
                        .iter()
                        .filter(|(_, on, _)| *on)
                        .map(|(n, _, _)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let space = row.width() - 151.;
                    fit(
                        u.painter(),
                        x + 15.,
                        cy - 22.,
                        space,
                        &item.name,
                        bold(16.),
                        FG,
                    );
                    fit(
                        u.painter(),
                        x + 15.,
                        cy + 1.,
                        space,
                        &format!("{}p  ·  {} fps  ·  {} Mb/s", item.res, item.fps, item.rate),
                        normal(13.),
                        IRIS,
                    );
                    fit(
                        u.painter(),
                        x + 15.,
                        cy + 22.,
                        space,
                        &format!(
                            "{label}  ·  {}",
                            if audio.is_empty() {
                                "Sem áudio"
                            } else {
                                &audio
                            }
                        ),
                        normal(12.),
                        SOFT,
                    );
                    if btn(
                        u,
                        r(
                            end - 117.,
                            cy - if named.is_none() { 19. } else { 36. },
                            105.,
                            36.,
                        ),
                        ("use-preset", i),
                        "",
                        "Usar",
                        if i == 0 { Primary } else { Quiet },
                    ) {
                        choice = Some((item.clone(), None));
                    }
                    if let Some(index) = named
                        && btn(
                            u,
                            r(end - 117., cy + 3., 105., 32.),
                            ("edit-preset", i),
                            "",
                            "Editar",
                            Ghost,
                        )
                    {
                        choice = Some((item.clone(), Some(index)));
                    }
                }
            },
        );
        line(&p, x, b.bottom() - 77., w);
        if btn(
            ui,
            r(x, b.bottom() - 60., 170., 42.),
            "manual",
            "",
            "Configurar agora",
            Ghost,
        ) {
            self.presets.visible = false;
        }
        if btn(
            ui,
            r(b.right() - 181., b.bottom() - 61., 181., 44.),
            "new-preset",
            ic::PLUS,
            "Criar preset",
            Primary,
        ) {
            self.presets.editor = Some(lib.named.len());
            self.presets.visible = false;
        }
        if let Some((preset, editor)) = choice {
            self.presets.visible = false;
            self.presets.editor = editor;
            self.presets.name = preset.name.clone();
            let next = preset.apply(&mut self.m, &mut self.bridge);
            if let Some(action) = preset_action(next, editor) {
                self.act(action);
            }
        }
    }
}

fn preset_action(next: Panel, editor: Option<usize>) -> Option<Action> {
    match (next, editor) {
        (Panel::Source, _) => None,
        (Panel::Preview, None) => Some(Action::PublishPreset),
        _ => Some(Action::Open(next)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use telei::capture::Display;

    #[test]
    fn use_publishes_only_a_complete_preset() {
        assert!(matches!(
            preset_action(Panel::Preview, None),
            Some(Action::PublishPreset)
        ));
        assert!(matches!(
            preset_action(Panel::Preview, Some(0)),
            Some(Action::Open(Panel::Preview))
        ));
        assert!(matches!(
            preset_action(Panel::Mixer, None),
            Some(Action::Open(Panel::Mixer))
        ));
        assert!(preset_action(Panel::Source, None).is_none());
    }

    #[test]
    fn first_run_then_reuse_edit_and_reselect_missing_source() {
        let mut m = Model::demo();
        let mut b = bridge::Bridge::default();
        b.configure(&mut m);
        let screen = Display {
            handle: 1,
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        b.targets.push(screen.into());
        let file =
            std::env::temp_dir().join(format!("telei-presets-test-{}.json", std::process::id()));
        let mut presets = Presets {
            file: Some(file.clone()),
            ..Default::default()
        };
        presets.open();
        assert!(!presets.visible);
        m.studio.res = 720;
        m.studio.profile = 2;
        m.studio.tracks[1].on = true;
        m.studio.tracks[1].gain = 63;
        presets.remember(&mut m, &b);
        presets.open();
        assert!(presets.visible);
        presets.editor = Some(0);
        presets.name = "  Jogos ".into();
        assert!(presets.save_named(&mut m, &b));
        presets.editor = Some(1);
        presets.name = "jogos".into();
        assert!(!presets.save_named(&mut m, &b));
        presets.editor = Some(0);
        presets.name = "Aula".into();
        m.studio.fps = 30;
        assert!(presets.save_named(&mut m, &b));
        let lib: Library = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        fs::remove_file(file).unwrap();
        assert_eq!(lib.named.len(), 1);
        assert_eq!(lib.named[0].name, "Aula");
        assert!(lib.named[0].valid());
        let mut old = serde_json::to_value(&lib.named[0]).unwrap();
        old.as_object_mut().unwrap().remove("profile");
        assert_eq!(serde_json::from_value::<Preset>(old).unwrap().profile, 0);
        assert_eq!(lib.last.unwrap().fps, 60);
        m.studio = Studio::default();
        m.studio.tracks.truncate(2);
        b.targets.insert(
            0,
            Display {
                handle: 2,
                x: 1920,
                ..screen
            }
            .into(),
        );
        assert_eq!(lib.named[0].apply(&mut m, &mut b), Panel::Preview);
        assert_eq!(m.studio.profile, 2);
        assert_eq!((m.studio.source, m.studio.res, m.studio.fps), (1, 720, 30));
        assert!(m.studio.tracks[1].on);
        assert_eq!(m.studio.tracks[1].gain, 63);
        b.targets.pop();
        assert_eq!(lib.named[0].apply(&mut m, &mut b), Panel::Source);
        assert!(b.targets.get(m.studio.source).is_none());
        assert!(m.live.is_none() && m.controller().is_none());
    }
}
