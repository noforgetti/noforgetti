//! The program installs, updates and removes itself: for one user without admin rights (they download one exe and
//! double-click it), or for everyone on the computer. (Windows; the Mac has its own part in `install_mac.rs`.)
//!
//! `Noforgetti.exe --install [--silent] [--no-launch]` copies the exe to `%LOCALAPPDATA%\Programs\Noforgetti`,
//! adds the Start menu shortcut, the entry under "Installed apps", the `.nflicense` association and, if the
//! setting is on, starting at sign-in. It also is the update: the new exe is started with `--install --silent`
//! by the running app, which ends; the installer waits for it, replaces the exe and starts it again.
//!
//! `--all-users` installs into "Program Files" for everyone, as deployment tools do it; it needs admin rights. An
//! account without a person behind it (SYSTEM, which Intune and most RMM tools use) always installs like that: in its
//! own profile nobody would find the program. Nobody's call is interrupted by it: a program that runs is moved aside,
//! and each running Noforgetti changes to the new one when it has nothing to do (`changed`).
//!
//! Tests and scripts move everything with environment variables, so they never touch the real install:
//! `NOFORGETTI_INSTALL_DIR`, `NOFORGETTI_START_MENU_DIR`, `NOFORGETTI_TEST_COMPUTER` (a folder that stands for
//! "Program Files" and the common Start menu) and `NOFORGETTI_TEST_REGISTRY=<name>` (all registry entries then go
//! below `HKCU\Software\NoforgettiTest\<name>` instead of their real places).

#[cfg(windows)]
pub use imp::*;
#[cfg(target_os = "macos")]
#[path = "install_mac.rs"]
mod imp_mac;
#[cfg(target_os = "macos")]
pub use imp_mac::*;

/// What the IT did to the program while it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Change {
    No,
    Replaced,
    Removed,
}

#[cfg(windows)]
mod imp {
    use super::Change;
    use crate::instance;
    use anyhow::{Context, Result, bail};
    use noforgetti_core::i18n::{size, t};
    use noforgetti_core::paths;
    use noforgetti_core::update::Version;
    use std::os::windows::process::CommandExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::OnceLock;
    use std::time::{Duration, Instant, SystemTime};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile};
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    use windows::Win32::UI::Shell::{IShellLinkW, IsUserAnAdmin, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW, ShellLink};
    use windows::Win32::UI::WindowsAndMessaging::{IDNO, IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW, SW_SHOWNORMAL};
    use windows::core::{HSTRING, Interface, PCWSTR, w};
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::{HKEY, RegKey};

    const PROG_ID: &str = "Noforgetti.License";
    const EXTENSION: &str = ".nflicense";
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200; // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP

    /// Whose program it is: the user's own, or that of everyone who signs in on this computer.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Scope {
        User,
        Everyone,
    }

    fn test_computer() -> Option<PathBuf> {
        env_path("NOFORGETTI_TEST_COMPUTER")
    }

    fn install_dir(scope: Scope) -> PathBuf {
        match scope {
            Scope::User => env_path("NOFORGETTI_INSTALL_DIR").unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("Noforgetti")),
            Scope::Everyone => test_computer().or_else(|| env_path("ProgramW6432")).or_else(|| env_path("ProgramFiles")).unwrap_or_else(|| r"C:\Program Files".into()).join("Noforgetti"),
        }
    }

    fn installed_exe(scope: Scope) -> PathBuf {
        install_dir(scope).join("Noforgetti.exe")
    }

    /// Whether this is the program that is installed for everyone. The IT brings its updates.
    pub fn for_everyone() -> bool {
        same(&current(), &installed_exe(Scope::Everyone))
    }

    /// Windows' own accounts have their profiles in the Windows folder. Nobody signs in with them.
    fn nobodys_account() -> bool {
        let lower = |name: &str| std::env::var(name).unwrap_or_default().to_ascii_lowercase();
        let windows = lower("SystemRoot");
        !windows.is_empty() && lower("LOCALAPPDATA").starts_with(&format!("{windows}\\"))
    }

    /// The computer's part (Program Files, HKLM) is for administrators and the system.
    fn may_change_computer() -> bool {
        test_computer().is_some() || unsafe { IsUserAnAdmin() }.as_bool()
    }

    fn need_admin() -> Result<()> {
        if !may_change_computer() {
            bail!(t("This needs administrator rights, because it is for everyone on this computer.", "Das braucht Administratorrechte, weil es für alle an diesem Rechner gilt."));
        }
        Ok(())
    }

    /// An update that waited for a call to end (see `install`); the running app starts it when idle.
    fn staged_path() -> PathBuf {
        install_dir(Scope::User).join("Noforgetti.update.exe")
    }

    /// Which version it is. Without this note, or with one that is older than the running app, it is not installed.
    fn staged_version() -> PathBuf {
        install_dir(Scope::User).join("Noforgetti.update.version")
    }

    pub fn staged_update() -> Option<PathBuf> {
        let wanted = std::fs::read_to_string(staged_version()).ok().and_then(|v| Version::parse(&v)).is_some_and(|v| v >= Version::current());
        Some(staged_path()).filter(|p| wanted && p.is_file() && same(&current(), &installed_exe(Scope::User)))
    }

    /// Deletes a staged update once the new version is running (it cannot while it is still the installer). One that the
    /// app was closed on stays and is installed now.
    pub fn clean_staged() {
        if staged_update().is_none() && !same(&current(), &staged_path()) {
            let _ = std::fs::remove_file(staged_path());
            let _ = std::fs::remove_file(staged_version());
        }
    }

    fn start_menu_link(scope: Scope) -> PathBuf {
        let programs = |base: &str| PathBuf::from(std::env::var_os(base).unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs");
        match scope {
            Scope::User => env_path("NOFORGETTI_START_MENU_DIR").unwrap_or_else(|| programs("APPDATA")),
            Scope::Everyone => test_computer().map(|d| d.join("Start Menu")).unwrap_or_else(|| programs("ProgramData")),
        }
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
        same(&current(), &installed_exe(Scope::User)) || for_everyone()
    }

    /// The registry places the installer writes. The real ones, or a private branch for tests.
    pub struct Keys {
        /// HKCU for one user, HKLM for everyone.
        pub root: HKEY,
        pub uninstall: String,
        pub run: String,
        pub classes: String,
    }

    pub fn keys(scope: Scope) -> Keys {
        match std::env::var("NOFORGETTI_TEST_REGISTRY").ok().filter(|n| !n.is_empty()) {
            Some(name) => {
                let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
                let root = format!(r"Software\NoforgettiTest\{name}{}", if scope == Scope::Everyone { r"\Everyone" } else { "" });
                Keys { root: HKEY_CURRENT_USER, uninstall: format!(r"{root}\Uninstall\Noforgetti"), run: format!(r"{root}\Run"), classes: format!(r"{root}\Classes") }
            }
            None => Keys {
                root: if scope == Scope::Everyone { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER },
                uninstall: r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Noforgetti".into(),
                run: r"Software\Microsoft\Windows\CurrentVersion\Run".into(),
                classes: r"Software\Classes".into(),
            },
        }
    }

    /// Handles `--install`, `--uninstall`; the exit code, or None when this start is something else.
    pub fn handle_args(args: &[String]) -> Option<i32> {
        let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag));
        // Nobody would see a question or an answer in a window of the system account, and it would wait for ever.
        let silent = has("--silent") || nobodys_account();
        if !(has("--install") || has("--uninstall")) {
            return None;
        }
        if silent {
            // The exe is a window app; scripts and RMM still want its answer in their console.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS).ok() };
        }
        let scope = if has("--all-users") || nobodys_account() || for_everyone() { Scope::Everyone } else { Scope::User };
        // Clicked in "Installed apps": Windows asks for the rights, and the program starts again with them.
        if scope == Scope::Everyone && !silent && !may_change_computer() {
            let _ = elevate(&args[1..].join(" "));
            return Some(0);
        }
        let (result, kind) = if has("--install") {
            (install(scope, !has("--no-launch")).and_then(|done| {
                let done = if scope == Scope::Everyone && (has("--with-models") || beside().is_some()) { with_models(done) } else { done };
                if scope == Scope::Everyone && has("--offline") { fix_offline(done) } else { Ok(done) }
            }), "Installation")
        } else {
            // A double-click on "Uninstall" asks first; scripts say what they want with flags.
            let remove_data = if silent { has("--remove-data") } else { confirm_uninstall(scope).unwrap_or(false) };
            if !silent && !remove_data && UNINSTALL_DECLINED.load(std::sync::atomic::Ordering::Relaxed) {
                return Some(0);
            }
            (uninstall(scope, remove_data), "Removal")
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
        // Last of all: while the message stands there, this very program keeps its folder from being deleted.
        if ok && !has("--install") {
            remove_folder(scope);
        }
        Some(if ok { 0 } else { 1 })
    }

    /// Starts this program again after Windows has asked for administrator rights.
    fn elevate(args: &str) -> bool {
        let done = unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(current().as_os_str()), &HSTRING::from(args), PCWSTR::null(), SW_SHOWNORMAL) };
        done.0 as usize > 32
    }

    /// The models packed with this program for a computer without internet.
    fn beside() -> Option<PathBuf> {
        noforgetti_core::carry::beside(&current())
    }

    /// `--offline`: the rule that nobody on this computer goes online with Noforgetti, beside the rules there are.
    fn fix_offline(done: String) -> Result<String> {
        let file = paths::machine_dir().join("policy.json");
        noforgetti_core::policy::add(&file, "privacy.offline", true.into()).with_context(|| format!("write {}", file.display()))?;
        Ok(format!("{done} {}", t("Offline mode is fixed for everyone.", "Der Offline-Modus ist für alle festgelegt.")))
    }

    /// `--with-models`: loads the models into the computer's folder, once for all users, so that nobody waits for them at
    /// their first start. If that fails, the program is installed all the same and each user's loads its own.
    fn with_models(done: String) -> String {
        println!("{}", t("Loading the models …", "Lade die Modelle …"));
        match fetch_models() {
            Ok(()) => format!("{done} {}", t("The models are there too.", "Die Modelle sind auch da.")),
            Err(e) => {
                log::warn!("models not fetched: {e:#}");
                format!("{done} {}: {e:#}", t("The models could not be loaded, so each user's Noforgetti loads its own", "Die Modelle ließen sich nicht laden, das macht Noforgetti dann bei jedem Nutzer selbst"))
            }
        }
    }

    /// The speech model of the rules (or the best one for this computer), and the summary model if a rule chooses the built-in one.
    fn fetch_models() -> Result<()> {
        use noforgetti_core::{models, pipeline, policy, summary::local};
        let folder = paths::computer_models_dir();
        std::fs::create_dir_all(&folder).with_context(|| format!("create {}", folder.display()))?;
        // Models that any user could exchange are not used (`models::for_everyone`).
        if !policy::placed_by_admin(&folder) {
            bail!("{} {}", folder.display(), t("does not belong to an administrator.", "gehört keinem Administrator."));
        }
        // Safety: at the start of the program, which has no second thread yet.
        unsafe { std::env::set_var("NOFORGETTI_MODELS_DIR", &folder) };
        let go = std::sync::atomic::AtomicBool::new(false);
        if let Some(beside) = beside() {
            // A computer without internet gets what was packed, and nothing is looked for elsewhere.
            noforgetti_core::carry::look(&beside).bring(&folder, |_| {}, &go)?;
            return models::place_runtime(&install_dir(Scope::Everyone));
        }
        // Asked for by an administrator, also where a rule keeps the app itself offline.
        noforgetti_core::http::set_offline(false);
        let mut config = noforgetti_core::config::Config::load();
        if !policy::Policy::load().locked("transcription.model") {
            config.transcription.model = models::best_for_download(&config.general.language).0.id.into();
        }
        pipeline::ensure_models(&config, &go, &mut |_, _| {})?;
        if config.summary.provider == "local" {
            local::install(local::model(&config.summary.local_model), |_| {}, &go)?;
        }
        models::place_runtime(&install_dir(Scope::Everyone))
    }

    static UNINSTALL_DECLINED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Two questions for a double-click on "Uninstall": really, and what about settings, models and audio.
    /// Some(true) deletes them too; None (and `UNINSTALL_DECLINED`) means the user said no to the first.
    /// The program for everyone goes without the second: those are each user's own.
    fn confirm_uninstall(scope: Scope) -> Option<bool> {
        let first = message_box(
            t("Remove Noforgetti from this computer? Your notes stay where they are.", "Noforgetti von diesem Rechner entfernen? Deine Notizen bleiben, wo sie sind."),
            MB_YESNO | MB_ICONINFORMATION,
        );
        if first != IDYES {
            UNINSTALL_DECLINED.store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        if scope == Scope::Everyone {
            return Some(false);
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

    /// The version this user has installed, as Windows lists it.
    fn installed_version() -> Option<Version> {
        let keys = keys(Scope::User);
        Version::parse(&RegKey::predef(keys.root).open_subkey(keys.uninstall).ok()?.get_value::<String, _>("DisplayVersion").ok()?)
    }

    /// A downloaded exe started by a double-click offers to install itself first (once per start, only in
    /// release builds; `NOFORGETTI_OFFER_INSTALL=1` forces it for tests). True: this start is over.
    pub fn offer_install(args: &[String]) -> bool {
        let wanted = !cfg!(debug_assertions) || std::env::var_os("NOFORGETTI_OFFER_INSTALL").is_some();
        // Only a plain start: a double-click on a file, --tray at sign-in or a test flag never asks.
        if !wanted || is_installed_copy() || args.len() > 1 {
            return false;
        }
        // The IT has installed it: a second one beside it would only be in the way.
        if installed_exe(Scope::Everyone).is_file() {
            return start(&installed_exe(Scope::Everyone), &[]).is_ok();
        }
        let update = installed_exe(Scope::User).is_file();
        let question = if update && installed_version().is_some_and(|v| v > Version::current()) {
            t(
                "This file is an older version of Noforgetti than the one on this computer.\n\nYes: install the older version (your settings and notes stay).\nNo: just try it, without installing.",
                "Diese Datei ist eine ältere Version von Noforgetti als die auf diesem Rechner.\n\nJa: Die ältere Version installieren (Einstellungen und Notizen bleiben).\nNein: Nur ausprobieren, ohne zu installieren.",
            )
        } else if update {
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
                match install(Scope::User, true) {
                    // Installed, it opens by itself; put aside until a recording is over, nothing would happen to see.
                    Ok(message) if staged_version().is_file() => {
                        message_box(&message, MB_OK | MB_ICONINFORMATION);
                    }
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
    fn install(scope: Scope, launch: bool) -> Result<String> {
        let exe = current();
        let (dir, target) = (install_dir(scope), installed_exe(scope));
        if scope == Scope::Everyone {
            need_admin()?;
        } else if installed_exe(Scope::Everyone).is_file() {
            bail!(t("Noforgetti is already installed for everyone on this computer.", "Noforgetti ist auf diesem Rechner schon für alle installiert."));
        }
        std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        if scope == Scope::Everyone {
            put_in_place(&exe, &target, scope)?;
            log::info!("Installed Noforgetti {} for everyone to {}", env!("CARGO_PKG_VERSION"), dir.display());
            // Not started from here: it would run with this account's rights. It starts when somebody signs in.
            return Ok(t("Noforgetti {v} is installed for everyone on this computer.", "Noforgetti {v} ist auf diesem Rechner für alle installiert.").replace("{v}", env!("CARGO_PKG_VERSION")));
        }

        // The installed program no longer stands beside them.
        if let Some(folder) = beside() {
            noforgetti_core::carry::remember(&folder);
        }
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
        put_in_place(&exe, &target, scope).inspect_err(|e| {
            log::warn!("the installation failed: {e:#}");
            if launch && target.is_file() {
                let _ = start(&target, &[]);
            }
        })?;
        log::info!("Installed Noforgetti {} to {}", env!("CARGO_PKG_VERSION"), dir.display());
        if launch {
            start(&target, &[])?;
        }
        Ok(t("Noforgetti {v} is installed.", "Noforgetti {v} ist installiert.").replace("{v}", env!("CARGO_PKG_VERSION")))
    }

    fn put_in_place(exe: &Path, target: &Path, scope: Scope) -> Result<()> {
        if !same(exe, target) {
            copy_with_retry(exe, target, scope)?;
        }
        let keys = keys(scope);
        shortcut(&start_menu_link(scope), target)?;
        register_uninstaller(target, scope, &keys)?;
        register_association(target, &keys)?;
        // The setting decides; the app also keeps the entry in line when it is changed. For everyone the entry is always
        // there, and who has switched the setting off is not kept waiting: the program ends at once (`main`).
        let autostart = scope == Scope::Everyone || noforgetti_core::config::Config::load().general.autostart;
        crate::autostart::register(keys.root, &keys.run, target, autostart);
        notify_shell();
        Ok(())
    }

    /// Takes back what `put_in_place` told Windows.
    fn unregister(scope: Scope) {
        let keys = keys(scope);
        crate::autostart::register(keys.root, &keys.run, &installed_exe(scope), false);
        let _ = std::fs::remove_file(start_menu_link(scope));
        let root = RegKey::predef(keys.root);
        let _ = root.delete_subkey_all(&keys.uninstall);
        unregister_association(&root, &keys);
    }

    /// Removes the program that everyone uses. Whoever has it open keeps it until they are done (`changed`).
    /// The models on the computer go too, each user's settings and notes stay.
    fn uninstall_for_everyone() -> Result<String> {
        need_admin()?;
        unregister(Scope::Everyone);
        let (dir, exe) = (install_dir(Scope::Everyone), installed_exe(Scope::Everyone));
        if exe.is_file() {
            std::fs::rename(&exe, aside(&exe)).with_context(|| format!("move {}", exe.display()))?;
        }
        for folder in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("llama-")) {
            let _ = std::fs::remove_dir_all(folder.path());
        }
        let _ = std::fs::remove_dir_all(paths::computer_models_dir());
        sweep(&dir);
        notify_shell();
        log::info!("Noforgetti uninstalled for everyone.");
        Ok(t(
            "Noforgetti has been removed for everyone on this computer. Notes and settings are still there.",
            "Noforgetti wurde auf diesem Rechner für alle entfernt. Notizen und Einstellungen sind weiterhin da.",
        )
        .into())
    }

    /// A name beside the program for one that still runs.
    fn aside(exe: &Path) -> PathBuf {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        exe.with_extension(format!("{now}.old"))
    }

    /// Deletes what was moved aside; what still runs goes when the computer starts the next time.
    fn sweep(dir: &Path) {
        for old in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "old")) {
            if std::fs::remove_file(&old).is_err() {
                let _ = unsafe { MoveFileExW(&HSTRING::from(old.as_os_str()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
            }
        }
    }

    /// The user's own Noforgetti gives way to the one for everyone: it passes the start on and ends.
    pub fn hand_over(args: &[String]) -> bool {
        let shared = installed_exe(Scope::Everyone);
        same(&current(), &installed_exe(Scope::User)) && shared.is_file() && start(&shared, &args[1..]).is_ok()
    }

    /// And then it is removed. Settings and notes are the same for both.
    pub fn retire_own_copy() {
        if !for_everyone() || !installed_exe(Scope::User).is_file() {
            return;
        }
        std::thread::spawn(|| {
            unregister(Scope::User);
            // It may still be on its way out.
            for _ in 0..20 {
                if std::fs::remove_dir_all(install_dir(Scope::User)).is_ok() {
                    return log::info!("removed this user's own copy; the one for everyone is used");
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }

    /// What happened to the program for everyone since the first call. For a user's own copy: whether there is one now.
    pub fn changed() -> Change {
        static AT_START: OnceLock<(Option<SystemTime>, bool)> = OnceLock::new();
        let shared = installed_exe(Scope::Everyone);
        if !for_everyone() {
            return if same(&current(), &installed_exe(Scope::User)) && shared.is_file() { Change::Replaced } else { Change::No };
        }
        let keys = keys(Scope::Everyone);
        let now = (std::fs::metadata(shared).and_then(|m| m.modified()).ok(), RegKey::predef(keys.root).open_subkey(&keys.uninstall).is_ok());
        let at_start = *AT_START.get_or_init(|| now);
        match now {
            // One that somebody just copied there was never registered.
            (_, false) if at_start.1 => Change::Removed,
            (Some(written), _) if at_start.0 != Some(written) => Change::Replaced,
            _ => Change::No,
        }
    }

    /// Starts the new program, which asks this one to end (`take_over`), and opens its window if this one's is open.
    pub fn restart(window: bool) {
        let args = ["--take-over", "--tray"].map(String::from);
        if let Err(e) = start(&installed_exe(Scope::Everyone), &args[..if window { 1 } else { 2 }]) {
            log::warn!("the new version did not start: {e:#}");
        }
    }

    /// Whether the one before has ended. One that is busy again stays, and tries this once more later.
    pub fn take_over() -> bool {
        stop_running(Duration::from_secs(60))
    }

    /// Removes everything the installer created. Notes are never touched.
    fn uninstall(scope: Scope, remove_data: bool) -> Result<String> {
        if scope == Scope::Everyone {
            return uninstall_for_everyone();
        }
        if !stop_running(Duration::from_secs(180)) {
            bail!(t(
                "Noforgetti is still recording. Try again when it is done.",
                "Noforgetti nimmt noch auf. Versuche es erneut, wenn die Aufnahme fertig ist."
            ));
        }
        unregister(scope);
        let _ = std::fs::remove_file(staged_path());
        let _ = std::fs::remove_file(staged_version());
        // The notification identity (notify.rs): its key with the icon, and the icon file. A test install
        // (NOFORGETTI_TEST_REGISTRY) leaves the real ones alone.
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(format!(r"{}\AppUserModelId\{}", keys(scope).classes, crate::notify::APP_ID));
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
            noforgetti_core::update::clean_downloads(std::time::Duration::ZERO);
        }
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

    /// A running exe cannot delete itself: cmd removes the folder a moment later, once this process is gone.
    fn remove_folder(scope: Scope) {
        let dir = install_dir(scope);
        let remove = match scope {
            Scope::User => format!("rmdir /s /q \"{}\"", dir.display()),
            // This program lies there under its new name. Only an empty folder goes: a new version may be installed already.
            Scope::Everyone => format!("del /q \"{0}\\*.old\" & rmdir \"{0}\"", dir.display()),
        };
        let _ = Command::new(paths::system32("cmd.exe"))
            // raw_arg: the usual argument quoting would escape the quotes and cmd would not understand them.
            .raw_arg(format!("/c ping 127.0.0.1 -n 3 >nul & {remove}"))
            .current_dir(std::env::temp_dir()) // a folder somebody works in cannot go
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn();
    }

    /// Hands over to a downloaded update: it installs itself (the app ends, the installer waits for it) and
    /// starts the new version.
    pub fn spawn_installer(file: &Path) -> Result<()> {
        // No stdio: a caller that reads our output (a script) must not wait for the long-lived app to end.
        let mut installer = Command::new(file);
        installer.args(["--install", "--silent"]).args(for_everyone().then_some("--all-users"));
        installer.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED).spawn().with_context(|| format!("start {}", file.display()))?;
        Ok(())
    }

    fn start(exe: &Path, args: &[String]) -> Result<()> {
        Command::new(exe).args(args).current_dir(exe.parent().unwrap_or(Path::new(""))).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED).spawn().with_context(|| format!("start {}", exe.display()))?;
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
    /// The one for everyone is not waited for: somebody may be in a call with it, so it is moved aside. So is the user's own
    /// after some seconds: the app has ended by then, and what still runs is an assistant that reads notes through it
    /// (`--mcp`) and may do so for days.
    fn copy_with_retry(from: &Path, to: &Path, scope: Scope) -> Result<()> {
        let swap = |fresh: &Path, waited: bool| match std::fs::rename(fresh, to) {
            Err(_) if (scope == Scope::Everyone || waited) && to.is_file() => {
                let old = aside(to);
                std::fs::rename(to, &old)?;
                std::fs::rename(fresh, to).inspect_err(|_| {
                    let _ = std::fs::rename(&old, to);
                })
            }
            other => other,
        };
        let fresh = to.with_extension("new");
        let (mut last, mut copied) = (None, false);
        for tries in 0..60 {
            let step = if copied { Ok(()) } else { std::fs::copy(from, &fresh).map(|_| ()) };
            copied = step.is_ok();
            match step.and_then(|_| swap(&fresh, tries >= 10)) {
                Ok(_) => {
                    sweep(&install_dir(scope));
                    return Ok(());
                }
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

    fn register_uninstaller(exe: &Path, scope: Scope, keys: &Keys) -> Result<()> {
        let (key, _) = RegKey::predef(keys.root).create_subkey(&keys.uninstall)?;
        let exe_text = exe.display().to_string();
        key.set_value("DisplayName", &"Noforgetti")?;
        key.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"))?;
        // The project, not a company: Noforgetti is published by a private person.
        key.set_value("Publisher", &"Noforgetti")?;
        key.set_value("DisplayIcon", &exe_text)?;
        key.set_value("InstallLocation", &install_dir(scope).display().to_string())?;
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
    fn register_association(exe: &Path, keys: &Keys) -> Result<()> {
        let (classes, _) = RegKey::predef(keys.root).create_subkey(&keys.classes)?;
        classes.create_subkey(EXTENSION)?.0.set_value("", &PROG_ID)?;
        let (prog, _) = classes.create_subkey(PROG_ID)?;
        prog.set_value("", &t("Noforgetti licence", "Noforgetti-Lizenz"))?;
        let exe_text = exe.display().to_string();
        prog.create_subkey("DefaultIcon")?.0.set_value("", &format!("\"{exe_text}\",0"))?;
        prog.create_subkey(r"shell\open\command")?.0.set_value("", &format!("\"{exe_text}\" \"%1\""))?;
        Ok(())
    }

    fn unregister_association(root: &RegKey, keys: &Keys) {
        let Ok(classes) = root.open_subkey_with_flags(&keys.classes, winreg::enums::KEY_ALL_ACCESS) else { return };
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
