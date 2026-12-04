//! Where the viewer finds events: the event file in a folder, or those in its
//! subfolders.

use std::path::{Path, PathBuf};

use gpui::{BackgroundExecutor, SharedString};
use serde::Deserialize;

use crate::job;

#[derive(Clone)]
pub struct Event {
    pub file: PathBuf,
    /// The event file's title, or the folder's name when the file does not
    /// parse.
    pub title: SharedString,
    /// The origin as `2001-06-23 20:33`, UTC.
    pub origin: Option<SharedString>,
    /// The catalogue moment magnitude.
    pub magnitude: Option<f32>,
    /// Kilometres.
    pub depth: Option<f32>,
}

/// The fields of an event file the sidebar and the event header show.
#[derive(Deserialize)]
struct Header {
    title: String,
    origin: String,
    depth: f32,
    catalogue: Option<Catalogue>,
}

#[derive(Deserialize)]
struct Catalogue {
    /// N m.
    moment: f32,
}

/// The event file in `root`, then those in its folders by folder name. A
/// missing `root` holds none.
pub fn events(root: &Path) -> Vec<Event> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("event.toml").is_file())
        .collect();
    dirs.sort();
    if root.join("event.toml").is_file() {
        dirs.insert(0, root.to_path_buf());
    }
    dirs.iter().map(|d| event(d)).collect()
}

fn event(dir: &Path) -> Event {
    let name: SharedString = dir
        .canonicalize()
        .unwrap_or_else(|_| dir.to_path_buf())
        .file_name()
        .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into())
        .into();
    let file = dir.join("event.toml");
    let header = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| toml::from_str::<Header>(&text).ok());
    match header {
        Some(h) => Event {
            file,
            title: h.title.into(),
            origin: Some(
                h.origin
                    .replace('T', " ")
                    .chars()
                    .take(16)
                    .collect::<String>()
                    .into(),
            ),
            magnitude: h.catalogue.map(|c| moment_magnitude(c.moment)),
            depth: Some(h.depth),
        },
        None => Event {
            title: name,
            file,
            origin: None,
            magnitude: None,
            depth: None,
        },
    }
}

/// Hanks and Kanamori's moment magnitude of `moment` in N m.
fn moment_magnitude(moment: f32) -> f32 {
    (moment.log10() - 9.1) / 1.5
}

impl Event {
    /// The event's date and magnitude, as `2001-06-23 · Mw 8.4`.
    pub fn summary(&self) -> Option<SharedString> {
        let date = self.origin.as_ref()?.get(..10)?;
        Some(match self.magnitude {
            Some(m) => format!("{date} · Mw {m:.1}").into(),
            None => date.to_string().into(),
        })
    }

    /// The event file and the files it names, read on `pool`.
    pub async fn input(&self, pool: &BackgroundExecutor) -> Result<job::Input, String> {
        let file = self.file.clone();
        pool.spawn(async move { job::read(&file) }).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worked_events_carry_their_title_date_and_magnitude() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../events/arequipa-2001");
        let e = event(&dir);
        assert_eq!(e.title, "Arequipa 2001");
        assert_eq!(e.summary().as_deref(), Some("2001-06-23 · Mw 8.4"));
    }
}
