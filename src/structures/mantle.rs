//! ak135's mantle (Kennett, Engdahl and Buland 1995) to 958 km, with the
//! density, as TauP's `ak135.tvel` tabulates it (ObsPy ships the file in
//! `obspy/taup/data`).

use crate::formats::structure::Layer;

/// Depth in km, vp and vs in km/s, density in g/cm3. Values vary linearly
/// between rows; a repeated depth is a discontinuity, the first row its top
/// side.
const AK135: [[f32; 4]; 23] = [
    [35.0, 8.0400, 4.4800, 3.3198],
    [77.5, 8.0450, 4.4900, 3.3455],
    [120.0, 8.0500, 4.5000, 3.3713],
    [165.0, 8.1750, 4.5090, 3.3985],
    [210.0, 8.3000, 4.5180, 3.4258],
    [210.0, 8.3000, 4.5230, 3.4258],
    [260.0, 8.4825, 4.6090, 3.4561],
    [310.0, 8.6650, 4.6960, 3.4864],
    [360.0, 8.8475, 4.7830, 3.5167],
    [410.0, 9.0300, 4.8700, 3.5470],
    [410.0, 9.3600, 5.0800, 3.7557],
    [460.0, 9.5280, 5.1860, 3.8175],
    [510.0, 9.6960, 5.2920, 3.8793],
    [560.0, 9.8640, 5.3980, 3.9410],
    [610.0, 10.0320, 5.5040, 4.0028],
    [660.0, 10.2000, 5.6100, 4.0646],
    [660.0, 10.7900, 5.9600, 4.3714],
    [710.0, 10.9229, 6.0897, 4.4010],
    [760.0, 11.0558, 6.2095, 4.4305],
    [809.5, 11.1353, 6.2426, 4.4596],
    [859.0, 11.2221, 6.2798, 4.4885],
    [908.5, 11.3068, 6.3160, 4.5173],
    [958.0, 11.3896, 6.3512, 4.5459],
];

/// `layers`, whose last layer is the half-space, with ak135's mantle in
/// place of that half-space when `depth` lies below its top. One layer spans
/// each pair of rows above the source, at the values of its middle; the
/// source sits in the new half-space, which takes ak135's values at the
/// source. The propagator multiplies through every layer, so none reaches
/// below the source. False when the source is above the half-space's top.
pub fn deepen(layers: &mut Vec<Layer>, depth: f32) -> bool {
    let n = layers.len();
    let base: f32 = layers[..n - 1].iter().map(|l| l.thickness).sum();
    if depth <= base {
        return false;
    }
    layers.pop();
    let mut top = base;
    for row in AK135 {
        let bottom = row[0];
        if bottom <= top {
            continue;
        }
        if bottom > depth {
            break;
        }
        layers.push(layer(0.5 * (top + bottom), bottom - top));
        top = bottom;
    }
    layers.push(layer(depth, 0.0));
    true
}

/// ak135 at `depth`, taking the lower side of a discontinuity there. Above
/// 35 km, where ak135 has crust, it gives the uppermost mantle.
fn layer(depth: f32, thickness: f32) -> Layer {
    let below = AK135.iter().rposition(|r| r[0] <= depth).unwrap_or(0);
    let a = AK135[below];
    let b = AK135[(below + 1).min(AK135.len() - 1)];
    let f = if b[0] > a[0] {
        ((depth - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let at = |i: usize| a[i] + f * (b[i] - a[i]);
    Layer {
        vp: at(1),
        vs: at(2),
        density: at(3),
        thickness,
    }
}
