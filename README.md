# Polish Geodata for RustGIS

One tab for Polish public geodata: 112 raster overlays, 8 WCS coverages, and the national vector data
downloaded as editable layers.

| What it gives you | Detail |
| --- | --- |
| Raster overlays | 112 WMS: orthophoto, BDOT10k, parcels, addresses, boundaries, place names, historical maps, geology, protected areas, Wody Polskie, Cartomatic |
| WCS coverages | 8 GUGiK coverages: three orthophoto series and five terrain or surface models, as a raster of the area |
| Vector download | 106 WFS datasets and 162 sheet indexes, as layers with progress and Cancel |
| Protected areas | 15 GDOŚ types: national parks, reserves, Natura 2000, landscape parks |
| County parcels | `dzialki-powiat`: the county's own EGiB, paged four requests at a time into one layer, bounded by bytes |
| Any register service | `rejestr-pobierz`: a WFS from the register by id, one bounded request per type |
| Service register | 3 296 proved addresses, 1 742 WMS from 570 institutions and 1 554 WFS, with an update tool |
| Area | from the view, a box, a GeoJSON shape, or a gmina, powiat, voivodeship, obręb or city |
| Clip | any layer to a boundary, in the panel or in the same run with `przytnij` |
| Elevation | three 1 m models, three looks, 3D terrain with a vertical scale, zonal statistics of a model |
| Lookups | parcel by identifier or point, address and reverse address, height, obręb lists, CSV runs |
| Agent ready | 256 commands, 16 tools, every command declaring its arguments, a skill for the assistant |

![The Polish Geodata tab](assets/ribbon-pl.png)

Eight groups hold the tab: basemaps, area, tools, WMS overlays, WCS coverages, downloads, elevation
and lookups. Data names stay as they are published, so the tab reads the same in either language.

![The same tab in English](assets/tab-en.png)

The same tab in English, zoomed to Poland: ten WMS menus, the downloads, the elevation models and the
lookups sit in two rows.

![The Orthophoto and DEM menu](assets/wms-en.png)

One menu holds nineteen overlays: hillshade, difference models, the orthophoto series, POLSA land
cover for seven years, hipsometry and NDVI. One click adds a layer, a second click removes it.

![The Datasets menu](assets/downloads-en.png)

Every download entry opens a background run with progress and a Cancel button.

![The Model menu](assets/elevation-en.png)

The elevation models come from the area you point at: three 1 m models, a look switch and a 3D
terrain with a vertical scale.

![The Lookup menu](assets/lookups-en.png)

Parcel, address, height and the register's service search sit in the lookups.

![The Register menu](assets/register-en.png)

The register menu carries six proved services: GIOŚ noise, air and groundwater, and the EGiB of
Poznań, Wrocław and Warsaw.

![Parcels from a county with the attribute table](assets/attributes-en.png)

The county EGiB arrives as a vector layer: 4 000 parcels of Częstochowa with their identifiers,
names and obręb codes, ready to select, clip and export.

## Install

- **From a package:** install `polish-geodata-0.2.1.rgplugin` through **Plugins › Plugin Manager ›
  Install from file**.
- **From a folder:** point at `dist\polish-geodata` through **Plugins › Plugin Manager › Settings ›
  Add Plugin Folder…**.
- **Without installing:**

```powershell
rustgis-cli run --plugin .\dist\polish-geodata --sample --cmd 'plugin:polish-geodata/obszar-widok={}'
```

The plugin is one static `.exe` that RustGIS starts on each call. It needs no Python and no GDAL.
RustGIS 0.5.0 or newer.

## The tab

| Group | What it holds |
| --- | --- |
| **Basemaps** | 4 raster maps, 4 vector overlays and any WMTS: orthophoto, BDOT10k, parcels, addresses, boundaries |
| **Area** | area from the view, draw, cancel, remove; the panel picks a box |
| **Tools** | the panel and the clip to a boundary |
| **WMS overlays** | eleven menus: GUGiK (76 through three menus), historical maps (11), PIG geology (11), institutions and heritage (17), Wody Polskie (32), Cartomatic (45 through two menus), Register (6), County data (BDOT500, GESUT) |
| **WCS (coverage)** | eight coverages through two menus: three orthophoto series, five terrain and surface models |
| **Downloads** | seven WFS tools, four package tools, protected areas (GDOŚ), the county EGiB, any register WFS |
| **Elevation** | three elevation models, a look switch, 3D terrain and its switch off, statistics over zones |
| **Lookups** | parcel, address, height, find a service, update the register, obręby, the view's register |

One rule holds the tab together: **a command shows something at once, a tool downloads in the
background**, with progress and a Cancel button. The exception is the elevation and WCS commands,
because a tool cannot add a raster layer.

Every download lands as a layer you can select, clip, style and export. A WFS filter returns whole
features that touch the area, so the clip is what cuts them to the boundary.

## Area

Every download needs an area layer. Four buttons and one panel pick make one, and three commands
set it from a script:

| Button | What it does |
| --- | --- |
| **Area from the view** | saves the current view as the area, exactly what you see |
| **Draw area** | draws a polygon, and the download follows the shape |
| **Cancel** | drops the drawing tool and leaves the map in Explore |
| **Remove area** | starts from an empty layer |
| **Area from a box** (panel) | drags a box on the map, and the box becomes the area |

The panel's pick asks RustGIS 0.8.0 for a place on the map, so the plugin never reads a graphics
layer. One drag writes the degrees into the area layer as they are, and nothing waits for the next
command to collect them.

A person picks a unit in the panel: **Tools › Polish Geodata** opens the pane, and its
**Administrative unit** tree holds 16 voivodeships, 380 powiaty and 2 479 gminy with search. Choosing a
node sets the area from PRG, and a script passes `przytnij` to cut a layer in the same run.

| Command | What it takes |
| --- | --- |
| `obszar-json` | a drag on the map through the panel's pick (`{"panel": {"ramka": {"bbox": [west, south, east, north]}}}`), or `{"bbox": [west, south, east, north]}`, or `{"geojson": <Feature>}` |
| `obszar-jednostka` | `{"nazwa": "Poznań", "poziom": "gmina"}` and optional `przytnij` |
| `obreby` | `{"teryt": "306401_1"}`, the obręby a unit publishes |
| `obszar-drzewo` | `{"unit": "1416"}`: the code the panel's tree gives, for a script |
| `pobierz-typ` | `{"dane": "Punkty adresowe", "unit": "1464011"}`: one call, the unit sets the area, the type downloads and the layer comes cut to the unit |
| `obszar-dodaj` | a script only: keeps the current area as Area 1, Area 2, or takes `{"nazwa": "Gmina A", "bbox": […]}` |

`poziom` accepts `gmina`, `powiat`, `wojewodztwo`, `obreb` or `miasto`. A city that PRG lists only
as a gmina falls back to its gmina boundary. `przytnij` cuts a named layer to that unit in the same
run, so one call gives a layer already clipped to the boundary.

The plugin never guesses an area from the active layer. A drawn polygon becomes a rectangle for the
elevation model, and the message says which.

## Downloads

Six tools take WFS data by dataset: 106 map datasets and 162 sheet indexes. GDOŚ adds 15 protected
area types. Four package tools put a sheet index on the map and fetch the files its features point
at.

A server the catalogues do not list goes in through **Add service by URL** in the WMS group's
Register menu: pick `wms` for an overlay or `wfs` for features, give the service address, the layer or
type, and a name. A WFS takes the features on screen, so a whole county-sized type never downloads by
accident.

A service behind a key or a password does not go through that command, and cannot: RustGIS refuses a
plugin a saved web-service login, with `plugins can't use a saved web-service connection's login`.
Make the connection in **Home › Add › Data Sources › New Connection** (`basic`, an API key header or
an API key query parameter), log in once with `connection.login`, and add the layer from Add Service;
the layer then reads through that login. The plugin's own downloads reach only public addresses.

| Limit | Value |
| --- | --- |
| Confirm mark | 300 MB by default, the panel slider sets 5 to 500 MB |
| Hard ceiling | 256 MB, or the mark when that is higher, with the confirmation tick |
| One command | 30 MB, because the window waits for it and the host stops it at 120 s |

A command fetches at most 30 MB. A bigger run belongs to a tool, which fetches in the background with
progress and Cancel: a country run of gminy in **Administrative boundaries** answers with its tool's
name instead of holding the window for a minute (measured 2026-11-22: 2 479 gminy, 59 s). A tool keeps
the full ceiling.

A run estimated over the mark stops before its first page. The answer names the size, the mark and
the form's **Allow large downloads** tick, and the rerun with the tick downloads. The estimate
comes from the service's own count and one sampled page, so the number is the service's weight, not
a guess from the area. A confirmed run stops at the ceiling, which is 256 MB or the mark when that
is higher, and the notice says where it stopped. The mark, the clip tick and the model widgets live in
RustGIS's own plugin settings, so an update of the plugin keeps them and an uninstall erases them. There
is no feature cap: the bytes bound every run, so a layer of small features takes as many as fit. A
city's parcels weigh about 9 MB, measured on Warsaw: 5 248 parcels. An area the service counts at
zero stops before the first page. Only addresses, streets, parcels and buildings keep a small box;
every other layer downloads over a whole voivodeship or wider.

The tool form carries **Allow large downloads**. The tick raises a run to the 256 MB ceiling; the
panel's mark sets when the tick is asked. A whole-country run of `Granice gmin` at the tick is
2 479 gminy, 109 MB decompressed, in 34 seconds.

A command has no form to tick, so the elevation model, a WCS coverage, a typed unit download and the
county parcels ask for a second press of the same button within two minutes. The elevation model and
the WCS coverage name their size first; a typed unit weighs the service's count before it fetches.
A county run stops at the byte budget, and a second press finishes it.

The WFS filter returns whole features that touch the area. **Clip to layer** cuts them with the
built-in Clip and replaces the layer with the result. A ribbon click opens a dialog: **Layer** is the
one to cut, **Boundary** is what it is cut to. Leave both empty to cut the active layer to the
panel's boundary, then to the area layer.

The panel's **Clip the download to the unit boundary** checkbox is on by default: a typed download
follows the unit's shape. Turn it off to keep the whole bounding box, and the run says so.

**The elevation model: cell, look and terrain.** The panel carries **Cell (m)** (1, 5, 10 or 25),
**Model look** (Colours, Classes or Shading), **3D terrain** and **Terrain scale** (0 to 20); the three
model buttons follow those values, and a parameter overrides one for a single run:
`{"rozdzielczosc": 10, "look": "shading", "terrain": false, "exaggeration": 2}`. Any whole number of
metres up to 50 works, because the service resamples to the cell the address names. Three buttons under
the controls, **Add terrain KRON86**, **Add terrain EVRF2007** and **Add surface NMPT**, run the model
with those values in one click. One cell per five metres
shrinks the payload twenty-five times: the same Poznań box is 1 393 × 1 152 cells and 31.4 MB at 1 m,
278 × 230 cells and 4.3 MB at 5 m. The GeoTIFF product (NMT in PL-KRON86-NH) passes through the host's own
download, so the window stays free; the ASCII products (PL-EVRF2007-NH and NMPT) come through the plugin
and hold the window for the length of the transfer, which the 5 m switch shortens from about sixteen
seconds to about two. A ribbon click carries no options, so it asks first: the message names the area it
would read and the size, and the same button within two minutes downloads. Run the command with
parameters to skip that ask. The three commands also declare a dialog form, which a RustGIS release with
command forms opens on the click, with its Run downloading.

**Administrative boundaries, the guided way.** The Downloads group carries **Administrative boundaries**, a
tool form: **Level**, **Voivodeship** as a dropdown of 16, **Powiat or gmina**, a name filter and the
confirm tick. The host
allows 64 choices in a dropdown, so the 380 powiaty and 2 479 gminy cannot be a list there. Leave **Powiat or
gmina** empty and the unit you picked in the panel's **Administrative unit** tree is used, where all 2 900 have
live search; a name or a TERYT code also works.

| Level | Scope | Call | Rows |
| --- | --- | --- | --- |
| Voivodeships | whole country | `{"poziom": "wojewodztwa", "zakres": "kraj"}` | 16 |
| One voivodeship | a code | `{"poziom": "wojewodztwa", "zakres": "1464011"}` | 1 |
| Powiaty | whole country | `{"poziom": "powiaty", "zakres": "kraj"}` | 380 |
| Powiaty of a voivodeship | a code | `{"poziom": "powiaty", "zakres": "14"}` | 42 |
| One powiat | a code | `{"poziom": "powiaty", "zakres": "1416"}` | 1 |
| Gminy of a voivodeship | a code | `{"poziom": "gminy", "zakres": "14"}` | 314 |
| Gminy of a powiat | a code | `{"poziom": "gminy", "zakres": "1416"}` | 11 |
| One gmina | a code | `{"poziom": "gminy", "zakres": "1464011"}` | 1 |

The name filter runs **on the service**, not after the download, so it is complete however large the
level is: `{"poziom": "gminy", "zakres": "kraj", "filtr": "między"}` answers 7 gminy from
1 MB instead of scanning the country. Polish letters work, and a plain `miedzy` reaches `między` because
four case spellings and the accented readings are all tried. A scope fragment that fits several units
answers with the matches and their codes instead of guessing.

**One call, one typed layer.** `pobierz-typ {"dane": "Punkty adresowe", "unit": "1464011"}` reads the
unit boundary from PRG, sets it as the area, downloads that dataset and cuts the layer to the unit.
Measured: 688 address points for gmina Siedlce, 21 gminy for powiat ostrowski. The cut keeps a
neighbour that touches the boundary when the service had to answer from the box, so treat the count
of a boundary dataset as an upper bound and clip again when it matters.

**Batch over several areas.** The command `obszar-dodaj` keeps the current area as Area 1, then Area 2,
and one download runs over all of them: `gp.batch {"tool": "plugin:polish-geodata/pobierz-granice", "inputs": ["Gmina A", "Gmina B"],
"params": {"dane": "A03_Granice_gmin"}}` adds one layer per area, in one background run with progress
and Cancel.

`rejestr-pobierz` reads any WFS the register lists: name the register id and optionally the types,
and one bounded, paged request per type comes back as a layer. `dzialki-powiat` is the same idea for
the county EGiB, with ULDK naming the county and the register giving its address.

## Elevation

Three models from GUGiK at 1 m: terrain in PL-EVRF2007-NH, surface in PL-KRON86-NH, and a model of
the whole country. A model becomes the 3D scene's ground with `map.terrain`, and the vertical scale
is set by `exaggeration` from 0 to 20. The look is `colours`, `classes` or `shading`. **Terrain 3D
off** takes the model off the ground again.

Each model command declares a dialog form, so a ribbon click opens Area, Cell size, Look, 3D terrain
and Terrain scale, and RustGIS 0.8.0 fills them from the form. The panel's three Add buttons run
`dem-panel`, `dem-panel-evr` and `dem-panel-nmpt` instead: those declare no form, so one click adds
the model with the look, terrain and scale the pane shows. The pane's **Model look** is a dropdown
of the three looks.

### Statistics over zones

`statystyki` puts the model's numbers under a polygon layer: mean, minimum, maximum, sum, count or
the standard deviation of every zone, one column per statistic. The dialog picks the zones, the
raster and the statistic; a script passes `{"polygons": "Działki", "raster": "Teren KRON86",
"stats": "mean,min,max"}`.

The engine reads both layers in their own coordinate systems, so a PL-1992 parcel layer and a
PL-1992 model rise in metres with no conversion in the plugin. A county of parcels answers in one
run. The layer arrives as `<zones>_ZonalStats` with the model's name under each column, such as
`grid_mean`.

A click that names no option counts cells, MB and seconds and downloads nothing; the second press,
within 120 s, downloads. A dialog's Run and a panel button name the settings, so only a grid above
the mark asks there. A grid already in the cache needs no press at all.

A big grid takes minutes, and a command has no progress or Cancel, so the EVRF2007 and NMPT buttons
never fetch. **Download a grid model** in the Elevation group fetches the grid in the background, with
progress and Cancel, and writes it into the cache under the name the model's button looks for; the
button then adds the stored grid at once. A grid that is not stored answers with the tool's name.
Only the EVRF2007 terrain and the NMPT surface need this: the KRON86 terrain arrives as a GeoTIFF
through the app's own download, so it never holds the window.

One click adds at most 250 000 cells of the ASCII grids, because the window waits for the whole add.
A bigger run stops before the first byte and names the cell that fits: a 14.9 by 7.0 km box at 5 m is
4 172 850 cells, and 21 m brings it under the cap. The dialog keeps the other fields, so one click on
**Run** with the coarser cell is enough. The KRON86 terrain has no such limit.

## Coverages (WCS)

Eight GUGiK coverages arrive as a raster of the area: three orthophoto series and five terrain or
surface models. These are the service's own products, so the cell follows the area instead of a
fixed 1 m. One click may hold the window for 12 s, and the plugin picks the finest cell whose
transfer fits that budget at the measured speed.

| Command | Coverage | Format |
| --- | --- | --- |
| `wcs-orto-standard` | `Orthoimagery_StandardResolution` | GeoTIFF |
| `wcs-orto-hi-res` | `Orthoimagery_High_Resolution` | GeoTIFF |
| `wcs-orto-true` | `True_Orthoimagery` | GeoTIFF |
| `wcs-nmt-kron86` | `DTM_PL-KRON86-NH` | ASCII grid |
| `wcs-nmt-evrf2007` | `DTM_PL-EVRF2007-NH` | ASCII grid |
| `wcs-nmt-kron86-tiff` | `DTM_PL-KRON86-NH_TIFF` | GeoTIFF |
| `wcs-nmpt-kron86` | `DSM_PL-KRON86-NH` | ASCII grid |
| `wcs-nmpt-evrf2007` | `DSM_PL-EVRF2007-NH` | ASCII grid |

Every coverage needs an area: a selection on the active layer or the drawn area layer, as the
elevation model does. An area whose centre is outside the coverage's own bounds
is refused, and the message names those bounds. `rozdzielczosc` asks for a coarser cell in metres,
for example `{"service": "Ortofoto hi-res (WCS)", "rozdzielczosc": 0.5}`. Each coverage command
declares a dialog form with Area, Cell size and, for the height models, Look. A finer cell than the
budget allows is refused with the cell that fits, so a whole-voivodeship 1 m model never starts.

An orthophoto lands as it is. A height model gets a look: `colours` by default, `classes` or
`shading` with `look`. The GeoTIFF coverages pass through the app's own download, so the window
keeps running. An ASCII grid comes through the plugin, which converts it once into a float32 GeoTIFF
with EPSG:2180 embedded and adds that. The app then reads a raster about nine times faster than the
text, and the cache holds 4.9 MB instead of 28. A grid with a no-data value stays text, with its
`.prj`. A second add of the same box reads the GeoTIFF and skips the download.

Measured on 2026-11-10: a 1 km box of the GeoTIFF terrain model is 4096 × 4096 cells, 67 MB and
11 s. The same box as an ASCII grid is 1 107 × 1 107 cells, 24 MB and 12 s, because the text costs
19.6 bytes a cell against four. A 1.2M-cell grid parses in 0.18 s; its 4.9 MB GeoTIFF reads in
0.02 s.

## Register of services

`data/eziudp.json` carries 3 296 addresses. Each one answered a real request when the register was
built: 1 742 WMS from 570 institutions and 1 554 WFS. Three roads to them:

- **Panel, Mapa tree, Register EZiUDP root:** an institution, then its WMS. A click adds the service
  as an overlay.
- **Ribbon, Register menu:** six services the catalogue does not hold, all proved: GIOŚ (noise, air,
  groundwater) and the EGiB of Poznań, Wrocław and Warsaw.
- **Command `zrodla`:** searches by dataset name, institution and TERYT, WFS included, and
  `{"dodaj": "<id>"}` adds one service.
- **Command `rejestr-widok`:** narrows the register to the county under the map view, so a search
  starts where the map is.
- The county commands declare dialog forms too: **Parcels from the county** takes Area and Types,
  **Download from the register** adds a Register id, and **Typed download** takes Dataset and Unit.
- A county service that pages only with a manual sort gets one: the plugin reads the type's attributes
  and sorts by the id, so a GeoServer view without a primary key answers instead of refusing.
- **Commands `bdot500` and `gesut`:** the gmina or county chosen in the panel, a code you pass, or
  under the view, one click. The command takes the most specific register service: the gmina's, then
  the county's, then the national K-GESUT. A unit with only a WFS is read from its own service,
  bounded by the byte budget.
- **Tool Download from the register > Level crossings:** the ten level-crossing services, PKP PLK
  included, under one picker.

The tool **Update register** reads the EZiUDP register again. It checks only the addresses the file
does not hold, and writes the result outside the package. The command `eziudp` asks the live register
and demands a filter, because the whole register is 9 MB.

Wody Polskie: `wody-warstwy` lists a service's layers with their titles, and the `warstwa` parameter
puts one layer on the map instead of all of them.

## Lookups

| Command or tool | Service | What it answers |
| --- | --- | --- |
| `geokoduj` | UUG | point, street, number and postcode for an address |
| `adres-odwrotnie` | UUG | the address under the map centre or under `lon`, `lat` |
| `wysokosc` | NMT | the height in PL-KRON86-NH at a point |
| `dzialka-id` | ULDK | the parcel boundary for an identifier |
| `parcel` | ULDK | the parcel under the map centre |
| **Geocode a CSV** (tool) | UUG | a point layer from a CSV, with a count of the misses |
| **Check parcels from a CSV** (tool) | ULDK | a parcel layer from a CSV, with a count of the misses |

A parcel layer keeps PL-1992, the system ULDK answers in: RustGIS 0.8.0 stores it as it came, so the
geometry stays in metres. A statistics run over it and a terrain model in PL-1992 needs no
conversion, and the exported Shapefile says EPSG:2180 in its `.prj`.

## For agents

```text
run_command  plugin:polish-geodata/katalog   {}
run_command  plugin:polish-geodata/zrodla    {"instytucja": "GIOŚ", "rodzaj": "wms"}
run_command  plugin:polish-geodata/mapa      {"panel": {"mapa": "v:bdot"}}
run_command  plugin:polish-geodata/wcs-orto-hi-res  {"service": "Ortofoto hi-res (WCS)", "rozdzielczosc": 1}
run_tool     plugin:polish-geodata/pobierz-granice  {"dane": "A03_Granice_gmin", "obszar": "Obszar pobierania"}
```

Every command declares its arguments in `params`, so `rustgis-cli commands` and the assistant see
them without reading code. `katalog` lists every service, dataset and identifier, so an agent does
not read the manifest.

The package carries `skills/polish-geodata/SKILL.md`. The assistant in RustGIS knows the area
commands, the limits and the download tools while the plugin is on.

## Limits

- A download has no feature cap: the bytes bound it. A run estimated over the confirm mark stops before its first page, with the mark at 300 MB and the confirmed run at 300 MB.
- A WCS coverage at a cell finer than its 12 s budget allows is refused; the message names the cell that fits.
- The clip cuts by the boundary's polygons. A download filter carries up to four of the area's
  rings; a shape with more narrows to its box and says so.
- Wody Polskie commands put all of a service's layers on the map unless `warstwa` names one.
- A county may publish several WFS addresses. The county EGiB command tries each before it refuses.
- GUGiK's WFS answers GML only. The plugin converts it locally to GeoJSON, streamed.
- No geodatabases from dane.gov.pl. The package tools take what the sheet index's `url_do_pobrania`
  points at.
- LIDAR tiles arrive as `.laz`, which the app reads as a point cloud in place, a view at a time. A
  sheet index for one year (2010 to 2026, and 2018 and 2019 in both datums) is a dataset the sheet
  tool lists; the package tool then downloads the tiles it names, and Add Data puts a tile on the
  map. Bulk-adding a downloaded folder is the one step left to a command.
- An empty area stops before the first request, which saves a page.

## Repository

| Path | What it is |
| --- | --- |
| `src/` | the plugin, one module per subject |
| `data/` | the catalogues: services, WFS datasets, WCS coverages, Wody, Cartomatic, GDOŚ, PIG, register, ribbon |
| `tools/` | the builders that prove every address written to `data/`, plus the fuzzer |
| `packaging/` | the packager in Rust, which writes `.rgplugin` |
| `plugin.json` | generated from `data/` and `tools/manifest.base.json` |

`plugin.json` carries 256 commands, 16 tools and 326 Polish translations. It is generated, so change
`tools/manifest.base.json`.

```powershell
python tools/manifest.py            # writes plugin.json
python tools/manifest.py --check    # exits 1 when plugin.json is stale
```

## Build

```powershell
cargo test
cargo build --release
cargo run --release -p package -- --allow-missing
python tools/fuzz.py --cases 12 --seed 1 --report D:/Scratch/fuzz.json
```

The packager writes `dist\polish-geodata\` (the folder for the plugin manager),
`dist\polish-geodata-0.2.1.rgplugin` and `dist\polish-geodata.json` (the registry entry). The
archive is deterministic: two runs on the same binaries give the same SHA-256.

`tools/fuzz.py` runs real downloads with a seed and a timeout, so the same run gives the same cases.
It sorts each case into OK, REFUSED, TIMEOUT or CRASH, and prints what the run says about the
download path. `tools/probe.py` checks every catalogue address against a real tile, and
`tools/smoke.py` runs every command over the app's MCP session.

## Languages

English is the base, Polish the translation, and every other language code answers in English.
Interface text lives in `i18n.pl`, runtime messages in `src/text.rs`, both complete. The build stops
when an interface string has no Polish version, or when a Polish line matches no string. Data names
stay as published, so "Działki" and "GIOŚ: hałas" read the same in both languages.

## Sources

Data comes from GUGiK ([geoportal.gov.pl](https://www.geoportal.gov.pl)), GDOŚ, PIG, Wody Polskie
and Cartomatic. Every layer carries its institution as attribution. The plugin reads public services
and sends no data through a server of ours.

Polish version: [README.pl.md](README.pl.md).
