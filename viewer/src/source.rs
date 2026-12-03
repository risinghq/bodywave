//! Where the viewer finds events: a folder on disk, or, in the browser, the
//! `events/` folder of the site that serves it.

use gpui::{BackgroundExecutor, SharedString};

use crate::job;

#[derive(Clone)]
pub struct Event {
    pub name: SharedString,
    /// The event file on disk, or the event's folder URL in the browser.
    at: String,
}

/// The event file in `root`, or else those in its folders, by folder name.
#[cfg(not(target_family = "wasm"))]
pub fn events(root: &std::path::Path) -> Vec<Event> {
    use std::path::{Path, PathBuf};

    let event = |dir: &Path| Event {
        name: dir
            .canonicalize()
            .unwrap_or_else(|_| dir.to_path_buf())
            .file_name()
            .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into())
            .into(),
        at: dir.join("event.toml").to_string_lossy().into(),
    };
    if root.join("event.toml").is_file() {
        return vec![event(root)];
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("event.toml").is_file())
        .collect();
    dirs.sort();
    dirs.iter().map(|d| event(d)).collect()
}

#[cfg(not(target_family = "wasm"))]
impl Event {
    pub async fn input(&self, pool: &BackgroundExecutor) -> Result<job::Input, String> {
        let path = std::path::PathBuf::from(&self.at);
        pool.spawn(async move { job::read(&path) }).await
    }
}

/// The events the site lists in `events/index.txt`, one folder name a line.
#[cfg(target_family = "wasm")]
pub async fn events() -> Result<Vec<Event>, String> {
    let index = web::fetch("events/index.txt")
        .await?
        .ok_or("the site has no events/index.txt")?;
    let index = String::from_utf8(index).map_err(|e| e.to_string())?;
    Ok(index
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| Event {
            name: name.to_string().into(),
            at: format!("events/{name}/"),
        })
        .collect())
}

#[cfg(target_family = "wasm")]
impl Event {
    /// Fetches the event file and the files it names, then reads them on
    /// `pool`. A relative name resolves against the event's folder URL as
    /// it does against its folder on disk.
    pub async fn input(&self, pool: &BackgroundExecutor) -> Result<job::Input, String> {
        let url = |name: &str| format!("{}{name}", self.at);
        let event = web::fetch(&url("event.toml"))
            .await?
            .ok_or_else(|| format!("{} has no event.toml", self.name))?;
        let event = String::from_utf8(event).map_err(|e| e.to_string())?;
        let config = bodywave::event::Config::parse(&event)?;
        let mut files = std::collections::HashMap::new();
        for name in job::wanted(&config) {
            let bytes = web::fetch(&url(&name.to_string_lossy())).await?;
            files.insert(name, bytes);
        }
        pool.spawn(async move { job::load(&event, |name| Ok(files.get(name).cloned().flatten())) })
            .await
    }
}

#[cfg(target_family = "wasm")]
mod web {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    /// The body at `url`, relative to the page, or `None` on a 404.
    pub async fn fetch(url: &str) -> Result<Option<Vec<u8>>, String> {
        let window = web_sys::window().ok_or("no window")?;
        let response: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
            .await
            .and_then(|r| r.dyn_into())
            .map_err(|e| at(url, e))?;
        if response.status() == 404 {
            return Ok(None);
        }
        if !response.ok() {
            return Err(format!("{url}: HTTP {}", response.status()));
        }
        let buffer = response.array_buffer().map_err(|e| at(url, e))?;
        let buffer = JsFuture::from(buffer).await.map_err(|e| at(url, e))?;
        Ok(Some(js_sys::Uint8Array::new(&buffer).to_vec()))
    }

    fn at(url: &str, e: JsValue) -> String {
        format!("{url}: {e:?}")
    }
}
