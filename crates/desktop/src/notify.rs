//! System notifications: quiet, with no buttons, and a click does the one obvious
//! thing: "Notiz fertig" opens that note, everything else only brings the window forward and leaves the open
//! view alone. The switch "Benachrichtigungen" under General turns them all off; the card, the pill and
//! everything inside the window stay.

use crate::app::{self, Route, Section};
use gpui_kit::*;
use noforgetti_core::i18n::{duration, t};
use std::path::{Path, PathBuf};

/// What a click on a notification does, carried in its tag.
enum Click {
    Note(PathBuf),
    History,
    Live,
    Settings(Section),
    Nothing,
}

impl Click {
    fn parse(tag: &str) -> Click {
        match tag.strip_prefix("nf:") {
            Some("history") => Click::History,
            Some("live") => Click::Live,
            Some(rest) if rest.starts_with("settings:") => {
                Section::ALL.into_iter().find(|s| rest.ends_with(s.id())).map_or(Click::Nothing, Click::Settings)
            }
            Some(rest) => rest.strip_prefix("note:").map_or(Click::Nothing, |p| Click::Note(PathBuf::from(p))),
            None => Click::Nothing,
        }
    }
}

/// The app's identity for Windows notifications; the Start menu shortcut carries it too (install.rs). Changed on
/// 2026-12-19 from "com.noforgetti.app": Windows had cached that one without an icon.
pub const APP_ID: &str = "com.noforgetti.desktop";

pub fn init(cx: &mut App) {
    // Windows needs the app's identity before the first notification; it names the sender in the message.
    cx.set_app_identity(APP_ID, "Noforgetti");
    register_icon();
    // One handler for the whole app (gpui keeps a single one): every notification posted here carries its
    // click in the tag.
    cx.on_system_notification_response(|response, cx| {
        cx.dismiss_system_notification(&response.tag).detach();
        match Click::parse(&response.tag) {
            Click::Note(path) => {
                app::model(cx).update(cx, |m, cx| m.open_note(path, Route::History, cx));
            }
            Click::History => app::model(cx).update(cx, |m, cx| m.go(Route::History, cx)),
            Click::Live => {
                if crate::recording::read(cx, |c| c.active.is_some()) {
                    app::model(cx).update(cx, |m, cx| m.go(Route::Live, cx));
                }
            }
            Click::Settings(section) => app::model(cx).update(cx, |m, cx| m.open_settings(section, cx)),
            Click::Nothing => {}
        }
        crate::open_main(cx);
    });
}

/// Windows shows a notification's sender with the icon registered for its identity; gpui registers only the name.
/// Without a Start menu shortcut (a test copy, an unusual install) that would be a blank square: put the app's icon
/// next to the settings and name it in the same registry key.
#[cfg(windows)]
fn register_icon() {
    // One place for every copy of the app (the registry key is shared too), not the data folder of a test copy.
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Noforgetti")) else { return };
    let file = dir.join("notification-icon.png");
    let png: &[u8] = include_bytes!("../assets/notification.png");
    if std::fs::read(&file).ok().as_deref() != Some(png) {
        let _ = std::fs::create_dir_all(&dir);
        if let Err(e) = std::fs::write(&file, png) {
            log::warn!("notification icon not written: {e}");
            return;
        }
    }
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(format!(r"Software\Classes\AppUserModelId\{APP_ID}"));
    if let Err(e) = key.and_then(|(key, _)| key.set_value("IconUri", &file.display().to_string())) {
        log::warn!("notification icon not registered: {e}");
    }
}

#[cfg(not(windows))]
fn register_icon() {}

/// Posts a message unless the user switched system notifications off. `tag` says what a click does and
/// replaces an earlier message with the same tag.
pub fn system(cx: &mut App, tag: &str, title: &str, body: &str) {
    if !app::model(cx).read(cx).config.general.notifications {
        return;
    }
    post(cx, tag, title, body);
}

fn post(cx: &mut App, tag: &str, title: &str, body: &str) {
    cx.show_system_notification(SystemNotification { tag: tag.to_string().into(), title: title.to_string().into(), body: body.to_string().into(), actions: Vec::new() });
}

/// "Notiz fertig · 1:1 mit Mia · 24 min": a click opens the note.
pub fn note_ready(cx: &mut App, path: &Path, title: &str, seconds: f64) {
    system(cx, &format!("nf:note:{}", path.display()), t("Note ready", "Notiz fertig"), &format!("{title} · {}", duration(seconds)));
}

/// "Zusammenfassung fertig": the automatic summary is in the note; a click opens it.
pub fn summary_ready(cx: &mut App, path: &Path, title: &str) {
    system(cx, &format!("nf:note:{}", path.display()), t("Summary ready", "Zusammenfassung fertig"), title);
}

/// After a crash: "Aufnahme wiederhergestellt. … wird jetzt transkribiert."
pub fn recovered(cx: &mut App, titles: &[String]) {
    let body = match titles {
        [one] => format!("{one} {}", t("is being transcribed now.", "wird jetzt transkribiert.")),
        many => format!("{} {}", noforgetti_core::i18n::count(many.len() as u64, "recording", "recordings", "Aufnahme", "Aufnahmen"), t("are being transcribed now.", "werden jetzt transkribiert.")),
    };
    system(cx, "nf:history", t("Recording rescued", "Aufnahme wiederhergestellt"), &body);
}

/// A call began, but the first start was left halfway, so nothing is recorded; a click goes on with it.
pub fn not_set_up(cx: &mut App) {
    system(cx, "nf:setup", t("This call is not recorded.", "Dieses Gespräch wird nicht aufgenommen."), t("Finish setting up Noforgetti first. Click here to go on.", "Schließ zuerst die Einrichtung von Noforgetti ab. Klick hier, um weiterzumachen."));
}

/// The first time the window is closed: the app keeps running, and where to find it. Said once.
pub fn first_close(cx: &mut App) {
    let model = app::model(cx);
    if model.read(cx).config.general.told_about_tray || !model.read(cx).config.general.notifications {
        return;
    }
    model.update(cx, |m, cx| m.set(cx, |c| c.general.told_about_tray = true));
    let where_ = if cfg!(target_os = "macos") {
        t("You find it in the menu bar. Quit it from the menu at the icon.", "Du findest es in der Menüleiste. Beenden geht über das Menü am Symbol.")
    } else {
        t("You find it next to the clock, often behind the small arrow. Quit it from the menu at the icon.", "Du findest es neben der Uhr, oft hinter dem kleinen Pfeil. Beenden geht über das Menü am Symbol.")
    };
    post(cx, "nf:first-close", t("Noforgetti keeps running.", "Noforgetti läuft weiter."), where_);
}
