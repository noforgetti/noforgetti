//! The call card and the pill: small windows that float above everything and do
//! not take the focus away from the call. One of them at a time: the card turns into the pill by closing the
//! window and opening the other, because GPUI places a window only when it opens.
//!
//! Which one is shown, and what it says, follows the `Call` state alone; `sync` is called after every change.

use crate::app;
use crate::recording::{self as rec, After, Call};
use crate::theme::Brand;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::{clock, t};
use noforgetti_core::pipeline::JobId;
use std::time::{Duration, Instant};

const MARGIN: f32 = 16.0;
/// On the Mac it stands under the menu bar, where everything is smaller than in the Windows taskbar.
const PILL_HEIGHT: f32 = if cfg!(target_os = "macos") { 32.0 } else { 40.0 };
/// The side of a button on the pill. No target is smaller than 24 px.
const PILL_BUTTON: f32 = if cfg!(target_os = "macos") { 24.0 } else { 28.0 };
/// Room around the pill's shape inside its window, for the soft shadow (the window is transparent).
const SHADOW: f32 = 10.0;

// The pill's own colours: neutral greys, lime as the one accent; red and amber only say "recording" and "look here".
const PILL_SURFACE: u32 = 0x292929;
const PILL_BORDER: u32 = 0x424242;
const PILL_TEXT: u32 = 0xEDEDED;
const PILL_DIM: u32 = 0xA3A3A3;
const PILL_LIME: u32 = 0xD7F477;
const PILL_RED: u32 = 0xFF615A;
const PILL_AMBER: u32 = 0xFFC94D;
const CARD_WIDTH: f32 = 350.0; // 330 plus room for the shadow

/// The pill's states. Its width stays while a call is recorded, and while its note is written, so that it stands still and
/// its buttons stay where they are; only a long warning makes it wider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// `hours`, here and below: the time needs room for them.
    Asking { hours: bool },
    Starting,
    Running,
    Paused { hours: bool },
    /// With what is wrong, in a few words.
    Warning { text: &'static str, hours: bool },
    Writing,
    Done,
}

impl Mode {
    /// As wide as what stands there, and no wider. Only a call's title may be longer than its place.
    fn width(self, cx: &App) -> f32 {
        let (plain, bold) = (|text: &str| text_width(text, FontWeight::NORMAL, cx), |text: &str| text_width(text, FontWeight::SEMIBOLD, cx));
        let buttons = |n: f32| n * PILL_BUTTON + (n - 1.) * BETWEEN_BUTTONS;
        // The dot or the icon, the texts, the buttons and the gaps between them; one more on each side for the edge and one
        // so that rounding never cuts the last letter.
        let holding = |texts: &[f32], buttons: f32| PILL_LEFT + PILL_ICON + texts.iter().map(|text| PILL_GAP + text).sum::<f32>() + PILL_GAP + buttons + PILL_RIGHT + 3.;
        let widest = |hours: bool| if hours { "00:00:00" } else { "00:00" };
        let needed = match self {
            Mode::Asking { hours } => holding(&[bold(widest(hours)), plain(keep_question())], buttons(2.)),
            Mode::Starting | Mode::Running => 0.,
            Mode::Paused { hours } => holding(&[plain(&paused(widest(hours)))], buttons(2.)),
            Mode::Warning { text, hours } => holding(&[bold(widest(hours)), plain(text)], buttons(4.)),
            Mode::Writing | Mode::Done => holding(&[plain(&writing(Some(100)))], buttons(1.)).max(holding(&[plain(t("Note ready", "Notiz fertig"))], bold(t("Open", "Öffnen")) + 16.)),
        };
        // What a call needs, with its title. On the Mac that is about as much as the rest, so it is as wide all the time.
        needed.max(match self {
            _ if cfg!(target_os = "macos") => 296.,
            Mode::Writing | Mode::Done => 0.,
            _ => 370.,
        })
    }
}

/// The room before, between and after what stands on the pill.
const PILL_LEFT: f32 = if cfg!(target_os = "macos") { 12.0 } else { 18.0 };
const PILL_GAP: f32 = if cfg!(target_os = "macos") { 8.0 } else { 12.0 };
const PILL_RIGHT: f32 = if cfg!(target_os = "macos") { 4.0 } else { 6.0 };
const BETWEEN_BUTTONS: f32 = 2.0;
/// The side of the dot and of an icon.
const PILL_ICON: f32 = 14.0;

/// How wide a small text is at the ordinary text size.
fn text_width(text: &str, weight: FontWeight, cx: &App) -> f32 {
    let mut font = font(cx.theme().font_family.clone());
    font.weight = weight;
    let run = TextRun { len: text.len(), font, color: black(), background_color: None, underline: None, strikethrough: None };
    WindowTextSystem::new(cx.text_system().clone()).layout_line(text.to_string(), px(14.), &[run], None).width.into()
}

fn keep_question() -> &'static str {
    t("Keep?", "Behalten?")
}

fn paused(time: &str) -> String {
    format!("{} {time}", t("Paused", "Pausiert"))
}

pub fn writing(percent: Option<u32>) -> String {
    format!("{}{}", t("Writing the note …", "Notiz wird geschrieben …"), percent.map_or(String::new(), |p| format!(" {p} %")))
}

/// How far this job is, or the one that is being worked on, in percent.
pub fn written(cx: &App, job: Option<JobId>) -> Option<u32> {
    app::model(cx).read(cx).jobs.iter().filter(|j| job.is_none_or(|job| j.id == job)).find_map(|j| match j.state {
        app::JobState::Transcribing(f) => Some((f * 100.0) as u32),
        _ => None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    /// The question card; `true` while it shows "Verworfen. Nichts wurde gespeichert."
    Card { discarded: bool, reminder: bool, remember_box: bool },
    Pill(Mode),
}

/// Where the user dropped the pill: the nearest corner of the screen and the distance from it.
#[derive(Clone, Copy)]
struct Anchor {
    /// The screen it was put on; the main one when that is gone.
    screen: Option<DisplayId>,
    right: bool,
    bottom: bool,
    dx: f32,
    dy: f32,
}

#[derive(Default)]
struct Overlays {
    open: Option<(AnyWindowHandle, Key)>,
    /// What stands in the open window, if that is the pill.
    pill: Option<WeakEntity<Pill>>,
    /// How the open one treats screen shares.
    hidden: bool,
    /// A window is being opened; changes in the meantime are looked at when it is there.
    opening: bool,
    dirty: bool,
    anchor: Option<Anchor>,
}
impl Global for Overlays {}

pub fn init(cx: &mut App) {
    cx.set_global(Overlays::default());
}

fn wanted(cx: &App) -> Option<Key> {
    let cfg = &app::model(cx).read(cx).config;
    let (pill, reminder) = (cfg.recording.show_pill, cfg.privacy.consent_reminder);
    rec::read(cx, |c| match (&c.active, &c.after) {
        (Some(a), _) if a.asking && a.card => Some(Key::Card { discarded: false, reminder, remember_box: !a.stand_in }),
        (Some(a), _) if a.asking => Some(Key::Pill(Mode::Asking { hours: a.seconds() >= 3600 })),
        (Some(_), _) if !pill => None,
        (Some(a), _) => Some(Key::Pill(if !a.receiving {
            Mode::Starting
        } else if a.paused {
            Mode::Paused { hours: a.seconds() >= 3600 }
        } else if let Some(text) = a.warning_text() {
            Mode::Warning { text, hours: a.seconds() >= 3600 }
        } else {
            Mode::Running
        })),
        (None, After::Discarded) => Some(Key::Card { discarded: true, reminder: false, remember_box: false }),
        (None, After::Writing { .. }) if pill && !c.pill_dismissed => Some(Key::Pill(Mode::Writing)),
        (None, After::Done { .. }) if pill && !c.pill_dismissed => Some(Key::Pill(Mode::Done)),
        _ => None,
    })
}

/// Shows, changes or closes the window to match the state.
pub fn sync(cx: &mut App) {
    if cx.try_global::<Overlays>().is_none() {
        return;
    }
    if cx.global::<Overlays>().opening {
        cx.global_mut::<Overlays>().dirty = true;
        return;
    }
    let want = wanted(cx);
    let hide = app::model(cx).read(cx).config.recording.hide_in_screen_share;
    if cx.global::<Overlays>().open.map(|(_, k)| k) == want && (want.is_none() || cx.global::<Overlays>().hidden == hide) {
        return;
    }
    // From one state of the pill to the next the window stays, and only what stands in it changes. A new one in its place
    // would flicker.
    if let (Some((window, Key::Pill(_))), Some(Key::Pill(mode)), Some(pill), true) =
        (cx.global::<Overlays>().open, want, cx.global::<Overlays>().pill.as_ref().and_then(|p| p.upgrade()), cx.global::<Overlays>().hidden == hide)
        && cx.windows().contains(&window)
    {
        cx.global_mut::<Overlays>().open = Some((window, Key::Pill(mode)));
        pill.update(cx, |pill, cx| {
            pill.mode = mode;
            cx.notify();
        });
        return reshape(window, size_of(Key::Pill(mode), cx), cx);
    }
    close(cx);
    if let Some(key) = want {
        open(key, cx);
    }
}

/// Gives the pill's window another width. The edge that is nearer to the side of the screen stays where it is.
fn reshape(window: AnyWindowHandle, s: Size<Pixels>, cx: &mut App) {
    let Some(bounds) = window.update(cx, |_, window, _| window.bounds()).ok().filter(|b| (b.size.width - s.width).abs() >= px(1.)) else { return };
    let screen = cx.displays().into_iter().map(|d| d.bounds()).find(|d| d.contains(&bounds.center()));
    let right = screen.is_none_or(|d| bounds.center().x > d.center().x);
    // The system answers at once with "it has a new size", which the window can only hear when nobody else has hold of it.
    cx.spawn(async move |cx| {
        let native = cx.update(|cx| window.update(cx, |_, window, _| native(window)).ok().flatten());
        if let Some(native) = native {
            stretch(&native, s.width, right);
        }
    })
    .detach();
}

#[cfg(target_os = "macos")]
fn native(window: &Window) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
    let mut found = None;
    with_native(window, |native| found = Some(objc2::rc::Retained::from(native)));
    found
}

#[cfg(target_os = "macos")]
fn stretch(native: &objc2_app_kit::NSWindow, width: Pixels, right: bool) {
    let mut frame = native.frame();
    let more = f64::from(f32::from(width)) - frame.size.width;
    frame.size.width += more;
    if right {
        frame.origin.x -= more;
    }
    native.setFrame_display(frame, true);
}

/// The window's handle and the scale of its screen.
#[cfg(windows)]
fn native(window: &Window) -> Option<(isize, f32)> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some((h.hwnd.get(), window.scale_factor())),
        _ => None,
    }
}

#[cfg(windows)]
fn stretch(&(hwnd, scale): &(isize, f32), width: Pixels, right: bool) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
    let mut at = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let width = (f32::from(width) * scale).round() as i32;
    // Safety: the system refuses a handle that is gone, and the structure outlives the call.
    unsafe {
        if GetWindowRect(hwnd as _, &mut at) != 0 {
            let left = if right { at.right - width } else { at.left };
            SetWindowPos(hwnd as _, std::ptr::null_mut(), left, at.top, width, at.bottom - at.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn native(_window: &Window) -> Option<()> {
    None
}

#[cfg(not(any(windows, target_os = "macos")))]
fn stretch(_native: &(), _width: Pixels, _right: bool) {}

fn close(cx: &mut App) {
    cx.global_mut::<Overlays>().pill = None;
    let Some((handle, key)) = cx.global_mut::<Overlays>().open.take() else { return };
    // The pill remembers where it was put; the card always opens at the same place.
    if matches!(key, Key::Pill(_)) {
        let bounds = handle.update(cx, |_, window, _| window.bounds()).ok();
        // On the screen it was dragged to, which need not be the main one.
        let screen = bounds.and_then(|b| cx.displays().into_iter().find(|d| d.bounds().contains(&b.center()))).or_else(|| cx.primary_display());
        if let (Some(b), Some((id, a))) = (bounds, screen.map(|d| (d.id(), d.visible_bounds()))) {
            let right = (b.origin.x + b.size.width / 2.) > (a.origin.x + a.size.width / 2.);
            let bottom = (b.origin.y + b.size.height / 2.) > (a.origin.y + a.size.height / 2.);
            let dx = if right { a.right() - b.right() } else { b.origin.x - a.origin.x };
            let dy = if bottom { a.bottom() - b.bottom() } else { b.origin.y - a.origin.y };
            cx.global_mut::<Overlays>().anchor = Some(Anchor { screen: Some(id), right, bottom, dx: f32::from(dx).max(0.), dy: f32::from(dy).max(0.) });
        }
    }
    let _ = handle.update(cx, |_, window, _| window.remove_window());
}

fn size_of(key: Key, cx: &App) -> Size<Pixels> {
    // The text inside grows with the text size of the system, so the window grows by as much.
    let s = match key {
        Key::Pill(mode) => size(px(mode.width(cx) + 2. * SHADOW), px(PILL_HEIGHT + 2. * SHADOW)),
        Key::Card { discarded: true, .. } => size(px(CARD_WIDTH), px(96.)),
        Key::Card { reminder, remember_box, .. } => size(px(CARD_WIDTH), px(174. + if reminder { 28. } else { 0. } + if remember_box { 37. } else { 0. })),
    };
    let scale = f32::from(cx.theme().font_size) / 16.;
    s.map(|side| side * scale)
}

/// The screen a window for `key` opens on.
fn screen_for(key: Key, anchor: Option<Anchor>, cx: &App) -> Option<std::rc::Rc<dyn PlatformDisplay>> {
    let kept = anchor.filter(|_| matches!(key, Key::Pill(_))).and_then(|a| a.screen);
    cx.displays().into_iter().find(|d| Some(d.id()) == kept).or_else(|| cx.primary_display())
}

fn origin_of(key: Key, s: Size<Pixels>, anchor: Option<Anchor>, cx: &App) -> Point<Pixels> {
    // For a test of the way back (development builds): "1700,-20".
    if let Some((x, y)) = std::env::var("NOFORGETTI_PILL_AT").ok().filter(|_| cfg!(debug_assertions) && matches!(key, Key::Pill(_))).and_then(|at| at.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))) {
        return point(px(x), px(y));
    }
    let Some(area) = screen_for(key, anchor, cx).map(|d| d.visible_bounds()) else { return point(px(100.), px(100.)) };
    // Windows: bottom right above the taskbar. The Mac puts its card at the top right under the menu bar.
    let at_top = cfg!(target_os = "macos");
    let a = match key {
        Key::Pill(_) => anchor.unwrap_or(Anchor { screen: None, right: true, bottom: !at_top, dx: MARGIN - SHADOW, dy: MARGIN - SHADOW }),
        Key::Card { .. } => Anchor { screen: None, right: true, bottom: !at_top, dx: MARGIN - 10., dy: MARGIN - 10. },
    };
    let x = if a.right { area.right() - s.width - px(a.dx) } else { area.origin.x + px(a.dx) };
    let y = if a.bottom { area.bottom() - s.height - px(a.dy) } else { area.origin.y + px(a.dy) };
    point(x, y)
}

/// How far a window has to move to lie in `area` with all but its margin for the shadow.
fn way_back(window: Bounds<Pixels>, area: Bounds<Pixels>) -> Point<Pixels> {
    let room = area.dilate(px(SHADOW));
    let along = |from: Pixels, to: Pixels, low: Pixels, high: Pixels| if from < low { low - from } else if to > high { (high - to).max(low - from) } else { px(0.) };
    point(along(window.left(), window.right(), room.left(), room.right()), along(window.top(), window.bottom(), room.top(), room.bottom()))
}

/// Moves the pill back onto the screen it is nearest to, as soon as the mouse lets go of it.
fn bring_back(window: &Window, cx: &App) {
    let here = window.bounds();
    let ways = cx.displays().into_iter().map(|d| way_back(here, d.visible_bounds()));
    let Some(way) = ways.min_by(|a, b| a.magnitude().total_cmp(&b.magnitude())) else { return };
    if way.magnitude() >= 1. && !mouse_is_down() {
        move_by(window, way);
    }
}

#[cfg(target_os = "macos")]
fn mouse_is_down() -> bool {
    objc2_app_kit::NSEvent::pressedMouseButtons() != 0
}

#[cfg(target_os = "macos")]
fn move_by(window: &Window, way: Point<Pixels>) {
    with_native(window, |native| {
        // The Mac counts from the bottom of the screen.
        let mut origin = native.frame().origin;
        origin.x += f64::from(f32::from(way.x));
        origin.y -= f64::from(f32::from(way.y));
        native.setFrameOrigin(origin);
    });
}

#[cfg(windows)]
fn mouse_is_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    // Safety: plain calls. The highest bit says that the button is down now, whichever way round the mouse is set up.
    [VK_LBUTTON, VK_RBUTTON].iter().any(|button| unsafe { GetAsyncKeyState((*button).into()) } < 0)
}

#[cfg(windows)]
fn move_by(window: &Window, way: Point<Pixels>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos};
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(h) = handle.as_raw()
    {
        let (hwnd, scale) = (h.hwnd.get() as _, window.scale_factor());
        let mut at = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // Safety: the handle belongs to this window, the structure outlives the call.
        unsafe {
            if GetWindowRect(hwnd, &mut at) != 0 {
                let step = |way: Pixels| (f32::from(way) * scale).round() as i32;
                SetWindowPos(hwnd, std::ptr::null_mut(), at.left + step(way.x), at.top + step(way.y), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn mouse_is_down() -> bool {
    false
}

#[cfg(not(any(windows, target_os = "macos")))]
fn move_by(_window: &Window, _way: Point<Pixels>) {}

fn open(key: Key, cx: &mut App) {
    let s = size_of(key, cx);
    let origin = origin_of(key, s, cx.global::<Overlays>().anchor, cx);
    let hide = app::model(cx).read(cx).config.recording.hide_in_screen_share;
    // Windows may have switched between light and dark while only the icon was there.
    let appearance = app::model(cx).read(cx).config.general.appearance.clone();
    crate::theme::apply(&appearance, None, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, s))),
        // Windows goes by the scale of this screen, which may be another one than the main screen's. The Mac would count
        // from the corner of it, and needs no telling.
        display_id: if cfg!(windows) { screen_for(key, cx.global::<Overlays>().anchor, cx).map(|d| d.id()) } else { None },
        titlebar: None,
        focus: false,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    cx.global_mut::<Overlays>().opening = true;
    cx.global_mut::<Overlays>().hidden = hide;
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        window.set_window_title(match key {
            Key::Card { .. } => noforgetti_core::i18n::t("Noforgetti card", "Noforgetti Karte"),
            Key::Pill(_) => noforgetti_core::i18n::t("Noforgetti recording", "Noforgetti Aufnahme"),
        });
        if hide {
            crate::capture::exclude(window);
        }
        see_through(window, cx);
        // Its size is part of its shape. The test driver gives every new window that of the main one.
        if window.viewport_size() != s {
            window.resize(s);
        }
        // Card and pill are different views; the window holds either behind one type.
        match key {
            Key::Card { .. } => cx.new(|cx| Root(cx.new(|cx| Card::new(key, cx)).into())),
            Key::Pill(mode) => {
                let pill = cx.new(|cx| Pill::new(mode, window, cx));
                cx.global_mut::<Overlays>().pill = Some(pill.downgrade());
                cx.new(|_| Root(pill.into()))
            }
        }
    });
    cx.spawn(async move |cx| {
        let opened = task.await;
        cx.update(|cx| {
            let again = {
                let o = cx.global_mut::<Overlays>();
                o.opening = false;
                if let Ok((handle, _)) = &opened {
                    o.open = Some((*handle, key));
                }
                std::mem::take(&mut o.dirty)
            };
            if opened.is_err() {
                log::warn!("the card or pill window did not open");
            }
            // The test driver puts every new window where the main one would be.
            if let (true, Ok((handle, _))) = (cfg!(feature = "driver"), &opened) {
                let _ = handle.update(cx, |_, window, _| move_by(window, origin - window.bounds().origin));
            }
            // The state moved on while the window was opening.
            if again || opened.is_err() {
                sync(cx);
            }
        });
    })
    .detach();
}

/// The kit paints every window's root surface in the theme background; behind the round pill and the card with its
/// shadow that showed as a dark rectangle with corners. Take the paint off (right after the window is built, before
/// its first frame) so only the shapes of the views are there.
pub fn see_through(window: &mut Window, cx: &mut App) {
    flatten_frame(window);
    window.defer(cx, |window, cx| {
        if let Some(Some(root)) = window.root::<gpui_kit::base::Root>() {
            root.update(cx, |root, cx| {
                root.style().background = Some(transparent_black().into());
                cx.notify();
            });
        }
    });
}

/// Windows draws its own frame effects around every top-level window, also around ours: a drop shadow along the
/// rectangle of the window and, on Windows 11, clipped corners (8 px). Both belong to a rectangle and show as one
/// around the round pill. Switch them off; the pill and the card bring their own shadow.
#[cfg(windows)]
fn flatten_frame(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute};
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(h) = handle.as_raw()
    {
        let set = |attribute: i32, value: i32| {
            // Safety: the handle belongs to the window being opened; the value outlives the call. Windows 10 does not
            // know the corner attribute and answers with an error, which is fine: it does not round either.
            unsafe { DwmSetWindowAttribute(h.hwnd.get() as _, attribute as u32, (&value as *const i32).cast(), std::mem::size_of::<i32>() as u32) };
        };
        set(DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND);
    }
}

/// macOS gives a window with a title bar, even an invisible one, rounded corners, a fine light line and a shadow of its
/// own: a second frame around the pill and the card. A window without all that is only what we paint.
#[cfg(target_os = "macos")]
fn flatten_frame(window: &Window) {
    use objc2_app_kit::NSWindowStyleMask;
    with_native(window, |native| {
        native.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        native.setHasShadow(false);
    });
    leave_unseen(window);
}

/// For `unseen`: the window is there, but clear as air and no obstacle for the mouse.
#[cfg(target_os = "macos")]
pub fn leave_unseen(window: &Window) {
    if crate::unseen() {
        with_native(window, |native| {
            native.setAlphaValue(0.);
            native.setIgnoresMouseEvents(true);
        });
    }
}

#[cfg(target_os = "macos")]
fn with_native(window: &Window, act: impl FnOnce(&objc2_app_kit::NSWindow)) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::AppKit(h) = handle.as_raw()
    {
        // SAFETY: the view belongs to this window, on the main thread.
        let view: &objc2_app_kit::NSView = unsafe { h.ns_view.cast().as_ref() };
        if let Some(native) = view.window() {
            act(&native);
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn flatten_frame(_window: &Window) {}

// ---- views ----------------------------------------------------------------------------------------------

struct Root(AnyView);

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}


/// "Gespräch erkannt · Teams": the title line of the card.
fn detected_line(call: &Call) -> String {
    match call.active.as_ref().and_then(|a| a.app.clone()) {
        Some(app) => format!("{} · {app}", t("Call detected", "Gespräch erkannt")),
        None => t("Call detected", "Gespräch erkannt").to_string(),
    }
}

pub struct Card {
    key: Key,
    remember: bool,
    hovered: bool,
    copied: Option<Instant>,
    _tick: Task<()>,
}

impl Card {
    fn new(key: Key, cx: &mut Context<Self>) -> Self {
        let call = rec::state(cx);
        cx.observe(&call, |_, _, cx| cx.notify()).detach();
        // Time runs on the card, and without an answer it shrinks into the pill after 20 seconds, unless the
        // mouse rests on it. With the pill switched off there is nothing to shrink into.
        let opened = Instant::now();
        let _tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                let Ok(shrink) = this.update(cx, |card, cx| {
                    cx.notify();
                    matches!(card.key, Key::Card { discarded: false, .. }) && !card.hovered && opened.elapsed() >= Duration::from_secs(rec::CARD_SECONDS)
                }) else {
                    break;
                };
                if shrink && cx.update(|cx| app::model(cx).read(cx).config.recording.show_pill) {
                    cx.update(rec::shrink_card);
                    break;
                }
            }
        });
        Self { key, remember: false, hovered: false, copied: None, _tick }
    }
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let call = rec::state(cx);
        let call = call.read(cx);
        let border = cx.theme().border;
        let surface = cx.theme().popover;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let card = v_flex()
            .size_full()
            .rounded_xl()
            .border_1()
            .border_color(border)
            .bg(surface)
            .text_color(fg)
            // Inside the 10 px margin of the transparent window, so it never ends in a hard edge.
            .shadow(vec![BoxShadow { color: hsla(0., 0., 0., 0.22), offset: point(px(0.), px(2.)), blur_radius: px(7.), spread_radius: px(0.), inset: false }])
            .px_4()
            .py_3()
            .gap_2();
        let outer = div().id("card").size_full().p(px(10.)).on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            this.hovered = *hovered;
            cx.notify();
        }));

        let Some(a) = call.active.as_ref().filter(|_| !matches!(self.key, Key::Card { discarded: true, .. })) else {
            // Discarded: two seconds of reassurance.
            return outer
                .child(card.justify_center().child(Label::new(t("Discarded. Nothing was saved.", "Verworfen. Nichts wurde gespeichert.")).font_semibold()))
                .into_any_element();
        };
        let title: SharedString = a.title.clone().into();
        let reminder = app::model(cx).read(cx).config.privacy.consent_reminder;
        // The title stands right above: naming it again would need a second line, which the card has no room for.
        let remember_label = t("Don't ask again for this title", "Bei diesem Titel nicht mehr fragen");
        let copied = self.copied.is_some_and(|c| c.elapsed() < Duration::from_secs(2));
        outer
            .child(
                card.child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(crate::ui::logo(18.))
                        .child(Label::new(detected_line(call)).text_sm().font_semibold().flex_1().min_w_0().truncate())
                        .child(div().size_2().rounded_full().bg(Brand::recording(cx)))
                        .child(Label::new(if a.receiving { clock(a.seconds()) } else { t("Starting …", "Starte …").to_string() }).text_sm().text_color(muted)),
                )
                .child(Label::new(title).text_base().truncate().pb(px(4.)))
                .when(reminder, |el| el.child(Label::new(t("Does everyone know?", "Wissen alle Bescheid?")).text_sm().text_color(muted)))
                .child(
                    h_flex()
                        .gap_2()
                        .child(Button::new("keep").primary().label(t("Keep", "Behalten")).on_click(cx.listener(|this, _, _, cx| {
                            let remember = this.remember;
                            cx.defer(move |cx| rec::keep(cx, remember));
                        })))
                        .child(Button::new("discard").label(t("Discard", "Verwerfen")).on_click(cx.listener(|this, _, _, cx| {
                            let remember = this.remember;
                            cx.defer(move |cx| rec::discard_from_card(cx, remember));
                        }))),
                )
                .when(!a.stand_in, |el| {
                    el.child(crate::ui::widgets::check("remember", remember_label).py(px(4.)).checked(self.remember).on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.remember = *checked;
                        cx.notify();
                    })))
                })
                .child(h_flex().child(
                    Button::new("chat")
                        .link()
                        .small()
                        .min_h(px(28.))
                        .label(if copied { t("Copied", "Kopiert") } else { t("Copy the notice for the chat", "Hinweis für den Chat kopieren") })
                        .on_click(cx.listener(|this, _, _, cx| {
                            let notice = app::model(cx).read(cx).config.consent_notice();
                            cx.write_to_clipboard(ClipboardItem::new_string(notice));
                            this.copied = Some(Instant::now());
                            cx.notify();
                        })),
                )),
            )
            .into_any_element()
    }
}

pub struct Pill {
    mode: Mode,
    _tick: Task<()>,
}

impl Pill {
    fn new(mode: Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let call = rec::state(cx);
        cx.observe(&call, |_, _, cx| cx.notify()).detach();
        let model = app::model(cx);
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        // The clock moves once a second even when nothing else changes. In between: whether it was dropped where nobody
        // can take hold of it any more, or its screen went away.
        let _tick = cx.spawn_in(window, async move |this, cx| {
            for n in 1u32.. {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let there = this.update_in(cx, |_, window, cx| {
                    bring_back(window, cx);
                    if n.is_multiple_of(4) {
                        cx.notify();
                    }
                });
                if there.is_err() {
                    break;
                }
            }
        });
        Self { mode, _tick }
    }
}

/// A small round button on the pill: an icon, a name for the screen reader and the driver.
fn pill_button(id: &'static str, icon: impl Into<Icon>, label: &'static str, cx: &App, on: impl Fn(&mut App) + 'static) -> impl IntoElement {
    let style = ButtonCustomVariant::new(cx).foreground(rgb(PILL_TEXT).into()).hover(rgba(0xFFFFFF1F).into()).active(rgba(0xFFFFFF33).into());
    Button::new(id)
        .custom(style)
        .icon(icon.into().small())
        .rounded_full()
        .compact()
        .min_w(px(PILL_BUTTON))
        .min_h(px(PILL_BUTTON))
        .when(cfg!(target_os = "macos"), |b| b.w(px(PILL_BUTTON)).h(px(PILL_BUTTON)).p_0())
        .accessibility_label(label)
        .tooltip(label)
        .on_click(move |_, _, cx| on(cx))
}

impl Render for Pill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let call = rec::state(cx);
        let call = call.read(cx);
        let white: Hsla = rgb(PILL_TEXT).into();
        let red: Hsla = rgb(PILL_RED).into();
        let amber: Hsla = rgb(PILL_AMBER).into();
        let lime: Hsla = rgb(PILL_LIME).into();
        let dim: Hsla = rgb(PILL_DIM).into();
        let mode = self.mode;
        // Round at the left and right whatever the height; a soft shadow below, like a system HUD.
        let shell = h_flex()
            // Everything but the buttons takes hold of it: whatever part of it can be seen brings it back. "Note ready" is
            // one large button and stays where it is.
            .when(mode != Mode::Done, |el| {
                el.window_control_area(WindowControlArea::Drag)
                    // The Mac knows no such area in a window without a title bar.
                    .when(cfg!(target_os = "macos"), |el| el.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()))
            })
            .size_full()
            .items_center()
            .gap(px(PILL_GAP))
            .pl(px(PILL_LEFT))
            .pr(px(PILL_RIGHT))
            .rounded_full()
            .bg(rgb(PILL_SURFACE))
            .border_1()
            .border_color(if matches!(mode, Mode::Warning { .. }) { amber.opacity(0.7) } else { rgb(PILL_BORDER).into() })
            .shadow(vec![
                // Small enough to fade out inside the window's margin (`SHADOW`): a shadow cut off at the window's edge
                // shows as a faint rectangle around the pill.
                BoxShadow { color: hsla(0., 0., 0., 0.30), offset: point(px(0.), px(2.)), blur_radius: px(6.), spread_radius: px(0.), inset: false },
                BoxShadow { color: hsla(0., 0., 0., 0.20), offset: point(px(0.), px(1.)), blur_radius: px(2.), spread_radius: px(0.), inset: false },
            ])
            .text_color(white);
        // A small dot with a faint halo: calm, and still clearly a status.
        let dot = |color: Hsla| {
            div().size(px(14.)).flex_none().rounded_full().bg(color.opacity(0.18)).flex().items_center().justify_center().child(div().size(px(8.)).rounded_full().bg(color))
        };
        let text = |s: SharedString, color: Hsla| div().flex_1().min_w_0().overflow_hidden().child(Label::new(s).text_sm().text_color(color).truncate());
        let a = call.active.as_ref();
        let job = if let After::Writing { job, .. } = &call.after { Some(*job) } else { None };
        let secs = a.map_or(0, |a| a.seconds());
        let title: SharedString = a.map(|a| a.title.clone()).unwrap_or_default().into();
        let time = |s: u64| Label::new(clock(s)).text_sm().font_semibold().text_color(white).flex_none();

        // It covers the area that moves the window, or a click would never reach the buttons.
        let group = |buttons: Vec<AnyElement>| h_flex().flex_none().gap(px(BETWEEN_BUTTONS)).occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).children(buttons);
        let body = match mode {
            Mode::Asking { .. } => shell
                .child(dot(red))
                .child(time(secs))
                .child(text(keep_question().into(), white))
                .child(group(vec![
                    pill_button("keep", IconName::Check, t("Keep", "Behalten"), cx, |cx| rec::keep(cx, false)).into_any_element(),
                    pill_button("discard", Lucide::Trash, t("Discard", "Verwerfen"), cx, rec::discard_from_pill).into_any_element(),
                ]))
                .into_any_element(),
            Mode::Starting => shell
                .child(dot(amber))
                .child(text(format!("{} {}", t("Starting …", "Starte …"), title).into(), white))
                .child(group(vec![pill_button("stop", crate::filled("square"), t("Stop", "Stopp"), cx, rec::stop).into_any_element()]))
                .into_any_element(),
            Mode::Running | Mode::Warning { .. } => {
                let warn = if let Mode::Warning { text, .. } = mode { Some(text) } else { None };
                let without_me = a.is_some_and(|a| a.without_me);
                let label: SharedString = warn.or(without_me.then(|| t("Only the others", "Nur die anderen"))).map_or(title, Into::into);
                shell
                    .child(dot(if warn.is_some() { amber } else { red }))
                    .child(time(secs))
                    .child(text(label, if warn.is_some() || without_me { amber } else { dim }))
                    .child(group(vec![
                        pill_button("notes", IconName::FileText, t("Take notes", "Notizen machen"), cx, |cx| {
                            app::model(cx).update(cx, |m, cx| m.go(app::Route::Live, cx));
                            crate::open_main(cx);
                        })
                        .into_any_element(),
                        pill_button("microphone", if without_me { Icon::new(Lucide::MicOff).text_color(amber) } else { Icon::new(Lucide::Mic) }, rec::microphone_label(without_me), cx, rec::microphone_off_or_on).into_any_element(),
                        pill_button("pause", crate::filled("pause"), t("Pause", "Pause"), cx, rec::pause_or_resume).into_any_element(),
                        pill_button("stop", crate::filled("square"), t("Stop", "Stopp"), cx, rec::stop).into_any_element(),
                    ]))
                    .into_any_element()
            }
            Mode::Paused { .. } => shell
                .child(dot(amber))
                .child(text(paused(&clock(secs)).into(), white))
                .child(group(vec![
                    pill_button("resume", crate::filled("play"), t("Resume", "Weiter"), cx, rec::pause_or_resume).into_any_element(),
                    pill_button("stop", crate::filled("square"), t("Stop", "Stopp"), cx, rec::stop).into_any_element(),
                ]))
                .into_any_element(),
            Mode::Writing => shell
                // It turns as long as something is being done, also while the percentage stays the same for a while.
                .child(Spinner::new().icon(IconName::LoaderCircle).with_size(px(PILL_ICON)).color(white).ease(|t| t))
                .child(text(writing(job.and_then(|job| written(cx, Some(job)))).into(), white))
                // A long call takes its time, and nobody needs to look at this meanwhile. "Note ready" comes all the same.
                .child(group(vec![pill_button("hide", IconName::Minus, t("Hide", "Ausblenden"), cx, rec::dismiss_pill).into_any_element()]))
                .into_any_element(),
            Mode::Done => {
                let (path, title) = match &call.after {
                    After::Done { note, title, .. } => (Some(note.clone()), title.clone()),
                    _ => (None, String::new()),
                };
                let _ = title;
                let open = move |cx: &mut App| {
                    if let Some(path) = path.clone() {
                        app::model(cx).update(cx, |m, cx| m.open_note(path, app::Route::History, cx));
                        crate::open_main(cx);
                    }
                };
                let style = ButtonCustomVariant::new(cx).foreground(lime).hover(rgba(0xFFFFFF1F).into()).active(rgba(0xFFFFFF33).into());
                shell
                    .id("done")
                    .cursor_pointer()
                    .child(Icon::new(IconName::Check).small().text_color(lime))
                    .child(text(t("Note ready", "Notiz fertig").into(), white))
                    // A click anywhere opens the note; this is the button for the keyboard and screen readers.
                    .child(
                        Button::new("open")
                            .custom(style)
                            .compact()
                            .rounded_full()
                            .px_2()
                            .h(px(PILL_BUTTON))
                            .child(Label::new(t("Open", "Öffnen")).text_sm().font_semibold().text_color(lime))
                            .accessibility_label(t("Note ready. Open", "Notiz fertig. Öffnen"))
                            .on_click({
                                let open = open.clone();
                                move |_, _, cx| open(cx)
                            }),
                    )
                    .on_click(move |_, _, cx| open(cx))
                    .into_any_element()
            }
        };
        // The window is transparent and a little larger than the pill, so the shadow has room.
        div().size_full().p(px(SHADOW)).child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::way_back;
    use gpui_kit::{Bounds, point, px, size};

    #[test]
    fn the_pill_comes_back_from_beyond_every_edge() {
        let area = Bounds::new(point(px(0.), px(34.)), size(px(1728.), px(1021.)));
        let pill = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(290.), px(52.)));
        for (x, y) in [(1600., 5.), (-250., 500.), (400., 1090.), (5000., -900.), (-300., 2000.)] {
            let way = way_back(pill(x, y), area);
            let back = pill(x + f32::from(way.x), y + f32::from(way.y));
            assert!(way.magnitude() > 0. && way_back(back, area).magnitude() == 0., "{x} {y}: {back:?}");
        }
        // Where it opens, with its shadow in the margin, it stays.
        assert_eq!(way_back(pill(1728. - 290. - 6., 40.), area).magnitude(), 0.);
        assert_eq!(way_back(pill(-10., 24.), area).magnitude(), 0.);
        // A screen narrower than the pill shows its beginning.
        assert_eq!(way_back(pill(50., 50.), Bounds::new(point(px(0.), px(0.)), size(px(200.), px(400.)))).x, px(-60.));
    }
}
