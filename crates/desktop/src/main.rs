//! Noforgetti desktop app: tray icon, main window, recording card and pill. Records calls as two tracks and
//! turns them into notes on this computer.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod capture;
mod calendar;
mod cli;
mod hotkeys;
mod install;
mod instance;
#[cfg(target_os = "macos")]
mod mac;
mod notify;
mod offline;
mod overlay;
mod clipboard;
mod player;
mod recording;
mod shell;
mod theme;
mod tray;
#[cfg(windows)]
mod tray_menu;
mod ui;
mod update;

use gpui_kit::*;
use noforgetti_core::config::{Config, WindowPlace};
use std::time::Duration;

fn main() {
    noforgetti_core::logging::init();
    noforgetti_core::feedback::install_panic_hook();
    let mut config = Config::load();
    noforgetti_core::i18n::set_language(&config.general.language);
    noforgetti_core::transcript::set_my_name(&config.general.name);
    // Before anything that could go online, command-line runs (`--update`, `--mcp`) included.
    noforgetti_core::http::set_offline(config.privacy.offline);
    log::info!("Noforgetti {} starting", env!("CARGO_PKG_VERSION"));

    let args: Vec<String> = std::env::args().collect();
    // An AI assistant talks to us over stdin and stdout; no window, no single-instance check.
    if args.iter().any(|a| a == "--mcp") {
        if let Err(e) = noforgetti_core::mcp::serve(std::io::stdin().lock(), std::io::stdout()) {
            log::warn!("mcp: {e}");
        }
        return;
    }
    // Install, uninstall and update from the command line, and the offer when a downloaded exe is started.
    if let Some(code) = install::handle_args(&args).or_else(|| update::run_cli(&args)).or_else(|| offline::package_from_command_line(&args)).or_else(|| cli::run(&args)) {
        std::process::exit(code);
    }
    if install::hand_over(&args) || install::offer_install(&args) {
        return;
    }
    offline::first_start(&mut config);
    noforgetti_core::http::set_offline(config.privacy.offline);
    let tray_only = args.iter().any(|a| a == "--tray");
    if args.iter().any(|a| a == "--take-over") {
        if !install::take_over() {
            return;
        }
    } else if tray_only && install::for_everyone() && !config.general.autostart {
        // Installed for everyone, Windows starts it for everyone, also for those who do not want that.
        return;
    }
    // A second start hands over to the running app and ends here.
    let Some(requests) = instance::claim(&instance::Request::from_args(&args)) else { return };
    install::retire_own_copy();
    // A crash report from the last run goes out now if the user agreed, otherwise it is dropped.
    {
        let config = config.clone();
        std::thread::spawn(move || noforgetti_core::feedback::send_pending(&config));
    }
    let first_request = instance::Request::from_args(&args);

    let auto_record = arg_value("--auto-record").and_then(|v| v.parse::<u64>().ok());

    let application = gpui_kit::application().with_assets(AppAssets);
    // The Finder hands over files, and says when the app is opened that runs already, in its own ways.
    #[cfg(target_os = "macos")]
    let (application, opened) = {
        let (tx, opened) = async_channel::unbounded();
        application.on_open_urls(move |urls| {
            let files = mac::files(&urls);
            if !files.is_empty() {
                let _ = tx.send_blocking(instance::Request::Open(files));
            }
        });
        application.on_reopen(open_main);
        // Without a place in the Dock until the window opens.
        (application.with_windowing(WindowingRequest::Headless), opened)
    };
    application.run(move |cx: &mut App| {
        // Before the first window measures its text.
        if let Err(e) = cx.text_system().add_fonts(noforgetti_core::export::TYPEFACE_FILES.map(std::borrow::Cow::Borrowed).to_vec()) {
            log::warn!("the app's typeface could not be loaded, the system's is used: {e:#}");
        }
        gpui_kit::init(cx);
        #[cfg(target_os = "macos")]
        {
            mac::init(cx);
            cx.spawn(async move |cx| {
                while let Ok(request) = opened.recv().await {
                    cx.update(|cx| handle(request, cx));
                }
            })
            .detach();
        }
        // Enter in a dialog presses the button that has the focus. The kit's own rule confirms whatever is focused, so
        // Enter on "Cancel" deleted.
        cx.bind_keys([KeyBinding::new("enter", NoAction, Some("Dialog"))]);
        // For pictures: menus are windows of their own otherwise, and those cannot be taken while the screen is locked.
        #[cfg(feature = "driver")]
        gpui_kit::base::set_popups_beyond_window(std::env::var_os("NOFORGETTI_MENUS_INSIDE").is_none(), cx);
        // Tooltips name icon buttons ("Kopieren", "Mehr"): they show the moment the pointer is on one, not half a
        // second later.
        gpui_kit::base::TooltipDefaults::default().with_show_delay(std::time::Duration::ZERO).install(cx);
        // A tray app lives on when its window closes; it quits from the menu at the icon.
        cx.set_quit_mode(QuitMode::Explicit);
        theme::apply(&config.general.appearance, None, cx);
        let start_route = arg_value("--route").and_then(|r| app::Route::parse(&r));
        noforgetti_core::http::set_offline(config.privacy.offline);
        // The pipeline runs on its own thread; its events come to the UI through a channel.
        let shared = std::sync::Arc::new(std::sync::Mutex::new(config.clone()));
        let (events_tx, events_rx) = async_channel::unbounded();
        let pipeline = noforgetti_core::pipeline::Pipeline::start(shared.clone(), move |e| {
            let _ = events_tx.send_blocking(e);
        });
        let model = cx.new(|cx| {
            let mut m = app::Model::new(config, pipeline, shared);
            m.open_history(cx);
            if let Some(r) = start_route {
                m.route = r;
            }
            m
        });
        cx.set_global(app::Shared(model.clone()));
        {
            let model = model.clone();
            cx.spawn(async move |cx| {
                while let Ok(event) = events_rx.recv().await {
                    cx.update(|cx| model.update(cx, |m, cx| m.on_event(event, cx)));
                }
            })
            .detach();
        }
        recording::init(cx);
        shell::init(cx);
        ui::onboarding::init(cx);
        calendar::setup(cx);
        update::setup(cx);
        // Appearance and autostart changes made in the settings apply at once.
        let mut autostart_was = model.read(cx).config.general.autostart;
        #[cfg(target_os = "macos")]
        let mut language_was = model.read(cx).config.general.language.clone();
        cx.observe(&model, move |m, cx| {
            let autostart = m.read(cx).config.general.autostart;
            if autostart != autostart_was {
                autostart_was = autostart;
                autostart::changed(autostart);
            }
            #[cfg(target_os = "macos")]
            if m.read(cx).config.general.language != language_was {
                language_was = m.read(cx).config.general.language.clone();
                mac::set_menus(cx);
            }
            let appearance = m.read(cx).config.general.appearance.clone();
            let mode_now = gpui_kit::component::Theme::global(cx).mode;
            let wanted_dark = match appearance.as_str() {
                "Light" => false,
                "Dark" => true,
                _ => matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
            };
            if mode_now.is_dark() != wanted_dark {
                theme::apply(&appearance, None, cx);
            }
        })
        .detach();
        if let Err(e) = tray::setup(cx) {
            log::warn!("tray: {e:#}");
        }
        {
            let c = &model.read(cx).config;
            let (rec, dis, autostart) = (c.recording.hotkey_record.clone(), c.recording.hotkey_discard.clone(), c.general.autostart);
            hotkeys::setup(&rec, &dis, cx);
            autostart::apply(autostart);
        }
        // Later starts of the app (Start menu, double-click on a file) arrive here.
        cx.spawn(async move |cx| {
            while let Ok(req) = requests.recv().await {
                cx.update(|cx| handle(req, cx));
            }
        })
        .detach();
        if let instance::Request::Open(_) = first_request {
            handle(first_request, cx);
        }
        if tray_only {
            rest_in(Duration::from_secs(60), cx);
        } else {
            open_main(cx);
        }
        if model.read(cx).config.damaged {
            use noforgetti_core::i18n::t;
            let title = t("Some settings are at their default again", "Einige Einstellungen sind wieder auf Standard");
            let file = noforgetti_core::paths::settings_file().with_extension("json.broken");
            let text = format!("{} {}", t("The settings file was damaged. It is kept as", "Die Datei mit den Einstellungen war beschädigt. Sie liegt noch hier:"), file.display());
            model.update(cx, |m, _| m.say(app::Tone::Warning, format!("{title}. {text}")));
            notify::system(cx, "nf:history", title, &text);
        }
        // For screenshots and tests: `--route feedback` opens the feedback form.
        if arg_value("--route").as_deref() == Some("feedback") {
            ui::feedback::open(cx);
        }
        // A watched folder (Settings → General) is looked at every 30 seconds.
        cx.spawn(async move |cx| loop {
            cx.background_executor().timer(Duration::from_secs(30)).await;
            cx.update(|cx| app::model(cx).update(cx, |m, cx| m.check_watched_folder(cx)));
        })
        .detach();
        if let Some(secs) = auto_record {
            // For unattended tests: record, stop after `secs`, transcribe.
            recording::toggle(cx);
            cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_secs(secs)).await;
                cx.update(recording::toggle);
            })
            .detach();
        }
    });
}

fn handle(req: instance::Request, cx: &mut App) {
    match req {
        instance::Request::Show => open_main(cx),
        instance::Request::Rest => {}
        instance::Request::Quit => update::quit_if_idle(cx),
        // The command line (`--start-recording` and the like). A start while recording and a stop without one do nothing.
        instance::Request::StartRecording => recording::start(cx),
        instance::Request::StopRecording => recording::stop(cx),
        instance::Request::ToggleRecording => recording::toggle(cx),
        instance::Request::ShowLive => {
            if recording::read(cx, |c| c.active.is_some()) {
                app::model(cx).update(cx, |m, cx| m.go(app::Route::Live, cx));
            }
            open_main(cx);
        }
        instance::Request::Open(files) => {
            let (licences, media): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| {
                f.extension().is_some_and(|e| e.eq_ignore_ascii_case("nflicense") || e.eq_ignore_ascii_case("json"))
            });
            for file in licences {
                ui::load_license(&file, cx);
            }
            if !media.is_empty() {
                app::model(cx).update(cx, |m, cx| m.transcribe_files(media, cx));
            }
            open_main(cx);
        }
    }
}

fn arg_value(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

// The kit's default icons plus the few of the full catalogue the sidebar and menus use.
gpui_kit::assets::icon_assets!(ExtraIcons, [
    Zap, Sparkles, MessageSquare, Keyboard, Timer, Headphones, AudioLines, Power, WifiOff, Cloud, Bug, KeyRound, BellRing,
    FlaskConical, ScrollText, FileCog, Scale, Library, Languages, Users, UserRound, Tags, Plug, LayoutTemplate, FileUp, Square,
    FolderInput, Pencil, Lock, CalendarDays, Quote, Captions, ShieldCheck, BadgeCheck, MessageCircleQuestionMark, Download, ClipboardCopy,
    Trash, AppWindow, Circle, Mic, MicOff, ArrowUpToLine, ArrowDownToLine, Heading, Bold, List, ListTodo, FileX, FolderPlus
]);

struct AppAssets;

/// The app's mark as a menu icon: the four bars of the logo, drawn in the text colour like the other icons.
pub const MARK_ICON: &str = "icons/noforgetti-mark.svg";
const MARK_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="4.4" y="7.5" width="2.4" height="9" rx="1.2"/><rect x="8.6" y="4.2" width="2.4" height="15.6" rx="1.2"/><rect x="13" y="2" width="2.4" height="20" rx="1.2"/><rect x="17.2" y="7.5" width="2.4" height="9" rx="1.2"/></svg>"#;

/// The corner of a Windows 11 screen: the cursor opens the hidden icons with the arrow beside the clock and drags the
/// Noforgetti icon down into the bar. One for a dark and one for a light taskbar, each with the icon as it is drawn
/// there. Shown by the setup's "put the icon at the bottom right".
pub const TRAY_PIN_DARK: &str = "images/tray-pin-dark.gif";
pub const TRAY_PIN_LIGHT: &str = "images/tray-pin-light.gif";

/// A filled icon, as play, pause and stop are on every player: the one of the library with its inside in the same colour.
pub fn filled(name: &str) -> gpui_kit::component::Icon {
    gpui_kit::component::Icon::empty().path(format!("filled/{name}.svg"))
}

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some(name) = path.strip_prefix("filled/") {
            let outline = self.load(&format!("icons/{name}"))?;
            return Ok(outline.map(|svg| String::from_utf8_lossy(&svg).replace("fill=\"none\"", "fill=\"currentColor\"").into_bytes().into()));
        }
        match path {
            MARK_ICON => return Ok(Some(std::borrow::Cow::Borrowed(MARK_SVG.as_bytes()))),
            TRAY_PIN_DARK => return Ok(Some(std::borrow::Cow::Borrowed(include_bytes!("../assets/tray-pin-dark.gif")))),
            TRAY_PIN_LIGHT => return Ok(Some(std::borrow::Cow::Borrowed(include_bytes!("../assets/tray-pin-light.gif")))),
            _ => {}
        }
        gpui_kit::assets::Assets.load(path).or_else(|_| ExtraIcons.load(path))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut all = gpui_kit::assets::Assets.list(path)?;
        all.extend(ExtraIcons.list(path)?);
        Ok(all)
    }
}

#[cfg(test)]
mod icons {
    use super::AppAssets;
    use gpui_kit::AssetSource as _;

    /// A symbol that is used but not carried draws nothing: a button without a sign, and no error anywhere.
    #[test]
    fn every_icon_the_code_names_is_carried() {
        fn sources(dir: &std::path::Path, out: &mut String) {
            for path in std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.path()) {
                if path.is_dir() {
                    sources(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push_str(&std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut code = String::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut code);
        // "MicOff" is icons/mic-off.svg.
        let file = |name: &str| {
            let mut kebab = String::new();
            for (i, c) in name.char_indices() {
                if i > 0 && (c.is_uppercase() || c.is_ascii_digit()) {
                    kebab.push('-');
                }
                kebab.extend(c.to_lowercase());
            }
            format!("icons/{kebab}.svg")
        };
        let mut named = std::collections::BTreeSet::new();
        for mark in ["Lucide::", "IconName::"] {
            for (at, _) in code.match_indices(mark) {
                let name: String = code[at + mark.len()..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                if name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    named.insert(name);
                }
            }
        }
        let missing: Vec<_> = named.iter().filter(|name| !matches!(AppAssets.load(&file(name)), Ok(Some(_)))).collect();
        assert!(named.len() > 30 && missing.is_empty(), "not in the list of icons: {missing:?}");
    }
}

struct MainWindow(Option<AnyWindowHandle>);

static OPENING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The main window, if it is open.
pub fn main_window(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<MainWindow>().and_then(|w| w.0).filter(|h| cx.windows().contains(h))
}
impl Global for MainWindow {}

/// Whether a test runs beside somebody who works on this computer: its windows and its icon are there for the test driver
/// and for nobody else. Never in a release.
pub fn unseen() -> bool {
    cfg!(any(feature = "driver", debug_assertions)) && std::env::var_os("NOFORGETTI_UNSEEN").is_some_and(|v| v == "1")
}

/// For pictures: shows a window as on a screen of another scale, "2" for 200 %, and says so the way Windows does when a
/// window is dragged there. The computer's own screens stay as they are.
#[cfg(all(windows, feature = "driver"))]
pub fn as_at_another_scale(window: &Window, cx: &App) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOSENDCHANGING, SWP_NOZORDER, SendMessageW, SetWindowPos, WM_DPICHANGED};
    let Some(scale) = std::env::var("NOFORGETTI_SCALE").ok().and_then(|scale| scale.parse::<f32>().ok()) else { return };
    let Some((handle, _)) = overlay::native(window) else { return };
    let inside = window.viewport_size();
    cx.spawn(async move |cx| {
        // Tools that put new windows where the last one was have done so by then.
        cx.background_executor().timer(Duration::from_secs(1)).await;
        let larger = |side: Pixels| (f32::from(side) * scale).round() as i32;
        let dpi = (scale * 96.).round() as usize;
        let (mut at, mut client) = (RECT { left: 0, top: 0, right: 0, bottom: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
        // Safety: the system refuses a handle that is gone, and the structures outlive the calls.
        unsafe {
            if GetWindowRect(handle as _, &mut at) == 0 {
                return;
            }
            SendMessageW(handle as _, WM_DPICHANGED, dpi | dpi << 16, &raw const at as isize);
            GetWindowRect(handle as _, &mut at);
            GetClientRect(handle as _, &mut client);
            let (width, height) = (larger(inside.width) + at.right - at.left - client.right, larger(inside.height) + at.bottom - at.top - client.bottom);
            // Without asking the window, or Windows keeps it from growing larger than the screens.
            SetWindowPos(handle as _, std::ptr::null_mut(), at.left, at.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING);
        }
    })
    .detach();
}

/// Brings the window forward, or opens it. The view stays where it was: a click on the icon never takes
/// away an open note or settings page.
pub fn open_main(cx: &mut App) {
    if let Some(h) = cx.try_global::<MainWindow>().and_then(|w| w.0) {
        if cx.windows().contains(&h) {
            let _ = h.update(cx, |_, window, _| window.activate_window());
            #[cfg(target_os = "macos")]
            cx.activate(!unseen());
            return;
        }
    }
    // A second call while the window is still opening (start plus a request) must not open a second one.
    if OPENING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::show_in_dock(true, cx);
    let place = app::model(cx).read(cx).config.general.window;
    // The window draws its own title bar (the sidebar and the page reach to the top, the caption buttons sit on them).
    let options = WindowOptions {
        window_bounds: Some(bounds(place, cx)),
        window_min_size: Some(size(px(640.), px(440.))),
        // The Mac's round buttons in the middle of our title bar, which is a little higher than usual.
        titlebar: Some(TitlebarOptions { traffic_light_position: Some(point(px(13.), px(13.))), ..gpui_kit::component::TitleBar::title_bar_options() }),
        ..gpui_kit::component::TitleBar::window_options()
    };
    let task = gpui_kit::open_window(options, cx, |window, cx| {
        // It closes to the tray, the app keeps running.
        window.on_window_should_close(cx, |window, cx| {
            closing(window, cx);
            true
        });
        #[cfg(target_os = "macos")]
        overlay::leave_unseen(window);
        #[cfg(all(windows, feature = "driver"))]
        as_at_another_scale(window, cx);
        cx.new(|cx| ui::MainView::new(window, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok((h, _)) = task.await {
            cx.update(|cx| {
                cx.set_global(MainWindow(Some(h)));
                #[cfg(target_os = "macos")]
                cx.activate(!unseen());
            });
        }
        OPENING.store(false, std::sync::atomic::Ordering::SeqCst);
    })
    .detach();
}

/// Closes the main window from the keyboard or a menu, as its own button does.
#[cfg(target_os = "macos")]
pub fn close_main(window: &mut Window, cx: &mut App) {
    closing(window, cx);
    window.remove_window();
}

/// Remembers size and place of the main window, which closes to the tray.
fn closing(window: &mut Window, cx: &mut App) {
    let b = window.window_bounds();
    let (maximized, r) = match b {
        WindowBounds::Maximized(r) | WindowBounds::Fullscreen(r) => (true, r),
        WindowBounds::Windowed(r) => (false, r),
    };
    notify::first_close(cx);
    let place = WindowPlace { x: r.origin.x.into(), y: r.origin.y.into(), width: r.size.width.into(), height: r.size.height.into(), maximized, rule: WindowPlace::RULE };
    app::model(cx).update(cx, |m, cx| {
        m.stop_sound_check();
        m.leave_onboarding(cx);
        m.set(cx, |c| c.general.window = Some(place));
    });
    rest_in(Duration::from_secs(10), cx);
    #[cfg(target_os = "macos")]
    mac::show_in_dock(false, cx);
}

/// Without a window the app only waits for the next call: what the window needed is given back.
pub fn rest_in(time: Duration, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(time).await;
        if cx.update(|cx| cx.windows().is_empty()) && !noforgetti_core::recorder::running() {
            noforgetti_core::hardware::rest();
        }
    })
    .detach();
}

/// `r` made to fit the screen `a`: never larger, and moved so that all of it (above all the title bar) is on it. A
/// window sized on a big monitor otherwise opens on the laptop with its buttons out of reach.
fn inside(r: Bounds<Pixels>, a: Bounds<Pixels>) -> Bounds<Pixels> {
    // Windows' invisible resize borders reach a few pixels over the edge of a snapped window; that is not "outside".
    let slack = px(12.);
    let s = size(r.size.width.min(a.size.width + slack * 2.), r.size.height.min(a.size.height + slack));
    let x = r.origin.x.min(a.right() + slack - s.width).max(a.origin.x - slack);
    let y = r.origin.y.min(a.bottom() + slack - s.height).max(a.origin.y);
    Bounds::new(point(x, y), s)
}

#[cfg(all(test, windows))]
mod bare_windows {
    /// What the program itself links, read from its header in memory. If Windows lacks one of these files, not even an error
    /// message of ours appears.
    fn linked() -> Vec<String> {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *const u8;
        }
        unsafe {
            let base = GetModuleHandleW(std::ptr::null());
            let number = |at: usize| base.add(at).cast::<u32>().read_unaligned() as usize;
            // PE32+: the import table is the second entry of the data directory, 0x90 behind the signature.
            let mut entry = number(number(0x3c) + 0x90);
            let mut names = Vec::new();
            while number(entry + 12) != 0 {
                names.push(std::ffi::CStr::from_ptr(base.add(number(entry + 12)).cast()).to_string_lossy().to_lowercase());
                entry += 20;
            }
            names
        }
    }

    #[test]
    fn starts_on_a_fresh_windows_and_on_windows_n() {
        let linked = linked();
        assert!(linked.iter().any(|n| n == "kernel32.dll"), "{linked:?}");
        // The C++ runtime comes with other programs, Media Foundation is left out of Windows N.
        let extra: Vec<_> = linked.iter().filter(|n| ["vcruntime", "msvcp", "concrt", "vcomp", "mf"].iter().any(|p| n.starts_with(p))).collect();
        assert!(extra.is_empty(), "{extra:?}");
    }
}

#[cfg(test)]
mod window_place {
    use super::inside;
    use gpui_kit::{Bounds, Pixels, point, px, size};

    #[test]
    fn a_kept_window_fits_the_screen_it_opens_on() {
        let b = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        let laptop = b(0., 0., 1280., 720.);
        let fits = |r: Bounds<Pixels>| r.origin.y >= px(0.) && r.right() <= px(1292.) && r.bottom() <= px(732.) && r.origin.x >= px(-12.);
        assert!(fits(inside(b(100., 100., 2400., 1500.), laptop)), "from a large monitor");
        assert!(fits(inside(b(1200., 600., 900., 600.), laptop)), "only a corner was left on it");
        assert_eq!(inside(b(100., 50., 900., 600.), laptop), b(100., 50., 900., 600.), "a window that fits stays");
    }
}

/// First start: about 62 × 72 % of the work area, at least 960 × 640, at most 1200 × 820, and 24 px of air on each
/// side, centred; the size calm desktop apps open at. After that the last size and place, if that place is still
/// on a screen and was saved under the current rule.
fn bounds(place: Option<WindowPlace>, cx: &App) -> WindowBounds {
    let area = cx.primary_display().map(|d| d.visible_bounds());
    log::info!("window place {place:?}, work area {area:?}");
    if let Some(p) = place.filter(|p| p.rule >= WindowPlace::RULE) {
        let r = Bounds::new(point(px(p.x), px(p.y)), size(px(p.width), px(p.height)));
        // Any screen still connected counts, not only the main one: a window kept on the second screen stays there.
        let shared = |a: &Bounds<Pixels>| {
            let i = a.intersect(&r);
            f32::from(i.size.width).max(0.) * f32::from(i.size.height).max(0.)
        };
        let screens = cx.displays().into_iter().map(|d| d.visible_bounds()).filter(|a| a.intersects(&r));
        if let Some(a) = screens.max_by(|a, b| shared(a).total_cmp(&shared(b))) {
            let r = inside(r, a);
            return if p.maximized { WindowBounds::Maximized(r) } else { WindowBounds::Windowed(r) };
        }
    }
    let Some(a) = area else { return WindowBounds::centered(None, size(px(1100.), px(760.)), cx) };
    let fit = |room: Pixels, share: f32, min: f32, max: f32| (room - px(48.)).min(px((f32::from(room) * share).clamp(min, max)));
    let s = size(fit(a.size.width, 0.62, 960., 1200.), fit(a.size.height, 0.72, 640., 820.));
    WindowBounds::Windowed(Bounds::new(point(a.origin.x + (a.size.width - s.width) / 2., a.origin.y + (a.size.height - s.height) / 2.), s))
}
