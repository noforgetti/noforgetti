//! "Start when signing in": the per-user Run key on Windows, a login item from the app bundle on the Mac. Development builds never register themselves.

pub fn apply(enabled: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    #[cfg(windows)]
    windows(enabled);
    #[cfg(target_os = "macos")]
    mac(enabled);
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = enabled;
}

/// Whether the user has switched it off in the system's own list (Task Manager, Login Items). That wins, and the setting here
/// would say "on" all the same.
pub fn switched_off_elsewhere() -> bool {
    #[cfg(windows)]
    {
        let key = if crate::install::for_everyone() { winreg::enums::HKEY_LOCAL_MACHINE } else { winreg::enums::HKEY_CURRENT_USER };
        let state = winreg::RegKey::predef(key).open_subkey(APPROVED).and_then(|k| k.get_raw_value("Noforgetti"));
        // 2 is on, 3 is off; without a value nobody has touched it.
        state.is_ok_and(|v| v.bytes.first().is_some_and(|b| b & 1 == 1))
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_service_management::{SMAppService, SMAppServiceStatus};
        // SAFETY: plain calls; the name is that of a file in the bundle.
        crate::mac::is_installed()
            && unsafe { SMAppService::agentServiceWithPlistName(&objc2_foundation::NSString::from_str("com.noforgetti.desktop.login.plist")).status() } == SMAppServiceStatus::RequiresApproval
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    false
}

#[cfg(windows)]
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// Switched on here by hand: that counts more than what was once chosen in the Task Manager.
#[cfg(windows)]
fn forget_task_manager() {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey_with_flags(APPROVED, winreg::enums::KEY_SET_VALUE);
    let _ = key.and_then(|k| k.delete_value("Noforgetti"));
}

/// The setting was changed by the user.
pub fn changed(enabled: bool) {
    #[cfg(windows)]
    if enabled && !cfg!(debug_assertions) {
        forget_task_manager();
    }
    apply(enabled);
}

/// The login item in the app bundle, which starts it with `--tray`. It is listed under System Settings → General → Login
/// Items, where the user may switch it off; that wins.
#[cfg(target_os = "macos")]
fn mac(enabled: bool) {
    // From the downloads or the disk image it would be gone tomorrow.
    if crate::mac::is_installed() {
        login_item(enabled);
    }
}

/// Before the app is removed.
#[cfg(target_os = "macos")]
pub fn remove() {
    if crate::mac::is_installed() {
        login_item(false);
    }
}

#[cfg(target_os = "macos")]
fn login_item(enabled: bool) {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};
    // SAFETY: plain calls; the name is that of a file in the bundle.
    unsafe {
        let item = SMAppService::agentServiceWithPlistName(&objc2_foundation::NSString::from_str("com.noforgetti.desktop.login.plist"));
        let on = matches!(item.status(), SMAppServiceStatus::Enabled | SMAppServiceStatus::RequiresApproval);
        let done = match (enabled, on) {
            (true, false) => item.registerAndReturnError(),
            (false, true) => item.unregisterAndReturnError(),
            _ => return,
        };
        match done {
            Ok(()) => log::info!("starting at login is {}", if enabled { "on" } else { "off" }),
            Err(e) => log::warn!("autostart not changed: {}", e.localizedDescription()),
        }
    }
}

#[cfg(windows)]
fn windows(enabled: bool) {
    // A copy run from Downloads must not make Windows start Downloads\Noforgetti.exe at every sign-in: only
    // the installed copy registers itself (the installer does it for the copy it installs).
    if enabled && !crate::install::is_installed_copy() {
        return;
    }
    // Installed for everyone, the computer's own entry starts it.
    if crate::install::for_everyone() {
        return;
    }
    let keys = crate::install::keys(crate::install::Scope::User);
    register(keys.root, &keys.run, &std::env::current_exe().unwrap_or_default(), enabled);
}

/// Adds or removes the Run entry `Noforgetti` below `run_key` (a registry path under `root`), starting `exe --tray`. The installer calls it with the installed exe; tests with a private key.
#[cfg(windows)]
pub fn register(root: winreg::HKEY, run_key: &str, exe: &std::path::Path, enabled: bool) {
    use winreg::RegKey;
    use winreg::enums::KEY_SET_VALUE;
    let root = RegKey::predef(root);
    // A test branch does not exist yet; the real Run key always does.
    let run = root.open_subkey_with_flags(run_key, KEY_SET_VALUE).or_else(|_| root.create_subkey(run_key).map(|(k, _)| k));
    let Ok(run) = run else { return };
    let result = if enabled {
        run.set_value("Noforgetti", &format!("\"{}\" --tray", exe.display()))
    } else {
        match run.delete_value("Noforgetti") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    };
    if let Err(e) = result {
        log::warn!("autostart not changed: {e}");
    }
}
