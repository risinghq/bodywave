//! Where the viewer finds events: the event file in a folder, or those in its
//! subfolders.

use std::path::{Path, PathBuf};

use gpui::{BackgroundExecutor, SharedString};

use crate::job;

#[derive(Clone)]
pub struct Event {
    pub name: SharedString,
    pub file: PathBuf,
}

/// The event file in `root`, then those in its folders by folder name. A
/// missing `root` holds none.
pub fn events(root: &Path) -> Vec<Event> {
    let event = |dir: &Path| Event {
        name: dir
            .canonicalize()
            .unwrap_or_else(|_| dir.to_path_buf())
            .file_name()
            .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into())
            .into(),
        file: dir.join("event.toml"),
    };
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

impl Event {
    /// The event file and the files it names, read on `pool`.
    pub async fn input(&self, pool: &BackgroundExecutor) -> Result<job::Input, String> {
        let file = self.file.clone();
        pool.spawn(async move { job::read(&file) }).await
    }
}
