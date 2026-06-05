//! Configuration and cached-token handling.
//!
//! Config lives at `~/.config/rainmachine/config.toml` and the cached access
//! token at `~/.config/rainmachine/token.json`.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const DEFAULT_URL: &str = "https://rainmachine.localdomain:8080";

#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    /// Base URL of the controller, e.g. `https://rainmachine.localdomain:8080`.
    #[serde(default = "default_url")]
    pub url: String,
    /// Device password used for login.
    pub password: String,
}

fn default_url() -> String {
    DEFAULT_URL.to_string()
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CachedToken {
    pub access_token: String,
    /// Unix timestamp (seconds) after which the token is considered expired.
    pub expires_at: u64,
}

fn config_dir() -> Result<PathBuf> {
    let dir = dirs::config_dir()
        .context("could not determine config directory")?
        .join("rainmachine");
    Ok(dir)
}

pub fn config_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.toml"))
}

fn token_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("token.json"))
}

impl Config {
    pub fn load() -> Result<Config> {
        let path = config_path()?;
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!(
                "could not read config at {}; create it with a `password` field",
                path.display()
            )
        })?;
        let config: Config =
            toml::from_str(&text).with_context(|| format!("invalid TOML in {}", path.display()))?;
        Ok(config)
    }
}

pub fn load_token() -> Option<CachedToken> {
    let path = token_path().ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_token(token: &CachedToken) -> Result<()> {
    let dir = config_dir()?;
    std::fs::create_dir_all(&dir)?;
    let path = token_path()?;
    let text = serde_json::to_string_pretty(token)?;
    std::fs::write(&path, text).with_context(|| format!("could not write {}", path.display()))?;
    restrict_permissions(&path);
    Ok(())
}

pub fn clear_token() {
    if let Ok(path) = token_path() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &std::path::Path) {}

/// Now as a Unix timestamp in seconds.
pub fn now_secs() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
