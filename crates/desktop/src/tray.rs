//! The icon next to the clock and its menu. Windows: left click brings the window
//! forward without changing the view, right click opens the menu. The icon shows five states (ready, recording,
//! paused, automatic paused, working, problem) and the menu changes with them. Texts match everywhere they are
//! mentioned: "das Menü am Symbol", "Automatik pausieren".

use crate::app::{self, Route};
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
    /// The recording loop for the current size and colours, and the frame shown now.
    frames: Vec<tray_icon::Icon>,
    frame: usize,
    /// The animation task that is allowed to run (see `animate`); `None` while nothing is recording.
    anim: Option<u64>,
    anim_count: u64,
}
impl Global for Tray {}

#[derive(Clone, PartialEq)]
struct Built {
    /// "14:00 · Weekly sync": the next conversation in the calendar.
    next: Option<String>,
    look: Look,
    /// Recording at all, and paused or not: the menu offers different entries.
    running: Option<bool>,
    light: bool,
    /// Pixels per side Windows draws the icon at; changes with the display scale.
    size: u32,
    german: bool,
    /// "Aktuell", "Update 1.0.1 verfügbar": the line under the version.
    update_line: String,
    automatic_until: Option<u64>,
    hotkey: String,
    /// The version of a newer Noforgetti, and whether it is downloaded and checked, ready to install.
    update: Option<(String, bool)>,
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
        .with_icon(draw(Look::Ready, taskbar_is_light(), icon_size()))
        .build()?;
    cx.set_global(Tray { icon: tray, built: None, status: None, tooltip: String::new(), frames: Vec::new(), frame: 0, anim: None, anim_count: 0 });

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
            model.update(cx, |m, cx| m.open_settings_last(cx));
            crate::open_main(cx);
        }
        "update" => model.update(cx, |m, cx| m.restart_and_install(cx)),
        "show-update" => {
            model.update(cx, |m, cx| m.open_settings(app::Section::About, cx));
            crate::open_main(cx);
        }
        "check-update" => model.update(cx, |m, cx| m.check_updates(cx)),
        "logs" => {
            let dir = noforgetti_core::paths::logs_dir();
            let _ = std::fs::create_dir_all(&dir);
            cx.open_with_system(&dir);
        }
        "feedback" => crate::ui::feedback::open(cx),
        "quit" => rec::request_quit(cx),
        _ => {}
    }
}

/// "Wieder einschalten" on the Automatik page, the same as the icon menu's entry.
pub fn resume_automatic(cx: &mut App) {
    pause_automatic(cx, None);
}

/// "05.12.2026" in German, "5 Dec 2026" otherwise (05/12 would be May for some); without the year "05.12." and "5 Dec".
pub fn day(d: time::Date, year: bool) -> String {
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (n, m, y) = (d.day(), u8::from(d.month()), d.year());
    match (german(), year) {
        (true, true) => format!("{n:02}.{m:02}.{y}"),
        (true, false) => format!("{n:02}.{m:02}."),
        (false, true) => format!("{n} {} {y}", EN[m as usize - 1]),
        (false, false) => format!("{n} {}", EN[m as usize - 1]),
    }
}

/// "18:00", or the weekday and time when the pause ends on another day.
pub fn until_text(until: u64) -> String {
    let now = noforgetti_core::note::local_now();
    let at = now + time::Duration::seconds(until.saturating_sub(rec::unix_now()) as i64);
    if at.date() == now.date() {
        format!("{:02}:{:02}", at.hour(), at.minute())
    } else if at.date() == now.date().next_day().unwrap_or(now.date()) && at.hour() == 0 && at.minute() == 0 {
        t("midnight", "Mitternacht").to_string()
    } else {
        format!("{} {:02}:{:02}", day(at.date(), false), at.hour(), at.minute())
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
    let (config, update_line, update) = {
        let m = app::model(cx).read(cx);
        let update = match &m.updates.state {
            crate::update::State::Ready(u, _) => Some((u.version.to_string(), true)),
            crate::update::State::Available(u) => Some((u.version.to_string(), false)),
            _ => None,
        };
        (m.config.clone(), update_status(m), update)
    };
    let running = rec::read(cx, |c| c.active.as_ref().map(|a| (a.seconds(), a.paused)));
    let until = automatic_paused_until(&config);
    let light = taskbar_is_light();
    let size = icon_size();
    // A combination another program holds is not advertised.
    let hotkey = if crate::hotkeys::works(crate::hotkeys::Which::Record, cx) { config.recording.hotkey_record.clone() } else { String::new() };
    let next = app::model(cx).read(cx).next_appointment().map(|a| format!("{} · {}", crate::calendar::when(a.start), a.title));
    let built = Built { next: next.clone(), look, running: running.map(|r| r.1), light, size, german: german(), update_line: update_line.clone(), automatic_until: until, hotkey: hotkey.clone(), update: update.clone() };

    let status = status_text(look, running, until);
    let tooltip = format!("Noforgetti – {}", tooltip_text(look, running, until));

    let tray = cx.global_mut::<Tray>();
    if tray.built.as_ref() != Some(&built) {
        if tray.built.as_ref().is_none_or(|b| (b.look, b.light, b.size) != (look, light, size)) {
            if look == Look::Recording {
                tray.frames = recording_frames(light, size);
                let _ = tray.icon.set_icon(Some(tray.frames[tray.frame % FRAMES].clone()));
            } else {
                tray.frames.clear();
                let _ = tray.icon.set_icon(Some(draw(look, light, size)));
            }
        }
        let (menu, status_item) = build_menu(running, &status, &update_line, until, &hotkey, update.as_ref(), next);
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
    // The bars move only while recording; the task ends with the recording.
    if look != Look::Recording {
        tray.anim = None;
    } else if tray.anim.is_none() {
        tray.anim_count += 1;
        tray.anim = Some(tray.anim_count);
        let id = tray.anim_count;
        animate(id, cx);
    }
}

fn status_text(look: Look, running: Option<(u64, bool)>, until: Option<u64>) -> String {
    match (look, running) {
        (Look::Recording | Look::Problem, Some((s, false))) => format!("● {} · {}", t("Recording", "Aufnahme läuft"), clock(s)),
        (_, Some((s, true))) => format!("{} · {}", t("Paused", "Pausiert"), clock(s)),
        (Look::Problem, None) => t("Please have a look", "Bitte kurz nachsehen").to_string(),
        (Look::Working, None) => t("Writing the note …", "Notiz wird geschrieben …").to_string(),
        (Look::AutomaticPaused, None) => match until {
            Some(u64::MAX) => t("Auto-record paused", "Automatik pausiert").to_string(),
            Some(until) => format!("{} {}", t("Auto-record paused until", "Automatik pausiert bis"), until_text(until)),
            None => t("Auto-record paused", "Automatik pausiert").to_string(),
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

/// The menu at the icon, laid out like Granola's: what one does most at the top, then the version and its
/// update, then the tools, troubleshooting in a submenu, and quitting at the bottom.
fn build_menu(running: Option<(u64, bool)>, status: &str, update_line: &str, until: Option<u64>, hotkey: &str, update: Option<&(String, bool)>, next: Option<String>) -> (Menu, MenuItem) {
    let item = |id: &str, text: String| MenuItem::with_id(id, text, true, None);
    let note = |id: &str, text: String| MenuItem::with_id(id, text, false, None);
    let sep = || PredefinedMenuItem::separator();
    let status_item = MenuItem::with_id("status", status, false, None);
    let menu = Menu::new();
    let mut items: Vec<Box<dyn IsMenuItem>> = Vec::new();
    if let Some((_, paused)) = running {
        items.push(Box::new(status_item.clone()));
        items.push(Box::new(item("stop", t("Stop recording", "Aufnahme beenden").to_string())));
        items.push(Box::new(item("pause", if paused { t("Resume", "Weiter") } else { t("Pause", "Pause") }.to_string())));
        items.push(Box::new(item("discard", t("Discard recording…", "Aufnahme verwerfen…").to_string())));
        items.push(Box::new(sep()));
    }
    if let Some(next) = next {
        let next = if next.chars().count() > 50 { next.chars().take(48).collect::<String>() + "…" } else { next };
        items.push(Box::new(note("next", format!("{} {}", t("Next:", "Als Nächstes:"), next.replace('&', "&&")))));
        items.push(Box::new(sep()));
    }
    items.push(Box::new(item("open", t("Open Noforgetti", "Noforgetti öffnen").to_string())));
    if running.is_none() {
        items.push(Box::new(item("record", [t("Start recording", "Aufnahme starten").to_string(), shortcut(hotkey)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\t"))));
    }
    items.push(Box::new(item("settings", t("Settings…", "Einstellungen…").to_string())));
    items.push(Box::new(sep()));
    items.push(Box::new(note("version", format!("Noforgetti {}", env!("CARGO_PKG_VERSION")))));
    items.push(Box::new(note("update-line", update_line.to_string())));
    match update {
        Some((version, false)) => items.push(Box::new(item("show-update", t("Get update {}…", "Update {} holen…").replace("{}", version)))),
        Some((version, true)) => items.push(Box::new(item("update", t("Install update {}", "Update {} installieren").replace("{}", version)))),
        None => items.push(Box::new(item("check-update", t("Check for updates", "Nach Updates suchen").to_string()))),
    }
    items.push(Box::new(sep()));
    if until.is_some() {
        items.push(Box::new(item("auto-on", t("Switch auto-record back on", "Automatik wieder einschalten").to_string())));
    } else if let Ok(sub) = Submenu::with_items(
        t("Pause auto-record", "Automatik pausieren"),
        true,
        &[
            &item("auto-hour", t("For an hour", "Für eine Stunde").to_string()) as &dyn IsMenuItem,
            &item("auto-tomorrow", t("Until tomorrow", "Bis morgen").to_string()),
            &item("auto-off", t("Until I switch it back on", "Bis ich sie wieder einschalte").to_string()),
        ],
    ) {
        items.push(Box::new(sub));
    }
    items.push(Box::new(item("file", t("Transcribe a file…", "Datei transkribieren…").to_string())));
    items.push(Box::new(item("chat", t("Copy the notice for the chat", "Hinweis für den Chat kopieren").to_string())));
    if let Ok(sub) = Submenu::with_items(
        t("Troubleshooting", "Fehlerbehebung"),
        true,
        &[
            &item("feedback", t("Send feedback…", "Feedback senden…").to_string()) as &dyn IsMenuItem,
            &item("logs", t("Open the error log", "Fehlerprotokoll öffnen").to_string()),
        ],
    ) {
        items.push(Box::new(sub));
    }
    items.push(Box::new(sep()));
    items.push(Box::new(item("quit", t("Quit Noforgetti", "Noforgetti beenden").to_string())));
    for i in &items {
        let _ = menu.append(i.as_ref());
    }
    (menu, status_item)
}

/// The line under the version: "Aktuelle Version", "Update 1.0.1 verfügbar", "Prüfe …".
fn update_status(m: &app::Model) -> String {
    use crate::update::State;
    match &m.updates.state {
        State::Available(u) | State::Downloading(u, _) | State::Ready(u, _) => t("Update {} available", "Update {} verfügbar").replace("{}", &u.version.to_string()),
        State::UpToDate(_) => t("Latest version", "Aktuelle Version").into(),
        State::Checking => t("Checking …", "Prüfe …").into(),
        State::Failed(_) => t("Update check failed", "Update-Prüfung fehlgeschlagen").into(),
        State::Unchecked => t("Not checked yet", "Noch nicht geprüft").into(),
    }
}

// ---- the icon itself ----------------------------------------------------------------------------------

/// Whether the taskbar is light (dark violet icon) or dark (lime icon). The menu bar on the Mac follows its own
/// rules; the Mac side decides there.
#[cfg(windows)]
pub(crate) fn taskbar_is_light() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .map_or(false, |v| v != 0)
}

#[cfg(not(windows))]
pub(crate) fn taskbar_is_light() -> bool {
    false
}

/// The pixel size Windows draws notification-area icons at: 16 at 100 %, 20 at 125 %, 24 at 150 %, 32 at 200 %.
/// Drawn at exactly this size the bars stay crisp; a bigger picture would be scaled down and blur.
#[cfg(windows)]
fn icon_size() -> u32 {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::WindowsAndMessaging::SM_CXSMICON;
    // The taskbar with the clock sits on the primary screen; GetSystemMetrics alone would keep the DPI of the
    // sign-in and miss a scale change while the app runs.
    let (mut dpi, mut unused) = (96u32, 96u32);
    // Safety: plain queries with valid out pointers.
    let size = unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused) != 0 {
            dpi = 96;
        }
        GetSystemMetricsForDpi(SM_CXSMICON, dpi)
    };
    if size > 0 { size as u32 } else { 16 }
}

#[cfg(not(windows))]
fn icon_size() -> u32 {
    32
}

/// How long one frame of the recording animation shows, and how many there are in one loop (about 9 frames a second).
const FRAME: std::time::Duration = std::time::Duration::from_millis(110);
const FRAMES: usize = 16;

/// While recording the bars move: a task swaps the icon every frame and ends by itself when the recording does,
/// so nothing runs when idle. `id` tells a stale task (one from an earlier recording) to stop.
fn animate(id: u64, cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut n = 0u32;
        loop {
            cx.background_executor().timer(FRAME).await;
            n += 1;
            let go = cx.update(|cx| {
                if !cx.has_global::<Tray>() {
                    return false;
                }
                let still = cx.reduce_motion();
                let tray = cx.global_mut::<Tray>();
                if tray.anim != Some(id) || tray.frames.is_empty() {
                    return false;
                }
                // Whoever switched animations off in the system gets the recording icon standing still.
                if n == 1 || !still {
                    tray.frame = tray.frame.wrapping_add(1);
                    let _ = tray.icon.set_icon(Some(tray.frames[tray.frame % tray.frames.len()].clone()));
                }
                // About once a second: the running time in the tooltip.
                if n % 9 == 0 {
                    refresh(cx);
                }
                cx.global::<Tray>().anim == Some(id)
            });
            if !go {
                break;
            }
        }
    })
    .detach();
}

// ---- drawing: pixel-snapped, at whatever size Windows asks for --------------------------------------------

/// RGBA pixels with premultiplied alpha; shapes are given as "is this point inside" and get a soft edge from
/// 4 x 4 samples per pixel. Shapes on whole pixels come out exactly crisp.
struct Canvas {
    n: u32,
    px: Vec<f32>,
}

impl Canvas {
    fn new(n: u32) -> Self {
        Self { n, px: vec![0.0; (n * n * 4) as usize] }
    }

    fn each(&mut self, inside: &dyn Fn(f32, f32) -> bool, mut apply: impl FnMut(&mut [f32], f32)) {
        for y in 0..self.n {
            for x in 0..self.n {
                let mut hit = 0;
                for j in 0..4 {
                    for i in 0..4 {
                        hit += inside(x as f32 + (i as f32 + 0.5) / 4.0, y as f32 + (j as f32 + 0.5) / 4.0) as u32;
                    }
                }
                if hit > 0 {
                    let i = ((y * self.n + x) * 4) as usize;
                    apply(&mut self.px[i..i + 4], hit as f32 / 16.0);
                }
            }
        }
    }

    fn paint(&mut self, c: [u8; 3], inside: &dyn Fn(f32, f32) -> bool) {
        self.each(inside, |p, a| {
            for k in 0..3 {
                p[k] = c[k] as f32 / 255.0 * a + p[k] * (1.0 - a);
            }
            p[3] = a + p[3] * (1.0 - a);
        });
    }

    /// Cuts the shape out again (a clear ring around a badge, the exclamation mark).
    fn erase(&mut self, inside: &dyn Fn(f32, f32) -> bool) {
        self.each(inside, |p, a| p.iter_mut().for_each(|v| *v *= 1.0 - a));
    }

    fn into_icon(self) -> tray_icon::Icon {
        let mut rgba = Vec::with_capacity(self.px.len());
        for p in self.px.chunks(4) {
            let a = p[3];
            for k in 0..3 {
                rgba.push(if a > 0.0 { (p[k] / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 });
            }
            rgba.push((a * 255.0).round() as u8);
        }
        tray_icon::Icon::from_rgba(rgba, self.n, self.n).expect("valid icon")
    }
}

/// A rectangle with rounded corners (radius 0 = sharp).
fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> impl Fn(f32, f32) -> bool {
    move |px, py| {
        let dx = (px - (x + w / 2.0)).abs() - (w / 2.0 - r);
        let dy = (py - (y + h / 2.0)).abs() - (h / 2.0 - r);
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) <= r
    }
}

fn disc(cx: f32, cy: f32, r: f32) -> impl Fn(f32, f32) -> bool {
    move |x, y| (x - cx).hypot(y - cy) <= r
}

struct Palette {
    /// The brand colour that stands out on this taskbar: lime on dark, the logo's aubergine on light.
    brand: [u8; 3],
    /// Neutral bars next to a badge.
    ink: [u8; 3],
    red: [u8; 3],
    amber: [u8; 3],
}

fn palette(light: bool) -> Palette {
    if light {
        Palette { brand: [0x36, 0x23, 0x44], ink: [0x1F, 0x1F, 0x1C], red: [0xCE, 0x09, 0x27], amber: [0xA8, 0x65, 0x00] }
    } else {
        Palette { brand: [0xD7, 0xF4, 0x77], ink: [0xF6, 0xF6, 0xF2], red: [0xFF, 0x61, 0x5A], amber: [0xFF, 0xC9, 0x4D] }
    }
}

/// The logo's bar heights as a share of the tallest.
const LOGO: [f32; 4] = [0.45, 0.78, 1.0, 0.45];

/// Four bars on whole pixels, the tallest nearly the full height of the square, like the system's own glyphs.
/// With a badge in the corner, a bar that would show only a stub above it is left out: a two-pixel speck next
/// to the dot reads as dirt, not as a bar.
fn bars(c: &mut Canvas, color: [u8; 3], heights: [f32; 4], badge: Option<(f32, f32, f32, f32)>) {
    let n = c.n as i32;
    let w = ((n as f32 * 0.14).round_ties_even() as i32).max(2);
    let gap = ((n as f32 * 0.1).round_ties_even() as i32).max(1);
    let x0 = ((n - (4 * w + 3 * gap)) / 2).max(0);
    let tallest = (n - 2 * (n / 16).max(1)) as f32;
    // Bars narrower than 3 px stay square: a round end would only blur them.
    let r = if w >= 3 { w as f32 / 2.0 } else { 0.0 };
    for (i, f) in heights.iter().enumerate() {
        let h = (((tallest * f / 2.0).round_ties_even() as i32) * 2).max(w);
        let (x, top) = ((x0 + i as i32 * (w + gap)) as f32, ((n - h) / 2) as f32);
        if let Some((bx, by, br, bgap)) = badge {
            let (left, cut) = (bx - br - bgap, by - br - bgap);
            if x + w as f32 > left && top + h as f32 > cut && cut - top < 1.5 * w as f32 {
                continue;
            }
        }
        c.paint(color, &rrect(x, top, w as f32, h as f32, r));
    }
}

/// The round badge in the bottom right corner: (centre x, centre y, radius, clear ring around it).
fn badge(n: u32) -> (f32, f32, f32, f32) {
    let d = (n as f32 * 0.5).round_ties_even().max(6.0);
    (n as f32 - d / 2.0, n as f32 - d / 2.0, d / 2.0, (n as f32 / 16.0).max(1.0))
}

/// The state's icon at `n` pixels.
fn draw(look: Look, light: bool, n: u32) -> tray_icon::Icon {
    canvas(look, light, n).into_icon()
}

/// Recording is drawn by `recording_canvas`; frame 0 stands in for it.
fn canvas(look: Look, light: bool, n: u32) -> Canvas {
    let p = palette(light);
    let mut c = Canvas::new(n);
    let nf = n as f32;
    match look {
        Look::Ready => bars(&mut c, p.brand, LOGO, None),
        Look::Recording => return recording_canvas(0, light, n),
        Look::RecordingPaused => {
            bars(&mut c, p.ink, LOGO, Some(badge(n)));
            let (x, y, r, gap) = badge(n);
            c.erase(&disc(x, y, r + gap));
            c.paint(p.amber, &disc(x, y, r));
        }
        Look::AutomaticPaused => {
            let w = ((nf * 0.24).round_ties_even()).max(3.0);
            let gap = ((nf * 0.18).round_ties_even()).max(2.0);
            let h = nf - 2.0 * (n / 8).max(1) as f32;
            let x0 = ((nf - (2.0 * w + gap)) / 2.0).floor();
            for i in 0..2 {
                c.paint(p.brand, &rrect(x0 + i as f32 * (w + gap), ((nf - h) / 2.0).floor(), w, h, (w / 3.0).max(1.0)));
            }
        }
        Look::Working => {
            // Neutral bars with an open ring in the brand colour: a circle without its top left quarter.
            bars(&mut c, p.ink, LOGO, Some(badge(n)));
            let (x, y, r, gap) = badge(n);
            c.erase(&disc(x, y, r + gap));
            let stroke = (nf / 10.0).max(1.5);
            let mid = r - stroke / 2.0;
            c.paint(p.brand, &move |px, py| {
                let (dx, dy) = (px - x, py - y);
                (dx.hypot(dy) - mid).abs() <= stroke / 2.0 && dy.atan2(dx) >= -std::f32::consts::FRAC_PI_2
            });
        }
        Look::Problem => {
            // A warning triangle with an exclamation mark cut out.
            let m = (nf / 32.0).max(0.5);
            c.paint(p.amber, &move |px, py| py >= m && py <= nf - m && (px - nf / 2.0).abs() <= (nf / 2.0 - m) * (py - m) / (nf - 2.0 * m));
            let stem = (nf * 0.13).round_ties_even().max(2.0);
            let x = ((nf - stem) / 2.0).floor();
            c.erase(&rrect(x, (nf * 0.36).round_ties_even(), stem, (nf * 0.3).round_ties_even(), 0.0));
            c.erase(&rrect(x, (nf * 0.74).round_ties_even(), stem, stem, 0.0));
        }
    }
    c
}

/// One frame of the recording loop: neutral bars rising and falling a little out of step, a red dot that stays.
fn recording_canvas(frame: usize, light: bool, n: u32) -> Canvas {
    let p = palette(light);
    let t = frame as f32 * std::f32::consts::TAU / FRAMES as f32;
    let heights = std::array::from_fn(|bar| 0.62 + 0.38 * (t - bar as f32 * 1.1).sin());
    let mut c = Canvas::new(n);
    bars(&mut c, p.ink, heights, Some(badge(n)));
    let (x, y, r, gap) = badge(n);
    c.erase(&disc(x, y, r + gap));
    c.paint(p.red, &disc(x, y, r));
    c
}

fn recording_frames(light: bool, n: u32) -> Vec<tray_icon::Icon> {
    (0..FRAMES).map(|f| recording_canvas(f, light, n).into_icon()).collect()
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that brings in GPUI Kit's own `test` attribute in place of the standard one.
    use super::{Canvas, FRAMES, Look, canvas, recording_canvas};

    /// Share of the square the drawn pixels span, per axis, in percent.
    fn span(c: &Canvas) -> (u32, u32) {
        let n = c.n;
        let (mut x0, mut x1, mut y0, mut y1) = (n, 0, n, 0);
        for y in 0..n {
            for x in 0..n {
                if c.px[((y * n + x) * 4 + 3) as usize] > 0.0 {
                    (x0, x1, y0, y1) = (x0.min(x), x1.max(x + 1), y0.min(y), y1.max(y + 1));
                }
            }
        }
        ((x1 - x0) * 100 / n, (y1 - y0) * 100 / n)
    }

    /// The glyph fills the square like the system's own icons, at every size Windows asks for (a 32 px picture
    /// with small bars in it showed tiny).
    #[test]
    fn glyph_fills_the_square() {
        for n in [16, 20, 24, 28, 32, 48] {
            let (w, h) = span(&canvas(Look::Ready, false, n));
            assert!(w >= 75 && h >= 85, "ready at {n}: {w} x {h} %");
            for f in 0..FRAMES {
                let (w, h) = span(&recording_canvas(f, false, n));
                // The bars move, so a frame may be a little lower; the bars beside the dot can drop out (see `bars`).
                assert!(w >= 85 && h >= 65, "recording frame {f} at {n}: {w} x {h} %");
            }
            for look in [Look::RecordingPaused, Look::AutomaticPaused, Look::Working, Look::Problem] {
                let (w, h) = span(&canvas(look, true, n));
                assert!(w >= 60 && h >= 75, "{look:?} at {n}: {w} x {h} %");
            }
        }
    }
}
