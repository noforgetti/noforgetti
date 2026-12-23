//! The program installs, updates and removes itself, per user and without admin rights: the user downloads
//! one exe and double-clicks it. (Windows; the Mac installs as an app bundle and has its own part.)
//!
//! `Noforgetti.exe --install [--silent] [--no-launch]` copies the exe to `%LOCALAPPDATA%\Programs\Noforgetti`,
//! adds the Start menu shortcut, the entry under "Installed apps", the `.nflicense` association and, if the
//! setting is on, starting at sign-in. It also is the update: the new exe is started with `--install --silent`
//! by the running app, which ends; the installer waits for it, replaces the exe and starts it again.
//!
//! Tests and scripts move everything with environment variables, so they never touch the real install:
//! `NOFORGETTI_INSTALL_DIR`, `NOFORGETTI_START_MENU_DIR` and `NOFORGETTI_TEST_REGISTRY=<name>` (all registry
//! entries then go below `HKCU\Software\NoforgettiTest\<name>` instead of their real places).

#[cfg(windows)]
pub use imp::*;
#[cfg(not(windows))]
pub use stub::*;

#[cfg(not(windows))]
mod stub {
    use std::path::{Path, PathBuf};
    pub fn handle_args(_args: &[String]) -> Option<i32> {
        None
    }
    pub fn offer_install(_args: &[String]) -> bool {
        false
    }
    pub fn spawn_installer(_file: &Path) -> anyhow::Result<()> {
        anyhow::bail!(noforgetti_core::i18n::t(
            "Updates cannot be installed on this system yet. Get the new version from noforgetti.com.",
            "Updates lassen sich auf diesem System noch nicht installieren. Lade die neue Version von noforgetti.com."
        ))
    }
    pub fn staged_update() -> Option<PathBuf> {
        None
    }
    pub fn clean_staged() {}
    pub fn is_installed_copy() -> bool {
        false
    }
}

#[cfg(windows)]
mod imp {
    use crate::instance;
    use anyhow::{Context, Result, bail};
    use noforgetti_core::i18n::{size, t};
    use noforgetti_core::paths;
    use noforgetti_core::update::Version;
    use std::os::windows::process::CommandExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile};
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    use windows::Win32::UI::Shell::{IShellLinkW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellLink};
    use windows::Win32::UI::WindowsAndMessaging::{IDNO, IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW};
    use windows::core::{HSTRING, Interface};
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const PROG_ID: &str = "Noforgetti.License";
    const EXTENSION: &str = ".nflicense";
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200; // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP

    pub fn install_dir() -> PathBuf {
        env_path("NOFORGETTI_INSTALL_DIR").unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("Noforgetti"))
    }

    pub fn installed_exe() -> PathBuf {
        install_dir().join("Noforgetti.exe")
    }

    /// An update that waited for a call to end (see `install`); the running app starts it when idle.
    fn staged_path() -> PathBuf {
        install_dir().join("Noforgetti.update.exe")
    }

    /// Which version it is. Without this note, or with one that is older than the running app, it is not installed.
    fn staged_version() -> PathBuf {
        install_dir().join("Noforgetti.update.version")
    }

    pub fn staged_update() -> Option<PathBuf> {
        let wanted = std::fs::read_to_string(staged_version()).ok().and_then(|v| Version::parse(&v)).is_some_and(|v| v >= Version::current());
        Some(staged_path()).filter(|p| wanted && p.is_file() && is_installed_copy())
    }

    /// Deletes a staged update once the new version is running (it cannot while it is still the installer). One that the
    /// app was closed on stays and is installed now.
    pub fn clean_staged() {
        if staged_update().is_none() && !same(&current(), &staged_path()) {
            let _ = std::fs::remove_file(staged_path());
            let _ = std::fs::remove_file(staged_version());
        }
    }

    fn start_menu_link() -> PathBuf {
        env_path("NOFORGETTI_START_MENU_DIR")
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs"))
            .join("Noforgetti.lnk")
    }

    fn env_path(name: &str) -> Option<PathBuf> {
        std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
    }

    fn current() -> PathBuf {
        std::env::current_exe().unwrap_or_default()
    }

    fn same(a: &Path, b: &Path) -> bool {
        a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
    }

    pub fn is_installed_copy() -> bool {
        same(&current(), &installed_exe())
    }

    /// The registry places the installer writes. The real ones, or a private branch for tests.
    pub struct Keys {
        pub uninstall: String,
        pub run: String,
        pub classes: String,
    }

    pub fn keys() -> Keys {
        match std::env::var("NOFORGETTI_TEST_REGISTRY").ok().filter(|n| !n.is_empty()) {
            Some(name) => {
                let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
                let root = format!(r"Software\NoforgettiTest\{name}");
                Keys { uninstall: format!(r"{root}\Uninstall\Noforgetti"), run: format!(r"{root}\Run"), classes: format!(r"{root}\Classes") }
            }
            None => Keys {
                uninstall: r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Noforgetti".into(),
                run: r"Software\Microsoft\Windows\CurrentVersion\Run".into(),
                classes: r"Software\Classes".into(),
            },
        }
    }

    /// Handles `--install`, `--uninstall`; the exit code, or None when this start is something else.
    pub fn handle_args(args: &[String]) -> Option<i32> {
        let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag));
        let silent = has("--silent");
        if !(has("--install") || has("--uninstall")) {
            return None;
        }
        if silent {
            // The exe is a window app; scripts and RMM still want its answer in their console.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS).ok() };
        }
        let (result, kind) = if has("--install") {
            (install(!has("--no-launch")), "Installation")
        } else {
            // A double-click on "Uninstall" asks first; scripts say what they want with flags.
            let remove_data = if silent { has("--remove-data") } else { confirm_uninstall().unwrap_or(false) };
            if !silent && !remove_data && UNINSTALL_DECLINED.load(std::sync::atomic::Ordering::Relaxed) {
                return Some(0);
            }
            (uninstall(remove_data), "Removal")
        };
        let ok = result.is_ok();
        let message = match result {
            Ok(message) => message,
            Err(e) => {
                log::warn!("{kind} failed: {e:#}");
                format!("{}: {e:#}", t("It did not work", "Das hat nicht geklappt"))
            }
        };
        if silent {
            println!("{message}");
        } else {
            message_box(&message, if ok { MB_OK | MB_ICONINFORMATION } else { MB_OK | MB_ICONWARNING });
        }
        Some(if ok { 0 } else { 1 })
    }

    static UNINSTALL_DECLINED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Two questions for a double-click on "Uninstall": really, and what about settings, models and audio.
    /// Some(true) deletes them too; None (and `UNINSTALL_DECLINED`) means the user said no to the first.
    fn confirm_uninstall() -> Option<bool> {
        let first = message_box(
            t("Remove Noforgetti from this computer? Your notes stay where they are.", "Noforgetti von diesem Rechner entfernen? Deine Notizen bleiben, wo sie sind."),
            MB_YESNO | MB_ICONINFORMATION,
        );
        if first != IDYES {
            UNINSTALL_DECLINED.store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        let data = size(dir_size(&paths::data_dir()));
        let question = t(
            "Also delete the settings, downloaded models and kept call audio ({size})? Calls not yet transcribed go too. Your notes stay. Choose No to keep everything for a later reinstall.",
            "Auch Einstellungen, geladene Modelle und aufbewahrtes Gesprächs-Audio löschen ({size})? Noch nicht transkribierte Gespräche gehen mit. Deine Notizen bleiben. Mit „Nein“ bleibt alles für eine spätere Neuinstallation.",
        );
        Some(message_box(&question.replace("{size}", &data), MB_YESNO | MB_ICONINFORMATION) == IDYES)
    }

    fn dir_size(dir: &Path) -> u64 {
        std::fs::read_dir(dir).map_or(0, |items| {
            items.flatten().map(|i| match i.metadata() {
                Ok(m) if m.is_dir() => dir_size(&i.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            }).sum()
        })
    }

    fn message_box(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
        unsafe { MessageBoxW(Some(HWND::default()), &HSTRING::from(text), &HSTRING::from("Noforgetti"), style) }
    }

    /// A downloaded exe started by a double-click offers to install itself first (once per start, only in
    /// release builds; `NOFORGETTI_OFFER_INSTALL=1` forces it for tests). True: this start is over.
    pub fn offer_install(args: &[String]) -> bool {
        let wanted = !cfg!(debug_assertions) || std::env::var_os("NOFORGETTI_OFFER_INSTALL").is_some();
        // Only a plain start: a double-click on a file, --tray at sign-in or a test flag never asks.
        if !wanted || is_installed_copy() || args.len() > 1 {
            return false;
        }
        let update = installed_exe().is_file();
        let question = if update {
            t(
                "Update Noforgetti on this computer?\n\nYes: install this version (your settings and notes stay).\nNo: just try it, without installing.",
                "Noforgetti auf diesem Rechner aktualisieren?\n\nJa: Diese Version installieren (Einstellungen und Notizen bleiben).\nNein: Nur ausprobieren, ohne zu installieren.",
            )
        } else {
            t(
                "Install Noforgetti on this computer?\n\nIt goes into your user folder, no admin rights needed.\nYes: install and start.\nNo: just try it, without installing.",
                "Noforgetti auf diesem Rechner installieren?\n\nEs kommt in deinen Benutzerordner, Administratorrechte sind nicht nötig.\nJa: Installieren und starten.\nNein: Nur ausprobieren, ohne zu installieren.",
            )
        };
        match message_box(question, MB_YESNOCANCEL | MB_ICONINFORMATION) {
            r if r == IDYES => {
                match install(true) {
                    Ok(_) => {}
                    Err(e) => {
                        log::warn!("Installation failed: {e:#}");
                        message_box(&format!("{}: {e:#}", t("Installation failed", "Installation fehlgeschlagen")), MB_OK | MB_ICONWARNING);
                    }
                }
                true
            }
            r if r == IDNO => false,
            _ => true,
        }
    }

    /// Copies this exe into place, registers it with Windows and starts it. Returns the message to show.
    pub fn install(launch: bool) -> Result<String> {
        let exe = current();
        let target = installed_exe();
        std::fs::create_dir_all(install_dir()).with_context(|| format!("create {}", install_dir().display()))?;

        if !stop_running(Duration::from_secs(60)) {
            // A call is being recorded. Interrupting it would split the recording: leave the update next to it,
            // the running app installs it as soon as it is idle.
            if !same(&exe, &staged_path()) {
                std::fs::copy(&exe, staged_path()).context("stage the update")?;
                std::fs::write(staged_version(), env!("CARGO_PKG_VERSION")).context("stage the update")?;
            }
            log::info!("Noforgetti is busy; staged the update as {}", staged_path().display());
            return Ok(t(
                "Noforgetti is busy with a recording. The update installs itself as soon as it is done.",
                "Noforgetti nimmt gerade auf. Das Update installiert sich, sobald die Aufnahme fertig ist.",
            )
            .into());
        }
        // From here on nothing runs. If it goes wrong, the version that was there must run again, or no call is recorded
        // until somebody notices; and a staged one is not tried over and over.
        let _ = std::fs::remove_file(staged_version());
        put_in_place(&exe, &target).inspect_err(|e| {
            log::warn!("the installation failed: {e:#}");
            if launch && target.is_file() {
                let _ = start(&target);
            }
        })?;
        log::info!("Installed Noforgetti {} to {}", env!("CARGO_PKG_VERSION"), install_dir().display());
        if launch {
            start(&target)?;
        }
        Ok(t("Noforgetti {v} is installed.", "Noforgetti {v} ist installiert.").replace("{v}", env!("CARGO_PKG_VERSION")))
    }

    fn put_in_place(exe: &Path, target: &Path) -> Result<()> {
        if !same(exe, target) {
            copy_with_retry(exe, target)?;
        }
        shortcut(&start_menu_link(), target)?;
        register_uninstaller(target)?;
        register_association(target)?;
        // The setting decides; the app also keeps the entry in line when it is changed.
        let autostart = noforgetti_core::config::Config::load().general.autostart;
        crate::autostart::register(&keys().run, target, autostart);
        notify_shell();
        Ok(())
    }

    /// Removes everything the installer created. Notes are never touched.
    pub fn uninstall(remove_data: bool) -> Result<String> {
        if !stop_running(Duration::from_secs(180)) {
            bail!(t(
                "Noforgetti is still recording. Try again when it is done.",
                "Noforgetti nimmt noch auf. Versuche es erneut, wenn die Aufnahme fertig ist."
            ));
        }
        let keys = keys();
        crate::autostart::register(&keys.run, &installed_exe(), false);
        let _ = std::fs::remove_file(start_menu_link());
        let _ = std::fs::remove_file(staged_path());
        let _ = std::fs::remove_file(staged_version());
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(&keys.uninstall);
        unregister_association(&hkcu, &keys);
        // The notification identity (notify.rs): its key with the icon, and the icon file. A test install
        // (NOFORGETTI_TEST_REGISTRY) leaves the real ones alone.
        let _ = hkcu.delete_subkey_all(format!(r"{}\AppUserModelId\{}", keys.classes, crate::notify::APP_ID));
        if std::env::var_os("NOFORGETTI_TEST_REGISTRY").is_none() {
            if let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Noforgetti")) {
                let _ = std::fs::remove_file(dir.join("notification-icon.png"));
                let _ = std::fs::remove_dir(dir); // only if nothing else is in it
            }
        }
        notify_shell();
        let mut revoked = true;
        if remove_data {
            // Deleting the sign-in file would leave the grant standing at OpenAI, so it is revoked first. Kept data
            // keeps the sign-in too, for a later reinstall.
            let chatgpt = noforgetti_core::summary::chatgpt::Account::new();
            if chatgpt.signed_in_as().is_some() {
                revoked = chatgpt.sign_out();
            }
            if let Err(e) = std::fs::remove_dir_all(paths::data_dir()) {
                log::warn!("Could not delete {}: {e}", paths::data_dir().display());
            }
        } else {
            noforgetti_core::update::clean_downloads(None);
        }
        // A running exe cannot delete itself: cmd removes the folder once this process is gone.
        let _ = Command::new(paths::system32("cmd.exe"))
            // raw_arg: the usual argument quoting would escape the quotes and cmd would not understand them.
            .raw_arg(format!("/c ping 127.0.0.1 -n 3 >nul & rmdir /s /q \"{}\"", install_dir().display()))
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn();
        log::info!("Noforgetti uninstalled.");
        let mut message = t("Noforgetti has been removed. Your notes are still where they were.", "Noforgetti wurde entfernt. Deine Notizen sind weiterhin da, wo sie waren.").to_string();
        if !revoked {
            message.push(' ');
            message.push_str(t(
                "OpenAI could not confirm the ChatGPT sign-out; to be sure, disconnect Noforgetti in your ChatGPT settings.",
                "OpenAI hat die Abmeldung von ChatGPT nicht bestätigt; trenne Noforgetti zur Sicherheit in deinen ChatGPT-Einstellungen.",
            ));
        }
        Ok(message)
    }

    /// Hands over to a downloaded update: it installs itself (the app ends, the installer waits for it) and
    /// starts the new version.
    pub fn spawn_installer(file: &Path) -> Result<()> {
        // No stdio: a caller that reads our output (a script) must not wait for the long-lived app to end.
        Command::new(file).args(["--install", "--silent"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED).spawn().with_context(|| format!("start {}", file.display()))?;
        Ok(())
    }

    fn start(exe: &Path) -> Result<()> {
        Command::new(exe).current_dir(install_dir()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED).spawn().with_context(|| format!("start {}", exe.display()))?;
        Ok(())
    }

    /// Asks the running app to end and waits for it. False when it does not within `timeout` (it is recording).
    fn stop_running(timeout: Duration) -> bool {
        if !instance::is_running() {
            return true;
        }
        instance::ask_to_quit();
        let end = Instant::now() + timeout;
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(300));
            if !instance::is_running() {
                return true;
            }
        }
        false
    }

    /// The socket closes a moment before the process is gone and Windows unlocks its exe, and virus scanners
    /// briefly lock a fresh one: retry for half a minute.
    /// The new program is written beside the old one and takes its place in one step, so that a power cut or a full
    /// disk in the middle never leaves half a program.
    fn copy_with_retry(from: &Path, to: &Path) -> Result<()> {
        let fresh = to.with_extension("new");
        let (mut last, mut copied) = (None, false);
        for _ in 0..60 {
            let step = if copied { Ok(()) } else { std::fs::copy(from, &fresh).map(|_| ()) };
            copied = step.is_ok();
            match step.and_then(|_| std::fs::rename(&fresh, to)) {
                Ok(_) => return Ok(()),
                Err(e) => last = Some(e),
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let _ = std::fs::remove_file(&fresh);
        Err(last.map(anyhow::Error::from).unwrap_or_else(|| anyhow::anyhow!("copy failed"))).with_context(|| format!("copy to {}", to.display()))
    }

    fn shortcut(link: &Path, target: &Path) -> Result<()> {
        if let Some(dir) = link.parent() {
            std::fs::create_dir_all(dir)?;
        }
        unsafe {
            // The apartment may already be set up by the UI thread; either way COM is usable afterwards.
            let initialised = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let result = (|| -> windows::core::Result<()> {
                let link_object: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link_object.SetPath(&HSTRING::from(target.as_os_str()))?;
                link_object.SetWorkingDirectory(&HSTRING::from(target.parent().unwrap_or(Path::new("")).as_os_str()))?;
                link_object.SetDescription(&HSTRING::from(t("Records calls and writes notes", "Nimmt Gespräche auf und schreibt Notizen")))?;
                link_object.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
                // The app's identity on the shortcut: Windows takes the name and icon of a notification from the
                // shortcut that carries the identity the notification is sent with (notify.rs, `APP_ID`).
                set_app_id(&link_object.cast()?, crate::notify::APP_ID)?;
                link_object.cast::<IPersistFile>()?.Save(&HSTRING::from(link.as_os_str()), true)
            })();
            if initialised {
                CoUninitialize();
            }
            result.with_context(|| format!("create {}", link.display()))
        }
    }

    /// Writes System.AppUserModel.ID (a VT_LPWSTR, as the shell expects) into the shortcut's property store.
    unsafe fn set_app_id(store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore, id: &str) -> windows::core::Result<()> {
        use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
        use windows::Win32::System::Com::CoTaskMemAlloc;
        use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
        use windows::Win32::System::Variant::VT_LPWSTR;
        let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let mem = CoTaskMemAlloc(wide.len() * 2) as *mut u16;
            if mem.is_null() {
                return Err(windows::core::Error::from(windows::Win32::Foundation::E_OUTOFMEMORY));
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), mem, wide.len());
            let mut value = PROPVARIANT::default();
            (*value.Anonymous.Anonymous).vt = VT_LPWSTR;
            (*value.Anonymous.Anonymous).Anonymous.pwszVal = windows::core::PWSTR(mem);
            // The raw PROPVARIANT has no Drop: clear it by hand, which frees the string with CoTaskMemFree.
            let set = store.SetValue(&PKEY_AppUserModel_ID, &value);
            let _ = PropVariantClear(&mut value);
            set?;
            store.Commit()
        }
    }

    fn register_uninstaller(exe: &Path) -> Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(keys().uninstall)?;
        let exe_text = exe.display().to_string();
        key.set_value("DisplayName", &"Noforgetti")?;
        key.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"))?;
        // The project, not a company: Noforgetti is published by a private person.
        key.set_value("Publisher", &"Noforgetti")?;
        key.set_value("DisplayIcon", &exe_text)?;
        key.set_value("InstallLocation", &install_dir().display().to_string())?;
        key.set_value("URLInfoAbout", &"https://noforgetti.com/")?;
        key.set_value("HelpLink", &"https://github.com/noforgetti/noforgetti")?;
        key.set_value("UninstallString", &format!("\"{exe_text}\" --uninstall"))?;
        key.set_value("QuietUninstallString", &format!("\"{exe_text}\" --uninstall --silent"))?;
        key.set_value("NoModify", &1u32)?;
        key.set_value("NoRepair", &1u32)?;
        key.set_value("EstimatedSize", &((std::fs::metadata(exe).map_or(0, |m| m.len()) / 1024) as u32))?;
        Ok(())
    }

    /// A double-click on a `.nflicense` starts (or reaches) Noforgetti with the file as its argument.
    fn register_association(exe: &Path) -> Result<()> {
        let (classes, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(keys().classes)?;
        classes.create_subkey(EXTENSION)?.0.set_value("", &PROG_ID)?;
        let (prog, _) = classes.create_subkey(PROG_ID)?;
        prog.set_value("", &t("Noforgetti licence", "Noforgetti-Lizenz"))?;
        let exe_text = exe.display().to_string();
        prog.create_subkey("DefaultIcon")?.0.set_value("", &format!("\"{exe_text}\",0"))?;
        prog.create_subkey(r"shell\open\command")?.0.set_value("", &format!("\"{exe_text}\" \"%1\""))?;
        Ok(())
    }

    fn unregister_association(hkcu: &RegKey, keys: &Keys) {
        let Ok(classes) = hkcu.open_subkey_with_flags(&keys.classes, winreg::enums::KEY_ALL_ACCESS) else { return };
        // Only if it still is ours: another program may have taken the extension since.
        let ours = classes.open_subkey(EXTENSION).and_then(|k| k.get_value::<String, _>("")).is_ok_and(|v| v == PROG_ID);
        if ours {
            let _ = classes.delete_subkey_all(EXTENSION);
        }
        let _ = classes.delete_subkey_all(PROG_ID);
    }

    /// Explorer reads associations once; this tells it to look again. Skipped for test registries.
    fn notify_shell() {
        if std::env::var_os("NOFORGETTI_TEST_REGISTRY").is_none() {
            unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
        }
    }
}
