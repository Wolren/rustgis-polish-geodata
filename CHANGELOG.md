# Changelog

## Unreleased

### Added

- A download estimated over the confirm mark (100 MB by default) stops before its first byte and names
  the size, the mark and the form's Allow large downloads (>100 MB) tick.
- A command has no form tick, so the elevation model, a WCS coverage and a typed unit download ask
  for a second press within two minutes.
- The sheet tool carries the confirm tick its refusal names, so a run over the mark can proceed.
- The elevation model's resolution, look, 3D terrain and scale sit in the panel, and the three model
  commands follow them.
- A ribbon click on a model button asks first, naming the area and the size; a run with parameters
  skips the ask.
- The three model commands declare a dialog form, which a RustGIS release with command forms opens on
  a ribbon click; 0.6.0 ignores it.
- The WCS coverages, `dzialki-powiat`, `rejestr-pobierz`, `pobierz-typ`, `bdot500` and `gesut`
  declare dialog forms too.

### Changed

- The three model buttons sit on the ribbon in the Elevation group; the Model menu is gone.
- Three panel buttons add a model with the panel's values in one click, since a command has no form.
- The panel's size limit and its standing Download even if large tick are one Confirm above (MB)
  slider, asking at 100 MB by default.
- The elevation, WCS and county commands take the area from a named layer, the area layer or a
  selection. A bare active layer no longer counts.

### Fixed

- A GeoServer view without a primary key pages with a sort on its id attribute, so the county
  download answers where it refused before.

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
