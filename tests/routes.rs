//! Routes on the bundled network. The distances are compared with figures
//! from outside this library, inside a stated tolerance: the network is a
//! coarse picture of the shipping lanes, not a distance table.
use seafarer_route::*;

fn net() -> Network {
    Network::bundled()
}
fn nm(from: (f64, f64), to: (f64, f64), o: &Options) -> Route {
    net().route(Position::new(from.0, from.1), Position::new(to.0, to.1), o).expect("route")
}
fn within(got: f64, reference: f64, percent: f64) {
    assert!((got - reference).abs() <= reference * percent / 100.0, "{got:.0} nm is not within {percent} % of {reference:.0} nm");
}

const SINGAPORE: (f64, f64) = (1.26, 103.82);
const ROTTERDAM: (f64, f64) = (51.98, 4.05);
const NEW_YORK: (f64, f64) = (40.50, -73.90);
const SAN_FRANCISCO: (f64, f64) = (37.80, -122.55);
const SANTOS: (f64, f64) = (-24.05, -46.30);
const LAGOS: (f64, f64) = (6.39, 3.39);

#[test]
fn network_loads_with_its_passes() {
    let n = net();
    assert!(n.len() > 10_000, "{}", n.len());
    for p in ["suez", "panama", "malacca", "gibraltar", "dover", "kiel", "magellan", "babelmandeb"] {
        assert!(n.passes().contains(&p), "{p}");
    }
}

#[test]
fn singapore_rotterdam_via_suez_and_via_the_cape() {
    // Published distance tables give about 8,300 nm via Suez and about 11,750 nm via the Cape of Good Hope.
    let suez = nm(SINGAPORE, ROTTERDAM, &Options::default());
    within(suez.distance_nm, 8300.0, 3.0);
    assert_eq!(suez.passes, ["malacca", "babelmandeb", "suez", "gibraltar", "dover"]);
    let cape = nm(SINGAPORE, ROTTERDAM, &Options::avoiding(["suez"]));
    within(cape.distance_nm, 11750.0, 3.0);
    assert!(!cape.passes.iter().any(|p| p == "suez" || p == "babelmandeb"));
}

#[test]
fn new_york_san_francisco_via_panama_and_round_south_america() {
    let panama = nm(NEW_YORK, SAN_FRANCISCO, &Options::default());
    within(panama.distance_nm, 5260.0, 3.0); // about 5,260 nm in published tables
    assert_eq!(panama.passes, ["panama"]);
    let south = nm(NEW_YORK, SAN_FRANCISCO, &Options::avoiding(["panama"]));
    within(south.distance_nm, 13100.0, 4.0);
    assert_eq!(south.passes, ["magellan"]);
}

#[test]
fn ocean_crossing_follows_the_lanes_so_it_is_longer_than_a_ship_would_steam() {
    // A real ECDIS passage plan Santos to Lagos measured 3,594 nm. The lanes
    // of the network make it about 6 % longer. This test pins that known
    // weakness so that an improvement shows up as a change here.
    let r = nm(SANTOS, LAGOS, &Options::default());
    assert!(r.distance_nm > 3594.0 && r.distance_nm < 3594.0 * 1.08, "{:.0}", r.distance_nm);
    // never shorter than the great circle
    assert!(r.distance_nm >= distance_nm(Position::new(SANTOS.0, SANTOS.1), Position::new(LAGOS.0, LAGOS.1)));
}

#[test]
fn the_same_route_both_ways_and_start_equals_end() {
    let a = nm(SINGAPORE, ROTTERDAM, &Options::default());
    let b = nm(ROTTERDAM, SINGAPORE, &Options::default());
    assert!((a.distance_nm - b.distance_nm).abs() < 0.5);
    let z = nm(SINGAPORE, SINGAPORE, &Options::default());
    assert!(z.distance_nm < 10.0);
}

#[test]
fn route_starts_and_ends_at_the_positions_given() {
    let r = nm(SINGAPORE, ROTTERDAM, &Options::default());
    assert_eq!(r.points.first().unwrap(), &Position::new(SINGAPORE.0, SINGAPORE.1));
    assert_eq!(r.points.last().unwrap(), &Position::new(ROTTERDAM.0, ROTTERDAM.1));
    assert!((path_length_nm(&r.points) - r.distance_nm).abs() < 1e-6);
    assert!(r.start_join_nm < 20.0 && r.end_join_nm < 20.0);
}

#[test]
fn waypoints_are_fewer_and_stay_within_the_tolerance() {
    let r = nm(SINGAPORE, ROTTERDAM, &Options::default());
    let w = r.waypoints(5.0);
    assert!(w.len() < r.points.len() / 2, "{} of {}", w.len(), r.points.len());
    assert_eq!(w.first(), r.points.first());
    assert_eq!(w.last(), r.points.last());
    let shorter = r.distance_nm - path_length_nm(&w);
    assert!((0.0..60.0).contains(&shorter), "thinning changed the distance by {shorter:.1} nm");
    assert_eq!(r.waypoints(0.0).len(), r.points.len());
}

#[test]
fn the_arctic_passages_are_avoided_unless_asked_for() {
    let yokohama = (35.40, 139.70);
    let normal = nm(yokohama, ROTTERDAM, &Options::default());
    assert!(!normal.passes.iter().any(|p| p == "northeast" || p == "northwest"));
    let arctic = nm(yokohama, ROTTERDAM, &Options::anything_goes());
    assert!(arctic.distance_nm < normal.distance_nm);
    assert!(arctic.passes.iter().any(|p| p == "northeast"));
}

#[test]
fn positions_with_no_sea_lane_are_refused() {
    let n = net();
    let sahara = n.route(Position::new(23.0, 10.0), Position::new(1.26, 103.82), &Options::default());
    assert!(matches!(sahara, Err(RouteError::TooFarFromLanes { nearest_nm, .. }) if nearest_nm > 300.0));
    assert_eq!(n.route(Position::new(95.0, 0.0), Position::new(0.0, 0.0), &Options::default()), Err(RouteError::BadPosition));
    assert_eq!(n.route(Position::new(f64::NAN, 0.0), Position::new(0.0, 0.0), &Options::default()), Err(RouteError::BadPosition));
}

#[test]
fn unknown_pass_names_are_refused_and_names_ignore_case() {
    let n = net();
    let (a, b) = (Position::new(SINGAPORE.0, SINGAPORE.1), Position::new(ROTTERDAM.0, ROTTERDAM.1));
    assert_eq!(n.route(a, b, &Options::avoiding(["atlantis"])), Err(RouteError::UnknownPass("atlantis".into())));
    assert!(n.route(a, b, &Options::avoiding(["SUEZ"])).unwrap().distance_nm > 11_000.0);
}

#[test]
fn damaged_network_files_are_refused() {
    assert!(matches!(Network::from_bytes(b"nope"), Err(RouteError::BadNetwork(_))));
    assert!(matches!(Network::from_bytes(b"SRN1"), Err(RouteError::BadNetwork(_))));
    let good = include_bytes!("../data/marnet20.srn");
    assert!(matches!(Network::from_bytes(&good[..good.len() - 3]), Err(RouteError::BadNetwork(_))));
}

#[test]
fn great_circle_distance_checks() {
    // one degree of latitude is 60 nm on this sphere (60.04)
    let d = distance_nm(Position::new(0.0, 0.0), Position::new(1.0, 0.0));
    assert!((d - 60.04).abs() < 0.01, "{d}");
    // across the 180th meridian
    let d = distance_nm(Position::new(0.0, 179.5), Position::new(0.0, -179.5));
    assert!((d - 60.04).abs() < 0.01, "{d}");
}
