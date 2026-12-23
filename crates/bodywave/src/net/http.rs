//! Every request the library sends goes through here.

/// A GET, or a POST when it has a body.
pub struct Request {
    url: String,
    headers: Vec<(&'static str, String)>,
    body: Option<Vec<u8>>,
    #[cfg(not(target_family = "wasm"))]
    timeout: Option<std::time::Duration>,
}

/// An answer of any status. A request that got no answer is an `Err`.
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Request {
    pub fn get(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            headers: Vec::new(),
            body: None,
            #[cfg(not(target_family = "wasm"))]
            timeout: None,
        }
    }

    pub fn post(url: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            body: Some(body.into()),
            ..Self::get(url)
        }
    }

    pub fn form(url: &str, pairs: &[(&str, &str)]) -> Self {
        Self::post(url, encode(pairs)).header("Content-Type", "application/x-www-form-urlencoded")
    }

    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn timeout(mut self, limit: std::time::Duration) -> Self {
        self.timeout = Some(limit);
        self
    }

    pub fn send(&self) -> Result<Response, String> {
        send(self).map_err(|e| format!("{}: {e}", self.url))
    }
}

/// How many requests a caller may give [`send_all`]. A synchronous
/// XMLHttpRequest blocks its worker, so a browser build sends one at a time.
pub const AT_ONCE: usize = if cfg!(target_family = "wasm") { 1 } else { 4 };

/// The answers are in the order of `requests`.
#[cfg(not(target_family = "wasm"))]
pub fn send_all(requests: &[Request]) -> Vec<Result<Response, String>> {
    std::thread::scope(|scope| {
        let calls: Vec<_> = requests.iter().map(|r| scope.spawn(|| r.send())).collect();
        calls
            .into_iter()
            .map(|call| call.join().expect("a request does not panic"))
            .collect()
    })
}

#[cfg(target_family = "wasm")]
pub fn send_all(requests: &[Request]) -> Vec<Result<Response, String>> {
    requests.iter().map(Request::send).collect()
}

fn encode(pairs: &[(&str, &str)]) -> String {
    fn escape(text: &str, out: &mut String) {
        for byte in text.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    out.push(byte as char);
                }
                _ => out.push_str(&format!("%{byte:02X}")),
            }
        }
    }
    let mut out = String::new();
    for (i, (name, value)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        escape(name, &mut out);
        out.push('=');
        escape(value, &mut out);
    }
    out
}

#[cfg(not(target_family = "wasm"))]
fn send(request: &Request) -> Result<Response, String> {
    const LIMIT: u64 = 1 << 30;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(request.timeout)
        .build()
        .into();
    let answer = match &request.body {
        None => {
            let mut call = agent.get(&request.url);
            for (name, value) in &request.headers {
                call = call.header(*name, value);
            }
            call.call()
        }
        Some(body) => {
            let mut call = agent.post(&request.url);
            for (name, value) in &request.headers {
                call = call.header(*name, value);
            }
            call.send(body.as_slice())
        }
    };
    let mut answer = answer.map_err(|e| e.to_string())?;
    let status = answer.status().as_u16();
    let body = answer
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    Ok(Response { status, body })
}

#[cfg(target_family = "wasm")]
fn send(request: &Request) -> Result<Response, String> {
    use js_sys::Uint8Array;
    use wasm_bindgen::JsCast;
    use web_sys::{XmlHttpRequest, XmlHttpRequestResponseType};

    let failed = |e: wasm_bindgen::JsValue| format!("{e:?}");
    // A browser answers a synchronous request with an ArrayBuffer only in a
    // worker.
    let xhr = XmlHttpRequest::new().map_err(failed)?;
    let method = if request.body.is_some() {
        "POST"
    } else {
        "GET"
    };
    xhr.open_with_async(method, &request.url, false)
        .map_err(failed)?;
    xhr.set_response_type(XmlHttpRequestResponseType::Arraybuffer);
    for (name, value) in &request.headers {
        xhr.set_request_header(name, value).map_err(failed)?;
    }
    match &request.body {
        Some(body) => xhr.send_with_opt_u8_array(Some(body)),
        None => xhr.send(),
    }
    .map_err(failed)?;
    let status = xhr.status().map_err(failed)?;
    if status == 0 {
        return Err("the browser blocked or lost the request".into());
    }
    let body = match xhr.response().map_err(failed)? {
        buffer if buffer.is_instance_of::<js_sys::ArrayBuffer>() => {
            Uint8Array::new(&buffer).to_vec()
        }
        _ => Vec::new(),
    };
    Ok(Response { status, body })
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn form_values_are_percent_encoded() {
        assert_eq!(
            encode(&[("grant_type", "urn:ietf:params:oauth"), ("a b", "x&y=z")]),
            "grant_type=urn%3Aietf%3Aparams%3Aoauth&a%20b=x%26y%3Dz"
        );
    }
}
