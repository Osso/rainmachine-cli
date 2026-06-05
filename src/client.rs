//! HTTP client for the RainMachine REST API.
//!
//! Handles self-signed TLS, token caching, automatic re-login on 401/expiry,
//! and retries on transient network errors.

use anyhow::{Context, Result, anyhow, bail};
use reqwest::StatusCode;
use reqwest::blocking::{Client as HttpClient, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

use crate::config::{self, CachedToken, Config};

const MAX_RETRIES: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_millis(500);
/// Re-login if the cached token expires within this many seconds.
const EXPIRY_SKEW_SECS: u64 = 24 * 60 * 60;

pub struct Client {
    http: HttpClient,
    base: String,
    config: Config,
    token: Option<String>,
}

#[derive(Deserialize)]
struct LoginResponse {
    access_token: String,
    expires_in: u64,
    #[serde(rename = "statusCode")]
    status_code: Option<i64>,
}

impl Client {
    pub fn new(config: Config) -> Result<Client> {
        let http = HttpClient::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(30))
            .build()
            .context("failed to build HTTP client")?;
        let base = config.url.trim_end_matches('/').to_string();
        let token = config::load_token().and_then(|t| {
            if t.expires_at > config::now_secs() + EXPIRY_SKEW_SECS {
                Some(t.access_token)
            } else {
                None
            }
        });
        Ok(Client {
            http,
            base,
            config,
            token,
        })
    }

    /// Return a valid token, logging in (and caching) if needed.
    fn token(&mut self) -> Result<String> {
        if let Some(token) = &self.token {
            return Ok(token.clone());
        }
        self.login()
    }

    fn login(&mut self) -> Result<String> {
        let url = format!("{}/api/4/auth/login", self.base);
        let body = json!({ "pwd": self.config.password, "remember": 1 });
        let resp = self.send_with_retry(|| self.http.post(&url).json(&body).send())?;
        let status = resp.status();
        let parsed: LoginResponse = resp.json().context("login response was not valid JSON")?;
        if !status.is_success() || parsed.status_code.unwrap_or(0) != 0 {
            bail!("login failed (HTTP {status}); check the password in config.toml");
        }
        let expires_at = config::now_secs() + parsed.expires_in;
        config::save_token(&CachedToken {
            access_token: parsed.access_token.clone(),
            expires_at,
        })?;
        self.token = Some(parsed.access_token.clone());
        Ok(parsed.access_token)
    }

    /// Build a `/api/4/<path>` URL with the access token appended.
    fn api_url(&self, path: &str, token: &str) -> String {
        let sep = if path.contains('?') { '&' } else { '?' };
        format!("{}/api/4/{}{}access_token={}", self.base, path, sep, token)
    }

    /// GET an endpoint, returning parsed JSON. Re-logs in once on 401.
    pub fn get(&mut self, path: &str) -> Result<Value> {
        self.request(path, None)
    }

    /// POST an endpoint with a JSON body, returning parsed JSON. Re-logs in
    /// once on 401.
    pub fn post(&mut self, path: &str, body: Value) -> Result<Value> {
        self.request(path, Some(body))
    }

    fn request(&mut self, path: &str, body: Option<Value>) -> Result<Value> {
        let token = self.token()?;
        let resp = self.dispatch(path, &token, body.clone())?;
        if resp.status() == StatusCode::UNAUTHORIZED {
            // Token rejected: clear, re-login, retry once.
            config::clear_token();
            self.token = None;
            let token = self.login()?;
            let resp = self.dispatch(path, &token, body)?;
            return parse_response(resp, path);
        }
        parse_response(resp, path)
    }

    fn dispatch(&self, path: &str, token: &str, body: Option<Value>) -> Result<Response> {
        let url = self.api_url(path, token);
        self.send_with_retry(|| match &body {
            Some(b) => self.http.post(&url).json(b).send(),
            None => self.http.get(&url).send(),
        })
    }

    /// Run a request closure with retries on transient network errors.
    fn send_with_retry<F>(&self, make: F) -> Result<Response>
    where
        F: Fn() -> reqwest::Result<Response>,
    {
        let mut last_err = None;
        for attempt in 0..MAX_RETRIES {
            match make() {
                Ok(resp) => return Ok(resp),
                Err(err) if is_transient(&err) && attempt + 1 < MAX_RETRIES => {
                    last_err = Some(err);
                    std::thread::sleep(RETRY_DELAY * (attempt + 1));
                }
                Err(err) => return Err(anyhow!(err)).context("request failed"),
            }
        }
        Err(anyhow!(last_err.unwrap())).context("request failed after retries")
    }
}

fn is_transient(err: &reqwest::Error) -> bool {
    err.is_timeout() || err.is_connect() || err.is_request()
}

fn parse_response(resp: Response, path: &str) -> Result<Value> {
    let status = resp.status();
    let text = resp.text().unwrap_or_default();
    if !status.is_success() {
        bail!("GET/POST {path} failed: HTTP {status}: {text}");
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text)
        .with_context(|| format!("response from {path} was not valid JSON: {text}"))
}
