//! "Start when signing in": the per-user Run key on Windows; the Mac uses a login item
//! from its bundle (macOS side). Development builds never register themselves.

pub fn apply(enabled: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    #[cfg(windows)]
    windows(enabled);
    #[cfg(not(windows))]
    let _ = enabled;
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
