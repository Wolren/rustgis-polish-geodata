//! The area layer: a rectangle taken from the map view, a box dragged on the map, or a shape drawn.
//!
//! RustGIS draws editable features point by point, so a shape comes from the polygon tool. A box
//! comes from the panel's pick, which answers the degrees of the box the user dragged
//! ([`from_pick`]). A shape that is drawn stays as drawn; the elevation model, which can only fetch
//! a rectangle, says which rectangle it is covering.

use crate::cache;
use crate::gk92;
use crate::host::Host;
use crate::text::{self, Lang};
use serde_json::{json, Value};

/// How the area layer was made. A model snaps a drawn shape to its box and leaves a rectangle be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// A rectangle copied from the map view, or a box dragged on the map.
    View,
    /// A shape drawn on the map, kept as it was drawn.
    Drawn,
}

impl Mode {
    fn key(self) -> &'static str {
        match self {
            Mode::View => "widok",
            Mode::Drawn => "rysowany",
        }
    }

    /// The mode of the last area command, for a layer whose geometry says nothing.
    pub fn stored() -> Mode {
        match std::fs::read_to_string(cache::area_mode_file()) {
            Ok(text) if text.trim() == Mode::View.key() => Mode::View,
            _ => Mode::Drawn,
        }
    }

    /// The mode the layer itself shows: one closed rectangle ring was copied from the view.
    pub fn of(features: &[Value]) -> Option<Mode> {
        if features.is_empty() {
            return None;
        }
        Some(match features {
            [feature] if rectangle(feature) => Mode::View,
            _ => Mode::Drawn,
        })
    }

    pub fn remember(self) {
        std::fs::write(cache::area_mode_file(), self.key()).ok();
    }

    /// Drops the stored mode, so another project's area does not inherit it.
    fn forget() {
        std::fs::remove_file(cache::area_mode_file()).ok();
    }
}

/// Whether a feature is one closed ring of five corners on an axis-aligned rectangle.
fn rectangle(feature: &Value) -> bool {
    let Some(geometry) = feature.get("geometry") else {
        return false;
    };
    if geometry.get("type").and_then(Value::as_str) != Some("Polygon") {
        return false;
    }
    let Some(rings) = geometry.get("coordinates").and_then(Value::as_array) else {
        return false;
    };
    let [ring] = rings.as_slice() else {
        return false;
    };
    let Some(points) = ring.as_array() else {
        return false;
    };
    if points.len() != 5 || points.first() != points.last() {
        return false;
    }
    let corner = |index: usize| {
        let point = points.get(index)?;
        Some((point.get(0)?.as_f64()?, point.get(1)?.as_f64()?))
    };
    let (Some(a), Some(b), Some(c), Some(d)) = (corner(0), corner(1), corner(2), corner(3)) else {
        return false;
    };
    a.1 == b.1 && b.0 == c.0 && c.1 == d.1 && d.0 == a.0
}

/// Fills the area layer with the current view, so a rectangle needs no drawing at all.
pub fn rectangle_from_view(host: &mut Host, lang: Lang) -> Result<Value, String> {
    let extent = host.extent()?;
    if extent[2] <= extent[0] || extent[3] <= extent[1] {
        return Err(text::area_no_view(lang));
    }
    let list = crate::clip::layers(host, lang)?;
    let name = area_layer_in(&list, lang);
    let drawn = present_in(&list, &name).unwrap_or(0) > 0;
    refill(host, &name, &ring(extent), lang, drawn)?;
    host.call("layer.select", json!({ "layer": name }))?;
    host.call("tool.set", json!({ "tool": "explore" }))?;
    Mode::View.remember();
    // A shape drawn in the layer goes with the rectangle, and says so.
    if drawn {
        host.notify(&text::area_replaced(lang, &name));
    }
    host.notify(&text::area_from_view(lang, &name, size_km(extent)));
    Ok(json!({ "layer": name, "mode": Mode::View.key(), "box": extent }))
}

/// Puts the drawing tool on the map, with the area layer active.
///
/// An area layer that is already there is kept and drawn into, so a second shape widens the area
/// instead of throwing the first one away. A drawn layer that is in the way can be removed with
/// Clear area.
pub fn draw(host: &mut Host, lang: Lang) -> Result<Value, String> {
    let name = area_layer(host, lang)?;
    let layers = host.call("host.layers", json!({}))?;
    let list = layers.as_array().cloned().unwrap_or_default();
    let there = list
        .iter()
        .any(|layer| layer.get("name").and_then(Value::as_str) == Some(name.as_str()));
    if !there {
        host.call(
            "layer.template",
            json!({ "template": "areas", "name": name.clone() }),
        )?;
    }
    host.call("layer.select", json!({ "layer": name }))?;
    host.call("edit.enable", json!({ "on": true }))?;
    host.call("tool.set", json!({ "tool": "createPolygon" }))?;
    Mode::Drawn.remember();
    host.notify(&text::area_armed(lang, &name));
    Ok(
        json!({ "layer": name, "mode": Mode::Drawn.key(), "tool": "createPolygon", "editing": true }),
    )
}

/// Drops the drawing tool. The app also cancels a half-drawn ring on Escape.
pub fn abort(host: &mut Host, lang: Lang) -> Result<Value, String> {
    host.call("tool.set", json!({ "tool": "explore" }))?;
    host.notify(&text::area_aborted(lang));
    Ok(json!({ "tool": "explore" }))
}

/// The panel widget the box arrives in: `plugin.json` names it `ramka`, and its command is ours.
pub const PICK_ID: &str = "ramka";

/// Fills the area layer with the box the panel's pick took, or with one a script named.
///
/// A script's `bbox` or `geojson` wins over the panel's last pick, so a batch run never reuses a
/// box an earlier drag left in the pane. `bbox` takes `[west, south, east, north]` in lon and lat;
/// `geojson` takes any Feature, Feature Collection or geometry and uses its bounds.
pub fn from_box(host: &mut Host, request: &Value, lang: Lang) -> Result<Value, String> {
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let picked = request
        .get("panel")
        .and_then(|panel| panel.get("values"))
        .and_then(|values| values.get(PICK_ID))
        .filter(|value| !value.is_null());
    let (box_lon, from_pick) = match (read_box(&params), picked) {
        (Some(box_lon), _) => (box_lon, false),
        (None, Some(place)) => (pick_box(place).ok_or_else(|| text::area_pick_crosses(lang))?, true),
        (None, None) => return Err(text::area_needs_box(lang)),
    };
    let list = crate::clip::layers(host, lang)?;
    let name = area_layer_in(&list, lang);
    let replaced = present_in(&list, &name).unwrap_or(0) > 0;
    refill(host, &name, &ring(box_lon), lang, replaced)?;
    host.call("layer.select", json!({ "layer": name }))?;
    // A box dragged on the map leaves the drawing tool on: the pick is done, so put it away.
    if from_pick {
        host.call("tool.set", json!({ "tool": "explore" }))?;
    }
    Mode::View.remember();
    if replaced {
        host.notify(&text::area_replaced(lang, &name));
    }
    let size = size_km(box_lon);
    let said = if from_pick {
        text::area_from_pick(lang, &name, size)
    } else {
        text::area_from_box(lang, &name, size)
    };
    host.notify(&said);
    Ok(json!({ "layer": name, "mode": Mode::View.key(), "box": box_lon }))
}

/// The degrees a pick holds: the box the map dragged, or the degrees a script gave.
fn pick_box(place: &Value) -> Option<[f64; 4]> {
    let values = place.get("bbox").and_then(Value::as_array)?;
    let numbers: Vec<f64> = values.iter().filter_map(Value::as_f64).collect();
    let box_lon = [*numbers.first()?, *numbers.get(1)?, *numbers.get(2)?, *numbers.get(3)?];
    (box_lon[2] > box_lon[0] && box_lon[3] > box_lon[1]).then_some(box_lon)
}

/// Sets the area from the unit chosen in the panel's tree, by its TERYT code.
pub fn from_unit_tree(host: &mut Host, request: &Value, lang: Lang) -> Result<Value, String> {
    // The panel sends the chosen node in `panel.values`; a script may name the code in `params`.
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let chosen = request
        .get("panel")
        .and_then(|panel| panel.get("values"))
        .and_then(|values| values.get("unit"))
        .and_then(Value::as_str);
    let code = chosen
        .or_else(|| params.get("unit").and_then(Value::as_str))
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let Some(code) = code else {
        host.notify(&text::unit_not_chosen(lang));
        return Ok(json!({ "chosen": false }));
    };
    let (name, level) = crate::jednostki::resolve(code)
        .ok_or_else(|| text::unit_unknown(lang, code))?;
    let mut area = json!({ "nazwa": name, "poziom": level, "kod": code });
    if let Some(clip) = params.get("przytnij").cloned() {
        area["przytnij"] = clip;
    }
    host.notify(&text::unit_chosen(lang, &name, level));
    crate::prg::area(host, &area, lang)
}

/// Keeps the current area as a named layer, so `gp.batch` can run a download over several areas.
///
/// A script names the layer and hands a box; a ribbon click copies the area already on the map and
/// numbers the copy, since the plugin cannot ask for a name.
pub fn add_named(host: &mut Host, request: &Value, lang: Lang) -> Result<Value, String> {
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let asked = params
        .get("nazwa")
        .or_else(|| params.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let box_lon = read_box(&params);
    let (name, ring_points) = match (asked, box_lon) {
        (Some(name), Some(extent)) => (name.to_string(), ring(extent)),
        (name, None) => {
            // A click with no parameters copies the area layer; a remembered name lands in order.
            let list = crate::clip::layers(host, lang)?;
            let source = area_layer_in(&list, lang);
            let points = area_ring(host, &source, lang)?;
            let extent = bounds(&points);
            (name.map(str::to_string).unwrap_or_else(|| next_area_name_in(&list)), ring(extent))
        }
        (None, Some(extent)) => (next_area_name(host), ring(extent)),
    };
    let replace = present(host, &name)?.is_some();
    refill(host, &name, &ring_points, lang, replace)?;
    host.notify(&text::area_added(lang, &name, size_km(bounds(&ring_points))));
    Ok(json!({ "layer": name, "box": bounds(&ring_points) }))
}

/// The exterior ring of the area layer's first polygon, so a copy follows a drawn shape.
fn area_ring(host: &mut Host, name: &str, lang: Lang) -> Result<Vec<[f64; 2]>, String> {
    let answer = host.call("host.features", json!({ "layer": name }))?;
    let features = answer
        .get("features")
        .and_then(Value::as_array)
        .filter(|list| !list.is_empty())
        .ok_or_else(|| text::area_missing(lang,))?;
    let mut points: Vec<[f64; 2]> = Vec::new();
    collect_points(&features[0], &mut points, 0);
    if points.len() < 4 {
        return Err(text::area_no_geometry(lang, name));
    }
    Ok(points)
}

/// The next free "Area N", so a copied area never replaces the last one.
fn next_area_name(host: &mut Host) -> String {
    let list = host
        .call("host.layers", json!({}))
        .ok()
        .and_then(|answer| answer.as_array().cloned())
        .unwrap_or_default();
    next_area_name_in(&list)
}

/// The same, from a layer list already read.
fn next_area_name_in(list: &[Value]) -> String {
    let taken: Vec<&str> = list
        .iter()
        .filter_map(|layer| layer.get("name").and_then(Value::as_str))
        .collect();
    let mut number = 1;
    loop {
        let candidate = format!("Area {number}");
        if !taken.contains(&candidate.as_str()) {
            return candidate;
        }
        number += 1;
    }
}

/// The box a request names, from `bbox` numbers or from a GeoJSON shape's bounds.
fn read_box(params: &Value) -> Option<[f64; 4]> {
    if let Some(values) = params.get("bbox").and_then(Value::as_array) {
        let numbers: Vec<f64> = values.iter().filter_map(Value::as_f64).collect();
        let box_lon = [*numbers.first()?, *numbers.get(1)?, *numbers.get(2)?, *numbers.get(3)?];
        return (box_lon[2] > box_lon[0] && box_lon[3] > box_lon[1]).then_some(box_lon);
    }
    let shape = params.get("geojson").or_else(|| params.get("geometry"))?;
    // The box is folded in as the shape is walked: a big drawn polygon costs no point list.
    let mut extent = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut seen = 0usize;
    extend_points(shape, &mut extent, &mut seen, 0);
    if seen == 0 {
        return None;
    }
    (extent[2] > extent[0] && extent[3] > extent[1]).then_some(extent)
}

/// Folds every coordinate pair under a geometry into `extent`, nested as deep as GeoJSON puts them.
fn extend_points(value: &Value, extent: &mut [f64; 4], seen: &mut usize, depth: usize) {
    if depth > 8 || *seen >= 200_000 {
        return;
    }
    match value {
        Value::Array(items) => {
            if items.len() == 2 && items.iter().all(Value::is_number) {
                if let (Some(lon), Some(lat)) = (items[0].as_f64(), items[1].as_f64()) {
                    extent[0] = extent[0].min(lon);
                    extent[1] = extent[1].min(lat);
                    extent[2] = extent[2].max(lon);
                    extent[3] = extent[3].max(lat);
                    *seen += 1;
                }
                return;
            }
            for item in items {
                extend_points(item, extent, seen, depth + 1);
            }
        }
        Value::Object(map) => {
            for key in ["geometry", "features", "coordinates"] {
                if let Some(inner) = map.get(key) {
                    extend_points(inner, extent, seen, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// Every coordinate pair under a geometry, nested as deep as GeoJSON puts them.
pub(crate) fn collect_points(value: &Value, out: &mut Vec<[f64; 2]>, depth: usize) {
    if depth > 8 || out.len() >= 200_000 {
        return;
    }
    match value {
        Value::Array(items) => {
            if items.len() == 2 && items.iter().all(Value::is_number) {
                if let (Some(lon), Some(lat)) = (items[0].as_f64(), items[1].as_f64()) {
                    out.push([lon, lat]);
                }
                return;
            }
            for item in items {
                collect_points(item, out, depth + 1);
            }
        }
        Value::Object(map) => {
            for key in ["geometry", "features", "coordinates"] {
                if let Some(inner) = map.get(key) {
                    collect_points(inner, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// The box around a ring, as `[west, south, east, north]`.
fn bounds(ring: &[[f64; 2]]) -> [f64; 4] {
    let mut extent = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for [lon, lat] in ring {
        extent[0] = extent[0].min(*lon);
        extent[1] = extent[1].min(*lat);
        extent[2] = extent[2].max(*lon);
        extent[3] = extent[3].max(*lat);
    }
    extent
}

/// Removes the area layer, so the next rectangle or shape starts empty.
pub fn clear(host: &mut Host, lang: Lang) -> Result<Value, String> {
    let layers = host.call("host.layers", json!({}))?;
    let list = layers.as_array().cloned().unwrap_or_default();
    let found = list
        .iter()
        .filter_map(|layer| layer.get("name").and_then(Value::as_str))
        .find(|name| text::AREA_LAYERS.contains(name))
        .map(str::to_string);
    let Some(name) = found else {
        // A second press removes nothing, which is the answer it wanted, not an error.
        host.notify(&text::area_already_gone(lang));
        return Ok(json!({ "removed": Value::Null }));
    };
    host.call("layer.remove", json!({ "layer": [name.clone()] }))?;
    // The mode goes with the layer, so no later model reads a stale one.
    Mode::forget();
    host.notify(&text::area_cleared(lang, &name));
    Ok(json!({ "removed": name }))
}

/// The area layer's name: the one on the map, in either language, or a fresh one in this one.
fn area_layer(host: &mut Host, lang: Lang) -> Result<String, String> {
    let list = crate::clip::layers(host, lang)?;
    Ok(area_layer_in(&list, lang))
}

/// The same, from a layer list already read.
fn area_layer_in(list: &[Value], lang: Lang) -> String {
    // A layer made in the other language is the same layer, so it is reused and never doubled.
    let existing = list.iter().find_map(|layer| {
        let name = layer.get("name").and_then(Value::as_str)?;
        text::AREA_LAYERS.contains(&name).then(|| name.to_string())
    });
    existing.unwrap_or_else(|| text::area_layer(lang).to_string())
}

/// The area layer's feature count on the map, when it is there at all.
fn present(host: &mut Host, name: &str) -> Result<Option<i64>, String> {
    let layers = host.call("host.layers", json!({}))?;
    Ok(layers
        .as_array()
        .into_iter()
        .flatten()
        .find(|layer| layer.get("name").and_then(Value::as_str) == Some(name))
        .map(|layer| layer.get("features").and_then(Value::as_i64).unwrap_or(0)))
}

/// The same, from a layer list already read.
fn present_in(list: &[Value], name: &str) -> Option<i64> {
    list.iter()
        .find(|layer| layer.get("name").and_then(Value::as_str) == Some(name))
        .map(|layer| layer.get("features").and_then(Value::as_i64).unwrap_or(0))
}

/// The area layer's name, for a command that fills it from its own geometry.
pub fn area_layer_name(host: &mut Host, lang: Lang) -> Result<String, String> {
    area_layer(host, lang)
}

/// Fills the area layer with one feature per polygon, so a unit with exclaves keeps them all.
pub fn fill_polygons(
    host: &mut Host,
    name: &str,
    rings: &[Vec<[f64; 2]>],
    lang: Lang,
) -> Result<(), String> {
    let answer = host.call(
        "layer.template",
        json!({ "template": "areas", "name": format!("{name} (new)") }),
    )?;
    let made = answer
        .get("layer")
        .cloned()
        .ok_or_else(|| text::area_failed(lang))?;
    host.call("edit.enable", json!({ "on": true }))?;
    for ring in rings {
        host.call(
            "edit.addFeature",
            json!({ "layer": made.clone(), "geometry": { "type": "Polygon", "coordinates": [ring] } }),
        )?;
    }
    // The old layer goes last: a failure above leaves the area as it was.
    if present(host, name)?.is_some() {
        host.call("layer.remove", json!({ "layer": [name] }))?;
    }
    host.call("layer.rename", json!({ "layer": made, "name": name }))?;
    Ok(())
}

/// The box around every ring of a shape.
pub fn bounds_of(rings: &[Vec<[f64; 2]>]) -> [f64; 4] {
    let mut extent = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for ring in rings {
        let box_lon = bounds(ring);
        extent[0] = extent[0].min(box_lon[0]);
        extent[1] = extent[1].min(box_lon[1]);
        extent[2] = extent[2].max(box_lon[2]);
        extent[3] = extent[3].max(box_lon[3]);
    }
    extent
}

/// Makes the area layer hold `ring`, building the new layer before the old one goes.
fn refill(host: &mut Host, name: &str, ring: &[[f64; 2]], lang: Lang, replace: bool) -> Result<(), String> {
    let answer = host.call(
        "layer.template",
        json!({ "template": "areas", "name": format!("{name} (new)") }),
    )?;
    let made = answer
        .get("layer")
        .cloned()
        .ok_or_else(|| text::area_failed(lang))?;
    host.call("edit.enable", json!({ "on": true }))?;
    host.call(
        "edit.addFeature",
        json!({ "layer": made.clone(), "geometry": { "type": "Polygon", "coordinates": [ring] } }),
    )?;
    // The old layer goes last: a failure above leaves the area as it was.
    if replace {
        host.call("layer.remove", json!({ "layer": [name] }))?;
    }
    host.call("layer.rename", json!({ "layer": made, "name": name }))?;
    Ok(())
}

/// Replaces the drawn shape with its bounding box, so the layer shows the ground the model covers.
pub fn snap(host: &mut Host, name: &str, box_lon: [f64; 4], lang: Lang) -> Result<(), String> {
    let replace = present(host, name)?.is_some();
    refill(host, name, &ring(box_lon), lang, replace)
}

/// A closed ring around a `[west, south, east, north]` box.
fn ring(extent: [f64; 4]) -> Vec<[f64; 2]> {
    let [w, s, e, n] = extent;
    vec![[w, s], [e, s], [e, n], [w, n], [w, s]]
}

/// The box in kilometres, measured on the projection the model uses.
fn size_km(extent: [f64; 4]) -> (f64, f64) {
    let [w, s, e, n] = extent;
    let (x0, y0) = gk92::forward(w, s);
    let (x1, y1) = gk92::forward(e, n);
    ((x1 - x0).abs() / 1000.0, (y1 - y0).abs() / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

/// A small deterministic generator, so a fuzz case failing here fails everywhere.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Lcg(seed | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

    fn feature(ring: &[(f64, f64)]) -> Value {
        let coordinates: Vec<Value> = ring.iter().map(|(x, y)| json!([x, y])).collect();
        json!({
            "type": "Feature",
            "properties": {},
            "geometry": { "type": "Polygon", "coordinates": [coordinates] }
        })
    }

    #[test]
    fn every_mode_key_reads_back() {
        for mode in [Mode::View, Mode::Drawn] {
            assert_eq!(
                match mode.key() {
                    "widok" => Mode::View,
                    _ => Mode::Drawn,
                },
                mode
            );
        }
    }

    #[test]
    fn the_ring_closes_on_the_first_corner() {
        let ring = ring([16.9, 52.4, 17.0, 52.5]);
        assert_eq!(ring.len(), 5);
        assert_eq!(ring[0], ring[4]);
        assert_eq!(ring[0], [16.9, 52.4]);
        assert_eq!(ring[2], [17.0, 52.5]);
    }

    #[test]
    fn a_box_of_one_degree_reads_in_kilometres() {
        let (width, height) = size_km([16.0, 52.0, 17.0, 53.0]);
        assert!(width > 40.0 && width < 120.0, "width {width}");
        assert!(height > 100.0 && height < 120.0, "height {height}");
    }

    #[test]
    fn a_view_rectangle_is_read_from_the_geometry() {
        let view = [(16.9, 52.4), (17.0, 52.4), (17.0, 52.5), (16.9, 52.5), (16.9, 52.4)];
        assert_eq!(Mode::of(&[feature(&view)]), Some(Mode::View));
        // A triangle, and a shape drawn twice, are not the view's rectangle.
        let triangle = [(16.9, 52.4), (17.0, 52.4), (17.0, 52.5), (16.9, 52.4)];
        assert_eq!(Mode::of(&[feature(&triangle)]), Some(Mode::Drawn));
        assert_eq!(Mode::of(&[feature(&view), feature(&view)]), Some(Mode::Drawn));
        assert_eq!(Mode::of(&[]), None, "an empty layer says nothing");
    }
    /// A box the panel or a script gives: its degrees, and a refusal for what is no box.
    #[test]
    fn a_picked_box_is_read_in_degrees() {
        let place = json!({
            "bbox": [16.9, 52.4, 17.0, 52.5],
            "extent": [-1, -2, 3, 4],
            "crs": "EPSG:3857"
        });
        assert_eq!(pick_box(&place), Some([16.9, 52.4, 17.0, 52.5]));
        // A point is not a box, so the pick that runs this command must be a box pick.
        assert_eq!(pick_box(&json!({"lon": 16.9, "lat": 52.4})), None);
        assert_eq!(pick_box(&json!({"bbox": [16.9, 52.4, 17.0]})), None);
        // A box with no extent, and one across the antimeridian, are refused rather than guessed.
        assert_eq!(pick_box(&json!({"bbox": [17.0, 52.4, 17.0, 52.4]})), None);
        assert_eq!(pick_box(&json!({"bbox": [170.0, 52.4, -170.0, 52.5]})), None);
    }

    /// Boxes a script can send: wrong lengths, inverted corners, huge numbers, non-numbers.
    #[test]
    fn a_box_from_a_script_is_read_or_refused_but_never_a_panic() {
        let mut rng = Lcg::new(7);
        let pool = [0.0_f64, -1.0, 16.9, 52.4, 180.0, 360.0, 1e300, f64::NAN, f64::INFINITY];
        let bad = json!({"bbox": "16.9,52.4"});
        assert!(read_box(&bad).is_none());
        assert!(read_box(&json!({"bbox": [16.9, 52.4, 17.0]})).is_none());
        assert!(read_box(&json!({"bbox": [17.0, 52.4, 16.9, 52.5]})).is_none());
        for _ in 0..500 {
            let count = rng.below(6) as usize;
            let values: Vec<Value> = (0..count)
                .map(|_| json!(rng.pick(&pool)))
                .collect();
            let params = json!({ "bbox": values });
            // Only a sane box comes back, and a bad one is a refusal rather than a panic.
            if let Some(box_lon) = read_box(&params) {
                assert!(box_lon[2] > box_lon[0] && box_lon[3] > box_lon[1], "{box_lon:?}");
            }
        }
    }

    /// Geometry a script can send: deep nesting, mixed types, a stray number pair.
    #[test]
    fn a_shape_from_a_script_is_walked_to_a_stop() {
        let mut rng = Lcg::new(11);
        for _ in 0..200 {
            let depth = rng.below(12) as usize;
            let mut value = json!([[16.9, 52.4], [17.0, 52.5]]);
            for _ in 0..depth {
                value = json!([value, "x", 3]);
            }
            let mut points = Vec::new();
            collect_points(&value, &mut points, 0);
            assert!(points.len() <= 200_000);
        }
    }

}
