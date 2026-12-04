//! The EarthScope login: `EARTHSCOPE_TOKEN`, else the tokens file the
//! EarthScope CLI (`es login`) and [`finish`] write, renewed when it is about
//! to expire. A login starts with [`start`]: the person opens its address,
//! confirms its code, and [`finish`] receives the tokens (OAuth 2.0 device
//! authorization, RFC 8628).

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use super::Error;
use crate::fetch::earthscope::{self, CLIENT_ID, Tokens};

const DEVICE_URL: &str = "https://login.earthscope.org/oauth/device/code";
const AUDIENCE: &str = "https://api.earthscope.org";

/// The access token, or `None` when there is no login, so the request goes
/// out anonymously.
pub fn token() -> Result<Option<String>, Error> {
    if let Some(token) = std::env::var(earthscope::TOKEN_VAR)
        .ok()
        .filter(|t| !t.is_empty())
    {
        return Ok(Some(token));
    }
    let Some(path) = path() else { return Ok(None) };
    let Some(tokens) = stored(&path)? else {
        return Ok(None);
    };
    if let Some(token) = tokens.fresh(now()) {
        return Ok(Some(token.to_owned()));
    }
    let Some(form) = tokens.refresh_form() else {
        return Err(Error::Login(format!(
            "the EarthScope login in {} has expired",
            path.display()
        )));
    };
    let answer = ureq::post(earthscope::TOKEN_URL)
        .send_form(form)
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| Error::Login(format!("renewing the EarthScope login: {e}")))?;
    let renewed = tokens.refreshed(&answer)?;
    save(&path, &renewed)?;
    Ok(renewed.access_token)
}

/// Whether a login is stored or set, fresh or renewable.
pub fn signed_in() -> bool {
    std::env::var(earthscope::TOKEN_VAR).is_ok_and(|t| !t.is_empty())
        || path()
            .and_then(|p| stored(&p).ok().flatten())
            .is_some_and(|t| t.fresh(now()).is_some() || t.refresh_token.is_some())
}

/// A login in progress: the person opens `address` and confirms `code`.
#[derive(Clone, Debug, Deserialize)]
pub struct Device {
    #[serde(rename = "verification_uri_complete")]
    pub address: String,
    #[serde(rename = "user_code")]
    pub code: String,
    device_code: String,
    /// Seconds between polls.
    interval: u64,
    /// Seconds until the code expires.
    expires_in: u64,
}

/// Starts a login.
pub fn start() -> Result<Device, Error> {
    let answer = ureq::post(DEVICE_URL)
        .send_form([
            ("client_id", CLIENT_ID),
            ("scope", "offline_access"),
            ("audience", AUDIENCE),
        ])
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| format!("starting the EarthScope login: {e}"))?;
    Ok(serde_json::from_str(&answer).map_err(|e| format!("EarthScope login answer: {e}"))?)
}

/// Waits until the person confirms `device`'s code, then stores the tokens
/// where [`token`] and the EarthScope CLI read them.
pub fn finish(device: &Device) -> Result<(), Error> {
    #[derive(Deserialize)]
    struct Refused {
        error: String,
    }
    let path = path().ok_or("no home directory to store the EarthScope login in")?;
    let mut interval = Duration::from_secs(device.interval.max(1));
    let deadline = SystemTime::now() + Duration::from_secs(device.expires_in);
    while SystemTime::now() < deadline {
        std::thread::sleep(interval);
        let answer = ureq::post(earthscope::TOKEN_URL)
            .config()
            .http_status_as_error(false)
            .build()
            .send_form([
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", device.device_code.as_str()),
                ("client_id", CLIENT_ID),
            ])
            .and_then(|mut r| Ok((r.status(), r.body_mut().read_to_string()?)))
            .map_err(|e| format!("EarthScope login: {e}"))?;
        match answer {
            (status, json) if status.is_success() => {
                let tokens = Tokens::default().refreshed(&json)?;
                return save(&path, &tokens);
            }
            (_, json) => match serde_json::from_str::<Refused>(&json).map(|r| r.error) {
                Ok(e) if e == "authorization_pending" => {}
                Ok(e) if e == "slow_down" => interval += Duration::from_secs(5),
                Ok(e) if e == "access_denied" => {
                    return Err(Error::Login("the EarthScope login was declined".into()));
                }
                Ok(e) => return Err(Error::Login(format!("EarthScope login: {e}"))),
                Err(_) => return Err(Error::Login(format!("EarthScope login: {json}"))),
            },
        }
    }
    Err(Error::Login("the EarthScope login code expired".into()))
}

fn path() -> Option<PathBuf> {
    std::env::home_dir().map(|h| h.join(".earthscope/default/tokens.json"))
}

fn stored(path: &Path) -> Result<Option<Tokens>, Error> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    };
    Ok(Some(
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?,
    ))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Writes the tokens owner-only through a rename, so the EarthScope CLI
/// never reads a partial file. A rotated refresh token must be saved, or the
/// stored login stops working.
fn save(path: &Path, tokens: &Tokens) -> Result<(), Error> {
    let json = serde_json::to_string_pretty(tokens).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let partial: PathBuf = path.with_file_name(".tokens-bodywave.json");
    let failed = |e: std::io::Error| Error::from(format!("{}: {e}", partial.display()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&partial).map_err(failed)?;
    file.write_all(json.as_bytes()).map_err(failed)?;
    file.sync_all().map_err(failed)?;
    fs::rename(&partial, path).map_err(|e| Error::from(format!("{}: {e}", path.display())))
}
