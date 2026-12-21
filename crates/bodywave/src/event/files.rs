//! The files an event's run reads and writes, beside its event file.

use std::path::{Path, PathBuf};

/// The paths of an event's files.
pub struct Files {
    pub stations: PathBuf,
    pub waveforms: PathBuf,
    pub fort1: PathBuf,
    pub fort3: PathBuf,
    pub fort4: PathBuf,
    pub fort16: PathBuf,
    pub fort24: PathBuf,
    pub fort37: PathBuf,
    pub json: PathBuf,
    pub quakeml: PathBuf,
    pub solution: PathBuf,
    pub fits: PathBuf,
    pub slip: PathBuf,
    pub slip_fits: PathBuf,
    pub fits_json: PathBuf,
    pub slip_json: PathBuf,
    pub slip_fits_json: PathBuf,
}

impl Files {
    /// The same files, with the Green's functions, the inversion and the
    /// figures moved into `dir`. The records and `fort.1` stay.
    pub fn under(&self, dir: &Path) -> Self {
        let name = |p: &Path| dir.join(p.file_name().expect("a file path"));
        Self {
            stations: self.stations.clone(),
            waveforms: self.waveforms.clone(),
            fort1: self.fort1.clone(),
            fort3: name(&self.fort3),
            fort4: name(&self.fort4),
            fort16: name(&self.fort16),
            fort24: name(&self.fort24),
            fort37: name(&self.fort37),
            json: name(&self.json),
            quakeml: name(&self.quakeml),
            solution: name(&self.solution),
            fits: name(&self.fits),
            slip: name(&self.slip),
            slip_fits: name(&self.slip_fits),
            fits_json: name(&self.fits_json),
            slip_json: name(&self.slip_json),
            slip_fits_json: name(&self.slip_fits_json),
        }
    }

    /// The files beside the event file at `path`.
    pub fn beside(path: &Path) -> Self {
        let dir = path.parent().unwrap_or(Path::new("."));
        Self {
            stations: dir.join("stations.xml"),
            waveforms: dir.join("waveforms.mseed"),
            fort1: dir.join("fort.1"),
            fort3: dir.join("fort.3"),
            fort4: dir.join("fort.4"),
            fort16: dir.join("fort.16"),
            fort24: dir.join("fort.24"),
            fort37: dir.join("fort.37"),
            json: dir.join("solution.json"),
            quakeml: dir.join("solution.xml"),
            solution: dir.join("solution.svg"),
            fits: dir.join("waveforms.svg"),
            slip: dir.join("slip.svg"),
            slip_fits: dir.join("slip-waveforms.svg"),
            fits_json: dir.join("waveforms.json"),
            slip_json: dir.join("slip.json"),
            slip_fits_json: dir.join("slip-waveforms.json"),
        }
    }
}
