# Changelog

## 0.4.0 - 2026-12-14

### Removed

- The four IMGW services (measurement network, meteorological and hydrological observations,
  natural hazard zones): imgw.isok.gov.pl answers HTTP 503 to every request. Rebuilding the
  catalogue with `tools/services.py` brings them back when the host answers again.

### RustGIS 0.10.0

- The plugin needs RustGIS 0.10.0 or newer, and `minRustgisVersion` says so.
- **Relief presets** (`dem-style`, `dem`, `dem-evr`, `dem-nmpt`, `dem-panel*` and the WCS
  coverages): a `preset` parameter, or the panel's new **Relief preset** dropdown, shades the model
  with RustGIS's own tuned light (`raster.reliefPreset`): plain, rollingHills, alpine, softPrint,
  classic or coastalEscarpment. No preset leaves the look in charge, as before, and the choice is
  kept in the host's settings like the rest of the panel.
- **Layer credits**: a GUGiK raster the plugin adds (an elevation model or a WCS coverage) carries
  `GUGiK · geoportal.gov.pl` as its credit, so the map's credit line and every export name the
  source (`layer.credit`).
- **Exact boundary coordinates**: the temporary boundary of Clip to layer is copied in the layer's
  own coordinate system (`host.features` with `crs: layer`; `host.addLayer` reads the `crs` member
  back), so a selected PL-1992 boundary is no longer rounded through WGS 84.
- **Layers read in place**: a whole-layer read of a layer RustGIS reads in place (`streamed`) is
  refused with a message that names it, because only its last view is in memory; a selection on it
  is still read.
### Speed and efficiency

- **County download**: the run remembers which WFS version a service takes, so a 1.1-only
  service no longer pays a refused 2.0.0 request for every page, and a dropped page is retried
  once and counted instead of ending the run; the answer carries `failed` and `first_error`.
- **GML**: every downloader parses its pages as a stream (county EGiB and PRG too), so a 42 MB
  page never becomes a whole element tree; an element name is copied once, an element's
  attributes are walked once, a ring keeps no second vector of every number, a multi-line
  member parses its coordinates once, and `featureMembers` reads the same in both readers. The
  tree reader stays as the stream's test reference.
- **Host round trips**: a command reads the layer list once instead of three to five times (the
  area commands, Clip to layer), a host answer is taken instead of copied, and the panel's map
  and unit trees are built once per process.
- **Settings**: the file is read once per process, not five or six times per command.
- **CSV lookups**: the address geocoder and the parcel checker send four requests at a time and
  keep the row order. Measured on 2026-12-10, six rows each: 0.6 s for UUG, 1.2 s for ULDK.
- **Downloads**: a refused HTTP status is not retried (a 404 answers the same again).
- **Register**: a repeated service id takes a suffix, so the nine services the panel silently
  dropped are listed, and each address is reachable by its own id.
- Clear cache says why when the stored answers or the models cannot be removed, and a cache file
  written only in part is dropped instead of being read as a short document next time.
- Smaller ones: the area box is folded while walking a shape, the register update moves its
  answer instead of copying it, a search with no text filter builds no lowercase name per entry,
  the boundary filter counts the rows it added instead of listing the map again, the six URL
  encoders share one hex escaper instead of a string per escaped byte, and a failed page or style
  now says why in the answer.
## 0.3.1 - 2026-11-28

### Changed

- A tool run over the confirm mark answers with the size, the mark and the tick instead of
  failing. A run that stops before its first byte is not an error, and the registry's smoke test
  counts a refused tool as a failure.
- The model download tool answers when the centre of the area is outside Poland, instead of
  sizing a world box whose width saturated at 4 294 967 295 m (1.67e9 GB).
- The model download tool holds the command's 250 000-cell ceiling and names the cell that fits.

## 0.3.0 - 2026-11-28

### RustGIS 0.8.0

- The plugin needs RustGIS 0.8.0 or newer, and `minRustgisVersion` says so.
- **Zonal statistics** (`statystyki`): a raster's values under a polygon layer, one column per
  statistic. The dialog picks the zones, the raster and the statistic; a script passes
  `{"polygons": "Działki", "raster": "Teren KRON86", "stats": "mean,min,max"}`. The engine reads both
  layers in their own coordinate systems, so PL-1992 metres stay metres.
- One area command instead of two: `obszar-json` takes the panel's pick
  (`{"panel": {"ramka": {"bbox": [...]}}}`) and a script's `bbox` or `geojson`. `obszar-ramka` goes,
  and the panel's pick runs `obszar-json`. The freed slot carries `statystyki`, so the tab still has
  256 commands.
- The package's tool parameter limit follows the host: 64 instead of 32.
- **Clip to layer** and **Save GeoPackage** declare dialog forms: the layer, the boundary and the
  table are picked from lists instead of typed, and the save path is asked for. The table field is
  new in 0.8.0.
- A parcel layer keeps PL-1992: `parcel`, `dzialka-id` and the CSV check add it with its own
  coordinate system, so the geometry stays in metres. Measured on 2026-11-22 with parcel
  `306401_1.0001.14/4`: the exported Shapefile reports `EPSG:2180`, and `statystyki` over it and a
  PL-1992 model answers mean, min and max with no conversion.
- An EVRF2007 or NMPT command no longer fetches a grid: a command has no progress and no Cancel, so
  the window waits for the whole fetch. A grid that is not stored answers with Download a grid
  model's name; that tool fetches it in the background, and the button then adds it. Measured on
  2026-11-22: a 2.7 MB fetch at 10 m held the window for about a minute, and 4 172 850 cells (a 14.9
  by 7.0 km box at 5 m) held it past two minutes until the host stopped the run.
- A stored grid above 250 000 cells stops too, and names the cell that fits, or the KRON86 terrain.

### RustGIS 0.7.0

- The plugin needs RustGIS 0.7.0 or newer, and `minRustgisVersion` says so: it now uses picks,
  dropdowns and command dialogs, which 0.6.0 ignores or refuses.
- The area comes from a box dragged with the panel's pick: `obszar-ramka` reads the degrees RustGIS
  answers and writes the area at once. `obszar-prostokat` and `obszar-przejmij` go with the graphics
  layer they moved, so no command looks for a pending drag any more.
- The three panel buttons run `dem-panel`, `dem-panel-evr` and `dem-panel-nmpt`, which declare no
  form. RustGIS 0.7.0 opens a dialog on a panel button too, so the one-click buttons needed commands
  of their own.
- The dialog forms of `dem`, the WCS coverages and the county commands open now, so a ribbon click
  offers Area, Cell size, Look, 3D terrain and Terrain scale.
- The panel's Model look is a dropdown of `colours`, `classes` and `shading` instead of a 0 to 2
  slider, so the pane and the dialog name the same three looks.
- `geokoduj`, `dzialka-id` and `zrodla` declare dialog forms, and the Lookup menu offers the first
  two: a person types an address or a parcel id instead of getting the example.
- A panel model button counts as a configured run, so it asks only above the mark. A button carries
  no value of its own, so the earlier check never matched and every panel click asked first.

### Added

- **Add service by URL** (`dodaj-usluge`) adds one layer of a WMS or one type of a WFS from an
  address the catalogues do not hold, with a dialog form for the kind, the address, the layer or
  type and a name. A WFS takes the features on screen, so a whole type is never pulled by accident.
- A LIDAR sheet index is one of the datasets the sheet tool lists and adds (`pobierz-skorowidz-inne`),
  and the app reads the `.laz` tiles it names: measured 2026-11-16, a LIDAR index over the test area
  answered 4 features, and a LAS file read as a point cloud of 6 features in place a view at a time.
- The Elevation group carries a **Download a grid model** tool: it fetches an EVRF2007 terrain or an
  NMPT surface grid in the background, with progress and Cancel, into the cache under the name the
  model's button reads. The button then adds it at once, so a 207 MB surface grid no longer holds
  the window for a minute, and a grid too big for a command's 120 seconds now lands at all.
- The panel's choices (Confirm above, the clip tick, Cell, Model look, 3D terrain and Terrain scale)
  live in RustGIS's own plugin settings (`host.settings`), so an update keeps them and an uninstall
  erases them. The state command hands them back to the widgets, and every command mirrors them into
  the cache, which is where a tool reads them.
- A download estimated over the confirm mark (300 MB by default) stops before its first byte and names
  the size, the mark and the form's Allow large downloads tick.
- A command has no form tick, so the elevation model, a WCS coverage and a typed unit download ask
  for a second press within two minutes.
- The sheet tool carries the confirm tick its refusal names, so a run over the mark can proceed.
- The elevation model's resolution, look, 3D terrain and scale sit in the panel, and the three model
  commands follow them. The cell is a **Cell (m)** dropdown (1, 5, 10 or 25), and a run may name any
  whole number of metres up to 50: the service resamples to the cell in the address. Measured
  2026-11-16, one box is 492 × 459 cells at 1 m and 20 × 18 at 25 m.
- A ribbon click on a model button asks first, naming the area and the size; a run with parameters
  skips the ask.
- The WCS coverages, `dzialki-powiat`, `rejestr-pobierz`, `pobierz-typ`, `bdot500` and `gesut`
  declare dialog forms.

### Changed

- A county download and a register download page four requests at a time, as the dataset tools
  already did, and the type list and the schema come from the cache instead of a fresh wait. Measured
  against a local WFS stub holding 9 000 parcels: 5.39 s and 15 requests before, 1.82 s and 11
  requests after. A service at GUGiK's measured 1.6 s a request gains more, since the wait is what
  overlaps.
- The confirm mark starts at 300 MB, so a 207 MB surface model runs without a press, and the tick's
  label no longer names a size it would outgrow.
- The three model buttons sit on the ribbon in the Elevation group; the Model menu is gone.
- The panel's size limit and its standing Download even if large tick are one Confirm above (MB)
  slider, asking at 300 MB by default.
- The elevation, WCS and county commands take the area from a named layer, the area layer or a
  selection. A bare active layer no longer counts.

### Fixed

- The 5 m elevation model is 5 m. `WIDTH` and `HEIGHT` are pixel counts to this WCS, so sending the
  box in metres overrode `RESX` and answered a 1 m grid at the coarse cell's name. Measured
  2026-11-16: `RESX=5` alone gives `ncols 98`, `dx 5.02`; `WIDTH=492&RESX=5` gives `ncols 492`,
  `dx 0.99`. A 5 m grid is now 25 times smaller, and its size estimate matches what the service
  sends.
- A GeoServer view without a primary key pages with a sort on its id attribute, so the county
  download answers where it refused before.
- A confirmed run stops at the ceiling or the mark, whichever is higher, and the message names that
  number, so the 256 MB figure no longer contradicts a raised mark.

### Removed

- The per-run Size limit (MB) field, and the panel's standing confirm tick.
- The feature cap and its No feature ceiling tick: the byte budget bounds every run, so a layer of
  small features now takes as many as fit. The register commands lose their `limit` field too.

## 0.2.1 - 2026-11-11

### Changed

- The pre-download count and the byte limit warn and keep what fits; the run returns the partial layer.
- The tool box clamps to the area the services hold; a box clear of Poland stops with the reason.
- `max_span` is gone from the layer catalogue and from its answer.

### Fixed

- A clamped box drops the world polygon filter, which the Polish services answer with no feature.

## 0.2.0 - 2026-11-10

### Added

- The 8 GUGiK WCS coverages and `dodaj-wcs` for any GetCoverage URL.
- `wmts`: a GetTile template or a capabilities URL; a bare click adds the national ortho.
- `bdot500` and `gesut`: the county commands read the panel unit or the view.
- The pre-download count: a run over the feature cap refuses and names both ticks.
- The register: the 50 000 feature cap and the axis retry.
- The area box placement and the KINR and Osnowa flags.

### Changed

- The tool forms pick a common dataset by default; the numeric fields read floats and integers.
- The GeoPackage save needs an explicit path; the button left the ribbon.
- The byte limit: 0 means no limit; the ceiling is 256 MB.

### Fixed

- A dropped page or cell retries once, so the country download returns all 2 479 gminy.
- The feature-cap message fires only when the cap cuts the run.
- The 32 tile-layer limit names the fix.
- The empty area, the clip, the rectangle and the off-Poland answers name the next step.
- The sheet tool keeps only the controls it reads.

## 0.1.4 - 2026-11-09

- The unit tree, the typed download in one call, ten WMS menus and the bounded register update.

## 0.1.1 - 2026-11-08

- One menu level in the WMS group, so the registry accepts the tab.

## 0.1.0 - 2026-11-08

- The first release: the national raster overlays and WFS layers, the county EGiB, the register, the elevation, and the ULDK, UUG and NMT lookups.
