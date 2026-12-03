# seafarer-route

Sea route finder. Give it two ports (or two positions) and it returns a route along the shipping lanes, as waypoints, with the distance in nautical miles. Open-sea legs are straightened, keeping a set distance off the coast. It can avoid Suez, Panama and other canals and straits, so you can compare "via Suez" with "via the Cape". Written in Rust, no dependencies.

By John Winsome Munar, Master Mariner ([captainmunar.com](https://captainmunar.com) · [GitHub](https://github.com/Trozovka)). The code is free and open source (MIT or Apache 2.0, your choice). The data inside it comes from other sources and keeps their terms: the lane network from Eurostat (EUPL-1.2), the coastline from Natural Earth and the port list from the NGA World Port Index (both public domain). See `data/README.md`.

**Planning distances only. Not for navigation.**

---

## For seafarers

**What it does.** You ask: how far is it from Singapore to Rotterdam, and which way? It answers: about 8,410 miles through Malacca, Bab el Mandeb, Suez, Gibraltar and Dover. Tell it to avoid Suez and it answers about 11,860 miles round the Cape. It also gives the turning points of the route as latitudes and longitudes.

**What it is for.** A first distance and a first set of waypoints: for an ETA, a bunker estimate, a voyage estimate, or the start of a passage plan.

**What it is not.** It is not the passage plan. It does not know your draught, the depths, traffic separation schemes, ice, weather, piracy or war risk areas. The lanes are a coarse picture of where ships go, drawn from data that starts in the year 2000. Every waypoint must be checked and moved on the chart by the navigator.

**How good are the distances?** Checked on 2 December 2026:

| Route | This program | Compared with | Difference |
|---|---|---|---|
| Santos to Lagos | 3,623 nm | 3,594 nm on a real ECDIS passage plan | +0.8 % |
| Singapore to Rotterdam via Suez | 8,392 nm | about 8,300 nm in published tables | +1.1 % |
| Singapore to Rotterdam via the Cape | 11,861 nm | about 11,750 nm | +0.9 % |
| New York to San Francisco via Panama | 5,336 nm | about 5,260 nm | +1.4 % |

Expect it to read about one per cent long. It is never shorter than the great circle.

**About the straightened legs.** In open water the program replaces the bends of the lanes with one straight leg, as long as that leg stays 10 miles from every coastline it knows. It knows the coastlines of a small-scale world map. **Small islands, reefs and shoals are not on that map, and a straightened leg can pass over one.** Check every leg on the chart. `--lanes` switches the straightening off.

**Try it** (needs Rust, from rustup.rs):

```
git clone https://github.com/Trozovka/seafarer-route
cd seafarer-route
cargo run --release --example route -- Santos "Lagos Nigeria"
cargo run --release --example route -- SGKEP NLRTM --avoid suez
cargo run --release --example route -- Manila "Keppel" --waypoints 5
cargo run --release --example route -- 1.26 103.82 51.98 4.05
```

A place is a port name, a UN/LOCODE such as NLRTM, or a latitude and longitude in degrees (south and west negative). If several ports share a name, add the country: "Lagos Nigeria". `--waypoints 5` lists the turning points, leaving out any point that moves the track by less than 5 miles. `--margin 15` keeps straightened legs 15 miles off the coast instead of 10.

Passes that can be avoided: babelmandeb, bering, corinth, dover, gibraltar, kiel, magellan, malacca, northeast, northwest, panama, suez. The two Arctic passages (northeast, northwest) are avoided unless you add `--arctic`.

---

## For developers

```toml
[dependencies]
seafarer-route = { git = "https://github.com/Trozovka/seafarer-route" }
```

```rust
use seafarer_route::{Coast, Network, Options, Ports};

let ports = Ports::bundled();
let from = ports.find("Santos")[0].position;
let to = ports.find("Lagos Nigeria")[0].position;

let net = Network::bundled();
let route = net
    .route(from, to, &Options::avoiding(["suez"]))?
    .straightened(&Coast::bundled(), 10.0);   // open-sea legs made straight, 10 nm off the coast
println!("{:.0} nm via {:?}", route.distance_nm, route.passes);
for p in route.waypoints(5.0) {
    println!("{:.4} {:.4}", p.lat, p.lon);
}
```

### How it works

- **Network.** Lines of the Eurostat SeaRoute "MARNET plus" network at 20 km resolution: 29,581 line pieces, compiled into the library as a 580 KB binary (`data/marnet20.srn`). Every point is a graph node; points with the same coordinates are one node; the 180th meridian written as 180 or -180 is one meridian. Each edge carries its great-circle length and, on canals and straits, a pass name.
- **Search.** Dijkstra with a binary heap. Edges of avoided passes are skipped. With straightening, Singapore to Rotterdam takes about 30 ms on a laptop.
- **Joining the positions.** The start is joined to the nearest network point by a great-circle leg; the end to the nearest point on the same stretch of connected water. A position more than 300 nm (configurable) from any lane is refused. The joining legs are not checked against land.
- **Straightening.** `Route::straightened(&coast, margin_nm)` walks the route and replaces a run of lane points by one great-circle leg while that leg keeps `margin_nm` from every coast point. The coast file (`data/coast.scp`, 311 KB) holds a point at least every 3 nm along the Natural Earth 1:50m coastlines, in 1-degree cells, so the test is a few cell look-ups per 3 nm of leg. Canals and straits stay as they are because their banks are coast. The result only ever uses points of the lane route, in order.
- **Ports.** `Ports::find(text)` searches the 3,807 ports of the NGA World Port Index by UN/LOCODE, name, alternate name and country; every word typed must match.
- **Waypoints.** `Route::waypoints(tolerance_nm)` thins the points (Douglas-Peucker on great-circle cross-track distance).
- **Distances** are great-circle on the mean sphere (radius 6371.0088 km), so one degree of latitude is 60.04 nm. This is not the WGS-84 ellipsoid; the difference is far below the coarseness of the network.
- **Errors** are values (`RouteError`): bad position, too far from lanes, no route, unknown pass, damaged network file. Nothing panics on user input.
- No dependencies, `#![forbid(unsafe_code)]`, no network access. `default-features = false` leaves the data out (features `bundled-network`, `bundled-coast`, `bundled-ports`); load your own with `Network::from_bytes`, `Coast::from_bytes`, `Ports::from_tsv`.

### Limits, stated plainly

- Lanes are two-way: traffic separation schemes and one-way routes are not modelled.
- Straightened legs are checked against a 1:50m coastline only. Islets, reefs, shoals, wrecks and platforms are not in it. Without straightening (`--lanes`), ocean crossings follow the lanes and read up to about 6 % long.
- Port positions are those of the World Port Index, to about a mile. They are the port, not the pilot station.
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

`cargo test --release` runs 21 tests and one documentation example: the distances in the table above inside stated tolerances, both directions equal, passes avoided on request, Arctic passages off by default, a leg across land refused, every straightened leg re-checked against the coast, canals still used, port search, refusals for positions on land or outside the world, damaged files.

Keywords: sea route, port to port distance, maritime routing, shipping lanes, Suez, Panama, voyage estimate, passage planning, Rust, Dijkstra.
