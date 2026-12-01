//! Straightening of open-sea legs against the coast file, and the port list.
use seafarer_route::*;

fn pos(p: (f64, f64)) -> Position {
    Position::new(p.0, p.1)
}

#[test]
fn coast_knows_land_from_open_sea() {
    let c = Coast::bundled();
    // mid South Atlantic: no coast within 100 nm
    assert_eq!(c.nearest_nm(pos((-15.0, -20.0)), 100.0), None);
    // off Cape Town, off Singapore, off Dover: coast close by
    for near in [(-33.92, 18.38), (1.22, 103.85), (51.10, 1.35)] {
        let d = c.nearest_nm(pos(near), 15.0).unwrap_or_else(|| panic!("no coast near {near:?}"));
        assert!(d < 15.0);
    }
}

#[test]
fn a_leg_across_land_is_not_clear_and_a_leg_in_open_sea_is() {
    let c = Coast::bundled();
    // Gulf of Guinea to the Red Sea, straight across Africa
    assert!(!c.clear(pos((3.0, 5.0)), pos((18.0, 40.0)), 10.0));
    // Atlantic side of Panama to the Pacific side, across the isthmus
    assert!(!c.clear(pos((10.5, -79.5)), pos((7.0, -79.5)), 10.0));
    // mid Atlantic, well clear of everything
    assert!(c.clear(pos((-20.0, -25.0)), pos((-5.0, -15.0)), 10.0));
    // a leg that passes some miles off a coast: clear at a smaller margin, not clear at a larger one
    let (a, b) = (pos((-35.10, 17.0)), pos((-35.10, 19.5))); // south of the Cape of Good Hope
    // closest approach measured every 0.3 nm along the leg
    let off = (0..=400).filter_map(|k| c.nearest_nm(along(a, b, k as f64 / 400.0), 80.0)).fold(f64::INFINITY, f64::min);
    assert!(off.is_finite() && off > 6.0, "closest approach {off}");
    assert!(c.clear(a, b, off - 4.0), "closest approach {off:.1} nm must be clear at a margin of {:.1}", off - 4.0);
    assert!(!c.clear(a, b, off + 3.0));
}

#[test]
fn straightening_an_ocean_crossing_comes_close_to_a_real_passage_plan() {
    // A real ECDIS passage plan Santos to Lagos measured 3,594 nm.
    let net = Network::bundled();
    let lanes = net.route(pos((-23.95, -46.30)), pos((6.39, 3.39)), &Options::default()).unwrap();
    let straight = lanes.straightened(&Coast::bundled(), 10.0);
    assert!(lanes.distance_nm > 3594.0 * 1.04, "lanes {:.0}", lanes.distance_nm);
    assert!((straight.distance_nm - 3594.0).abs() < 3594.0 * 0.02, "straightened {:.0} nm, plan 3,594 nm", straight.distance_nm);
    assert!(straight.points.len() < lanes.points.len());
    assert_eq!(straight.points.first(), lanes.points.first());
    assert_eq!(straight.points.last(), lanes.points.last());
    // never shorter than the great circle between the two ends
    assert!(straight.distance_nm >= distance_nm(lanes.points[0], *lanes.points.last().unwrap()));
}

#[test]
fn straightening_never_makes_a_route_longer_and_keeps_every_leg_off_the_coast() {
    let (net, coast) = (Network::bundled(), Coast::bundled());
    for (a, b) in [((1.26, 103.82), (51.98, 4.05)), ((40.50, -73.90), (37.80, -122.55)), ((35.40, 139.70), (33.70, -118.30)), ((14.55, 120.90), (1.26, 103.82))] {
        let lanes = net.route(pos(a), pos(b), &Options::default()).unwrap();
        let s = lanes.straightened(&coast, 10.0);
        assert!(s.distance_nm <= lanes.distance_nm + 1e-6, "{a:?} to {b:?}");
        assert_eq!(s.passes, lanes.passes, "the canals and straits used are the same");
        // every point of the result is a point of the lane route, in the same order
        let mut it = lanes.points.iter();
        assert!(s.points.iter().all(|p| it.any(|q| q == p)));
        // a leg that replaced lane points keeps the margin
        for w in s.points.windows(2) {
            let adjacent = lanes.points.windows(2).any(|l| l[0] == w[0] && l[1] == w[1]);
            assert!(adjacent || coast.clear(w[0], w[1], 10.0), "leg {:?} to {:?} is too close to the coast", w[0], w[1]);
        }
    }
}

#[test]
fn a_canal_route_still_goes_through_the_canal() {
    let (net, coast) = (Network::bundled(), Coast::bundled());
    let r = net.route(pos((1.26, 103.82)), pos((51.98, 4.05)), &Options::default()).unwrap().straightened(&coast, 10.0);
    // some point of the route lies inside the Suez Canal area
    assert!(r.points.iter().any(|p| (29.9..31.3).contains(&p.lat) && (32.2..32.7).contains(&p.lon)), "no point in the Suez Canal");
    assert!((r.distance_nm - 8300.0).abs() < 8300.0 * 0.03, "{:.0}", r.distance_nm);
}

#[test]
fn point_along_a_great_circle() {
    let (a, b) = (pos((0.0, 0.0)), pos((0.0, 90.0)));
    let m = along(a, b, 0.5);
    assert!(m.lat.abs() < 1e-9 && (m.lon - 45.0).abs() < 1e-9);
    assert_eq!(along(a, a, 0.3), a);
    let (c, d) = (pos((10.0, 170.0)), pos((10.0, -170.0)));
    let mid = along(c, d, 0.5);
    assert!((mid.lon.abs() - 180.0).abs() < 1e-6 && mid.lat > 10.0, "{mid:?}");
}

#[test]
fn ports_are_found_by_name_code_and_country() {
    let p = Ports::bundled();
    assert!(p.len() > 3500);
    let rtm = p.find("NLRTM");
    assert_eq!(rtm[0].name, "Rotterdam");
    assert!((rtm[0].position.lat - 51.9).abs() < 0.1 && (rtm[0].position.lon - 4.48).abs() < 0.1);
    assert_eq!(p.find("nl rtm")[0].name, "Rotterdam");
    assert_eq!(p.find("santos")[0].country, "Brazil");
    let lagos = p.find("lagos");
    assert!(lagos.len() >= 3, "several ports are called Lagos");
    assert_eq!(p.find("Lagos Nigeria").len(), 1);
    assert_eq!(p.find("lagos, nigeria")[0].locode, "NGLOS");
    assert!(p.find("singapore").iter().any(|x| x.name.starts_with("Keppel")), "found through the country");
    assert!(p.find("yoko")[0].name.starts_with("Yoko"));
    assert!(p.find("zzzz no such port").is_empty());
    assert!(p.find("   ").is_empty());
}

#[test]
fn every_port_has_a_real_position_and_most_can_be_routed_from() {
    let (p, net) = (Ports::bundled(), Network::bundled());
    let rotterdam = pos((51.90, 4.48));
    let (mut ok, mut far, mut cut_off) = (0, 0, 0);
    for port in p.find("a").into_iter().chain(p.find("e")).take(400) {
        assert!(port.position.lat.abs() <= 90.0 && port.position.lon.abs() <= 180.0);
        match net.route(port.position, rotterdam, &Options::default()) {
            Ok(_) => ok += 1,
            Err(RouteError::TooFarFromLanes { .. }) => far += 1,
            Err(RouteError::NoRoute) => cut_off += 1,
            Err(e) => panic!("{}: {e}", port.name),
        }
    }
    assert!(ok > 350, "{ok} routed, {far} too far from a lane, {cut_off} on other waters");
}

#[test]
fn damaged_coast_files_are_refused() {
    assert!(Coast::from_bytes(b"nope").is_err());
    let good = include_bytes!("../data/coast.scp");
    assert!(Coast::from_bytes(&good[..good.len() - 1]).is_err());
}
