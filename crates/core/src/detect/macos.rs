//! What macOS tells about calls: Core Audio lists the programs that have a microphone or a playback open, and the power
//! management lists what keeps the Mac awake, which every call does. Neither needs a permission. The names of other apps'
//! windows would need the one for screen recording, which Noforgetti does not ask for: so calls have no names here.

use super::{Attention, apps};
use crate::{coreaudio, mac};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Duration;

/// Browsers built on Chromium say when a page is connected to others. The rest does not.
const SAYS_CALLS: &[&str] = &[
    "com.google.Chrome", "com.microsoft.edgemac", "com.brave.Browser", "com.operasoftware.Opera", "com.vivaldi.Vivaldi", "company.thebrowser.Browser",
    "company.thebrowser.dia", "ai.perplexity.comet", "com.openai.atlas",
];

/// The others count as heard while something played within this time.
const HEARD: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Probe {
    /// The app of each process that has to do with sound; looked up once.
    apps: HashMap<i32, String>,
}

/// For tests of what follows a call (development builds): the app named in this file is on the microphone, none if it is
/// empty, and what really goes on on this Mac does not count.
fn made_up() -> Option<Vec<String>> {
    let file = std::env::var_os("NOFORGETTI_FAKE_CALL").filter(|_| cfg!(debug_assertions))?;
    Some(std::fs::read_to_string(file).unwrap_or_default().split_whitespace().map(String::from).collect())
}

/// One program that uses sound, as the catalogue knows it.
struct User {
    app: String,
    client: coreaudio::Client,
}

impl Probe {
    pub fn new() -> Self {
        Self::default()
    }

    /// macOS has no reliable word for "a program opened the microphone": it is asked every time.
    pub fn watch(&mut self, _tell: impl Fn() + Send + Sync + 'static) -> bool {
        false
    }

    pub fn watch_on(&mut self) -> bool {
        false
    }

    fn users(&mut self) -> Vec<User> {
        let clients = coreaudio::clients();
        self.apps.retain(|pid, _| clients.iter().any(|c| c.pid == *pid));
        clients
            .into_iter()
            .map(|client| {
                let app = self.apps.entry(client.pid).or_insert_with(|| apps::app_id(&mac::app_of(client.pid, &client.bundle)));
                User { app: app.clone(), client }
            })
            .collect()
    }

    /// The apps that have a microphone open.
    pub fn mic_users(&mut self) -> Vec<String> {
        if let Some(app) = made_up() {
            return app;
        }
        let mut users: Vec<String> = self.users().into_iter().filter(|u| u.client.records).map(|u| u.app).collect();
        users.sort();
        users.dedup();
        users
    }

    /// Whether this app has a playback open, silent or not.
    pub fn plays(&mut self, process: &str) -> bool {
        if let Some(apps) = made_up() {
            return apps.iter().any(|app| app == process);
        }
        self.users().iter().any(|u| u.client.plays && u.app == process)
    }

    /// Whether this app plays something that can be heard now. Teams keeps its playback open all day, so there also has to
    /// be sound in the recording.
    pub fn is_heard(&mut self, process: &str) -> bool {
        crate::recorder::others_heard_within(HEARD) && self.plays(process)
    }

    /// Whether this app says that it is in a call, by what it keeps the Mac awake for; `None` if it never says.
    pub fn in_call(&mut self, process: &str) -> Option<bool> {
        let held = mac::awake();
        // Under the same name as in `users`: a beta of Chrome is Chrome in both.
        let mut its = held.iter().filter(|a| apps::app_id(&mac::app_of(a.pid, "")).eq_ignore_ascii_case(process));
        if apps::is_browser(process) {
            return SAYS_CALLS.contains(&process).then(|| its.any(|a| a.name.contains("PeerConnection")));
        }
        its.any(|a| says_call(&a.name)).then_some(true)
    }
}

/// "Microsoft Teams Call in progress", "WebRTC has active PeerConnections"
fn says_call(name: &str) -> bool {
    let name = name.to_lowercase();
    ["peerconnection", "call in progress", "in a call", "in a meeting", "meeting in progress"].iter().any(|words| name.contains(words))
}

/// Only for whoever allows the app to read windows (see `callwin`): then a call has its name here, too.
pub fn window_titles(process: &str) -> Vec<String> {
    super::callwin::titles(process)
}

fn microphone() -> AVAuthorizationStatus {
    // SAFETY: a constant of the framework, and a question without side effects.
    match unsafe { AVMediaTypeAudio } {
        Some(kind) => unsafe { AVCaptureDevice::authorizationStatusForMediaType(kind) },
        None => AVAuthorizationStatus::Authorized,
    }
}

/// Whether the user (or a rule of the organisation) keeps the microphone from this app.
pub fn microphone_blocked() -> bool {
    matches!(microphone(), AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted)
}

/// Whether macOS has not asked the user about the microphone yet.
pub fn microphone_unasked() -> bool {
    microphone() == AVAuthorizationStatus::NotDetermined
}

/// Whether macOS lets this app hear what others play; `None` while the user has not been asked, or where it does not say.
/// There is no public way to ask. Only used to say why nothing arrives, never to decide whether to record.
pub fn system_audio_allowed() -> Option<bool> {
    // SAFETY: the function takes a CFString and an optional dictionary and returns an int; it is only called when found.
    let answer = unsafe {
        let library = libc::dlopen(c"/System/Library/PrivateFrameworks/TCC.framework/Versions/A/TCC".as_ptr(), libc::RTLD_LAZY);
        let ask = if library.is_null() { std::ptr::null_mut() } else { libc::dlsym(library, c"TCCAccessPreflight".as_ptr()) };
        if ask.is_null() {
            return None;
        }
        let ask = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const NSString, *const c_void) -> i32>(ask);
        ask(&*NSString::from_str("kTCCServiceAudioCapture"), std::ptr::null())
    };
    match answer {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// Lets macOS ask the user about the microphone; `answered` is called on some thread.
pub fn ask_for_microphone(answered: impl Fn(bool) + Send + 'static) {
    // SAFETY: a constant of the framework; the block is kept by the system until it has been called.
    match unsafe { AVMediaTypeAudio } {
        Some(kind) => unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(kind, &block2::RcBlock::new(move |yes: objc2::runtime::Bool| answered(yes.as_bool()))) },
        None => answered(true),
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayIsInMirrorSet(display: u32) -> u32;
    fn CGDisplayBounds(display: u32) -> Rect;
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGSessionCopyCurrentDictionary() -> *mut NSDictionary<NSString>;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *mut NSArray<NSDictionary<NSString>>;
}

fn number(of: &NSDictionary<NSString>, key: &str) -> Option<f64> {
    Some(of.objectForKey(&NSString::from_str(key))?.downcast::<NSNumber>().ok()?.as_f64())
}

pub fn attention() -> Attention {
    // SAFETY: both functions hand over a collection that is then ours, or nothing.
    let session = unsafe { objc2::rc::Retained::from_raw(CGSessionCopyCurrentDictionary()) };
    if session.is_some_and(|s| number(&s, "CGSSessionScreenIsLocked").is_some_and(|locked| locked != 0.0)) {
        return Attention::Quiet;
    }
    // The same picture on two screens: a projector.
    if unsafe { CGDisplayIsInMirrorSet(CGMainDisplayID()) } != 0 || full_screen() {
        return Attention::Presenting;
    }
    Attention::Free
}

/// Whether the front window of another app fills a whole screen, menu bar included.
fn full_screen() -> bool {
    const ON_SCREEN: u32 = 1;
    const NO_DESKTOP: u32 = 16;
    let (mut screens, mut count) = ([0u32; 16], 0u32);
    // SAFETY: room for sixteen screens, and the count says how many there are.
    unsafe { CGGetActiveDisplayList(screens.len() as u32, screens.as_mut_ptr(), &mut count) };
    let Some(windows) = (unsafe { objc2::rc::Retained::from_raw(CGWindowListCopyWindowInfo(ON_SCREEN | NO_DESKTOP, 0)) }) else { return false };
    let us = f64::from(std::process::id());
    // Front to back; the first ordinary window is the one the user looks at.
    let front = windows.to_vec().into_iter().find(|w| number(w, "kCGWindowLayer") == Some(0.0) && number(w, "kCGWindowOwnerPID") != Some(us));
    let place = front.and_then(|w| w.objectForKey(&NSString::from_str("kCGWindowBounds"))).and_then(|b| b.downcast::<NSDictionary>().ok());
    let Some(place) = place else { return false };
    // SAFETY: the place of a window is a dictionary with text keys.
    let place: &NSDictionary<NSString> = unsafe { &*(&raw const *place).cast() };
    let (Some(x), Some(width), Some(height)) = (number(place, "X"), number(place, "Width"), number(place, "Height")) else { return false };
    screens[..count as usize].iter().any(|screen| {
        let s = unsafe { CGDisplayBounds(*screen) };
        // Beside the camera a full-screen window begins below the notch.
        (x - s.x).abs() < 1.0 && width >= s.width && height >= s.height - 40.0 && height > s.height * 0.95 && !below_menu_bar(place, s)
    })
}

/// A window that only fills the space under the menu bar is large, not full screen: the menu bar is still there.
fn below_menu_bar(place: &NSDictionary<NSString>, screen: Rect) -> bool {
    let top = number(place, "Y").unwrap_or(0.0) - screen.y;
    top > 0.0 && menu_bar_shows(screen)
}

fn menu_bar_shows(screen: Rect) -> bool {
    const ON_SCREEN: u32 = 1;
    const MENU_BAR: f64 = 24.0;
    let Some(windows) = (unsafe { objc2::rc::Retained::from_raw(CGWindowListCopyWindowInfo(ON_SCREEN, 0)) }) else { return true };
    windows.to_vec().iter().filter(|w| number(w, "kCGWindowLayer") == Some(MENU_BAR)).any(|w| {
        w.objectForKey(&NSString::from_str("kCGWindowBounds")).and_then(|b| b.downcast::<NSDictionary>().ok()).is_some_and(|b| {
            // SAFETY: as above.
            let b: &NSDictionary<NSString> = unsafe { &*(&raw const *b).cast() };
            number(b, "Width").is_some_and(|w| w >= screen.width) && number(b, "Y").is_some_and(|y| (y - screen.y).abs() < 1.0)
        })
    })
}

/// For `--audio-programs`: every program that uses sound or keeps the Mac awake, as detection sees it.
pub fn report() -> String {
    let mut probe = Probe::new();
    let mut out = String::from("Programs that use sound:\n");
    for u in probe.users() {
        let known = apps::for_process(&u.app).map(|a| a.id).or(apps::is_browser(&u.app).then_some("a browser")).unwrap_or("-");
        out += &format!(
            "  {:>6}  microphone {}  playback {}  {} ({})  known as {known}, says a call: {:?}\n",
            u.client.pid, u.client.records as u8, u.client.plays as u8, u.app, u.client.bundle, probe.in_call(&u.app)
        );
        for (capture, what) in [(true, "microphone"), (false, "plays on")] {
            let devices = if capture && !u.client.records || !capture && !u.client.plays { Vec::new() } else { u.client.devices(capture) };
            if !devices.is_empty() {
                out += &format!("          {what}: {}\n", devices.join(", "));
            }
        }
    }
    out += "Programs that keep the Mac awake:\n";
    for a in mac::awake() {
        out += &format!("  {:>6}  {}  \"{}\"{}\n", a.pid, mac::app_of(a.pid, "-"), a.name, if a.screen { ", screen too" } else { "" });
    }
    out + &format!("Microphone blocked: {}, not asked yet: {}\nSystem audio allowed: {:?}\nAttention: {:?}\n", microphone_blocked(), microphone_unasked(), system_audio_allowed(), attention())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_calls_say_so() {
        for (name, call) in [("Microsoft Teams Call in progress", true), ("WebRTC has active PeerConnections", true), ("Electron", false), ("Playing audio", false), ("Video Wake Lock", false)] {
            assert_eq!(says_call(name), call, "{name}");
        }
    }

    #[test]
    fn the_system_can_be_asked() {
        // Whatever the answers are on this computer, asking must not crash.
        assert!(report().contains("Attention"));
    }
}
