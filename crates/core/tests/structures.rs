//! The built-in structures. CRUST1.0 at the Atiquipa epicentre gives the
//! source of structures/crust1-atiquipa.toml, which was read off the published
//! files by hand; an offshore cell gives its water on top.

use bodywave_core::event;
use bodywave_core::structures::Model;

const ATIQUIPA: &str = include_str!("../../../structures/crust1-atiquipa.toml");

#[test]
fn crust1_matches_the_hand_made_atiquipa_file() {
    let built = event::structure(&Model::Crust1.toml(-15.7675, -74.7092, 30.0, None)).unwrap();
    let by_hand = event::structure(ATIQUIPA).unwrap();
    assert_eq!(built.title, by_hand.title);
    assert_eq!(built.source, by_hand.source);
    assert_eq!(built.receiver, by_hand.receiver);
    assert_eq!(built.bounce, by_hand.bounce);
}

#[test]
fn crust1_offshore_starts_with_water() {
    // The trench off Lima, 12-13S 78-79W.
    let s = event::structure(&Model::Crust1.toml(-12.5, -78.5, 30.0, None)).unwrap();
    let water = s.source[0];
    assert_eq!((water.vp, water.vs), (1.5, 0.0), "{:?}", s.source);
    assert!(water.thickness > 1.0, "{:?}", s.source);
    assert!(s.source[1].vs > 0.0, "{:?}", s.source);
}

#[test]
fn every_built_in_structure_parses() {
    for model in Model::ALL {
        for elevation in [None, Some(-0.5), Some(0.5)] {
            let s = event::structure(&model.toml(0.0, 0.0, 30.0, elevation)).unwrap();
            assert!(s.source.len() > 1, "{} {elevation:?}", model.name());
        }
    }
}

#[test]
fn a_deep_source_sits_in_ak135s_mantle() {
    // The M8.2 Fiji event of 2018, 600 km down. ak135 between its 560 and
    // 610 km rows gives vp 10.00, vs 5.48 and density 3.99 there.
    for model in Model::ALL {
        let s = event::structure(&model.toml(-18.11, -178.15, 600.0, None)).unwrap();
        let (half, above) = s.source.split_last().unwrap();
        let top: f32 = above.iter().map(|l| l.thickness).sum();
        assert!((550.0..=600.0).contains(&top), "{}: {top}", model.name());
        assert_eq!(
            (half.vp, half.vs, half.density),
            (10.0, 5.48, 3.99),
            "{}",
            model.name()
        );
    }
}
