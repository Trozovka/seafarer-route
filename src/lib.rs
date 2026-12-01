//! Sea route finder for passage planning tools.
//!
//! Finds the shortest route between two positions along a network of
//! shipping lanes, and returns it as waypoints with the distance in nautical
//! miles. Canals and straits (Suez, Panama, Malacca and others) can be
//! avoided, to compare for example "via Suez" with "via the Cape".
//!
//! **Planning distances only. Not for navigation.** The network is a coarse
//! picture of where ships go. It knows nothing of depths, traffic separation
//! schemes, ice, weather, war risk areas or the ship's draught. Every route
//! from this library must be checked and corrected on the chart by the
//! navigator before it is used.
//!
//! ```
//! # #[cfg(feature = "bundled-network")] {
//! use seafarer_route::{Network, Options, Position};
//! let net = Network::bundled();
//! let singapore = Position::new(1.26, 103.82);
//! let rotterdam = Position::new(51.98, 4.05);
//! let via_suez = net.route(singapore, rotterdam, &Options::default()).unwrap();
//! let via_cape = net.route(singapore, rotterdam, &Options::avoiding(["suez"])).unwrap();
//! assert!(via_cape.distance_nm > via_suez.distance_nm + 3000.0);
//! # }
//! ```
//!
//! No dependencies, no unsafe code, no network access.
#![forbid(unsafe_code)]

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::fmt;

/// Nautical miles per radian of arc on the mean sphere (radius 6371.0088 km).
const NM_PER_RAD: f64 = 6371.0088 / 1.852;

/// A position in degrees: north and east positive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub lat: f64,
    pub lon: f64,
}

impl Position {
    pub fn new(lat: f64, lon: f64) -> Self {
        Self { lat, lon }
    }
    fn valid(&self) -> bool {
        self.lat.is_finite() && self.lon.is_finite() && self.lat.abs() <= 90.0 && self.lon.abs() <= 360.0
    }
}

/// Great-circle distance in nautical miles (haversine, mean sphere).
pub fn distance_nm(a: Position, b: Position) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let (dp, dl) = (p2 - p1, (b.lon - a.lon).to_radians());
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * h.sqrt().min(1.0).asin() * NM_PER_RAD
}

#[derive(Debug, Clone, PartialEq)]
pub enum RouteError {
    /// The network file is damaged or not in the SRN1 format.
    BadNetwork(&'static str),
    /// A latitude or longitude is not a real position.
    BadPosition,
    /// No shipping lane within the allowed distance of this position.
    TooFarFromLanes { position: Position, nearest_nm: f64 },
    /// The two positions are on waters that the network does not join
    /// (with the passes you asked to avoid).
    NoRoute,
    /// A pass name in the options is not one the network knows.
    UnknownPass(String),
}

impl fmt::Display for RouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RouteError::BadNetwork(why) => write!(f, "network file: {why}"),
            RouteError::BadPosition => write!(f, "not a valid latitude and longitude"),
            RouteError::TooFarFromLanes { position, nearest_nm } => {
                write!(f, "no shipping lane near {:.3}, {:.3} (nearest is {:.0} nm away)", position.lat, position.lon, nearest_nm)
            }
            RouteError::NoRoute => write!(f, "no sea route joins these two positions with the passes allowed"),
            RouteError::UnknownPass(p) => write!(f, "unknown pass \"{p}\""),
        }
    }
}
impl std::error::Error for RouteError {}

/// What the route may not use, and how far a position may be from a lane.
#[derive(Debug, Clone)]
pub struct Options {
    /// Names of passes to avoid, as listed by [`Network::passes`]
    /// (for example "suez", "panama", "malacca").
    pub avoid: Vec<String>,
    /// A start or end position farther than this from every lane is refused.
    pub max_snap_nm: f64,
}

impl Default for Options {
    /// Avoids the two Arctic passages ("northwest", "northeast"), as a
    /// merchant ship does unless she is planned for them.
    fn default() -> Self {
        Self { avoid: vec!["northwest".into(), "northeast".into()], max_snap_nm: 300.0 }
    }
}

impl Options {
    /// The default (no Arctic passages) plus these passes.
    pub fn avoiding<I: IntoIterator<Item = S>, S: Into<String>>(passes: I) -> Self {
        let mut o = Self::default();
        o.avoid.extend(passes.into_iter().map(Into::into));
        o
    }
    /// Nothing avoided, the Arctic passages included.
    pub fn anything_goes() -> Self {
        Self { avoid: vec![], max_snap_nm: 300.0 }
    }
}

/// A route found on the network.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// Start position, every network point passed, end position.
    pub points: Vec<Position>,
    /// Total distance, nautical miles, including the two joining legs.
    pub distance_nm: f64,
    /// Straight distance from the start position to the first lane point.
    pub start_join_nm: f64,
    /// Straight distance from the last lane point to the end position.
    pub end_join_nm: f64,
    /// Passes the route goes through, in order, each named once.
    pub passes: Vec<String>,
}

impl Route {
    /// The route with fewer points: a point is dropped when leaving it out
    /// moves the track by less than `tolerance_nm`. The first and last points
    /// are kept. The distance of the result is a little shorter than
    /// [`Route::distance_nm`]; use [`path_length_nm`] to measure it.
    pub fn waypoints(&self, tolerance_nm: f64) -> Vec<Position> {
        simplify(&self.points, tolerance_nm.max(0.0))
    }

    /// The same route with its open-sea parts straightened.
    ///
    /// The lanes of the network bend where a ship in open water would steam a
    /// straight (great-circle) line. This replaces a run of lane points by one
    /// leg wherever that leg keeps at least `margin_nm` from every coast point
    /// in `coast`. Near land, in straits and in canals nothing is changed.
    ///
    /// The coast file knows the coastlines of a 1:50,000,000 map. Small
    /// islands, reefs and shoals are not in it: a straightened leg can pass
    /// over one. Check every leg on the chart.
    pub fn straightened(&self, coast: &Coast, margin_nm: f64) -> Route {
        let p = &self.points;
        if p.len() < 3 {
            return self.clone();
        }
        let mut out = vec![p[0]];
        let mut i = 0;
        while i < p.len() - 1 {
            let mut j = i + 1;
            while j + 1 < p.len() && coast.clear(p[i], p[j + 1], margin_nm) {
                j += 1;
            }
            out.push(p[j]);
            i = j;
        }
        Route { distance_nm: path_length_nm(&out), points: out, ..self.clone() }
    }
}

/// Coast points for [`Route::straightened`], from the Natural Earth 1:50m land
/// polygons (public domain), one point at least every 3 nautical miles.
pub struct Coast {
    cells: HashMap<(i16, i16), Vec<(u8, u8)>>,
}

impl Coast {
    /// The coast compiled into the library (311 KB).
    #[cfg(feature = "bundled-coast")]
    pub fn bundled() -> Self {
        Self::from_bytes(include_bytes!("../data/coast.scp")).expect("the bundled coast is valid")
    }

    /// Reads the SCP1 format (see `tools/convert_coast.py`).
    pub fn from_bytes(d: &[u8]) -> Result<Self, RouteError> {
        if d.len() < 8 || &d[..4] != b"SCP1" {
            return Err(RouteError::BadNetwork("not an SCP1 coast file"));
        }
        let n = u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize;
        let mut at = 8;
        let mut cells = HashMap::with_capacity(n);
        for _ in 0..n {
            let h = d.get(at..at + 6).ok_or(RouteError::BadNetwork("coast file ends early"))?;
            let (lat, lon, count) = (i16::from_le_bytes([h[0], h[1]]), i16::from_le_bytes([h[2], h[3]]), u16::from_le_bytes([h[4], h[5]]) as usize);
            at += 6;
            let body = d.get(at..at + 2 * count).ok_or(RouteError::BadNetwork("coast file ends early"))?;
            at += 2 * count;
            cells.insert((lat, lon), body.chunks_exact(2).map(|c| (c[0], c[1])).collect());
        }
        if at != d.len() {
            return Err(RouteError::BadNetwork("extra bytes in the coast file"));
        }
        Ok(Self { cells })
    }

    /// Distance from `p` to the nearest coast point, if one lies within `within_nm`.
    pub fn nearest_nm(&self, p: Position, within_nm: f64) -> Option<f64> {
        let dlat = within_nm / 60.0;
        let dlon = dlat / p.lat.to_radians().cos().abs().max(0.05);
        let mut best: Option<f64> = None;
        let (lat0, lat1) = ((p.lat - dlat).floor() as i32, (p.lat + dlat).floor() as i32);
        let (lon0, lon1) = ((p.lon - dlon).floor() as i32, (p.lon + dlon).floor() as i32);
        if lon1 - lon0 >= 360 {
            return self.scan_band(p, lat0, lat1, within_nm);
        }
        for cy in lat0..=lat1 {
            for cx in lon0..=lon1 {
                let wx = (cx + 180).rem_euclid(360) - 180;
                if let Some(pts) = self.cells.get(&(cy as i16, wx as i16)) {
                    for (x, y) in pts {
                        let q = Position::new(cy as f64 + (*y as f64 + 0.5) / 256.0, wx as f64 + (*x as f64 + 0.5) / 256.0);
                        let d = distance_nm(p, q);
                        if d <= within_nm && best.map_or(true, |b| d < b) {
                            best = Some(d);
                        }
                    }
                }
            }
        }
        best
    }

    /// Near a pole the longitude window covers the whole circle.
    fn scan_band(&self, p: Position, lat0: i32, lat1: i32, within_nm: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        for ((cy, cx), pts) in &self.cells {
            if (*cy as i32) < lat0 || (*cy as i32) > lat1 {
                continue;
            }
            for (x, y) in pts {
                let d = distance_nm(p, Position::new(*cy as f64 + (*y as f64 + 0.5) / 256.0, *cx as f64 + (*x as f64 + 0.5) / 256.0));
                if d <= within_nm && best.map_or(true, |b| d < b) {
                    best = Some(d);
                }
            }
        }
        best
    }

    /// true when the great-circle leg from `a` to `b` keeps at least
    /// `margin_nm` from every coast point. The leg is walked in steps of half
    /// the margin (never more than 3 nm).
    pub fn clear(&self, a: Position, b: Position, margin_nm: f64) -> bool {
        let d = distance_nm(a, b);
        let step = (margin_nm / 2.0).clamp(0.5, 3.0);
        let n = (d / step).ceil().max(1.0) as usize;
        // a little extra so that a coast point between two steps is still seen
        let reach = (margin_nm * margin_nm + (step / 2.0) * (step / 2.0)).sqrt();
        (0..=n).all(|k| self.nearest_nm(along(a, b, k as f64 / n as f64), reach).is_none())
    }
}

/// The point a fraction `f` of the way along the great circle from `a` to `b`.
pub fn along(a: Position, b: Position, f: f64) -> Position {
    let d = distance_nm(a, b) / NM_PER_RAD;
    if d < 1e-12 {
        return a;
    }
    let (p1, l1, p2, l2) = (a.lat.to_radians(), a.lon.to_radians(), b.lat.to_radians(), b.lon.to_radians());
    let (x, y) = (((1.0 - f) * d).sin() / d.sin(), (f * d).sin() / d.sin());
    let (cx, cy, cz) = (x * p1.cos() * l1.cos() + y * p2.cos() * l2.cos(), x * p1.cos() * l1.sin() + y * p2.cos() * l2.sin(), x * p1.sin() + y * p2.sin());
    Position::new(cz.atan2((cx * cx + cy * cy).sqrt()).to_degrees(), cy.atan2(cx).to_degrees())
}

/// A port of the NGA World Port Index (Pub. 150, public domain).
#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub name: String,
    pub alternate: String,
    pub country: String,
    /// UN/LOCODE without the space ("NLRTM"), empty when the index gives none.
    pub locode: String,
    pub position: Position,
}

/// The port list.
pub struct Ports {
    ports: Vec<Port>,
}

impl Ports {
    /// The World Port Index compiled into the library (3,807 ports, 178 KB).
    #[cfg(feature = "bundled-ports")]
    pub fn bundled() -> Self {
        Self::from_tsv(include_str!("../data/ports.tsv"))
    }

    /// Reads tab-separated lines: name, alternate name, country, locode, latitude, longitude. A header line is skipped.
    pub fn from_tsv(text: &str) -> Self {
        let ports = text
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                let (lat, lon) = (f.get(4)?.parse().ok()?, f.get(5)?.parse().ok()?);
                Some(Port { name: f[0].into(), alternate: f[1].into(), country: f[2].into(), locode: f[3].into(), position: Position::new(lat, lon) })
            })
            .collect();
        Self { ports }
    }

    pub fn len(&self) -> usize {
        self.ports.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ports.is_empty()
    }

    /// Ports matching what was typed, best first: an exact UN/LOCODE, then
    /// names that start with the text, then names, alternate names or
    /// countries that contain it. Every word typed must be found
    /// ("lagos nigeria"). Case is ignored.
    pub fn find(&self, query: &str) -> Vec<&Port> {
        let q = query.trim().to_lowercase();
        let words: Vec<&str> = q.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
        if words.is_empty() {
            return vec![];
        }
        let code = q.replace(' ', "");
        let mut hits: Vec<(u8, &Port)> = self
            .ports
            .iter()
            .filter_map(|p| {
                let (name, alt, country) = (p.name.to_lowercase(), p.alternate.to_lowercase(), p.country.to_lowercase());
                if !p.locode.is_empty() && p.locode.to_lowercase() == code {
                    return Some((0, p));
                }
                let all = format!("{name} {alt} {country}");
                if !words.iter().all(|w| all.contains(w)) {
                    return None;
                }
                Some((if name == q { 1 } else if name.starts_with(words[0]) { 2 } else if alt.starts_with(words[0]) { 3 } else { 4 }, p))
            })
            .collect();
        hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
        hits.into_iter().map(|(_, p)| p).collect()
    }
}

/// Length of a track through these points, nautical miles.
pub fn path_length_nm(points: &[Position]) -> f64 {
    points.windows(2).map(|w| distance_nm(w[0], w[1])).sum()
}

/// Distance of `p` off the great circle from `a` to `b`, limited to the leg, nm.
fn off_track_nm(p: Position, a: Position, b: Position) -> f64 {
    let d13 = distance_nm(a, p) / NM_PER_RAD;
    let leg = distance_nm(a, b) / NM_PER_RAD;
    if leg < 1e-12 {
        return d13 * NM_PER_RAD;
    }
    let brg = |x: Position, y: Position| {
        let (p1, p2, dl) = (x.lat.to_radians(), y.lat.to_radians(), (y.lon - x.lon).to_radians());
        (dl.sin() * p2.cos()).atan2(p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos())
    };
    let d_theta = brg(a, p) - brg(a, b);
    let xt = (d13.sin() * d_theta.sin()).clamp(-1.0, 1.0).asin();
    let along = (d13.cos() / xt.cos()).clamp(-1.0, 1.0).acos() * d_theta.cos().signum();
    if along < 0.0 {
        d13 * NM_PER_RAD
    } else if along > leg {
        distance_nm(p, b)
    } else {
        xt.abs() * NM_PER_RAD
    }
}

fn simplify(pts: &[Position], tol: f64) -> Vec<Position> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((i, j)) = stack.pop() {
        let (mut worst, mut at) = (0.0f64, 0usize);
        for k in i + 1..j {
            let d = off_track_nm(pts[k], pts[i], pts[j]);
            if d > worst {
                worst = d;
                at = k;
            }
        }
        if worst > tol && at > i {
            keep[at] = true;
            stack.push((i, at));
            stack.push((at, j));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

#[derive(Clone, Copy)]
struct Edge {
    to: u32,
    nm: f32,
    pass: u8,
}

/// A network of shipping lanes.
pub struct Network {
    nodes: Vec<Position>,
    edges: Vec<Vec<Edge>>,
    passes: Vec<String>,
    component: Vec<u32>,
}

#[derive(PartialEq)]
struct Visit {
    cost: f64,
    node: u32,
}
impl Eq for Visit {}
impl Ord for Visit {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.partial_cmp(&self.cost).unwrap_or(Ordering::Equal).then_with(|| self.node.cmp(&o.node))
    }
}
impl PartialOrd for Visit {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Network {
    /// The network compiled into the library: Eurostat SeaRoute "MARNET plus"
    /// at 20 km resolution (EUPL-1.2, see `data/README.md`).
    #[cfg(feature = "bundled-network")]
    pub fn bundled() -> Self {
        Self::from_bytes(include_bytes!("../data/marnet20.srn")).expect("the bundled network is valid")
    }

    /// Reads a network in the SRN1 format (see `tools/convert_marnet.py`).
    pub fn from_bytes(data: &[u8]) -> Result<Self, RouteError> {
        struct Reader<'a> {
            d: &'a [u8],
            at: usize,
        }
        impl Reader<'_> {
            fn take(&mut self, n: usize) -> Result<&[u8], RouteError> {
                let s = self.d.get(self.at..self.at + n).ok_or(RouteError::BadNetwork("file ends early"))?;
                self.at += n;
                Ok(s)
            }
            fn u8(&mut self) -> Result<u8, RouteError> {
                Ok(self.take(1)?[0])
            }
            fn u16(&mut self) -> Result<u16, RouteError> {
                let b = self.take(2)?;
                Ok(u16::from_le_bytes([b[0], b[1]]))
            }
            fn i32(&mut self) -> Result<i32, RouteError> {
                let b = self.take(4)?;
                Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
        }
        let mut r = Reader { d: data, at: 0 };
        if r.take(4)? != b"SRN1" {
            return Err(RouteError::BadNetwork("not an SRN1 file"));
        }
        let mut passes = Vec::new();
        for _ in 0..r.u8()? {
            let n = r.u8()? as usize;
            passes.push(String::from_utf8(r.take(n)?.to_vec()).map_err(|_| RouteError::BadNetwork("pass name"))?);
        }
        if passes.first().map(String::as_str) != Some("") {
            return Err(RouteError::BadNetwork("pass 0 must be the open sea"));
        }
        let lines = r.i32()? as u32;
        let mut index: HashMap<(i32, i32), u32> = HashMap::new();
        let mut nodes: Vec<Position> = Vec::new();
        let mut edges: Vec<Vec<Edge>> = Vec::new();
        for _ in 0..lines {
            let pass = r.u8()?;
            if pass as usize >= passes.len() {
                return Err(RouteError::BadNetwork("pass index"));
            }
            let n = r.u16()?;
            let mut prev: Option<u32> = None;
            for _ in 0..n {
                let (mut lon, lat) = (r.i32()?, r.i32()?);
                // The same meridian can be written as 180 or -180 (or a little past 180).
                while lon > 18_000_000 {
                    lon -= 36_000_000;
                }
                if lon == -18_000_000 {
                    lon = 18_000_000;
                }
                if lat.abs() > 9_000_000 {
                    return Err(RouteError::BadNetwork("latitude"));
                }
                let id = *index.entry((lon, lat)).or_insert_with(|| {
                    nodes.push(Position::new(lat as f64 / 1e5, lon as f64 / 1e5));
                    edges.push(Vec::new());
                    (nodes.len() - 1) as u32
                });
                if let Some(p) = prev {
                    if p != id {
                        let nm = distance_nm(nodes[p as usize], nodes[id as usize]) as f32;
                        edges[p as usize].push(Edge { to: id, nm, pass });
                        edges[id as usize].push(Edge { to: p, nm, pass });
                    }
                }
                prev = Some(id);
            }
        }
        if r.at != data.len() {
            return Err(RouteError::BadNetwork("extra bytes after the last line"));
        }
        if nodes.is_empty() {
            return Err(RouteError::BadNetwork("no lines"));
        }
        let mut net = Self { component: vec![u32::MAX; nodes.len()], nodes, edges, passes };
        net.label_components();
        Ok(net)
    }

    /// Numbers each stretch of joined water (all edges allowed).
    fn label_components(&mut self) {
        let mut next = 0;
        for start in 0..self.nodes.len() {
            if self.component[start] != u32::MAX {
                continue;
            }
            let mut stack = vec![start as u32];
            self.component[start] = next;
            while let Some(n) = stack.pop() {
                for e in &self.edges[n as usize] {
                    if self.component[e.to as usize] == u32::MAX {
                        self.component[e.to as usize] = next;
                        stack.push(e.to);
                    }
                }
            }
            next += 1;
        }
    }

    /// Names of the canals, straits and passages that can be avoided.
    pub fn passes(&self) -> Vec<&str> {
        self.passes.iter().skip(1).map(String::as_str).collect()
    }

    /// Number of points in the network.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn nearest(&self, p: Position, only_component: Option<u32>) -> Option<(u32, f64)> {
        let mut best: Option<(u32, f64)> = None;
        for (i, n) in self.nodes.iter().enumerate() {
            if only_component.is_some_and(|c| self.component[i] != c) {
                continue;
            }
            // cheap reject on latitude before the full formula
            if let Some((_, d)) = best {
                if (n.lat - p.lat).abs() * 60.0 > d {
                    continue;
                }
            }
            let d = distance_nm(p, *n);
            if best.map_or(true, |(_, b)| d < b) {
                best = Some((i as u32, d));
            }
        }
        best
    }

    /// The shortest route from `from` to `to` along the lanes.
    ///
    /// Each position is joined to the nearest lane point by a straight
    /// (great-circle) leg. That leg is not checked against land: look at it.
    pub fn route(&self, from: Position, to: Position, options: &Options) -> Result<Route, RouteError> {
        if !from.valid() || !to.valid() {
            return Err(RouteError::BadPosition);
        }
        let mut banned = vec![false; self.passes.len()];
        for name in &options.avoid {
            let i = self.passes.iter().position(|p| p == &name.to_lowercase() && !p.is_empty()).ok_or_else(|| RouteError::UnknownPass(name.clone()))?;
            banned[i] = true;
        }
        let (a, a_nm) = self.nearest(from, None).ok_or(RouteError::NoRoute)?;
        if a_nm > options.max_snap_nm {
            return Err(RouteError::TooFarFromLanes { position: from, nearest_nm: a_nm });
        }
        // The end must be on the same stretch of water as the start.
        let (b, b_nm) = self.nearest(to, Some(self.component[a as usize])).ok_or(RouteError::NoRoute)?;
        if b_nm > options.max_snap_nm {
            return Err(RouteError::TooFarFromLanes { position: to, nearest_nm: b_nm });
        }

        let n = self.nodes.len();
        let mut dist = vec![f64::INFINITY; n];
        let mut came: Vec<(u32, u8)> = vec![(u32::MAX, 0); n];
        let mut heap = BinaryHeap::new();
        dist[a as usize] = 0.0;
        heap.push(Visit { cost: 0.0, node: a });
        while let Some(Visit { cost, node }) = heap.pop() {
            if node == b {
                break;
            }
            if cost > dist[node as usize] {
                continue;
            }
            for e in &self.edges[node as usize] {
                if banned[e.pass as usize] {
                    continue;
                }
                let c = cost + e.nm as f64;
                if c < dist[e.to as usize] {
                    dist[e.to as usize] = c;
                    came[e.to as usize] = (node, e.pass);
                    heap.push(Visit { cost: c, node: e.to });
                }
            }
        }
        if !dist[b as usize].is_finite() {
            return Err(RouteError::NoRoute);
        }
        let mut chain = vec![b];
        let mut used: Vec<u8> = Vec::new();
        let mut at = b;
        while at != a {
            let (prev, pass) = came[at as usize];
            if pass != 0 && used.last() != Some(&pass) {
                used.push(pass);
            }
            chain.push(prev);
            at = prev;
        }
        chain.reverse();
        used.reverse();
        used.dedup();
        let mut points = Vec::with_capacity(chain.len() + 2);
        points.push(from);
        points.extend(chain.iter().map(|i| self.nodes[*i as usize]));
        points.push(to);
        points.dedup();
        Ok(Route {
            distance_nm: path_length_nm(&points),
            points,
            start_join_nm: a_nm,
            end_join_nm: b_nm,
            passes: used.iter().map(|p| self.passes[*p as usize].clone()).collect(),
        })
    }
}
