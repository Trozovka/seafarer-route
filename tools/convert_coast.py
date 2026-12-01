#!/usr/bin/env python3
"""Turn the Natural Earth 1:50m land polygons into the coast-point file this library reads.

  python3 tools/convert_coast.py data-src/ne50/ne_50m_land.shp data/coast.scp

Source: Natural Earth, https://www.naturalearthdata.com (public domain), ne_50m_land.
Every coastline is walked and a point is dropped at least every 3 nautical miles, so that
"no coast point within N miles of this leg" means the leg does not touch that coastline.
Small islands and reefs that a 1:50m map leaves out are NOT in this file.

File format "SCP1" (little endian): 4 bytes "SCP1", u32 number of cells, then per 1-degree cell:
  i16 latitude and i16 longitude of its south-west corner, u16 number of points,
  then per point u8 x, u8 y: position inside the cell in 1/256 degree.
"""
import math, struct, sys
src, out = sys.argv[1:3]
d = open(src, 'rb').read()
pos, rings = 100, []
while pos < len(d):
    _, clen = struct.unpack('>ii', d[pos:pos + 8]); rec = d[pos + 8: pos + 8 + clen * 2]; pos += 8 + clen * 2
    if struct.unpack('<i', rec[:4])[0] != 5: continue
    nparts, npts = struct.unpack('<ii', rec[36:44])
    parts = list(struct.unpack(f'<{nparts}i', rec[44:44 + 4 * nparts])) + [npts]
    pts = struct.unpack(f'<{2 * npts}d', rec[44 + 4 * nparts: 44 + 4 * nparts + 16 * npts])
    for a, b in zip(parts, parts[1:]):
        rings.append([(pts[2 * i], pts[2 * i + 1]) for i in range(a, b)])
STEP = 3.0 / 60.0   # degrees of arc: 3 nautical miles
cells = {}
def put(lon, lat):
    lon = (lon + 180.0) % 360.0 - 180.0
    lat = max(-89.999, min(89.999, lat))
    cx, cy = math.floor(lon), math.floor(lat)
    cells.setdefault((cy, cx), set()).add((min(255, int((lon - cx) * 256)), min(255, int((lat - cy) * 256))))
n_seg = 0
for ring in rings:
    for (x1, y1), (x2, y2) in zip(ring, ring[1:]):
        if abs(x2 - x1) > 180: continue          # a seam along the 180th meridian, not a coast
        if abs(y1) > 89.5 and abs(y2) > 89.5: continue
        dist = math.hypot((x2 - x1) * math.cos(math.radians((y1 + y2) / 2)), y2 - y1)
        k = max(1, math.ceil(dist / STEP)); n_seg += 1
        for i in range(k + 1):
            t = i / k; put(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t)
with open(out, 'wb') as f:
    f.write(b'SCP1' + struct.pack('<I', len(cells)))
    for (cy, cx), pts in sorted(cells.items()):
        f.write(struct.pack('<hhH', cy, cx, len(pts)))
        for x, y in sorted(pts): f.write(struct.pack('<BB', x, y))
print(f'{len(rings)} rings, {n_seg} segments, {len(cells)} cells, {sum(len(p) for p in cells.values())} points')
