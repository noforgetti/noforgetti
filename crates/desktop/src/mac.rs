//! What only the Mac has: the bundle the app lies in, the menu bar at the top of the screen, the Dock, files opened in the
//! Finder.

use crate::shell::{OpenSettings, ToggleRecord, TranscribeFile};
use gpui_kit::component::input;
use gpui_kit::*;
use noforgetti_core::i18n::t;
use std::path::{Path, PathBuf};

actions!(noforgetti_menu, [About, Hide, HideOthers, ShowAll, Quit, CloseWindow, Minimize, Zoom, Help]);

/// "…/Noforgetti.app", or `None` for a program started on its own (a development build).
pub fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from)
}

/// Where the user opened `app`, when macOS runs it from a copy: it does that with an app that was only just downloaded,
/// and what lies beside the app is not beside the copy.
pub fn where_opened(app: &Path) -> Option<PathBuf> {
    if !app.to_string_lossy().contains("/AppTranslocation/") {
        return None;
    }
    let said = std::process::Command::new("/usr/bin/security").arg("translocate-original-path").arg(app).output().ok()?;
    original_path(&String::from_utf8_lossy(&said.stdout)).filter(|path| path.is_dir())
}

/// The path in what `security translocate-original-path` says: the first line that is one.
fn original_path(said: &str) -> Option<PathBuf> {
    said.lines().map(str::trim).find(|line| line.starts_with('/')).map(|line| PathBuf::from(line.trim_end_matches('/')))
}

/// Whether the app lies where programs belong: in /Applications or the user's own folder of that name.
pub fn is_installed() -> bool {
    let own = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Applications"));
    bundle().is_some_and(|app| app.starts_with("/Applications") || own.is_some_and(|own| app.starts_with(own)))
}

/// The Dock shows the app while its window is open, and with it the menu at the top of the screen. Without a window it
/// lives in the menu bar alone.
pub fn show_in_dock(show: bool, cx: &mut App) {
    crate::install::WINDOW.store(show, std::sync::atomic::Ordering::Relaxed);
    cx.set_activation_policy(if show && !crate::unseen() { ActivationPolicy::Regular } else { ActivationPolicy::Accessory });
}

/// The menus at the top of the screen. Called again when the language changes.
pub fn set_menus(cx: &mut App) {
    let item = |en, de, action: Box<dyn Action>| MenuItem::Action { name: t(en, de).into(), action, os_action: None, checked: false, disabled: false };
    let edit = |en, de, action: Box<dyn Action>, os| MenuItem::Action { name: t(en, de).into(), action, os_action: Some(os), checked: false, disabled: false };
    let line = MenuItem::separator;
    cx.set_menus(vec![
        Menu::new("Noforgetti").items([
            item("About Noforgetti", "Über Noforgetti", Box::new(About)),
            line(),
            item("Settings…", "Einstellungen…", Box::new(OpenSettings)),
            line(),
            item("Hide Noforgetti", "Noforgetti ausblenden", Box::new(Hide)),
            item("Hide Others", "Andere ausblenden", Box::new(HideOthers)),
            item("Show All", "Alle einblenden", Box::new(ShowAll)),
            line(),
            item("Quit Noforgetti", "Noforgetti beenden", Box::new(Quit)),
        ]),
        Menu::new(t("File", "Ablage")).items([
            item("Start or Stop Recording", "Aufnahme starten oder beenden", Box::new(ToggleRecord)),
            item("Transcribe a File…", "Datei transkribieren…", Box::new(TranscribeFile)),
            line(),
            item("Close Window", "Fenster schließen", Box::new(CloseWindow)),
        ]),
        Menu::new(t("Edit", "Bearbeiten")).items([
            edit("Undo", "Widerrufen", Box::new(input::Undo), OsAction::Undo),
            edit("Redo", "Wiederholen", Box::new(input::Redo), OsAction::Redo),
            line(),
            edit("Cut", "Ausschneiden", Box::new(input::Cut), OsAction::Cut),
            edit("Copy", "Kopieren", Box::new(input::Copy), OsAction::Copy),
            edit("Paste", "Einsetzen", Box::new(input::Paste), OsAction::Paste),
            edit("Select All", "Alles auswählen", Box::new(input::SelectAll), OsAction::SelectAll),
        ]),
        Menu::new(t("Window", "Fenster")).items([
            item("Minimize", "Im Dock ablegen", Box::new(Minimize)),
            item("Zoom", "Zoomen", Box::new(Zoom)),
        ]),
        Menu::new(t("Help", "Hilfe")).items([item("Noforgetti Help", "Noforgetti-Hilfe", Box::new(Help))]),
    ]);
}

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-?", Help, None),
    ]);
    cx.on_action(|_: &Quit, cx| crate::recording::request_quit(cx));
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &About, cx| {
        crate::app::model(cx).update(cx, |m, cx| m.open_settings(crate::app::Section::About, cx));
        crate::open_main(cx);
    });
    cx.on_action(|_: &Help, cx| cx.open_url(t("https://noforgetti.com/help/", "https://noforgetti.com/de/hilfe/")));
    fn main(cx: &mut App, act: impl FnOnce(&mut Window, &mut App) + 'static) {
        if let Some(window) = crate::main_window(cx) {
            cx.defer(move |cx| drop(window.update(cx, |_, window, cx| act(window, cx))));
        }
    }
    cx.on_action(|_: &CloseWindow, cx| main(cx, crate::close_main));
    cx.on_action(|_: &Minimize, cx| main(cx, |window, _| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| main(cx, |window, _| window.zoom_window()));
    set_menus(cx);
}

/// The files behind the addresses the Finder hands over ("file:///Volumes/Daten/Lizenz%202.nflicense").
pub fn files(urls: &[String]) -> Vec<PathBuf> {
    urls.iter().filter_map(|url| {
        let path = url.strip_prefix("file://")?;
        let path = path.strip_prefix("localhost").unwrap_or(path);
        let (mut bytes, mut rest) = (Vec::new(), path.as_bytes());
        while let Some((&byte, after)) = rest.split_first() {
            let hex = after.get(..2).filter(|_| byte == b'%').and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
            bytes.push(hex.unwrap_or(byte));
            rest = if hex.is_some() { &after[2..] } else { after };
        }
        Some(PathBuf::from(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(bytes)))
    }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_app_run_from_a_copy_is_found_where_it_was_opened() {
        let said = "Original Path: (note if this is what you passed in then that path is not translocated)\n\t/Volumes/Stick/Noforgetti offline/Noforgetti.app/\n";
        assert_eq!(super::original_path(said), Some("/Volumes/Stick/Noforgetti offline/Noforgetti.app".into()));
        assert_eq!(super::original_path("security: error\n"), None);
        assert_eq!(super::where_opened("/Applications/Noforgetti.app".as_ref()), None);
    }

    #[test]
    fn addresses_from_the_finder_become_files() {
        let files = super::files(&["file:///Volumes/Daten/Meine%20Lizenz%20f%C3%BCr%20100%25.nflicense".into(), "https://noforgetti.com".into()]);
        assert_eq!(files, [std::path::PathBuf::from("/Volumes/Daten/Meine Lizenz für 100%.nflicense")]);
    }
}
