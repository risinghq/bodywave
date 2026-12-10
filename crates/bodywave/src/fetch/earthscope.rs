//! EarthScope's login. Its dataselect service answers without one, up to 1 GiB
//! a day for each network address; a login raises that to 1 TiB.
//! bodywave reuses the tokens the EarthScope CLI (`es login`) keeps in
//! `~/.earthscope/default/tokens.json`: an access token, a JWT sent as
//! `Authorization: Bearer`, and a refresh token that trades for a new one at
//! [`TOKEN_URL`]. The file and the HTTP calls live in `main`.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

/// The environment variable that holds an access token and overrides the
/// stored login.
pub const TOKEN_VAR: &str = "EARTHSCOPE_TOKEN";

pub const TOKEN_URL: &str = "https://login.earthscope.org/oauth/token";

/// The EarthScope SDK's public client id; refresh tokens are bound to it.
pub const CLIENT_ID: &str = "b9DtAFBd6QvMg761vI3YhYquNZbJX5G0";

/// Seconds before its expiry at which an access token is renewed, so it
/// does not expire during the download.
const MARGIN: u64 = 300;

/// The tokens file of the EarthScope SDK, in its field names. Fields it
/// leaves out stay out when the file is written back.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Tokens {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
}

impl Tokens {
    /// The access token when it stays valid past `now` (Unix seconds) by
    /// `MARGIN`.
    pub fn fresh(&self, now: u64) -> Option<&str> {
        let token = self.access_token.as_deref()?;
        (expiry(token)? > now + MARGIN).then_some(token)
    }

    /// The form fields of the refresh request, when there is a refresh token.
    pub fn refresh_form(&self) -> Option<[(&str, &str); 3]> {
        let refresh = self.refresh_token.as_deref()?;
        Some([
            ("grant_type", "refresh_token"),
            ("client_id", CLIENT_ID),
            ("refresh_token", refresh),
        ])
    }

    /// The tokens after the login service answered a refresh with `json`. A
    /// service that does not rotate refresh tokens leaves the field out, and
    /// the old one stays valid.
    pub fn refreshed(&self, json: &str) -> Result<Tokens, String> {
        let mut new: Tokens =
            serde_json::from_str(json).map_err(|e| format!("EarthScope login answer: {e}"))?;
        if new.access_token.is_none() {
            return Err("EarthScope login answer has no access token".into());
        }
        if new.refresh_token.is_none() {
            new.refresh_token.clone_from(&self.refresh_token);
        }
        if new.id_token.is_none() {
            new.id_token.clone_from(&self.id_token);
        }
        Ok(new)
    }
}

/// The expiry of a JWT in Unix seconds, from the `exp` claim of its payload.
pub fn expiry(token: &str) -> Option<u64> {
    #[derive(Deserialize)]
    struct Claims {
        exp: u64,
    }
    let payload = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    serde_json::from_slice::<Claims>(&bytes).ok().map(|c| c.exp)
}

/// Whether `url` belongs to EarthScope, the only service that gets the token.
pub fn serves(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let Some(rest) = rest else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    host == "earthscope.org" || host.ends_with(".earthscope.org")
}
