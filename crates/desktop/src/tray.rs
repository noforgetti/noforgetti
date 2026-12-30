//! The icon next to the clock and its menu. Windows: left click brings the window
//! forward without changing the view, right click opens the menu (`tray_menu.rs`; elsewhere the system's own). The icon
//! shows six states (ready, recording, paused, automatic paused, working, problem) and the menu changes with them. Texts match everywhere they are
//! mentioned: "das Menü am Symbol", "Automatik pausieren".

use crate::app;
use crate::recording as rec;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::i18n::{clock, german, t};
#[cfg(not(windows))]
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// What the icon shows. Problem beats recording beats working beats a paused automatic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Ready,
    Recording,
    RecordingPaused,
    /// A recording is being turned into a note, or a note gets its summary.
    Working,
    AutomaticPaused,
    Problem,
}

struct Tray {
    icon: TrayIcon,
    /// What the icon and menu were last built for; nothing is redone while it stays the same.
    built: Option<Built>,
    #[cfg(not(windows))]
    status: Option<MenuItem>,
    tooltip: String,
    /// The loop for what is going on, in the current size and colours, and the frame shown now. Empty where nothing moves.
    frames: Vec<tray_icon::Icon>,
    frame: usize,
    /// The animation task that is allowed to run (see `animate`); `None` while nothing is going on.
    anim: Option<u64>,
    anim_count: u64,
}
impl Global for Tray {}

#[derive(PartialEq)]
struct Built {
    look: Look,
    light: bool,
    /// Whoever switched animations off in the system gets an icon standing still.
    moves: bool,
    /// Pixels per side Windows draws the icon at; changes with the display scale.
    size: u32,
    /// The texts of the system's own menu. On Windows the menu is made when it opens.
    #[cfg(not(windows))]
    menu: String,
}

enum Ev {
    /// An entry of the system's own menu.
    #[cfg(not(windows))]
    Picked(String),
    /// A right click: where the icon is on the screen.
    #[cfg(windows)]
    Menu(Bounds<Pixels>),
    Open,
}

/// One line of the menu at the icon. The Mac's own menu shows neither icons nor red entries.
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Line {
    /// What is picked goes to `act` by its id; the texts change with the language and the state.
    Entry { id: &'static str, text: String, icon: Icon, keys: String, danger: bool },
    /// An entry that opens a second menu.
    More { text: String, icon: Icon, entries: Vec<(&'static str, String)> },
    Separator,
}

pub fn setup(cx: &mut App) -> anyhow::Result<()> {
    let tray = TrayIconBuilder::new()
        // In the menu bar of a Mac every click opens the menu.
        .with_menu_on_left_click(cfg!(target_os = "macos"))
        .with_tooltip(format!("Noforgetti – {}", t("Ready", "Bereit")))
        .with_icon(draw(Look::Ready, false, icon_size()))
        .build()?;
    if crate::unseen() {
        let _ = tray.set_visible(false);
    }
    cx.set_global(Tray {
        icon: tray,
        built: None,
        #[cfg(not(windows))]
        status: None,
        tooltip: String::new(),
        frames: Vec::new(),
        frame: 0,
        anim: None,
        anim_count: 0,
    });

    // tray-icon calls these on the UI thread inside the message loop; hand them to a GPUI task, no polling.
    let (tx, rx) = async_channel::unbounded();
    #[cfg(not(windows))]
    {
        let tx = tx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let _ = tx.send_blocking(Ev::Picked(e.id.as_ref().to_string()));
        })));
    }
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        let ev = match e {
            _ if cfg!(target_os = "macos") => return,
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => Ev::Open,
            #[cfg(windows)]
            TrayIconEvent::Click { button: MouseButton::Right, button_state: MouseButtonState::Up, rect, position, .. } => Ev::Menu(on_screen(rect, position)),
            _ => return,
        };
        let _ = tx.send_blocking(ev);
    }));
    cx.spawn(async move |cx| {
        while let Ok(ev) = rx.recv().await {
            cx.update(|cx| match ev {
                Ev::Open => crate::open_main(cx),
                #[cfg(not(windows))]
                Ev::Picked(id) => act(&id, cx),
                #[cfg(windows)]
                Ev::Menu(icon) => crate::tray_menu::open(icon, cx),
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

/// The icon's place in the units windows are placed in. Without one (Windows does not always know it) the mouse says where.
#[cfg(windows)]
fn on_screen(rect: tray_icon::Rect, mouse: tray_icon::dpi::PhysicalPosition<f64>) -> Bounds<Pixels> {
    let scale = f64::from(screen_dpi()) / 96.;
    let at = |x: f64, y: f64| point(px((x / scale) as f32), px((y / scale) as f32));
    if rect.size.width == 0 {
        return Bounds::new(at(mouse.x, mouse.y), size(px(0.), px(0.)));
    }
    let (x, y) = (rect.position.x, rect.position.y);
    Bounds::from_corners(at(x, y), at(x + f64::from(rect.size.width), y + f64::from(rect.size.height)))
}

/// What a menu entry does.
pub fn act(id: &str, cx: &mut App) {
    let model = app::model(cx);
    match id {
        "record" => rec::toggle(cx),
        "stop" => rec::stop(cx),
        "pause" => rec::pause_or_resume(cx),
        "microphone" => rec::microphone_off_or_on(cx),
        "discard" => rec::request_discard(cx),
        "open" => crate::open_main(cx),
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
            cx.write_to_clipboard(ClipboardItem::new_string(notice.clone()));
            // The menu is gone, and nothing else would show that it worked.
            crate::notify::system(cx, "nf:copied", t("Notice for the chat copied", "Hinweis für den Chat kopiert"), &notice);
        }
        "settings" => {
            model.update(cx, |m, cx| m.open_settings_last(cx));
            crate::open_main(cx);
        }
        "update" => model.update(cx, |m, cx| m.update_now(cx)),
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
    let working = writing_note(model) || writing_summary(model);
    let failed = model.jobs.iter().any(|j| matches!(j.state, app::JobState::Failed(_)));
    rec::read(cx, |c| match &c.active {
        Some(a) if !a.warnings.is_empty() || a.write_failed.is_some() => Look::Problem,
        Some(a) if a.paused => Look::RecordingPaused,
        Some(_) => Look::Recording,
        None if c.problem.is_some() => Look::Problem,
        None if working => Look::Working,
        None if failed => Look::Problem,
        None if paused_automatic => Look::AutomaticPaused,
        None => Look::Ready,
    })
}

fn writing_note(model: &app::Model) -> bool {
    model.jobs.iter().any(|j| !j.state.over())
}

/// A summary somebody asked for in a note.
fn writing_summary(model: &app::Model) -> bool {
    model.by_hand.iter().any(|job| job.ended.is_none())
}

/// Looks at the state and updates icon, tooltip and menu where something changed. Cheap enough to call often.
pub fn refresh(cx: &mut App) {
    if cx.try_global::<Tray>().is_none() {
        return;
    }
    let look = look_of(cx);
    #[cfg(target_os = "macos")]
    let light = menu_bar_is_light(&cx.global::<Tray>().icon);
    #[cfg(not(target_os = "macos"))]
    let light = taskbar_is_light();
    let (size, moves) = (icon_size(), is_busy(look) && !cx.reduce_motion());
    let tooltip = format!("Noforgetti – {}", status(cx));
    #[cfg(not(windows))]
    let (lines, status) = (lines(cx), status(cx));
    let built = Built {
        look,
        light,
        moves,
        size,
        #[cfg(not(windows))]
        menu: lines.iter().map(Line::words).chain(next(cx)).collect::<Vec<_>>().join("\n"),
    };
    #[cfg(not(windows))]
    let next = next(cx);

    let tray = cx.global_mut::<Tray>();
    if tray.built.as_ref() != Some(&built) {
        if tray.built.as_ref().is_none_or(|b| (b.look, b.light, b.moves, b.size) != (look, light, moves, size)) {
            tray.frames = if moves { (0..FRAMES).map(|f| moving(look, f, light, size).into_icon()).collect() } else { Vec::new() };
            tray.frame = 0;
            show(&tray.icon, tray.frames.first().cloned().unwrap_or_else(|| draw(look, light, size)), is_plain(look));
        }
        #[cfg(not(windows))]
        {
            let (menu, item) = system_menu(&lines, next);
            tray.icon.set_menu(Some(Box::new(menu)));
            tray.status = Some(item);
        }
        tray.built = Some(built);
    }
    #[cfg(not(windows))]
    if let Some(item) = &tray.status {
        item.set_text(status);
    }
    if tray.tooltip != tooltip {
        let _ = tray.icon.set_tooltip(Some(&tooltip));
        tray.tooltip = tooltip;
    }
    // The task ends with what is going on.
    if !is_busy(look) {
        tray.anim = None;
    } else if tray.anim.is_none() {
        tray.anim_count += 1;
        tray.anim = Some(tray.anim_count);
        let id = tray.anim_count;
        animate(id, cx);
    }
}

/// Whether a recording runs and is not paused.
#[cfg(windows)]
pub fn recording(cx: &App) -> bool {
    rec::read(cx, |c| c.active.as_ref().is_some_and(|a| !a.paused))
}

/// "Bereit", "Aufnahme läuft · 3:07", "Automatik pausiert bis 18:00": the line under the name.
pub fn status(cx: &App) -> String {
    let until = automatic_paused_until(&app::model(cx).read(cx).config);
    match (look_of(cx), rec::read(cx, |c| c.active.as_ref().map(|a| (a.seconds(), a.paused)))) {
        (_, Some((s, false))) => format!("{} · {}", t("Recording", "Aufnahme läuft"), clock(s)),
        (_, Some((s, true))) => format!("{} · {}", t("Paused", "Pausiert"), clock(s)),
        (Look::Problem, None) => t("Please have a look", "Bitte kurz nachsehen").to_string(),
        (Look::Working, None) if !writing_note(app::model(cx).read(cx)) => t("Writing the summary …", "Zusammenfassung wird geschrieben …").to_string(),
        (Look::Working, None) => crate::overlay::writing(crate::overlay::written(cx, None)),
        (Look::AutomaticPaused, None) => match until.filter(|u| *u != u64::MAX) {
            Some(until) => format!("{} {}", t("Auto-record paused until", "Automatik pausiert bis"), until_text(until)),
            None => t("Auto-record paused", "Automatik pausiert").to_string(),
        },
        // Until then no call is recorded.
        _ if !app::model(cx).read(cx).config.onboarding.done => t("Setup not finished", "Einrichtung noch offen").to_string(),
        _ => t("Ready", "Bereit").to_string(),
    }
}

/// "Als Nächstes: 14:00 · Weekly sync": the next conversation in the calendar.
pub fn next(cx: &App) -> Option<String> {
    let next = app::model(cx).read(cx).next_appointment()?;
    Some(format!("{} {} · {}", t("Next:", "Als Nächstes:"), crate::calendar::when(next.start), next.title))
}

/// What the menu at the icon offers now: a waiting update, the recording, the tools, the app.
pub fn lines(cx: &App) -> Vec<Line> {
    let entry = |id: &'static str, text: &str, icon: Icon| Line::Entry { id, text: text.to_string(), icon, keys: String::new(), danger: false };
    let model = app::model(cx).read(cx);
    let red = crate::theme::Brand::recording(cx);
    let mut lines = Vec::new();
    if let Some(version) = model.waiting_update() {
        lines.push(Line::Separator);
        lines.push(entry("update", &t("Install update {}", "Update {} installieren").replace("{}", &version), Icon::new(Lucide::Download)));
    }
    lines.push(Line::Separator);
    if let Some((paused, without_me)) = rec::read(cx, |c| c.active.as_ref().map(|a| (a.paused, a.without_me))) {
        lines.push(entry("stop", t("Stop recording", "Aufnahme beenden"), crate::filled("square").text_color(red)));
        lines.push(if paused { entry("pause", t("Resume", "Weiter"), crate::filled("play")) } else { entry("pause", t("Pause", "Pause"), crate::filled("pause")) });
        lines.push(entry("microphone", rec::microphone_label(without_me), Icon::new(if without_me { Lucide::Mic } else { Lucide::MicOff })));
        lines.push(Line::Entry { id: "discard", text: t("Discard recording…", "Aufnahme verwerfen…").into(), icon: Icon::new(Lucide::Trash), keys: String::new(), danger: true });
    } else {
        // A combination another program holds is not advertised.
        let keys = if crate::hotkeys::works(crate::hotkeys::Which::Record, cx) { crate::hotkeys::shown(&model.config.recording.hotkey_record) } else { String::new() };
        lines.push(Line::Entry { id: "record", text: t("Start recording", "Aufnahme starten").into(), icon: crate::filled("circle").text_color(red), keys, danger: false });
    }
    lines.push(entry("open", t("Open Noforgetti", "Noforgetti öffnen"), Icon::new(Lucide::AppWindow)));
    lines.push(Line::Separator);
    lines.push(entry("file", t("Transcribe a file…", "Datei transkribieren…"), Icon::new(Lucide::FileUp)));
    lines.push(entry("chat", t("Copy the notice for the chat", "Hinweis für den Chat kopieren"), Icon::new(Lucide::ClipboardCopy)));
    if automatic_paused_until(&model.config).is_some() {
        lines.push(entry("auto-on", t("Switch auto-record back on", "Automatik wieder einschalten"), Icon::new(Lucide::Zap)));
    } else {
        lines.push(Line::More {
            text: t("Pause auto-record", "Automatik pausieren").into(),
            icon: Icon::new(Lucide::Zap),
            entries: vec![
                ("auto-hour", t("For an hour", "Für eine Stunde").into()),
                ("auto-tomorrow", t("Until tomorrow", "Bis morgen").into()),
                ("auto-off", t("Until I switch it back on", "Bis ich sie wieder einschalte").into()),
            ],
        });
    }
    lines.push(Line::Separator);
    lines.push(entry("settings", t("Settings…", "Einstellungen…"), Icon::new(IconName::Settings)));
    lines.push(entry("feedback", t("Send feedback…", "Feedback senden…"), Icon::new(Lucide::MessageSquare)));
    lines.push(Line::Separator);
    lines.push(entry("quit", t("Quit Noforgetti", "Noforgetti beenden"), Icon::new(Lucide::Power)));
    lines
}

#[cfg(not(windows))]
impl Line {
    /// Its texts, to see whether the menu has changed.
    fn words(&self) -> String {
        match self {
            Line::Entry { text, keys, .. } => format!("{text}\t{keys}"),
            Line::More { text, .. } => text.clone(),
            Line::Separator => String::new(),
        }
    }
}

/// The same lines as a menu of the system, under what the app is doing now.
#[cfg(not(windows))]
fn system_menu(lines: &[Line], next: Option<String>) -> (Menu, MenuItem) {
    let menu = Menu::new();
    let status = MenuItem::with_id("status", "", false, None);
    let _ = menu.append(&status);
    if let Some(next) = next {
        let next = if next.chars().count() > 60 { next.chars().take(58).collect::<String>() + "…" } else { next };
        let _ = menu.append(&MenuItem::with_id("next", next.replace('&', "&&"), false, None));
    }
    for line in lines {
        let _ = match line {
            Line::Separator => menu.append(&PredefinedMenuItem::separator()),
            Line::Entry { id, text, keys, .. } => menu.append(&MenuItem::with_id(*id, text, true, crate::hotkeys::parse(keys).map(|k| tray_icon::menu::accelerator::Accelerator::new(k.mods, k.key)))),
            Line::More { text, entries, .. } => {
                let more = Submenu::new(text, true);
                for (id, text) in entries {
                    let _ = more.append(&MenuItem::with_id(*id, text, true, None));
                }
                menu.append(&more)
            }
        };
    }
    (menu, status)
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

/// The scale of the main screen, where the taskbar with the clock is: 96 is 100 %.
#[cfg(windows)]
fn screen_dpi() -> u32 {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let (mut dpi, mut unused) = (96u32, 96u32);
    // Safety: a plain query with valid out pointers.
    let failed = unsafe { GetDpiForMonitor(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut dpi, &mut unused) } != 0;
    if failed || dpi == 0 { 96 } else { dpi }
}

/// The pixel size Windows draws notification-area icons at: 16 at 100 %, 20 at 125 %, 24 at 150 %, 32 at 200 %.
/// Drawn at exactly this size the bars stay crisp; a bigger picture would be scaled down and blur.
#[cfg(windows)]
fn icon_size() -> u32 {
    use windows_sys::Win32::UI::HiDpi::GetSystemMetricsForDpi;
    use windows_sys::Win32::UI::WindowsAndMessaging::SM_CXSMICON;
    // GetSystemMetrics alone would keep the DPI of the sign-in and miss a scale change while the app runs.
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, screen_dpi()) };
    if size > 0 { size as u32 } else { 16 }
}

/// 18 points, as the icons of the system, at the resolution of a Retina screen.
#[cfg(not(windows))]
fn icon_size() -> u32 {
    36
}

/// Puts a picture into the bar. A `plain` one is only a shape to macOS, which gives it the colour of the other icons there.
fn show(tray: &TrayIcon, picture: tray_icon::Icon, plain: bool) {
    #[cfg(target_os = "macos")]
    let _ = if plain { tray.set_icon_templated(Some(picture)) } else { tray.set_icon(Some(picture)) };
    #[cfg(not(target_os = "macos"))]
    let _ = (plain, tray.set_icon(Some(picture)));
}

/// The states without a colour of their own. The others carry a red or amber mark, which a mere shape would lose.
fn is_plain(look: Look) -> bool {
    matches!(look, Look::Ready | Look::Working | Look::AutomaticPaused)
}

/// Whether the menu bar is light behind the icon. That follows the picture on the desktop, not light or dark mode.
#[cfg(target_os = "macos")]
fn menu_bar_is_light(tray: &TrayIcon) -> bool {
    use objc2_app_kit::NSAppearanceCustomization as _;
    let button = objc2::MainThreadMarker::new().and_then(|main| tray.ns_status_item()?.button(main));
    button.is_some_and(|b| !b.effectiveAppearance().name().to_string().contains("Dark"))
}

/// The states in which something is going on: the icon moves.
fn is_busy(look: Look) -> bool {
    matches!(look, Look::Recording | Look::Working)
}

/// How long one frame shows, and how many there are in one loop of not quite two seconds. The menu bar of a Mac shows a
/// movement this fine; the few pixels in the taskbar of Windows would only jump more often.
const FRAME: std::time::Duration = std::time::Duration::from_millis(if BESIDE { 60 } else { 110 });
const FRAMES: usize = if BESIDE { 30 } else { 16 };

/// While something is going on the icon moves: a task swaps the picture every frame and ends by itself afterwards,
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
                let tray = cx.global_mut::<Tray>();
                if tray.anim != Some(id) {
                    return false;
                }
                if !tray.frames.is_empty() {
                    tray.frame = (tray.frame + 1) % tray.frames.len();
                    show(&tray.icon, tray.frames[tray.frame].clone(), tray.built.as_ref().is_some_and(|b| is_plain(b.look)));
                }
                // About once a second: the running time in the tooltip.
                if n % (FRAMES as u32 / 2) == 0 {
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
    /// The width; as wide as high (`n`) except in the menu bar of a Mac, where a mark has room beside the bars.
    w: u32,
    n: u32,
    px: Vec<f32>,
}

impl Canvas {
    fn new(n: u32) -> Self {
        Self::wide(n, n)
    }

    fn wide(w: u32, n: u32) -> Self {
        Self { w, n, px: vec![0.0; (w * n * 4) as usize] }
    }

    fn each(&mut self, inside: &dyn Fn(f32, f32) -> bool, mut apply: impl FnMut(&mut [f32], f32)) {
        for y in 0..self.n {
            for x in 0..self.w {
                let mut hit = 0;
                for j in 0..4 {
                    for i in 0..4 {
                        hit += inside(x as f32 + (i as f32 + 0.5) / 4.0, y as f32 + (j as f32 + 0.5) / 4.0) as u32;
                    }
                }
                if hit > 0 {
                    let i = ((y * self.w + x) * 4) as usize;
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

    /// Lets the shape show through: `alpha` says how much of it stays, from the left edge (0) to the right (1).
    fn fade(&mut self, alpha: impl Fn(f32) -> f32) {
        for (i, p) in self.px.chunks_mut(4).enumerate() {
            let stays = alpha(((i as u32 % self.w) as f32 + 0.5) / self.w as f32);
            p.iter_mut().for_each(|v| *v *= stays);
        }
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
        #[cfg(target_os = "macos")]
        return tray_icon::Icon::from_rgba_with_scale(rgba, self.w, self.n, 2.0).expect("valid icon");
        #[cfg(not(target_os = "macos"))]
        tray_icon::Icon::from_rgba(rgba, self.w, self.n).expect("valid icon")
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
/// With a badge in the corner, a bar behind it always shows a good piece above it: a two-pixel speck next to the dot
/// reads as dirt, and a bar that comes and goes makes the moving icon flicker. Beside the mark a bar in motion may end
/// between two pixels: there are enough of them, and it glides instead of jumping.
fn bars(c: &mut Canvas, color: [u8; 3], heights: [f32; 4], badge: Option<(f32, f32, f32, f32)>) {
    let n = c.n as i32;
    let w = ((n as f32 * 0.14).round_ties_even() as i32).max(2);
    let gap = ((n as f32 * 0.1).round_ties_even() as i32).max(1);
    let x0 = ((n - (4 * w + 3 * gap)) / 2).max(0);
    let tallest = (n - 2 * (n / 16).max(1)) as f32;
    // Bars narrower than 3 px stay square: a round end would only blur them.
    let r = if w >= 3 { w as f32 / 2.0 } else { 0.0 };
    for (i, f) in heights.iter().enumerate() {
        let still = !BESIDE || LOGO.contains(f);
        let h = if still { (tallest * f / 2.0).round_ties_even() * 2.0 } else { tallest * f }.max(w as f32);
        let (x, mut top) = ((x0 + i as i32 * (w + gap)) as f32, (n as f32 - h) / 2.0);
        let bottom = top + h;
        if let Some((bx, by, br, bgap)) = badge {
            let (left, cut) = (bx - br - bgap, by - br - bgap);
            if x + w as f32 > left && bottom > cut {
                top = top.min((cut - 1.75 * w as f32).floor());
            }
        }
        c.paint(color, &rrect(x, top, w as f32, bottom - top, r));
    }
}

/// The menu bar has room to the side: there the mark stands beside the four bars, and the logo stays whole. In the square
/// that Windows gives an icon it has to sit on them.
const BESIDE: bool = cfg!(target_os = "macos");

/// The bars and a round mark: where it goes (centre x, centre y, radius). Below a badge the bars are cut out.
fn marked(n: u32, ink: [u8; 3], heights: [f32; 4]) -> (Canvas, (f32, f32, f32)) {
    if BESIDE {
        let d = (n as f32 / 3.0).round();
        let mut c = Canvas::wide(n + (n as f32 / 9.0).round() as u32 + d as u32, n);
        bars(&mut c, ink, heights, None);
        let mark = (c.w as f32 - d / 2.0, n as f32 / 2.0, d / 2.0);
        return (c, mark);
    }
    let mut c = Canvas::new(n);
    let (x, y, r, gap) = badge(n);
    bars(&mut c, ink, heights, Some((x, y, r, gap)));
    c.erase(&disc(x, y, r + gap));
    (c, (x, y, r))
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

/// The state standing still. `moving` draws the two in which something is going on.
fn canvas(look: Look, light: bool, n: u32) -> Canvas {
    let p = palette(light);
    let mut c = Canvas::new(n);
    let nf = n as f32;
    match look {
        Look::Ready => bars(&mut c, p.brand, LOGO, None),
        Look::Recording => return recording_canvas(0, light, n),
        Look::RecordingPaused => {
            let (x, y, r);
            (c, (x, y, r)) = marked(n, p.ink, LOGO);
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
            let (x, y, r);
            (c, (x, y, r)) = marked(n, p.ink, LOGO);
            let stroke = (nf / if BESIDE { 16.0 } else { 10.0 }).max(1.5);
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

/// One frame of the recording loop: neutral bars rising and falling a little out of step, a red dot that stays. Beside the
/// dot they breathe and stay the logo; under a badge they are all about as high, or two of them would vanish.
fn recording_canvas(frame: usize, light: bool, n: u32) -> Canvas {
    let p = palette(light);
    let t = frame as f32 * std::f32::consts::TAU / FRAMES as f32;
    let wave = |bar: usize| (t - bar as f32 * 1.1).sin();
    let heights = std::array::from_fn(|bar| if BESIDE { LOGO[bar] * (0.84 + 0.16 * wave(bar)) } else { 0.76 + 0.24 * wave(bar) });
    let (mut c, (x, y, r)) = marked(n, p.ink, heights);
    c.paint(p.red, &disc(x, y, r));
    c
}

/// One frame while a note is written: the logo stands, and a light passes through its bars from left to right.
fn working_canvas(frame: usize, light: bool, n: u32) -> Canvas {
    let mut c = Canvas::new(n);
    bars(&mut c, palette(light).brand, LOGO, None);
    let t = frame as f32 / FRAMES as f32;
    c.fade(|x| 0.65 + 0.35 * ((t - 0.8 * x) * std::f32::consts::TAU).cos());
    c
}

fn moving(look: Look, frame: usize, light: bool, n: u32) -> Canvas {
    if look == Look::Recording { recording_canvas(frame, light, n) } else { working_canvas(frame, light, n) }
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that brings in GPUI Kit's own `test` attribute in place of the standard one.
    use super::{BESIDE, Canvas, FRAMES, Look, canvas, moving};

    /// Share of the square the drawn pixels span, per axis, in percent; more where a mark stands beside the bars.
    fn span(c: &Canvas) -> (u32, u32) {
        let n = c.n;
        let (mut x0, mut x1, mut y0, mut y1) = (c.w, 0, n, 0);
        for y in 0..n {
            for x in 0..c.w {
                if c.px[((y * c.w + x) * 4 + 3) as usize] > 0.0 {
                    (x0, x1, y0, y1) = (x0.min(x), x1.max(x + 1), y0.min(y), y1.max(y + 1));
                }
            }
        }
        ((x1 - x0) * 100 / n, (y1 - y0) * 100 / n)
    }

    /// The pictures as SVG, to look at: `NOFORGETTI_ICONS=<file> cargo test -p noforgetti icons_to_look_at -- --ignored`
    #[test]
    #[ignore = "writes a file"]
    fn icons_to_look_at() {
        let mut all = String::new();
        for (row, (light, back)) in [(false, "#107D7F"), (true, "#F0F0F0")].into_iter().enumerate() {
            let looks = [Look::Ready, Look::RecordingPaused, Look::Working, Look::AutomaticPaused, Look::Problem];
            let shown = looks.map(|look| canvas(look, light, 36)).into_iter().chain([Look::Recording, Look::Working].into_iter().flat_map(|look| (0..FRAMES).step_by(FRAMES / 5).map(move |f| moving(look, f, light, 36))));
            all += &format!("<rect y='{}' width='1120' height='56' fill='{back}'/>", row * 56);
            for (i, c) in shown.enumerate() {
                for (at, p) in c.px.chunks(4).enumerate().filter(|(_, p)| p[3] > 0.0) {
                    let (x, y) = (at as u32 % c.w + 10 + i as u32 * 68, at as u32 / c.w + 10 + row as u32 * 56);
                    let [r, g, b] = [p[0], p[1], p[2]].map(|v| (v / p[3] * 255.0).round());
                    all += &format!("<rect x='{x}' y='{y}' width='1' height='1' fill='rgb({r},{g},{b})' fill-opacity='{}'/>", p[3]);
                }
            }
        }
        std::fs::write(std::env::var("NOFORGETTI_ICONS").unwrap(), format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1120 112' shape-rendering='crispEdges'>{all}</svg>")).unwrap();
    }

    /// The glyph fills the square like the system's own icons, at every size Windows asks for (a 32 px picture
    /// with small bars in it showed tiny).
    #[test]
    fn glyph_fills_the_square() {
        for n in [16, 20, 24, 28, 32, 48] {
            let (w, h) = span(&canvas(Look::Ready, false, n));
            assert!(w >= 75 && h >= 85, "ready at {n}: {w} x {h} %");
            for f in 0..FRAMES {
                let (w, h) = span(&moving(Look::Recording, f, false, n));
                // The bars move, so a frame may be a little lower.
                assert!(w >= 85 && h >= if BESIDE { 58 } else { 65 }, "recording frame {f} at {n}: {w} x {h} %");
                let (w, h) = span(&moving(Look::Working, f, false, n));
                assert!(w >= 75 && h >= 85, "working frame {f} at {n}: {w} x {h} %");
            }
            for look in [Look::RecordingPaused, Look::AutomaticPaused, Look::Working, Look::Problem] {
                let (w, h) = span(&canvas(look, true, n));
                assert!(w >= 60 && h >= 75, "{look:?} at {n}: {w} x {h} %");
            }
        }
    }
}
