//! Replaces the file the viewer runs from with the latest release's: the
//! executable on Windows, the AppImage on Linux, the app bundle on macOS.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use bodywave::net;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/risinghq/bodywave/releases/latest";

/// A newer version, in place of the old one.
pub struct Installed {
    pub version: String,
    /// What the viewer runs from: the executable, AppImage or bundle.
    path: PathBuf,
}

impl Installed {
    /// Starts the new version with the arguments this one got.
    pub fn relaunch(&self) -> io::Result<()> {
        let args = std::env::args_os().skip(1);
        if cfg!(target_os = "macos") {
            Command::new("open")
                .arg("-n")
                .arg(&self.path)
                .arg("--args")
                .args(args)
                .spawn()?;
        } else {
            Command::new(&self.path).args(args).spawn()?;
        }
        Ok(())
    }
}

/// A newer release than this viewer, not yet downloaded.
pub struct Available {
    pub version: String,
    url: String,
    digest: Option<String>,
    path: PathBuf,
}

/// The latest release when it is newer than this viewer. A viewer that does
/// not run from a release build returns `None` without asking.
pub fn check() -> Result<Option<Available>, String> {
    let (Some(path), Some(name)) = (running(), asset()) else {
        return Ok(None);
    };
    clean(&path);
    let json = net::get(LATEST)?.ok_or("GitHub sent no release")?;
    let release: Release = serde_json::from_slice(&json).map_err(|e| format!("{LATEST}: {e}"))?;
    let Some((version, asset)) = pick(&release, env!("CARGO_PKG_VERSION"), name) else {
        return Ok(None);
    };
    Ok(Some(Available {
        version: version.to_string(),
        url: asset.browser_download_url.clone(),
        digest: asset.digest.clone(),
        path,
    }))
}

impl Available {
    /// Downloads the release, checks its digest and puts it in place of
    /// this viewer.
    pub fn install(self) -> Result<Installed, String> {
        let url = &self.url;
        let bytes = net::get(url)?.ok_or_else(|| format!("{url}: no content"))?;
        verify(&bytes, self.digest.as_deref()).map_err(|e| format!("{url}: {e}"))?;
        let path = self.path;
        replace(&path, &bytes).map_err(|e| format!("replace {}: {e}", path.display()))?;
        Ok(Installed {
            version: self.version,
            path,
        })
    }
}

/// The page that describes release `version`.
pub fn notes(version: &str) -> String {
    format!("https://github.com/risinghq/bodywave/releases/tag/v{version}")
}

/// The file that records the version that last ran.
pub fn marker() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join("bodywave").join("viewer-version"))
}

/// Whether this viewer is newer than the one that last ran, as `marker`
/// records it. Records this version either way. A missing marker means a
/// first run, which is no update.
pub fn updated(marker: &Path) -> bool {
    let current = env!("CARGO_PKG_VERSION");
    let last = fs::read_to_string(marker).ok();
    if last.as_deref().map(str::trim) != Some(current) {
        if let Some(parent) = marker.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(marker, current);
    }
    newer(last.as_deref(), current)
}

/// Whether `current` is newer than `last`.
fn newer(last: Option<&str>, current: &str) -> bool {
    match (
        last.map(|l| Version::parse(l.trim())),
        Version::parse(current),
    ) {
        (Some(Ok(last)), Ok(current)) => current > last,
        _ => false,
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// `sha256:HEX`.
    digest: Option<String>,
}

/// The file this viewer runs from, when it is a release build.
fn running() -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        return None;
    }
    if cfg!(target_os = "linux") {
        // The AppImage runtime names the image it mounted.
        std::env::var_os("APPIMAGE").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        let exe = std::env::current_exe().ok()?;
        exe.ancestors()
            .find(|p| p.extension().is_some_and(|e| e == "app"))
            .map(Path::to_path_buf)
    } else {
        std::env::current_exe().ok()
    }
}

/// The release asset that holds this platform's viewer. The release
/// workflow gives the same names.
fn asset() -> Option<&'static str> {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    Some(match (os, arch) {
        ("windows", "x86_64") => "bodywave-viewer-windows-x86_64.exe",
        ("linux", "x86_64") => "bodywave-viewer-linux-x86_64.AppImage",
        ("linux", "aarch64") => "bodywave-viewer-linux-arm64.AppImage",
        ("macos", "aarch64") => "bodywave-viewer-macos-arm64.app.tar.gz",
        ("macos", "x86_64") => "bodywave-viewer-macos-x86_64.app.tar.gz",
        _ => return None,
    })
}

/// The release's version and its asset `name`, when the release is newer
/// than `current`.
fn pick<'a>(release: &'a Release, current: &str, name: &str) -> Option<(Version, &'a Asset)> {
    let latest = Version::parse(release.tag_name.trim_start_matches('v')).ok()?;
    if latest <= Version::parse(current).ok()? {
        return None;
    }
    let asset = release.assets.iter().find(|a| a.name == name)?;
    Some((latest, asset))
}

/// sha2 0.11 digests no longer implement `LowerHex`.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn verify(bytes: &[u8], digest: Option<&str>) -> Result<(), String> {
    let want = digest
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("the release gives no SHA-256 for it")?;
    let got = sha256_hex(bytes);
    if got != want {
        return Err(format!("SHA-256 {got}, expected {want}"));
    }
    Ok(())
}

/// `path` with `.suffix` after its name, in the same folder, so a rename
/// between them never crosses a file system.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{suffix}"));
    path.with_file_name(name)
}

/// Removes what the last update left: the old version, which a running
/// process held, and a new one that never moved in.
fn clean(path: &Path) {
    for leftover in [beside(path, "old"), beside(path, "new")] {
        let _ = fs::remove_dir_all(&leftover).or_else(|_| fs::remove_file(&leftover));
    }
}

/// Puts `bytes` where `path` is: a file is the new file, and a bundle (a
/// folder) is a gzipped tar that holds the new bundle. The old version moves
/// aside instead of being overwritten, because Windows renames a running
/// executable but refuses to write it.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = beside(path, "new");
    let staged = if path.is_dir() {
        fs::create_dir_all(&new)?;
        tar::Archive::new(flate2::read::GzDecoder::new(bytes)).unpack(&new)?;
        bundle(&new)?
    } else {
        fs::write(&new, bytes)?;
        fs::set_permissions(&new, fs::metadata(path)?.permissions())?;
        new.clone()
    };
    let old = beside(path, "old");
    fs::rename(path, &old)?;
    if let Err(e) = fs::rename(&staged, path) {
        fs::rename(&old, path)?;
        return Err(e);
    }
    if staged != new {
        fs::remove_dir_all(&new)?;
    }
    Ok(())
}

/// The one `.app` folder an unpacked archive holds.
fn bundle(dir: &Path) -> io::Result<PathBuf> {
    fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or_else(|| io::Error::other("the archive holds no .app"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            assets: vec![Asset {
                name: "bodywave-viewer-linux-x86_64.AppImage".into(),
                browser_download_url: "https://example.org/a".into(),
                digest: None,
            }],
        }
    }

    #[test]
    fn only_a_newer_release_with_this_platforms_asset_is_picked() {
        let name = "bodywave-viewer-linux-x86_64.AppImage";
        let cases = [
            ("newer", "v0.0.5", name, Some("0.0.5")),
            ("same", "v0.0.4", name, None),
            ("older", "v0.0.3", name, None),
            (
                "no asset",
                "v0.1.0",
                "bodywave-viewer-windows-x86_64.exe",
                None,
            ),
            ("bad tag", "latest", name, None),
        ];
        for (case, tag, name, want) in cases {
            let r = release(tag);
            let got = pick(&r, "0.0.4", name).map(|(v, _)| v.to_string());
            assert_eq!(got.as_deref(), want, "{case}");
        }
    }

    #[test]
    fn a_run_after_a_newer_version_moved_in_is_an_update() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("bodywave/viewer-version");
        let current = env!("CARGO_PKG_VERSION");
        assert!(!updated(&marker), "first run");
        assert_eq!(fs::read_to_string(&marker).unwrap(), current);
        assert!(!updated(&marker), "same version");
        fs::write(&marker, "0.0.1").unwrap();
        assert!(updated(&marker), "after an update");
        assert!(!updated(&marker), "the run after");
        fs::write(&marker, "99.0.0").unwrap();
        assert!(!updated(&marker), "after a downgrade");
    }

    #[test]
    fn a_download_must_match_the_release_digest() {
        let digest = format!("sha256:{}", sha256_hex(b"viewer"));
        assert!(verify(b"viewer", Some(&digest)).is_ok());
        assert!(verify(b"viewer, cut short", Some(&digest)).is_err());
        assert!(verify(b"viewer", None).is_err());
    }

    #[test]
    fn a_file_is_replaced_and_the_old_one_cleaned_next_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bodywave-viewer.AppImage");
        fs::write(&path, "0.0.4").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        replace(&path, b"0.0.5").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "0.0.5");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        assert!(beside(&path, "old").exists());
        clean(&path);
        assert!(!beside(&path, "old").exists());
        assert!(path.exists());
    }

    #[test]
    fn a_bundle_is_replaced_by_the_one_its_archive_holds() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bodywave.app");
        fs::create_dir_all(path.join("Contents")).unwrap();
        fs::write(path.join("Contents/version"), "0.0.4").unwrap();

        let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        let mut header = tar::Header::new_gnu();
        header.set_size(5);
        header.set_mode(0o644);
        archive
            .append_data(&mut header, "bodywave.app/Contents/version", &b"0.0.5"[..])
            .unwrap();
        let bytes = archive.into_inner().unwrap().finish().unwrap();

        replace(&path, &bytes).unwrap();
        let version = fs::read_to_string(path.join("Contents/version")).unwrap();
        assert_eq!(version, "0.0.5");
        assert!(!beside(&path, "new").exists());
        clean(&path);
        assert!(!beside(&path, "old").exists());
    }
}
