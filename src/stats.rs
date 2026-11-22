//! Zonal statistics: a raster's values under a polygon layer, one row per zone.
//!
//! The engine computes them (`gp.zonalStats`); this module names the layers and reports the
//! statistics the user asked for. The engine reads both layers in their own coordinate systems,
//! so a PL-1992 parcel layer and a PL-1992 model need no conversion here.

use crate::host::Host;
use crate::text::{self, Lang};
use serde_json::{json, Value};

/// The statistics the engine computes, in the order the help names them.
const STATS: &[&str] = &["mean", "min", "max", "sum", "count", "stddev"];

/// Adds the zones with one column per statistic.
pub fn run(host: &mut Host, params: &Value, lang: Lang) -> Result<Value, String> {
    let raster = layer_param(params, "raster").ok_or_else(|| text::stats_needs_raster(lang))?;
    let polygons = layer_param(params, "polygons").ok_or_else(|| text::stats_needs_zones(lang))?;
    let stats = asked_stats(params, lang)?;
    let answer = host.call(
        "gp.zonalStats",
        json!({ "raster": raster, "polygons": polygons, "stats": stats }),
    )?;
    let name = added_name(host, &answer, &polygons, lang);
    let said = text::stats_done(lang, &name, &summary(&stats));
    host.notify(&said);
    Ok(json!({ "layer": name, "stats": stats, "note": said }))
}

/// A layer name from the request, trimmed, when it names one.
fn layer_param(params: &Value, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

/// The name of the layer the engine added: its answer's id, read back from the map.
fn added_name(host: &mut Host, answer: &Value, polygons: &str, lang: Lang) -> String {
    let id = answer.get("layer").and_then(Value::as_i64);
    let listed = crate::clip::layers(host, lang).ok();
    listed
        .iter()
        .flatten()
        .find(|layer| layer.get("id").and_then(Value::as_i64) == id)
        .and_then(|layer| layer.get("name").and_then(Value::as_str))
        .map(str::to_string)
        .unwrap_or_else(|| format!("{polygons}_ZonalStats"))
}

/// The statistics to ask for: `all`, or the names a script gave, comma separated or as a list.
fn asked_stats(params: &Value, lang: Lang) -> Result<Value, String> {
    let Some(asked) = params.get("stats") else {
        return Ok(json!("all"));
    };
    if let Some(values) = asked.as_array() {
        let mut named = Vec::new();
        for value in values {
            let word = value.as_str().map(str::trim).unwrap_or_default();
            named.push(checked(word, lang)?);
        }
        if named.is_empty() {
            return Ok(json!("all"));
        }
        return Ok(json!(named));
    }
    let asked = asked.as_str().map(str::trim).unwrap_or_default();
    if asked.is_empty() || asked.eq_ignore_ascii_case("all") {
        return Ok(json!("all"));
    }
    let mut named = Vec::new();
    for word in asked.split(',') {
        named.push(checked(word, lang)?);
    }
    Ok(json!(named))
}

/// One statistic name, lower-cased, or the message that names the ones the engine takes.
fn checked(word: &str, lang: Lang) -> Result<String, String> {
    let word = word.trim().to_ascii_lowercase();
    if !STATS.contains(&word.as_str()) {
        return Err(text::stats_unknown(lang, &word));
    }
    Ok(word)
}

/// How the notice names the statistics: all six, or the ones asked for.
fn summary(stats: &Value) -> String {
    match stats {
        Value::Array(names) => names
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", "),
        _ => "mean, min, max, sum, count, stddev".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_the_default_and_the_whole_word() {
        assert_eq!(asked_stats(&json!({}), Lang::En).unwrap(), json!("all"));
        assert_eq!(asked_stats(&json!({"stats": "all"}), Lang::En).unwrap(), json!("all"));
        assert_eq!(asked_stats(&json!({"stats": " ALL "}), Lang::En).unwrap(), json!("all"));
    }

    #[test]
    fn a_list_is_split_and_lower_cased() {
        let asked = asked_stats(&json!({"stats": "Mean, MIN"}), Lang::En).unwrap();
        assert_eq!(asked, json!(["mean", "min"]));
        let listed = asked_stats(&json!({"stats": ["max", "count"]}), Lang::En).unwrap();
        assert_eq!(listed, json!(["max", "count"]));
    }

    #[test]
    fn an_unknown_statistic_names_the_ones_that_exist() {
        let error = asked_stats(&json!({"stats": "median"}), Lang::En).unwrap_err();
        assert!(error.contains("median"), "{error}");
        assert!(error.contains("stddev"), "{error}");
    }

    #[test]
    fn the_summary_names_every_statistic_for_all() {
        assert_eq!(summary(&json!("all")), "mean, min, max, sum, count, stddev");
        assert_eq!(summary(&json!(["mean", "max"])), "mean, max");
    }
}
