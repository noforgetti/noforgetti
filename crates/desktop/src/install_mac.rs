//! The app on a Mac puts itself into the Applications folder, updates itself and removes itself again.
//!
//! An update is a zip with the whole `Noforgetti.app`. The running app has proven it genuine (`core::update`); here it is
//! unpacked beside the installed one, its signature has to fulfil the same requirement as that of the running app, and
//! then the two change places. macOS keeps the permissions, because the signature stays the same.
//!
//! Development builds take `NOFORGETTI_INSTALL_DIR` for the Applications folder, so tests never touch the real one.

use super::Change;
use crate::{instance, mac};
use anyhow::{Context, Result, bail, ensure};
use noforgetti_core::i18n::t;
use noforgetti_core::paths;
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

const APP: &str = "Noforgetti.app";

/// Set while the window is open, so that the app comes back the way it was.
pub static WINDOW: AtomicBool = AtomicBool::new(false);

fn applications() -> PathBuf {
    let test = std::env::var_os("NOFORGETTI_INSTALL_DIR").filter(|d| cfg!(debug_assertions) && !d.is_empty());
    test.map_or_else(|| PathBuf::from("/Applications"), PathBuf::from)
}

fn run(program: &str, args: &[&OsStr]) -> Result<String> {
    let out = Command::new(program).args(args).stdin(Stdio::null()).output().with_context(|| program.to_string())?;
    let said = [out.stdout, out.stderr].concat();
    let said = String::from_utf8_lossy(&said).trim().to_string();
    ensure!(out.status.success(), "{program}: {said}");
    Ok(said)
}

/// What the signature of a genuine copy fulfils: this app's id and whoever signed it.
fn requirement(app: &Path) -> Result<String> {
    let said = run("/usr/bin/codesign", &["-d".as_ref(), "-r-".as_ref(), app.as_os_str()])?;
    let line = said.lines().find_map(|l| l.split_once("designated => ")).context("no signature")?;
    Ok(line.1.trim().to_string())
}

/// Ends the Noforgetti that runs, if one does. False when it stays: it records, or writes a note.
fn stop_running(patience: Duration) -> bool {
    if !instance::ask_to_quit() {
        return true;
    }
    let began = Instant::now();
    while began.elapsed() < patience {
        std::thread::sleep(Duration::from_millis(200));
        if !instance::is_running() {
            return true;
        }
    }
    false
}

/// Opens the installed app as soon as this process has ended, and clears away what the change left behind.
fn open_when_gone(app: &Path, window: bool, leftovers: Option<&Path>) -> Result<()> {
    const WAIT: &str = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done
[ -z "$2" ] || rm -rf "$2"
shift 2
exec /usr/bin/open "$@""#;
    let mut command = Command::new("/bin/sh");
    command.args(["-c", WAIT, "sh", &std::process::id().to_string()]).arg(leftovers.unwrap_or(Path::new("")));
    // `open` gives the app a fresh environment: that of a test goes along.
    for (name, value) in std::env::vars().filter(|(name, _)| name.starts_with("NOFORGETTI_")) {
        command.arg("--env").arg(format!("{name}={value}"));
    }
    command.arg("-n").arg(app);
    if !window {
        command.args(["-g", "--args", "--tray"]);
    }
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // In a group of its own it outlives this one.
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn().context("open")?;
    Ok(())
}

fn not_possible() -> &'static str {
    t(
        "Noforgetti can only update itself in the Applications folder of an administrator. Get the new version from noforgetti.com.",
        "Noforgetti kann sich nur im Programme-Ordner eines Administrators selbst aktualisieren. Lade die neue Version von noforgetti.com.",
    )
}

fn staged_path() -> PathBuf {
    paths::data_dir().join("update-waiting.zip")
}

/// Puts the update in `zip` in the place of the installed app and has it started when this process ends. From the command
/// line another Noforgetti may be running; one that is busy keeps the update and installs it when it is done.
pub fn spawn_installer(zip: &Path) -> Result<()> {
    let app = mac::bundle().filter(|app| installed(app)).with_context(|| not_possible())?;
    if from_command_line() && !stop_running(Duration::from_secs(10)) {
        std::fs::rename(zip, staged_path()).or_else(|_| std::fs::copy(zip, staged_path()).map(|_| ()))?;
        log::info!("The update waits until Noforgetti has nothing to do.");
        return Ok(());
    }
    let window = WINDOW.load(Ordering::Relaxed);
    let leftovers = replace(&app, zip)?;
    open_when_gone(&app, window, Some(&leftovers))
}

/// `--update` runs in a process of its own beside the app.
fn from_command_line() -> bool {
    std::env::args().any(|a| a == "--update")
}

/// The app in `zip` in the place of `app`. Returns the folder with the old one.
fn replace(app: &Path, zip: &Path) -> Result<PathBuf> {
    let around = app.parent().context("no folder")?;
    // Beside it, so that changing places is one step on the same disk.
    let work = around.join(format!(".Noforgetti-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    if std::fs::create_dir(&work).is_err() {
        bail!(not_possible());
    }
    let done = (|| {
        run("/usr/bin/ditto", &["-x".as_ref(), "-k".as_ref(), zip.as_os_str(), work.as_os_str()])?;
        let new = work.join(APP);
        ensure!(new.join("Contents/MacOS/noforgetti").is_file(), "the update holds no app");
        let same = requirement(app)?;
        run("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), format!("-R={same}").as_ref(), new.as_os_str()]).context(t(
            "The downloaded update could not be verified as genuine and was discarded.",
            "Das geladene Update ließ sich nicht als echt bestätigen und wurde verworfen.",
        ))?;
        let old = work.join("old.app");
        std::fs::rename(app, &old)?;
        std::fs::rename(&new, app).inspect_err(|_| drop(std::fs::rename(&old, app)))?;
        Ok(())
    })();
    if let Err(e) = done {
        let _ = std::fs::remove_dir_all(&work);
        return Err(e);
    }
    log::info!("The new version is in place.");
    Ok(work)
}

/// Whether the app lies where it may replace itself.
fn installed(app: &Path) -> bool {
    mac::is_installed() || app.starts_with(applications())
}

/// An update that arrived while a call was recorded.
pub fn staged_update() -> Option<PathBuf> {
    Some(staged_path()).filter(|f| f.is_file())
}

/// This start is the new version already, or the old one that will be offered it again.
pub fn clean_staged() {
    let _ = std::fs::remove_file(staged_path());
}

pub fn for_everyone() -> bool {
    false
}

pub fn hand_over(_args: &[String]) -> bool {
    false
}

pub fn take_over() -> bool {
    true
}

pub fn retire_own_copy() {}

/// Whether another version lies in this one's place: a new one was dragged there, or a management tool brought it.
pub fn changed() -> Change {
    static STARTED_FROM: OnceLock<Option<(PathBuf, u64, Option<SystemTime>)>> = OnceLock::new();
    let look = |exe: &Path| std::fs::metadata(exe).ok().map(|m| (m.ino(), m.modified().ok()));
    let was = STARTED_FROM.get_or_init(|| {
        let exe = mac::bundle()?.join("Contents/MacOS/noforgetti");
        let (inode, time) = look(&exe)?;
        Some((exe, inode, time))
    });
    match was {
        Some((exe, inode, time)) if look(exe).is_some_and(|now| now != (*inode, *time)) => Change::Replaced,
        _ => Change::No,
    }
}

/// Goes on as the version that lies there now.
pub fn restart(window: bool) {
    let Some(app) = mac::bundle() else { return };
    match open_when_gone(&app, window, None) {
        Ok(()) => drop(instance::ask_to_quit()),
        Err(e) => log::warn!("the new version did not start: {e:#}"),
    }
}

/// `--uninstall [--remove-data] [--silent]`: the login item and the app go, the notes stay.
pub fn handle_args(args: &[String]) -> Option<i32> {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if !has("--uninstall") {
        return None;
    }
    Some(match uninstall(has("--remove-data")) {
        Ok(()) => {
            println!("{}", t("Noforgetti was removed. Your notes are still there.", "Noforgetti wurde entfernt. Deine Notizen sind noch da."));
            0
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    })
}

fn uninstall(remove_data: bool) -> Result<()> {
    if !stop_running(Duration::from_secs(60)) {
        bail!(t(
            "Noforgetti is still recording. Try again when it is done.",
            "Noforgetti nimmt noch auf. Versuche es erneut, wenn die Aufnahme fertig ist."
        ));
    }
    crate::autostart::remove();
    if remove_data {
        noforgetti_core::summary::secrets::forget_key();
        let data = paths::data_dir();
        // The notes of a test lie in its data folder.
        let notes = noforgetti_core::config::Config::load().notes_dir();
        for item in std::fs::read_dir(&data).into_iter().flatten().flatten().filter(|item| !notes.starts_with(item.path())) {
            let _ = std::fs::remove_dir_all(item.path()).or_else(|_| std::fs::remove_file(item.path()));
        }
        let _ = std::fs::remove_dir(&data);
    }
    if let Some(app) = mac::bundle().filter(|app| installed(app)) {
        // A test's copy does not go to the user's Trash.
        if app.starts_with("/Applications") || mac::is_installed() {
            noforgetti_core::note::to_bin(&app)?;
        } else {
            std::fs::remove_dir_all(&app)?;
        }
    }
    Ok(())
}

/// Opened from the disk image or the downloads folder, the app offers to move to where programs belong. Only there can it
/// start at login and update itself. True: this start is over.
pub fn offer_install(args: &[String]) -> bool {
    let Some(app) = mac::bundle() else { return false };
    let place = app.to_string_lossy();
    // macOS runs an app that was only just downloaded from a copy that nothing can be written to.
    let passing = place.contains("/AppTranslocation/") || place.starts_with("/Volumes/") || place.contains("/Downloads/");
    let wanted = !cfg!(debug_assertions) || std::env::var_os("NOFORGETTI_OFFER_INSTALL").is_some();
    if !wanted || !passing || installed(&app) || args.len() > 1 {
        return false;
    }
    let target = applications().join(APP);
    let answer = ask(
        &if target.exists() {
            t("Replace the Noforgetti in the Applications folder?", "Noforgetti im Ordner „Programme“ ersetzen?")
        } else {
            t("Move Noforgetti to the Applications folder?", "Noforgetti in den Ordner „Programme“ legen?")
        },
        t(
            "From there it can start by itself and keep itself up to date. Your settings and notes stay.",
            "Von dort kann es von selbst starten und sich aktuell halten. Einstellungen und Notizen bleiben.",
        ),
        &[t("Move", "In „Programme“ legen"), t("Just try it", "Nur ausprobieren")],
    );
    if answer != 0 {
        return false;
    }
    match move_to(&app, &target) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("not moved to the Applications folder: {e:#}");
            ask(
                t("Noforgetti could not be moved", "Noforgetti ließ sich nicht verschieben"),
                t("Please drag it into the Applications folder in the Finder.", "Zieh es bitte im Finder in den Ordner „Programme“."),
                &["OK"],
            );
            false
        }
    }
}

fn move_to(app: &Path, target: &Path) -> Result<()> {
    if !stop_running(Duration::from_secs(20)) {
        bail!("the installed one is busy");
    }
    let work = target.with_file_name(format!(".Noforgetti-{}", std::process::id()));
    let done = (|| {
        run("/usr/bin/ditto", &[app.as_os_str(), work.join(APP).as_os_str()])?;
        // The user has just opened it and wants it there: macOS need not ask about the same app again.
        let _ = run("/usr/bin/xattr", &["-dr".as_ref(), "com.apple.quarantine".as_ref(), work.join(APP).as_os_str()]);
        if target.exists() {
            std::fs::rename(target, work.join("old.app"))?;
        }
        std::fs::rename(work.join(APP), target).inspect_err(|_| drop(std::fs::rename(work.join("old.app"), target)))?;
        open_when_gone(target, true, Some(&work))
    })();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&work);
    }
    done
}

/// A question before there is a window of our own. Returns the number of the button.
fn ask(question: &str, more: &str, buttons: &[&str]) -> isize {
    use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::NSString;
    let Some(main) = objc2::MainThreadMarker::new() else { return -1 };
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str(question));
    alert.setInformativeText(&NSString::from_str(more));
    for button in buttons {
        alert.addButtonWithTitle(&NSString::from_str(button));
    }
    alert.runModal() - NSAlertFirstButtonReturn
}
