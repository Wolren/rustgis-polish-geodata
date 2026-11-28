//! The download tools: a form in the Tools pane, with a dataset choice and an area layer.
//!
//! There is one tool per catalogue group, and nothing else downloads a WFS type: a command would
//! hold the interface for the length of the download. The tools share this code; the group only
//! decides which titles the form offers.
//!
//! Tools run without access to the map (no host requests), so the area is a layer the user names:
//! its features' bounding box, or only its selected features, which RustGIS hands over. Nothing is
//! inferred, so a click cannot take the whole country by surprise. What the tool returns is added
//! to the project by RustGIS, with undo.

use crate::cache;
use crate::catalog;
use crate::filter;
use crate::host;
use crate::sheets;
use crate::text::{self, Lang};
use crate::wfs;
use serde_json::{json, Value};

pub fn run(request: &Value, lang: Lang) -> Result<Value, String> {
    // The sheet downloader and the register update name no dataset, so they run before `dane`.
    match request.get("id").and_then(Value::as_str) {
        Some("pobierz-arkusze") => return sheets::run(request, lang),
        Some("pobierz-model") => return crate::nmt::download(request, lang),
        Some("granice") => return crate::granice::tool(request, lang),
        Some("geokoduj-csv") => return crate::uug::geocode_csv(request, lang),
        Some("dzialki-csv") => return crate::uldk::parcels_csv(request, lang),
        Some("aktualizuj-rejestr") => {
            let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
            return crate::zrodla::update(&params, lang);
        }
        _ => {}
    }
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let label = params
        .get("dane")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if label.trim().is_empty() {
        return Err(text::pick_dataset(lang));
    }
    let layer = catalog::wfs_by_label(label).ok_or_else(|| text::unknown_dataset(lang, label))?;
    let area = params
        .get("obszar")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| text::pick_area(lang))?;
    // The box may have been drawn under the other language's name.
    let layers = request.get("layers");
    let (area, features_of_area) = match layers.and_then(|l| l.get(area)) {
        Some(found) => (area, found),
        None => {
            let other = text::AREA_LAYERS
                .iter()
                .find(|name| **name != area)
                .copied();
            match other.and_then(|name| layers.and_then(|l| l.get(name)).map(|found| (name, found)))
            {
                Some((name, found)) => (name, found),
                None => return Err(text::area_not_passed(lang, area)),
            }
        }
    };
    let bbox = bbox_of(features_of_area).ok_or_else(|| text::area_no_geometry(lang, area))?;
    // The services hold Polish data: a world box clamps to Poland before the requests.
    let inside = bbox[0] >= catalog::POLAND[0]
        && bbox[1] >= catalog::POLAND[1]
        && bbox[2] <= catalog::POLAND[2]
        && bbox[3] <= catalog::POLAND[3];
    let bbox = [
        bbox[0].max(catalog::POLAND[0]),
        bbox[1].max(catalog::POLAND[1]),
        bbox[2].min(catalog::POLAND[2]),
        bbox[3].min(catalog::POLAND[3]),
    ];
    if bbox[0] >= bbox[2] || bbox[1] >= bbox[3] {
        return Err(text::area_outside_poland(lang, area));
    }

    // A tool request carries no panel: the form's tick arrives as a parameter, as the box always does.
    let clear = params.get("clear").and_then(Value::as_bool).unwrap_or(false);
    let confirm = params.get("confirm").and_then(Value::as_bool).unwrap_or(false);
    // The cache goes before the first request, so the click that asked for fresh data gets it.
    let cleared = if clear { cache::clear().ok() } else { None };

    // The polygon the service filters with, shared by the count, the sample and the download.
    let filter = if layer.bbox_crs || !inside {
        None
    } else {
        filter::polygon_filter(layer, features_of_area).ok()
    };
    // The size goes before the first byte: over the mark the tool answers with the reason.
    let mark = crate::prefs::for_tool().ask_mb;
    if let Some(megabytes) = wfs::estimate(layer, bbox, filter.as_deref(), lang) {
        if crate::gate::over(megabytes, mark, confirm) {
            return Ok(json!({
                "layers": [],
                "messages": [text::confirm_needed(lang, &layer.name, megabytes, mark as f64)],
            }));
        }
    }

    // The form's own number wins, then the mark, so a script can raise one run.
    let limit = match crate::number::of(&params, "limit_mb") {
        Some(mb) if mb > 0 => (mb as f64 * 1e6) as u64,
        Some(_) => u64::MAX,
        None => crate::gate::limit(confirm),
    };
    let download = {
        let mut report = |text: &str| host::progress_line(text);
        // A world rectangle filter returns nothing from the Polish services: the box alone does.
        let polygon = if inside { Some(features_of_area) } else { None };
        wfs::fetch(layer, bbox, polygon, None, &mut report, lang, limit)?
    };
    let megabytes = download.bytes as f64 / 1e6;
    if download.features.is_empty() {
        return Err(text::no_features(lang, layer.name));
    }

    let total = download.features.len();
    let mut messages = Vec::new();
    if let Some((files, bytes)) = cleared {
        messages.push(text::cache_cleared(lang, files, bytes as f64 / 1e6));
    }
    messages.push(text::count_size(lang, layer.name, total, download.bytes));
    let mark = crate::prefs::for_tool().ask_mb as f64;
    if download.limit_hit && !confirm {
        messages.push(text::download_too_big(lang, layer.name, megabytes, mark));
    }
    if download.limit_hit && confirm {
        messages.push(text::download_stopped_at(
            lang,
            layer.name,
            megabytes,
            crate::gate::ceiling(crate::prefs::for_tool().ask_mb),
        ));
    }
    if download.truncated {
        messages.push(text::truncated_at(lang, layer.name, total));
    }
    if download.failed > 0 {
        messages.push(text::shortfall(lang, download.failed));
    }
    if let Some(problem) = download.fallback {
        messages.push(text::bbox_used(lang, problem));
    }
    if download.unfiltered {
        messages.push(text::service_ignores_area(lang, &layer.name));
    }
    let collection = json!({ "type": "FeatureCollection", "features": download.features });
    Ok(json!({
        "layers": [{ "name": layer.name, "geojson": collection }],
        "messages": messages
    }))
}

/// The bounding box of a FeatureCollection's geometry, `[west, south, east, north]`.
fn bbox_of(collection: &Value) -> Option<[f64; 4]> {
    let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut found = false;
    if let Some(features) = collection.get("features").and_then(Value::as_array) {
        for feature in features {
            if let Some(geometry) = feature.get("geometry") {
                coordinates(geometry, &mut bbox, &mut found);
            }
        }
    }
    found.then_some(bbox)
}

fn coordinates(value: &Value, bbox: &mut [f64; 4], found: &mut bool) {
    if let Some(array) = value.as_array() {
        if array.len() >= 2 && array[0].is_number() && array[1].is_number() {
            let (lon, lat) = (
                array[0].as_f64().unwrap_or(0.0),
                array[1].as_f64().unwrap_or(0.0),
            );
            bbox[0] = bbox[0].min(lon);
            bbox[1] = bbox[1].min(lat);
            bbox[2] = bbox[2].max(lon);
            bbox[3] = bbox[3].max(lat);
            *found = true;
        } else {
            for item in array {
                coordinates(item, bbox, found);
            }
        }
    } else if let Some(object) = value.as_object() {
        if let Some(inner) = object.get("coordinates") {
            coordinates(inner, bbox, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_tool_runs_before_the_dataset_lookup() {
        // No `dane`, and a blank folder: the route must reach the sheet tool, not the catalogue.
        let request = json!({
            "kind": "tool",
            "id": "pobierz-arkusze",
            "lang": "en",
            "params": { "skorowidz": "Skorowidz", "folder": "  " },
            "layers": {}
        });
        let error = run(&request, Lang::En).unwrap_err();
        assert!(error.contains("folder"), "{error}");
    }

    #[test]
    fn takes_the_bbox_of_a_collection() {
        let fc = json!({
            "type": "FeatureCollection",
            "features": [
                {"type": "Feature", "geometry": {"type": "Point", "coordinates": [21.0, 52.2]}, "properties": {}},
                {"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [[[21.1, 52.1], [21.2, 52.3], [21.15, 52.25], [21.1, 52.1]]]}, "properties": {}}
            ]
        });
        assert_eq!(bbox_of(&fc), Some([21.0, 52.1, 21.2, 52.3]));
    }

    #[test]
    fn has_no_bbox_without_geometry() {
        assert_eq!(
            bbox_of(&json!({"type": "FeatureCollection", "features": []})),
            None
        );
    }

    #[test]
    fn answers_in_the_requested_language() {
        let request = |lang: &str| {
            json!({
                "kind": "tool",
                "id": "pobierz-adresy",
                "lang": lang,
                "params": { "dane": "Działki", "obszar": "Area to download" },
                "layers": {}
            })
        };
        let english = run(&request("en"), Lang::En).unwrap_err();
        let polish = run(&request("pl"), Lang::Pl).unwrap_err();
        assert!(english.contains("was not passed in"), "{english}");
        assert!(polish.contains("nie przekazano"), "{polish}");
    }
}
