//! Optional Supabase client. Never writes configuration or sessions to disk.
use anyhow::{Context, Result, ensure};
use reqwest::{Client, Request, Url, header::HeaderValue, redirect::Policy};
use std::{ffi::OsString, path::PathBuf, time::Duration};
mod account;
mod social;
pub use account::{Account, SyncTable};
pub use social::SocialSession;

#[derive(Clone)]
pub struct Supabase {
    client: Client,
    project: Url,
    key: HeaderValue,
}

impl Supabase {
    /// Process variables override the entire per-user file, never individual fields.
    pub fn load() -> Result<Option<Self>> {
        use std::env::var_os;
        Self::resolve(
            var_os("SUPABASE_URL"),
            var_os("SUPABASE_PUBLISHABLE_KEY"),
            || {
                let Some(dir) = var_os("LOCALAPPDATA") else {
                    return Ok(None);
                };
                let dir = PathBuf::from(dir);
                ensure!(
                    dir.is_absolute(),
                    "LOCALAPPDATA deve ser um caminho absoluto"
                );
                match std::fs::read_to_string(dir.join("Telei").join("supabase.env")) {
                    Ok(contents) => Self::local(&contents),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::bundled(),
                    Err(err) => Err(err).context("Falha ao ler supabase.env em UTF-8"),
                }
            },
        )
    }

    /// A file with both fields empty chooses nothing, so the edition decides.
    fn local(contents: &str) -> Result<Option<Self>> {
        match Self::parse_local(contents)? {
            Some(project) => Ok(Some(project)),
            None => Self::bundled(),
        }
    }

    fn bundled() -> Result<Option<Self>> {
        match (
            option_env!("TELEI_PROJECT_URL"),
            option_env!("TELEI_PUBLIC_KEY"),
        ) {
            (Some(url), Some(key)) => Self::new(url, key).map(Some),
            _ => Ok(None),
        }
    }

    /// Environment only, without opening the local configuration.
    pub fn from_env() -> Result<Option<Self>> {
        use std::env::var_os;
        Self::resolve(
            var_os("SUPABASE_URL"),
            var_os("SUPABASE_PUBLISHABLE_KEY"),
            || Ok(None),
        )
    }

    fn resolve(
        url: Option<OsString>,
        key: Option<OsString>,
        fallback: impl FnOnce() -> Result<Option<Self>>,
    ) -> Result<Option<Self>> {
        match (url, key) {
            (None, None) => fallback(),
            (Some(url), Some(key)) => Self::new(
                url.to_str().context("SUPABASE_URL inválida")?,
                key.to_str().context("SUPABASE_PUBLISHABLE_KEY inválida")?,
            )
            .map(Some),
            _ => anyhow::bail!("Informe SUPABASE_URL e SUPABASE_PUBLISHABLE_KEY juntas"),
        }
    }

    fn parse_local(contents: &str) -> Result<Option<Self>> {
        let (mut url, mut key) = (None, None);
        for line in contents
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
        {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, value) = line
                .split_once('=')
                .context("Linha inválida em supabase.env")?;
            let field = match name.trim() {
                "SUPABASE_URL" => &mut url,
                "SUPABASE_PUBLISHABLE_KEY" => &mut key,
                _ => anyhow::bail!("Campo desconhecido em supabase.env"),
            };
            ensure!(
                field.replace(value.trim()).is_none(),
                "Campo duplicado em supabase.env"
            );
        }
        match (url.unwrap_or_default(), key.unwrap_or_default()) {
            ("", "") => Ok(None),
            ("", _) | (_, "") => anyhow::bail!("Preencha os dois campos de supabase.env"),
            (url, key) => Self::new(url, key).map(Some),
        }
    }

    fn new(url: &str, key: &str) -> Result<Self> {
        let project = Url::parse(url.trim()).context("SUPABASE_URL inválida")?;
        ensure!(
            project.scheme() == "https"
                && project.host().is_some()
                && project.username().is_empty()
                && project.password().is_none()
                && project.path() == "/"
                && project.query().is_none()
                && project.fragment().is_none(),
            "Use a URL HTTPS da raiz do projeto Supabase"
        );
        ensure!(
            key.strip_prefix("sb_publishable_")
                .is_some_and(|s| !s.is_empty() && !s.contains(char::is_whitespace)),
            "Use apenas a chave publicável do Supabase"
        );
        let mut key = HeaderValue::from_str(key).context("Chave publicável inválida")?;
        key.set_sensitive(true);
        // reqwest shares iroh's rustls-no-provider feature. Respect an existing provider.
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
        let client = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .timeout(Duration::from_secs(10))
            .build()?;
        Ok(Self {
            client,
            project,
            key,
        })
    }

    pub(crate) fn realtime_url(&self) -> Result<Url> {
        let mut url = self.project.join("realtime/v1/websocket")?;
        url.set_scheme("wss")
            .map_err(|_| anyhow::anyhow!("Supabase inválido"))?;
        url.query_pairs_mut()
            .append_pair("apikey", self.key.to_str()?)
            .append_pair("vsn", "1.0.0");
        Ok(url)
    }

    fn health_request(&self) -> Result<Request> {
        self.get(self.project.join("/auth/v1/health")?)
    }

    fn table_request(&self, table: &str, query: &[(&str, &str)]) -> Result<Request> {
        ensure!(
            !table.is_empty()
                && table
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "Nome de tabela inválido"
        );
        let mut url = self.project.join("/rest/v1/")?.join(table)?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query.iter().copied());
        }
        self.get(url)
    }

    fn get(&self, url: Url) -> Result<Request> {
        Ok(self
            .client
            .get(url)
            .header("apikey", self.key.clone())
            .build()?)
    }

    async fn send(&self, request: Request) -> Result<reqwest::Response> {
        let response = self
            .client
            .execute(request)
            .await
            .map_err(reqwest::Error::without_url)?;
        ensure!(
            response.status().is_success(),
            "Supabase retornou HTTP {}",
            response.status()
        );
        Ok(response)
    }

    /// Basic Auth availability only. Does not verify key validity, table access, grants or RLS.
    pub async fn check(&self) -> Result<()> {
        self.send(self.health_request()?)
            .await
            .context("Falha na verificação básica do Supabase Auth")?;
        Ok(())
    }

    /// GET a table or view with PostgREST parameters, without a user session.
    pub async fn select(&self, table: &str, query: &[(&str, &str)]) -> Result<reqwest::Response> {
        self.send(self.table_request(table, query)?).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const URL: &str = "https://example.invalid";
    const MOCK: &str = "sb_publishable_test";

    #[test]
    fn template_disables_supabase() {
        assert!(
            Supabase::parse_local(include_str!("../supabase.env.example"))
                .unwrap()
                .is_none()
        );
        assert!(
            Supabase::resolve(None, None, || Ok(None))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn empty_file_keeps_the_configuration_of_the_edition() {
        let edition = option_env!("TELEI_PROJECT_URL").is_some();
        for file in ["", include_str!("../supabase.env.example")] {
            assert_eq!(Supabase::local(file).unwrap().is_some(), edition);
        }
        let own = format!("SUPABASE_URL={URL}\nSUPABASE_PUBLISHABLE_KEY={MOCK}");
        let api = Supabase::local(&own).unwrap().unwrap();
        assert_eq!(api.project.as_str(), "https://example.invalid/");
        assert!(Supabase::local("SUPABASE_URL=private").is_err());
    }

    #[tokio::test]
    async fn local_config_accepts_windows_lines_and_process_pair_wins() {
        let file =
            format!("\u{feff}# test\r\nSUPABASE_URL={URL}\r\nSUPABASE_PUBLISHABLE_KEY={MOCK}\r\n");
        let api = Supabase::resolve(None, None, || Supabase::parse_local(&file))
            .unwrap()
            .unwrap();
        assert_eq!(api.project.as_str(), "https://example.invalid/");
        assert_eq!(api.key, MOCK);
        let never = || panic!("file should not be opened");
        assert!(
            Supabase::resolve(Some(URL.into()), Some(MOCK.into()), never)
                .unwrap()
                .is_some()
        );
        assert!(Supabase::resolve(Some(URL.into()), None, never).is_err());
        assert!(Supabase::resolve(None, Some(MOCK.into()), never).is_err());
    }

    #[test]
    fn rejects_invalid_file_without_echoing_values() {
        for input in [
            "SUPABASE_URL=private",
            "SUPABASE_PUBLISHABLE_KEY=private",
            "SUPABASE_URL=private\nSUPABASE_URL=",
            "OTHER=private",
            "private",
        ] {
            let error = Supabase::parse_local(input).err().unwrap();
            assert!(!format!("{error:#}").contains("private"));
        }
    }

    #[test]
    fn rejects_unsafe_configuration() {
        for url in [
            "http://example.invalid",
            "https://user@example.invalid",
            "https://example.invalid/rest",
            "https://example.invalid/?key=x",
        ] {
            assert!(Supabase::new(url, MOCK).is_err());
        }
        for key in [
            "",
            "sb_secret_test",
            "eyJ.test",
            "sb_publishable_",
            "sb_publishable_x\ny",
        ] {
            assert!(Supabase::new(URL, key).is_err());
        }
    }

    #[tokio::test]
    async fn health_uses_auth_without_query_or_session() {
        let api = Supabase::new("https://example.invalid/", MOCK).unwrap();
        let req = api.health_request().unwrap();
        assert_eq!(req.method(), "GET");
        assert_eq!(req.url().as_str(), "https://example.invalid/auth/v1/health");
        assert_eq!(req.headers()["apikey"], MOCK);
        assert!(req.headers()["apikey"].is_sensitive());
        assert!(!req.headers().contains_key("authorization"));
        assert!(req.body().is_none());
    }

    #[tokio::test]
    async fn rejects_openapi_root_and_path_traversal() {
        let api = Supabase::new(URL, MOCK).unwrap();
        for name in ["", "/", ".", "..", "../rpc", "/rest/v1/"] {
            assert!(api.table_request(name, &[]).is_err());
        }
    }

    #[tokio::test]
    async fn builds_read_only_requests_offline() {
        let api = Supabase::new(URL, MOCK).unwrap();
        let req = api
            .table_request("profiles", &[("select", "id"), ("name", "eq.a&b")])
            .unwrap();
        assert_eq!(req.method(), "GET");
        assert_eq!(
            req.url().as_str(),
            "https://example.invalid/rest/v1/profiles?select=id&name=eq.a%26b"
        );
        assert_eq!(req.headers()["apikey"], MOCK);
        assert!(req.headers()["apikey"].is_sensitive());
        assert!(!req.headers().contains_key("authorization"));
    }
}
