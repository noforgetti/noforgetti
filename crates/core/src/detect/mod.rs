//! Knowing when a call starts and ends, which app it runs in and what it is called.
//!
//! A call is an app from the catalogue (`apps`) using the microphone: Teams, Zoom, 3CX, WhatsApp and the others,
//! or a browser while one of its windows shows a meeting. `Monitor` looks on its own thread, every 2 s while one may be on, and
//! reports `Event`s; the rules (apps switched off, start mode, remembered titles, pause) come from
//! `config::Recording`. What only one system can see lives in `windows.rs` / `macos.rs` behind the same few
//! functions; everything that decides is platform-neutral and tested everywhere.
//!
//! ```ignore
//! let monitor = detect::Monitor::start(&config.recording, move |event| tx.send(event).ok());
//! monitor.update(&config.recording);   // after a settings change
//! monitor.recording_by_hand(true);     // the user pressed "Record"
//! ```

pub mod apps;
mod monitor;
pub mod title;

#[cfg(windows)]
pub mod callwin;
#[cfg(target_os = "macos")]
#[path = "callwin_macos.rs"]
pub mod callwin;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as platform;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use self::macos as platform;

pub use apps::{APPS, App, Group};
pub use monitor::{Event, Monitor};
pub use platform::{Probe, attention, microphone_blocked, window_titles};
#[cfg(target_os = "macos")]
pub use platform::{ask_for_microphone, microphone_unasked, report, system_audio_allowed};
#[cfg(windows)]
pub(crate) use platform::{Processes, active_sessions};

/// For tests of what follows a call (development builds): the app named in this file is on the microphone, none if it is
/// empty, and what really goes on on this computer does not count.
fn made_up() -> Option<Vec<String>> {
    let file = std::env::var_os("NOFORGETTI_FAKE_CALL").filter(|_| cfg!(debug_assertions))?;
    Some(std::fs::read_to_string(file).unwrap_or_default().split_whitespace().map(String::from).collect())
}

/// Whether the system keeps this app from hearing the others.
pub fn system_audio_blocked() -> bool {
    #[cfg(target_os = "macos")]
    return system_audio_allowed() == Some(false);
    #[cfg(not(target_os = "macos"))]
    false
}

/// What the system says about interrupting the user right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attention {
    Free,
    /// Presenting, or a full-screen app or game: the call card makes way for the small pill.
    Presenting,
    /// Windows' quiet time (the first hour after setting up) or nobody at the screen (locked, screen saver).
    /// Only system notifications care; the card shows a running recording and appears anyway.
    Quiet,
}
