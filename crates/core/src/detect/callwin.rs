//! Reads the window of a running call in Teams, Zoom or Google Meet: who is marked as speaking, and whether the user is muted. The same
//! interface screen readers use, so nothing is hooked, injected or listened to; only labels are asked for, never
//! what stands in an input field. Runs on its own thread beside a recording and never holds it up.

use crate::callnames::{self, App, Eyes, Keeper, Kind, Node};
use ::windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use ::windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
use ::windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use ::windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use ::windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, CUIAutomation8, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement, TreeScope_Subtree, UIA_AutomationIdPropertyId,
    UIA_ButtonControlTypeId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId, UIA_MenuBarControlTypeId, UIA_MenuControlTypeId, UIA_MenuItemControlTypeId,
    UIA_NamePropertyId, UIA_TextControlTypeId, UIA_TitleBarControlTypeId, UIA_ToolBarControlTypeId,
};
use ::windows::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowExW, GetClassNameW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible};
use ::windows::core::{BOOL, PWSTR, w};
use std::path::Path;
use std::time::Instant;

/// A window with more than this is not read any further (a chat with thousands of messages).
const MOST_ELEMENTS: usize = 4000;
const DEEPEST: usize = 40;

/// Looks at the call window until `clock` returns None (the recording is over). `clock` gives the recording's own
/// seconds, so the marks fit the audio with pauses left out. `heed_mute` as in `Keeper`.
pub fn watch(dir: &Path, wanted: &[App], heed_mute: bool, clock: impl Fn() -> Option<f64>) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        match Reader::new(wanted) {
            Ok(reader) => callnames::follow(&reader, Keeper::new(dir, heed_mute), &clock),
            Err(e) => log::warn!("the call window cannot be read: {e}"),
        }
        if com {
            CoUninitialize();
        }
    }
}

struct Reader {
    automation: IUIAutomation2,
    wanted: IUIAutomationCacheRequest,
    apps: Vec<App>,
}

impl Reader {
    fn new(apps: &[App]) -> ::windows::core::Result<Self> {
        unsafe {
            let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL)?;
            // A window that hangs must not hold the reader for the default 20 s.
            automation.SetConnectionTimeout(1500)?;
            automation.SetTransactionTimeout(1500)?;
            let wanted = automation.CreateCacheRequest()?;
            for property in [UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId] {
                wanted.AddProperty(property)?;
            }
            wanted.SetTreeScope(TreeScope_Subtree)?;
            wanted.SetTreeFilter(&automation.RawViewCondition()?)?;
            // Only the labels, no live objects: one request brings the whole window.
            wanted.SetAutomationElementMode(AutomationElementMode_None)?;
            Ok(Self { automation, wanted, apps: apps.to_vec() })
        }
    }

    fn tree(&self, window: HWND) -> Option<Node> {
        let mut left = MOST_ELEMENTS;
        let mut read = |window| Some(node(&unsafe { self.automation.ElementFromHandleBuildCache(window, &self.wanted) }.ok()?, 0, &mut left));
        let mut tree = read(window)?;
        // Chrome and Edge leave the page out until somebody asks the page's own window for it. From then on it stands in
        // the tree of the whole window, too.
        if !has_page(&tree) {
            let mut page = None;
            while let Ok(next) = unsafe { FindWindowExW(Some(window), page, w!("Chrome_RenderWidgetHostHWND"), None) } {
                tree.kids.extend(read(next));
                page = Some(next);
            }
        }
        Some(tree)
    }
}

impl Eyes for Reader {
    type Window = (App, HWND);

    /// The full name of a Microsoft, work or school account. A local account has none.
    fn account(&self) -> Option<String> {
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        // SAFETY: the buffer is as long as `len` says; on success `len` is the length without the closing zero.
        let known = unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(name.as_mut_ptr())), &raw mut len) };
        known.then(|| String::from_utf16_lossy(&name[..len as usize]).trim().to_string()).filter(|name| !name.is_empty())
    }

    fn windows(&self) -> Vec<(App, HWND)> {
        let mut found = call_windows();
        found.retain(|(app, _)| self.apps.contains(app));
        found
    }

    fn look(&self, (app, window): &(App, HWND)) -> Option<callnames::Look> {
        // A minimised window keeps an old picture of who speaks.
        if unsafe { IsIconic(*window) }.as_bool() {
            return None;
        }
        callnames::look(*app, &self.tree(*window)?)
    }
}

fn has_page(node: &Node) -> bool {
    node.kind == Kind::Page || node.kids.iter().any(has_page)
}

fn node(element: &IUIAutomationElement, depth: usize, left: &mut usize) -> Node {
    *left = left.saturating_sub(1);
    let mut out = Node::default();
    unsafe {
        out.kind = match element.CachedControlType() {
            Ok(k) if k == UIA_ButtonControlTypeId => Kind::Button,
            Ok(k) if k == UIA_MenuItemControlTypeId => Kind::MenuItem,
            Ok(k) if k == UIA_TextControlTypeId => Kind::Text,
            Ok(k) if k == UIA_DocumentControlTypeId => Kind::Page,
            Ok(k) if [UIA_MenuControlTypeId, UIA_MenuBarControlTypeId, UIA_ToolBarControlTypeId, UIA_TitleBarControlTypeId].contains(&k) => Kind::Bar,
            _ => Kind::Other,
        };
        let text = |t: ::windows::core::Result<::windows::core::BSTR>| t.map(|t| t.to_string().chars().take(300).collect()).unwrap_or_default();
        out.name = text(element.CachedName());
        out.id = text(element.CachedAutomationId());
        out.class = text(element.CachedClassName());
        if depth < DEEPEST
            && let Ok(kids) = element.GetCachedChildren()
        {
            for i in 0..kids.Length().unwrap_or(0) {
                if *left == 0 {
                    break;
                }
                if let Ok(kid) = kids.GetElement(i) {
                    out.kids.push(node(&kid, depth + 1, left));
                }
            }
        }
    }
    out
}

/// The visible windows a call can be in: those of Teams and Zoom, and a browser window whose tab is Teams or Google Meet.
fn call_windows() -> Vec<(App, HWND)> {
    struct Search {
        programs: super::platform::Processes,
        found: Vec<(App, HWND)>,
    }
    unsafe extern "system" fn each(window: HWND, data: LPARAM) -> BOOL {
        let search = unsafe { &mut *(data.0 as *mut Search) };
        let mut pid = 0;
        unsafe {
            if IsWindowVisible(window).as_bool() && GetWindowThreadProcessId(window, Some(&raw mut pid)) != 0 {
                let app = match search.programs.name(pid) {
                    Some(name) if name.eq_ignore_ascii_case("ms-teams") => Some(App::Teams),
                    // Its other windows show no call. Parts of a call belong to a helper.
                    Some(name) if name.eq_ignore_ascii_case("Zoom") || name.eq_ignore_ascii_case("CptHost") => {
                        let mut class = [0u16; 64];
                        let len = GetClassNameW(window, &mut class).max(0) as usize;
                        callnames::ZOOM_CLASSES.contains(&String::from_utf16_lossy(&class[..len]).as_str()).then_some(App::Zoom)
                    }
                    Some(name) if super::apps::is_browser(name) => {
                        let mut text = vec![0u16; GetWindowTextLengthW(window).max(0) as usize + 1];
                        let len = GetWindowTextW(window, &mut text).max(0) as usize;
                        App::in_browser(&String::from_utf16_lossy(&text[..len]))
                    }
                    _ => None,
                };
                search.found.extend(app.map(|app| (app, window)));
            }
        }
        TRUE
    }
    let mut search = Search { programs: super::platform::Processes::now(), found: Vec::new() };
    // `search` outlives the call; EnumWindows only calls back before it returns.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut search as isize)) };
    search.found
}

/// What the reader sees right now, for support ("names are missing"): the structure of every call window, with all
/// words but the known buttons blanked out, so nobody's name or message leaves the computer with it.
pub fn describe() -> String {
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let mut out = String::new();
    match Reader::new(&App::wanted(None)) {
        Ok(reader) => {
            for (app, window) in reader.windows() {
                let began = Instant::now();
                match reader.tree(window) {
                    Some(tree) => {
                        let look = callnames::look(app, &tree);
                        out += &format!("== {app:?} window, read in {} ms, call: {}\n", began.elapsed().as_millis(), look.is_some());
                        if let Some(l) = look {
                            out += &format!("people {}{}, speaking {}, me {}, muted {:?}\n", l.people.len(), if l.more { " and more" } else { "" }, l.people.iter().filter(|p| p.speaking).count(), l.people.iter().filter(|p| p.me).count(), l.muted);
                        }
                        callnames::outline(&tree, 0, &mut out);
                    }
                    None => out += &format!("== {app:?} window, not readable\n"),
                }
            }
        }
        Err(e) => out += &format!("{e}\n"),
    }
    if com {
        unsafe { CoUninitialize() };
    }
    if out.is_empty() { "no window of a call\n".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::windows::Win32::Foundation::WPARAM;
    use ::windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    use std::time::Duration;

    /// A page with the classes of a call in Google Meet, the names made up: Mia speaks, Ben listens, Jan is the user. The
    /// boxes can be clicked as they can there: a browser leaves out those that mean nothing.
    const MEET: &str = r#"<!doctype html><meta charset="utf-8"><title>Meet - xyz-test-abc</title><body>
        <div class="axUSnc P9KVBf">
        <div class="dkjMxf i8wGAe iPFm3e kssMZb"><div class="oZRSLe"><div class="tC2Wod iPFm3e kssMZb v5h6Xc">&nbsp;</div>
          <button aria-label="Pin Mia Schulz to your main screen">p</button><button aria-label="Mute Mia Schulz's microphone">m</button>
          <button aria-label="More options for Mia Schulz">o</button><div class="XEazBc adnwBd"><div><span>Mia Schulz</span></div></div></div></div>
        <div class="dkjMxf i8wGAe iPFm3e"><div class="oZRSLe"><div class="tC2Wod">&nbsp;</div>
          <button aria-label="Pin Ben Vogt to your main screen">p</button><button aria-label="Mute Ben Vogt's microphone">m</button>
          <button aria-label="More options for Ben Vogt">o</button><div class="XEazBc adnwBd"><div><span>Ben Vogt</span></div></div></div></div>
        <div class="dkjMxf i8wGAe iPFm3e"><div class="oZRSLe"><button aria-label="More options for Jan Holm">o</button>
          <div class="XEazBc adnwBd"><div><span>Jan Holm</span></div></div></div></div>
        </div><button aria-label="Turn on microphone (ctrl + d)">d</button></body>"#;

    #[test]
    fn the_account_gives_a_name_or_nothing() {
        // Which of the two depends on the computer; never an empty name, which would fit nobody and everybody.
        let name = Reader::new(&[App::Zoom]).ok().and_then(|reader| reader.account());
        assert!(name.is_none_or(|name| !name.trim().is_empty() && !name.contains('\0')));
    }

    /// Reads that page in a real browser, without a call and without sound. `NOFORGETTI_TEST_BROWSER` is its exe; it gets
    /// a profile of its own.
    #[test]
    #[ignore = "opens a browser"]
    fn a_real_browser_is_read() {
        let browser = std::env::var("NOFORGETTI_TEST_BROWSER").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let page = dir.path().join("meet.html");
        std::fs::write(&page, MEET.replace("<div class=", "<div onclick=\"1\" class=")).unwrap();
        let profile = format!("--user-data-dir={}", dir.path().join("profile").display());
        let mut running = std::process::Command::new(browser).args([&profile, "--no-first-run", "--no-default-browser-check", "--window-size=900,700"]).arg(&page).spawn().unwrap();
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let (reader, began, mut last, mut seen) = (Reader::new(&[App::Meet]).unwrap(), Instant::now(), None, None);
        while began.elapsed() < Duration::from_secs(20) && last.is_none() {
            std::thread::sleep(Duration::from_millis(500));
            for window in reader.windows() {
                seen = Some(window.1);
                let asked = Instant::now();
                last = reader.look(&window);
                println!("after {:.1} s, read in {} ms: {last:?}", began.elapsed().as_secs_f32(), asked.elapsed().as_millis());
                if last.is_none() && began.elapsed() > Duration::from_secs(15) {
                    let mut out = String::new();
                    callnames::outline(&reader.tree(window.1).unwrap(), 0, &mut out);
                    println!("{out}");
                }
            }
        }
        drop(reader);
        // Edge hands the window over to another process: closing it ends them all.
        if let Some(window) = seen {
            let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            std::thread::sleep(Duration::from_secs(2));
        }
        let _ = running.kill();
        let _ = running.wait();
        if com {
            unsafe { CoUninitialize() };
        }
        let look = last.expect("the page was not read");
        let people: Vec<_> = look.people.iter().map(|p| (p.name.as_str(), p.speaking, p.me)).collect();
        assert_eq!(people, [("Mia Schulz", true, false), ("Ben Vogt", false, false), ("Jan Holm", false, true)]);
        assert_eq!(look.muted, Some(true));
    }
}
