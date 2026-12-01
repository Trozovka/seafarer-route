//! Prints reference figures for ports of this engine to other languages.
use seafarer_route::*;
fn main() {
    let (net, coast) = (Network::bundled(), Coast::bundled());
    let cases: [(&str, (f64, f64), (f64, f64), &[&str]); 6] = [
        ("santos-lagos", (-23.95, -46.30), (6.39, 3.39), &[]),
        ("singapore-rotterdam", (1.26, 103.82), (51.98, 4.05), &[]),
        ("singapore-rotterdam-cape", (1.26, 103.82), (51.98, 4.05), &["suez"]),
        ("newyork-sanfrancisco", (40.50, -73.90), (37.80, -122.55), &[]),
        ("yokohama-losangeles", (35.40, 139.70), (33.70, -118.30), &[]),
        ("manila-singapore", (14.55, 120.90), (1.26, 103.82), &[]),
    ];
    for (name, a, b, avoid) in cases {
        let lanes = net.route(Position::new(a.0, a.1), Position::new(b.0, b.1), &Options::avoiding(avoid.iter().copied())).unwrap();
        let s = lanes.straightened(&coast, 10.0);
        println!("('{name}', {:?}, {:?}, {:?}, {:.2}, {}, {:.2}, {}, {}, '{}'),", a, b, avoid, lanes.distance_nm, lanes.points.len(), s.distance_nm, s.points.len(), s.waypoints(2.0).len(), s.passes.join(","));
    }
}
