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
    fn apply(&self, m: &mut Model, bridge: &mut bridge::Bridge) -> Next {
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
            // The picture on screen belongs to another choice.
            bridge.clear();
            m.notify("Essa fonte não está aberta. Escolha outra.");
            Next::Source
        } else if missing {
            m.notify("Um aplicativo de som foi fechado. Confira o som.");
            Next::Sound
        } else {
            Next::Go
        }
    }
}

/// What is missing before a saved choice can go on air.
#[derive(Debug, PartialEq)]
enum Next {
    Go,
    Source,
    Sound,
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
        self.editor = None;
        self.name.clear();
    }
    /// Saved choices for the visual review. Never written to disk.
    pub fn sample(&mut self, m: &Model, b: &bridge::Bridge) {
        self.library.last = Preset::capture("Última transmissão".into(), &m.studio, b);
        self.library.named = ["Jogos com a turma", "Aula"]
            .into_iter()
            .filter_map(|name| Preset::capture(name.into(), &m.studio, b))
            .collect();
    }
    pub fn any(&self) -> bool {
        self.library.last.is_some() || !self.library.named.is_empty()
    }
    /// Starts naming the current choices as a new preset.
    pub fn create(&mut self) {
        self.editor = Some(self.library.named.len());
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
        self.editor = None;
        m.notify("Preset salvo");
        self.persist(m);
        true
    }
}

impl App {
    /// One click transmits. The pencil only loads the choices.
    pub fn preset_row(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let lib = &self.presets.library;
        let mut choice = None;
        let mut x = b.left();
        let last = usize::from(lib.last.is_some());
        let mut area = ui.new_child(UiBuilder::new().max_rect(b).id_salt("preset-row"));
        ScrollArea::horizontal()
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut area, |ui| {
                let origin = ui.max_rect().left() - b.left();
                for (i, item) in lib.last.iter().chain(&lib.named).enumerate() {
                    let named = i.checked_sub(last);
                    let detail = match item.source_index(&self.bridge) {
                        Some(k) => match &self.bridge.targets[k] {
                            Target::Monitor(_) => format!("Monitor {}, {}p", k + 1, item.res),
                            Target::Window(t) => format!("{}, {}p", t.title, item.res),
                        },
                        None => "Escolher nova fonte".into(),
                    };
                    let f = bold(14.);
                    let text_w = width(&p, &item.name, f.clone())
                        .max(width(&p, &detail, normal(12.5)).min(150.))
                        .min(190.);
                    let w = text_w + if named.is_some() { 98. } else { 64. };
                    let card = r(x + origin, b.top(), w, b.height());
                    ui.allocate_rect(card, Sense::hover());
                    let main =
                        card.with_max_x(card.right() - if named.is_some() { 38. } else { 0. });
                    let res = hit_round(
                        ui,
                        main,
                        ("use-preset", i),
                        &format!("Transmitir agora com {}", item.name),
                        15,
                    );
                    let q = ui.painter();
                    let t = hover(&res);
                    q.rect_filled(press(&res, card), 15, white(0.08 + 0.07 * t));
                    let y = card.center().y;
                    q.circle_filled(pos2(card.left() + 25., y), 13., mix(white(0.16), FG, t));
                    solid(q, card.left() + 26., y, ic::PLAY, 12., mix(FG, DARK, t));
                    fit(q, card.left() + 48., y - 9., text_w + 2., &item.name, f, FG);
                    fit(
                        q,
                        card.left() + 48.,
                        y + 9.,
                        text_w + 2.,
                        &detail,
                        normal(12.5),
                        DIM,
                    );
                    tip(&res, "Transmitir agora");
                    if res.clicked() {
                        choice = Some((item.clone(), None));
                    }
                    if let Some(index) = named {
                        let edit = center(card.right() - 23., y, 32., 32.);
                        let res = hit(ui, edit, ("edit-preset", i), "Editar preset");
                        let at = wash(ui.painter(), &res, 10).center();
                        icon(
                            ui.painter(),
                            at.x,
                            at.y,
                            ic::PENCIL_SIMPLE,
                            17.,
                            mix(DIM, FG, hover(&res)),
                        );
                        tip(&res, "Editar preset");
                        if res.clicked() {
                            choice = Some((item.clone(), Some(index)));
                        }
                    }
                    x += w + 8.;
                }
            });
        if let Some((preset, editor)) = choice {
            self.presets.editor = editor;
            self.presets.name = if editor.is_some() {
                preset.name.clone()
            } else {
                String::new()
            };
            let next = preset.apply(&mut self.m, &mut self.bridge);
            self.act(match (next, editor) {
                (Next::Go, None) => Action::PublishPreset,
                // Shows the picture of what was loaded.
                _ => Action::ChooseSource(self.m.studio.source),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use telei::capture::Display;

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
        assert!(!presets.any());
        m.studio.res = 720;
        m.studio.profile = 2;
        m.studio.tracks[1].on = true;
        m.studio.tracks[1].gain = 63;
        presets.remember(&mut m, &b);
        presets.open();
        assert!(presets.any());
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
        assert_eq!(lib.named[0].apply(&mut m, &mut b), Next::Go);
        assert_eq!(m.studio.profile, 2);
        assert_eq!((m.studio.source, m.studio.res, m.studio.fps), (1, 720, 30));
        assert!(m.studio.tracks[1].on);
        assert_eq!(m.studio.tracks[1].gain, 63);
        b.targets.pop();
        assert_eq!(lib.named[0].apply(&mut m, &mut b), Next::Source);
        assert!(b.targets.get(m.studio.source).is_none());
        assert!(m.live.is_none() && m.controller().is_none());
    }
}
