//! Reads the window of a running call in Teams, Zoom or Google Meet on the Mac, as `callwin.rs` does on Windows: who is marked as speaking, and
//! whether the user is muted. The same interface screen readers use; only labels are asked for, never what stands in an
//! input field. macOS wants the user's permission for it (Accessibility), and without it nothing here does anything.

use super::apps;
use crate::callnames::{self, App, Eyes, Keeper, Kind, Node};
use crate::{coreaudio, mac};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFEqual, CFRetained, CFString, CFType};
use objc2_foundation::NSFullUserName;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

/// A window with more than this is not read any further (a chat with thousands of messages).
const MOST_ELEMENTS: usize = 4000;
const DEEPEST: usize = 60;
/// The whole window of Teams is read this often. In between only the parts that count are: every element is a question of
/// its own, and there are thousands. The windows of the others are small.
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

/// A program whose windows may show a call.
struct Program {
    element: Element,
    /// None for a browser: there the title of the window says it.
    app: Option<App>,
    /// Its windows are only filled for whoever asks; that is taken back in the end.
    woken: Cell<bool>,
}

const ENHANCED: &str = "AXEnhancedUserInterface";

fn is_on(value: Option<Element>) -> bool {
    value.is_some_and(|v| v.downcast_ref::<CFBoolean>().is_some_and(|b| b.as_bool()))
}

impl Program {
    fn new(pid: i32, app: Option<App>) -> Option<Self> {
        // SAFETY: a new element, which is ours.
        let element = unsafe { CFRetained::from_raw(NonNull::new(AXUIElementCreateApplication(pid))?) };
        // SAFETY: a program that hangs must not hold the reader for long.
        unsafe { AXUIElementSetMessagingTimeout(&element, 1.0) };
        Some(Self { element, app, woken: Cell::new(false) })
    }

    /// Asks the program to fill its windows. It costs a browser something in all of them, so only for one with a call.
    fn wake(&self) {
        // SAFETY: a switch that screen readers use.
        let on = |name: &str| unsafe { AXUIElementSetAttributeValue(&self.element, &CFString::from_str(name), CFBoolean::new(true).as_ref()) };
        if !is_on(attribute(&self.element, ENHANCED)) {
            // The first is what programs built on Chromium know, the second what the browsers themselves do. Chrome does it
            // and reports an error all the same, so whether it was switched on is read from the switch.
            on("AXManualAccessibility");
            let done = on(ENHANCED) == 0;
            self.woken.set(done || is_on(attribute(&self.element, ENHANCED)) || self.woken.get());
        }
    }

    fn windows(&self, wanted: &[App]) -> Vec<Window> {
        let mut windows = list(attribute(&self.element, "AXWindows").as_deref());
        // A window that fills the screen, or lies on another desktop, is only among the children.
        for child in list(attribute(&self.element, "AXChildren").as_deref()) {
            if text(attribute(&child, "AXRole").as_deref()) == "AXWindow" && !windows.iter().any(|w| CFEqual(Some(w), Some(&child))) {
                windows.push(child);
            }
        }
        let found: Vec<Window> = windows
            .into_iter()
            .filter_map(|element| {
                // SAFETY: as above.
                unsafe { AXUIElementSetMessagingTimeout(&element, 1.0) };
                let app = self.app.or_else(|| App::in_browser(&text(attribute(&element, "AXTitle").as_deref())))?;
                wanted.contains(&app).then_some(Window { app, element })
            })
            .collect();
        if found.iter().any(|w| w.app != App::Zoom) {
            self.wake();
        }
        found
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        if self.woken.get() {
            // SAFETY: as in `wake`.
            unsafe { AXUIElementSetAttributeValue(&self.element, &CFString::from_str(ENHANCED), CFBoolean::new(false).as_ref()) };
        }
    }
}

/// A window, compared by what it is and not by where it lies in memory.
#[derive(Clone)]
struct Window {
    app: App,
    element: Element,
}

impl PartialEq for Window {
    fn eq(&self, other: &Self) -> bool {
        CFEqual(Some(&self.element), Some(&other.element))
    }
}

/// The parts of a Teams window that say something: the two buttons and the tiles of the people.
struct Parts {
    window: Window,
    read: Instant,
    elements: Vec<Element>,
}

struct Reader {
    wanted: Vec<App>,
    programs: RefCell<Vec<(i32, Program)>>,
    parts: RefCell<Option<Parts>>,
}

impl Reader {
    fn new(wanted: &[App]) -> Self {
        Self { wanted: wanted.to_vec(), programs: RefCell::default(), parts: RefCell::default() }
    }
}

impl Eyes for Reader {
    type Window = Window;

    fn account(&self) -> Option<String> {
        Some(NSFullUserName().to_string()).filter(|name| !name.is_empty())
    }

    fn windows(&self) -> Vec<Window> {
        let mut programs = self.programs.borrow_mut();
        let now = programs_in_a_call();
        programs.retain(|(pid, _)| now.iter().any(|(p, _)| p == pid));
        for (pid, app) in now {
            if app.is_none_or(|a| self.wanted.contains(&a)) && !programs.iter().any(|(p, _)| *p == pid) {
                programs.extend(Program::new(pid, app).map(|p| (pid, p)));
            }
        }
        programs.iter().flat_map(|(_, p)| p.windows(&self.wanted)).collect()
    }

    fn look(&self, window: &Window) -> Option<callnames::Look> {
        let mut parts = self.parts.borrow_mut();
        if let Some(known) = parts.as_ref().filter(|p| p.window == *window && p.read.elapsed() < WHOLE) {
            let (mut left, mut parts) = (MOST_ELEMENTS, Vec::new());
            let kids: Option<Vec<Node>> = known.elements.iter().map(|e| node(e, 0, false, &mut left, &mut parts)).collect();
            if let Some(look) = kids.and_then(|kids| callnames::look(App::Teams, &Node { kids, ..Node::default() })) {
                return Some(look);
            }
        }
        *parts = None;
        // A minimised window keeps an old picture of who speaks.
        if is_on(attribute(&window.element, "AXMinimized")) {
            return None;
        }
        let (mut left, mut elements) = (MOST_ELEMENTS, Vec::new());
        let look = callnames::look(window.app, &node(&window.element, 0, false, &mut left, &mut elements)?)?;
        *parts = (window.app == App::Teams).then(|| Parts { window: window.clone(), read: Instant::now(), elements });
        Some(look)
    }
}

/// One element with everything in it; `None` when it is gone. What counts in a call is added to `parts`.
fn node(element: &Element, depth: usize, in_bar: bool, left: &mut usize, parts: &mut Vec<Element>) -> Option<Node> {
    thread_local!(static WANTED: CFRetained<CFArray<CFString>> = CFArray::from_retained_objects(
        &["AXRole", "AXTitle", "AXDescription", "AXDOMIdentifier", "AXDOMClassList", "AXChildren", "AXIdentifier"].map(CFString::from_static_str)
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
    // A page has ids of its own; those of a program say as little about the language.
    let id = Some(text(value(3))).filter(|id| !id.is_empty()).unwrap_or_else(|| text(value(6)));
    let mut out = Node { kind, name, id, class, kids: Vec::new() };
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
        "AXTabGroup" => Kind::Tab,
        "AXWebArea" => Kind::Page,
        _ => Kind::Other,
    }
}

/// The programs a call can be in, of those that have to do with sound now: Teams, Zoom, and the browsers (None).
fn programs_in_a_call() -> Vec<(i32, Option<App>)> {
    let mut found: Vec<(i32, Option<App>)> = Vec::new();
    for client in coreaudio::clients() {
        let id = apps::app_id(&mac::app_of(client.pid, &client.bundle));
        let app = match apps::for_process(&id).map(|a| a.id) {
            Some("Teams") => Some(App::Teams),
            Some("Zoom") => Some(App::Zoom),
            _ if apps::is_browser(&id) => None,
            _ => continue,
        };
        for pid in mac::main_processes(client.pid) {
            if !found.iter().any(|(p, _)| *p == pid) {
                found.push((pid, app));
            }
        }
    }
    found
}

/// Looks at the call window until `clock` returns None (the recording is over). `clock` gives the recording's own
/// seconds, so the marks fit the audio with pauses left out. `heed_mute` as in `Keeper`.
pub fn watch(dir: &Path, wanted: &[App], heed_mute: bool, clock: impl Fn() -> Option<f64>) {
    if allowed() {
        mac::give_way();
        callnames::follow(&Reader::new(wanted), Keeper::new(dir, heed_mute), &clock);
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

/// What the reader sees right now, for support ("names are missing"): the structure of every call window, with all
/// words but the known buttons blanked out, so nobody's name or message leaves the computer with it.
pub fn describe() -> String {
    if !allowed() {
        return "not allowed: System Settings, Privacy & Security, Accessibility\n".into();
    }
    let reader = Reader::new(&App::wanted(None));
    let mut out = String::new();
    // A program fills its windows a moment after it was asked for the first time.
    reader.windows();
    std::thread::sleep(Duration::from_secs(2));
    for window in reader.windows() {
        let (began, mut left, mut parts) = (Instant::now(), MOST_ELEMENTS, Vec::new());
        let Some(tree) = node(&window.element, 0, false, &mut left, &mut parts) else {
            out += &format!("== {:?} window, not readable\n", window.app);
            continue;
        };
        let look = callnames::look(window.app, &tree);
        out += &format!("== {:?} window, read in {} ms, {} elements, call: {}\n", window.app, began.elapsed().as_millis(), MOST_ELEMENTS - left, look.is_some());
        if let Some(l) = look {
            let began = Instant::now();
            reader.look(&window);
            reader.look(&window);
            out += &format!("people {}{}, speaking {}, me {}, muted {:?}; twice in {} ms\n", l.people.len(), if l.more { " and more" } else { "" }, l.people.iter().filter(|p| p.speaking).count(), l.people.iter().filter(|p| p.me).count(), l.muted, began.elapsed().as_millis());
        }
        callnames::outline(&tree, 0, &mut out);
    }
    if out.is_empty() { "no window of a call\n".into() } else { out }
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
        watch(&dir, &App::wanted(None), true, || {
            over.set(over.get() - 1);
            (over.get() > 0).then_some(0.0)
        });
    }

    /// Reads the windows of a real program, without a call and without sound: `NOFORGETTI_TEST_PID` is a browser with a page
    /// built like one of a call.
    #[test]
    #[ignore = "needs a program to read"]
    fn a_real_browser_is_read() {
        let pid = std::env::var("NOFORGETTI_TEST_PID").unwrap().parse().unwrap();
        let program = Program::new(pid, None).unwrap();
        for _ in 0..5 {
            let began = Instant::now();
            let windows = program.windows(&[App::Teams, App::Meet]);
            println!("{} windows in {} ms, woken {}", windows.len(), began.elapsed().as_millis(), program.woken.get());
            for window in &windows {
                let (began, mut left) = (Instant::now(), MOST_ELEMENTS);
                let tree = node(&window.element, 0, false, &mut left, &mut Vec::new()).unwrap();
                println!("{:?} {} elements in {} ms: {:?}", window.app, MOST_ELEMENTS - left, began.elapsed().as_millis(), callnames::look(window.app, &tree));
                println!("enhanced: {}", is_on(attribute(&program.element, ENHANCED)));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let element = program.element.clone();
        drop(program);
        println!("enhanced in the end: {}", is_on(attribute(&element, ENHANCED)));
    }

    #[test]
    fn roles_are_told_apart() {
        for (role, wanted) in [("AXButton", Kind::Button), ("AXMenuItem", Kind::MenuItem), ("AXToolbar", Kind::Bar), ("AXStaticText", Kind::Text), ("AXTextField", Kind::Other)] {
            assert_eq!(kind(role), wanted);
        }
    }
}
