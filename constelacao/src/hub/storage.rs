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
