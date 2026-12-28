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
