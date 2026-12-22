//! Structure files: the TOML form of the `fort.2` velocity structure.

use serde::Deserialize;

use crate::formats::structure::{Layer, Structure};

/// A layer is `[vp, vs, density, thickness]` in km/s, g/cm3 and km. The last
/// one is the half-space.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    pub title: String,
    pub tq_p: f32,
    pub tq_s: f32,
    pub source: Vec<[f32; 4]>,
    pub receiver: Vec<[f32; 4]>,
    pub bounce: Vec<[f32; 4]>,
    #[serde(default)]
    pub citations: Vec<String>,
}

pub fn citations(text: &str) -> Result<Vec<String>, String> {
    let model: Model = toml::from_str(text).map_err(|e| e.to_string())?;
    Ok(model.citations)
}

pub fn structure(text: &str) -> Result<Structure, String> {
    let model: Model = toml::from_str(text).map_err(|e| e.to_string())?;
    let layers = |rows: &[[f32; 4]], name: &str| -> Result<Vec<Layer>, String> {
        if rows.is_empty() {
            return Err(format!("{name} has no layers"));
        }
        Ok(rows
            .iter()
            .map(|&[vp, vs, density, thickness]| Layer {
                vp,
                vs,
                density,
                thickness,
            })
            .collect())
    };
    Ok(Structure {
        title: model.title,
        tq_p: model.tq_p,
        tq_s: model.tq_s,
        source: layers(&model.source, "source")?,
        receiver: layers(&model.receiver, "receiver")?,
        bounce: layers(&model.bounce, "bounce")?,
    })
}
