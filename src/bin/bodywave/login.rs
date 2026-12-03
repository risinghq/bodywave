//! The EarthScope access token for a download: `EARTHSCOPE_TOKEN`, else the
//! login the EarthScope CLI stored, renewed when it is about to expire.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bodywave::fetch::earthscope::{self, Tokens};

use crate::ui::Failure;

pub const HINT: &str = "log in with `uvx --from earthscope-cli es login`, \
                        or set EARTHSCOPE_TOKEN to an access token";

/// The access token, or `None` when there is no login, so the request goes
/// out anonymously.
pub fn token() -> Result<Option<String>, Failure> {
    if let Some(token) = std::env::var(earthscope::TOKEN_VAR)
        .ok()
        .filter(|t| !t.is_empty())
    {
        return Ok(Some(token));
    }
    let Some(path) = std::env::home_dir().map(|h| h.join(".earthscope/default/tokens.json")) else {
        return Ok(None);
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    };
    let tokens: Tokens =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(token) = tokens.fresh(now()) {
        return Ok(Some(token.to_owned()));
    }
    let Some(form) = tokens.refresh_form() else {
        return Err(Failure::from(format!(
            "the EarthScope login in {} has expired",
            path.display()
        ))
        .with_hint(HINT));
    };
    let answer = ureq::post(earthscope::TOKEN_URL)
        .send_form(form)
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| {
            Failure::from(format!("renewing the EarthScope login: {e}")).with_hint(HINT)
        })?;
    let renewed = tokens.refreshed(&answer)?;
    save(&path, &renewed)?;
    Ok(renewed.access_token)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Writes the tokens back owner-only through a rename, so the EarthScope CLI
/// never reads a partial file. A rotated refresh token must be saved, or the
/// stored login stops working.
fn save(path: &Path, tokens: &Tokens) -> Result<(), Failure> {
    let json = serde_json::to_string_pretty(tokens).map_err(|e| e.to_string())?;
    let partial: PathBuf = path.with_file_name(".tokens-bodywave.json");
    let failed = |e: std::io::Error| Failure::from(format!("{}: {e}", partial.display()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&partial).map_err(failed)?;
    file.write_all(json.as_bytes()).map_err(failed)?;
    file.sync_all().map_err(failed)?;
    fs::rename(&partial, path).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}
