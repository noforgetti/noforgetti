//! Shortcuts that work everywhere, also with the window closed: start/stop recording and
//! discard a recording. The combinations come from the settings ("Ctrl+Alt+R") and can be changed while the
//! app runs (`change`, used by "Ändern" under Aufnahme).

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui_kit::*;
use noforgetti_core::i18n::t;
use std::sync::{Arc, Mutex};

/// The two shortcuts of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Record,
    Discard,
}

/// What listens to the keys. The ids are shared with the task that reacts to presses, so a changed shortcut
/// takes effect without restarting it.
struct Hotkeys {
    manager: GlobalHotKeyManager,
    keys: [Option<HotKey>; 2],
    ids: Arc<Mutex<[Option<u32>; 2]>>,
}
impl Global for Hotkeys {}

impl Which {
    fn slot(self) -> usize {
        match self {
            Which::Record => 0,
            Which::Discard => 1,
        }
    }
}

/// A combination as it reads on this system and in this language: "Strg+Alt+R", "Ctrl+Alt+R", on the Mac "⌃⌥R".
pub fn shown(combo: &str) -> String {
    let mac = cfg!(target_os = "macos");
    let names = combo.split('+').map(|k| match k.trim() {
        "Ctrl" if mac => "⌃",
        "Alt" if mac => "⌥",
        "Shift" if mac => "⇧",
        "Cmd" if mac => "⌘",
        "Enter" if mac => "↩",
        "Backspace" if mac => "⌫",
        "Delete" if mac => "⌦",
        "Up" if mac => "↑",
        "Down" if mac => "↓",
        "Left" if mac => "←",
        "Right" if mac => "→",
        "Ctrl" if noforgetti_core::i18n::german() => "Strg",
        k => k,
    });
    names.collect::<Vec<_>>().join(if mac { "" } else { "+" })
}

/// "Ctrl+Alt+R" -> the crate's notation "control+alt+KeyR".
pub fn parse(combo: &str) -> Option<HotKey> {
    let parts: Vec<String> = combo
        .split('+')
        .map(|p| p.trim())
        .map(|p| match p.to_ascii_lowercase().as_str() {
            "ctrl" | "strg" | "control" => "control".to_string(),
            "alt" | "option" => "alt".to_string(),
            "shift" | "umschalt" => "shift".to_string(),
            "cmd" | "super" | "win" => "super".to_string(),
            k if k.len() == 1 && k.chars().all(|c| c.is_ascii_alphabetic()) => format!("Key{}", k.to_ascii_uppercase()),
            k if k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()) => format!("Digit{k}"),
            _ => p.to_string(),
        })
        .collect();
    parts.join("+").parse().ok()
}

pub fn setup(record: &str, discard: &str, cx: &mut App) {
    let manager = match GlobalHotKeyManager::new() {
        Ok(m) => m,
        Err(e) => return log::warn!("global shortcuts unavailable: {e}"),
    };
    let mut keys = [parse(record), parse(discard)];
    for ((key, what), which) in keys.iter_mut().zip([record, discard]).zip([Which::Record, Which::Discard]) {
        match key {
            // Another app may already own the combination: the app works without it, and the shortcut's row in the
            // settings says so instead of showing it as if it worked.
            Some(k) => {
                if let Err(e) = manager.register(*k) {
                    *key = None;
                    log::warn!("shortcut {what} not registered: {e}");
                    let text = t("Another program already uses this combination. Try a different one.", "Diese Kombination nutzt schon ein anderes Programm. Versuch eine andere.");
                    // One line in the settings: the recording shortcut, which matters most, keeps it.
                    crate::app::model(cx).update(cx, |m, _| {
                        m.shell.capture_error.get_or_insert((which, text.into()));
                    });
                }
            }
            None => log::warn!("shortcut {what} not understood"),
        }
    }
    let ids = Arc::new(Mutex::new(keys.map(|k| k.map(|k| k.id()))));
    let (tx, rx) = async_channel::unbounded();
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed {
            let _ = tx.send_blocking(e.id);
        }
    }));
    let listen = ids.clone();
    cx.spawn(async move |cx| {
        while let Ok(id) = rx.recv().await {
            let [rec_id, dis_id] = *listen.lock().unwrap();
            cx.update(|cx| {
                // The settings wait for a combination, and this is one the app has: the system keeps it from the window.
                let which = if Some(id) == rec_id { Some(Which::Record) } else if Some(id) == dis_id { Some(Which::Discard) } else { None };
                if which.is_some_and(|which| crate::shell::captured(which, cx)) {
                    return;
                }
                if Some(id) == rec_id {
                    crate::recording::toggle(cx);
                } else if Some(id) == dis_id {
                    // Discarding asks first, in a dialog in the main window, which comes forward for it.
                    crate::recording::request_discard(cx);
                }
            });
        }
    })
    .detach();
    cx.set_global(Hotkeys { manager, keys, ids });
}

/// Whether the shortcut is this app's: another program may hold the combination.
pub fn works(which: Which, cx: &App) -> bool {
    cx.try_global::<Hotkeys>().is_some_and(|h| h.keys[which.slot()].is_some())
}

/// Gives `which` a new combination: checked, then registered in place of the old one. On an error the old
/// combination is still active; the text says why in words the user can act on.
pub fn change(which: Which, combo: &str, other: &str, cx: &mut App) -> Result<(), String> {
    let new = validate(combo, other)?;
    if !cx.has_global::<Hotkeys>() {
        return Err(t("Global shortcuts are not available on this computer.", "Globale Tastenkürzel sind auf diesem Rechner nicht verfügbar.").into());
    }
    let hk = cx.global_mut::<Hotkeys>();
    let old = hk.keys[which.slot()];
    if old.is_some_and(|o| o.id() == new.id()) {
        return Ok(());
    }
    if let Some(o) = old {
        let _ = hk.manager.unregister(o);
    }
    if let Err(e) = hk.manager.register(new) {
        // Windows says "already registered" when another program owns it.
        if let Some(o) = old {
            let _ = hk.manager.register(o);
        }
        log::warn!("shortcut {combo} refused: {e}");
        return Err(t("Another program already uses this combination. Try a different one.", "Diese Kombination nutzt schon ein anderes Programm. Versuch eine andere.").into());
    }
    hk.keys[which.slot()] = Some(new);
    hk.ids.lock().unwrap()[which.slot()] = Some(new.id());
    Ok(())
}

pub fn taken_by_other() -> &'static str {
    t("The other shortcut already uses this combination.", "Das andere Kürzel nutzt diese Kombination schon.")
}

/// A combination is allowed when it can be understood, has a modifier (a bare letter would be taken from every
/// text field on the computer) and is not the other shortcut.
pub fn validate(combo: &str, other: &str) -> Result<HotKey, String> {
    let has_modifier = combo.split('+').any(|p| matches!(p.trim().to_ascii_lowercase().as_str(), "ctrl" | "alt" | "cmd" | "win" | "super"));
    if !has_modifier {
        return Err(if cfg!(target_os = "macos") {
            t("Use ⌃, ⌥ or ⌘ together with a key.", "Nimm ⌃, ⌥ oder ⌘ zusammen mit einer Taste.")
        } else {
            t("Use Ctrl or Alt together with a key.", "Nimm Strg oder Alt zusammen mit einer Taste.")
        }
        .into());
    }
    let key = parse(combo).ok_or_else(|| t("This combination is not possible.", "Diese Kombination geht nicht.").to_string())?;
    if parse(other).is_some_and(|o| o.id() == key.id()) {
        return Err(taken_by_other().into());
    }
    Ok(key)
}

/// The shortcut pressed as the settings write it ("Ctrl+Alt+R"), or `None` for a key that cannot be part of one.
pub fn combo_from(ks: &Keystroke) -> Option<String> {
    let m = &ks.modifiers;
    let key = match ks.key.as_str() {
        k if k.chars().count() == 1 && k.chars().all(|c| c.is_ascii_alphanumeric()) => k.to_ascii_uppercase(),
        k if k.len() >= 2 && k.starts_with('f') && k[1..].parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)) => k.to_ascii_uppercase(),
        "space" => "Space".into(),
        "enter" => "Enter".into(),
        "tab" => "Tab".into(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "PageUp".into(),
        "pagedown" => "PageDown".into(),
        "insert" => "Insert".into(),
        "delete" => "Delete".into(),
        "backspace" => "Backspace".into(),
        _ => return None,
    };
    let mut parts = Vec::new();
    if m.control {
        parts.push("Ctrl".to_string());
    }
    if m.alt {
        parts.push("Alt".to_string());
    }
    if m.shift {
        parts.push("Shift".to_string());
    }
    if m.platform {
        parts.push(if cfg!(target_os = "macos") { "Cmd" } else { "Win" }.to_string());
    }
    parts.push(key);
    Some(parts.join("+"))
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that brings in GPUI Kit's own `test` attribute in place of the standard one.
    use super::{combo_from, parse, validate};
    use gpui_kit::Keystroke;

    #[test]
    fn combinations_parse() {
        assert!(parse("Ctrl+Alt+R").is_some());
        assert!(parse("Strg + Alt + X").is_some());
        assert!(parse("Ctrl+Alt+").is_none());
    }

    #[test]
    fn combinations_read_as_on_the_keyboard() {
        assert_eq!(super::shown("Ctrl+Alt+R").chars().filter(|c| c.is_ascii_uppercase()).next_back(), Some('R'));
        #[cfg(target_os = "macos")]
        assert_eq!(super::shown("Ctrl+Alt+Shift+Cmd+Up"), "⌃⌥⇧⌘↑");
    }

    #[test]
    fn a_new_combination_needs_a_modifier_and_must_not_clash() {
        assert!(validate("Ctrl+Alt+K", "Ctrl+Alt+X").is_ok());
        assert!(validate("K", "Ctrl+Alt+X").is_err());
        assert!(validate("Shift+K", "Ctrl+Alt+X").is_err());
        assert!(validate("Ctrl+Alt+X", "Ctrl+Alt+X").is_err());
        assert!(validate("Ctrl+F5", "Ctrl+Alt+X").is_ok());
    }

    #[test]
    fn a_keystroke_becomes_the_settings_notation() {
        let ks = |s: &'static str| Keystroke::parse(s).unwrap();
        assert_eq!(combo_from(&ks("ctrl-alt-r")).as_deref(), Some("Ctrl+Alt+R"));
        assert_eq!(combo_from(&ks("ctrl-shift-f5")).as_deref(), Some("Ctrl+Shift+F5"));
        assert_eq!(combo_from(&ks("alt-space")).as_deref(), Some("Alt+Space"));
        assert_eq!(combo_from(&ks("ctrl-escape")), None);
        // What it writes, it reads back.
        assert!(parse(&combo_from(&ks("ctrl-alt-pageup")).unwrap()).is_some());
    }
}
