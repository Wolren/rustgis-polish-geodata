//! The confirmation gate a download passes before its first byte.
//!
//! A plugin cannot open a dialog: the box is the download form's tick, and a command without a form
//! asks for a second press of the same button. One mark serves every download, so a user learns one
//! rule: a run above the panel's ask size stops and names the size before it fetches.

use crate::cache;
use crate::text::{self, Lang};

/// The most a confirmed run may take, so one click cannot ask for the whole country.
pub const CEILING_MB: f64 = 256.0;

/// Whether a run of this size needs the confirmation.
pub fn over(megabytes: f64, mark_mb: i64, confirm: bool) -> bool {
    !confirm && megabytes > mark_mb as f64
}

/// Refuses a tool run above the mark unless the form's tick confirmed it.
pub fn check(name: &str, megabytes: f64, confirm: bool, lang: Lang) -> Result<(), String> {
    let mark = cache::settings().ask_mb;
    if !over(megabytes, mark, confirm) {
        return Ok(());
    }
    Err(text::confirm_needed(lang, name, megabytes, mark as f64))
}

/// A command's box: the first press leaves the size waiting, the second one within the window runs.
///
/// Answers true when the size needed the press, so the caller knows it may take the ceiling.
pub fn second_press(key: &str, name: &str, megabytes: f64, lang: Lang) -> Result<bool, String> {
    let mark = cache::settings().ask_mb;
    if megabytes <= mark as f64 {
        cache::forget_confirm();
        return Ok(false);
    }
    let now = std::time::SystemTime::now();
    if cache::pending_confirm(now).as_deref() == Some(key) {
        cache::forget_confirm();
        return Ok(true);
    }
    cache::remember_confirm(key, now);
    Err(text::confirm_press(lang, name, megabytes, mark as f64, cache::CONFIRM_SECONDS))
}

/// A click that set no option asks once, so a stray ribbon press never starts a large download.
pub fn ask_click(key: &str, name: &str, area: &str, megabytes: f64, lang: Lang) -> Result<(), String> {
    let now = std::time::SystemTime::now();
    if cache::pending_confirm(now).as_deref() == Some(key) {
        cache::forget_confirm();
        return Ok(());
    }
    cache::remember_confirm(key, now);
    Err(text::click_asks(lang, name, area, megabytes, cache::CONFIRM_SECONDS))
}

/// The byte stop a run takes: the mark unconfirmed, the ceiling with the tick.
pub fn limit(confirm: bool) -> u64 {
    let mark = cache::settings().ask_mb as f64;
    let megabytes = if confirm { CEILING_MB.max(mark) } else { mark };
    (megabytes * 1e6) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_above_the_mark_needs_the_tick() {
        assert!(!over(49.9, 50, false));
        assert!(!over(50.0, 50, false));
        assert!(over(50.1, 50, false));
    }

    #[test]
    fn the_tick_takes_any_size() {
        assert!(!over(4_000.0, 50, true));
    }

    #[test]
    fn a_raised_mark_moves_the_threshold() {
        assert!(!over(180.0, 200, false));
        assert!(over(210.0, 200, false));
    }
}
