//! The event file `bodywave new` writes, from a real USGS detail answer for
//! the 2018-01-14 Atiquipa event and a real IGP report list. The worked event
//! in events/yauca-2018 was set up by hand from the same USGS solution. The
//! `bodywave search` listing, from a real USGS search answer.

use bodywave::catalogue::{self, igp, usgs};
use bodywave::event::Config;
use bodywave::formats::inversion::Grid;
use libmseed::NsTime;

const USGS: &str = include_str!("fixtures/catalogue/usgs-us2000cjfy.json");
const PISCO: &str = include_str!("fixtures/catalogue/usgs-usp000fjta.json");
const RIDGECREST: &str = include_str!("fixtures/catalogue/usgs-ci38457511.json");
const HAIDA_GWAII: &str = include_str!("fixtures/catalogue/usgs-usp000juhz.json");
const IGP: &str = include_str!("fixtures/catalogue/igp-2026.json");
/// The M7 events with a moment tensor within 6 degrees of -12, -75 from
/// 2019 to 2024, at most three.
const SEARCH: &str = include_str!("fixtures/catalogue/usgs-search-peru.json");

#[test]
fn usgs_event_gives_the_worked_event_file() {
    let event = usgs::event(USGS).unwrap();
    let config = Config::parse(&catalogue::event_file(&event, None, -0.51)).unwrap();

    assert_eq!(
        config.origin,
        NsTime::parse("2018-01-14T09:18:45.54").unwrap()
    );
    assert_eq!((config.latitude, config.longitude), (-15.7675, -74.7092));
    assert_eq!(config.elevation, Some(-0.51));
    assert_eq!(config.p.duration, 120.0);
    assert_eq!(config.green.nt, 256);
    assert!(config.slip.is_none());

    let c = config.catalogue.unwrap();
    assert_eq!(
        (c.source.as_str(), c.moment, c.depth),
        ("USGS Mww", 5.9e19, 40.5)
    );

    let inversion = config.inversion.unwrap();
    assert_eq!(
        (inversion.length, &inversion.spans[..]),
        (60.0, &[20.0, 20.0][..])
    );
    let Grid::Line {
        azimuth,
        count,
        reference,
        ..
    } = inversion.grid
    else {
        panic!("{:?}", inversion.grid);
    };
    assert_eq!((azimuth, count, reference), (314.0, 5, 3));
}

#[test]
fn usgs_event_of_a_large_shallow_rupture_asks_for_slip() {
    // Pisco 2007, Mww 8.2 at 39 km: the worked event in events/pisco-2007
    // inverts 25 km cells on the same plane.
    let mut event = usgs::event(PISCO).unwrap();
    let config = Config::parse(&catalogue::event_file(&event, None, -0.51)).unwrap();

    let slip = config.slip.unwrap();
    assert_eq!(
        (slip.strike, slip.dip, slip.rake, slip.start, slip.length),
        (324.0, 14.0, 63.0, -5.0, 170.0)
    );
    let axes = [&slip.strike_axis, &slip.dip_axis].map(|a| (a.count, a.reference, a.spacing));
    assert_eq!(axes, [(13, 7, 25.0), (5, 3, 25.0)]);
    assert_eq!((config.p.duration, config.green.nt), (230.0, 512));
    let sh = config.sh.unwrap();
    assert_eq!((sh.weight, sh.distances), (0.15, [30.0, 80.0]));

    event.hypocentre.depth = 100.0;
    let deep = Config::parse(&catalogue::event_file(&event, None, -0.51)).unwrap();
    assert!(deep.slip.is_none());
    assert!(deep.sh.is_none());
    assert_eq!(deep.p.duration, 200.0);
}

#[test]
fn usgs_event_passes_over_a_tensor_without_nodal_planes() {
    // Ridgecrest 2019: CI's TMTS outweighs the USGS Mww and has no planes.
    let event = usgs::event(RIDGECREST).unwrap();
    let config = Config::parse(&catalogue::event_file(&event, None, -0.51)).unwrap();
    let c = config.catalogue.unwrap();
    assert_eq!(
        (c.source.as_str(), c.moment, c.depth),
        ("USGS Mww", 5.01e19, 11.5)
    );
}

#[test]
fn usgs_event_takes_the_tensor_type_from_the_beach_ball() {
    // Haida Gwaii 2012: no tensor has a derived-magnitude-type.
    let event = usgs::event(HAIDA_GWAII).unwrap();
    let config = Config::parse(&catalogue::event_file(&event, None, -0.51)).unwrap();
    let c = config.catalogue.unwrap();
    assert_eq!(
        (c.source.as_str(), c.moment, c.depth),
        ("USGS Mww", 5.7e20, 11.0)
    );
}

#[test]
fn igp_report_gives_its_hypocentre() {
    for name in ["2026-0830", "20261124_223629"] {
        let report = igp::Report::parse(name).unwrap();
        let h = igp::hypocentre(IGP, &report).unwrap();
        assert_eq!(h.origin, NsTime::parse("2026-11-24T22:36:29").unwrap());
        assert_eq!(
            (h.latitude, h.longitude, h.depth, h.magnitude),
            (-15.3, -75.89, 17.0, 4.7)
        );
    }
    let missing = igp::Report::parse("2026-0831").unwrap();
    assert!(igp::hypocentre(IGP, &missing).is_err());
    assert!(igp::Report::parse("igp-830").is_err());
}

#[test]
fn usgs_search_lists_events_newest_first_with_their_fault_models() {
    let events = usgs::listing(SEARCH).unwrap();

    let rows: Vec<_> = events
        .iter()
        .map(|e| (e.id.as_str(), e.hypocentre.depth, e.finite_fault))
        .collect();
    assert_eq!(
        rows,
        [
            ("us6000n8tq", 24.0, true),
            ("us7000hcmn", 236.0, false),
            ("us1000j96d", 267.0, true),
        ]
    );
    let table = catalogue::table(&events);
    let first = table.lines().nth(1).unwrap();
    assert_eq!(
        first,
        "us6000n8tq  2024-06-28 05:36:36  7.2 mww     24 km  yes          10 km WSW of Atiquipa, Peru"
    );
}
