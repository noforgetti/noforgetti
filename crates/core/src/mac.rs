//! What macOS says about the computer and its programs: which app a process belongs to, what keeps the Mac awake, power,
//! memory, disk, network.

use objc2::rc::Retained;
use objc2_foundation::{NSActivityOptions, NSArray, NSBundle, NSDictionary, NSNumber, NSObjectProtocol, NSProcessInfo, NSString};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The file a process runs from.
fn path_of(pid: i32) -> Option<PathBuf> {
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is as large as said.
    let n = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    (n > 0).then(|| PathBuf::from(String::from_utf8_lossy(&buffer[..n as usize]).into_owned()))
}

/// The app a file lies in: the outermost, because the helpers of a browser or of Teams are apps within the app.
fn app_around(file: &Path) -> Option<PathBuf> {
    let mut app = PathBuf::new();
    for part in file.components() {
        app.push(part);
        if Path::new(&part).extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
            return Some(app);
        }
    }
    None
}

fn bundle_id(app: &Path) -> Option<String> {
    Some(NSBundle::bundleWithPath(&NSString::from_str(app.to_str()?))?.bundleIdentifier()?.to_string())
}

/// The process on whose behalf another one works: Safari for the one that plays its sound. macOS keeps this for its own
/// permission questions; where it cannot be asked, a process answers for itself.
fn responsible(pid: i32) -> i32 {
    static ASK: OnceLock<Option<unsafe extern "C" fn(i32) -> i32>> = OnceLock::new();
    let ask = ASK.get_or_init(|| {
        // SAFETY: a function of the system library that takes and returns a pid_t.
        let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"responsibility_get_pid_responsible_for_pid".as_ptr()) };
        (!found.is_null()).then(|| unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32) -> i32>(found) })
    });
    ask.map(|ask| unsafe { ask(pid) }).filter(|pid| *pid > 0).unwrap_or(pid)
}

/// The processes an app was started as, given one of its helpers or itself. More than one when it runs several times.
pub fn main_processes(pid: i32) -> Vec<i32> {
    let program = path_of(pid).and_then(|file| app_around(&file)).and_then(|app| NSBundle::bundleWithPath(&NSString::from_str(app.to_str()?))?.executablePath()).map(|p| PathBuf::from(p.to_string()));
    let Some(program) = program else { return vec![responsible(pid)] };
    // SAFETY: the buffer is as large as said; without one the system tells how many there are.
    let mut all = vec![0i32; unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) }.max(0) as usize + 64];
    let n = unsafe { libc::proc_listallpids(all.as_mut_ptr().cast(), (all.len() * size_of::<i32>()) as i32) };
    all.truncate(n.max(0) as usize);
    all.retain(|p| path_of(*p).is_some_and(|file| file == program));
    all
}

/// The bundle id of the app a process belongs to. `own` is the process's own id, for one that lies in no app.
pub fn app_of(pid: i32, own: &str) -> String {
    let around = |pid| path_of(pid).and_then(|file| app_around(&file)).and_then(|app| bundle_id(&app));
    around(pid).or_else(|| around(responsible(pid))).unwrap_or_else(|| own.to_string())
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMCopyAssertionsByProcess(by_process: *mut *const c_void) -> i32;
    fn IOPSGetTimeRemainingEstimate() -> f64;
}

/// What a program tells the Mac to stay awake for.
#[derive(Clone, Debug)]
pub struct Awake {
    pub pid: i32,
    /// "WebRTC has active PeerConnections"
    pub name: String,
    /// The screen has to stay on, too.
    pub screen: bool,
}

/// Everything that keeps the Mac awake now. Needs no permission.
pub fn awake() -> Vec<Awake> {
    type ByProcess = NSDictionary<NSNumber, NSArray<NSDictionary<NSString>>>;
    let mut found = std::ptr::null();
    // SAFETY: on success the dictionary is ours; its keys are process numbers, its values lists of dictionaries.
    let by_process = unsafe {
        if IOPMCopyAssertionsByProcess(&mut found) != 0 {
            return Vec::new();
        }
        Retained::from_raw(found.cast_mut().cast::<ByProcess>())
    };
    let Some(by_process) = by_process else { return Vec::new() };
    let text = |one: &NSDictionary<NSString>, key: &str| one.objectForKey(&NSString::from_str(key)).and_then(|v| v.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default();
    let mut all = Vec::new();
    for pid in by_process.allKeys() {
        for one in by_process.objectForKey(&pid).iter().flat_map(|list| list.to_vec()) {
            let kind = text(&one, "AssertType");
            all.push(Awake { pid: pid.as_i32(), name: text(&one, "AssertName"), screen: kind.contains("DisplaySleep") });
        }
    }
    all
}

/// Keeps the Mac from going to sleep by itself, and this app from being slowed down behind other windows, until dropped.
/// The screen may still turn off.
pub struct KeepAwake(Retained<objc2::runtime::ProtocolObject<dyn NSObjectProtocol>>);

impl KeepAwake {
    pub fn new(why: &str) -> Self {
        Self(NSProcessInfo::processInfo().beginActivityWithOptions_reason(NSActivityOptions::UserInitiated, &NSString::from_str(why)))
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        // SAFETY: the token comes from `beginActivity…` and is ended once.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

/// Whether the Mac runs on power from the socket.
pub fn on_mains() -> bool {
    // -2: no limit, it is plugged in; -1: on battery, still estimating.
    unsafe { IOPSGetTimeRemainingEstimate() == -2.0 }
}

/// Memory programs can have without anything being pushed out, in bytes: what is free, and what macOS keeps only as
/// long as nobody wants it.
pub fn free_memory() -> Option<u64> {
    // SAFETY: the structure is plain numbers, the count says how large it is.
    unsafe {
        let mut stats: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = (size_of::<libc::vm_statistics64>() / size_of::<libc::integer_t>()) as libc::mach_msg_type_number_t;
        #[allow(deprecated)]
        let host = libc::mach_host_self();
        if libc::host_statistics64(host, libc::HOST_VM_INFO64, (&raw mut stats).cast(), &mut count) != 0 {
            return None;
        }
        let page = libc::sysconf(libc::_SC_PAGESIZE) as u64;
        Some((u64::from(stats.free_count) + u64::from(stats.inactive_count) + u64::from(stats.purgeable_count)) * page)
    }
}

/// Everything this thread does from now on gives way to what the user does.
pub fn give_way() {
    // Not "background": that keeps to the two or four slow cores also while the others have nothing to do.
    // SAFETY: a plain call about this thread.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0) };
}

/// The end of `give_way`.
pub fn take_turn() {
    // SAFETY: as above.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_DEFAULT, 0) };
}

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_path_monitor_create() -> *mut c_void;
    fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *mut c_void);
    fn nw_path_monitor_set_update_handler(monitor: *mut c_void, handler: &block2::Block<dyn Fn(*mut c_void)>);
    fn nw_path_monitor_start(monitor: *mut c_void);
    fn nw_path_monitor_cancel(monitor: *mut c_void);
    fn nw_path_is_expensive(path: *mut c_void) -> bool;
    fn nw_path_is_constrained(path: *mut c_void) -> bool;
    fn nw_release(object: *mut c_void);
    fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
}

/// Whether the connection is a phone's, or one the user switched to "low data mode". Takes a moment to answer.
pub fn metered() -> bool {
    let (tell, told) = std::sync::mpsc::channel();
    let handler = block2::RcBlock::new(move |path: *mut c_void| {
        // SAFETY: the path lives as long as this call.
        let _ = tell.send(unsafe { nw_path_is_expensive(path) || nw_path_is_constrained(path) });
    });
    // SAFETY: made, started, ended and given back here; the monitor keeps its own copy of the handler.
    unsafe {
        let monitor = nw_path_monitor_create();
        if monitor.is_null() {
            return false;
        }
        nw_path_monitor_set_queue(monitor, dispatch_get_global_queue(0, 0));
        nw_path_monitor_set_update_handler(monitor, &handler);
        nw_path_monitor_start(monitor);
        let answer = told.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or(false);
        nw_path_monitor_cancel(monitor);
        nw_release(monitor);
        answer
    }
}

/// Bytes an ordinary program can still write to the disk that holds `folder`.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(folder.as_os_str())).ok()?;
    // SAFETY: a path that ends with a zero, and room for the answer.
    unsafe {
        let mut disk: libc::statfs = std::mem::zeroed();
        (libc::statfs(folder.as_ptr(), &mut disk) == 0).then(|| disk.f_bavail * u64::from(disk.f_bsize))
    }
}

/// "27.0.1" and "26A434".
pub fn version() -> Option<(String, String)> {
    let ask = |what| Some(String::from_utf8_lossy(&std::process::Command::new("/usr/bin/sw_vers").arg(what).output().ok()?.stdout).trim().to_string()).filter(|v| !v.is_empty());
    Some((ask("-productVersion")?, ask("-buildVersion")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_belongs_to_the_app_around_it() {
        let app = |file: &str| app_around(Path::new(file)).map(|p| p.display().to_string());
        assert_eq!(app("/Applications/Google Chrome.app/Contents/Frameworks/X.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper").as_deref(), Some("/Applications/Google Chrome.app"));
        assert_eq!(app("/usr/libexec/avconferenced"), None);
        assert_eq!(app_of(1, "launchd"), "launchd", "in no app");
    }

    #[test]
    fn what_keeps_the_mac_awake_can_be_read() {
        let us = std::process::id() as i32;
        let ours = || awake().iter().any(|a| a.pid == us && a.name.contains("a test"));
        assert!(!ours());
        let held = KeepAwake::new("a test");
        assert!(ours());
        drop(held);
        assert!(!ours());
    }

    #[test]
    fn disk_network_and_version_can_be_asked() {
        assert!(free_space(Path::new("/")).is_some_and(|free| free > 1_000_000));
        assert!(free_space(Path::new("/not/there")).is_none());
        metered(); // whatever it says, it answers
        assert!(version().is_some_and(|(version, _)| version.split('.').next().is_some_and(|major| major.parse::<u32>().is_ok_and(|m| m >= 14))));
    }

    #[test]
    fn free_memory_is_a_part_of_all_memory() {
        let free = free_memory().unwrap() as f64 / 1e9;
        assert!(free > 0.05 && free < crate::summary::local::ram_gb() as f64 * 1.1, "{free}");
    }
}
