//! Somente preferências sem consentimentos e um vocabulário fechado de eventos.
use crate::model::Model;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub(crate) struct Preferences {
    pub resolution: u32,
    pub fps: u32,
    pub mbps: u32,
    pub volume: u8,
    pub gains: [u8; 2],
    pub reduced: bool,
}

impl Preferences {
    pub fn from_model(m: &Model) -> Self {
        Self {
            resolution: m.studio.res,
            fps: m.studio.fps,
            mbps: m.studio.rate,
            volume: m.volume,
            gains: [m.studio.tracks[0].gain, m.studio.tracks[1].gain],
            reduced: m.reduced,
        }
    }

    pub fn valid(&self) -> bool {
        [720, 1080, 1440].contains(&self.resolution)
            && [30, 60].contains(&self.fps)
            && [4, 8, 12, 18, 24, 36, 50].contains(&self.mbps)
            && self.volume <= 100
            && self.gains.iter().all(|&g| g <= 100)
    }

    pub fn apply(self, m: &mut Model) -> bool {
        if !self.valid() {
            return false;
        }
        m.studio.res = self.resolution;
        m.studio.fps = self.fps;
        m.studio.rate = self.mbps;
        m.volume = self.volume;
        m.reduced = self.reduced;
        for (t, g) in m.studio.tracks.iter_mut().zip(self.gains) {
            t.gain = g;
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    Started,
    Idle,
    Hosting,
    Viewing,
    Failure,
    Finished,
}

fn record(dir: &Path, event: Event) -> std::io::Result<()> {
    let path = dir.join("diagnostico.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() >= 256 * 1024) {
        fs::rename(&path, dir.join("anterior.log"))?;
    }
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(
        file,
        "{} {} {event:?}",
        now.as_secs(),
        env!("CARGO_PKG_VERSION")
    )
}

pub struct Local {
    pub(crate) dir: PathBuf,
    prefs: Preferences,
    last: Instant,
    state: Event,
    failure: bool,
}

impl Local {
    pub fn open(m: &mut Model) -> Option<Self> {
        if !m.real {
            return None;
        }
        let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Telei");
        let local = Self::load(m, dir)?;
        telei::diagnostics::start_webrtc_log(&local.dir, env!("CARGO_PKG_VERSION"));
        Some(local)
    }

    fn load(m: &mut Model, dir: PathBuf) -> Option<Self> {
        fs::create_dir_all(&dir).ok()?;
        let _ = record(&dir, Event::Started);
        let path = dir.join("preferencias-v1.bin");
        if path.exists()
            && !fs::metadata(&path).is_ok_and(|meta| {
                meta.len() < 128
                    && fs::read(&path)
                        .ok()
                        .and_then(|b| postcard::from_bytes::<Preferences>(&b).ok())
                        .is_some_and(|p| p.apply(m))
            })
        {
            m.notify("Preferências inválidas. Usando os valores padrão.");
        }
        Some(Self {
            dir,
            prefs: Preferences::from_model(m),
            last: Instant::now(),
            state: Event::Idle,
            failure: false,
        })
    }

    fn save(&mut self, m: &Model) -> anyhow::Result<()> {
        let prefs = Preferences::from_model(m);
        if prefs != self.prefs {
            let tmp = self
                .dir
                .join(format!("preferencias-{}.tmp", std::process::id()));
            fs::write(&tmp, postcard::to_allocvec(&prefs)?)?;
            fs::rename(tmp, self.dir.join("preferencias-v1.bin"))?;
            self.prefs = prefs;
        }
        Ok(())
    }

    pub fn update(&mut self, m: &mut Model, failed: bool) {
        let state = if m.live.is_some() {
            Event::Hosting
        } else if !m.wanted().is_empty() {
            Event::Viewing
        } else {
            Event::Idle
        };
        if state != self.state {
            let _ = record(&self.dir, state);
            self.state = state;
        }
        if failed && !self.failure {
            let _ = record(&self.dir, Event::Failure);
        }
        self.failure = failed;
        if self.last.elapsed() >= Duration::from_secs(2) {
            if self.save(m).is_err() {
                m.notify("Falha ao salvar as preferências.");
            }
            self.last = Instant::now();
        }
    }

    pub fn finish(&mut self, m: &Model) {
        let _ = self.save(m);
        let _ = record(&self.dir, Event::Finished);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_without_permits_names_or_codes() {
        let dir = std::env::temp_dir().join(format!("telei-prefs-{}", std::process::id()));
        let mut m = Model::demo();
        let mut local = Local::load(&mut m, dir.clone()).unwrap();
        m.studio.tracks[1].on = true;
        m.studio.tracks[1].gain = 39;
        m.studio.res = 720;
        m.volume = 27;
        m.reduced = true;
        m.live = Some(0.);
        m.field = "telei1-privado".into();
        local.update(&mut m, true);
        local.finish(&m);
        let mut restored = Model::demo();
        Local::load(&mut restored, dir.clone()).unwrap();
        assert_eq!(
            Preferences::from_model(&m),
            Preferences::from_model(&restored)
        );
        assert!(!restored.studio.tracks[1].on && restored.live.is_none());
        let log = fs::read_to_string(dir.join("diagnostico.log")).unwrap();
        assert!(log.contains("Hosting") && log.contains("Failure") && !log.contains("privado"));
        fs::write(dir.join("preferencias-v1.bin"), [255]).unwrap();
        let mut fresh = Model::demo();
        Local::load(&mut fresh, dir.clone()).unwrap();
        assert_eq!(fresh.studio.res, 1080);
        fs::remove_file(dir.join("diagnostico.log")).unwrap();
        fs::remove_file(dir.join("preferencias-v1.bin")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
