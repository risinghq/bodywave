//! GMRT (Ryan et al. 2009), the Global Multi-Resolution Topography synthesis:
//! its point service gives the elevation of the land or the seafloor at an
//! epicentre, which CRUST1.0's 1-degree cells only average.

pub const CITATION: &str = "Ryan, W. B. F., Carbotte, S. M., Coplan, J. O., O'Hara, S., Melkonian, A., Arko, R., Weissel, R. A., Ferrini, V., Goodwillie, A., Nitsche, F., Bonczkowski, J. and Zemsky, R. (2009). Global Multi-Resolution Topography synthesis. Geochem. Geophys. Geosyst., 10, Q03014. doi:10.1029/2008GC002332.";

/// The point service's URL for `latitude` and `longitude`, in degrees.
pub fn url(latitude: f32, longitude: f32) -> String {
    format!(
        "https://www.gmrt.org/services/PointServer?latitude={latitude}&longitude={longitude}&format=text"
    )
}

/// The elevation in km above sea level from the point service's answer, which
/// is whole metres.
pub fn elevation(text: &str) -> Result<f32, String> {
    let metres: f32 = text
        .trim()
        .parse()
        .map_err(|_| format!("GMRT answered {:?}, not an elevation", text.trim()))?;
    Ok(metres / 1000.0)
}
