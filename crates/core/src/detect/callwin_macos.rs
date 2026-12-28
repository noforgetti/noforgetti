//! Reads the window of a running Teams call on the Mac, as `callwin.rs` does on Windows: who is marked as speaking, and
//! whether the user is muted. The same interface screen readers use; only labels are asked for, never what stands in an
//! input field. macOS wants the user's permission for it (Accessibility), and without it nothing here does anything.

use super::apps;
use crate::callnames::{self, Eyes, Keeper, Kind, Node};
use crate::{coreaudio, mac};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFEqual, CFRetained, CFString, CFType};
use std::cell::RefCell;
use std::path::Path;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

/// A window with more than this is not read any further (a chat with thousands of messages).
const MOST_ELEMENTS: usize = 4000;
const DEEPEST: usize = 60;
/// The whole window is read this often. In between only the parts that count are: every element is a question of its own
/// to Teams, and there are thousands.
const WHOLE: Duration = Duration::from_secs(5);

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: Option<&CFDictionary>) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementSetMessagingTimeout(element: &CFType, seconds: f32) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, attribute: &CFString, value: &CFType) -> i32;
    fn AXUIElementCopyAttributeValue(element: &CFType, attribute: &CFString, value: *mut *mut CFType) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(element: &CFType, attributes: &CFArray, options: u32, values: *mut *mut CFArray) -> i32;
}

/// Whether the user allows this app to read windows.
pub fn allowed() -> bool {
    // SAFETY: a question without side effects.
    unsafe { AXIsProcessTrusted() }
}

/// Lets macOS tell the user where to allow it.
pub fn ask() {
    let (key, yes) = (CFString::from_static_str("AXTrustedCheckOptionPrompt"), CFBoolean::new(true));
    let options = CFDictionary::<CFString, CFType>::from_slices(&[&*key], &[yes.as_ref()]);
    // SAFETY: the option is documented to take a boolean.
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
}

type Element = CFRetained<CFType>;

fn attribute(element: &CFType, name: &str) -> Option<Element> {
    let mut value = std::ptr::null_mut();
    // SAFETY: on success the value is ours.
    let status = unsafe { AXUIElementCopyAttributeValue(element, &CFString::from_str(name), &mut value) };
    NonNull::new(value).filter(|_| status == 0).map(|v| unsafe { CFRetained::from_raw(v) })
}

fn text(value: Option<&CFType>) -> String {
    value.and_then(|v| v.downcast_ref::<CFString>()).map(|s| s.to_string().chars().take(300).collect()).unwrap_or_default()
}

fn list(value: Option<&CFType>) -> Vec<Element> {
    let Some(array) = value.and_then(|v| v.downcast_ref::<CFArray>()) else { return Vec::new() };
    // SAFETY: everything in a list the accessibility interface hands out is an object of Core Foundation.
    unsafe { array.cast_unchecked::<CFType>() }.iter().collect()
}

/// A program whose windows may show a Teams call.
struct Program {
    element: Element,
    /// Only windows whose title says Teams.
    browser: bool,
    /// Its windows are only filled for whoever asks; that is taken back in the end.
    woken: bool,
}

const ENHANCED: &str = "AXEnhancedUserInterface";

impl Program {
    fn new(pid: i32, browser: bool) -> Option<Self> {
        // SAFETY: a new element, which is ours.
        let element = unsafe { CFRetained::from_raw(NonNull::new(AXUIElementCreateApplication(pid))?) };
        // SAFETY: a program that hangs must not hold the reader for long.
        unsafe { AXUIElementSetMessagingTimeout(&element, 1.0) };
        let on = |name: &str| unsafe { AXUIElementSetAttributeValue(&element, &CFString::from_str(name), CFBoolean::new(true).as_ref()) } == 0;
        let was = attribute(&element, ENHANCED).is_some_and(|v| v.downcast_ref::<CFBoolean>().is_some_and(|b| b.as_bool()));
        // The first is what programs built on Chromium know, the second what the browsers themselves do.
        let _ = on("AXManualAccessibility");
        let woken = !was && on(ENHANCED);
        Some(Self { element, browser, woken })
    }

    fn windows(&self) -> Vec<Element> {
        let mut windows = list(attribute(&self.element, "AXWindows").as_deref());
        windows.retain(|w| {
            // SAFETY: as above.
            unsafe { AXUIElementSetMessagingTimeout(w, 1.0) };
            !self.browser || text(attribute(w, "AXTitle").as_deref()).contains("Microsoft Teams")
        });
        windows
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        if self.woken {
            // SAFETY: as in `new`.
            unsafe { AXUIElementSetAttributeValue(&self.element, &CFString::from_str(ENHANCED), CFBoolean::new(false).as_ref()) };
        }
    }
}

/// A window, compared by what it is and not by where it lies in memory.
#[derive(Clone)]
struct Window(Element);

impl PartialEq for Window {
    fn eq(&self, other: &Self) -> bool {
        CFEqual(Some(&self.0), Some(&other.0))
    }
}

/// The parts of the call window that say something: the two buttons and the tiles of the people.
struct Parts {
    window: Window,
    read: Instant,
    elements: Vec<Element>,
}

#[derive(Default)]
struct Reader {
    programs: RefCell<Vec<(i32, Program)>>,
    parts: RefCell<Option<Parts>>,
}

impl Eyes for Reader {
    type Window = Window;

    fn windows(&self) -> Vec<Window> {
        let mut programs = self.programs.borrow_mut();
        let now = teams_programs();
        programs.retain(|(pid, _)| now.iter().any(|(p, _)| p == pid));
        for (pid, browser) in now {
            if !programs.iter().any(|(p, _)| *p == pid) {
                programs.extend(Program::new(pid, browser).map(|p| (pid, p)));
            }
        }
        programs.iter().flat_map(|(_, p)| p.windows()).map(Window).collect()
    }

    fn look(&self, window: &Window) -> Option<callnames::Look> {
        let mut parts = self.parts.borrow_mut();
        if let Some(known) = parts.as_ref().filter(|p| p.window == *window && p.read.elapsed() < WHOLE) {
            let (mut left, mut parts) = (MOST_ELEMENTS, Vec::new());
            let kids: Option<Vec<Node>> = known.elements.iter().map(|e| node(e, 0, false, &mut left, &mut parts)).collect();
            if let Some(look) = kids.and_then(|kids| callnames::look(&Node { kids, ..Node::default() })) {
                return Some(look);
            }
        }
        *parts = None;
        // A minimised window keeps an old picture of who speaks.
        if attribute(&window.0, "AXMinimized").is_some_and(|v| v.downcast_ref::<CFBoolean>().is_some_and(|b| b.as_bool())) {
            return None;
        }
        let (mut left, mut elements) = (MOST_ELEMENTS, Vec::new());
        let look = callnames::look(&node(&window.0, 0, false, &mut left, &mut elements)?)?;
        *parts = Some(Parts { window: window.clone(), read: Instant::now(), elements });
        Some(look)
    }
}

/// One element with everything in it; `None` when it is gone. What counts in a call is added to `parts`.
fn node(element: &Element, depth: usize, in_bar: bool, left: &mut usize, parts: &mut Vec<Element>) -> Option<Node> {
    thread_local!(static WANTED: CFRetained<CFArray<CFString>> = CFArray::from_retained_objects(
        &["AXRole", "AXTitle", "AXDescription", "AXDOMIdentifier", "AXDOMClassList", "AXChildren"].map(CFString::from_static_str)
    ));
    *left = left.saturating_sub(1);
    let mut values = std::ptr::null_mut();
    // SAFETY: on success the list is ours; what an element does not have is an error value in its place.
    let status = WANTED.with(|wanted| unsafe { AXUIElementCopyMultipleAttributeValues(element, wanted.as_opaque(), 0, &mut values) });
    let values = NonNull::new(values).filter(|_| status == 0)?;
    let values = list(Some(unsafe { CFRetained::from_raw(values) }.as_ref()));
    let value = |i: usize| values.get(i).map(|v| &**v);
    let kind = kind(&text(value(0)));
    let mut name = text(value(1));
    if name.is_empty() {
        name = text(value(2));
    }
    if kind == Kind::Text && name.is_empty() {
        // Only of plain text: the value of a field is what somebody types.
        name = text(attribute(element, "AXValue").as_deref());
    }
    let class = list(value(4)).iter().map(|c| text(Some(c))).collect::<Vec<_>>().join(" ");
    let mut out = Node { kind, name, id: text(value(3)), class, kids: Vec::new() };
    if callnames::counts(&out, in_bar) {
        parts.push(element.clone());
    }
    let in_bar = in_bar || callnames::is_bar(&out);
    if depth < DEEPEST {
        for kid in list(value(5)) {
            if *left == 0 {
                break;
            }
            out.kids.extend(node(&kid, depth + 1, in_bar, left, parts));
        }
    }
    Some(out)
}

fn kind(role: &str) -> Kind {
    match role {
        "AXButton" | "AXPopUpButton" | "AXCheckBox" => Kind::Button,
        "AXMenuItem" => Kind::MenuItem,
        "AXStaticText" => Kind::Text,
        "AXMenu" | "AXMenuBar" | "AXToolbar" => Kind::Bar,
        _ => Kind::Other,
    }
}

/// The programs a Teams call can be in, of those that have to do with sound now: the app itself, and the browsers.
fn teams_programs() -> Vec<(i32, bool)> {
    let mut found: Vec<(i32, bool)> = Vec::new();
    for client in coreaudio::clients() {
        let app = apps::app_id(&mac::app_of(client.pid, &client.bundle));
        let browser = apps::is_browser(&app);
        if browser || apps::for_process(&app).is_some_and(|a| a.id == "Teams") {
            for pid in mac::main_processes(client.pid) {
                if !found.iter().any(|(p, _)| *p == pid) {
                    found.push((pid, browser));
                }
            }
        }
    }
    found
}

/// Looks at the call window until `clock` returns None (the recording is over). `clock` gives the recording's own
/// seconds, so the marks fit the audio with pauses left out. `heed_mute` as in `Keeper`.
pub fn watch(dir: &Path, heed_mute: bool, clock: impl Fn() -> Option<f64>) {
    if allowed() {
        mac::give_way();
        callnames::follow(&Reader::default(), Keeper::new(dir, heed_mute), &clock);
    }
}

/// The titles of an app's windows. None of a browser: what it calls its windows there says more than the page's name.
pub fn titles(process: &str) -> Vec<String> {
    if !allowed() || apps::is_browser(process) {
        return Vec::new();
    }
    let clients = coreaudio::clients();
    let mut pids: Vec<i32> = clients.iter().filter(|c| apps::app_id(&mac::app_of(c.pid, &c.bundle)) == process).flat_map(|c| mac::main_processes(c.pid)).collect();
    pids.sort();
    pids.dedup();
    let windows = |pid: i32| {
        // SAFETY: as in `Program::new`; asking for windows and their titles changes nothing in the program.
        let app = unsafe { CFRetained::from_raw(NonNull::new(AXUIElementCreateApplication(pid))?) };
        unsafe { AXUIElementSetMessagingTimeout(&app, 1.0) };
        Some(list(attribute(&app, "AXWindows").as_deref()))
    };
    pids.into_iter().filter_map(windows).flatten().map(|w| text(attribute(&w, "AXTitle").as_deref())).filter(|t| !t.is_empty()).collect()
}

/// What the reader sees right now, for support ("names are missing"): the structure of every Teams window, with all
/// words but the known buttons blanked out, so nobody's name or message leaves the computer with it.
pub fn describe() -> String {
    if !allowed() {
        return "not allowed: System Settings, Privacy & Security, Accessibility\n".into();
    }
    let reader = Reader::default();
    let mut out = String::new();
    // A program fills its windows a moment after it was asked for the first time.
    reader.windows();
    std::thread::sleep(Duration::from_secs(2));
    for window in reader.windows() {
        let (began, mut left, mut parts) = (Instant::now(), MOST_ELEMENTS, Vec::new());
        let Some(tree) = node(&window.0, 0, false, &mut left, &mut parts) else {
            out += "== window, not readable\n";
            continue;
        };
        let look = callnames::look(&tree);
        out += &format!("== window, read in {} ms, {} elements, call: {}\n", began.elapsed().as_millis(), MOST_ELEMENTS - left, look.is_some());
        if let Some(l) = look {
            let began = Instant::now();
            reader.look(&window);
            reader.look(&window);
            out += &format!("people {}, speaking {}, me {}, muted {:?}; twice in {} ms\n", l.people.len(), l.people.iter().filter(|p| p.speaking).count(), l.people.iter().filter(|p| p.me).count(), l.muted, began.elapsed().as_millis());
        }
        callnames::outline(&tree, 0, &mut out);
    }
    if out.is_empty() { "no Teams window\n".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_without_permission_or_teams_harms_nothing() {
        assert!(!describe().is_empty());
        assert!(titles("com.google.Chrome").is_empty());
        let over = std::cell::Cell::new(2);
        let dir = std::env::temp_dir();
        watch(&dir, true, || {
            over.set(over.get() - 1);
            (over.get() > 0).then_some(0.0)
        });
    }

    #[test]
    fn roles_are_told_apart() {
        for (role, wanted) in [("AXButton", Kind::Button), ("AXMenuItem", Kind::MenuItem), ("AXToolbar", Kind::Bar), ("AXStaticText", Kind::Text), ("AXTextField", Kind::Other)] {
            assert_eq!(kind(role), wanted);
        }
    }
}
