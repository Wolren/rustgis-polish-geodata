//! Adds one layer of a WMS, or one type of a WFS, from an address the catalogues do not hold.

use crate::host::Host;
use crate::text::{self, Lang};
use serde_json::{json, Value};

/// Adds the layer the request names, and answers what the app did with it.
///
/// A WMS needs its layer name, which may list several separated by commas; a WFS needs its type
/// name. The app asks the service for its capabilities, so a wrong name fails with its own words.
pub fn add(host: &mut Host, params: &Value, lang: Lang) -> Result<Value, String> {
    let url = named(params, &["url", "adres"]).ok_or_else(|| text::service_needs_url(lang))?;
    let layer = named(params, &["warstwa", "layer", "typ"]).ok_or_else(|| text::service_needs_layer(lang))?;
    let asked = named(params, &["rodzaj", "kind", "type"]).unwrap_or_else(|| "wms".to_string());
    let kind = match asked.to_ascii_lowercase().as_str() {
        "wms" => "wms",
        "wfs" => "wfs",
        _ => return Err(text::service_bad_kind(lang)),
    };
    let name = named(params, &["nazwa", "name"]).unwrap_or_else(|| layer.clone());
    // A WFS carries feature data, so it takes what is on screen: a whole type may hold millions.
    let mut call = json!({ "url": url, "type": kind, "layer": layer, "name": name });
    if kind == "wfs" {
        call["bbox"] = json!("view");
    }
    let answer = host.call("service.add", call)?;
    host.notify(&text::service_added(lang, &name, &layer));
    Ok(json!({
        "name": name,
        "type": kind,
        "layer": layer,
        "url": url,
        "answer": answer,
    }))
}

/// A text parameter under any of its names, trimmed, empty as absent.
fn named(params: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        params
            .get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parameter_is_read_under_its_english_or_polish_name() {
        let params = json!({ "adres": " https://server/ows ", "typ": "gugik:x", "nazwa": "" });
        assert_eq!(named(&params, &["url", "adres"]).as_deref(), Some("https://server/ows"));
        assert_eq!(named(&params, &["warstwa", "typ"]).as_deref(), Some("gugik:x"));
        assert_eq!(named(&params, &["nazwa", "name"]), None, "an empty text is absent");
    }
}
