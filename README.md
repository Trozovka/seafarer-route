# seafarer-route

Sea route finder. Give it two positions and it returns a route along the shipping lanes, as waypoints, with the distance in nautical miles. It can avoid Suez, Panama and other canals and straits, so you can compare "via Suez" with "via the Cape". Written in Rust, no dependencies.

By John Winsome Munar, Master Mariner. The code is free and open source (MIT or Apache 2.0, your choice). The lane network inside it comes from Eurostat and keeps its own licence (EUPL-1.2, see `data/README.md`).

**Planning distances only. Not for navigation.**

---

## For seafarers

**What it does.** You ask: how far is it from Singapore to Rotterdam, and which way? It answers: about 8,410 miles through Malacca, Bab el Mandeb, Suez, Gibraltar and Dover. Tell it to avoid Suez and it answers about 11,860 miles round the Cape. It also gives the turning points of the route as latitudes and longitudes.

**What it is for.** A first distance and a first set of waypoints: for an ETA, a bunker estimate, a voyage estimate, or the start of a passage plan.

**What it is not.** It is not the passage plan. It does not know your draught, the depths, traffic separation schemes, ice, weather, piracy or war risk areas. The lanes are a coarse picture of where ships go, drawn from data that starts in the year 2000. Every waypoint must be checked and moved on the chart by the navigator.

**How good are the distances?** Checked on 1 December 2026:

| Route | This program | Compared with | Difference |
|---|---|---|---|
| Singapore to Rotterdam via Suez | 8,410 nm | about 8,300 nm in published tables | +1.3 % |
| Singapore to Rotterdam via the Cape | 11,862 nm | about 11,750 nm | +1.0 % |
| New York to San Francisco via Panama | 5,327 nm | about 5,260 nm | +1.3 % |
| Santos to Lagos | 3,808 nm | 3,594 nm on a real ECDIS passage plan | +6.0 % |

On coastal and canal routes it is close. Across an open ocean it follows the lanes of the network where a ship would steam a straighter line, so it reads long. Expect it to be on the long side, never short of the great circle.

**Try it** (needs Rust, from rustup.rs):

```
git clone https://github.com/Trozovka/seafarer-route
cd seafarer-route
cargo run --release --example route -- 1.26 103.82 51.98 4.05
cargo run --release --example route -- 1.26 103.82 51.98 4.05 --avoid suez
cargo run --release --example route -- 1.26 103.82 51.98 4.05 --waypoints 5
```

The four numbers are latitude and longitude of the start, then of the end, in degrees. South and west are negative. `--waypoints 5` lists the turning points, leaving out any point that moves the track by less than 5 miles.

Passes that can be avoided: babelmandeb, bering, corinth, dover, gibraltar, kiel, magellan, malacca, northeast, northwest, panama, suez. The two Arctic passages (northeast, northwest) are avoided unless you add `--arctic`.

---

## For developers

```toml
[dependencies]
seafarer-route = { git = "https://github.com/Trozovka/seafarer-route" }
```

```rust
use seafarer_route::{Network, Options, Position};

let net = Network::bundled();
let route = net.route(
    Position::new(1.26, 103.82),          // Singapore
    Position::new(51.98, 4.05),           // Rotterdam
    &Options::avoiding(["suez"]),
)?;
println!("{:.0} nm via {:?}", route.distance_nm, route.passes);
for p in route.waypoints(5.0) {
    println!("{:.4} {:.4}", p.lat, p.lon);
}
```

### How it works

- **Network.** Lines of the Eurostat SeaRoute "MARNET plus" network at 20 km resolution: 29,581 line pieces, compiled into the library as a 580 KB binary (`data/marnet20.srn`). Every point is a graph node; points with the same coordinates are one node; the 180th meridian written as 180 or -180 is one meridian. Each edge carries its great-circle length and, on canals and straits, a pass name.
- **Search.** Dijkstra with a binary heap. Edges of avoided passes are skipped. About 10 ms and 6 MB for Singapore to Rotterdam on a laptop.
- **Joining the positions.** The start is joined to the nearest network point by a great-circle leg; the end to the nearest point on the same stretch of connected water. A position more than 300 nm (configurable) from any lane is refused. The joining legs are not checked against land.
- **Waypoints.** `Route::waypoints(tolerance_nm)` thins the points (Douglas-Peucker on great-circle cross-track distance).
- **Distances** are great-circle on the mean sphere (radius 6371.0088 km), so one degree of latitude is 60.04 nm. This is not the WGS-84 ellipsoid; the difference is far below the coarseness of the network.
- **Errors** are values (`RouteError`): bad position, too far from lanes, no route, unknown pass, damaged network file. Nothing panics on user input.
- No dependencies, `#![forbid(unsafe_code)]`, no network access. `default-features = false` leaves the data out; load your own with `Network::from_bytes`.

### Limits, stated plainly

- Lanes are two-way: traffic separation schemes and one-way routes are not modelled.
- Ocean crossings follow the lanes and read up to about 6 % long (see the table above). A land-aware straightening step is the planned next improvement.
- No depths, no draught limits, no canal size limits, no seasonal or load line zones, no weather.
- The network's base dates from 2000, with later European additions. New ports and new routes may be missing.
- `marnet50.srn` (50 km resolution, 303 KB) is in `data/` for memory-tight uses; it is not compiled in.

### Network file format (SRN1, little endian)

```
"SRN1"
u8   number of pass names, then each: u8 length + UTF-8 bytes   (index 0 = "" = open sea)
u32  number of lines
per line: u8 pass index, u16 number of points, then per point i32 longitude, i32 latitude (degrees x 100000)
```

`tools/convert_marnet.py` writes it from the Eurostat GeoPackage.

### Tests

`cargo test --release` runs 12 tests and one documentation example: the distances in the table above inside stated tolerances, both directions equal, passes avoided on request, Arctic passages off by default, refusals for positions on land or outside the world, damaged files.

Keywords: sea route, port to port distance, maritime routing, shipping lanes, Suez, Panama, voyage estimate, passage planning, Rust, Dijkstra.
