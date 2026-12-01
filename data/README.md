# The network data in this folder

`marnet20.srn` and `marnet50.srn` are NOT covered by the MIT / Apache licence of the code. They are a format conversion of data from another project and keep its licence.

- **Source:** Eurostat SeaRoute, https://github.com/eurostat/searoute , files `modules/core/src/main/resources/marnet/marnet_plus_20km.gpkg` and `marnet_plus_50km.gpkg`, fetched 1 December 2026.
- **Licence:** European Union Public Licence 1.2 (EUPL-1.2). Full text: `EUPL-1.2.txt` in this folder.
- **Origin, as the source states it:** based on the Oak Ridge National Laboratory "Global Shipping Lane Network" (2000), with extra lines around the European coasts added by Eurostat from AIS data, then generalised to several resolutions.
- **What was changed:** only the file format. `tools/convert_marnet.py` reads the GeoPackage and writes the same lines, the same points and the same "pass" labels in a compact binary form, with coordinates kept to 0.00001 degree. Nothing was added, moved or removed.
- **To rebuild it yourself:** download the `.gpkg` from the source and run `python3 tools/convert_marnet.py marnet_plus_20km.gpkg data/marnet20.srn`.

If you want the library without this data, build with `default-features = false` and load your own network with `Network::from_bytes`.
