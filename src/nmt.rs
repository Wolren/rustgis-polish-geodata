//! The elevation model: one GUGiK WCS coverage of the area the user picked.
//!
//! The area never comes from the map view. It is the layer named in `area`, else the layer with a
//! selection, else the active vector layer. Its vertices go to PL-1992 whole metres, so every cell
//! is 1 m. PL-KRON86-NH travels as GeoTIFF and RustGIS downloads it on its own; the ASCII systems
//! come back through this program, which writes the `.prj` the grid needs to be placed.
//!
//! A command holds the window while it runs, so a grid over the ask mark stops at the estimate and
//! asks for a second press: GUGiK moved 99.5 MB in 50 s (measured 2026-10-27).

use crate::cache;
use crate::gk92;
use crate::host::Host;
use crate::http;
use crate::obszar;
use crate::text::{self, Lang};
use serde_json::{json, Value};
use std::io::BufRead;
use std::path::Path;

const TERRAIN_ASCII: &str =
    "https://mapy.geoportal.gov.pl/wss/service/PZGIK/NMT/GRID1/WCS/DigitalTerrainModel";
const TERRAIN_TIFF: &str =
    "https://mapy.geoportal.gov.pl/wss/service/PZGIK/NMT/GRID1/WCS/DigitalTerrainModelFormatTIFF";
const SURFACE_ASCII: &str =
    "https://mapy.geoportal.gov.pl/wss/service/PZGIK/NMPT/GRID1/WCS/DigitalSurfaceModel";

/// Bytes one cell costs on the wire: float32 GeoTIFF, and the text an ASCII grid writes.
const TIFF_BYTES: f64 = 4.0;
const ASCII_BYTES: f64 = 19.6;
/// The coarsest cell a run may ask for, in metres: beyond it a model says nothing about the ground.
const CELL_MAX: u64 = 50;
/// The most cells one click adds: the ASCII path hands the grid to the app on its window thread,
/// and 4.17 million cells held the window past two minutes (measured 2026-11-22).
const MAX_ASCII_CELLS: f64 = 250_000.0;
/// GUGiK drops a TLS connection now and then: one request in three failed this way (2026-10-27).
const ATTEMPTS: u32 = 3;
const RETRY_PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

/// Which coverage the click asks for. Each one is a ribbon entry of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The terrain model in PL-KRON86-NH, the only one GUGiK publishes as GeoTIFF.
    TerrainKron,
    /// The terrain model in PL-EVRF2007-NH, an ASCII grid of 19.6 bytes a cell.
    TerrainEvrf,
    /// The surface model, buildings and trees kept, an ASCII grid.
    SurfaceKron,
}

impl Kind {
    pub fn surface(self) -> bool {
        matches!(self, Kind::SurfaceKron)
    }

    pub fn datum(self) -> &'static str {
        match self {
            Kind::TerrainEvrf => "PL-EVRF2007-NH",
            _ => "PL-KRON86-NH",
        }
    }

    pub fn coverage(self) -> &'static str {
        match self {
            Kind::TerrainKron => "DTM_PL-KRON86-NH_TIFF",
            Kind::TerrainEvrf => "DTM_PL-EVRF2007-NH",
            Kind::SurfaceKron => "DSM_PL-KRON86-NH",
        }
    }

    fn endpoint(self) -> &'static str {
        match self {
            Kind::TerrainKron => TERRAIN_TIFF,
            Kind::TerrainEvrf => TERRAIN_ASCII,
            Kind::SurfaceKron => SURFACE_ASCII,
        }
    }

    fn tiff(self) -> bool {
        matches!(self, Kind::TerrainKron)
    }

    fn bytes_per_cell(self) -> f64 {
        if self.tiff() {
            TIFF_BYTES
        } else {
            ASCII_BYTES
        }
    }
}

/// Adds the elevation model of the area, or says what the area needs.
pub fn add(host: &mut Host, lang: Lang, request: &Value, kind: Kind) -> Result<Value, String> {
    add_asking(host, lang, request, kind, false)
}

/// Adds the model from the panel's button, which shows the settings the run uses: it never asks.
pub fn add_from_panel(
    host: &mut Host,
    lang: Lang,
    request: &Value,
    kind: Kind,
) -> Result<Value, String> {
    add_asking(host, lang, request, kind, true)
}

fn add_asking(
    host: &mut Host,
    lang: Lang,
    request: &Value,
    kind: Kind,
    panel_run: bool,
) -> Result<Value, String> {
    let cell = cell_of(request);
    let (source, features) = area(host, lang, request, text::nmt_needs_area(lang))?;
    let boxes = envelopes(&features).ok_or_else(|| text::area_no_geometry(lang, &source))?;
    if !gk92::inside_poland(
        (boxes.lon[0] + boxes.lon[2]) / 2.0,
        (boxes.lon[1] + boxes.lon[3]) / 2.0,
    ) {
        return Err(text::nmt_outside_poland(lang));
    }

    let (x0, y0, width, height) = snap(boxes.metres);
    // A coarser cell divides the payload, and the wait, by the square of its size.
    let cells = f64::from(width) * f64::from(height);
    let grid_cells = cells / f64::from(cell * cell);
    if !kind.tiff() && grid_cells > MAX_ASCII_CELLS {
        let needed = fitting_cell(width, height).filter(|needed| *needed > cell);
        return Err(text::nmt_too_many_cells(
            lang,
            grid_cells,
            (f64::from(width) / 1000.0, f64::from(height) / 1000.0),
            cell,
            needed,
            MAX_ASCII_CELLS,
            kind.datum(),
        ));
    }
    let bytes = grid_cells * kind.bytes_per_cell();
    let wanted = text::nmt_layer_name(kind.surface(), kind.datum(), cell);
    let address = url_at(kind, x0, y0, width, height, cell);
    let mut megabytes = bytes / 1e6;
    let mut pending = false;
    let mut counts = (width.div_ceil(cell), height.div_ceil(cell));
    // The box names the run, so the second press confirms this exact model, not the previous one.
    let key = format!("{}:{x0},{y0},{width}x{height}", kind.coverage());
    // A ribbon click sets no option, so it asks first; a dialog, a script or the panel's button runs.
    let configured = configured_run(panel_run, request);
    let name = if kind.tiff() {
        // The app downloads a GeoTIFF off the frame, so it may answer that the file is on its way.
        confirm_download(&key, &wanted, &source, megabytes, configured, lang)?;
        let answer = attempts(|| host.call("layer.addUrl", json!({ "url": address, "name": wanted })))?;
        pending = answer.get("pending").and_then(Value::as_bool) == Some(true);
        if pending {
            wanted.clone()
        } else {
            resolved_name(host, &wanted)
        }
    } else {
        let file = grid_file(kind, x0, y0, width, height, cell);
        let Some(stored) = file.metadata().ok() else {
            // A command waits for the whole fetch: an unstored grid goes through the background tool.
            return Err(text::nmt_grid_needs_tool(lang, &wanted, &source, megabytes));
        };
        megabytes = stored.len() as f64 / 1e6;
        // An ASCII grid carries no CRS, so the sidecar places it.
        let prj = file.with_extension("prj");
        std::fs::write(&prj, gk92::WKT)
            .map_err(|e| text::file_failed(lang, &path_text(&prj), &e.to_string()))?;
        // The grid's own header names the cells the service chose, which rounding can miss by one.
        counts = grid_counts(&file).unwrap_or(counts);
        let path = path_text(&file);
        attempts(|| host.call("layer.addData", json!({ "path": path, "name": wanted })))?;
        resolved_name(host, &wanted)
    };

    let (look, relief) = look_and_relief(request);
    // A GeoTIFF still on its way is not on the map, so there is nothing to shade yet.
    let mut heights = None;
    let mut terrain = false;
    let mut style_error = None;
    let styled = if pending {
        false
    } else {
        let shaded = apply_look(host, &name, look, relief.as_deref());
        style_error = shaded.as_ref().err().cloned();
        // Styling draws the heights; the terrain call is what lets a tilted scene stand on them.
        heights = height_range(host, &name);
        terrain = set_terrain(host, &name, request);
        shaded.is_ok()
    };
    // The map's credit line and every export name where a raster came from.
    if !pending {
        let _ = host.credit(&name, crate::catalog::ATTRIBUTION);
    }
    tidy(host, &source, boxes.lon, &features, lang)?;
    if pending {
        host.notify(&text::nmt_pending(lang, &wanted, &source));
    } else {
        host.notify(&text::nmt_added(
            lang,
            &name,
            kind.datum(),
            counts,
            megabytes,
            &source,
            look.name(),
            terrain,
            heights,
        ));
        // A model is a rectangle, so a drawn shape becomes a box, and the layer shows that box.
        if text::AREA_LAYERS.contains(&source.as_str()) && !covers_its_box(&features, boxes.lon) {
            host.notify(&text::nmt_box_note(lang, &source, boxes.lon));
        }
    }
    Ok(json!({
        "layer": name,
        "area": source,
        "coverage": kind.coverage(),
        "datum": kind.datum(),
        "format": if kind.tiff() { "GeoTIFF" } else { "ASCII grid" },
        "resolution": cell,
        "width": counts.0,
        "height": counts.1,
        "box": [x0, y0, x0 + i64::from(width), y0 + i64::from(height)],
        "megabytes": megabytes.round(),
        "styled": styled,
        "style_error": style_error,
        "pending": pending,
        "look": look.name(),
        "relief": relief,
        "terrain": terrain,
        "exaggeration": exaggeration(request),
    }))
}

/// Whether the run named its own options: a dialog or a script gives them, and the panel's button is one.
fn configured_run(panel_run: bool, request: &Value) -> bool {
    panel_run
        || ["area", "look", "preset", "colours", "terrain", "exaggeration", "rozdzielczosc"]
            .iter()
            .any(|name| request.get("params").and_then(|params| params.get(name)).is_some())
}

/// Confirms one download: an unconfigured click always asks, a configured run above the mark too.
fn confirm_download(
    key: &str,
    name: &str,
    area: &str,
    megabytes: f64,
    configured: bool,
    lang: Lang,
) -> Result<(), String> {
    if configured {
        crate::gate::second_press(key, name, megabytes, lang)?;
        Ok(())
    } else {
        crate::gate::ask_click(key, name, area, megabytes, lang)
    }
}

/// Leaves the map usable after a build: a drawn area becomes the box, and the tool returns to explore.
pub(crate) fn tidy(
    host: &mut Host,
    source: &str,
    box_lon: [f64; 4],
    features: &[Value],
    lang: Lang,
) -> Result<(), String> {
    if text::AREA_LAYERS.contains(&source) {
        // The layer's own geometry decides: a rectangle is left alone, a drawn shape is boxed.
        let mode = obszar::Mode::of(features).unwrap_or_else(obszar::Mode::stored);
        if mode == obszar::Mode::Drawn {
            obszar::snap(host, source, box_lon, lang)?;
        }
    }
    host.call("tool.set", json!({ "tool": "explore" })).ok();
    Ok(())
}

/// Colours or shades the elevation model already on the map, a separate click on purpose.
pub fn style(host: &mut Host, lang: Lang, request: &Value) -> Result<Value, String> {
    let named = request
        .get("params")
        .and_then(|p| p.get("layer"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let layer = if named.is_empty() {
        newest_model(host, lang)?
    } else {
        named.to_string()
    };
    let (look, relief) = look_and_relief(request);
    apply_look(host, &layer, look, relief.as_deref())?;
    host.notify(&text::nmt_styled(lang, &layer, look.name()));
    let terrain = set_terrain(host, &layer, request);
    Ok(json!({ "layer": layer, "look": look.name(), "relief": relief, "terrain": terrain }))
}

/// How the model is drawn: heights as colours, in bands, or as a grey relief.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// Continuous colours by height, the default.
    Colours,
    /// A dozen bands of equal height, for contour-like steps.
    Classes,
    /// A grey hillshade, for the shape of the ground alone.
    Shading,
}

impl Look {
    pub fn name(self) -> &'static str {
        match self {
            Look::Colours => "colours",
            Look::Classes => "classes",
            Look::Shading => "shading",
        }
    }
}

/// The look a request asks for: `look` names it, `colours` keeps its old meaning.
pub(crate) fn look_of(request: &Value) -> Look {
    let params = request.get("params");
    if let Some(named) = params.and_then(|p| p.get("look")).and_then(Value::as_str) {
        return look_named(named);
    }
    if let Some(colours) = params.and_then(|p| p.get("colours")).and_then(Value::as_bool) {
        return if colours { Look::Classes } else { Look::Shading };
    }
    // The panel's Model look: the dropdown's name, or the 0 to 2 a slider sent before it.
    if let Some(named) = panel_text(request, "dem-look") {
        return look_named(named);
    }
    match panel_number(request, "dem-look") {
        Some(1) => Look::Classes,
        Some(2) => Look::Shading,
        // Nothing set the widget, so the stored choice stands.
        _ => look_named(&crate::prefs::for_tool().dem_look),
    }
}

/// The look a name gives: the names the dialog's choice and the panel's dropdown both offer.
fn look_named(name: &str) -> Look {
    match name.to_ascii_lowercase().as_str() {
        "shading" | "hillshade" => Look::Shading,
        "classes" | "classify" | "bands" => Look::Classes,
        _ => Look::Colours,
    }
}

/// Text a panel widget holds, when the host sends the panel with the request.
fn panel_text<'a>(request: &'a Value, widget: &str) -> Option<&'a str> {
    request
        .get("panel")
        .and_then(|panel| panel.get("values"))
        .and_then(|values| values.get(widget))
        .and_then(Value::as_str)
}

/// The cached ASCII grid for one box and cell: a command and the download tool name it alike.
///
/// The `v2` mark retires grids a past build fetched with `WIDTH` sent as a pixel count: those hold
/// 1 m cells under a coarser name.
fn grid_file(kind: Kind, x0: i64, y0: i64, width: u32, height: u32, cell: u32) -> std::path::PathBuf {
    cache::dem_file(&format!(
        "v2_{}_{x0}_{y0}_{width}x{height}_{cell}m.asc",
        kind.coverage()
    ))
}

/// Fetches one ASCII grid into the cache for the tool, which runs in the background with Cancel.
///
/// The command that adds a model takes the grid from this cache, so a run of several minutes
/// never holds the window and never meets the 120 seconds a command may take.
pub fn download(request: &Value, lang: Lang) -> Result<Value, String> {
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let kind = match params.get("model").and_then(Value::as_str).unwrap_or_default() {
        "terrain-evr2007" => Kind::TerrainEvrf,
        "surface-nmpt" => Kind::SurfaceKron,
        other => return Err(text::model_unknown(lang, other)),
    };
    let named = params
        .get("obszar")
        .or_else(|| params.get("area"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| text::pick_area(lang))?;
    let collection = request
        .get("layers")
        .and_then(|layers| layers.get(named))
        .ok_or_else(|| text::area_not_passed(lang, named))?;
    // A slice of the request: the features are only measured, never kept.
    let features: &[Value] = collection
        .get("features")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let boxes = envelopes(features).ok_or_else(|| text::area_no_geometry(lang, named))?;
    // A world box has no GUGiK grid, and its metres saturate the width: stop before the estimate.
    let centre = (
        (boxes.lon[0] + boxes.lon[2]) / 2.0,
        (boxes.lon[1] + boxes.lon[3]) / 2.0,
    );
    if !gk92::inside_poland(centre.0, centre.1) {
        return Ok(json!({ "layers": [], "messages": [text::nmt_outside_poland(lang)] }));
    }
    let cell = cell_of(request);
    let (x0, y0, width, height) = snap(boxes.metres);
    let wanted = text::nmt_layer_name(kind.surface(), kind.datum(), cell);
    let file = grid_file(kind, x0, y0, width, height, cell);
    let confirm = params.get("confirm").and_then(Value::as_bool).unwrap_or(false);
    // A grid already on disk costs nothing, so it asks for no tick and fetches nothing.
    let cached = file.exists();
    let grid_cells = f64::from(width) * f64::from(height) / f64::from(cell * cell);
    let megabytes = if cached {
        file.metadata().map(|meta| meta.len()).unwrap_or(0) as f64 / 1e6
    } else {
        grid_cells * kind.bytes_per_cell() / 1e6
    };
    if !cached {
        let mark = crate::prefs::for_tool().ask_mb;
        // A tool answers with the reason: the form's tick is how a run is raised.
        if crate::gate::over(megabytes, mark, confirm) {
            return Ok(json!({
                "layers": [],
                "messages": [text::confirm_needed(lang, &wanted, megabytes, mark as f64)],
            }));
        }
        // The app reads the grid when the button adds it, so the command's ceiling holds here too.
        if !kind.tiff() && grid_cells > MAX_ASCII_CELLS {
            let needed = fitting_cell(width, height);
            return Ok(json!({
                "layers": [],
                "messages": [text::nmt_too_many_cells(
                    lang,
                    grid_cells,
                    (f64::from(width) / 1000.0, f64::from(height) / 1000.0),
                    cell,
                    needed,
                    MAX_ASCII_CELLS,
                    kind.datum(),
                )],
            }));
        }
        crate::host::progress_line(&text::model_progress(lang, &wanted, megabytes));
        http::download(&url_at(kind, x0, y0, width, height, cell), &file, 110, lang)?;
        // The ASCII grid carries no CRS, so the sidecar places it for the command that adds it.
        let prj = file.with_extension("prj");
        std::fs::write(&prj, gk92::WKT)
            .map_err(|e| text::file_failed(lang, &path_text(&prj), &e.to_string()))?;
    }
    let note = if cached {
        text::model_cached(lang, &wanted, megabytes)
    } else {
        text::model_ready(lang, &wanted, megabytes)
    };
    Ok(json!({
        "layers": [],
        "messages": [note],
        "model": kind.coverage(),
        "cell": cell,
        "megabytes": megabytes.round(),
        "cached": cached,
    }))
}

/// A whole number a panel widget holds, when the host sends the panel with the request.
fn panel_number(request: &Value, widget: &str) -> Option<i64> {
    request
        .get("panel")
        .and_then(|panel| panel.get("values"))
        .and_then(|values| values.get(widget))
        .and_then(Value::as_i64)
}

/// A checkbox a panel widget holds, when the host sends the panel with the request.
fn panel_bool(request: &Value, widget: &str) -> Option<bool> {
    request
        .get("panel")
        .and_then(|panel| panel.get("values"))
        .and_then(|values| values.get(widget))
        .and_then(Value::as_bool)
}

/// The raster look, as `raster.symbology` takes it.
pub(crate) fn look_json(layer: &str, look: Look) -> Value {
    match look {
        Look::Colours => json!({ "layer": layer, "type": "stretch", "ramp": "terrain", "band": 1 }),
        Look::Classes => json!({
            "layer": layer, "type": "classify", "classes": 12,
            "ramp": "terrain", "method": "equalinterval"
        }),
        Look::Shading => json!({
            "layer": layer, "type": "shadedRelief", "band": 1,
            "azimuth": 315, "altitude": 45, "grey": true
        }),
    }
}

/// The relief presets the panel offers: `none` keeps the plain hillshade, the rest are RustGIS's.
pub(crate) const RELIEFS: &[&str] = &[
    "none",
    "plain",
    "rollingHills",
    "alpine",
    "softPrint",
    "classic",
    "coastalEscarpment",
];

/// The look and the relief preset a request asks for: a preset shades the model.
pub(crate) fn look_and_relief(request: &Value) -> (Look, Option<String>) {
    let relief = relief_of(request);
    let look = if relief.is_some() { Look::Shading } else { look_of(request) };
    (look, relief)
}

/// The relief preset a request asks for, `None` for the plain grey hillshade.
pub(crate) fn relief_of(request: &Value) -> Option<String> {
    let named = request
        .get("params")
        .and_then(|params| params.get("preset"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| panel_text(request, "dem-relief").map(str::to_string))
        .unwrap_or_else(|| crate::prefs::for_tool().dem_relief);
    preset(&named)
}

/// The preset a name gives: `none` and a name no preset has are the plain hillshade.
fn preset(name: &str) -> Option<String> {
    RELIEFS
        .iter()
        .skip(1)
        .find(|preset| **preset == name)
        .map(|preset| (*preset).to_string())
}

/// Draws the model: a preset's light for a shading look, else the look's own symbology.
pub(crate) fn apply_look(
    host: &mut Host,
    layer: &str,
    look: Look,
    relief: Option<&str>,
) -> Result<(), String> {
    match (look, relief) {
        (Look::Shading, Some(preset)) => host
            .call("raster.reliefPreset", json!({ "layer": layer, "preset": preset }))
            .map(|_| ()),
        _ => host.call("raster.symbology", look_json(layer, look)).map(|_| ()),
    }
}

/// The vertical scale a request asks for, 0 to 20.
fn exaggeration(request: &Value) -> Option<f64> {
    let asked = request
        .get("params")
        .and_then(|params| params.get("exaggeration"))
        .and_then(Value::as_f64);
    let panel = panel_number(request, "dem-exaggeration").map(|value| value as f64);
    asked
        .or(panel)
        .filter(|value| (0.0..=20.0).contains(value))
        .or(Some(crate::prefs::for_tool().dem_exaggeration))
}

/// Whether the model should become the 3D scene's ground: on unless the request turns it off.
fn terrain_wanted(request: &Value) -> bool {
    request
        .get("params")
        .and_then(|params| params.get("terrain"))
        .and_then(Value::as_bool)
        .or_else(|| panel_bool(request, "dem-terrain"))
        .unwrap_or_else(|| crate::prefs::for_tool().dem_terrain)
}

/// Makes the model the 3D scene's terrain, so a tilted scene stands on it.
fn set_terrain(host: &mut Host, name: &str, request: &Value) -> bool {
    if !terrain_wanted(request) {
        return false;
    }
    let mut params = json!({ "layer": name });
    if let Some(value) = exaggeration(request) {
        params["exaggeration"] = json!(value);
    }
    host.call("map.terrain", params).is_ok()
}

/// Turns the 3D terrain off, so a removed model cannot leave the scene standing on nothing.
pub fn terrain_off(host: &mut Host, lang: Lang) -> Result<Value, String> {
    host.call("map.terrain", json!({ "off": true }))?;
    host.notify(&text::nmt_terrain_off(lang));
    Ok(json!({ "terrain": false }))
}

/// The model's height range, when the app can report it: what the colours and the scene use.
fn height_range(host: &mut Host, layer: &str) -> Option<(f64, f64)> {
    let info = host.call("raster.info", json!({ "layer": layer })).ok()?;
    let band = info.get("bands")?.as_array()?.first()?.clone();
    let min = band.get("min").and_then(Value::as_f64)?;
    let max = band.get("max").and_then(Value::as_f64)?;
    (min.is_finite() && max.is_finite()).then_some((min, max))
}

/// The area the user pointed at, and whether only its selection counts.
pub fn area(
    host: &mut Host,
    lang: Lang,
    request: &Value,
    missing: String,
) -> Result<(String, Vec<Value>), String> {
    let named = request
        .get("params")
        .and_then(|params| params.get("area"))
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty());
    let layers = host.call("host.layers", json!({}))?;
    let list = layers.as_array().cloned().unwrap_or_default();
    let (name, only_selected) = match named {
        Some(want) => {
            let layer = list
                .iter()
                .find(|layer| name_of(layer).as_deref() == Some(want))
                .ok_or_else(|| text::area_not_passed(lang, want))?;
            if !vector(layer) {
                return Err(text::area_no_geometry(lang, want));
            }
            (want.to_string(), selected(layer))
        }
        None => choose(&list, &text::AREA_LAYERS).ok_or(missing)?,
    };
    // A layer read in place holds only its last view: a whole-layer read would take a window.
    if !only_selected {
        let streamed = list
            .iter()
            .find(|layer| name_of(layer).as_deref() == Some(name.as_str()))
            .and_then(|layer| layer.get("streamed"))
            .and_then(Value::as_bool)
            == Some(true);
        if streamed {
            return Err(text::area_streamed(lang, &name));
        }
    }
    let answer = host.call(
        "host.features",
        json!({ "layer": name, "selected": only_selected }),
    )?;
    let features: Vec<Value> = answer
        .get("features")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if features.is_empty() {
        return Err(text::area_no_geometry(lang, &name));
    }
    Ok((name, features))
}

fn name_of(layer: &Value) -> Option<String> {
    layer
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn vector(layer: &Value) -> bool {
    layer.get("raster").and_then(Value::as_bool) != Some(true)
        && layer.get("features").and_then(Value::as_i64).unwrap_or(0) > 0
}

fn selected(layer: &Value) -> bool {
    layer.get("selected").and_then(Value::as_i64).unwrap_or(0) > 0
}

fn active(layer: &Value) -> bool {
    layer.get("active").and_then(Value::as_bool) == Some(true)
}

/// The layer an elevation model builds from when no area is named: a selection on the active layer
/// first, because selecting features is a deliberate pick, then the drawn area layer, then the
/// active layer whole. A selection on some other layer is not consulted: a click must not take its
/// area from a layer the user is not looking at.
fn choose(list: &[Value], areas: &[&str]) -> Option<(String, bool)> {
    if let Some(layer) = list
        .iter()
        .find(|layer| vector(layer) && active(layer) && selected(layer))
    {
        return name_of(layer).map(|name| (name, true));
    }
    let drawn = list.iter().find(|layer| {
        vector(layer)
            && name_of(layer)
                .map(|name| areas.contains(&name.as_str()))
                .unwrap_or(false)
    });
    drawn.and_then(|layer| name_of(layer).map(|name| (name, false)))
}

/// The area's extent in degrees and in PL-1992 metres, taken from every vertex.
pub struct Boxes {
    pub lon: [f64; 4],
    pub metres: [f64; 4],
}

impl Boxes {
    fn new() -> Boxes {
        Boxes {
            lon: [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            metres: [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
        }
    }

    fn empty(&self) -> bool {
        self.metres[2] <= self.metres[0] || self.metres[3] <= self.metres[1]
    }
}

/// Whether the shape drawn is already the box: four corners, and every one of them on the box's.
/// A triangle, an L or a freehand ring is not, and the model will cover a rectangle around it.
pub(crate) fn covers_its_box(features: &[Value], box_lon: [f64; 4]) -> bool {
    let [west, south, east, north] = box_lon;
    let corners = [[west, south], [east, south], [east, north], [west, north]];
    let mut points: Vec<[f64; 2]> = Vec::new();
    let mut more = false;
    for feature in features {
        let Some(coordinates) = feature
            .get("geometry")
            .and_then(|geometry| geometry.get("coordinates"))
        else {
            continue;
        };
        walk(coordinates, &mut |lon, lat| {
            let point = [(lon * 1e7).round() / 1e7, (lat * 1e7).round() / 1e7];
            if points.contains(&point) {
                return;
            }
            // A fifth distinct vertex settles it: no scan per vertex of a long boundary ring.
            if points.len() == 4 {
                more = true;
                return;
            }
            points.push(point);
        });
    }
    !more
        && points.len() == 4
        && corners.iter().all(|corner| {
            let corner = [
                (corner[0] * 1e7).round() / 1e7,
                (corner[1] * 1e7).round() / 1e7,
            ];
            points.contains(&corner)
        })
}

pub fn envelopes(features: &[Value]) -> Option<Boxes> {
    let mut boxes = Boxes::new();
    for feature in features {
        let Some(coordinates) = feature
            .get("geometry")
            .and_then(|geometry| geometry.get("coordinates"))
        else {
            continue;
        };
        walk(coordinates, &mut |lon, lat| {
            let (east, north) = gk92::forward(lon, lat);
            if !east.is_finite() || !north.is_finite() {
                return;
            }
            boxes.lon[0] = boxes.lon[0].min(lon);
            boxes.lon[1] = boxes.lon[1].min(lat);
            boxes.lon[2] = boxes.lon[2].max(lon);
            boxes.lon[3] = boxes.lon[3].max(lat);
            boxes.metres[0] = boxes.metres[0].min(east);
            boxes.metres[1] = boxes.metres[1].min(north);
            boxes.metres[2] = boxes.metres[2].max(east);
            boxes.metres[3] = boxes.metres[3].max(north);
        });
    }
    (!boxes.empty()).then_some(boxes)
}

/// Walks a GeoJSON coordinate tree, which nests as deep as the geometry type does.
fn walk(node: &Value, visit: &mut impl FnMut(f64, f64)) {
    let Value::Array(items) = node else { return };
    if items.len() >= 2 && items[0].is_number() && items[1].is_number() {
        if let (Some(x), Some(y)) = (items[0].as_f64(), items[1].as_f64()) {
            visit(x, y);
        }
        return;
    }
    for item in items {
        walk(item, visit);
    }
}

/// The cell size a run asks for, in metres: any whole number the panel offers or a script names.
///
/// The service resamples to `RESX`, so 10 m over a county costs a hundredth of the 1 m payload.
/// Measured 2026-11-16: 0.5 m and 25 m are served too, and 0.5 m only upsamples 1 m data.
fn cell_of(request: &Value) -> u32 {
    let asked = request
        .get("params")
        .and_then(|params| params.get("rozdzielczosc"))
        .and_then(Value::as_u64)
        // A past field read millimetres, so 5000 still means five metres.
        .map(|cell| if cell == 5_000 { 5 } else { cell });
    let panel = request
        .get("panel")
        .and_then(|panel| panel.get("values"))
        .and_then(|values| values.get("dem-cell"))
        .and_then(|value| match value {
            Value::Number(number) => number.as_u64(),
            Value::String(text) => text.trim().parse().ok(),
            _ => None,
        });
    let stored = crate::prefs::for_tool().dem_cell;
    asked
        .or(panel)
        .map_or(stored, |cell| cell.clamp(1, CELL_MAX) as u32)
}

/// The whole-metre box a one-metre grid needs: floor the low edges, ceil the high ones.
pub fn snap(metres: [f64; 4]) -> (i64, i64, u32, u32) {
    let x0 = metres[0].floor();
    let y0 = metres[1].floor();
    let x1 = metres[2].ceil();
    let y1 = metres[3].ceil();
    (
        x0 as i64,
        y0 as i64,
        (x1 - x0).max(1.0) as u32,
        (y1 - y0).max(1.0) as u32,
    )
}


/// The address of one grid at the cell the run asks for: RESX and RESY size the answer.
///
/// `WIDTH` and `HEIGHT` are pixel counts to this service, so sending the box in metres overrides the
/// cell and answers a 1 m grid whatever was asked. Measured 2026-11-16: `RESX=5` alone gives
/// `ncols 98`, `dx 5.02`; `WIDTH=492&RESX=5` gives `ncols 492`, `dx 0.99`.
pub fn url_at(kind: Kind, x0: i64, y0: i64, width: u32, height: u32, cell: u32) -> String {
    let format = if kind.tiff() {
        "image/tiff"
    } else {
        "image/x-aaigrid"
    };
    let x1 = x0 + i64::from(width);
    let y1 = y0 + i64::from(height);
    format!(
        "{}?SERVICE=WCS&VERSION=1.0.0&REQUEST=GetCoverage&FORMAT={format}&COVERAGE={}&BBOX={x0},{y0},{x1},{y1}&CRS=EPSG:2180&RESPONSE_CRS=EPSG:2180&RESX={cell}&RESY={cell}",
        kind.endpoint(),
        kind.coverage()
    )
}

/// The columns and rows an ASCII grid's own header names.
fn grid_counts(path: &Path) -> Option<(u32, u32)> {
    // The header is the first lines: a grid of millions of cells need not be read to count them.
    let file = std::fs::File::open(path).ok()?;
    let mut columns = None;
    let mut rows = None;
    for line in std::io::BufReader::new(file).lines().take(8) {
        let line = line.ok()?;
        let mut parts = line.split_whitespace();
        match parts.next()?.to_ascii_lowercase().as_str() {
            "ncols" => columns = parts.next()?.parse().ok(),
            "nrows" => rows = parts.next()?.parse().ok(),
            _ => {}
        }
    }
    Some((columns?, rows?))
}

/// Runs a host call until it answers. The app downloads the address itself, and a dropped TLS
/// connection comes back as an error, so a second try usually lands.
pub(crate) fn attempts(mut call: impl FnMut() -> Result<Value, String>) -> Result<Value, String> {
    let mut last = String::new();
    for attempt in 0..ATTEMPTS {
        match call() {
            Ok(answer) => return Ok(answer),
            Err(error) => last = error,
        }
        if attempt + 1 < ATTEMPTS {
            std::thread::sleep(RETRY_PAUSE);
        }
    }
    Err(last)
}

/// The name the layer ended up with: the app appends a counter when the name is taken, and the
/// call answer does not carry it, so the newest layer under that name is the one just added.
pub(crate) fn resolved_name(host: &mut Host, wanted: &str) -> String {
    let Ok(layers) = host.call("host.layers", json!({})) else {
        return wanted.to_string();
    };
    let list = layers.as_array().cloned().unwrap_or_default();
    let mut best: Option<(i64, String)> = None;
    for layer in &list {
        let Some(name) = layer.get("name").and_then(Value::as_str) else {
            continue;
        };
        if !name.starts_with(wanted) {
            continue;
        }
        let id = layer.get("id").and_then(Value::as_i64).unwrap_or(0);
        if best.as_ref().map(|(seen, _)| id > *seen).unwrap_or(true) {
            best = Some((id, name.to_string()));
        }
    }
    best.map(|(_, name)| name)
        .unwrap_or_else(|| wanted.to_string())
}

/// The newest raster this plugin added, by its name.
fn newest_model(host: &mut Host, lang: Lang) -> Result<String, String> {
    let layers = host.call("host.layers", json!({}))?;
    let list = layers.as_array().cloned().unwrap_or_default();
    let mut best: Option<(i64, String)> = None;
    for layer in &list {
        if layer.get("raster").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let Some(name) = layer.get("name").and_then(Value::as_str) else {
            continue;
        };
        if !(name.starts_with("NMT ") || name.starts_with("NMPT ")) {
            continue;
        }
        let id = layer.get("id").and_then(Value::as_i64).unwrap_or(0);
        if best.as_ref().map(|(seen, _)| id > *seen).unwrap_or(true) {
            best = Some((id, name.to_string()));
        }
    }
    best.map(|(_, name)| name)
        .ok_or_else(|| text::nmt_nothing_to_style(lang))
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The coarsest cell that fits one click for a box, when one exists: the cap is on cells.
fn fitting_cell(width: u32, height: u32) -> Option<u32> {
    let cells = f64::from(width) * f64::from(height);
    let needed = (cells / MAX_ASCII_CELLS).sqrt().ceil() as u32;
    (needed > 0 && u64::from(needed) <= CELL_MAX).then_some(needed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_ascii_box_names_the_cell_that_fits() {
        // The box that held the window on 2026-11-22: 14.9 by 7.0 km at 5 m.
        assert_eq!(fitting_cell(14_852, 7_026), Some(21));
        assert_eq!(fitting_cell(5_000, 5_000), Some(10));
        assert_eq!(fitting_cell(100_000, 100_000), None);
    }

    fn polygon(ring: &[(f64, f64)]) -> Value {
        let coordinates: Vec<Value> = ring.iter().map(|(x, y)| json!([x, y])).collect();
        json!({
            "type": "Feature",
            "properties": {},
            "geometry": { "type": "Polygon", "coordinates": [coordinates] }
        })
    }

    #[test]
    fn reads_the_box_of_a_drawn_area() {
        // The corner PROJ puts at 348129, 497807 in PL-1992.
        let drawn = polygon(&[
            (16.770772893, 52.325191293),
            (16.800000000, 52.325191293),
            (16.800000000, 52.340000000),
            (16.770772893, 52.325191293),
        ]);
        let boxes = envelopes(&[drawn]).expect("a box");
        let (x0, y0, width, height) = snap(boxes.metres);
        assert!(
            (347_000..=348_129).contains(&x0),
            "the west edge covers the corner: {x0}"
        );
        assert!(
            (496_000..=497_807).contains(&y0),
            "the south edge covers the corner: {y0}"
        );
        assert!(width > 2_000 && width < 2_100, "{width}");
        assert!(height > 1_500 && height < 1_700, "{height}");
    }

    fn layer(name: &str, active: bool, selected: i64, features: i64) -> Value {
        json!({ "name": name, "active": active, "selected": selected, "features": features, "raster": false })
    }

    #[test]
    fn the_active_layers_selection_wins() {
        let list = [
            layer("a", false, 40, 100),
            layer("b", true, 2, 100),
            layer("c", false, 0, 100),
        ];
        assert_eq!(choose(&list, &[]), Some(("b".to_string(), true)));
    }

    #[test]
    fn a_selection_on_another_layer_is_ignored() {
        let list = [layer("a", true, 0, 100), layer("b", false, 9, 100)];
        // A hidden selection is not an area; a bare active layer is not one either.
        assert_eq!(choose(&list, &[]), None);
    }

    #[test]
    fn the_drawn_area_layer_beats_the_active_layer() {
        let list = [
            layer("Area to download", false, 0, 1),
            layer("parcels", true, 0, 6),
        ];
        assert_eq!(
            choose(&list, &["Area to download"]),
            Some(("Area to download".to_string(), false))
        );
    }

    #[test]
    fn a_bare_active_layer_is_not_an_area() {
        let list = [layer("a", false, 0, 4), layer("b", true, 0, 6)];
        assert_eq!(choose(&list, &["Area to download"]), None);
        // A selection on it still counts.
        let with_selection = [layer("a", false, 0, 4), layer("b", true, 2, 6)];
        assert_eq!(
            choose(&with_selection, &["Area to download"]),
            Some(("b".to_string(), true))
        );
    }

    #[test]
    fn rasters_and_empty_layers_are_never_the_area() {
        let list = [
            json!({ "name": "model", "active": true, "selected": 3, "features": 0, "raster": true }),
            json!({ "name": "empty", "active": false, "selected": 0, "features": 0, "raster": false }),
        ];
        assert_eq!(
            choose(&list, &["Area to download"]),
            None,
            "no vector feature to build from"
        );
    }

    #[test]
    fn a_flat_feature_has_no_box() {
        let point = json!({ "type": "Feature", "properties": {}, "geometry": { "type": "Point", "coordinates": [16.9, 52.4] } });
        assert!(envelopes(&[point]).is_none(), "one vertex is not an area");
    }

    #[test]
    fn snapping_covers_the_edges_to_whole_metres() {
        let (x0, y0, width, height) = snap([348_129.26, 497_807.86, 350_445.85, 500_000.0]);
        assert_eq!((x0, y0), (348_129, 497_807));
        assert_eq!((width, height), (2317, 2193));
    }

    #[test]
    fn the_address_asks_for_one_metre_cells() {
        let address = url_at(Kind::TerrainKron, 348_129, 497_807, 2317, 2193, 1);
        assert!(
            address.contains("COVERAGE=DTM_PL-KRON86-NH_TIFF"),
            "{address}"
        );
        assert!(address.contains("FORMAT=image/tiff"), "{address}");
        assert!(
            address.contains("BBOX=348129,497807,350446,500000"),
            "{address}"
        );
        assert!(
            address.contains("CRS=EPSG:2180&RESPONSE_CRS=EPSG:2180"),
            "{address}"
        );
        assert!(address.contains("RESX=1&RESY=1"), "{address}");
        // The service reads WIDTH as pixels, so sending it would override the cell with 1 m.
        assert!(!address.contains("WIDTH="), "{address}");
        let ascii = url_at(Kind::TerrainEvrf, 0, 0, 1000, 1000, 1);
        assert!(ascii.contains("FORMAT=image/x-aaigrid"), "{ascii}");
        assert!(ascii.contains("COVERAGE=DTM_PL-EVRF2007-NH"), "{ascii}");
    }

    #[test]
    fn a_five_metre_grid_asks_the_service_for_five_metre_cells() {
        let coarse = url_at(Kind::SurfaceKron, 348_129, 497_807, 2317, 2193, 5);
        assert!(coarse.contains("RESX=5&RESY=5"), "{coarse}");
        assert!(!coarse.contains("WIDTH="), "{coarse}");
    }

    #[test]
    fn the_cell_comes_from_the_request_or_the_panel_dropdown() {
        assert_eq!(cell_of(&json!({ "params": { "rozdzielczosc": 10 } })), 10);
        assert_eq!(
            cell_of(&json!({ "panel": { "values": { "dem-cell": "25" } } })),
            25
        );
        // The request wins over the panel, and a past millimetre value still reads as metres.
        let both = json!({
            "params": { "rozdzielczosc": 5_000 },
            "panel": { "values": { "dem-cell": "25" } }
        });
        assert_eq!(cell_of(&both), 5, "the request wins");
        // A cell outside 1 to 50 falls back to the native metre, or to the coarsest offered.
        assert_eq!(cell_of(&json!({ "params": { "rozdzielczosc": 0 } })), 1);
        assert_eq!(cell_of(&json!({ "params": { "rozdzielczosc": 500 } })), 50);
    }

    #[test]
    fn only_the_kron86_terrain_model_is_geotiff() {
        assert!(Kind::TerrainKron.tiff());
        assert!(!Kind::TerrainEvrf.tiff(), "EVRF2007 comes as an ASCII grid");
        assert!(!Kind::SurfaceKron.tiff(), "the surface model has no TIFF");
        assert_eq!(Kind::SurfaceKron.coverage(), "DSM_PL-KRON86-NH");
        assert_eq!(Kind::TerrainEvrf.datum(), "PL-EVRF2007-NH");
    }

    #[test]
    fn a_shaded_relief_is_grey_and_banded_colours_are_not() {
        let shaded = look_json("NMT", Look::Shading);
        assert_eq!(shaded["type"], "shadedRelief");
        assert_eq!(shaded["grey"], true, "a ramp turns a relief into bands");
        let coloured = look_json("NMT", Look::Classes);
        assert_eq!(coloured["type"], "classify");
        assert_eq!(
            coloured["method"], "equalinterval",
            "quantiles bunch on flat ground"
        );
        assert_eq!(look_json("NMT", Look::Colours)["type"], "stretch");
        assert_eq!(coloured["ramp"], "terrain");
    }

    #[test]
    fn a_relief_name_picks_a_preset_and_none_is_the_plain_shade() {
        assert_eq!(RELIEFS[0], "none", "the plain hillshade comes first");
        let mut names = RELIEFS.to_vec();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), RELIEFS.len(), "two presets share a name");
        assert_eq!(preset("plain").as_deref(), Some("plain"));
        assert_eq!(preset("coastalEscarpment").as_deref(), Some("coastalEscarpment"));
        assert_eq!(preset("none"), None);
        assert_eq!(preset("nope"), None);
        assert_eq!(preset("Plain"), None, "the host's preset names are exact");
    }

    #[test]
    fn a_4_km_box_weighs_64_mb_as_geotiff_and_313_mb_as_ascii() {
        // 4 by 4 km: 64 MB as GeoTIFF, under the 100 MB mark; 313 MB as ASCII.
        let cells = 16_000_000.0;
        let tiff = cells * TIFF_BYTES / 1e6;
        assert!(tiff > 60.0 && tiff < 100.0, "{tiff}");
        let ascii = cells * ASCII_BYTES / 1e6;
        assert!(ascii > 300.0, "{ascii}");
    }

    #[test]
    fn a_world_area_answers_that_gugik_has_nothing_there() {
        // The registry smoke passes the sample's world layer: no grid there, and no error either.
        let request = json!({
            "params": { "model": "surface-nmpt", "obszar": "World" },
            "layers": { "World": { "type": "FeatureCollection", "features": [{
                "type": "Feature",
                "properties": {},
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[[-180.0, -85.0], [180.0, -85.0], [180.0, 85.0], [-180.0, 85.0], [-180.0, -85.0]]]
                }
            }]}}
        });
        let answer = download(&request, Lang::En).expect("a guard, not an error");
        assert_eq!(answer["layers"], json!([]));
        let messages = answer["messages"].to_string();
        assert!(messages.contains("outside Poland"), "{messages}");
    }

    #[test]
    fn a_grid_over_the_cell_ceiling_names_the_cell_that_fits() {
        // About 3 km by 1.4 km at 1 m: 3 million cells, over the 250 000 the app reads.
        let request = json!({
            "params": { "model": "surface-nmpt", "obszar": "Box" },
            "layers": { "Box": { "type": "FeatureCollection", "features": [{
                "type": "Feature",
                "properties": {},
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[[20.99, 52.19], [21.01, 52.19], [21.01, 52.21], [20.99, 52.21], [20.99, 52.19]]]
                }
            }]}}
        });
        let answer = download(&request, Lang::En).expect("a guard, not an error");
        assert_eq!(answer["layers"], json!([]));
        let messages = answer["messages"].to_string();
        assert!(messages.contains("at most 250,000"), "{messages}");
    }

    #[test]
    fn the_panel_sets_the_look_when_the_request_does_not() {
        let panel = json!({ "panel": { "values": { "dem-look": 2 } } });
        assert_eq!(look_of(&panel), Look::Shading);
        let asked = json!({
            "params": { "look": "classes" },
            "panel": { "values": { "dem-look": 2 } }
        });
        assert_eq!(look_of(&asked), Look::Classes, "the request wins");
    }

    #[test]
    fn a_relief_preset_shades_the_model_whatever_the_look_says() {
        let asked = json!({
            "params": { "look": "classes", "preset": "alpine" },
            "panel": { "values": { "dem-look": "colours" } }
        });
        assert_eq!(look_and_relief(&asked), (Look::Shading, Some("alpine".to_string())));
        let no_preset = json!({
            "params": { "look": "classes" },
            "panel": { "values": { "dem-relief": "none" } }
        });
        assert_eq!(look_and_relief(&no_preset), (Look::Classes, None));
    }

    #[test]
    fn the_panel_sets_the_terrain_and_its_scale() {
        let panel = json!({ "panel": { "values": { "dem-terrain": false, "dem-exaggeration": 6 } } });
        assert!(!terrain_wanted(&panel));
        assert_eq!(exaggeration(&panel), Some(6.0));
        let asked = json!({
            "params": { "terrain": true, "exaggeration": 2.5 },
            "panel": { "values": { "dem-terrain": false, "dem-exaggeration": 6 } }
        });
        assert!(terrain_wanted(&asked), "the request wins");
        assert_eq!(exaggeration(&asked), Some(2.5));
    }

    /// A panel button carries no value of its own, so the run is configured by where it came from.
    #[test]
    fn a_panel_button_counts_as_a_configured_run() {
        let click = json!({ "panel": { "values": { "dem-look": "shading" } } });
        assert!(configured_run(true, &click), "the panel's button never asks first");
        assert!(!configured_run(false, &click), "a ribbon click sets no option");
        let area = json!({ "params": { "area": "Dzialki" } });
        assert!(configured_run(false, &area), "a dialog named one");
    }

    #[test]
    fn a_scale_outside_the_range_falls_back_to_the_stored_one() {
        let wild = json!({ "panel": { "values": { "dem-exaggeration": 80 } } });
        let scale = exaggeration(&wild).expect("a scale always stands");
        assert!((0.0..=20.0).contains(&scale), "{scale} is in range");
        assert_ne!(scale, 80.0, "80 is out of range");
        let asked = json!({ "params": { "exaggeration": 2.5 } });
        assert_eq!(exaggeration(&asked), Some(2.5), "the request wins");
    }
}
