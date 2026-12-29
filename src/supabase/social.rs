//! Hosted social sessions. Only rotated refresh tokens reach the optional secure store.
use super::Supabase;
use anyhow::{Result, ensure};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde_json::{Value, json};
use std::time::{Duration, Instant, SystemTime};

type SaveRefresh = Box<dyn Fn(&str) -> Result<()> + Send + Sync>;

#[derive(Debug)]
struct Revoked;
impl std::fmt::Display for Revoked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sessão encerrada. Entre novamente.")
    }
}
impl std::error::Error for Revoked {}

fn auth_error(code: &str, status: u16) -> anyhow::Error {
    match code {
        "refresh_token_not_found"
        | "refresh_token_already_used"
        | "session_not_found"
        | "session_expired"
        | "user_banned"
        | "TELEI_SESSION"
        | "TELEI_AUTH" => Revoked.into(),
        _ => anyhow::anyhow!(message(code, status)),
    }
}

pub struct SocialSession {
    api: Supabase,
    token: HeaderValue,
    refresh: String,
    renew_at: Instant,
    renew_wall: SystemTime,
    save: Option<SaveRefresh>,
}

#[derive(Debug)]
struct Network;
impl std::fmt::Display for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sem resposta do Telei. Verifique a conexão.")
    }
}
impl std::error::Error for Network {}

fn message(code: &str, status: u16) -> &'static str {
    match (code, status) {
        ("TELEI_SESSION" | "TELEI_AUTH", _) | (_, 401) => "Sessão encerrada. Entre novamente.",
        ("TELEI_ACCESS", _) => "Você não tem acesso a essa conversa ou ação.",
        ("TELEI_DUPLICATE", _) => "Nome, pedido ou participante já existente.",
        ("TELEI_LIMIT", _) => "Limite de participantes, canais ou pedidos atingido.",
        ("TELEI_INVALID", _) => "Verifique os dados enviados.",
        ("TELEI_SLOW", _) => "Espere um instante antes de enviar outra mensagem.",
        ("email_address_not_authorized", _) => {
            "O envio de e-mails ainda está restrito à equipe do Telei."
        }
        ("otp_expired", _) => {
            "Código inválido, expirado ou já usado. Se já confirmou a conta, entre com sua senha."
        }
        ("otp_disabled", _) => "Confira o e-mail ou entre com a senha da conta.",
        ("over_email_send_rate_limit", _) => {
            "Limite de e-mails atingido. Aguarde e tente novamente ou entre com sua senha."
        }
        ("over_request_rate_limit", _) => "Aguarde um minuto antes de repetir o pedido.",
        ("email_not_confirmed", _) => "Abra Confirmar cadastro e use o código recebido por e-mail.",
        ("invalid_credentials", _) => "E-mail ou senha incorretos.",
        ("user_already_exists" | "email_exists", _) => "E-mail já cadastrado. Use Entrar.",
        ("weak_password", _) => "Escolha uma senha mais forte.",
        ("signup_disabled", _) => "Novas contas estão desativadas.",
        ("email_address_invalid" | "validation_failed", _) => "Confira o e-mail e a senha.",
        (_, 429) => "Muitas tentativas. Aguarde antes de tentar outra vez.",
        (_, 404) => "Serviço social indisponível. Verifique o projeto do Telei.",
        _ => "O Telei não conseguiu concluir a solicitação.",
    }
}

impl Supabase {
    pub fn project_url(&self) -> &str {
        self.project.as_str()
    }

    async fn post_social(
        &self,
        path: &str,
        data: Value,
        token: Option<&HeaderValue>,
    ) -> Result<Value> {
        let mut req = self
            .client
            .post(self.project.join(path)?)
            .header("apikey", self.key.clone())
            .header(CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(&data)?);
        if let Some(token) = token {
            req = req.header(AUTHORIZATION, token.clone());
        }
        let mut response = req.send().await.map_err(|_| Network)?;
        let status = response.status();
        if status.is_server_error() {
            return Err(Network.into());
        }
        let mut bytes = vec![];
        while let Some(chunk) = response.chunk().await.map_err(|_| Network)? {
            ensure!(
                bytes.len() + chunk.len() <= 4 * 1024 * 1024,
                "Resposta muito grande"
            );
            bytes.extend_from_slice(&chunk);
        }
        let reply: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if !status.is_success() {
            let code = reply["error_code"]
                .as_str()
                .or_else(|| reply["message"].as_str())
                .unwrap_or("");
            return Err(auth_error(code, status.as_u16()));
        }
        Ok(reply)
    }
}

impl SocialSession {
    pub fn network_error(e: &anyhow::Error) -> bool {
        e.is::<Network>()
    }

    pub async fn verify_signup(api: Supabase, email: &str, code: &str) -> Result<Self> {
        let body = Self::otp_body(email, code)?;
        let value = api.post_social("/auth/v1/verify", body, None).await?;
        Self::parse(api, &value)
    }

    fn otp_body(email: &str, code: &str) -> Result<Value> {
        let code = code.trim();
        ensure!(
            (6..=10).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_digit()),
            "Digite o código numérico enviado por e-mail."
        );
        Ok(json!({"email":email.trim(),"token":code,"type":"email"}))
    }

    // Supabase returns 200 even for a confirmed or unknown address.
    // The response only acknowledges the request; it does not prove delivery.
    pub async fn resend_signup(api: Supabase, email: &str) -> Result<()> {
        api.post_social(
            "/auth/v1/resend",
            json!({"email":email.trim(),"type":"signup"}),
            None,
        )
        .await?;
        Ok(())
    }

    /// No session means Auth requires email confirmation.
    pub async fn connect(
        api: Supabase,
        email: String,
        password: String,
        register: Option<(String, usize)>,
    ) -> Result<Option<Self>> {
        let mut body = json!({"email":email.trim(),"password":password});
        drop(password);
        let path = if let Some((name, avatar)) = &register {
            body["data"] = json!({"telei_name":name,"telei_avatar":avatar});
            "/auth/v1/signup"
        } else {
            "/auth/v1/token?grant_type=password"
        };
        let value = api.post_social(path, body, None).await?;
        if register.is_some() && value["access_token"].is_null() && value["id"].is_string() {
            return Ok(None);
        }
        Self::parse(api, &value).map(Some)
    }
    fn parse(api: Supabase, v: &Value) -> Result<Self> {
        let (token, refresh, renew_at) = Self::credentials(v)?;
        Ok(Self {
            api,
            token,
            refresh,
            renew_at,
            renew_wall: SystemTime::now() + renew_at.saturating_duration_since(Instant::now()),
            save: None,
        })
    }
    fn credentials(v: &Value) -> Result<(HeaderValue, String, Instant)> {
        let access = v["access_token"].as_str().unwrap_or("");
        let refresh = v["refresh_token"].as_str().unwrap_or("");
        let ttl = v["expires_in"].as_u64().unwrap_or(0);
        ensure!(
            !access.is_empty() && !refresh.is_empty() && (2..=31_536_000).contains(&ttl),
            "Sessão inválida."
        );
        let mut token = HeaderValue::from_str(&format!("Bearer {access}"))?;
        token.set_sensitive(true);
        Ok((
            token,
            refresh.into(),
            Instant::now() + Duration::from_secs(ttl.min(3600) - 60.min(ttl / 2)),
        ))
    }
    pub fn revoked(error: &anyhow::Error) -> bool {
        error.is::<Revoked>()
    }

    async fn refresh_pair(api: &Supabase, refresh: &str) -> Result<Value> {
        api.post_social(
            "/auth/v1/token?grant_type=refresh_token",
            json!({"refresh_token":refresh}),
            None,
        )
        .await
    }

    pub async fn restore(api: Supabase, refresh: &str) -> Result<Self> {
        let reply = Self::refresh_pair(&api, refresh).await?;
        Self::parse(api, &reply)
    }

    pub fn remember(
        &mut self,
        save: impl Fn(&str) -> Result<()> + Send + Sync + 'static,
    ) -> Result<()> {
        save(&self.refresh)?;
        self.save = Some(Box::new(save));
        Ok(())
    }

    fn rotate(&mut self, reply: &Value) -> Result<()> {
        let (token, refresh, renew_at) = Self::credentials(reply)?;
        if let Some(save) = &self.save {
            save(&refresh)?;
        }
        self.renew_wall = SystemTime::now() + renew_at.saturating_duration_since(Instant::now());
        (self.token, self.refresh, self.renew_at) = (token, refresh, renew_at);
        Ok(())
    }

    fn due(&self) -> bool {
        // The monotonic clock on Windows may exclude time spent asleep.
        Instant::now() >= self.renew_at || SystemTime::now() >= self.renew_wall
    }

    pub async fn exchange(&mut self, p: Value) -> Result<Value> {
        if self.due() {
            let reply = Self::refresh_pair(&self.api, &self.refresh).await?;
            self.rotate(&reply)?;
        }
        self.api
            .post_social(
                "/rest/v1/rpc/telei_social_v1",
                json!({"p":p}),
                Some(&self.token),
            )
            .await
    }

    // Closing the window must never consume another refresh token.
    pub async fn disconnect(&self) {
        let _ = self
            .api
            .post_social(
                "/rest/v1/rpc/telei_social_v1",
                json!({"p":{"op":"stop"}}),
                Some(&self.token),
            )
            .await;
    }

    pub async fn logout(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(1), self.disconnect()).await;
        let _ = self
            .api
            .post_social("/auth/v1/logout?scope=local", json!({}), Some(&self.token))
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn restore_renew_disconnect_and_sign_out_over_loopback() {
        use std::io::{BufRead, BufReader, Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        let mut api = Supabase::new("https://test.invalid", "sb_publishable_fake").unwrap();
        api.project = url.parse().unwrap();
        api.client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let mock = std::thread::spawn(move || {
            let refresh = "/auth/v1/token?grant_type=refresh_token";
            let rpc = "/rest/v1/rpc/telei_social_v1";
            for (path, payload, reply) in [
                (
                    refresh,
                    json!({"refresh_token":"one"}),
                    json!({"access_token":"a","refresh_token":"two","expires_in":3600}),
                ),
                (
                    refresh,
                    json!({"refresh_token":"two"}),
                    json!({"access_token":"b","refresh_token":"three","expires_in":3600}),
                ),
                (rpc, json!({"p":{"op":"poll"}}), json!({"ok":true})),
                (rpc, json!({"p":{"op":"stop"}}), json!({})),
                (rpc, json!({"p":{"op":"stop"}}), json!({})),
                ("/auth/v1/logout?scope=local", json!({}), json!({})),
            ] {
                let (mut stream, _) = server.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut headers).unwrap(), 0);
                }
                assert!(headers.starts_with(&format!("POST {path} ")));
                let headers = headers.to_lowercase();
                assert_eq!(headers.contains("authorization: bearer b"), path != refresh);
                let len = headers
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length: "))
                    .unwrap();
                let mut body = vec![0; len.parse().unwrap()];
                reader.read_exact(&mut body).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), payload);
                let reply = reply.to_string();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{reply}",
                    reply.len()
                )
                .unwrap();
            }
        });
        let mut auth = SocialSession::restore(api, "one").await.unwrap();
        assert_eq!(auth.refresh, "two");
        auth.renew_wall = std::time::UNIX_EPOCH;
        assert_eq!(
            auth.exchange(json!({"op":"poll"})).await.unwrap()["ok"],
            true
        );
        assert_eq!(auth.refresh, "three");
        auth.disconnect().await;
        auth.logout().await;
        for _ in 0..100 {
            if mock.is_finished() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(mock.is_finished(), "Requisições de saída incompletas");
        mock.join().unwrap();
    }
    #[test]
    fn rotation_saves_only_refresh_and_handles_expiry() {
        let api = Supabase::new("https://test.invalid", "sb_publishable_fake").unwrap();
        let mut session = SocialSession::parse(
            api,
            &json!({"access_token":"jwt","refresh_token":"one","expires_in":3600}),
        )
        .unwrap();
        let saved = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = saved.clone();
        session
            .remember(move |s| {
                log.lock().unwrap().push(s.to_owned());
                Ok(())
            })
            .unwrap();
        session
            .rotate(&json!({"access_token":"new","refresh_token":"two","expires_in":3600}))
            .unwrap();
        assert!(session.rotate(&Value::Null).is_err());
        assert_eq!(*saved.lock().unwrap(), ["one", "two"]);
        assert!(!session.due());
        session.renew_wall = std::time::UNIX_EPOCH;
        assert!(session.due());
        assert!(SocialSession::revoked(&auth_error(
            "refresh_token_already_used",
            400
        )));
        assert!(!SocialSession::revoked(&auth_error("rate_limit", 429)));
        assert!(!SocialSession::revoked(&auth_error(
            "invalid_credentials",
            400
        )));
    }
    #[test]
    fn confirmation_preserves_leading_zeros_and_has_no_password() {
        let data = SocialSession::otp_body(" a@example.invalid ", " 00123456 ").unwrap();
        assert_eq!(
            data,
            json!({"email":"a@example.invalid","token":"00123456","type":"email"})
        );
        for code in ["", "123", "abcdef", "321 99", "012345678910"] {
            assert!(SocialSession::otp_body("a@example.invalid", code).is_err());
        }
    }
    #[test]
    fn auth_requires_both_tokens_and_sanitizes_errors() {
        let data = json!({"access_token":"test","refresh_token":"fake","expires_in":3600});
        let (bearer, _, renew) = SocialSession::credentials(&data).unwrap();
        assert!(bearer.is_sensitive() && renew > Instant::now());
        assert!(SocialSession::credentials(&json!({"access_token":"x"})).is_err());
        assert!(!message("secret error", 400).contains("secret"));
    }
}
