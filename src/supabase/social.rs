//! Hosted social sessions. No password, refresh token or JWT is persisted.
use super::Supabase;
use anyhow::{Result, bail, ensure};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub struct SocialSession {
    api: Supabase,
    token: HeaderValue,
    refresh: String,
    renew_at: Instant,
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
            bail!(message(code, status.as_u16()))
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
            Instant::now() + Duration::from_secs(ttl - 60.min(ttl / 2)),
        ))
    }
    pub async fn exchange(&mut self, p: Value) -> Result<Value> {
        if Instant::now() >= self.renew_at {
            let reply = self
                .api
                .post_social(
                    "/auth/v1/token?grant_type=refresh_token",
                    json!({"refresh_token":self.refresh}),
                    None,
                )
                .await
                .map_err(|e| {
                    if e.is::<Network>() {
                        e
                    } else {
                        anyhow::anyhow!("Sessão encerrada. Entre novamente.")
                    }
                })?;
            let next = Self::credentials(&reply)?;
            (self.token, self.refresh, self.renew_at) = next;
        }
        self.api
            .post_social(
                "/rest/v1/rpc/telei_social_v1",
                json!({"p":p}),
                Some(&self.token),
            )
            .await
    }
    pub async fn logout(&mut self) {
        let _ = self.exchange(json!({"op":"stop"})).await;
        let _ = self
            .api
            .post_social("/auth/v1/logout?scope=local", json!({}), Some(&self.token))
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
