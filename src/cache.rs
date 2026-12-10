//! A small on-disk cache for WFS pages.
//!
//! GUGiK's answers are big (a country's counties is 42 MB) and change slowly. Caching each
//! exact request for a week turns a repeated download into a file read. The key is the request
//! URL, hashed with FNV-1a; the cache is per user, under the app's data folder.

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// How long an answer is reused.
pub const TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub fn dir() -> PathBuf {
    root().join("cache")
}

/// Where a downloaded ASCII model is kept: named by its box, so a second click costs no download.
pub fn dem_file(name: &str) -> PathBuf {
    dem_dir().join(name)
}

/// The mode of the last draw command, kept next to the cache so a model reads it in any session.
pub fn area_mode_file() -> PathBuf {
    root().join("area.mode")
}

/// The run a first press measured and left waiting for its confirmation.
pub fn confirm_file() -> PathBuf {
    root().join("confirm.wait")
}

/// How long a measured run waits for the second press.
pub const CONFIRM_SECONDS: u64 = 120;

/// The key a first press measured, when it is still fresh enough to confirm.
pub fn pending_confirm(now: SystemTime) -> Option<String> {
    let text = fs::read_to_string(confirm_file()).ok()?;
    let (key, at) = text.trim().split_once(' ')?;
    let at: u64 = at.parse().ok()?;
    let seconds = now.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
    (seconds >= at && seconds - at <= CONFIRM_SECONDS).then(|| key.to_string())
}

pub fn remember_confirm(key: &str, now: SystemTime) {
    let seconds = now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
    let _ = fs::write(confirm_file(), format!("{key} {seconds}"));
}

pub fn forget_confirm() {
    let _ = fs::remove_file(confirm_file());
}

/// The register the update tool wrote, if it wrote one; the plugin falls back to its own copy.
pub fn register_file() -> PathBuf {
    root().join("eziudp.json")
}

/// The panel's choices, kept in RustGIS's own plugin settings and mirrored beside the cache.
#[derive(Clone)]
pub struct Settings {
    /// The size a run is confirmed above, in megabytes.
    pub ask_mb: i64,
    /// Whether a typed download is cut to the unit's boundary, on unless the user turns it off.
    pub clip_unit: bool,
    /// The cell the next elevation model asks for, in metres.
    pub dem_cell: u32,
    /// The next model's look: `colours`, `classes` or `shading`.
    pub dem_look: String,
    /// The light a shading look uses: `none` keeps the plain hillshade, else a relief preset.
    pub dem_relief: String,
    /// Whether the next model becomes the scene's 3D terrain.
    pub dem_terrain: bool,
    /// The vertical scale the next model gets.
    pub dem_exaggeration: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ask_mb: 300,
            clip_unit: true,
            dem_cell: 1,
            dem_look: "colours".to_string(),
            dem_relief: "none".to_string(),
            dem_terrain: true,
            dem_exaggeration: 1.0,
        }
    }
}

impl Settings {
    /// The settings a stored file holds, the defaults for anything it lacks or garbles.
    pub fn of(value: &serde_json::Value) -> Settings {
        let defaults = Settings::default();
        Settings {
            ask_mb: value
                .get("ask_mb")
                .and_then(serde_json::Value::as_i64)
                .filter(|mb| (5..=500).contains(mb))
                .unwrap_or(defaults.ask_mb),
            clip_unit: value
                .get("clip_unit")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(defaults.clip_unit),
            dem_cell: value
                .get("dem_cell")
                .and_then(serde_json::Value::as_u64)
                .filter(|cell| (1..=50).contains(cell))
                .map(|cell| cell as u32)
                .unwrap_or(defaults.dem_cell),
            dem_look: value
                .get("dem_look")
                .and_then(serde_json::Value::as_str)
                .filter(|look| ["colours", "classes", "shading"].contains(look))
                .unwrap_or(&defaults.dem_look)
                .to_string(),
            dem_relief: value
                .get("dem_relief")
                .and_then(serde_json::Value::as_str)
                .filter(|relief| crate::nmt::RELIEFS.contains(relief))
                .unwrap_or(&defaults.dem_relief)
                .to_string(),
            dem_terrain: value
                .get("dem_terrain")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(defaults.dem_terrain),
            dem_exaggeration: value
                .get("dem_exaggeration")
                .and_then(serde_json::Value::as_f64)
                .filter(|scale| (0.0..=20.0).contains(scale))
                .unwrap_or(defaults.dem_exaggeration),
        }
    }
}

pub fn settings_file() -> PathBuf {
    root().join("settings.json")
}

/// The settings as last read or written in this process: one command reads them many times.
static SETTINGS: std::sync::Mutex<Option<Settings>> = std::sync::Mutex::new(None);

fn held_settings() -> std::sync::MutexGuard<'static, Option<Settings>> {
    SETTINGS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The stored settings: the file's own values, the defaults for anything it lacks or garbles.
pub fn settings() -> Settings {
    if let Some(settings) = held_settings().as_ref() {
        return settings.clone();
    }
    let settings = fs::read_to_string(settings_file())
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .map(|value| Settings::of(&value))
        .unwrap_or_default();
    *held_settings() = Some(settings.clone());
    settings
}

/// Writes the settings into the file, leaving the scope a run remembered beside them.
pub fn remember_settings(settings: &Settings) {
    // The file is a mirror of the host's store: this process now knows the newest values.
    *held_settings() = Some(settings.clone());
    let mut value: serde_json::Value = fs::read_to_string(settings_file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if !value.is_object() {
        value = serde_json::json!({});
    }
    if let Some(map) = value.as_object_mut() {
        // Two keys an older build read: there is nothing to read them again.
        map.remove("limit_mb");
        map.remove("confirm_large");
        map.insert("ask_mb".to_string(), serde_json::json!(settings.ask_mb));
        map.insert("clip_unit".to_string(), serde_json::json!(settings.clip_unit));
        map.insert("dem_cell".to_string(), serde_json::json!(settings.dem_cell));
        map.insert("dem_look".to_string(), serde_json::json!(settings.dem_look));
        map.insert("dem_relief".to_string(), serde_json::json!(settings.dem_relief));
        map.insert("dem_terrain".to_string(), serde_json::json!(settings.dem_terrain));
        map.insert("dem_exaggeration".to_string(), serde_json::json!(settings.dem_exaggeration));
    }
    let _ = fs::write(settings_file(), format!("{value}\n"));
}

/// The scope the last boundaries run used, so an empty form repeats it.
pub fn last_scope() -> Option<(String, String, String)> {
    let text = fs::read_to_string(settings_file()).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let last = value.get("last_scope")?.as_object()?;
    Some((
        last.get("poziom")?.as_str()?.to_string(),
        last.get("zakres")?.as_str()?.to_string(),
        last.get("filtr")?.as_str()?.to_string(),
    ))
}

/// Keeps the scope a finished run used, beside the download settings.
pub fn remember_scope(poziom: &str, zakres: &str, filtr: &str) {
    let mut value: serde_json::Value = fs::read_to_string(settings_file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if !value.is_object() {
        value = serde_json::json!({});
    }
    value["last_scope"] = serde_json::json!({
        "poziom": poziom, "zakres": zakres, "filtr": filtr
    });
    let _ = fs::write(settings_file(), format!("{value}\n"));
}

pub fn dem_dir() -> PathBuf {
    root().join("dem")
}

fn root() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("RustGIS").join("polish-geodata")
}

pub fn key(url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The cached answer for `url`, when it is younger than [`TTL`].
pub fn get(url: &str) -> Option<String> {
    let path = dir().join(key(url));
    let modified = fs::metadata(&path).ok()?.modified().ok()?;
    let age = SystemTime::now().duration_since(modified).ok()?;
    if age > TTL {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    unpacked(bytes)
}

pub fn put(url: &str, body: &str) {
    let dir = dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = fs::write(dir.join(key(url)), packed(body));
}

/// A body as it sits on disk: gzipped, with the header `get` checks.
fn packed(body: &str) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    if encoder.write_all(body.as_bytes()).is_err() {
        return body.as_bytes().to_vec();
    }
    encoder.finish().unwrap_or_else(|_| body.as_bytes().to_vec())
}

/// A body read back, from a gzipped file or from a plain one a past version wrote.
fn unpacked(bytes: Vec<u8>) -> Option<String> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut text = String::new();
        GzDecoder::new(bytes.as_slice()).read_to_string(&mut text).ok()?;
        return Some(text);
    }
    String::from_utf8(bytes).ok()
}

/// Removes every cached answer; returns how many and how many bytes.
pub fn clear() -> Result<(usize, u64), String> {
    clear_in(&dir())
}

/// Removes the downloaded models; returns how many and how many bytes.
pub fn dem_clear() -> (usize, u64) {
    clear_in(&dem_dir()).unwrap_or((0, 0))
}

fn clear_in(dir: &std::path::Path) -> Result<(usize, u64), String> {
    let dir = dir.to_path_buf();
    if !dir.exists() {
        return Ok((0, 0));
    }
    let mut count = 0usize;
    let mut bytes = 0u64;
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if let Ok(meta) = entry.metadata() {
            bytes += meta.len();
        }
        fs::remove_file(entry.path()).map_err(|e| e.to_string())?;
        count += 1;
    }
    Ok((count, bytes))
}

/// How many answers are stored and how many bytes they take.
pub fn stats() -> (usize, u64) {
    stats_in(&dir())
}

/// How many model files are stored and how many bytes they take.
pub fn dem_stats() -> (usize, u64) {
    stats_in(&dem_dir())
}

/// Whether a file of this name is a finished answer, not a download's leftover.
fn finished(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !name.ends_with(".part") && !name.starts_with('.')
}

fn stats_in(dir: &std::path::Path) -> (usize, u64) {
    let mut count = 0;
    let mut bytes = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if !finished(&entry.file_name().to_string_lossy()) {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    bytes += meta.len();
                    count += 1;
                }
            }
        }
    }
    (count, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_stable_and_distinct() {
        assert_eq!(key("https://a"), key("https://a"));
        assert_ne!(key("https://a"), key("https://b"));
        assert_eq!(key("https://a").len(), 16);
    }

    #[test]
    fn a_body_survives_the_round_trip_and_shrinks() {
        let body = "<gml:pos>16.9256 52.4064</gml:pos>".repeat(10_000);
        let bytes = packed(&body);
        assert!(bytes.starts_with(&[0x1f, 0x8b]), "gzip magic");
        assert!(bytes.len() < body.len() / 2, "{} of {}", bytes.len(), body.len());
        assert_eq!(unpacked(bytes).as_deref(), Some(body.as_str()));
    }

    #[test]
    fn a_plain_file_from_a_past_version_still_reads() {
        assert_eq!(unpacked(b"<wfs/>".to_vec()).as_deref(), Some("<wfs/>"));
    }

    #[test]
    fn a_leftover_is_not_a_stored_answer() {
        assert!(finished("0123456789abcdef"));
        assert!(finished("DTM_PL-KRON86-NH_348129_497807_2317x2193.asc"));
        assert!(!finished("DTM_PL-KRON86-NH_348129_497807_2317x2193.part"));
        assert!(!finished(".DS_Store"));
    }

    #[test]
    fn the_ask_mark_defaults_to_three_hundred_megabytes() {
        assert_eq!(Settings::of(&serde_json::json!({})).ask_mb, 300);
        assert_eq!(Settings::of(&serde_json::json!({"ask_mb": 80})).ask_mb, 80);
    }

    #[test]
    fn a_file_from_before_the_ask_mark_uses_the_default() {
        // An older settings file held a limit in `limit_mb`; that is a different number and is ignored.
        assert_eq!(Settings::of(&serde_json::json!({"limit_mb": 120})).ask_mb, 300);
        assert_eq!(Settings::of(&serde_json::json!({"ask_mb": 70, "limit_mb": 120})).ask_mb, 70);
    }

    #[test]
    fn a_mark_outside_the_slider_falls_back_to_the_default() {
        assert_eq!(Settings::of(&serde_json::json!({"ask_mb": 1})).ask_mb, 300);
        assert_eq!(Settings::of(&serde_json::json!({"ask_mb": 5000})).ask_mb, 300);
        assert_eq!(Settings::of(&serde_json::json!({"ask_mb": "80"})).ask_mb, 300);
        assert_eq!(Settings::of(&serde_json::json!({"limit_mb": 0})).ask_mb, 300);
    }

    #[test]
    fn the_standing_confirm_flag_is_ignored() {
        // A file that still holds the old `confirm_large` tick must not silence the gate.
        let old = serde_json::json!({"confirm_large": true, "limit_mb": 25});
        let settings = Settings::of(&old);
        assert_eq!(settings.ask_mb, 300);
        assert_eq!(Settings::default().ask_mb, 300);
    }
}
