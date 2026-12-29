//! New versions published on GitHub. The app asks for the latest one, downloads
//! its installer only after a click and runs it when the window closes.
use super::*;
use anyhow::{Context as _, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    thread,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/dvddoge/Telei/releases/latest";
const FILES: &str = "https://github.com/dvddoge/Telei/releases/download/";
const PAGE: &str = "https://github.com/dvddoge/Telei/releases/latest";
const LARGEST: u64 = 200 << 20;
const AGAIN: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: Vec<String>,
    url: String,
    pub size: u64,
    sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    /// Asked by hand and nobody answered.
    Unknown,
    Offered(Release),
    Loading(Release, u64),
    Ready(Release, PathBuf),
    Failed(Release, String),
}

#[derive(Default)]
pub struct Updates {
    state: Arc<Mutex<State>>,
    next: Option<Instant>,
    demo: bool,
    /// The app lives where the installer puts it, so it can be replaced.
    installed: bool,
    folder: Option<PathBuf>,
    /// Runs the installer on the way out. True opens the app again.
    pub leaving: Option<bool>,
}

fn number(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

fn installer(version: &str) -> String {
    format!("Telei-Setup-{version}.exe")
}

/// Plain lines out of the text of a release. Titles and markup stay behind.
fn notes(body: &str) -> Vec<String> {
    body.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            l.trim_start_matches(['-', '*', ' '])
                .replace("**", "")
                .replace('`', "")
                .chars()
                .filter(|c| !c.is_control())
                .take(160)
                .collect::<String>()
        })
        .filter(|l| !l.is_empty())
        .take(5)
        .collect()
}

/// The published version, when it is newer and complete.
fn newer(body: &str, current: &str) -> Result<Option<Release>> {
    let v: serde_json::Value = serde_json::from_str(body).context("Resposta inválida")?;
    let tag = v["tag_name"].as_str().context("Versão sem número")?;
    let version = tag.trim_start_matches('v');
    let (Some(new), Some(old)) = (number(version), number(current)) else {
        bail!("Número de versão inválido")
    };
    if new <= old {
        return Ok(None);
    }
    let name = installer(version);
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|a| a["name"].as_str() == Some(&name)))
        .context("Versão sem instalador")?;
    let url = asset["browser_download_url"].as_str().unwrap_or_default();
    ensure!(
        url == format!("{FILES}{tag}/{name}"),
        "Endereço inesperado do instalador"
    );
    let size = asset["size"].as_u64().unwrap_or_default();
    ensure!((1..=LARGEST).contains(&size), "Tamanho inesperado");
    let sha256 = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()))
        .context("Instalador sem soma de verificação")?;
    Ok(Some(Release {
        version: version.into(),
        notes: notes(v["body"].as_str().unwrap_or_default()),
        url: url.into(),
        size,
        sha256: sha256.to_ascii_lowercase(),
    }))
}

fn client() -> Result<reqwest::Client> {
    // The same provider the accounts use.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    Ok(reqwest::Client::builder()
        .https_only(!cfg!(test))
        .user_agent(concat!("Telei/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::limited(4))
        .build()?)
}

async fn ask() -> Result<Option<Release>> {
    let answer = client()?
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    // Nothing was published yet.
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let mut answer = answer.error_for_status()?;
    let mut body = vec![];
    while let Some(part) = answer.chunk().await? {
        body.extend_from_slice(&part);
        ensure!(body.len() < 1 << 20, "Resposta grande demais");
    }
    newer(std::str::from_utf8(&body)?, VERSION)
}

fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

/// The final name only exists after the whole file was checked.
async fn fetch(new: &Release, dir: &Path, mut progress: impl FnMut(u64)) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(installer(&new.version));
    let part = path.with_extension("part");
    let mut answer = client()?.get(&new.url).send().await?.error_for_status()?;
    let mut file = fs::File::create(&part)?;
    let mut hash = Sha256::new();
    let mut size = 0;
    while let Some(bytes) = answer.chunk().await? {
        size += bytes.len() as u64;
        ensure!(size <= new.size, "O arquivo veio maior que o publicado");
        hash.update(&bytes);
        file.write_all(&bytes)?;
        progress(size);
    }
    file.sync_all()?;
    drop(file);
    if size != new.size || format!("{:x}", hash.finalize()) != new.sha256 {
        let _ = fs::remove_file(&part);
        bail!("O arquivo não confere com o publicado");
    }
    fs::rename(&part, &path)?;
    Ok(path)
}

fn block<T>(work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(work)
}

fn explain(e: &anyhow::Error) -> String {
    let full = e
        .downcast_ref::<std::io::Error>()
        .is_some_and(|e| e.kind() == std::io::ErrorKind::StorageFull);
    if full {
        "Falta espaço no disco para baixar a atualização.".into()
    } else if e.downcast_ref::<reqwest::Error>().is_some() {
        "O download parou. Confira sua conexão e tente de novo.".into()
    } else {
        format!("{e}.")
    }
}

impl Updates {
    /// Looks at what the last installation left and says how it ended.
    pub fn open() -> (Self, Option<String>) {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let home = base.as_ref().map(|d| d.join("Programs").join("Telei"));
        let installed = std::env::current_exe().is_ok_and(|exe| {
            home.is_some_and(|home| {
                exe.as_os_str()
                    .eq_ignore_ascii_case(home.join("Telei.exe").as_os_str())
            })
        });
        let folder = base.map(|d| d.join("Telei").join("Atualizacao"));
        let news = folder.as_deref().and_then(|dir| finished(dir, VERSION));
        let updates = Self {
            next: Some(Instant::now() + Duration::from_secs(4)),
            installed,
            folder,
            ..Default::default()
        };
        (updates, news)
    }
    pub fn rehearsal() -> Self {
        Self {
            demo: true,
            installed: true,
            ..Default::default()
        }
    }
    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
    #[cfg(test)]
    fn with(state: State) -> Self {
        Self {
            state: Arc::new(Mutex::new(state)),
            ..Default::default()
        }
    }
    pub fn pose(&mut self, ready: bool) {
        let new = sample();
        *self.state.lock().unwrap() = if ready {
            State::Ready(new, PathBuf::new())
        } else {
            State::Offered(new)
        };
    }
    pub fn tick(&mut self) {
        if self.next.is_some_and(|t| t <= Instant::now()) {
            self.next = Some(Instant::now() + AGAIN);
            self.check(false);
        }
    }
    pub fn check(&mut self, asked: bool) {
        let state = self.state.clone();
        let old = {
            let mut now = state.lock().unwrap();
            if !matches!(*now, State::Idle | State::Current | State::Unknown) {
                return;
            }
            std::mem::replace(&mut *now, State::Checking)
        };
        let demo = self.demo;
        thread::spawn(move || {
            let next = if demo {
                thread::sleep(Duration::from_millis(700));
                State::Offered(sample())
            } else {
                match block(ask()) {
                    Ok(Some(new)) => State::Offered(new),
                    Ok(None) => State::Current,
                    Err(_) if asked => State::Unknown,
                    // The next round tries again without bothering anyone.
                    Err(_) => old,
                }
            };
            *state.lock().unwrap() = next;
        });
    }
    pub fn download(&mut self) {
        let state = self.state.clone();
        let new = {
            let mut now = state.lock().unwrap();
            let (State::Offered(new) | State::Failed(new, _)) = &*now else {
                return;
            };
            let new = new.clone();
            *now = State::Loading(new.clone(), 0);
            new
        };
        if self.demo {
            thread::spawn(move || {
                for k in 1..=40 {
                    thread::sleep(Duration::from_millis(50));
                    *state.lock().unwrap() = State::Loading(new.clone(), new.size * k / 40);
                }
                *state.lock().unwrap() = State::Ready(new, PathBuf::new());
            });
            return;
        }
        let Some(dir) = self.folder.clone() else {
            return;
        };
        thread::spawn(move || {
            let done = block(fetch(&new, &dir, |size| {
                *state.lock().unwrap() = State::Loading(new.clone(), size);
            }));
            let next = match done {
                Ok(path) => State::Ready(new.clone(), path),
                Err(e) => State::Failed(new.clone(), explain(&e)),
            };
            *state.lock().unwrap() = next;
        });
    }
    /// Last step before the process ends. The installer waits for it.
    pub fn finish(&self) {
        let (Some(reopen), false, State::Ready(new, path)) =
            (self.leaving, self.demo, self.state())
        else {
            return;
        };
        // A failure leaves the note behind, and the next start tells about it.
        let Some(dir) = path.parent() else { return };
        let _ = fs::write(dir.join(NOTE), &new.version);
        if digest(&path).is_ok_and(|d| d == new.sha256) {
            let mut setup = Command::new(&path);
            setup.args(["/S", "/ATUALIZAR"]);
            if reopen {
                setup.arg("/REABRIR");
            }
            let _ = setup.spawn();
        }
    }
}

const NOTE: &str = "instalando.txt";

fn finished(dir: &Path, current: &str) -> Option<String> {
    let wanted = fs::read_to_string(dir.join(NOTE)).ok();
    for file in fs::read_dir(dir).ok()?.flatten() {
        let name = file.file_name();
        let name = name.to_string_lossy();
        // The installer that just opened this window may still be closing.
        if name == NOTE || name.starts_with("Telei-Setup-") {
            let _ = fs::remove_file(file.path());
        }
    }
    let wanted = wanted?;
    Some(if number(wanted.trim())? <= number(current)? {
        format!("Telei atualizado para a versão {current}")
    } else {
        "A atualização não foi concluída. Você pode tentar de novo.".into()
    })
}

fn sample() -> Release {
    Release {
        version: "9.0.0".into(),
        notes: vec![
            "Várias transmissões lado a lado na mesma sala".into(),
            "Barra lateral que sai da frente enquanto você assiste".into(),
            "Transmitir em um clique com a última configuração".into(),
        ],
        size: 8_912_896,
        ..Default::default()
    }
}

fn megabytes(size: u64) -> String {
    format!("{:.1} MB", size as f64 / 1e6).replace('.', ",")
}

impl App {
    /// Height the sidebar keeps for the notice.
    pub fn update_room(&self) -> f32 {
        let news = matches!(
            self.updates.state(),
            State::Offered(_) | State::Loading(..) | State::Ready(..) | State::Failed(..)
        );
        // Nothing here competes with a call.
        if news && self.m.page != Page::Call {
            60.
        } else {
            0.
        }
    }

    pub fn update_notice(&mut self, ui: &mut Ui, b: Rect) {
        let (title, detail, part) = match self.updates.state() {
            State::Offered(new) => (
                "Atualização disponível",
                format!("Telei {}", new.version),
                None,
            ),
            State::Loading(new, size) => {
                let part = size as f32 / new.size.max(1) as f32;
                (
                    "Baixando atualização",
                    format!("{:.0}%", part * 100.),
                    Some(part),
                )
            }
            State::Ready(new, _) if self.updates.leaving == Some(false) => {
                ("Instala ao fechar", format!("Telei {}", new.version), None)
            }
            State::Ready(new, _) => (
                "Pronta para instalar",
                format!("Telei {}", new.version),
                None,
            ),
            State::Failed(..) => ("Atualização parada", "Tentar de novo".into(), None),
            _ => return,
        };
        let res = hit_round(ui, b, "update-notice", title, 16);
        let p = ui.painter().clone();
        let t = hover(&res);
        let b = press(&res, b);
        p.rect_filled(b, 16, alpha(SUN, 0.13 + 0.06 * t));
        let y = b.center().y;
        p.circle_filled(pos2(b.left() + 27., y), 17., SUN);
        solid(&p, b.left() + 27., y, ic::ARROW_DOWN, 17., rgb(0x331703));
        let w = b.width() - 86.;
        fit(&p, b.left() + 56., y - 9., w, title, bold(14.), FG);
        fit(&p, b.left() + 56., y + 10., w, &detail, normal(12.5), DIM);
        if let Some(part) = part {
            let track = r(b.left() + 56., b.bottom() - 7., b.width() - 74., 3.);
            p.rect_filled(track, 2, white(0.14));
            p.rect_filled(
                track.with_max_x(track.left() + track.width() * part),
                2,
                SUN,
            );
        } else {
            icon(&p, b.right() - 20., y, ic::CARET_RIGHT, 15., DIM);
        }
        if res.clicked() {
            self.act(Action::Open(Panel::Update));
        }
    }

    /// Version and manual check, inside the general settings.
    pub fn update_row(&mut self, ui: &mut Ui, w: f32) {
        let state = self.updates.state();
        let (detail, label) = match &state {
            State::Idle => ("Uma versão nova aparece aqui sozinha.".into(), ""),
            State::Checking => ("Procurando uma versão nova…".into(), ""),
            State::Current => ("Você já usa a versão mais recente.".into(), ""),
            State::Unknown => ("Não foi possível procurar agora.".into(), ""),
            State::Offered(new)
            | State::Loading(new, _)
            | State::Ready(new, _)
            | State::Failed(new, _) => (
                format!("A versão {} está disponível.", new.version),
                "Ver atualização",
            ),
        };
        let news = !label.is_empty();
        let label = if news {
            label
        } else {
            "Procurar atualizações"
        };
        let p = ui.painter().clone();
        let (_, a) = ui.allocate_space(vec2(w, 58.));
        let bw = btn_width(&p, "", label);
        let room = w - bw - 26.;
        fit(
            &p,
            a.left(),
            a.center().y - 10.,
            room,
            &format!("Telei {VERSION}"),
            bold(15.),
            FG,
        );
        let detail: String = detail;
        fit(
            &p,
            a.left(),
            a.center().y + 11.,
            room,
            &detail,
            normal(13.5),
            DIM,
        );
        let b = center(a.right() - 10. - bw / 2., a.center().y, bw, 38.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(b));
        if state == State::Checking {
            child.disable();
        }
        if btn(
            &mut child,
            b,
            "check-update",
            "",
            label,
            if news { Warm } else { Quiet },
        ) {
            if news {
                self.act(Action::Open(Panel::Update));
            } else {
                self.updates.check(true);
            }
        }
        line(&p, a.left(), a.bottom() + 4., w);
    }

    pub fn update_height(&self) -> f32 {
        let lines = match self.updates.state() {
            State::Offered(new) | State::Loading(new, _) | State::Ready(new, _) => new.notes.len(),
            _ => 1,
        };
        228. + lines.clamp(1, 5) as f32 * 44.
    }

    pub fn update_panel(&mut self, ui: &mut Ui, b: Rect) {
        let state = self.updates.state();
        let (State::Offered(new)
        | State::Loading(new, _)
        | State::Ready(new, _)
        | State::Failed(new, _)) = &state
        else {
            self.act(Action::Close);
            return;
        };
        let p = ui.painter().clone();
        text(
            &p,
            b.left(),
            b.top() + 10.,
            format!("Telei {}", new.version),
            bold(27.),
            FG,
        );
        text(
            &p,
            b.left(),
            b.top() + 40.,
            format!("Você usa a {VERSION} · {}", megabytes(new.size)),
            normal(14.),
            DIM,
        );
        let mut y = b.top() + 70.;
        let foot = b.bottom() - 64.;
        if let State::Failed(_, why) = &state {
            para(&p, b.left(), y, b.width(), why, 15., ROSE);
        } else if matches!(state, State::Ready(..)) && self.online.in_call() {
            para(
                &p,
                b.left(),
                y,
                b.width(),
                "Reiniciar agora tira você da sala e encerra sua transmissão. O Telei volta em alguns segundos.",
                15.,
                DIM,
            );
        } else {
            for note in &new.notes {
                if y + 24. > foot {
                    break;
                }
                p.circle_filled(pos2(b.left() + 4., y + 10.), 2.5, SUN);
                y += para(&p, b.left() + 18., y, b.width() - 18., note, 15., DIM) + 9.;
            }
        }
        let row = r(b.left(), b.bottom() - 46., b.width(), 46.);
        if let State::Loading(_, size) = state {
            let part = size as f32 / new.size.max(1) as f32;
            text(
                &p,
                row.left(),
                row.top() + 12.,
                format!("{} de {}", megabytes(size), megabytes(new.size)),
                normal(14.),
                DIM,
            );
            right(
                &p,
                row.right(),
                row.top() + 12.,
                format!("{:.0}%", part * 100.),
                bold(14.),
                FG,
            );
            let track = r(row.left(), row.bottom() - 12., row.width(), 6.);
            p.rect_filled(track, 3, white(0.12));
            p.rect_filled(
                track.with_max_x(track.left() + (track.width() * part).max(6.)),
                3,
                SUN,
            );
            return;
        }
        let ready = matches!(state, State::Ready(..));
        let (main, side) = if ready {
            ("Reiniciar e atualizar", "Instalar ao fechar")
        } else if !self.updates.installed {
            ("Abrir página de download", "Depois")
        } else if matches!(state, State::Failed(..)) {
            ("Tentar de novo", "Depois")
        } else {
            ("Baixar atualização", "Depois")
        };
        let w = btn_width(&p, "", main) + 14.;
        if btn(
            ui,
            row.with_min_x(row.right() - w),
            "confirm",
            "",
            main,
            Primary,
        ) {
            if ready && self.updates.demo {
                self.updates = Updates::rehearsal();
                self.act(Action::Close);
                self.m.notify("Demonstração. Nada foi instalado.");
            } else if ready {
                self.updates.leaving = Some(true);
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            } else if self.updates.installed {
                self.updates.download();
            } else {
                // Explorer hands the address to the default browser.
                let _ = Command::new("explorer.exe").arg(PAGE).spawn();
                self.act(Action::Close);
            }
        }
        let w = btn_width(&p, "", side);
        if btn(
            ui,
            row.with_max_x(row.left() + w - 12.)
                .translate(vec2(-12., 0.)),
            "later",
            "",
            side,
            Ghost,
        ) {
            if ready {
                self.updates.leaving = Some(false);
                self.m
                    .notify("A atualização será instalada quando você fechar o Telei");
            }
            self.act(Action::Close);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

    fn answer(tag: &str, url: &str, digest: &str) -> String {
        let name = installer(tag.trim_start_matches('v'));
        serde_json::json!({
            "tag_name": tag,
            "body": "## Novidades\r\n\r\n- **Som** da `sala`\r\n* Tela\r\n",
            "assets": [
                {"name": "outro.zip"},
                {"name": name, "size": 9, "digest": digest, "browser_download_url": url}
            ]
        })
        .to_string()
    }

    #[test]
    fn only_newer_and_complete_releases_are_offered() {
        let sum = format!("sha256:{}", "A".repeat(64));
        let url = |t: &str| format!("{FILES}{t}/{}", installer(&t[1..]));
        let ok = newer(&answer("v0.10.0", &url("v0.10.0"), &sum), "0.9.9")
            .unwrap()
            .unwrap();
        assert_eq!(ok.version, "0.10.0");
        assert_eq!(ok.notes, ["Som da sala", "Tela"]);
        assert_eq!(ok.sha256, "a".repeat(64));
        for old in ["v0.9.9", "v0.9.8", "v0.2.2"] {
            assert_eq!(newer(&answer(old, &url(old), &sum), "0.9.9").unwrap(), None);
        }
        let elsewhere = "https://example.com/Telei-Setup-1.0.0.exe";
        assert!(newer(&answer("v1.0.0", elsewhere, &sum), "0.9.9").is_err());
        assert!(newer(&answer("v1.0.0", &url("v1.0.0"), ""), "0.9.9").is_err());
        assert!(newer(&answer("v1.0", &url("v1.0"), &sum), "0.9.9").is_err());
        assert!(newer("{}", "0.9.9").is_err() && newer("<html>", "0.9.9").is_err());
    }

    /// Answers one request with the given bytes.
    fn serve(body: &'static [u8]) -> String {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap();
        thread::spawn(move || {
            let (mut peer, _) = door.accept().unwrap();
            let _ = peer.read(&mut [0; 2048]);
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
            peer.write_all(head.as_bytes()).unwrap();
            peer.write_all(body).unwrap();
        });
        format!("http://{at}/setup")
    }

    #[test]
    fn a_download_only_counts_when_it_matches() {
        let dir = std::env::temp_dir().join(format!("telei-update-{}", std::process::id()));
        let body = b"instalador";
        let mut new = Release {
            version: "1.2.3".into(),
            url: serve(body),
            size: body.len() as u64,
            sha256: format!("{:x}", Sha256::digest(body)),
            ..Default::default()
        };
        let mut seen = 0;
        let path = block(fetch(&new, &dir, |n| seen = n)).unwrap();
        assert_eq!((seen, fs::read(&path).unwrap()), (new.size, body.to_vec()));
        fs::remove_file(&path).unwrap();
        new.url = serve(b"adulterado");
        assert!(block(fetch(&new, &dir, |_| {})).is_err());
        new.url = serve(b"instalador maior");
        assert!(block(fetch(&new, &dir, |_| {})).is_err());
        assert!(!path.exists());

        fs::write(&path, body).unwrap();
        fs::write(dir.join("outro.txt"), "").unwrap();
        fs::write(dir.join(NOTE), "1.2.3").unwrap();
        assert!(finished(&dir, "1.2.2").unwrap().contains("não foi"));
        assert!(!path.exists() && dir.join("outro.txt").exists());
        assert_eq!(finished(&dir, "1.2.2"), None);
        fs::write(dir.join(NOTE), "1.2.3").unwrap();
        assert!(finished(&dir, "1.2.3").unwrap().contains("atualizado"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_waiting_update_is_not_checked_again() {
        let mut u = Updates::with(State::Offered(sample()));
        u.check(true);
        assert_eq!(u.state(), State::Offered(sample()));
        // Without a finished download there is nothing to run.
        u.leaving = Some(true);
        u.finish();
    }

    #[test]
    #[ignore = "Consulta o GitHub"]
    fn github_answers() {
        block(ask()).unwrap();
    }
}
