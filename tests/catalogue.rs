//! The event file `bodywave new` writes, from a real USGS detail answer for
//! the 2018-01-14 Atiquipa event and a real IGP report list. The worked event
//! in events/yauca-2018 was set up by hand from the same USGS solution.

use bodywave::catalogue::{self, igp, usgs};
use bodywave::event::{self, Config};
use bodywave::formats::inversion::Grid;
use libmseed::NsTime;

const USGS: &str = include_str!("fixtures/catalogue/usgs-us2000cjfy.json");
const IGP: &str = include_str!("fixtures/catalogue/igp-2026.json");

#[test]
fn usgs_event_gives_the_worked_event_file() {
    let event = usgs::event(USGS).unwrap();
    let config = Config::parse(&catalogue::event_file(&event, None)).unwrap();

    assert_eq!(
        config.origin,
        NsTime::parse("2018-01-14T09:18:45.54").unwrap()
    );
    assert_eq!((config.latitude, config.longitude), (-15.7675, -74.7092));
    assert_eq!(config.p.duration, 120.0);
    assert_eq!(config.green.nt, 256);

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

    event::structure(catalogue::STRUCTURE).unwrap();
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
