//! Reads the window of a running Teams call: who is marked as speaking, and whether the user is muted. The same
//! interface screen readers use, so nothing is hooked, injected or listened to; only labels are asked for, never
//! what stands in an input field. Runs on its own thread beside a recording and never holds it up.

use crate::callnames::{self, Keeper, Kind, Node};
use ::windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use ::windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use ::windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use ::windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, CUIAutomation8, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement, TreeScope_Subtree, UIA_AutomationIdPropertyId,
    UIA_ButtonControlTypeId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId, UIA_MenuBarControlTypeId, UIA_MenuControlTypeId, UIA_MenuItemControlTypeId,
    UIA_NamePropertyId, UIA_TextControlTypeId, UIA_TitleBarControlTypeId, UIA_ToolBarControlTypeId,
};
use ::windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible};
use ::windows::core::BOOL;
use std::path::Path;
use std::time::{Duration, Instant};

/// Time between two looks; longer when a look itself takes long, so reading never takes more than a tenth of a core.
const EVERY: Duration = Duration::from_millis(500);
/// How often the call window is searched for while there is none.
const SEARCH: Duration = Duration::from_secs(5);
/// How often another call is looked for while the user is muted in the one that was found.
const SEARCH_MUTED: Duration = Duration::from_secs(30);
/// A window with more than this is not read any further (a chat with thousands of messages).
const MOST_ELEMENTS: usize = 4000;
const DEEPEST: usize = 40;

/// Looks at the call window until `clock` returns None (the recording is over). `clock` gives the recording's own
/// seconds, so the marks fit the audio with pauses left out. `heed_mute` as in `Keeper`.
pub fn watch(dir: &Path, heed_mute: bool, clock: impl Fn() -> Option<f64>) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        match Reader::new() {
            Ok(reader) => reader.run(Keeper::new(dir, heed_mute), &clock),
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
}

impl Reader {
    fn new() -> ::windows::core::Result<Self> {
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
            Ok(Self { automation, wanted })
        }
    }

    fn run(&self, mut keeper: Keeper, clock: &impl Fn() -> Option<f64>) {
        let mut call: Option<HWND> = None;
        let mut searched: Option<Instant> = None;
        let mut said = false;
        let mut quiet = false;
        while let Some(at) = clock() {
            let began = Instant::now();
            let mut look = call.and_then(|w| self.look(w));
            let muted = |look: &Option<callnames::Look>| look.as_ref().is_some_and(|l| l.muted == Some(true));
            // Teams moves a call to another window when it is popped out or shrunk to the small one. And a call in which
            // the user is muted may be the one on hold, while they talk in another: that one counts, or their words
            // would be left out.
            let search = searched.is_none_or(|s| s.elapsed() >= SEARCH);
            if search && look.is_none() || muted(&look) && !quiet || muted(&look) && searched.is_none_or(|s| s.elapsed() >= SEARCH_MUTED) {
                searched = Some(began);
                for window in teams_windows() {
                    if look.is_some() && Some(window) == call {
                        continue;
                    }
                    if let Some(seen) = self.look(window).filter(|l| look.is_none() || l.muted == Some(false)) {
                        (call, look) = (Some(window), Some(seen));
                        if !muted(&look) {
                            break;
                        }
                    }
                }
                if look.is_none() {
                    call = None;
                }
            }
            quiet = muted(&look);
            if let Some(l) = look.as_ref().filter(|_| !said) {
                said = true;
                log::info!("the call window can be read: {} people, muted {:?}", l.people.len(), l.muted);
            }
            keeper.see(at as f32, look.as_ref());
            std::thread::sleep(EVERY.max(began.elapsed() * 9));
        }
    }

    fn look(&self, window: HWND) -> Option<callnames::Look> {
        // A minimised window keeps an old picture of who speaks.
        if unsafe { IsIconic(window) }.as_bool() {
            return None;
        }
        callnames::look(&self.tree(window)?)
    }

    fn tree(&self, window: HWND) -> Option<Node> {
        let root = unsafe { self.automation.ElementFromHandleBuildCache(window, &self.wanted) }.ok()?;
        let mut left = MOST_ELEMENTS;
        Some(node(&root, 0, &mut left))
    }
}

fn node(element: &IUIAutomationElement, depth: usize, left: &mut usize) -> Node {
    *left = left.saturating_sub(1);
    let mut out = Node::default();
    unsafe {
        out.kind = match element.CachedControlType() {
            Ok(k) if k == UIA_ButtonControlTypeId => Kind::Button,
            Ok(k) if k == UIA_MenuItemControlTypeId => Kind::MenuItem,
            Ok(k) if k == UIA_TextControlTypeId => Kind::Text,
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

/// The visible windows a Teams call can be in: the app's own, and a browser window whose tab is Teams.
fn teams_windows() -> Vec<HWND> {
    struct Search {
        programs: super::platform::Processes,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn each(window: HWND, data: LPARAM) -> BOOL {
        let search = unsafe { &mut *(data.0 as *mut Search) };
        let mut pid = 0;
        unsafe {
            if IsWindowVisible(window).as_bool() && GetWindowThreadProcessId(window, Some(&raw mut pid)) != 0 {
                let teams = match search.programs.name(pid) {
                    Some(name) if name.eq_ignore_ascii_case("ms-teams") => true,
                    Some(name) if super::apps::is_browser(name) => {
                        let mut text = vec![0u16; GetWindowTextLengthW(window).max(0) as usize + 1];
                        let len = GetWindowTextW(window, &mut text).max(0) as usize;
                        String::from_utf16_lossy(&text[..len]).contains("Microsoft Teams")
                    }
                    _ => false,
                };
                if teams {
                    search.found.push(window);
                }
            }
        }
        TRUE
    }
    let mut search = Search { programs: super::platform::Processes::now(), found: Vec::new() };
    // `search` outlives the call; EnumWindows only calls back before it returns.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut search as isize)) };
    search.found
}

/// What the reader sees right now, for support ("names are missing"): the structure of every Teams window, with all
/// words but the known buttons blanked out, so nobody's name or message leaves the computer with it.
pub fn describe() -> String {
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let mut out = String::new();
    match Reader::new() {
        Ok(reader) => {
            for window in teams_windows() {
                let began = Instant::now();
                match reader.tree(window) {
                    Some(tree) => {
                        let look = callnames::look(&tree);
                        out += &format!("== window, read in {} ms, call: {}\n", began.elapsed().as_millis(), look.is_some());
                        if let Some(l) = look {
                            out += &format!("people {}, speaking {}, me {}, muted {:?}\n", l.people.len(), l.people.iter().filter(|p| p.speaking).count(), l.people.iter().filter(|p| p.me).count(), l.muted);
                        }
                        callnames::outline(&tree, 0, &mut out);
                    }
                    None => out += "== window, not readable\n",
                }
            }
        }
        Err(e) => out += &format!("{e}\n"),
    }
    if com {
        unsafe { CoUninitialize() };
    }
    if out.is_empty() { "no Teams window\n".into() } else { out }
}
