//! The EarthScope login: `EARTHSCOPE_TOKEN`, else the tokens file the
//! EarthScope CLI (`es login`) and [`finish`] write, renewed when it is about
//! to expire. A login starts with [`start`]: the person opens its address,
//! confirms its code, and [`poll`] receives the tokens (OAuth 2.0 device
//! authorization, RFC 8628). A build for the browser has no tokens file or
//! thread to sleep on: its caller keeps the tokens, waits between [`poll`]
//! calls and renews with [`renew`].

use serde::Deserialize;

use super::Error;
use super::http::Request;
use crate::fetch::earthscope::{self, CLIENT_ID, Tokens};

const DEVICE_URL: &str = "https://login.earthscope.org/oauth/device/code";
const AUDIENCE: &str = "https://api.earthscope.org";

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

/// What one poll of a login learned.
#[derive(Debug)]
pub enum Poll {
    /// The person has not confirmed yet; ask again after the interval.
    Pending,
    /// Ask again after the interval plus five seconds.
    SlowDown,
    Done(Tokens),
}

/// Starts a login.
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
    #[derive(Deserialize)]
    struct Refused {
        error: String,
    }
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
    match serde_json::from_str::<Refused>(&json).map(|r| r.error) {
        Ok(e) if e == "authorization_pending" => Ok(Poll::Pending),
        Ok(e) if e == "slow_down" => Ok(Poll::SlowDown),
        Ok(e) if e == "access_denied" => {
            Err(Error::Login("the EarthScope login was declined".into()))
        }
        Ok(e) => Err(Error::Login(format!("EarthScope login: {e}"))),
        Err(_) => Err(Error::Login(format!("EarthScope login: {json}"))),
    }
}

/// `tokens` renewed through their refresh token.
pub fn renew(tokens: &Tokens) -> Result<Tokens, Error> {
    let form = tokens
        .refresh_form()
        .ok_or_else(|| Error::Login("the EarthScope login has expired".into()))?;
    let answer = Request::form(earthscope::TOKEN_URL, &form)
        .send()
        .map_err(|e| Error::Login(format!("renewing the EarthScope login: {e}")))?;
    if !(200..300).contains(&answer.status) {
        return Err(Error::Login(format!(
            "renewing the EarthScope login: http status: {}",
            answer.status
        )));
    }
    Ok(tokens.refreshed(&String::from_utf8_lossy(&answer.body))?)
}

#[cfg(not(target_family = "wasm"))]
pub use stored::{finish, signed_in, token};

#[cfg(not(target_family = "wasm"))]
mod stored {
    use std::fs;
    use std::io::{ErrorKind, Write};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::{Device, Error, Poll, Tokens, earthscope, renew};

    /// The access token, or `None` when there is no login, so the request
    /// goes out anonymously.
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
        if tokens.refresh_token.is_none() {
            return Err(Error::Login(format!(
                "the EarthScope login in {} has expired",
                path.display()
            )));
        }
        let renewed = renew(&tokens)?;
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

    /// Waits until the person confirms `device`'s code, then stores the
    /// tokens where [`token`] and the EarthScope CLI read them.
    pub fn finish(device: &Device) -> Result<(), Error> {
        let path = path().ok_or("no home directory to store the EarthScope login in")?;
        let mut interval = Duration::from_secs(device.interval.max(1));
        let deadline = SystemTime::now() + Duration::from_secs(device.expires_in);
        while SystemTime::now() < deadline {
            std::thread::sleep(interval);
            match super::poll(device)? {
                Poll::Pending => {}
                Poll::SlowDown => interval += Duration::from_secs(5),
                Poll::Done(tokens) => return save(&path, &tokens),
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
    /// never reads a partial file. A rotated refresh token must be saved, or
    /// the stored login stops working.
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
}
