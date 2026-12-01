#!/usr/bin/env python3
"""Convert a Eurostat SeaRoute MARNET GeoPackage into the compact network file this library reads.

  python3 tools/convert_marnet.py data-src/marnet_plus_20km.gpkg data/marnet20.srn

Source: https://github.com/eurostat/searoute (EUPL-1.2), file modules/core/src/main/resources/marnet/marnet_plus_20km.gpkg
Only the format changes: the same lines, the same points, the same "pass" labels. Coordinates are kept to 0.00001 degree.

File format "SRN1" (little endian):
  4 bytes  "SRN1"
  u8       number of pass names, then each: u8 length + UTF-8 bytes   (index 0 is always "" = open sea)
  u32      number of lines
  per line: u8 pass index, u16 number of points, then per point i32 longitude, i32 latitude (degrees x 100000)
"""
import sqlite3, struct, sys

def linestring(blob):
    assert blob[:2] == b'GP', 'not a GeoPackage geometry'
    flags = blob[3]
    env = {0: 0, 1: 32, 2: 48, 3: 48, 4: 64}[(flags >> 1) & 7]
    wkb = blob[8 + env:]
    e = '<' if wkb[0] == 1 else '>'
    gtype, = struct.unpack(e + 'I', wkb[1:5])
    assert gtype == 2, f'expected LineString, got {gtype}'
    n, = struct.unpack(e + 'I', wkb[5:9])
    return [struct.unpack(e + 'dd', wkb[9 + 16 * i: 25 + 16 * i]) for i in range(n)]

src, out = sys.argv[1:3]
db = sqlite3.connect(src)
table = db.execute("select table_name from gpkg_contents").fetchone()[0]
rows = db.execute(f'select geometry, pass from "{table}" order by fid').fetchall()
passes = [''] + sorted({p for _, p in rows if p})
lines = [(passes.index(p or ''), linestring(g)) for g, p in rows]
with open(out, 'wb') as f:
    f.write(b'SRN1' + struct.pack('<B', len(passes)))
    for p in passes:
        b = p.encode(); f.write(struct.pack('<B', len(b)) + b)
    f.write(struct.pack('<I', len(lines)))
    for pi, pts in lines:
        f.write(struct.pack('<BH', pi, len(pts)))
        for lon, lat in pts:
            f.write(struct.pack('<ii', round(lon * 100000), round(lat * 100000)))
pts = sum(len(p) for _, p in lines)
lons = [x for _, p in lines for x, _ in p]; lats = [y for _, p in lines for _, y in p]
print(f'{len(lines)} lines, {pts} points, passes {passes[1:]}, lon {min(lons):.3f}..{max(lons):.3f}, lat {min(lats):.3f}..{max(lats):.3f}')
