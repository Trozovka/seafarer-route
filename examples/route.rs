//! Sea route between two ports or positions.
//!
//!   cargo run --release --example route -- Santos "Lagos Nigeria"
//!   cargo run --release --example route -- SGKEP NLRTM --avoid suez
//!   cargo run --release --example route -- 1.26 103.82 51.98 4.05 --waypoints 5
//!
//! A place is a port name, a UN/LOCODE, or a latitude and longitude in degrees
//! (south and west negative).
//! --avoid NAME      a canal or strait not to use (can be repeated)
//! --lanes           keep to the lanes of the network; do not straighten the open-sea legs
//! --margin NM       how far a straightened leg must keep from the coast (default 10)
//! --waypoints NM    print the waypoints, thinned so the track moves less than NM
//! --arctic          allow the Northwest and Northeast passages
use seafarer_route::{path_length_nm, Coast, Network, Options, Ports, Position};

fn place(words: &mut Vec<String>, ports: &Ports) -> Result<(String, Position), String> {
    if words.is_empty() {
        return Err("two places are needed".into());
    }
    if words.len() >= 2 {
        if let (Ok(lat), Ok(lon)) = (words[0].parse::<f64>(), words[1].parse::<f64>()) {
            words.drain(..2);
            return Ok((format!("{lat:.3}, {lon:.3}"), Position::new(lat, lon)));
        }
    }
    let q = words.remove(0);
    let hits = ports.find(&q);
    match hits.first() {
        None => Err(format!("no port found for \"{q}\"")),
        Some(p) => {
            if hits.len() > 1 {
                eprintln!("\"{q}\": {} ports match, using {} ({}). Others: {}", hits.len(), p.name, p.country,
                    hits.iter().skip(1).take(4).map(|h| format!("{} ({})", h.name, h.country)).collect::<Vec<_>>().join("; "));
            }
            Ok((format!("{} ({})", p.name, p.country), p.position))
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut words: Vec<String> = Vec::new();
    let mut opt = Options::default();
    let (mut tol, mut margin, mut lanes) = (None::<f64>, 10.0f64, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--avoid" => { opt.avoid.push(args.get(i + 1).cloned().unwrap_or_default()); i += 1 }
            "--waypoints" => { tol = args.get(i + 1).and_then(|v| v.parse().ok()); i += 1 }
            "--margin" => { margin = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(10.0); i += 1 }
            "--lanes" => lanes = true,
            "--arctic" => opt.avoid.retain(|p| p != "northwest" && p != "northeast"),
            w => words.push(w.to_string()),
        }
        i += 1;
    }
    let ports = Ports::bundled();
    let ends = place(&mut words, &ports).and_then(|a| place(&mut words, &ports).map(|b| (a, b)));
    let ((from_name, from), (to_name, to)) = match ends {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}\nusage: route FROM TO [--avoid NAME]... [--lanes] [--margin NM] [--waypoints NM] [--arctic]");
            std::process::exit(2);
        }
    };
    let net = Network::bundled();
    match net.route(from, to, &opt) {
        Ok(on_lanes) => {
            let r = if lanes { on_lanes.clone() } else { on_lanes.straightened(&Coast::bundled(), margin) };
            println!("{from_name} to {to_name}");
            println!("distance {:.0} nm  via {}", r.distance_nm, if r.passes.is_empty() { "open sea".to_string() } else { r.passes.join(", ") });
            if !lanes {
                println!("(along the lanes without straightening: {:.0} nm; straightened legs keep {margin:.0} nm from the coast)", on_lanes.distance_nm);
            }
            if let Some(t) = tol {
                let w = r.waypoints(t);
                println!("{} waypoints, {:.0} nm through them:", w.len(), path_length_nm(&w));
                for (n, p) in w.iter().enumerate() {
                    println!("{:>3}  {:>9.4}  {:>10.4}", n + 1, p.lat, p.lon);
                }
            }
            println!("Planning distance only. Not for navigation. Check every leg on the chart.");
        }
        Err(e) => {
            eprintln!("{e}\npasses that can be avoided: {}", net.passes().join(", "));
            std::process::exit(1);
        }
    }
}
