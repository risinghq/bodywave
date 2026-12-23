//! The EarthScope login, by OAuth 2.0 device authorization (RFC 8628).

use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use super::Error;
use super::http::Request;
use crate::fetch::earthscope::{self, CLIENT_ID, Tokens};

const DEVICE_URL: &str = "https://login.earthscope.org/oauth/device/code";
const AUDIENCE: &str = "https://api.earthscope.org";
const TOKENS: &str = "tokens.json";
const RENEWAL_TIMEOUT: Duration = Duration::from_secs(10);

/// A login in progress: the person opens `address` and confirms `code`.
#[derive(Clone, Debug, Deserialize)]
pub struct Device {
    #[serde(rename = "verification_uri_complete")]
    pub address: String,
    #[serde(rename = "user_code")]
    pub code: String,
    device_code: String,
    /// Seconds between polls.
    pub interval: u64,
    /// Seconds until the code expires.
    pub expires_in: u64,
}

#[derive(Debug)]
pub enum Poll {
    /// The person has not confirmed yet; ask again after the interval.
    Pending,
    /// Ask again after the interval plus five seconds.
    SlowDown,
    Done(Tokens),
}

pub fn start() -> Result<Device, Error> {
    let answer = Request::form(
        DEVICE_URL,
        &[
            ("client_id", CLIENT_ID),
            ("scope", "offline_access"),
            ("audience", AUDIENCE),
        ],
    )
    .send()
    .map_err(|e| format!("starting the EarthScope login: {e}"))?;
    if !(200..300).contains(&answer.status) {
        return Err(format!(
            "starting the EarthScope login: http status: {}",
            answer.status
        )
        .into());
    }
    let json = String::from_utf8_lossy(&answer.body);
    Ok(serde_json::from_str(&json).map_err(|e| format!("EarthScope login answer: {e}"))?)
}

/// Asks once whether the person confirmed `device`'s code.
pub fn poll(device: &Device) -> Result<Poll, Error> {
    let answer = Request::form(
        earthscope::TOKEN_URL,
        &[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("device_code", device.device_code.as_str()),
            ("client_id", CLIENT_ID),
        ],
    )
    .send()
    .map_err(|e| format!("EarthScope login: {e}"))?;
    let json = String::from_utf8_lossy(&answer.body);
    if (200..300).contains(&answer.status) {
        return Ok(Poll::Done(Tokens::default().refreshed(&json)?));
    }
    match oauth_error(&answer.body).as_deref() {
        Some("authorization_pending") => Ok(Poll::Pending),
        Some("slow_down") => Ok(Poll::SlowDown),
        Some("access_denied") => Err(Error::Login("the EarthScope login was declined".into())),
        Some(e) => Err(Error::Login(format!("EarthScope login: {e}"))),
        None => Err(Error::Login(format!("EarthScope login: {json}"))),
    }
}

fn oauth_error(body: &[u8]) -> Option<String> {
    #[derive(Deserialize)]
    struct Refused {
        error: String,
    }
    serde_json::from_slice::<Refused>(body)
        .ok()
        .map(|r| r.error)
}

/// Waits until the person confirms `device`'s code, then stores the tokens in
/// [`folder`].
pub fn finish(device: &Device) -> Result<(), Error> {
    let folder = folder().ok_or("no home directory to store the EarthScope login in")?;
    let mut interval = Duration::from_secs(device.interval.max(1));
    let deadline = SystemTime::now() + Duration::from_secs(device.expires_in);
    while SystemTime::now() < deadline {
        std::thread::sleep(interval);
        match poll(device)? {
            Poll::Pending => {}
            Poll::SlowDown => interval += Duration::from_secs(5),
            Poll::Done(tokens) => {
                let _lock = lock(&folder)?;
                return save(&folder.join(TOKENS), &tokens);
            }
        }
    }
    Err(Error::Login("the EarthScope login code expired".into()))
}

/// The token to send to `url`: `None` when its host is not EarthScope's or
/// there is no login.
pub fn token(url: &str) -> Result<Option<String>, Error> {
    if !earthscope::serves(url) {
        return Ok(None);
    }
    if let Some(token) = set_token() {
        return Ok(Some(token));
    }
    match folder() {
        Some(folder) => access_token(&folder, renew),
        None => Ok(None),
    }
}

/// Whether a login is stored or set, fresh or renewable.
pub fn signed_in() -> bool {
    set_token().is_some()
        || folder()
            .and_then(|f| stored(&f.join(TOKENS)).ok().flatten())
            .is_some_and(|t| t.fresh(now()).is_some() || t.refresh_token.is_some())
}

pub fn folder() -> Option<PathBuf> {
    std::env::home_dir().map(|h| h.join(".earthscope/bodywave"))
}

pub fn access_token(
    folder: &Path,
    renew: impl FnOnce(&Tokens) -> Result<Tokens, Error>,
) -> Result<Option<String>, Error> {
    let path = folder.join(TOKENS);
    if !path.exists() {
        return Ok(None);
    }
    let _lock = lock(folder)?;
    let Some(tokens) = stored(&path)? else {
        return Ok(None);
    };
    if let Some(token) = tokens.fresh(now()) {
        return Ok(Some(token.to_owned()));
    }
    match renew(&tokens) {
        Ok(renewed) => {
            save(&path, &renewed)?;
            Ok(renewed.access_token)
        }
        Err(Error::Login(why)) => {
            fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Err(Error::Login(why))
        }
        Err(failed) => Err(failed),
    }
}

fn set_token() -> Option<String> {
    std::env::var(earthscope::TOKEN_VAR)
        .ok()
        .filter(|t| !t.is_empty())
}

fn renew(tokens: &Tokens) -> Result<Tokens, Error> {
    let form = tokens
        .refresh_form()
        .ok_or_else(|| Error::Login("the EarthScope login has expired".into()))?;
    let failed = |why| format!("renewing the EarthScope login: {why}");
    let answer = Request::form(earthscope::TOKEN_URL, &form)
        .timeout(RENEWAL_TIMEOUT)
        .send()
        .map_err(failed)?;
    if (200..300).contains(&answer.status) {
        return Ok(tokens.refreshed(&String::from_utf8_lossy(&answer.body))?);
    }
    let why = failed(format!("http status: {}", answer.status));
    match oauth_error(&answer.body).as_deref() {
        Some("invalid_grant") => Err(Error::Login(why)),
        _ => Err(Error::Failed(why)),
    }
}

fn lock(folder: &Path) -> Result<File, Error> {
    let path = folder.join("tokens.lock");
    let failed = |e: std::io::Error| Error::from(format!("{}: {e}", path.display()));
    fs::create_dir_all(folder).map_err(failed)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(failed)?;
    file.lock().map_err(failed)?;
    Ok(file)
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

/// Writes the tokens owner-only through a rename, so a reader never sees a
/// partial file. A rotated refresh token must be saved, or the stored login
/// stops working.
fn save(path: &Path, tokens: &Tokens) -> Result<(), Error> {
    let json = serde_json::to_string_pretty(tokens).map_err(|e| e.to_string())?;
    let partial = path.with_extension("json.partial");
    let failed = |e: std::io::Error| Error::from(format!("{}: {e}", partial.display()));
    let mut options = File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&partial).map_err(failed)?;
    file.write_all(json.as_bytes()).map_err(failed)?;
    file.sync_all().map_err(failed)?;
    fs::rename(&partial, path).map_err(|e| Error::from(format!("{}: {e}", path.display())))
}
