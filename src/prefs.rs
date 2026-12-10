//! The plugin's settings: the host's own store, and the file a tool reads between commands.
//!
//! `host.settings` keeps a plugin's choices under its id: they survive an update, and an uninstall
//! erases them. A tool cannot ask the host for anything, and the ask mark and the clip tick decide
//! what a tool does, so every command mirrors the host's answer into the cache for the tools.

use crate::cache::{self, Settings};
use crate::host::Host;
use serde_json::json;

/// The settings the host holds, mirrored to the file a tool reads.
///
/// A host that does not know `host.settings` leaves the file as the source, so an older RustGIS
/// still applies the choices it stored itself.
pub fn load(host: &mut Host) -> Settings {
    match host.call("host.settings", json!({})) {
        Ok(stored) => {
            let settings = Settings::of(&stored);
            cache::remember_settings(&settings);
            settings
        }
        Err(_) => cache::settings(),
    }
}

/// Saves the settings into the host's store, and into the file a tool reads.
pub fn save(host: &mut Host, settings: &Settings) -> Result<(), String> {
    let values = json!({
        "ask_mb": settings.ask_mb,
        "clip_unit": settings.clip_unit,
        "dem_cell": settings.dem_cell,
        "dem_look": settings.dem_look,
        "dem_relief": settings.dem_relief,
        "dem_terrain": settings.dem_terrain,
        "dem_exaggeration": settings.dem_exaggeration,
    });
    host.call("host.setSettings", json!({ "values": values }))?;
    cache::remember_settings(settings);
    Ok(())
}

/// The settings a tool reads, which the last command mirrored from the host.
pub fn for_tool() -> Settings {
    cache::settings()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The host's answer is a plain object; anything else in it leaves the defaults.
    #[test]
    fn a_stored_answer_is_read_as_settings() {
        let stored = json!({ "ask_mb": 250, "clip_unit": false });
        let settings = Settings::of(&stored);
        assert_eq!(settings.ask_mb, 250);
        assert!(!settings.clip_unit);
        // A key the plugin no longer writes is ignored rather than carried over.
        let old = json!({ "confirm_large": true, "limit_mb": 25 });
        assert_eq!(Settings::of(&old).ask_mb, 300);
    }
}
