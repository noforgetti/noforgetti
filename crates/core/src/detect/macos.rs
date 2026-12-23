//! macOS: a stub with the same interface as `windows.rs` that finds nothing yet, so the app builds and
//! automatic recording simply never starts. The MacBook fills it in; nothing outside this file changes.
//!
//! What it must do:
//! - `Probe::mic_users`: the processes using a microphone now, as bundle ids (the catalogue's `App::macos`
//!   and `apps::BROWSERS` list them). Core Audio, through `cidre`: poll `kAudioHardwarePropertyProcessObjectList`
//!   and keep the process objects whose `kAudioProcessPropertyIsRunningInput` is true (it has no listener, so
//!   poll), map each PID to its app with `NSRunningApplication` (bundle id), and fold helper processes into
//!   their app (Teams helpers, "Google Chrome Helper" → `com.google.Chrome`, Safari's `com.apple.WebKit.GPU`
//!   → `com.apple.Safari`). Leave Noforgetti's own process out. Cheap gate first: the default input device's
//!   `kAudioDevicePropertyDeviceIsRunningSomewhere` (the orange dot) is false most of the time.
//! - Check the bundle ids in `apps::APPS` on a real Mac (`osascript -e 'id of app "Zoom"'`) and add the
//!   missing ones (GoTo, 3CX, RingCentral, Dialpad, Aircall, Swyx, Cloudya, Zoiper, Linphone).
//! - `window_titles`: window names need the Screen Recording permission, which Noforgetti does not ask for.
//!   Without titles a browser call cannot be told from dictation, and calls get the stand-in title.
//! - `microphone_blocked`: whether the microphone permission was denied (`AVCaptureDevice.authorizationStatus`).
//! - `attention`: presenting or full screen, if macOS says so; otherwise `Attention::Free`.

use super::Attention;

pub struct Probe;

impl Probe {
    pub fn new() -> Self {
        Probe
    }

    /// Whether the system tells when a program opens the microphone (Windows).
    pub fn watch(&mut self, _tell: impl Fn() + Send + Sync + 'static) -> bool {
        false
    }

    pub fn watch_on(&mut self) -> bool {
        false
    }

    pub fn mic_users(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// Whether this app has a playback running, silent or not (`kAudioProcessPropertyIsRunningOutput`).
    pub fn plays(&mut self, _process: &str) -> bool {
        true
    }

    /// Whether this app plays something that can be heard now (`kAudioProcessPropertyIsRunningOutput`, and a level).
    pub fn is_heard(&mut self, _process: &str) -> bool {
        false
    }
}

pub fn window_titles(_process: &str) -> Vec<String> {
    Vec::new()
}

pub fn microphone_blocked() -> bool {
    false
}

pub fn attention() -> Attention {
    Attention::Free
}
