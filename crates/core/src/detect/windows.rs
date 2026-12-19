//! Windows: who uses a microphone, window titles, and what Windows says about the user right now.
//!
//! Two signals for the microphone, either one is enough, and neither looks at an app's window, so an app
//! update cannot break them:
//! - the audio engine's capture sessions: every process with an *active* session on any capture endpoint
//!   (all of them, the communications default included);
//! - the privacy markers behind the microphone icon in the taskbar
//!   (`HKCU\...\CapabilityAccessManager\ConsentStore\microphone`): `LastUsedTimeStop = 0` means "in use now".
//!   They catch apps whose session the engine does not show as active, e.g. some Store apps.

use super::{Attention, apps};
use ::windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, TRUE};
use ::windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
};
use ::windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use ::windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use ::windows::Win32::UI::Shell::{
    QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use ::windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
use ::windows::core::{BOOL, Interface};
use std::collections::HashSet;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

const CONSENT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

/// Asks Windows who uses a microphone. Holds COM objects: create and use it on one thread.
pub struct Probe {
    /// Whether `new` initialised COM on this thread and so must uninitialise it.
    com: bool,
    devices: Option<IMMDeviceEnumerator>,
    failing: bool,
}

impl Probe {
    pub fn new() -> Self {
        // A multithreaded apartment needs no message loop, right for the monitor's own thread. On a thread that
        // already has an apartment (a UI thread) this fails with RPC_E_CHANGED_MODE and COM works as it is;
        // that initialisation is not ours to undo.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        Self { com, devices: None, failing: false }
    }

    /// Names of the programs using a microphone now (exe name without ".exe"), Noforgetti itself left out,
    /// capture sessions first.
    pub fn mic_users(&mut self) -> Vec<String> {
        let running = processes();
        let name_of = |pid: u32| running.iter().find(|(p, _)| *p == pid).map(|(_, name)| name.clone());
        let mut users: Vec<String> = match self.capture_pids() {
            Ok(pids) => {
                self.failing = false;
                pids.into_iter().filter(|&pid| pid != std::process::id()).filter_map(name_of).collect()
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
        let names: Vec<&str> = running.iter().map(|(_, n)| n.as_str()).collect();
        for user in consent_users(&desktop, &packages, &names) {
            if !users.iter().any(|u| u.eq_ignore_ascii_case(&user)) {
                users.push(user);
            }
        }
        users
    }

    /// Processes with an active session on any active capture endpoint. Each poll asks for fresh session
    /// lists: an enumerator kept from before does not see sessions opened since.
    fn capture_pids(&mut self) -> ::windows::core::Result<Vec<u32>> {
        let devices: IMMDeviceEnumerator = match self.devices.clone() {
            Some(d) => d,
            None => unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? },
        };
        self.devices = Some(devices.clone());
        let mut pids = Vec::new();
        unsafe {
            let endpoints = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for i in 0..endpoints.GetCount()? {
                // A device can vanish between listing and opening (headset unplugged): skip it.
                let Ok(manager) = endpoints.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
                let sessions = manager.GetSessionEnumerator()?;
                for j in 0..sessions.GetCount()? {
                    let Ok(session) = sessions.GetSession(j) else { continue };
                    if session.GetState().is_ok_and(|s| s == AudioSessionStateActive)
                        && let Ok(pid) = session.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId())
                        && pid != 0
                    {
                        pids.push(pid);
                    }
                }
            }
        }
        Ok(pids)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.devices = None; // released before COM goes away
        if self.com {
            unsafe { CoUninitialize() };
        }
    }
}

/// The privacy markers that say "in use now": exe keys under `NonPackaged` ("C:#Program Files#Zoom#bin#Zoom.exe")
/// and package family names of Store apps ("MSTeams_8wekyb3d8bbwe").
fn consent_in_use() -> (Vec<String>, Vec<String>) {
    let (mut desktop, mut packages) = (Vec::new(), Vec::new());
    let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(CONSENT) else { return (desktop, packages) };
    let in_use = |key: &RegKey| {
        // Stop 0 with a start time: in use now. No values at all: never used.
        key.get_value::<u64, _>("LastUsedTimeStop").is_ok_and(|stop| stop == 0) && key.get_value::<u64, _>("LastUsedTimeStart").is_ok_and(|start| start > 0)
    };
    for name in root.enum_keys().flatten() {
        let Ok(key) = root.open_subkey(&name) else { continue };
        if name.eq_ignore_ascii_case("NonPackaged") {
            desktop.extend(key.enum_keys().flatten().filter(|exe| key.open_subkey(exe).is_ok_and(|k| in_use(&k))));
        } else if in_use(&key) {
            packages.push(name);
        }
    }
    (desktop, packages)
}

/// Programs the markers name, each trusted only while it runs: an app that crashes with the microphone open
/// leaves "in use" behind. A Store app's package does not say which program it is; the running process does.
fn consent_users(desktop: &[String], packages: &[String], running: &[&str]) -> Vec<String> {
    let runs = |name: &str| running.iter().find(|r| r.eq_ignore_ascii_case(name)).map(|r| r.to_string());
    let desktop = desktop.iter().filter_map(|key| runs(exe_name(key)));
    let packages = packages.iter().filter_map(|family| apps::for_package(family)).filter_map(|app| app.windows.iter().find_map(|p| runs(p)));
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

/// Every running process as (id, exe name without ".exe").
fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            out.push((entry.th32ProcessID, exe_name(&String::from_utf16_lossy(&entry.szExeFile[..len])).to_string()));
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    out
}

/// The captions of the visible top-level windows of every process with this name, front to back.
pub fn window_titles(process: &str) -> Vec<String> {
    let pids: HashSet<u32> = processes().into_iter().filter(|(_, name)| name.eq_ignore_ascii_case(process)).map(|(pid, _)| pid).collect();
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

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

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
    fn a_marker_counts_only_while_its_program_runs() {
        let desktop = strings(&[r"C:#Program Files#Zoom#bin#Zoom.exe", r"C:#Program Files#Google#Chrome#Application#chrome.exe"]);
        assert_eq!(consent_users(&desktop, &[], &["zoom", "explorer"]), vec!["zoom"]);
        assert!(consent_users(&desktop, &[], &["explorer"]).is_empty(), "Zoom crashed with the microphone open");
    }

    #[test]
    fn a_store_marker_is_named_by_the_running_program() {
        let packages = strings(&["MSTeams_8wekyb3d8bbwe", "Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", "3CXDMCC.3CX_bhm4yemhnd70e"]);
        assert_eq!(consent_users(&[], &packages, &["ms-teams", "SoundRecorder", "explorer"]), vec!["ms-teams"]);
        assert_eq!(consent_users(&[], &packages, &["3CXSoftphone"]), vec!["3CXSoftphone"]);
    }

    /// Prints what Windows reports right now. Run with
    /// `cargo test -p noforgetti-core live_capture_sessions -- --ignored --nocapture` while something records.
    #[test]
    #[ignore = "reads this machine's audio sessions"]
    fn live_capture_sessions() {
        let mut probe = Probe::new();
        println!("capture sessions: {:?}", probe.capture_pids().map(|pids| {
            let running = processes();
            pids.iter().map(|pid| (*pid, running.iter().find(|(p, _)| p == pid).map(|(_, n)| n.clone()))).collect::<Vec<_>>()
        }));
        println!("privacy markers in use: {:?}", consent_in_use());
        let users = probe.mic_users();
        println!("microphone users: {users:?}");
        for user in &users {
            println!("  {user}: app {:?}, browser {}, windows {:?}", apps::for_process(user).map(|a| a.id), apps::is_browser(user), window_titles(user).len());
        }
        println!("microphone blocked: {}, attention: {:?}", microphone_blocked(), attention());
    }
}
