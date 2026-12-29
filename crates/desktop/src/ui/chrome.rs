//! The frame around the pages: the title bar (the sidebar reaches up to it, the caption buttons sit on the page),
//! the sidebar in its three shapes (full, icons only below 820 px, settings), the app menu at its foot, the download
//! card, the window shortcuts and the control for the global shortcuts.
//! `mod.rs` keeps the window itself; this file is what is drawn at its edges.

use super::widgets::entry;
use super::{MainView, logo, menu_item};
use crate::app::{self, Model, Route, Section};
use crate::hotkeys::Which;
use crate::recording as rec;
use crate::shell::{self, DeleteSelected, FocusSearch, OpenPalette, GoAsk, GoAuto, GoBack, GoHistory, ListDown, ListFirst, ListLast, ListUp, OpenSelected, OpenSettings, RenameSelected, SpeechDownload, Step, ToggleRecord, TranscribeFile};
use crate::theme::{Brand, scaled};
use crate::update::State;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::sidebar::{Sidebar, SidebarCollapsible, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::{german, t};

/// Below this window width the sidebar shows only its icons.
pub const COLLAPSE_BELOW: f32 = 820.;
/// The open sidebar; the title bar's left part has the same width, so the sidebar reaches to the top of the window.
pub const SIDEBAR_WIDTH: f32 = 232.;
const ICONS_WIDTH: f32 = 48.;
/// What the Mac's round window buttons take on the left of the title bar.
const LIGHTS: f32 = 78.;
/// The title bar: the caption buttons, the search button, in the settings the way back.
pub const TITLE_HEIGHT: f32 = 40.;

/// What larger text adds to the sidebar: enough for its longest name, not as much as the text grows.
pub fn wider(cx: &App) -> f32 {
    SIDEBAR_WIDTH * 0.7 * (f32::from(cx.theme().font_size) / 16. - 1.)
}

impl MainView {
    /// How wide the sidebar is now: icons only, or open. It is always there.
    pub(super) fn sidebar_width(collapsed: bool, cx: &App) -> f32 {
        if collapsed { ICONS_WIDTH } else { SIDEBAR_WIDTH + wider(cx) }
    }

    /// The sidebar for the current route in the shape the window width asks for.
    pub(super) fn sidebar(&self, m: &Model, collapsed: bool, cx: &App) -> AnyElement {
        match (&m.route, collapsed) {
            (Route::Settings { section, .. }, _) => self.settings_sidebar(m, *section, collapsed, cx),
            (_, false) => self.main_sidebar(m, cx),
            (_, true) => self.icon_sidebar(m, cx),
        }
    }

    /// The window's own title bar: on the left, in the sidebar's colour, the search over everything, or in the settings
    /// the way back; in the settings their name in the middle; on the right the caption buttons. It moves the
    /// window, a double click maximises it, closing goes to the tray as before (the close button sends WM_CLOSE).
    pub(super) fn title_bar(&self, m: &Model, side: Option<f32>, full_screen: bool, cx: &App) -> impl IntoElement + use<> {
        let settings = matches!(m.route, Route::Settings { .. });
        // While the width moves, the shape it is closer to.
        let narrow = side.is_some_and(|w| w < (ICONS_WIDTH + SIDEBAR_WIDTH + wider(cx)) / 2.);
        // The Mac's round window buttons lie on the left, except in full screen. They are wider than a sidebar of icons,
        // so there the search stands beside them, on the page.
        let lights = cfg!(target_os = "macos") && !full_screen;
        let left = h_flex()
            .id("title-left")
            .h_full()
            .flex_none()
            .items_center()
            .gap_0p5()
            // Wide, so that the icon and the word stand exactly over those of the places below.
            .px(px(if narrow { 8. } else { 11. }))
            .when(lights, |d| d.pl(px(LIGHTS)))
            .when_some(side.filter(|_| !(lights && narrow)), |d, w| d.w(px(w)).bg(cx.theme().sidebar).border_r_1().border_color(cx.theme().sidebar_border))
            // The title bar is the window's drag area; a button has to cover it, or Windows takes the click to move
            // the window and the button never hears it.
            .child(div().occlude().when(!settings, |d| d.flex_1()).child(if settings { back_button(narrow) } else { search_button(narrow, cx) }));
        // The settings' name over their page. Centred over the page column: the caption buttons on the right take room
        // the page does not, so the same room is left free on the left.
        let middle = h_flex()
            .flex_1()
            .h_full()
            .min_w_0()
            .items_center()
            .justify_center()
            .when(settings, |d| {
                d.when(cfg!(target_os = "windows"), |d| d.pl(gpui_kit::component::TITLE_BAR_HEIGHT * 3.))
                    .child(Label::new(t("Settings", "Einstellungen")).text_sm().font_medium().text_color(cx.theme().muted_foreground))
            });
        TitleBar::new()
            .h(px(TITLE_HEIGHT))
            .pl(px(0.))
            .border_0()
            .bg(cx.theme().background)
            .child(h_flex().size_full().items_center().child(left).child(middle))
    }

    fn nav_items(&self, m: &Model, cx: &App) -> SidebarMenu {
        let note_from = |ask: bool| matches!(&m.route, Route::Note { back, .. } if matches!(**back, Route::Ask) == ask);
        // "Live" stays while one is on the page after the call ended (its note is being written). It comes last, so
        // the places above it never move when it comes and goes.
        let live = (matches!(m.route, Route::Live) && rec::read(cx, |c| c.active.is_none())).then(|| menu_item("live", "Live", IconName::Mic, true, |_| {}));
        SidebarMenu::new().gap(px(2.)).child(menu_item("history", t("Conversations", "Gespräche"), Icon::empty().path(crate::MARK_ICON), matches!(&m.route, Route::History) || note_from(false), |cx| {
            app::model(cx).update(cx, |m, cx| m.go(Route::History, cx))
        }))
        .child(menu_item("ask", t("Ask", "Fragen"), Lucide::MessageCircleQuestionMark, matches!(&m.route, Route::Ask) || note_from(true), |cx| {
            app::model(cx).update(cx, |m, cx| m.go(Route::Ask, cx))
        }))
        .child(menu_item("auto", t("Auto-record", "Automatik"), Lucide::Zap, matches!(&m.route, Route::Auto), |cx| {
            app::model(cx).update(cx, |m, cx| m.go(Route::Auto, cx))
        }))
        .children(live)
    }

    fn main_sidebar(&self, m: &Model, cx: &App) -> AnyElement {
        let download = m.speech_download();
        Sidebar::new("sidebar")
            .collapsible(false)
            .w(px(Self::sidebar_width(false, cx)))
            .border_0()
            .bg(transparent_black())
            .header(v_flex().w_full().pt(px(4.)).child(self.record_button(cx)))
            .child(self.nav_items(m, cx))
            .footer(
                v_flex()
                    .w_full()
                    .gap(px(10.))
                    .children(download.map(|d| download_card(&d, cx)))
                    .children(update_card(m, cx))
                    .children(super::license::pill(m, cx))
                    // Where most people look for them: a gear at the bottom.
                    .child(
                        Button::new("sidebar-settings")
                            .ghost()
                            .accessibility_label(t("Settings", "Einstellungen"))
                            .w_full()
                            .h(scaled(32.))
                            .px(px(9.))
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap(px(10.))
                                    .items_center()
                                    .child(Icon::new(IconName::Settings).size_4().text_color(cx.theme().sidebar_foreground))
                                    .child(Label::new(t("Settings", "Einstellungen")).text_sm()),
                            )
                            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings_last(cx))),
                    )
                    .child(div().w_full().h_px().bg(cx.theme().sidebar_border))
                    .child(app_menu_button(m, false, cx)),
            )
            .into_any_element()
    }

    /// 48 px wide: the same places as icons, each with a tooltip and a name.
    fn icon_sidebar(&self, m: &Model, cx: &App) -> AnyElement {
        let running = rec::clock_text(cx);
        let record_label = rec::button_label(cx);
        // As tall as the wide sidebar's button, so the places below it stay where they were when the sidebar narrows.
        let red = Brand::recording(cx);
        let record = Button::new("record")
            .outline()
            .border_color(if Brand::contrast(cx) { red } else { red.opacity(0.35) })
            .bg(red.opacity(0.14))
            .rounded_full()
            .size(px(34.))
            .p_0()
            .accessibility_label(record_label.clone())
            .tooltip(record_label)
            .map(|b| match rec::read(cx, |c| c.active.as_ref().map(|a| a.paused)) {
                None => b.child(div().size_2().rounded_full().bg(red)),
                Some(true) => b.child(Icon::new(IconName::Pause).size_4().text_color(red)),
                Some(false) => b.child(div().size(px(10.)).rounded(px(2.)).bg(red)),
            })
            .on_click(move |_, _, cx| {
                if running.is_some() {
                    app::model(cx).update(cx, |m, cx| m.go(Route::Live, cx));
                } else {
                    rec::toggle_from_window(cx);
                }
            });
        let download = m.speech_download();
        Sidebar::new("sidebar")
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(true)
            .border_0()
            .bg(transparent_black())
            // The narrow shape adds 4 px above and 16 px below the header; these even it out, so the button and the
            // places start at the same height as in the wide sidebar.
            .header(v_flex().w_full().items_center().pt(px(8.)).mb(px(-16.)).child(record))
            .child(self.nav_items(m, cx))
            .footer(
                v_flex()
                    .w_full()
                    .gap(px(10.))
                    .items_center()
                    .children(download.map(|d| {
                        let (text, section) = (download_text(&d), d.section());
                        icon_button("download", IconName::ArrowDown, &text, move |_, cx| app::model(cx).update(cx, |m, cx| m.open_settings(section, cx)))
                    }))
                    .children(m.lic.state.status.sidebar().map(|text| {
                        icon_button("licence-line", Lucide::BadgeCheck, &text, |_, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::License, cx)))
                    }))
                    .child(icon_button("sidebar-settings", IconName::Settings, t("Settings", "Einstellungen"), |_, cx| {
                        app::model(cx).update(cx, |m, cx| m.open_settings_last(cx))
                    }).h(scaled(32.)))
                    // As in the wide sidebar: the line, then the menu, each at the height it has there.
                    .child(div().w(px(24.)).h_px().bg(cx.theme().sidebar_border))
                    .child(app_menu_button(m, true, cx)),
            )
            .into_any_element()
    }

    /// The search, then the pages: the app and how a call becomes a note, and a little apart the licence and the about
    /// page. With something typed in the search, the rows it finds instead of the pages.
    fn settings_sidebar(&self, m: &Model, current: Section, collapsed: bool, cx: &App) -> AnyElement {
        let mut bar = Sidebar::new("settings-nav").collapsible(collapsed).collapsed(collapsed).border_0().bg(transparent_black()).when(!collapsed, |b| b.w(px(Self::sidebar_width(false, cx))));
        let running = rec::clock_text(cx);
        if collapsed {
            bar = bar.header(v_flex().w_full().items_center().pt(px(4.)).child(logo(26.))).child(SidebarMenu::new().child(
                SidebarMenuItem::new(t("Search settings", "Einstellung suchen"))
                    .id("settings-search-open")
                    .icon(IconName::Search)
                    .on_click({
                        let search = self.settings_search.clone();
                        move |_, window, cx| open_search(search.clone(), window, cx)
                    }),
            ));
        } else {
            // The way back and the name sit in the title bar; the sidebar starts with its search.
            bar = bar.header(
                v_flex()
                    .w_full()
                    .pt(px(4.))
                    .gap(px(14.))
                    .children(running.is_some().then(|| self.record_button(cx)))
                    .child(
                        div().rounded_full().child(
                            // As quiet as the search over the conversations; the icon and the words say what it is.
                            Input::new(&self.settings_search)
                                .prefix(Icon::new(IconName::Search).small())
                                .cleanable(true)
                                .rounded_full()
                                .accessibility_id("settings-search")
                                .aria_label(t("Search settings", "Einstellung suchen")),
                        ),
                    ),
            );
        }
        let query = m.shell.settings_query.trim();
        if !query.is_empty() && !collapsed {
            let hits = shell::find_settings(query);
            let menu = if hits.is_empty() {
                SidebarMenu::new().child(SidebarMenuItem::new(format!("{} „{query}“", t("Nothing found for", "Nichts gefunden für"))).id("settings-nothing").disable(true))
            } else {
                SidebarMenu::new().gap(px(2.)).children(hits.into_iter().enumerate().map(|(i, f)| {
                    let (target, title) = (f.target, f.title);
                    SidebarMenuItem::new(title)
                        .id(SharedString::from(format!("settings-hit-{i}")))
                        .icon(target.icon())
                        .min_h(scaled(32.))
                        .px(px(10.))
                        .accessibility_label(format!("{title}, {}", target.title()))
                        .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.jump_to(target, title, cx)))
                }))
            };
            return bar.child(menu).into_any_element();
        }
        let page = |s: Section| menu_item(s.id(), s.title(), s.icon(), s == current, move |cx| app::model(cx).update(cx, |m, cx| m.open_settings(s, cx)));
        bar.child(SidebarMenu::new().gap(px(2.)).children(Section::ALL.map(page))).into_any_element()
    }
}

/// "‹ Zurück zur App" at the top left of the settings, where a browser and most apps keep the way back; only the
/// arrow when the sidebar shows icons only.
fn back_button(narrow: bool) -> Button {
    let label = format!("{} (Esc)", t("Back to the app", "Zurück zur App"));
    Button::new("settings-back")
        .ghost()
        .small()
        .icon(Icon::new(IconName::ChevronLeft).small())
        .accessibility_label(t("Back to the app", "Zurück zur App"))
        .tooltip(label)
        .when(narrow, |b| b.size(px(28.)).p_0())
        .when(!narrow, |b| b.label(t("Back to the app", "Zurück zur App")))
        .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.back(cx)))
}

/// "Suchen" at the very top of the sidebar, on every page: conversations, places and commands in one field.
fn search_button(narrow: bool, cx: &App) -> Button {
    let label = t("Search", "Suchen");
    let muted = cx.theme().muted_foreground;
    Button::new("search-all")
        .ghost()
        .accessibility_label(label)
        .tooltip(format!("{} ({}+K)", t("Search conversations and commands", "Gespräche und Befehle durchsuchen"), super::palette::modifier()))
        .on_click(|_, window, cx| super::palette::open(window, cx))
        .map(|b| {
            let icon = Icon::new(IconName::Search).size_4().text_color(muted);
            if narrow {
                b.size(px(32.)).p_0().child(icon)
            } else {
                // The title bar does not grow with the text.
                b.w_full().h(px(32.)).px(px(10.)).child(h_flex().w_full().gap(px(10.)).items_center().child(icon).child(Label::new(label).text_sm().text_color(muted)))
            }
        })
}

/// The row at the foot of the sidebar: logo, name and a dot when an update waits. It opens the app menu above it:
/// version and update, templates, transcribing a file, the notes folder, the guide, feedback. The settings have their
/// own place in the sidebar, right above.
fn app_menu_button(m: &Model, icon_only: bool, cx: &App) -> impl IntoElement {
    let update = m.waiting_update();
    let waiting = update.is_some() || matches!(m.updates.state, State::Downloading(..));
    let version = crate::update::version_line(m);
    let dot = |cx: &App| div().size(px(6.)).flex_none().rounded_full().bg(Brand::accent(cx));
    let button = Button::new("app-menu")
        .ghost()
        .accessibility_label(t("Noforgetti menu", "Noforgetti-Menü"))
        .when(icon_only, |b| b.size(px(36.)).p_0().tooltip(t("Noforgetti menu", "Noforgetti-Menü")).child(logo(20.)))
        .when(!icon_only, |b| {
            b.w_full().h(scaled(36.)).px(px(7.)).child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .items_center()
                    .child(logo(20.))
                    .child(Label::new("Noforgetti").text_sm().font_semibold())
                    .when(super::dev_copy(), |d| d.child(super::badge("Dev", cx)))
                    .when(m.config.privacy.offline, |d| d.child(super::badge(t("Offline", "Offline"), cx)))
                    .when(waiting, |d| d.child(dot(cx)))
                    .child(div().flex_1())
                    .child(Icon::new(IconName::ChevronsUpDown).small().text_color(cx.theme().muted_foreground)),
            )
        });
    button.dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, cx| {
        let muted = cx.theme().muted_foreground;
        let head = {
            let version = version.clone();
            let name = format!("Noforgetti, {version}");
            PopupMenuItem::element(move |_, _| {
                h_flex()
                    .gap(px(10.))
                    .py_1()
                    .items_center()
                    .child(logo(28.))
                    .child(v_flex().child(Label::new("Noforgetti").text_sm().font_semibold()).child(Label::new(version.clone()).text_xs().text_color(muted)))
            })
            .accessibility_label(name)
            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::About, cx)))
        };
        let guide = if german() { "https://noforgetti.com/de/hilfe/" } else { "https://noforgetti.com/help/" };
        menu.min_w(px(256.))
            .item(head)
            .when_some(update.clone(), |menu, v| {
                menu.item(
                    entry(Lucide::Download, t("Install update {}", "Update {} installieren").replace("{}", &v))
                        .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.update_now(cx))),
                )
            })
            .item(PopupMenuItem::separator())
            .item(entry(Lucide::FileUp, t("Transcribe a file…", "Datei transkribieren…")).on_click(|_, _, cx| super::history::pick_files(cx)))
            .item(entry(IconName::FolderOpen, t("Open the notes folder", "Notizen-Ordner öffnen")).on_click(|_, _, cx| super::open_notes_folder(cx)))
            .item(
                entry(Lucide::LayoutTemplate, t("Manage templates", "Vorlagen verwalten"))
                    .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.jump_to_setting(Section::Summary, t("Templates", "Vorlagen"), cx))),
            )
            .item(PopupMenuItem::separator())
            .item(entry(IconName::BookOpen, t("Guide", "Anleitung")).on_click(move |_, _, cx| cx.open_url(guide)))
            .item(entry(Lucide::MessageSquare, t("Send feedback…", "Feedback senden…")).on_click(|_, window, cx| super::feedback::show(window, cx)))
    })
}

/// An icon-only button in the narrow sidebar: its name is both the tooltip and what a screen reader says.
fn icon_button(id: &'static str, icon: impl Into<Icon>, label: &str, go: impl Fn(&mut Window, &mut App) + 'static) -> Button {
    Button::new(id).ghost().w_full().icon(icon).accessibility_label(label.to_string()).tooltip(label.to_string()).on_click(move |_, window, cx| go(window, cx))
}

/// The narrow sidebar's search button: the sidebar opens wide and the field gets the keyboard.
fn open_search(search: Entity<InputState>, window: &mut Window, cx: &mut App) {
    app::model(cx).update(cx, |m, cx| {
        m.shell.search_open = true;
        cx.notify();
    });
    window.defer(cx, move |window, cx| search.focus_handle(cx).focus(window, cx));
}

fn download_text(d: &SpeechDownload) -> String {
    format!("{} · {}", d.title(), d.text)
}

/// A small card at the foot of the sidebar: two lines that lead to the page with more about it, an X, and what comes below.
#[allow(clippy::too_many_arguments)]
fn side_card(
    id: &'static str,
    title: String,
    text: String,
    section: Section,
    close: &'static str,
    on_close: impl Fn(&mut Model, &mut Context<Model>) + 'static,
    below: impl IntoElement,
    cx: &App,
) -> AnyElement {
    v_flex()
        .id(id)
        .w_full()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap_1()
                .child(
                    v_flex()
                        .id((id, 0usize))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .tab_index(0)
                        .role(Role::Button)
                        .aria_label(format!("{title}, {text}"))
                        .child(Label::new(title).text_sm().line_height(scaled(20.)).font_medium().truncate())
                        .child(Label::new(text).text_xs().line_height(scaled(16.)).text_color(cx.theme().muted_foreground).truncate())
                        .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(section, cx))),
                )
                .child(
                    Button::new((id, 1usize))
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(IconName::Close).text_color(cx.theme().muted_foreground))
                        .min_w(px(24.))
                        .min_h(scaled(24.))
                        .accessibility_label(close)
                        .tooltip(close)
                        .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| on_close(m, cx))),
                ),
        )
        .child(below)
        .into_any_element()
}

/// "Sprachmodell wird geladen", "42 % · 12 MB/s". The X stops the download and the model that was active stays.
fn download_card(d: &SpeechDownload, cx: &App) -> AnyElement {
    let bar = Progress::new("download-bar").value(d.percent.map_or(0., f32::from)).loading(d.percent.is_none()).h_1();
    side_card("download-card", d.title().to_string(), d.text.clone(), d.section(), t("Cancel download", "Download abbrechen"), |m, cx| m.cancel_speech_download(cx), bar, cx)
}

/// "Noforgetti 1.0.1 ist da" with the one button that loads and installs it. The text leads to what is new.
fn update_card(m: &Model, cx: &App) -> Option<AnyElement> {
    let u = &m.updates;
    if m.updates_managed() || u.card_closed {
        return None;
    }
    let (title, text, below) = match &u.state {
        State::Downloading(_, p) => {
            let amount = p.percent().map_or_else(|| noforgetti_core::i18n::size(p.done), |c| format!("{c} %"));
            let bar = Progress::new("update-bar").value(p.percent().map_or(0., f32::from)).loading(p.total.is_none()).h_1();
            return Some(side_card("update-card", t("Loading the update", "Update wird geladen").into(), amount, Section::About, t("Cancel download", "Download abbrechen"), |m, cx| m.cancel_download(cx), bar, cx));
        }
        State::Ready(..) if u.install_when_idle => (t("The update is ready", "Das Update ist bereit").to_string(), t("Installs when idle", "Kommt, sobald nichts läuft"), None),
        State::Available(found) | State::Ready(found, _) => {
            let button = Button::new("update-now").primary().small().w_full().label(t("Update", "Aktualisieren")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.update_now(cx)));
            (t("Noforgetti {} is here", "Noforgetti {} ist da").replace("{}", &found.version.to_string()), t("What's new?", "Was ist neu?"), Some(button))
        }
        _ => return None,
    };
    let close = |m: &mut Model, cx: &mut Context<Model>| {
        m.updates.card_closed = true;
        cx.notify();
    };
    Some(side_card("update-card", title, text.to_string(), Section::About, t("Later", "Später"), close, div().children(below), cx))
}

// ---- Window shortcuts ------------------------------------------------------------------------------------------------

impl MainView {
    /// The window's actions. They sit on the root element, so they work wherever the focus is
    /// inside the window, and a dialog (which holds the focus) keeps them out.
    pub(super) fn with_actions(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)))
            .on_action(cx.listener(|_, _: &OpenPalette, window, cx| super::palette::open(window, cx)))
            .on_action(cx.listener(|this, _: &GoHistory, window, cx| {
                this.model.update(cx, |m, cx| m.go(Route::History, cx));
                this.focus_list(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoAsk, _, cx| this.model.update(cx, |m, cx| m.go(Route::Ask, cx))))
            .on_action(cx.listener(|this, _: &GoAuto, _, cx| this.model.update(cx, |m, cx| m.go(Route::Auto, cx))))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                if !matches!(this.model.read(cx).route, Route::Settings { .. }) {
                    this.model.update(cx, |m, cx| m.open_settings_last(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_back(window, cx)))
            .on_action(cx.listener(|_, _: &ToggleRecord, _, cx| rec::toggle_from_window(cx)))
            .on_action(cx.listener(|_, _: &TranscribeFile, _, cx| super::history::pick_files(cx)))
    }

    /// The history list's own keys: arrows, Home, End, Enter, F2, Del.
    pub(super) fn with_list_actions(&self, list: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        list.on_action(cx.listener(|this, _: &ListUp, _, cx| this.model.update(cx, |m, cx| m.select_step(Step::Up, cx))))
            .on_action(cx.listener(|this, _: &ListDown, _, cx| this.model.update(cx, |m, cx| m.select_step(Step::Down, cx))))
            .on_action(cx.listener(|this, _: &ListFirst, _, cx| this.model.update(cx, |m, cx| m.select_step(Step::First, cx))))
            .on_action(cx.listener(|this, _: &ListLast, _, cx| this.model.update(cx, |m, cx| m.select_step(Step::Last, cx))))
            .on_action(cx.listener(|this, _: &OpenSelected, _, cx| {
                this.model.update(cx, |m, cx| {
                    if let Some(path) = m.selected_note() {
                        m.open_note(path, Route::History, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &RenameSelected, _, cx| {
                this.model.update(cx, |m, cx| {
                    if let Some(path) = m.selected_note() {
                        m.rename_note(path, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &DeleteSelected, window, cx| {
                if let Some(path) = this.model.read(cx).selected_note() {
                    super::history::confirm_delete(&path, window, cx);
                }
            }))
    }

    /// Strg + F: the field of the page (the conversations' search, the settings search); on a page without one, the
    /// command palette, which searches the conversations too.
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = matches!(self.model.read(cx).route, Route::Settings { .. });
        if !self.model.read(cx).config.onboarding.done {
            return;
        }
        if !settings && !matches!(self.model.read(cx).route, Route::History) {
            return super::palette::open(window, cx);
        }
        self.model.update(cx, |m, cx| {
            m.shell.search_open = true;
            cx.notify();
        });
        let input = if settings { self.settings_search.clone() } else { self.search.clone() };
        // The field of a collapsed sidebar is drawn only after the sidebar has opened: focus it then.
        window.defer(cx, move |window, cx| input.focus_handle(cx).focus(window, cx));
    }

    pub(super) fn focus_list(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.model.read(cx).shell.focus_list.set(true);
        cx.notify();
    }

    /// Esc: closes what is open on top, otherwise goes back to where one came from.
    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let route = self.model.read(cx).route.clone();
        match route {
            // An open note handles its own Esc (cancel the rename, or go back) when it has the keyboard.
            Route::Note { .. } if self.note.as_ref().is_some_and(|n| n.read(cx).owns_keys(window, cx)) => cx.propagate(),
            Route::Settings { .. } if !self.model.read(cx).shell.settings_query.is_empty() => {
                self.settings_search.update(cx, |s, cx| s.set_value("", window, cx));
            }
            Route::History if !self.model.read(cx).query.is_empty() => {
                self.search.update(cx, |s, cx| s.set_value("", window, cx));
            }
            Route::Note { .. } | Route::Settings { .. } => self.model.update(cx, |m, cx| m.back(cx)),
            _ => {}
        }
    }
}

// ---- The global shortcuts under Aufnahme --------------------------------------------------------------------------

/// The shortcut as keys, and "Ändern"; while it waits for a new combination, the request and "Abbrechen".
pub fn hotkey_control(which: Which, combo: &str, m: &Model, cx: &App) -> AnyElement {
    let (id, name) = match which {
        Which::Record => ("hotkey-record", t("Start and stop recording", "Aufnahme starten und beenden")),
        Which::Discard => ("hotkey-discard", t("Discard recording", "Aufnahme verwerfen")),
    };
    let locked = m.policy.locked(match which {
        Which::Record => "recording.hotkey_record",
        Which::Discard => "recording.hotkey_discard",
    });
    if m.shell.capture == Some(which) {
        return h_flex()
            .gap_2()
            .items_center()
            .child(div().id("capture-prompt").role(Role::Status).child(Label::new(t("Press the new shortcut", "Drück die neue Tastenkombination")).text_color(Brand::accent(cx))))
            .child(Button::new((id, 1usize)).small().outline().label(t("Cancel", "Abbrechen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.end_capture(cx))))
            .into_any_element();
    }
    h_flex()
        .gap_2()
        .items_center()
        .child(super::kbd(combo, cx))
        .child(
            Button::new((id, 0usize))
                .small()
                .outline()
                .disabled(locked)
                .label(t("Change", "Ändern"))
                .accessibility_label(format!("{}: {}", t("Change", "Ändern"), name))
                .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.begin_capture(which, cx))),
        )
        .into_any_element()
}

/// The row's description: the usual sentence, or why the last try was refused.
pub fn hotkey_note(which: Which, usual: &str, m: &Model) -> SharedString {
    match &m.shell.capture_error {
        Some((w, e)) if *w == which => e.clone().into(),
        _ => usual.to_string().into(),
    }
}

