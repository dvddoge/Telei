//! A single writer owns the server. A commit replaces the whole versioned
//! database only after the new file has been flushed. Never reset corrupt data.
use anyhow::{Context, Result, anyhow, ensure};
use iroh::SecretKey;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};

pub(super) fn directory() -> Result<PathBuf> {
    let path =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA indisponível")?)
            .join("Telei")
            .join("Social");
    fs::create_dir_all(&path)?;
    Ok(path)
}

pub(super) fn lock(path: &Path) -> Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path)
        .context("O servidor ou perfil já está em uso em outra instância")
}

// Windows Data Protection API, bound to the current Windows user. Keys have
// a separate file per server/alias. No machine-wide or plaintext fallback.
fn dpapi(bytes: &mut [u8], protect: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: input lives throughout the call. Both functions allocate the
    // returned buffer on success and transfer ownership to the caller.
    unsafe {
        if protect {
            CryptProtectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(result)
    }
}

// One writer for the full rotation lifecycle. Sign-out and any pending
// refresh share the same lock so a late response cannot recreate a session.
#[derive(PartialEq)]
enum SaveState {
    Pending,
    Saved,
    Forgotten,
}
pub(super) struct SessionFile {
    path: PathBuf,
    project: String,
    _lock: File,
    state: std::sync::Mutex<SaveState>,
}

impl SessionFile {
    pub(super) fn path() -> Result<PathBuf> {
        Ok(
            PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA indisponível")?)
                .join("Telei")
                .join("Auth")
                .join("session.dat"),
        )
    }
    pub(super) fn open(path: PathBuf, project: &str) -> Result<Self> {
        ensure!(path.is_absolute(), "Pasta de sessão inválida.");
        fs::create_dir_all(path.parent().context("Pasta inválida")?)?;
        let guard = lock(&path.with_extension("lock"))
            .context("Sessão indisponível. Verifique se o Telei já está aberto.")?;
        Ok(Self {
            path,
            project: project.to_owned(),
            _lock: guard,
            state: SaveState::Pending.into(),
        })
    }
    pub(super) fn read(&self) -> Result<String> {
        let mut bytes = fs::read(&self.path)?;
        let data = dpapi(&mut bytes, false)
            .context("O Windows não conseguiu abrir a sessão. Entre novamente.")?;
        let (version, project, refresh): (u8, String, String) = serde_json::from_slice(&data)
            .map_err(|_| anyhow!("Sessão salva inválida. Entre novamente."))?;
        ensure!(
            version == 1 && project == self.project && !refresh.is_empty(),
            "Sessão incompatível com este projeto. Entre novamente."
        );
        Ok(refresh)
    }
    pub(super) fn save(&self, refresh: &str) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        ensure!(
            *state != SaveState::Forgotten && !refresh.is_empty(),
            "Sessão encerrada."
        );
        let mut data = serde_json::to_vec(&(1u8, &self.project, refresh))?;
        let protected =
            dpapi(&mut data, true).context("O Windows não conseguiu proteger a sessão.")?;
        commit(&self.path, &protected)
            .context("Não foi possível salvar a sessão neste computador.")?;
        *state = SaveState::Saved;
        Ok(())
    }
    pub(super) fn forgotten(&self) -> bool {
        *self.state.lock().unwrap() == SaveState::Forgotten
    }
    pub(super) fn cancel_login(&self) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        if *state == SaveState::Pending {
            // Cancelling a new login must not erase a previous account.
            *state = SaveState::Forgotten;
            return Ok(());
        }
        drop(state);
        self.forget()
    }
    pub(super) fn forget(&self) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        *state = SaveState::Forgotten;
        for path in [self.path.clone(), self.path.with_extension("tmp")] {
            if let Err(e) = fs::remove_file(path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(e).context("Não foi possível apagar a sessão salva neste PC.");
            }
        }
        Ok(())
    }
}

pub(super) fn identity(path: &Path, create: bool) -> Result<(SecretKey, [u8; 24])> {
    let secret = if path.try_exists()? {
        dpapi(&mut fs::read(path)?, false)
            .context("O Windows não conseguiu abrir a identidade salva")?
    } else {
        ensure!(
            create,
            "Perfil não cadastrado neste Windows para este servidor"
        );
        let mut bytes = vec![0; 56];
        getrandom::fill(&mut bytes).map_err(|_| anyhow!("Falha ao gerar identidade"))?;
        commit(path, &dpapi(&mut bytes, true)?)?;
        bytes
    };
    ensure!(secret.len() == 56, "Identidade inválida");
    Ok((
        SecretKey::from_bytes(secret[..32].try_into()?),
        secret[32..].try_into()?,
    ))
}

pub(super) fn commit(path: &Path, raw: &[u8]) -> Result<()> {
    let temp = path.with_extension("tmp");
    let mut file = File::create(&temp)?;
    file.write_all(raw)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)?;
    Ok(())
}
