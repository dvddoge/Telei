use super::Supabase;
use anyhow::{Result, bail, ensure};
use reqwest::{
    Request,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue},
};
use std::time::{Duration, Instant};
use windows::Data::Json::{JsonArray, JsonObject, JsonValue};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncTable {
    Profile,
    Preferences,
}

impl SyncTable {
    fn columns(self) -> (&'static str, &'static str) {
        match self {
            Self::Profile => ("telei_profiles", "user_id,name,bio,avatar"),
            Self::Preferences => (
                "telei_preferences",
                "user_id,resolution,fps,mbps,volume,system_gain,mic_gain,reduced",
            ),
        }
    }
}

/// Bound to the project used for login. Never serialize the session or keep a refresh token.
pub struct Account {
    api: Supabase,
    bearer: HeaderValue,
    owner: String,
    email: String,
    expires: Instant,
}

fn login_request(api: &Supabase, email: &str, password: &str) -> Result<Request> {
    ensure!(
        !email.trim().is_empty() && !password.is_empty(),
        "Informe e-mail e senha"
    );
    let body = JsonObject::new()?;
    body.SetNamedValue(
        &"email".into(),
        &JsonValue::CreateStringValue(&email.trim().into())?,
    )?;
    body.SetNamedValue(
        &"password".into(),
        &JsonValue::CreateStringValue(&password.into())?,
    )?;
    Ok(api
        .client
        .post(api.project.join("/auth/v1/token?grant_type=password")?)
        .header("apikey", api.key.clone())
        .header(CONTENT_TYPE, "application/json")
        .body(body.Stringify()?.to_string())
        .build()?)
}

async fn execute(api: &Supabase, request: Request) -> Result<String> {
    let mut response = api
        .client
        .execute(request)
        .await
        .map_err(|_| anyhow::anyhow!("Falha de rede"))?;
    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Unauthorized.into());
    }
    if !status.is_success() {
        bail!("{status}");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(bytes.len() + chunk.len() <= 65536, "Resposta muito grande");
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|_| anyhow::anyhow!("Resposta inválida"))
}

#[derive(Debug)]
struct Unauthorized;

impl std::fmt::Display for Unauthorized {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sessão não autorizada")
    }
}

impl std::error::Error for Unauthorized {}

impl Account {
    pub fn unauthorized(error: &anyhow::Error) -> bool {
        error.is::<Unauthorized>()
    }

    pub async fn login(api: Supabase, email: &str, password: &str) -> Result<Self> {
        let request = login_request(&api, email, password)?;
        let start = Instant::now();
        let body = execute(&api, request).await?;
        Self::parse(api, &body, start)
    }

    fn parse(api: Supabase, body: &str, start: Instant) -> Result<Self> {
        let data = JsonObject::Parse(&body.into())?;
        let user = data.GetNamedObject(&"user".into())?;
        let owner = user.GetNamedString(&"id".into())?.to_string();
        let email = user.GetNamedString(&"email".into())?.to_string();
        ensure!(
            !email.trim().is_empty() && !email.chars().any(char::is_control),
            "Conta sem e-mail válido"
        );
        ensure!(
            owner.len() == 36
                && owner
                    .bytes()
                    .enumerate()
                    .all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) {
                        b == b'-'
                    } else {
                        b.is_ascii_hexdigit()
                    }),
            "Usuário inválido"
        );
        let token = data.GetNamedString(&"access_token".into())?.to_string();
        let seconds = data.GetNamedNumber(&"expires_in".into())?;
        ensure!(
            !token.is_empty()
                && !token.contains(char::is_whitespace)
                && seconds >= 1.0
                && seconds.is_finite(),
            "Sessão inválida"
        );
        let mut bearer = HeaderValue::from_str(&format!("Bearer {token}"))?;
        bearer.set_sensitive(true);
        let expires = start
            .checked_add(Duration::from_secs(seconds as u64))
            .ok_or_else(|| anyhow::anyhow!("Prazo inválido"))?;
        Ok(Self {
            api,
            owner,
            email,
            bearer,
            expires,
        })
    }

    /// Display identity from Auth. Row ownership always uses the returned user ID.
    pub fn email(&self) -> &str {
        &self.email
    }

    pub fn expired(&self) -> bool {
        Instant::now() >= self.expires
    }

    fn request(&self, table: SyncTable, save: Option<JsonObject>) -> Result<Request> {
        ensure!(!self.expired(), "Sessão expirada");
        let (name, columns) = table.columns();
        let mut req = if let Some(row) = save {
            row.SetNamedValue(
                &"user_id".into(),
                &JsonValue::CreateStringValue(&self.owner.as_str().into())?,
            )?;
            self.api
                .client
                .post(self.api.project.join("/rest/v1/")?.join(name)?)
                .header("apikey", self.api.key.clone())
                .header(CONTENT_TYPE, "application/json")
                .header("Prefer", "resolution=merge-duplicates,return=minimal")
                .body(row.Stringify()?.to_string())
                .build()?
        } else {
            self.api.table_request(
                name,
                &[
                    ("select", columns),
                    ("user_id", &format!("eq.{}", self.owner)),
                    ("limit", "2"),
                ],
            )?
        };
        req.headers_mut().insert(AUTHORIZATION, self.bearer.clone());
        Ok(req)
    }

    pub async fn save(&self, table: SyncTable, row: JsonObject) -> Result<()> {
        execute(&self.api, self.request(table, Some(row))?).await?;
        Ok(())
    }

    pub async fn fetch(&self, table: SyncTable) -> Result<Option<JsonObject>> {
        let body = execute(&self.api, self.request(table, None)?).await?;
        self.read_row(&body)
    }

    fn read_row(&self, body: &str) -> Result<Option<JsonObject>> {
        let rows = JsonArray::Parse(&body.into())?;
        match rows.Size()? {
            0 => Ok(None),
            1 => {
                let row = rows.GetObjectAt(0)?;
                ensure!(
                    row.GetNamedString(&"user_id".into())?.to_string() == self.owner,
                    "Usuário divergente"
                );
                Ok(Some(row))
            }
            _ => bail!("Resposta ambígua"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn api() -> Supabase {
        Supabase::new("https://example.invalid", "sb_publishable_test").unwrap()
    }
    fn account() -> Account {
        Account::parse(
            api(),
            r#"{"access_token":"fake","expires_in":3600,"user":{"id":"00000000-0000-0000-0000-000000000001","email":"a@example.invalid"}}"#,
            Instant::now(),
        ).unwrap()
    }

    #[test]
    fn session_identity_comes_from_auth() {
        let account = account();
        assert_eq!(account.email(), "a@example.invalid");
        let request = account.request(SyncTable::Preferences, None).unwrap();
        assert!(
            !request
                .url()
                .query_pairs()
                .any(|(_, value)| value.contains(account.email()))
        );
        assert!(
            request
                .url()
                .query()
                .unwrap()
                .contains(&format!("user_id=eq.{}", account.owner))
        );
        for field in ["", r#","email":" ""#, r#","email":"a\nb""#] {
            let data = format!(
                r#"{{"access_token":"fake","expires_in":3600,"user":{{"id":"00000000-0000-0000-0000-000000000001"{field}}}}}"#
            );
            assert!(Account::parse(api(), &data, Instant::now()).is_err());
        }
    }
    #[test]
    fn login_only_sends_credentials_in_body() {
        let req = login_request(&api(), "test@example.invalid", "a\"b\\c").unwrap();
        assert_eq!(req.method(), "POST");
        assert_eq!(
            req.url().as_str(),
            "https://example.invalid/auth/v1/token?grant_type=password"
        );
        assert!(!req.headers().contains_key(AUTHORIZATION));
        let body = std::str::from_utf8(req.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(
            JsonObject::Parse(&body.into())
                .unwrap()
                .GetNamedString(&"password".into())
                .unwrap()
                .to_string(),
            "a\"b\\c"
        );
    }
    #[test]
    fn owner_scoped_read_and_upsert() {
        let account = account();
        for table in [SyncTable::Profile, SyncTable::Preferences] {
            let read = account.request(table, None).unwrap();
            assert_eq!(read.method(), "GET");
            assert!(
                read.url()
                    .as_str()
                    .contains(&format!("user_id=eq.{}", account.owner))
            );
            let save = account
                .request(table, Some(JsonObject::new().unwrap()))
                .unwrap();
            assert_eq!(save.method(), "POST");
            assert_eq!(save.url().path(), read.url().path());
            assert_eq!(
                save.headers()["prefer"],
                "resolution=merge-duplicates,return=minimal"
            );
            assert!(
                std::str::from_utf8(save.body().unwrap().as_bytes().unwrap())
                    .unwrap()
                    .contains(&account.owner)
            );
            for req in [save, read] {
                assert!(req.headers()[AUTHORIZATION].is_sensitive());
                assert!(req.headers()["apikey"].is_sensitive());
                assert!(!req.url().as_str().contains("fake"));
            }
        }
    }
    #[test]
    fn rejects_cross_account_data_and_expired_session() {
        let mut account = account();
        assert!(account.read_row("[]").unwrap().is_none());
        assert!(account.read_row(r#"[{"user_id":"other"}]"#).is_err());
        assert!(account.read_row("[{},{}]").is_err());
        account.expires = Instant::now();
        assert!(account.request(SyncTable::Profile, None).is_err());
    }
}
