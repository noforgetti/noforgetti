//! The main window: its own title bar across the top, the sidebar on the left, the current view on the right.

pub mod about;
pub mod ask;
pub mod chrome;
pub mod feedback;
pub mod history;
pub mod job;
pub mod license;
pub mod live;
pub mod note;
pub mod note_doc;
pub mod onboarding;
pub mod palette;
pub mod project;
pub mod rich;
pub mod rich_field;
pub mod settings;
pub mod settings_speech;
pub mod settings_state;
pub mod settings_summary;
pub mod widgets;

use crate::app::{self, Model, Route};
use crate::recording as rec;
use crate::theme::{Brand, scaled};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::sidebar::SidebarMenuItem;
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::i18n::t;
use crate::shell;

/// Marks the in-window messages, so one with the same text replaces the other.
struct Toast;

pub struct MainView {
    model: Entity<Model>,
    search: Entity<InputState>,
    /// The note and "Fragen" pages keep their state (inputs, jobs) while one looks at something else.
    note: Option<Entity<note::NoteView>>,
    ask: Option<Entity<ask::AskView>>,
    live: Entity<live::LiveView>,
    /// The search field of the settings sidebar.
    settings_search: Entity<InputState>,
    /// Holds the window's key context, so its shortcuts work wherever the focus is inside it.
    focus: FocusHandle,
    /// The window title last set (taskbar, screen readers): "Noforgetti", or the open note's.
    title: SharedString,
    /// The last in-window message, for screen readers.
    toast_said: String,
    /// The language the fields' hints were made in.
    german: bool,
    _subs: Vec<Subscription>,
}

impl MainView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let model = app::model(cx);
        // The list is still filtered by what was typed before the window was closed.
        let query = model.read(cx).query.clone();
        let search = cx.new(|cx| InputState::new(window, cx).default_value(query).placeholder(t("Search conversations", "Gespräche durchsuchen")));
        let settings_search = cx.new(|cx| InputState::new(window, cx).placeholder(t("Search settings", "Einstellung suchen")));
        let focus = cx.focus_handle();
        // The history list is one Tab stop; the arrow keys move inside it.
        let list_focus = cx.focus_handle().tab_stop(true);
        let first_row = cx.on_focus(&list_focus, window, |this, window, cx| {
            // Reached with Tab: a row is chosen at once, so it is clear where one is.
            if window.last_input_was_keyboard() && this.model.read(cx).selected_note().is_none() {
                this.model.update(cx, |m, cx| m.select_step(shell::Step::First, cx));
            }
        });
        model.update(cx, |m, _| m.shell.list_focus = Some(list_focus));
        window.focus(&focus, cx);
        settings_state::init(window, cx);
        let live = cx.new(|cx| live::LiveView::new(window, cx));
        let call = rec::state(cx);
        // Or the question was there first and opened this window.
        cx.defer_in(window, |_, window, cx| ask_what_waits(window, cx));
        let _subs = vec![
            first_row,
            // What had the keyboard is gone with its page: the window takes it, or no shortcut would work until a click.
            cx.on_focus_lost(window, |this, window, cx| window.focus(&this.focus, cx)),
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe(&call, |_, _, cx| cx.notify()),
            // The shortcut, the menu at the icon and the Live page ask in this window; it takes the focus.
            cx.observe_in(&call, window, |_, _, window, cx| ask_what_waits(window, cx)),
            // Typing in the search switches to the history, where the results are. Enter moves on to the list.
            cx.subscribe_in(&search, window, |this, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let query = input.read(cx).value().to_string();
                    this.model.update(cx, |m, cx| {
                        m.search(query, cx);
                        if !matches!(m.route, Route::History) {
                            m.go(Route::History, cx);
                        }
                    });
                }
                InputEvent::PressEnter { .. } => {
                    this.model.update(cx, |m, cx| m.select_step(shell::Step::First, cx));
                    this.focus_list(window, cx);
                }
                // The narrow sidebar opened up for the search closes again once the search is over.
                InputEvent::Blur if input.read(cx).value().is_empty() => this.model.update(cx, |m, cx| {
                    m.shell.search_open = false;
                    cx.notify();
                }),
                _ => {}
            }),
            cx.subscribe(&settings_search, |this, input, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    let query = input.read(cx).value().to_string();
                    this.model.update(cx, |m, cx| m.set_settings_query(query, cx));
                }
                InputEvent::Blur if input.read(cx).value().is_empty() => this.model.update(cx, |m, cx| {
                    m.shell.search_open = false;
                    cx.notify();
                }),
                _ => {}
            }),
            // The field's Esc empties it without saying so: the history follows what the field shows.
            cx.observe(&search, |this, input, cx| {
                let value = input.read(cx).value().to_string();
                if value != this.model.read(cx).query {
                    this.model.update(cx, |m, cx| m.search(value, cx));
                }
            }),
            cx.observe(&settings_search, |this, input, cx| {
                let value = input.read(cx).value().to_string();
                if value != this.model.read(cx).shell.settings_query {
                    this.model.update(cx, |m, cx| m.set_settings_query(value, cx));
                }
            }),
            // In-window messages ("Lizenz geladen. Danke!") appear top right for five seconds. The same message
            // again replaces the one shown instead of stacking up.
            cx.observe_in(&model, window, |this, model, window, cx| {
                if let Some((tone, text)) = model.update(cx, |m, _| m.toast.take()) {
                    this.toast_said = text.to_string();
                    let file = model.update(cx, |m, _| m.toast_file.take());
                    let note = toast(tone, text, cx).when_some(file, |note, file| {
                        note.action(move |_, _, _| {
                            let file = file.clone();
                            Button::new("toast-file").small().outline().label(show_in_folder_label()).on_click(move |_, _, cx| note::show_in_folder(&file, cx))
                        })
                    });
                    window.push_notification(note, cx);
                }
            }),
            // "System" appearance follows the OS when it switches.
            cx.observe_window_appearance(window, |_, window, cx| {
                let appearance = app::model(cx).read(cx).config.general.appearance.clone();
                crate::theme::apply(&appearance, Some(window), cx);
            }),
        ];
        license::on_open(window, cx);
        // Windows may have switched between light and dark while only the icon was there.
        let appearance = app::model(cx).read(cx).config.general.appearance.clone();
        crate::theme::apply(&appearance, Some(window), cx);
        Self { german: noforgetti_core::i18n::german(), model, search, note: None, ask: None, live, settings_search, focus, title: SharedString::default(), toast_said: String::new(), _subs }
    }

    /// "Aufnehmen" with the red dot, a quietly red-tinted pill at the top of the sidebar: the one action that stands
    /// out, without shouting. During a recording it is "Live · 3:07" and leads to the Live page.
    fn record_button(&self, cx: &App) -> impl IntoElement {
        let running = rec::clock_text(cx);
        let label = rec::button_label(cx);
        let red = Brand::recording(cx);
        let dot = if rec::read(cx, |c| c.active.as_ref().is_some_and(|a| a.paused)) { cx.theme().warning } else { red };
        let dark = cx.theme().mode.is_dark();
        let style = ButtonCustomVariant::new(cx)
            .color(red.opacity(if dark { 0.14 } else { 0.08 }))
            .foreground(if dark { rgb(0xFFD9D9).into() } else { red })
            .hover(red.opacity(if dark { 0.22 } else { 0.13 }))
            .active(red.opacity(if dark { 0.30 } else { 0.18 }));
        Button::new("record")
            .custom(style)
            .border_1()
            .border_color(red.opacity(if Brand::contrast(cx) { 1. } else if dark { 0.30 } else { 0.35 }))
            .w_full()
            .h(scaled(34.))
            .rounded_full()
            .accessibility_label(label.clone())
            .child(h_flex().gap_2().items_center().child(div().size_2().rounded_full().bg(dot)).child(Label::new(label).text_sm().font_semibold()))
            .on_click(move |_, _, cx| {
                if running.is_some() {
                    app::model(cx).update(cx, |m, cx| m.go(Route::Live, cx));
                } else {
                    rec::toggle_from_window(cx);
                }
            })
    }

    fn content(&self, m: &Model, cx: &App) -> AnyElement {
        match &m.route {
            Route::Settings { section, .. } => settings::render(*section, m, cx),
            Route::History => history::render(m, &self.search, cx),
            Route::Auto => settings::auto_page(m, cx),
            Route::Ask | Route::Note { .. } => div().into_any_element(), // drawn by their own views in `render`
            Route::Live => self.live.clone().into_any_element(),
        }
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.clone();
        // The fields keep the hints they were made with: another language gives them new ones.
        if self.german != noforgetti_core::i18n::german() {
            self.german = !self.german;
            self.search.update(cx, |s, cx| s.set_placeholder(t("Search conversations", "Gespräche durchsuchen"), window, cx));
            self.settings_search.update(cx, |s, cx| s.set_placeholder(t("Search settings", "Einstellung suchen"), window, cx));
            if let Some(note) = &self.note {
                note.update(cx, |note, cx| note.language_changed(window, cx));
            }
            self.live.update(cx, |live, cx| live.language_changed(window, cx));
            self.ask = None;
            settings_state::init(window, cx);
        }
        let route = model.read(cx).route.clone();
        // Nobody could stop what plays on a page that is not shown, or go on typing there.
        if let Some(note) = self.note.as_ref().filter(|_| !matches!(route, Route::Note { .. })) {
            note.update(cx, |note, cx| {
                note.stop_playing(cx);
                note.commit_title(cx);
            });
        }
        if let Some(ask) = self.ask.as_ref().filter(|_| route != Route::Ask) {
            ask.update(cx, |ask, _| ask.left());
        }
        let own_scroll = matches!(route, Route::Note { .. });
        let mut note_title = None;
        let content = match &route {
            Route::Note { path, .. } => {
                let view = self.note.get_or_insert_with(|| cx.new(|cx| note::NoteView::new(window, cx))).clone();
                view.update(cx, |v, cx| v.show(path, window, cx));
                // F2 in the history list opens the note with its title ready to type.
                if model.update(cx, |m, _| std::mem::take(&mut m.shell.rename_on_open)) {
                    view.update(cx, |v, cx| v.start_rename(window, cx));
                }
                note_title = Some(view.read(cx).title().to_string());
                view.into_any_element()
            }
            Route::Ask => self.ask.get_or_insert_with(|| cx.new(|cx| ask::AskView::new(window, cx))).clone().into_any_element(),
            Route::History => {
                let body = history::render(model.read(cx), &self.search, cx);
                if let Some(f) = model.read(cx).shell.list_focus.clone().filter(|_| model.read(cx).shell.focus_list.take()) {
                    window.focus(&f, cx);
                }
                self.history_page(body, cx)
            }
            _ => self.content(model.read(cx), cx),
        };
        // The window's name for the taskbar and screen readers: the open note's title or just the app.
        let app = if dev_copy() { "Noforgetti Dev" } else { "Noforgetti" };
        let title: SharedString = match note_title {
            Some(t) if !t.is_empty() => format!("{t} – {app}").into(),
            _ => app.into(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let m = model.read(cx);
        // The first start takes the whole window until it is done, under a title bar with only the caption buttons.
        if !m.config.onboarding.done {
            return v_flex()
                .size_full()
                .bg(cx.theme().background)
                .text_color(cx.theme().foreground)
                .child(gpui_kit::component::TitleBar::new().h(px(chrome::TITLE_HEIGHT)).border_0().bg(cx.theme().background).children(onboarding::languages(m)))
                .child(div().flex_1().min_h_0().child(onboarding::render(m, window.viewport_size().height, cx)))
                .into_any_element();
        }
        // Below 820 px the sidebar shows only icons, unless the search has opened it.
        let collapsed = window.viewport_size().width < px(chrome::COLLAPSE_BELOW + chrome::wider(cx)) && !m.shell.search_open;
        // The sidebar narrows and widens with the window on a spring, not in one jump; the title bar's left part follows.
        // The content already has its new shape, so it is revealed or covered as the width moves.
        let target = Self::sidebar_width(collapsed, cx);
        let motion = cx.theme().motion_tokens().spring_move.with_travel(true);
        let width = f32::from(gpui_kit::base::spring((ElementId::from("sidebar"), "width"), px(target), motion, window, cx));
        let m = model.read(cx);
        let title_bar = self.title_bar(m, Some(width), window.is_fullscreen(), cx);
        let sidebar = Some(
            div()
                .h_full()
                .flex_none()
                .w(px(width))
                .overflow_hidden()
                .bg(cx.theme().sidebar)
                .border_r_1()
                .border_color(cx.theme().sidebar_border)
                .child(self.sidebar(m, collapsed, cx)),
        );
        let scroll = m.shell.scroll.clone();
        // Polite announcements for screen readers: the recording's story, the model download (at 25, 50, 75 %);
        // a failure interrupts.
        let (said, alert, loading) = (shell::announcement(cx), shell::alert_text(cx), shell::download_announcement(cx));
        // The settings search or the arrow keys picked a row: scroll to it (it registered itself while it was drawn).
        let reveal = {
            let m = model.read(cx);
            match m.shell.reveal.get() {
                0 => None,
                left => match m.shell.anchor.borrow_mut().take() {
                    Some(anchor) => {
                        m.shell.reveal.set(0);
                        Some(anchor)
                    }
                    None => {
                        m.shell.reveal.set(left - 1);
                        None
                    }
                },
            }
        };
        if let Some(anchor) = reveal {
            anchor.scroll_to(window, cx);
        }
        let root = v_flex()
            .id("main")
            .key_context(shell::WINDOW)
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            // Files dropped anywhere on the window are transcribed (audio, video, or a folder with them).
            .drag_over::<ExternalPaths>(|style, _, _, cx| style.bg(cx.theme().muted))
            .on_drop(|paths: &ExternalPaths, _, cx| {
                let is_license = |p: &std::path::PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("nflicense"));
                let (licences, files): (Vec<_>, Vec<_>) = paths.paths().iter().cloned().partition(is_license);
                licences.first().inspect(|file| load_license(file, cx));
                if !files.is_empty() {
                    app::model(cx).update(cx, |m, cx| m.transcribe_files(files, cx));
                }
            });
        self.with_actions(root, cx)
            .child(title_bar)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .children(sidebar)
                    .child(follows_focus(
                        &scroll,
                        div()
                            .id("content")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .track_scroll(&scroll)
                            .when(own_scroll, |d| d.overflow_hidden())
                            .when(!own_scroll, |d| d.overflow_y_scroll())
                            .child(content),
                    )),
            )
            .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("main-live", said)))
            .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("main-alert", alert).assertive()))
            .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("download-live", loading)))
            .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("toast-live", self.toast_said.clone())))
            .into_any_element()
    }
}

impl MainView {
    /// What the arrow keys, Enter, F2 and Del do in the list of conversations and in the search above it.
    fn history_page(&self, body: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        self.with_list_actions(div().id("history-page").child(body), cx).into_any_element()
    }
}

/// A scroll area that brings the control the Tab key moves to into view.
fn follows_focus(scroll: &ScrollHandle, area: Stateful<Div>) -> impl IntoElement {
    // Only for that: the area keeps scrolling itself, and without a bounce.
    gpui_kit::base::ScrollBounce::new("follows-focus", scroll, area).enabled(false).scroll_wheel(false)
}

/// An in-window message: the icon of its kind and a faint wash of the kind's colour over the usual surface, so
/// success, warning and error are told apart at a glance without shouting.
fn toast(tone: app::Tone, text: SharedString, cx: &App) -> Notification {
    let theme = cx.theme();
    let color = match tone {
        app::Tone::Info => theme.info,
        app::Tone::Success => theme.success,
        app::Tone::Warning => theme.warning,
        app::Tone::Error => theme.danger,
    };
    Notification::new()
        .message(text.clone())
        .with_type(tone)
        // What went wrong stays until it has been read.
        .autohide(!matches!(tone, app::Tone::Error | app::Tone::Warning))
        .id1::<Toast>(text)
        .bg(theme.popover.blend(color.opacity(0.09)))
        .border_color(theme.popover.blend(color.opacity(0.32)))
}

/// A sidebar entry: icon and label, marked when it is the current place, 32 px high with room around the text.
/// Every entry leads somewhere else (no entry that leads to the page one is already on does nothing visible).
fn menu_item(id: &'static str, label: &str, icon: impl Into<Icon>, active: bool, go: impl Fn(&mut App) + 'static) -> SidebarMenuItem {
    let mut item = SidebarMenuItem::new(label.to_string());
    // The kit clips the row at its edges and with it the ring that shows where the keyboard is.
    item.style().overflow.x = Some(Overflow::Visible);
    item.id(id)
        .icon(icon)
        .active(active)
        .min_h(scaled(32.))
        .px(px(10.))
        .gap_x(px(10.))
        .on_click(move |_, _, cx| go(cx))
}

/// The copy a developer is changing right now (the live view starts it with `NOFORGETTI_DEV=1`): title and menu say
/// "Dev", so it is never mistaken for the installed app. Screenshot runs leave it out.
pub fn dev_copy() -> bool {
    static DEV: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("NOFORGETTI_DEV").is_some_and(|v| v == "1"));
    *DEV
}

/// The four bars on aubergine, the app's mark.
pub fn logo(size: f32) -> impl IntoElement {
    let bar = |h: f32| div().w(px(size * 0.075)).h(px(size * h)).rounded_full().bg(Brand::lime());
    h_flex()
        .size(px(size))
        .flex_none()
        .rounded(px(size * 0.28))
        .bg(Brand::aubergine())
        .items_center()
        .justify_center()
        .gap(px(size * 0.04))
        .child(bar(0.24))
        .child(bar(0.42))
        .child(bar(0.54))
        .child(bar(0.24))
}

/// Markdown from a note or a model. Its links open pages and mails and nothing else: what somebody wrote or said must
/// not start a program here or sign in at a stranger's file server.
///
/// A little smaller than the kit's own text. The headings inside are only as large as the words below them, and bold: the
/// larger one belongs to the card around it.
pub fn markdown(id: String, text: String) -> TextView {
    let scale = crate::theme::text_scale();
    let style = TextViewStyle::default().paragraph_gap(rems(0.65)).heading_font_size(move |level, _| px(scale * match level { 1 | 2 => 17., 3 => 16., _ => 15. }));
    TextView::markdown(SharedString::from(id), SharedString::from(text)).style(style).text_size(crate::theme::scaled(15.)).on_link_click(|url, event, _, cx| open_link(url, event, cx))
}

/// Opens an address from a note. Nothing else a link may point to: what a caller dictates must not start programs.
pub fn open_link(url: &str, event: &ClickEvent, cx: &mut App) {
    let right = matches!(event, ClickEvent::Mouse(click) if click.up.button == MouseButton::Right);
    let start = url.to_ascii_lowercase();
    if !right && ["https://", "http://", "mailto:"].iter().any(|kind| start.starts_with(kind)) {
        cx.open_url(url);
    }
}

/// A small mark ("Kurzfassung"): lime on its dark tint, or ink on a pale lime in light mode.
#[track_caller]
pub fn badge(text: &str, cx: &App) -> impl IntoElement {
    div().px(px(7.)).py(px(1.)).rounded_full().bg(Brand::accent_soft(cx)).child(Label::new(text.to_string()).text_xs().font_medium().text_color(Brand::accent(cx)))
}

/// A sentence about the bin, which has a name of its own on an English Mac. `{}` stands for it.
pub fn in_bin(en: &str, de: &str) -> String {
    t(en, de).replace("{}", if cfg!(target_os = "macos") { "Trash" } else { "bin" })
}

/// "Im Ordner zeigen"; the Mac's folders are the Finder's.
pub fn show_in_folder_label() -> &'static str {
    if cfg!(target_os = "macos") { t("Show in Finder", "Im Finder zeigen") } else { t("Show in folder", "Im Ordner zeigen") }
}

/// Names the conversation: from the list it is the one the keyboard is on, which need not be the one meant.
pub fn delete_question(title: &str) -> String {
    t("Delete “{}”?", "„{}“ löschen?").replace("{}", title)
}

/// A key combination as it reads on this system and in this language ("Strg + Alt + R" in German).
#[track_caller]
pub fn kbd(combo: &str, cx: &App) -> impl IntoElement {
    let text = crate::hotkeys::shown(combo).replace('+', " + ");
    div().px_2().py_0p5().rounded_sm().border_1().border_color(cx.theme().border).child(Label::new(text).text_sm())
}

/// A few exclusive choices side by side in a trough; the chosen one lies on top.
pub fn segments(choices: impl IntoIterator<Item = Button>, cx: &App) -> Div {
    let trough = if cx.theme().mode.is_dark() { cx.theme().sidebar } else { cx.theme().accent };
    h_flex().flex_none().p(px(3.)).gap(px(2.)).rounded(px(9.)).bg(trough).children(choices)
}

/// One choice of `segments`.
pub fn segment(button: Button, chosen: bool, cx: &App) -> Button {
    let button = button.small().rounded(px(6.)).px(px(12.)).toggled(chosen);
    let clear = transparent_black().into();
    if !chosen {
        let (still, near) = (cx.theme().muted_foreground, cx.theme().foreground.opacity(0.06));
        return button.custom(ButtonCustomVariant::new(cx).color(clear).foreground(still).hover(near).active(near));
    }
    // A sheet of paper on the trough, with a fine shadow instead of a frame. The kit tints a pressed button, so the colour is
    // laid over it.
    let on = if cx.theme().mode.is_dark() { cx.theme().accent } else { cx.theme().group_box };
    let shadow = |alpha, y, blur| BoxShadow { color: hsla(0., 0., 0., alpha), offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.), inset: false };
    button
        .custom(ButtonCustomVariant::new(cx).color(on).foreground(cx.theme().foreground).hover(on).active(on))
        .bg(on)
        .font_medium()
        .shadow(vec![shadow(0.12, 1., 2.), shadow(0.06, 0., 1.)])
}

/// A setting with a few exclusive choices.
pub fn segmented<T: PartialEq + Clone + 'static>(
    id: &'static str,
    options: Vec<(T, String)>,
    current: T,
    locked: bool,
    set: fn(&mut Config, T),
    cx: &App,
) -> impl IntoElement {
    let choices = options.into_iter().enumerate().map(|(i, (value, label))| {
        segment(Button::new((id, i)).label(label), value == current, cx).disabled(locked).on_click(move |_, _, cx| {
            let value = value.clone();
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| set(c, value)));
        })
    });
    segments(choices.collect::<Vec<_>>(), cx)
}

/// The questions that something outside this window wants asked.
fn ask_what_waits(window: &mut Window, cx: &mut App) {
    let (discard, quit) = rec::state(cx).update(cx, |c, _| (std::mem::take(&mut c.discard_dialog), std::mem::take(&mut c.quit_dialog)));
    if let Some(dir) = discard {
        confirm_discard(dir, window, cx);
    }
    if quit {
        confirm_quit(window, cx);
    }
}

/// "Aufnahme verwerfen?": the answer that is easy to give by accident is the safe one.
fn confirm_discard(dir: std::path::PathBuf, window: &mut Window, cx: &mut App) {
    // The shortcut twice asks once.
    if window.has_active_dialog(cx) && rec::read(cx, |c| c.asked_about.as_ref() == Some(&dir)) {
        return;
    }
    rec::state(cx).update(cx, |c, _| c.asked_about = Some(dir.clone()));
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let dir = dir.clone();
        dialog
            .title(t("Discard the recording?", "Aufnahme verwerfen?"))
            .description(t(
                "Everything recorded so far is deleted. This cannot be undone.",
                "Alles, was bis jetzt aufgenommen wurde, wird gelöscht. Das lässt sich nicht rückgängig machen.",
            ))
            .show_cancel(true)
            .cancel_text(t("Keep recording", "Weiter aufnehmen"))
            .ok_text(t("Discard", "Verwerfen"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                rec::discard_asked(cx, &dir);
                true
            })
            .on_close(|_, _, cx| rec::state(cx).update(cx, |c, _| c.asked_about = None))
    });
}

fn confirm_quit(window: &mut Window, cx: &mut App) {
    let recording = rec::read(cx, |c| c.active.is_some());
    let kept = t(
        "The recording is kept and turned into a note the next time Noforgetti starts.",
        "Die Aufnahme bleibt erhalten und wird beim nächsten Start von Noforgetti zur Notiz.",
    );
    let left = t(
        "Anything else not finished will not continue by itself. You would have to start it again later.",
        "Was sonst noch nicht fertig ist, geht nicht von selbst weiter. Du musst es später noch einmal starten.",
    );
    let text = match (recording, rec::unfinished_work(cx)) {
        (true, false) => kept.to_string(),
        (true, true) => format!("{kept} {left}"),
        _ => t(
            "What is not finished will not continue by itself. You would have to start it again later.",
            "Was noch nicht fertig ist, geht nicht von selbst weiter. Du musst es später noch einmal starten.",
        )
        .to_string(),
    };
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let title = if recording {
            t("Stop the recording and quit Noforgetti?", "Aufnahme beenden und Noforgetti schließen?")
        } else {
            t("Noforgetti is still working. Quit anyway?", "Noforgetti arbeitet noch. Trotzdem beenden?")
        };
        dialog
            .title(title)
            .description(text.clone())
            .show_cancel(true)
            .cancel_text(t("Cancel", "Abbrechen"))
            .ok_text(t("Quit", "Beenden"))
            .on_ok(|_, _, cx| {
                rec::quit_now(cx);
                true
            })
    });
}

pub fn load_license(path: &std::path::Path, cx: &mut App) {
    let path = path.to_path_buf();
    app::model(cx).update(cx, |m, cx| m.import_license(&path, cx));
}

pub fn open_notes_folder(cx: &mut App) {
    let dir = app::model(cx).read(cx).config.notes_dir();
    let _ = std::fs::create_dir_all(&dir);
    cx.open_with_system(&dir);
}

pub fn pick_notes_folder(_window: &mut Window, cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(t("Choose", "Auswählen").into()),
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await {
            if let Some(dir) = paths.into_iter().next() {
                // Tried now, or a read-only folder shows only after the first call. A network folder may take a while.
                let probe = dir.clone();
                let writable = cx.background_executor().spawn(async move { noforgetti_core::paths::writable(&probe) }).await;
                cx.update(|cx| {
                    app::model(cx).update(cx, |m, cx| {
                        if !writable {
                            m.say(app::Tone::Error, t("Noforgetti cannot write to this folder. Please choose another one.", "In diesen Ordner kann Noforgetti nicht schreiben. Bitte wähle einen anderen."));
                            return cx.notify();
                        }
                        let (old, had_notes) = (m.config.notes_dir(), !m.entries.is_empty());
                        m.set(cx, |c| c.general.notes_folder = dir.display().to_string());
                        if had_notes && old != m.config.notes_dir() {
                            m.say(app::Tone::Success, format!("{} {}", t("New notes go to the new folder. The earlier ones stay in", "Neue Notizen landen im neuen Ordner. Die bisherigen bleiben in"), old.display()));
                        }
                    })
                });
            }
        }
    })
    .detach();
}

/// The folder whose new audio files are transcribed by themselves; what is in it now counts as done.
pub fn pick_watch_folder(_window: &mut Window, cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t("Choose", "Auswählen").into()) });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await
            && let Some(dir) = paths.into_iter().next()
        {
            cx.update(|cx| {
                app::model(cx).update(cx, |m, cx| {
                    m.set(cx, |c| c.general.watch_folder = dir.display().to_string());
                    // Takes in what is there now, so only later files are new.
                    m.check_watched_folder(cx);
                })
            });
        }
    })
    .detach();
}
