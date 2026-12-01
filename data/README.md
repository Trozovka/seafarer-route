# The data in this folder

None of these files is covered by the MIT / Apache licence of the code. Each is a format conversion of data from another source and keeps that source's terms.

## Lane network: `marnet20.srn`, `marnet50.srn`

- **Source:** Eurostat SeaRoute, https://github.com/eurostat/searoute , files `modules/core/src/main/resources/marnet/marnet_plus_20km.gpkg` and `marnet_plus_50km.gpkg`, fetched 1 December 2026.
- **Licence:** European Union Public Licence 1.2 (EUPL-1.2). Full text: `EUPL-1.2.txt` in this folder.
- **Origin, as the source states it:** based on the Oak Ridge National Laboratory "Global Shipping Lane Network" (2000), with extra lines around the European coasts added by Eurostat from AIS data, then generalised to several resolutions.
- **What was changed:** only the file format. `tools/convert_marnet.py` reads the GeoPackage and writes the same lines, the same points and the same "pass" labels in a compact binary form, with coordinates kept to 0.00001 degree. Nothing was added, moved or removed.
- **To rebuild it yourself:** download the `.gpkg` from the source and run `python3 tools/convert_marnet.py marnet_plus_20km.gpkg data/marnet20.srn`.

## Coast points: `coast.scp`

- **Source:** Natural Earth, https://www.naturalearthdata.com , `ne_50m_land` (1:50m land polygons), fetched 2 December 2026.
- **Terms:** public domain (Natural Earth: "free for use in any type of project").
- **What was changed:** `tools/convert_coast.py` walks every coastline and keeps one point at least every 3 nautical miles, stored in 1-degree cells at 1/256 degree. Small islands and reefs that a 1:50m map leaves out are not in it.

## Port list: `ports.tsv`

- **Source:** NGA World Port Index (Pub. 150), file `UpdatedPub150.csv` of msi.nga.mil, taken from the Internet Archive copy of 29 September 2026 because the NGA server did not answer on the day.
- **Terms:** a publication of the United States Government, public domain.
- **What was changed:** six columns kept (main port name, alternate name, country, UN/LOCODE, latitude, longitude), positions rounded to 0.0001 degree, sorted by name. 3,807 ports.

## Leaving the data out

If you want the library without this data, build with `default-features = false` and load your own network with `Network::from_bytes`.
