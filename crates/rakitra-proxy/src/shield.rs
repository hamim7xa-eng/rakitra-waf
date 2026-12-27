// SPDX-License-Identifier: AGPL-3.0-only
//! What stands between a visitor and an application besides the rules (M5): tokens, challenges,
//! the gate, the waiting room and what behaviour is remembered.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use argon2::Argon2;
use argon2::password_hash::PasswordVerifier;
use argon2::password_hash::phc::PasswordHash;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use http::{HeaderMap, header};
use rakitra_bot::{Behavior, Lockout, LoginGuard, Once, Rooms, Tokens, challenge, now, random};
use rakitra_rules::{AppConfig, CaptchaConfig, CaptchaProvider, GateConfig, GateKind};
use serde::Deserialize;
use tokio::sync::Semaphore;

use crate::outbound::{self, encode};
use crate::pages;

pub(crate) const PASS_COOKIE: &str = "rakitra_pass";
pub(crate) const GATE_COOKIE: &str = "rakitra_gate";
pub(crate) const VISIT_COOKIE: &str = "rakitra_visit";
pub(crate) const ONCE_COOKIE: &str = "rakitra_once";
const STATE_COOKIE: &str = "rakitra_state";
/// Checking a password takes 19 MB and tens of milliseconds.
const HASHING: usize = 4;
/// How long a provider that could not be reached is not asked again.
const AWAY: Duration = Duration::from_secs(300);
const DISCOVERY: Duration = Duration::from_secs(600);
/// Failed logins at the gate.
const GATE_LOCKOUT: Lockout = Lockout {
    attempts: 5,
    window: Duration::from_secs(600),
    lock: Duration::from_secs(900),
};

pub(crate) struct Shield {
    pub tokens: Tokens,
    pub once: Once,
    pub behavior: Behavior,
    pub rooms: Rooms,
    pub logins: Arc<LoginGuard>,
    hashing: Semaphore,
    away: Mutex<HashMap<String, Instant>>,
    providers: Mutex<HashMap<String, (Instant, Provider)>>,
}

/// What an OIDC issuer says about itself.
#[derive(Debug, Clone, Deserialize)]
struct Provider {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: serde_json::Value,
    exp: u64,
    nonce: Option<String>,
    email: Option<String>,
    email_verified: Option<serde_json::Value>,
    sub: String,
}

/// The visitor of one request.
pub(crate) struct Who<'a> {
    pub app: &'a AppConfig,
    pub address: &'a str,
    pub headers: &'a HeaderMap,
    pub https: bool,
}

/// What to answer instead of the application.
pub(crate) struct Reply {
    pub status: u16,
    pub body: String,
    pub location: Option<String>,
    pub cookies: Vec<String>,
}

impl Reply {
    pub fn page(status: u16, body: String) -> Self {
        Self {
            status,
            body,
            location: None,
            cookies: Vec::new(),
        }
    }

    fn redirect(location: String, cookies: Vec<String>) -> Self {
        Self {
            status: 303,
            body: String::new(),
            location: Some(location),
            cookies,
        }
    }
}

pub(crate) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(found, _)| *found == name)
        .map(|(_, value)| value)
}

pub(crate) fn set_cookie(name: &str, value: &str, seconds: u64, https: bool) -> String {
    let secure = if https { "; Secure" } else { "" };
    format!("{name}={value}; Path=/; Max-Age={seconds}; HttpOnly; SameSite=Lax{secure}")
}

/// Ties a token to one application and address.
pub(crate) fn binding(app: &str, address: &str) -> String {
    format!("{app} {address}")
}

/// Sessions end when the way in changes, such as a new password.
fn gate_binding(app: &str, gate: &GateConfig) -> String {
    let secret = gate
        .password_hash
        .as_deref()
        .or(gate.issuer.as_deref())
        .or(gate.ldap_url.as_deref());
    format!("{app} {:?} {}", gate.kind, secret.unwrap_or_default())
}

fn captcha_url(captcha: &CaptchaConfig) -> &str {
    captcha
        .verify_url
        .as_deref()
        .unwrap_or(match captcha.provider {
            CaptchaProvider::Turnstile => {
                "https://challenges.cloudflare.com/turnstile/v0/siteverify"
            }
            CaptchaProvider::Hcaptcha => "https://api.hcaptcha.com/siteverify",
            CaptchaProvider::Recaptcha => "https://www.google.com/recaptcha/api/siteverify",
        })
}

fn answer_field(provider: CaptchaProvider) -> &'static str {
    match provider {
        CaptchaProvider::Turnstile => "cf-turnstile-response",
        CaptchaProvider::Hcaptcha => "h-captcha-response",
        CaptchaProvider::Recaptcha => "g-recaptcha-response",
    }
}

impl Shield {
    pub fn new(logins: Arc<LoginGuard>) -> Result<Self, String> {
        Ok(Self {
            tokens: Tokens::new()?,
            once: Once::default(),
            behavior: Behavior::default(),
            rooms: Rooms::default(),
            logins,
            hashing: Semaphore::new(HASHING),
            away: Mutex::default(),
            providers: Mutex::default(),
        })
    }

    fn difficulty(app: &AppConfig) -> u32 {
        app.challenge
            .as_ref()
            .map(|config| config.difficulty)
            .unwrap_or_default()
            .bits()
    }

    /// Whether the visitor passed a challenge not long ago.
    pub fn passed(&self, who: &Who<'_>) -> bool {
        let binding = binding(&who.app.name, who.address);
        cookie(who.headers, PASS_COOKIE)
            .is_some_and(|token| self.tokens.read("pass", &binding, token, now()).is_some())
    }

    fn away(&self, url: &str) -> bool {
        let away = self.away.lock().unwrap_or_else(PoisonError::into_inner);
        away.get(url).is_some_and(|until| *until > Instant::now())
    }

    fn note_away(&self, url: &str, error: &str) {
        tracing::warn!(
            error,
            "a CAPTCHA provider cannot be reached, proof of work is used"
        );
        let mut away = self.away.lock().unwrap_or_else(PoisonError::into_inner);
        away.insert(url.to_owned(), Instant::now() + AWAY);
    }

    /// The CAPTCHA to show, unless proof of work has to stand in for it.
    fn captcha<'a>(&self, app: &'a AppConfig, secret: Option<&str>) -> Option<&'a CaptchaConfig> {
        let captcha = app.challenge.as_ref()?.captcha.as_ref()?;
        (secret.is_some() && !self.away(captcha_url(captcha))).then_some(captcha)
    }

    /// The page that asks for proof, with `back` as the address to continue at.
    pub fn challenge_page(&self, who: &Who<'_>, secret: Option<&str>, back: &str) -> Option<Reply> {
        let binding = binding(&who.app.name, who.address);
        let bits = Self::difficulty(who.app);
        let challenge = challenge::issue(&self.tokens, &binding, bits, now())?;
        let captcha = self
            .captcha(who.app, secret)
            .map(|captcha| (captcha.provider, captcha.site_key.as_str()));
        let body = pages::challenge(&challenge, bits, pages::safe_back(back), captcha);
        Some(Reply::page(403, body))
    }

    /// The answer of the challenge page.
    pub async fn solve(
        &self,
        who: &Who<'_>,
        secret: Option<&str>,
        field: impl Fn(&str) -> Option<String>,
    ) -> Reply {
        let back = field("back").unwrap_or_default();
        let back = pages::safe_back(&back);
        let passed = match (self.captcha(who.app, secret), secret) {
            (Some(captcha), Some(secret)) => {
                let answer = field(answer_field(captcha.provider)).unwrap_or_default();
                self.check_captcha(captcha, secret, &answer, who.address)
                    .await
            }
            _ => challenge::verify(
                &self.tokens,
                &self.once,
                &binding(&who.app.name, who.address),
                &field("challenge").unwrap_or_default(),
                &field("solution").unwrap_or_default(),
                Self::difficulty(who.app),
                now(),
            ),
        };
        if !passed {
            return self
                .challenge_page(who, secret, back)
                .unwrap_or_else(|| Reply::page(503, String::new()));
        }
        let seconds = who
            .app
            .challenge
            .as_ref()
            .map_or(3600, |config| u64::from(config.valid_seconds));
        let binding = binding(&who.app.name, who.address);
        self.behavior.release(&binding);
        let token = self.tokens.sign("pass", &binding, now() + seconds, "");
        let cookies = token
            .map(|token| set_cookie(PASS_COOKIE, &token, seconds, who.https))
            .into_iter()
            .collect();
        Reply::redirect(back.to_owned(), cookies)
    }

    async fn check_captcha(
        &self,
        captcha: &CaptchaConfig,
        secret: &str,
        answer: &str,
        address: &str,
    ) -> bool {
        if answer.is_empty() || answer.len() > 4096 {
            return false;
        }
        #[derive(Deserialize)]
        struct Verdict {
            success: bool,
        }
        let url = captcha_url(captcha);
        let mut fields = vec![("secret", secret), ("response", answer)];
        // A whole IPv6 network is not an address the provider knows.
        if !address.contains('/') {
            fields.push(("remoteip", address));
        }
        match outbound::post_form(url, &fields).await {
            Ok((status, body)) if status.is_success() => {
                serde_json::from_slice::<Verdict>(&body).is_ok_and(|verdict| verdict.success)
            }
            Ok((status, _)) => {
                self.note_away(url, &format!("HTTP {}", status.as_u16()));
                false
            }
            Err(error) => {
                self.note_away(url, &error);
                false
            }
        }
    }

    /// Asked by a browser that could not load the script of the provider. Returns whether proof of
    /// work is used now.
    pub async fn probe(&self, who: &Who<'_>) -> bool {
        let Some(captcha) = who
            .app
            .challenge
            .as_ref()
            .and_then(|config| config.captcha.as_ref())
        else {
            return false;
        };
        let url = captcha_url(captcha);
        if self.away(url) {
            return true;
        }
        // Visitors cannot make the server ask more often than the gate of passwords allows.
        match outbound::post_form(url, &[]).await {
            Ok((status, _)) if !status.is_server_error() => false,
            Ok((status, _)) => {
                self.note_away(url, &format!("HTTP {}", status.as_u16()));
                true
            }
            Err(error) => {
                self.note_away(url, &error);
                true
            }
        }
    }

    /// Whether the visitor may pass the gate of the application.
    pub fn admitted(&self, who: &Who<'_>, gate: &GateConfig) -> bool {
        let binding = gate_binding(&who.app.name, gate);
        cookie(who.headers, GATE_COOKIE)
            .is_some_and(|token| self.tokens.read("gate", &binding, token, now()).is_some())
    }

    fn admit(&self, who: &Who<'_>, gate: &GateConfig, name: &str, back: &str) -> Reply {
        let seconds = u64::from(gate.session_seconds);
        let binding = gate_binding(&who.app.name, gate);
        let token = self.tokens.sign("gate", &binding, now() + seconds, name);
        let cookies = token
            .map(|token| set_cookie(GATE_COOKIE, &token, seconds, who.https))
            .into_iter()
            .collect();
        Reply::redirect(pages::safe_back(back).to_owned(), cookies)
    }

    /// What a visitor who has not passed the gate gets.
    pub async fn ask(&self, who: &Who<'_>, gate: &GateConfig, host: &str, back: &str) -> Reply {
        if gate.kind != GateKind::Oidc {
            return Reply::page(401, pages::login(gate.kind, pages::safe_back(back), false));
        }
        match self.authorize(who, gate, host, back).await {
            Ok(reply) => reply,
            Err(error) => {
                tracing::error!(error, app = who.app.name, "OIDC login cannot start");
                unavailable()
            }
        }
    }

    /// The login form of the password and LDAP gates.
    pub async fn log_in(
        &self,
        who: &Who<'_>,
        gate: &GateConfig,
        field: impl Fn(&str) -> Option<String>,
    ) -> Reply {
        let back = field("back").unwrap_or_default();
        let back = pages::safe_back(&back).to_owned();
        let password = field("password").unwrap_or_default();
        let username = field("username").unwrap_or_default().trim().to_owned();
        let masked: String = username.chars().take(1).collect();
        let key = format!(
            "gate {} {} {}",
            who.app.name,
            who.address,
            username.to_lowercase()
        );
        let label = format!("{}\tgate\t{}\t{masked}***", who.app.name, who.address);
        let attempt = match self.logins.begin(&key, &label, GATE_LOCKOUT) {
            Ok(attempt) => attempt,
            Err(_) => {
                let text = "Too many attempts. Try again later.";
                return Reply::page(429, pages::message("Sign-in paused", text));
            }
        };
        if password.len() > 256 || username.len() > 256 {
            attempt.failed();
            return Reply::page(401, pages::login(gate.kind, &back, true));
        }
        let accepted = match gate.kind {
            GateKind::Password => Ok(self.check_password(gate, password).await),
            GateKind::Ldap => {
                let name = gate.bind_dn.as_deref().unwrap_or_default();
                let name = name.replace("{username}", &rakitra_bot::ldap::escape_dn(&username));
                let url = gate.ldap_url.as_deref().unwrap_or_default();
                if username.is_empty() {
                    Ok(false)
                } else {
                    outbound::ldap_bind(url, &name, &password).await
                }
            }
            GateKind::Oidc => Ok(false),
        };
        match accepted {
            Ok(true) => {
                attempt.succeeded();
                self.admit(who, gate, &username, &back)
            }
            Ok(false) => {
                attempt.failed();
                Reply::page(401, pages::login(gate.kind, &back, true))
            }
            Err(error) => {
                tracing::error!(error, app = who.app.name, "the gate cannot check a login");
                unavailable()
            }
        }
    }

    async fn check_password(&self, gate: &GateConfig, password: String) -> bool {
        let Some(hash) = gate.password_hash.clone() else {
            return false;
        };
        let Ok(_one) = self.hashing.acquire().await else {
            return false;
        };
        let check = tokio::task::spawn_blocking(move || {
            PasswordHash::new(&hash).is_ok_and(|hash| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &hash)
                    .is_ok()
            })
        });
        check.await.unwrap_or(false)
    }

    async fn provider(&self, gate: &GateConfig) -> Result<Provider, String> {
        let issuer = gate.issuer.as_deref().ok_or("the issuer is not set")?;
        {
            let providers = self
                .providers
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some((until, provider)) = providers.get(issuer)
                && *until > Instant::now()
            {
                return Ok(provider.clone());
            }
        }
        let base = issuer.trim_end_matches('/');
        let url = format!("{base}/.well-known/openid-configuration");
        let (status, body) = outbound::get(&url).await?;
        if !status.is_success() {
            return Err(format!("discovery answered HTTP {}", status.as_u16()));
        }
        let provider: Provider =
            serde_json::from_slice(&body).map_err(|error| format!("discovery: {error}"))?;
        if provider.issuer.trim_end_matches('/') != base {
            return Err("discovery names a different issuer".into());
        }
        let mut providers = self
            .providers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        providers.insert(
            issuer.to_owned(),
            (Instant::now() + DISCOVERY, provider.clone()),
        );
        Ok(provider)
    }

    async fn authorize(
        &self,
        who: &Who<'_>,
        gate: &GateConfig,
        host: &str,
        back: &str,
    ) -> Result<Reply, String> {
        let provider = self.provider(gate).await?;
        let nonce = random().map_err(|error| error.to_string())?;
        let callback = callback(who.https, host);
        let payload = format!("{nonce}\n{callback}\n{}", pages::safe_back(back));
        let binding = gate_binding(&who.app.name, gate);
        let state = self
            .tokens
            .sign("state", &binding, now() + 600, &payload)
            .ok_or("cannot create the state")?;
        let join = if provider.authorization_endpoint.contains('?') {
            '&'
        } else {
            '?'
        };
        let location = format!(
            "{}{join}response_type=code&client_id={}&redirect_uri={}&scope=openid%20email\
             &state={}&nonce={nonce}",
            provider.authorization_endpoint,
            encode(gate.client_id.as_deref().unwrap_or_default()),
            encode(&callback),
            encode(&state),
        );
        // Only the browser that started the login may finish it.
        let cookies = vec![set_cookie(STATE_COOKIE, &nonce, 600, who.https)];
        Ok(Reply {
            status: 302,
            body: String::new(),
            location: Some(location),
            cookies,
        })
    }

    /// The return from the OIDC provider.
    pub async fn finish_oidc(
        &self,
        who: &Who<'_>,
        gate: &GateConfig,
        secret: Option<&str>,
        field: impl Fn(&str) -> Option<String>,
    ) -> Reply {
        match self.exchange(who, gate, secret, field).await {
            Ok((name, back)) => self.admit(who, gate, &name, &back),
            Err(error) => {
                tracing::warn!(error, app = who.app.name, "OIDC login refused");
                let text = "The sign-in was not accepted. Open the page you wanted again.";
                Reply::page(403, pages::message("Sign-in failed", text))
            }
        }
    }

    /// Returns who logged in and where they wanted to go.
    async fn exchange(
        &self,
        who: &Who<'_>,
        gate: &GateConfig,
        secret: Option<&str>,
        field: impl Fn(&str) -> Option<String>,
    ) -> Result<(String, String), String> {
        let secret = secret.ok_or("the client secret is missing")?;
        let binding = gate_binding(&who.app.name, gate);
        let state = field("state").ok_or("no state")?;
        let (payload, _) = self
            .tokens
            .read("state", &binding, &state, now())
            .ok_or("the state is unknown or has expired")?;
        let mut parts = payload.splitn(3, '\n');
        let (Some(nonce), Some(callback), Some(back)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err("the state is incomplete".into());
        };
        if cookie(who.headers, STATE_COOKIE) != Some(nonce)
            || !self.once.first(&state, now() + 600, now())
        {
            return Err("the state belongs to another browser or was already used".into());
        }
        let code = field("code").ok_or("no code")?;
        let provider = self.provider(gate).await?;
        let client = gate.client_id.as_deref().unwrap_or_default();
        let fields = [
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", callback),
            ("client_id", client),
            ("client_secret", secret),
        ];
        let (status, body) = outbound::post_form(&provider.token_endpoint, &fields).await?;
        if !status.is_success() {
            return Err(format!(
                "the token endpoint answered HTTP {}",
                status.as_u16()
            ));
        }
        #[derive(Deserialize)]
        struct Answer {
            id_token: String,
        }
        let answer: Answer =
            serde_json::from_slice(&body).map_err(|_| "the answer has no id_token")?;
        // The token came straight from the provider over a checked connection, which OpenID
        // Connect Core 3.1.3.7 accepts instead of checking its signature.
        let claims = answer
            .id_token
            .split('.')
            .nth(1)
            .ok_or("malformed id_token")?;
        let claims = BASE64_URL_SAFE_NO_PAD
            .decode(claims)
            .map_err(|_| "malformed id_token")?;
        let claims: Claims = serde_json::from_slice(&claims).map_err(|_| "malformed id_token")?;
        let for_us = match &claims.aud {
            serde_json::Value::String(audience) => audience == client,
            serde_json::Value::Array(list) => list.iter().any(|item| item == client),
            _ => false,
        };
        if claims.iss != provider.issuer
            || !for_us
            || claims.exp <= now()
            || claims.nonce.as_deref() != Some(nonce)
        {
            return Err("the id_token does not match".into());
        }
        allowed(gate, &claims)?;
        Ok((claims.email.unwrap_or(claims.sub), back.to_owned()))
    }
}

fn allowed(gate: &GateConfig, claims: &Claims) -> Result<(), String> {
    if gate.emails.is_empty() && gate.email_domains.is_empty() {
        return Ok(());
    }
    // Only when the provider says so: with some, anyone can write any address into their own
    // account.
    let verified = claims
        .email_verified
        .as_ref()
        .is_some_and(|value| value == true || value == "true");
    let email = claims.email.as_deref().filter(|_| verified);
    let email = email.ok_or("the provider did not give a verified email")?;
    let domain = email.rsplit_once('@').map_or("", |(_, domain)| domain);
    let listed = gate
        .emails
        .iter()
        .any(|item| item.eq_ignore_ascii_case(email))
        || gate
            .email_domains
            .iter()
            .any(|item| item.eq_ignore_ascii_case(domain));
    listed
        .then_some(())
        .ok_or_else(|| "this email is not allowed".into())
}

fn callback(https: bool, host: &str) -> String {
    let scheme = if https { "https" } else { "http" };
    format!("{scheme}://{host}/.rakitra-waf/oidc")
}

fn unavailable() -> Reply {
    let text = "The sign-in service cannot be reached. Try again later.";
    Reply::page(503, pages::message("Sign-in unavailable", text))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn only_a_verified_address_opens_a_list() {
        let gate: GateConfig =
            serde_json::from_value(serde_json::json!({ "email_domains": ["shop.test"] })).unwrap();
        let claims = |verified: serde_json::Value| -> Claims {
            let mut value = serde_json::json!({
                "iss": "i", "aud": "a", "exp": 1, "sub": "s", "email": "ana@shop.test"
            });
            if !verified.is_null() {
                value["email_verified"] = verified;
            }
            serde_json::from_value(value).unwrap()
        };
        for accepted in [serde_json::json!(true), serde_json::json!("true")] {
            assert!(allowed(&gate, &claims(accepted)).is_ok());
        }
        for refused in [serde_json::Value::Null, serde_json::json!(false)] {
            assert!(allowed(&gate, &claims(refused)).is_err());
        }
    }
}
