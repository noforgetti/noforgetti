//! Windows: who uses a microphone, window titles, and what Windows says about the user right now.
//!
//! Two signals for the microphone, either one is enough, and neither looks at an app's window, so an app
//! update cannot break them:
//! - the audio engine's capture sessions: every process with an *active* session on any capture endpoint
//!   (all of them, the communications default included);
//! - the privacy markers behind the microphone icon in the taskbar
//!   (`HKCU\...\CapabilityAccessManager\ConsentStore\microphone`): `LastUsedTimeStop = 0` means "in use now".
//!   They catch apps whose session the engine does not show as active, e.g. some Store apps.

use super::{Attention, apps, made_up};
use ::windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, TRUE};
use ::windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eRender,
};
use ::windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use ::windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use ::windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use ::windows::Win32::System::Registry::{HKEY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegNotifyChangeKeyValue};
use ::windows::Win32::System::Threading::{
    CreateEventW, GetProcessTimes, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEDEFAULT,
};
use ::windows::Win32::UI::Shell::{
    QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use ::windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
use ::windows::core::{BOOL, Interface};
use std::collections::HashSet;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_NOTIFY};

const CONSENT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

/// Asks Windows who uses a microphone. Holds COM objects: create and use it on one thread.
pub struct Probe {
    /// Whether `new` initialised COM on this thread and so must uninitialise it.
    com: bool,
    devices: Option<IMMDeviceEnumerator>,
    failing: bool,
    markers: Option<MarkerWatch>,
}

impl Probe {
    pub fn new() -> Self {
        // A multithreaded apartment needs no message loop, right for the monitor's own thread. On a thread that
        // already has an apartment (a UI thread) this fails with RPC_E_CHANGED_MODE and COM works as it is;
        // that initialisation is not ours to undo.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        Self { com, devices: None, failing: false, markers: None }
    }

    /// Calls `tell` (on another thread) as soon as a program begins or ends using the microphone. Tells whether Windows
    /// does that here; `watch_on` asks for the next change after each call.
    pub fn watch(&mut self, tell: impl Fn() + Send + Sync + 'static) -> bool {
        if made_up().is_some() {
            return false; // Windows knows nothing of it
        }
        self.markers = MarkerWatch::new(Box::new(tell));
        self.watch_on()
    }

    pub fn watch_on(&mut self) -> bool {
        self.markers.as_ref().is_some_and(MarkerWatch::arm)
    }

    /// Names of the programs using a microphone now (exe name without ".exe"), Noforgetti itself left out,
    /// capture sessions first. Costs some 30 ms of processor time.
    pub fn mic_users(&mut self) -> Vec<String> {
        if let Some(apps) = made_up() {
            return apps;
        }
        let pids: Vec<u32> = match self.capture_pids() {
            Ok(pids) => {
                self.failing = false;
                pids.into_iter().filter(|&pid| pid != std::process::id()).collect()
            }
            Err(e) => {
                // Once per failure, not every poll; the enumerator is made anew in case the devices changed.
                if !self.failing {
                    log::warn!("audio sessions unreadable: {e}");
                }
                self.failing = true;
                self.devices = None;
                Vec::new()
            }
        };
        let (desktop, packages) = consent_in_use();
        if pids.is_empty() && desktop.is_empty() && packages.is_empty() {
            return Vec::new(); // listing every running program is the dearest part, and nobody asks for a name
        }
        let running = Processes::now();
        // Teams and Zoom open the microphone in a helper program: the call app above it counts.
        let mut users: Vec<String> = pids.into_iter().filter_map(|pid| running.call_app(pid).or_else(|| running.name(pid)).map(str::to_owned)).collect();
        let names: Vec<&str> = running.0.iter().map(|p| p.name.as_str()).collect();
        for user in consent_users(&desktop, &packages, &names, |name| running.since(name)) {
            if !users.iter().any(|u| u.eq_ignore_ascii_case(&user)) {
                users.push(user);
            }
        }
        users
    }

    /// Whether this program, or a helper it started, plays something that can be heard now. Several looks, because
    /// between two words there is a moment of nothing.
    pub fn is_heard(&mut self, process: &str) -> bool {
        if let Some(apps) = made_up() {
            return apps.iter().any(|app| app == process) && crate::recorder::others_heard_within(std::time::Duration::from_secs(2));
        }
        self.loudest(process) > AUDIBLE
    }

    /// Whether this program, or a helper it started, has a playback running, silent or not: a call has one as soon as
    /// it rings, dictation and a voice message do not.
    pub fn plays(&mut self, process: &str) -> bool {
        if let Some(apps) = made_up() {
            return apps.iter().any(|app| app == process);
        }
        let Some(devices) = self.devices.clone() else { return true };
        let running = Processes::now();
        meters(&devices, |pid| running.call_app(pid).is_some_and(|name| name.eq_ignore_ascii_case(process))).map_or(true, |m| !m.is_empty())
    }

    /// The loudest moment of this program's sound within a quarter of a second; 0 when it plays nothing.
    fn loudest(&mut self, process: &str) -> f32 {
        let Some(devices) = self.devices.clone() else { return 0.0 };
        let running = Processes::now();
        let of_app = |pid: u32| running.call_app(pid).is_some_and(|name| name.eq_ignore_ascii_case(process));
        let Ok(meters) = meters(&devices, of_app) else { return 0.0 };
        let mut loudest = 0.0f32;
        for look in 0..5 {
            if look > 0 && !meters.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            // SAFETY: a plain call on an interface that lives in `meters`.
            loudest = meters.iter().filter_map(|m| unsafe { m.GetPeakValue() }.ok()).fold(loudest, f32::max);
            if loudest > AUDIBLE {
                break;
            }
        }
        loudest
    }

    /// Processes with an active session on any active capture endpoint. Each poll asks for fresh session
    /// lists: an enumerator kept from before does not see sessions opened since.
    fn capture_pids(&mut self) -> ::windows::core::Result<Vec<u32>> {
        let devices: IMMDeviceEnumerator = match self.devices.clone() {
            Some(d) => d,
            None => unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? },
        };
        self.devices = Some(devices.clone());
        Ok(sessions_on(&devices, true)?.into_iter().flat_map(|(_, pids)| pids).collect())
    }
}

/// Louder than this (-74 dB) counts as heard. Quiet speech was measured around 0.001; a program that plays nothing
/// gives exactly 0.
const AUDIBLE: f32 = 0.0002;

/// The level meters of the playback sessions running now whose process `wanted` picks.
fn meters(devices: &IMMDeviceEnumerator, wanted: impl Fn(u32) -> bool) -> ::windows::core::Result<Vec<IAudioMeterInformation>> {
    let mut out = Vec::new();
    each_session(devices, false, |_, session, pid| {
        if wanted(pid) && let Ok(meter) = session.cast() {
            out.push(meter);
        }
    })?;
    Ok(out)
}

/// Every active device and the processes (Noforgetti left out) whose sound runs on it now.
fn sessions_on(devices: &IMMDeviceEnumerator, capture: bool) -> ::windows::core::Result<Vec<(IMMDevice, Vec<u32>)>> {
    let mut out: Vec<(IMMDevice, Vec<u32>)> = Vec::new();
    let mut last = None;
    each_session(devices, capture, |device, _, pid| {
        if last != Some(device.0) {
            last = Some(device.0);
            out.push((device.1.clone(), Vec::new()));
        }
        out.last_mut().expect("just added").1.push(pid);
    })?;
    Ok(out)
}

/// Calls `found` for every session with sound running now, Noforgetti's own left out: the device (its place in the
/// list and itself), the session, the process.
fn each_session(devices: &IMMDeviceEnumerator, capture: bool, mut found: impl FnMut((u32, &IMMDevice), &IAudioSessionControl, u32)) -> ::windows::core::Result<()> {
    // SAFETY: plain COM calls on interfaces that live until the end of this function.
    unsafe {
        let endpoints = devices.EnumAudioEndpoints(if capture { eCapture } else { eRender }, DEVICE_STATE_ACTIVE)?;
        for i in 0..endpoints.GetCount()? {
            // A device can vanish between listing and opening (headset unplugged): skip it.
            let Ok(device) = endpoints.Item(i) else { continue };
            let Ok(sessions) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions.GetSession(j) else { continue };
                if session.GetState().is_ok_and(|s| s == AudioSessionStateActive)
                    && let Ok(pid) = session.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId())
                    && pid != 0
                    && pid != std::process::id()
                {
                    found((i, &device), &session, pid);
                }
            }
        }
    }
    Ok(())
}

/// The same for the recorder, which has COM running on its thread or gets it here.
pub fn active_sessions(capture: bool) -> ::windows::core::Result<Vec<(IMMDevice, Vec<u32>)>> {
    // SAFETY: see above; starting COM twice on a thread is allowed.
    let devices: IMMDeviceEnumerator = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?
    };
    sessions_on(&devices, capture)
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.devices = None; // released before COM goes away
        if self.com {
            unsafe { CoUninitialize() };
        }
    }
}

/// Has Windows report when a privacy marker is written. Nothing runs until then: a thread of the system's own pool waits.
struct MarkerWatch {
    key: Option<RegKey>,
    event: HANDLE,
    wait: HANDLE,
    tell: *mut Tell,
}

type Tell = Box<dyn Fn() + Send + Sync>;

impl MarkerWatch {
    fn new(tell: Tell) -> Option<Self> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(CONSENT, KEY_NOTIFY).ok()?;
        // SAFETY: plain calls; `tell` is freed in `drop`, after Windows has ended the wait that uses it.
        unsafe {
            let event = CreateEventW(None, false, false, None).ok()?;
            let mut watch = Self { key: Some(key), event, wait: HANDLE::default(), tell: Box::into_raw(Box::new(tell)) };
            RegisterWaitForSingleObject(&mut watch.wait, event, Some(marker_written), Some(watch.tell as _), INFINITE, WT_EXECUTEDEFAULT).ok()?;
            Some(watch)
        }
    }

    /// Windows reports one change per request.
    fn arm(&self) -> bool {
        let what = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;
        // SAFETY: key and event live as long as the request; dropping the key ends it.
        self.key.as_ref().is_some_and(|key| unsafe { RegNotifyChangeKeyValue(HKEY(key.raw_handle() as _), true, what, Some(self.event), true) }.is_ok())
    }
}

unsafe extern "system" fn marker_written(tell: *mut std::ffi::c_void, _: bool) {
    // SAFETY: `MarkerWatch` keeps it until this can no longer be called.
    unsafe { (*(tell as *const Tell))() }
}

impl Drop for MarkerWatch {
    fn drop(&mut self) {
        self.key = None;
        // SAFETY: the wait is over, a running `marker_written` included, before what it uses goes.
        unsafe {
            if !self.wait.is_invalid() {
                let _ = UnregisterWaitEx(self.wait, Some(INVALID_HANDLE_VALUE));
            }
            let _ = CloseHandle(self.event);
            drop(Box::from_raw(self.tell));
        }
    }
}

/// A privacy marker that says "in use now".
#[derive(Debug)]
struct Marker {
    whose: String,
    /// Since when, as Windows counts time.
    since: u64,
}

/// The privacy markers that say "in use now": exe keys under `NonPackaged` ("C:#Program Files#Zoom#bin#Zoom.exe")
/// and package family names of Store apps ("MSTeams_8wekyb3d8bbwe").
fn consent_in_use() -> (Vec<Marker>, Vec<Marker>) {
    let (mut desktop, mut packages) = (Vec::new(), Vec::new());
    let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(CONSENT) else { return (desktop, packages) };
    let in_use = |key: &RegKey, whose: &str| {
        // Stop 0 with a start time: in use now. No values at all: never used.
        let since = key.get_value::<u64, _>("LastUsedTimeStart").ok().filter(|&start| start > 0)?;
        key.get_value::<u64, _>("LastUsedTimeStop").is_ok_and(|stop| stop == 0).then(|| Marker { whose: whose.to_string(), since })
    };
    for name in root.enum_keys().flatten() {
        let Ok(key) = root.open_subkey(&name) else { continue };
        if name.eq_ignore_ascii_case("NonPackaged") {
            desktop.extend(key.enum_keys().flatten().filter_map(|exe| in_use(&key.open_subkey(&exe).ok()?, &exe)));
        } else {
            packages.extend(in_use(&key, &name));
        }
    }
    (desktop, packages)
}

/// Programs the markers name, each trusted only while it runs, and only when it ran already as the marker was written: an
/// app that crashes with the microphone open leaves "in use" behind, and so does a computer that loses its power in a call.
/// Started again, the app would look like a call that never ends. `started` says since when a program runs. A Store
/// app's package does not say which program it is; the running process does.
fn consent_users(desktop: &[Marker], packages: &[Marker], running: &[&str], started: impl Fn(&str) -> Option<u64>) -> Vec<String> {
    let runs = |name: &str, since: u64| running.iter().find(|r| r.eq_ignore_ascii_case(name)).filter(|r| started(r).is_none_or(|at| at <= since)).map(|r| r.to_string());
    let desktop = desktop.iter().filter_map(|m| runs(exe_name(&m.whose), m.since));
    let packages = packages.iter().filter_map(|m| Some((apps::for_package(&m.whose)?, m.since))).filter_map(|(app, since)| app.windows.iter().find_map(|p| runs(p, since)));
    desktop.chain(packages).collect()
}

/// The exe name without ".exe" from a path or a marker key ('#' for '\'). Only the name counts: matching the
/// path once made any program under a folder named "teams" a Teams call, Noforgetti included.
fn exe_name(path: &str) -> &str {
    let file = path.rsplit(['#', '\\', '/']).next().unwrap_or(path);
    match file.len().checked_sub(4) {
        Some(cut) if file.is_char_boundary(cut) && file[cut..].eq_ignore_ascii_case(".exe") => &file[..cut],
        _ => file,
    }
}

struct Process {
    pid: u32,
    parent: u32,
    /// The exe name without ".exe".
    name: String,
}

/// The programs running at one moment.
pub struct Processes(Vec<Process>);

impl Processes {
    pub fn now() -> Self {
        Self(processes())
    }

    pub fn name(&self, pid: u32) -> Option<&str> {
        self.0.iter().find(|p| p.pid == pid).map(|p| p.name.as_str())
    }

    /// Since when a program with this name runs (the first of them), as Windows counts time. None: Windows does not say.
    fn since(&self, name: &str) -> Option<u64> {
        self.0.iter().filter(|p| p.name.eq_ignore_ascii_case(name)).filter_map(|p| started(p.pid)).min()
    }

    /// The call app or browser a process belongs to: itself, or one that started it. Teams runs a call's sound in
    /// "ms-teams_modulehost", Zoom in "aomhost64", WebView apps in "msedgewebview2".
    pub fn call_app(&self, pid: u32) -> Option<&str> {
        let mut at = pid;
        for _ in 0..5 {
            let p = self.0.iter().find(|p| p.pid == at)?;
            if apps::for_process(&p.name).is_some() || apps::is_browser(&p.name) {
                return Some(&p.name);
            }
            at = p.parent;
        }
        None
    }
}

/// Every running process.
fn processes() -> Vec<Process> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            out.push(Process { pid: entry.th32ProcessID, parent: entry.th32ParentProcessID, name: exe_name(&String::from_utf16_lossy(&entry.szExeFile[..len])).to_string() });
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    out
}

/// When a process was started.
fn started(pid: u32) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, ended, kernel, user] = &mut times;
    // SAFETY: the handle is closed again, and the four times live as long as the call.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read = GetProcessTimes(process, created, ended, kernel, user);
        let _ = CloseHandle(process);
        read.ok()?;
    }
    Some((created.dwHighDateTime as u64) << 32 | created.dwLowDateTime as u64)
}

/// The captions of the visible top-level windows of every process with this name, front to back.
pub fn window_titles(process: &str) -> Vec<String> {
    let pids: HashSet<u32> = processes().into_iter().filter(|p| p.name.eq_ignore_ascii_case(process)).map(|p| p.pid).collect();
    if pids.is_empty() {
        return Vec::new();
    }
    let mut found = (pids, Vec::<String>::new());
    unsafe extern "system" fn each(window: HWND, data: LPARAM) -> BOOL {
        let (pids, titles) = unsafe { &mut *(data.0 as *mut (HashSet<u32>, Vec<String>)) };
        let mut pid = 0;
        unsafe {
            if IsWindowVisible(window).as_bool() && GetWindowThreadProcessId(window, Some(&raw mut pid)) != 0 && pids.contains(&pid) {
                let mut text = vec![0u16; GetWindowTextLengthW(window).max(0) as usize + 1];
                let len = GetWindowTextW(window, &mut text).max(0) as usize;
                if len > 0 {
                    titles.push(String::from_utf16_lossy(&text[..len]));
                }
            }
        }
        TRUE
    }
    // `found` outlives the call; EnumWindows only calls back before it returns.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
    found.1
}

/// True when Windows keeps the microphone from desktop apps like Noforgetti: switched off for the whole device,
/// for this user, or for desktop apps only. All three sit on Settings → Privacy → Microphone
/// (`ms-settings:privacy-microphone`).
pub fn microphone_blocked() -> bool {
    let denied = |root, path: &str| {
        RegKey::predef(root).open_subkey(path).and_then(|k| k.get_value::<String, _>("Value")).is_ok_and(|v| v.eq_ignore_ascii_case("Deny"))
    };
    denied(HKEY_LOCAL_MACHINE, CONSENT) || denied(HKEY_CURRENT_USER, CONSENT) || denied(HKEY_CURRENT_USER, &format!(r"{CONSENT}\NonPackaged"))
}

pub fn attention() -> Attention {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_APP) => Attention::Presenting,
        Ok(QUNS_QUIET_TIME | QUNS_NOT_PRESENT) => Attention::Quiet,
        _ => Attention::Free,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_name_programs_by_exe_name_not_by_path() {
        assert_eq!(exe_name(r"C:#Users#x#AppData#Local#Microsoft#Teams#current#Teams.exe"), "Teams");
        assert_eq!(exe_name(r"C:#Program Files (x86)#MicroSIP#microsip.EXE"), "microsip");
        assert_eq!(exe_name("ms-teams.exe"), "ms-teams");
        assert_eq!(exe_name("WhatsApp.Root.exe"), "WhatsApp.Root");
        assert_eq!(exe_name("x"), "x");
        // A program under a folder named after Teams is not Teams.
        for key in [r"C:#Users#x#Downloads#teams-meeting-scribe#bin#Noforgetti.exe", r"C:#Tools#Teams#notepad.exe", r"C:#Users#x#AppData#Local#slack#Update.exe"] {
            assert_eq!(apps::for_process(exe_name(key)), None, "{key}");
        }
    }

    #[test]
    fn a_helper_program_belongs_to_the_call_app_that_started_it() {
        let p = |pid, parent, name: &str| Process { pid, parent, name: name.into() };
        let all = Processes(vec![p(1, 0, "explorer"), p(10, 1, "ms-teams"), p(11, 10, "ms-teams_modulehost"), p(20, 1, "Zoom"), p(21, 20, "aomhost64"), p(30, 1, "Spotify"), p(40, 40, "loop")]);
        assert_eq!(all.call_app(11), Some("ms-teams"));
        assert_eq!(all.call_app(21), Some("Zoom"));
        assert_eq!(all.call_app(30), None);
        assert_eq!(all.call_app(40), None, "a process that is its own parent ends the search");
        assert_eq!(all.call_app(99), None);
    }

    /// What one look costs, piece by piece (`--ignored --nocapture`): it runs every ten seconds, day and night.
    #[test]
    #[ignore = "measures this computer"]
    fn live_cost_of_a_look() {
        let mut probe = Probe::new();
        probe.mic_users();
        let time = |what: &str, f: &mut dyn FnMut()| {
            let t = std::time::Instant::now();
            (0..50).for_each(|_| f());
            println!("{what}: {:.2} ms", t.elapsed().as_secs_f64() * 20.0);
        };
        time("processes", &mut || drop(Processes::now()));
        time("sessions", &mut || drop(probe.capture_pids()));
        time("markers", &mut || drop(consent_in_use()));
        time("all together", &mut || drop(probe.mic_users()));
    }

    #[test]
    fn a_new_marker_is_noticed_at_once() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let mut probe = Probe::new();
        let tell = move || {
            let _ = tx.lock().unwrap().send(());
        };
        if !probe.watch(tell) {
            return; // no such key on this computer (a bare build machine): it is looked at every two seconds
        }
        let test = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(CONSENT, winreg::enums::KEY_ALL_ACCESS).unwrap();
        let name = format!("Noforgetti.Test.{}", std::process::id());
        test.create_subkey(&name).unwrap();
        let told = |rx: &std::sync::mpsc::Receiver<()>| rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok();
        let first = told(&rx);
        let on = probe.watch_on();
        test.delete_subkey(&name).unwrap();
        assert!(first && on && told(&rx), "the first change, and the next one");
    }

    fn markers(whose: &[&str]) -> Vec<Marker> {
        whose.iter().map(|w| Marker { whose: w.to_string(), since: 100 }).collect()
    }

    #[test]
    fn a_program_that_runs_says_since_when() {
        let now = Processes::now();
        let me = now.name(std::process::id()).unwrap().to_string();
        assert!(now.since(&me).is_some_and(|at| at > 0));
        assert_eq!(now.since("no such program"), None);
    }

    #[test]
    fn a_marker_counts_only_while_its_program_runs() {
        let desktop = markers(&[r"C:#Program Files#Zoom#bin#Zoom.exe", r"C:#Program Files#Google#Chrome#Application#chrome.exe"]);
        assert_eq!(consent_users(&desktop, &[], &["zoom", "explorer"], |_| Some(50)), vec!["zoom"]);
        assert_eq!(consent_users(&desktop, &[], &["zoom", "explorer"], |_| None), vec!["zoom"], "Windows does not say since when it runs");
        assert!(consent_users(&desktop, &[], &["explorer"], |_| Some(50)).is_empty(), "Zoom crashed with the microphone open");
        assert!(consent_users(&desktop, &[], &["zoom", "explorer"], |_| Some(150)).is_empty(), "and was started again");
    }

    #[test]
    fn a_store_marker_is_named_by_the_running_program() {
        let packages = markers(&["MSTeams_8wekyb3d8bbwe", "Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", "3CXDMCC.3CX_bhm4yemhnd70e"]);
        assert_eq!(consent_users(&[], &packages, &["ms-teams", "SoundRecorder", "explorer"], |_| Some(50)), vec!["ms-teams"]);
        assert_eq!(consent_users(&[], &packages, &["3CXSoftphone"], |_| Some(50)), vec!["3CXSoftphone"]);
    }

    /// Prints what Windows reports right now. Run with
    /// `cargo test -p noforgetti-core live_capture_sessions -- --ignored --nocapture` while something records.
    #[test]
    #[ignore = "reads this machine's audio sessions"]
    fn live_capture_sessions() {
        let mut probe = Probe::new();
        println!("capture sessions: {:?}", probe.capture_pids().map(|pids| {
            let running = processes();
            pids.iter().map(|pid| (*pid, running.iter().find(|p| p.pid == *pid).map(|p| p.name.clone()))).collect::<Vec<_>>()
        }));
        println!("privacy markers in use: {:?}", consent_in_use());
        let users = probe.mic_users();
        println!("microphone users: {users:?}");
        for user in &users {
            println!("  {user}: app {:?}, browser {}, windows {:?}", apps::for_process(user).map(|a| a.id), apps::is_browser(user), window_titles(user).len());
        }
        for name in ["ms-teams", "Zoom", "chrome", "msedge"] {
            println!("  {name} is heard: {}, level {:.5}", probe.is_heard(name), probe.loudest(name));
        }
        println!("microphone blocked: {}, attention: {:?}", microphone_blocked(), attention());
    }
}
