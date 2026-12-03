//! Requests to the catalogues, the FDSN services and GMRT.

use bodywave::fetch::earthscope;
use bodywave::structures::gmrt;

use crate::login;
use crate::ui::Failure;

/// The body of a successful answer, or `None` for 204 No Content, which FDSN
/// services send when nothing matches.
pub fn get(url: &str) -> Result<Option<Vec<u8>>, String> {
    body(ureq::get(url).call(), url)
}

/// A dataselect request, with the EarthScope login when the service is
/// EarthScope's.
pub fn dataselect(url: &str, body_text: &str) -> Result<Option<Vec<u8>>, Failure> {
    let earthscope = earthscope::serves(url);
    let mut request = ureq::post(url);
    if earthscope && let Some(token) = login::token()? {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    match request.send(body_text) {
        Err(ureq::Error::StatusCode(code @ (401 | 403))) if earthscope => Err(Failure::from(
            format!("{url}: EarthScope refused the download ({code}) without a valid login"),
        )
        .with_hint(login::HINT)),
        response => Ok(body(response, url)?),
    }
}

/// GMRT's elevation at an epicentre, in km above sea level.
pub fn elevation(latitude: f32, longitude: f32) -> Result<f32, String> {
    let url = gmrt::url(latitude, longitude);
    gmrt::elevation(&text(get(&url)?, &url)?)
}

pub fn post_json(url: &str, json: &str) -> Result<Option<Vec<u8>>, String> {
    body(
        ureq::post(url)
            .header("Content-Type", "application/json")
            .send(json),
        url,
    )
}

/// A body as text, refused when there is none.
pub fn text(body: Option<Vec<u8>>, url: &str) -> Result<String, String> {
    String::from_utf8(body.ok_or_else(|| format!("{url}: no content"))?)
        .map_err(|e| format!("{url}: {e}"))
}

fn body(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    url: &str,
) -> Result<Option<Vec<u8>>, String> {
    const LIMIT: u64 = 1 << 30;
    let mut response = response.map_err(|e| format!("{url}: {e}"))?;
    if response.status() == 204 {
        return Ok(None);
    }
    response
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map(Some)
        .map_err(|e| format!("{url}: {e}"))
}
