//! Sea route between two positions.
//!
//!   cargo run --release --example route -- 1.26 103.82 51.98 4.05
//!   cargo run --release --example route -- 1.26 103.82 51.98 4.05 --avoid suez
//!   cargo run --release --example route -- 1.26 103.82 51.98 4.05 --waypoints 5
//!
//! Latitude and longitude in degrees (south and west negative).
//! --avoid NAME      a canal or strait not to use (can be repeated)
//! --waypoints NM    print the waypoints, thinned so the track moves less than NM
//! --arctic          allow the Northwest and Northeast passages
use seafarer_route::{path_length_nm, Network, Options, Position};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let nums: Vec<f64> = args.iter().take_while(|a| !a.starts_with("--")).filter_map(|a| a.parse().ok()).collect();
    if nums.len() != 4 {
        eprintln!("usage: route LAT1 LON1 LAT2 LON2 [--avoid NAME]... [--waypoints NM] [--arctic]");
        std::process::exit(2);
    }
    let mut opt = if args.iter().any(|a| a == "--arctic") { Options::anything_goes() } else { Options::default() };
    let mut tol: Option<f64> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--avoid" => opt.avoid.push(args.get(i + 1).cloned().unwrap_or_default()),
            "--waypoints" => tol = args.get(i + 1).and_then(|v| v.parse().ok()),
            _ => {}
        }
        i += 1;
    }
    let net = Network::bundled();
    match net.route(Position::new(nums[0], nums[1]), Position::new(nums[2], nums[3]), &opt) {
        Ok(r) => {
            println!("distance {:.0} nm  via {}  ({} lane points; joined {:.1} nm from the start, {:.1} nm from the end)",
                r.distance_nm, if r.passes.is_empty() { "open sea".to_string() } else { r.passes.join(", ") }, r.points.len(), r.start_join_nm, r.end_join_nm);
            if let Some(t) = tol {
                let w = r.waypoints(t);
                println!("{} waypoints, {:.0} nm through them:", w.len(), path_length_nm(&w));
                for (n, p) in w.iter().enumerate() {
                    println!("{:>3}  {:>9.4}  {:>10.4}", n + 1, p.lat, p.lon);
                }
            }
            println!("Planning distance only. Not for navigation.");
        }
        Err(e) => {
            eprintln!("{e}");
            eprintln!("passes that can be avoided: {}", net.passes().join(", "));
            std::process::exit(1);
        }
    }
}
