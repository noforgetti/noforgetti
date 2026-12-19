//! The icon next to the clock and its menu (App-UX "Symbol und Menü"). Windows: left click brings the window
//! forward without changing the view, right click opens the menu. The icon shows five states (ready, recording,
//! paused, automatic paused, working, problem) and the menu changes with them. Texts match everywhere they are
//! mentioned: "das Menü am Symbol", "Automatik pausieren".

use crate::app::{self, Route, Section};
use crate::recording as rec;
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::i18n::{clock, german, t};
use tray_icon::menu::{IsMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// What the icon shows. Problem beats recording beats working beats a paused automatic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Ready,
    Recording,
    RecordingPaused,
    /// A recording is being turned into a note.
    Working,
    AutomaticPaused,
    Problem,
}

struct Tray {
    icon: TrayIcon,
    /// What the icon and menu were last built for; nothing is redone while it stays the same.
    built: Option<Built>,
    status: Option<MenuItem>,
    tooltip: String,
}
impl Global for Tray {}

#[derive(Clone, PartialEq)]
struct Built {
    look: Look,
    /// Recording at all, and paused or not: the menu offers different entries.
    running: Option<bool>,
    light: bool,
    german: bool,
    last_note: Option<String>,
    automatic_until: Option<u64>,
    hotkey: String,
    /// The version of an update that is downloaded and checked, ready to install.
    update: Option<String>,
}

enum Ev {
    Menu(MenuId),
    Open,
}

pub fn setup(cx: &mut App) -> anyhow::Result<()> {
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(Menu::new()))
        .with_menu_on_left_click(false)
        .with_tooltip(format!("Noforgetti – {}", t("Ready", "Bereit")))
        .with_icon(draw(Look::Ready, taskbar_is_light()))
        .build()?;
    cx.set_global(Tray { icon: tray, built: None, status: None, tooltip: String::new() });

    // tray-icon calls these on the UI thread inside the message loop; hand them to a GPUI task, no polling.
    let (tx, rx) = async_channel::unbounded();
    let tx2 = tx.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let _ = tx.send_blocking(Ev::Menu(e.id));
    })));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if matches!(
            e,
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
        ) {
            let _ = tx2.send_blocking(Ev::Open);
        }
    }));
    cx.spawn(async move |cx| {
        while let Ok(ev) = rx.recv().await {
            cx.update(|cx| match ev {
                Ev::Open => crate::open_main(cx),
                Ev::Menu(id) => act(id.as_ref(), cx),
            });
        }
    })
    .detach();
    // "Automatic paused until …" ends by itself, and the taskbar can change its colours: look again now and then.
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(std::time::Duration::from_secs(30)).await;
            cx.update(refresh);
        }
    })
    .detach();
    refresh(cx);
    Ok(())
}

/// What a menu entry does. Ids are the stable part; the texts change with the language and the state.
fn act(id: &str, cx: &mut App) {
    let model = app::model(cx);
    match id {
        "record" => rec::toggle(cx),
        "stop" => rec::stop(cx),
        "pause" => rec::pause_or_resume(cx),
        "discard" => rec::request_discard(cx),
        "open" => crate::open_main(cx),
        "last" => {
            if let Some(path) = model.read(cx).entries.first().map(|e| e.path.clone()) {
                model.update(cx, |m, cx| m.open_note(path, Route::History, cx));
                crate::open_main(cx);
            }
        }
        "file" => {
            let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
            cx.spawn(async move |cx| {
                if let Ok(Ok(Some(files))) = picked.await {
                    cx.update(|cx| {
                        app::model(cx).update(cx, |m, cx| m.transcribe_files(files, cx));
                        crate::open_main(cx);
                    });
                }
            })
            .detach();
        }
        "auto-hour" => pause_automatic(cx, Some(rec::unix_now() + 3600)),
        "auto-tomorrow" => pause_automatic(cx, Some(rec::unix_now() + seconds_until_midnight())),
        "auto-off" => pause_automatic(cx, Some(u64::MAX)),
        "auto-on" => pause_automatic(cx, None),
        "chat" => {
            let notice = model.read(cx).config.consent_notice();
            cx.write_to_clipboard(ClipboardItem::new_string(notice));
        }
        "settings" => {
            model.update(cx, |m, cx| m.open_settings(Section::Recording, cx));
            crate::open_main(cx);
        }
        "update" => model.update(cx, |m, cx| m.restart_and_install(cx)),
        "feedback" => crate::ui::feedback::open(cx),
        "quit" => rec::request_quit(cx),
        _ => {}
    }
}

fn pause_automatic(cx: &mut App, until: Option<u64>) {
    app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.recording.automation_paused_until = until));
    refresh(cx);
}

/// Until the next local midnight: "bis morgen".
fn seconds_until_midnight() -> u64 {
    let now = noforgetti_core::note::local_now().time();
    86_400 - (now.hour() as u64 * 3600 + now.minute() as u64 * 60 + now.second() as u64)
}

fn automatic_paused_until(c: &Config) -> Option<u64> {
    c.recording.automation_paused_until.filter(|until| *until > rec::unix_now())
}

fn look_of(cx: &App) -> Look {
    let model = app::model(cx).read(cx);
    let paused_automatic = automatic_paused_until(&model.config).is_some();
    let working = !model.jobs.is_empty();
    rec::read(cx, |c| match &c.active {
        Some(a) if !a.warnings.is_empty() || a.write_failed.is_some() => Look::Problem,
        Some(a) if a.paused => Look::RecordingPaused,
        Some(_) => Look::Recording,
        None if c.problem.is_some() => Look::Problem,
        None if working => Look::Working,
        None if paused_automatic => Look::AutomaticPaused,
        None => Look::Ready,
    })
}

/// Looks at the state and updates icon, tooltip and menu where something changed. Cheap enough to call often.
pub fn refresh(cx: &mut App) {
    if cx.try_global::<Tray>().is_none() {
        return;
    }
    let look = look_of(cx);
    let (config, last_note, update) = {
        let m = app::model(cx).read(cx);
        let update = match &m.updates.state {
            crate::update::State::Ready(u, _) => Some(u.version.to_string()),
            _ => None,
        };
        (m.config.clone(), m.entries.first().map(|e| e.title.clone()), update)
    };
    let running = rec::read(cx, |c| c.active.as_ref().map(|a| (a.seconds(), a.paused)));
    let until = automatic_paused_until(&config);
    let light = taskbar_is_light();
    let built = Built { look, running: running.map(|r| r.1), light, german: german(), last_note: last_note.clone(), automatic_until: until, hotkey: config.recording.hotkey_record.clone(), update: update.clone() };

    let status = status_text(look, running, until);
    let tooltip = format!("Noforgetti – {}", tooltip_text(look, running, until));

    let tray = cx.global_mut::<Tray>();
    if tray.built.as_ref() != Some(&built) {
        if tray.built.as_ref().is_none_or(|b| (b.look, b.light) != (look, light)) {
            let _ = tray.icon.set_icon(Some(draw(look, light)));
        }
        let (menu, status_item) = build_menu(running, &status, last_note.as_deref(), until, &config.recording.hotkey_record, update.as_deref());
        tray.icon.set_menu(Some(Box::new(menu)));
        tray.status = Some(status_item);
        tray.built = Some(built);
    } else if let Some(item) = &tray.status {
        item.set_text(&status);
    }
    if tray.tooltip != tooltip {
        let _ = tray.icon.set_tooltip(Some(&tooltip));
        tray.tooltip = tooltip;
    }
}

fn status_text(look: Look, running: Option<(u64, bool)>, until: Option<u64>) -> String {
    match (look, running) {
        (Look::Recording | Look::Problem, Some((s, false))) => format!("● {} · {}", t("Recording", "Aufnahme läuft"), clock(s)),
        (_, Some((s, true))) => format!("{} · {}", t("Paused", "Pausiert"), clock(s)),
        (Look::Problem, None) => t("Something needs a look", "Etwas braucht einen Blick").to_string(),
        (Look::Working, None) => t("Writing the note …", "Notiz wird geschrieben …").to_string(),
        (Look::AutomaticPaused, None) => match until {
            Some(u64::MAX) => t("Automatic paused", "Automatik pausiert").to_string(),
            _ => t("Automatic paused until tomorrow", "Automatik pausiert bis morgen").to_string(),
        },
        _ => t("Ready", "Bereit").to_string(),
    }
}

fn tooltip_text(look: Look, running: Option<(u64, bool)>, until: Option<u64>) -> String {
    match running {
        Some((s, false)) => format!("{} ({})", t("Recording", "Aufnahme läuft"), clock(s)),
        Some((s, true)) => format!("{} ({})", t("Paused", "Pausiert"), clock(s)),
        None => status_text(look, None, until),
    }
}

/// "Strg+Alt+R" in German, "Ctrl+Alt+R" otherwise.
fn shortcut(combo: &str) -> String {
    combo.split('+').map(|k| match k.trim() {
        "Ctrl" if german() => "Strg".to_string(),
        k => k.to_string(),
    }).collect::<Vec<_>>().join("+")
}

fn build_menu(running: Option<(u64, bool)>, status: &str, last_note: Option<&str>, until: Option<u64>, hotkey: &str, update: Option<&str>) -> (Menu, MenuItem) {
    let item = |id: &str, text: String| MenuItem::with_id(id, text, true, None);
    let sep = || PredefinedMenuItem::separator();
    let status_item = MenuItem::with_id("status", status, false, None);
    let menu = Menu::new();
    let mut items: Vec<Box<dyn IsMenuItem>> = vec![Box::new(status_item.clone())];
    if let Some((_, paused)) = running {
        items.push(Box::new(item("stop", t("Stop recording", "Aufnahme beenden").to_string())));
        items.push(Box::new(item("pause", if paused { t("Resume", "Weiter") } else { t("Pause", "Pause") }.to_string())));
        items.push(Box::new(item("discard", t("Discard recording…", "Aufnahme verwerfen…").to_string())));
    } else {
        items.push(Box::new(item("record", format!("{}\t{}", t("Start recording", "Aufnahme starten"), shortcut(hotkey)))));
    }
    items.push(Box::new(sep()));
    items.push(Box::new(item("open", t("Open Noforgetti", "Noforgetti öffnen").to_string())));
    if let Some(title) = last_note {
        items.push(Box::new(item("last", format!("{}: {}", t("Latest note", "Letzte Notiz"), shorten(title, 36)))));
    }
    items.push(Box::new(item("file", t("Transcribe a file…", "Datei transkribieren…").to_string())));
    items.push(Box::new(sep()));
    if until.is_some() {
        items.push(Box::new(item("auto-on", t("Switch automatic back on", "Automatik wieder einschalten").to_string())));
    } else {
        let sub = Submenu::with_items(
            t("Pause automatic", "Automatik pausieren"),
            true,
            &[
                &item("auto-hour", t("For an hour", "Für eine Stunde").to_string()) as &dyn IsMenuItem,
                &item("auto-tomorrow", t("Until tomorrow", "Bis morgen").to_string()),
                &item("auto-off", t("Until I switch it back on", "Bis ich sie wieder einschalte").to_string()),
            ],
        );
        if let Ok(sub) = sub {
            items.push(Box::new(sub));
        }
    }
    items.push(Box::new(item("chat", t("Copy the notice for the chat", "Hinweis für den Chat kopieren").to_string())));
    items.push(Box::new(sep()));
    if let Some(version) = update {
        items.push(Box::new(item("update", t("Install update {}", "Update {} installieren").replace("{}", version))));
    }
    items.push(Box::new(item("settings", t("Settings…", "Einstellungen…").to_string())));
    items.push(Box::new(item("feedback", t("Send feedback…", "Feedback senden…").to_string())));
    items.push(Box::new(sep()));
    items.push(Box::new(item("quit", t("Quit", "Beenden").to_string())));
    for i in &items {
        let _ = menu.append(i.as_ref());
    }
    (menu, status_item)
}

fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max { text.to_string() } else { format!("{}…", text.chars().take(max).collect::<String>().trim_end()) }
}

// ---- the icon itself ----------------------------------------------------------------------------------

/// Whether the taskbar is light (dark violet icon) or dark (lime icon). The menu bar on the Mac follows its own
/// rules; the Mac side decides there.
#[cfg(windows)]
fn taskbar_is_light() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .map_or(false, |v| v != 0)
}

#[cfg(not(windows))]
fn taskbar_is_light() -> bool {
    false
}

const N: u32 = 32;

/// Draws the four bars and what the state adds: a red dot, a yellow one, a pause sign, an open ring or a
/// warning triangle. Plain shapes with a soft edge, so it reads at 16 px and at 32 px.
fn draw(look: Look, light: bool) -> tray_icon::Icon {
    let ink = if light { [0x6A, 0x42, 0x8D] } else { [0xD7, 0xF4, 0x77] };
    let red = if light { [0xCE, 0x09, 0x27] } else { [0xFF, 0x61, 0x5A] };
    let amber = if light { [0xA8, 0x65, 0x00] } else { [0xFF, 0xC9, 0x4D] };
    let mut px = vec![0u8; (N * N * 4) as usize];
    let mut put = |x: u32, y: u32, c: [u8; 3], a: f32| {
        let i = ((y * N + x) * 4) as usize;
        let a0 = px[i + 3] as f32 / 255.0;
        let out = a + a0 * (1.0 - a);
        if out > 0.0 {
            for k in 0..3 {
                px[i + k] = ((c[k] as f32 * a + px[i + k] as f32 * a0 * (1.0 - a)) / out) as u8;
            }
            px[i + 3] = (out * 255.0) as u8;
        }
    };
    // `shape(x, y)` is the signed distance in pixels (negative inside); one pixel of ramp makes the edge soft.
    let mut fill = |c: [u8; 3], shape: &dyn Fn(f32, f32) -> f32| {
        for y in 0..N {
            for x in 0..N {
                let d = shape(x as f32 + 0.5, y as f32 + 0.5);
                let a = (0.5 - d).clamp(0.0, 1.0);
                if a > 0.0 {
                    put(x, y, c, a);
                }
            }
        }
    };
    let bar = |x0: f32, h: f32| move |x: f32, y: f32| {
        let (cx, cy, hw, hh) = (x0 + 1.5, 16.0, 1.5, h / 2.0);
        let (dx, dy) = ((x - cx).abs() - (hw - 1.5), (y - cy).abs() - (hh - 1.5));
        (dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)) - 1.5
    };
    let disc = |cx: f32, cy: f32, r: f32| move |x: f32, y: f32| (x - cx).hypot(y - cy) - r;
    let bars = |fill: &mut dyn FnMut([u8; 3], &dyn Fn(f32, f32) -> f32), c: [u8; 3]| {
        for (x0, h) in [(8.0, 13.0), (12.5, 19.0), (17.0, 24.0), (21.5, 13.0)] {
            fill(c, &bar(x0, h));
        }
    };
    match look {
        Look::Ready => bars(&mut fill, ink),
        Look::Recording => {
            bars(&mut fill, ink);
            fill(red, &disc(25.0, 7.0, 5.5));
        }
        Look::RecordingPaused => {
            bars(&mut fill, ink);
            fill(amber, &disc(25.0, 7.0, 5.5));
        }
        Look::AutomaticPaused => {
            for x0 in [9.5, 18.5] {
                fill(ink, &bar(x0 + 0.5, 18.0));
            }
        }
        Look::Working => {
            // An open ring: a circle with a gap at the top right.
            fill(ink, &|x, y| {
                let (dx, dy) = (x - 16.0, y - 16.0);
                let ring = ((dx.hypot(dy)) - 10.0).abs() - 1.8;
                let angle = dy.atan2(dx).to_degrees();
                if (-80.0..-20.0).contains(&angle) { 1.0 } else { ring }
            });
            bars(&mut fill, ink);
        }
        Look::Problem => {
            // A warning triangle with an exclamation mark cut out.
            fill(amber, &|x, y| {
                let (top, bottom, half) = (4.0, 28.0, 13.0);
                let t = ((y - top) / (bottom - top)).clamp(0.0, 1.0);
                let edge = (x - 16.0).abs() - half * t;
                edge.max(top - y).max(y - bottom)
            });
            fill([0x2E, 0x1F, 0x38], &|x, y| {
                let stem = ((x - 16.0).abs() - 1.3).max((y - 14.0).abs() - 4.0);
                let dot = (x - 16.0).hypot(y - 23.0) - 1.6;
                stem.min(dot)
            });
        }
    }
    tray_icon::Icon::from_rgba(px, N, N).expect("valid icon")
}
