//! macOS: what the Mac plays, as the second track. NOT BUILT YET: it needs a Core Audio process tap
//! (`CATapDescription`, macOS 14.4+) plus the "system audio" permission, and is written and tested on a Mac.
//!
//! What to do here: return the device(s) for the setting `playback` from `wants` as a new kind of `Want`
//! (or add a tap-based source next to the cpal slots in `devices.rs`), feeding `track::Source::push` with
//! mono samples like every other source. Everything else is done: the second track is aligned by the
//! clock, so until then it is a silent file of the right length and the rest of the app runs on the Mac.

use super::devices::Want;

pub fn wants(_playback: &str) -> Vec<Want> {
    log::warn!("system audio capture is not built for this system yet; the second track stays silent");
    Vec::new()
}

/// Roles do not exist outside Windows: the plain default is used.
pub fn default_name(_capture: bool, _communications: bool) -> Option<String> {
    None
}

/// Which devices the call apps use: not looked up here yet, so the defaults are recorded.
pub fn used_by_calls(_capture: bool) -> Vec<String> {
    Vec::new()
}
