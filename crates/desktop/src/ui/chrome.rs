//! The frame around the pages: the sidebar in its three shapes (full, icons only below 900 px, settings), the
//! download card, the window shortcuts and the control for the global shortcuts (App-UX "Fenster", "Seitenleiste",
//! "Tastatur"). `mod.rs` keeps the window itself; this file is what is drawn at its edge.

use super::{MainView, footer_row, logo, menu_item};
use crate::app::{self, Model, Route, Section};
use crate::hotkeys::Which;
use crate::recording as rec;
use crate::shell::{self, DeleteSelected, FocusSearch, GoAsk, GoBack, GoHistory, ListDown, ListFirst, ListLast, ListUp, OpenSelected, OpenSettings, RenameSelected, SpeechDownload, Step, ToggleRecord, TranscribeFile};
use crate::theme::Brand;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::sidebar::{Sidebar, SidebarCollapsible, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::t;

/// Below this window width the sidebar shows only its icons (App-UX "Fenster").
pub const COLLAPSE_BELOW: f32 = 900.;

impl MainView {
    /// The sidebar for the current route in the shape the window width asks for.
    pub(super) fn sidebar(&self, m: &Model, collapsed: bool, cx: &App) -> AnyElement {
        match (&m.route, collapsed) {
            (Route::Settings { section, .. }, _) => self.settings_sidebar(m, *section, collapsed, cx),
            (_, false) => self.main_sidebar(m, cx),
            (_, true) => self.icon_sidebar(m, cx),
        }
    }

    fn nav_items(&self, m: &Model, cx: &App) -> SidebarMenu {
        // "Live" stays while one is on the page, also after the call ended (its note is being written).
        let mut menu = SidebarMenu::new();
        if matches!(m.route, Route::Live) && rec::read(cx, |c| c.active.is_none()) {
            menu = menu.child(menu_item("live", "Live", IconName::Mic, true, |_| {}));
        }
        menu.child(menu_item("history", t("History", "Verlauf"), IconName::Inbox, matches!(&m.route, Route::History) || matches!(&m.route, Route::Note { back, .. } if !matches!(**back, Route::Ask)), |cx| {
            app::model(cx).update(cx, |m, cx| m.go(Route::History, cx))
        }))
        .child(menu_item("ask", t("Ask", "Fragen"), IconName::Bot, matches!(&m.route, Route::Ask) || matches!(&m.route, Route::Note { back, .. } if matches!(**back, Route::Ask)), |cx| {
            app::model(cx).update(cx, |m, cx| m.go(Route::Ask, cx))
        }))
    }

    fn main_sidebar(&self, m: &Model, cx: &App) -> AnyElement {
        let download = m.speech_download();
        // Wide: a plain sidebar, as before. Only the icon sidebar has the kit's width transition.
        Sidebar::new("sidebar")
            .collapsible(false)
            .header(
                v_flex()
                    .w_full()
                    .gap_2()
                    .child(h_flex().gap_2().px_1().items_center().child(logo(22.)).child(Label::new("Noforgetti").font_semibold()))
                    .child(self.record_button(cx))
                    .child(Input::new(&self.search).prefix(Icon::new(IconName::Search).small()).cleanable(true).accessibility_id("search").aria_label(t("Search meetings", "Gespräche durchsuchen"))),
            )
            .child(self.nav_items(m, cx))
            .footer(
                v_flex()
                    .w_full()
                    .gap_1()
                    .children(download.map(|d| download_card(&d, cx)))
                    .children(super::license::sidebar_line(m, cx))
                    .child(footer_row("settings", IconName::Settings, t("Settings", "Einstellungen"), |cx| {
                        app::model(cx).update(cx, |m, cx| m.open_settings(Section::Recording, cx))
                    }))
                    .child(
                        Button::new("version")
                            .ghost()
                            .small()
                            .w_full()
                            .accessibility_label(crate::update::version_line(m))
                            .child(h_flex().w_full().px_1().child(super::muted(crate::update::version_line(m), cx)))
                            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::About, cx))),
                    ),
            )
            .into_any_element()
    }

    /// 48 px wide: the same places as icons, each with a tooltip and a name.
    fn icon_sidebar(&self, m: &Model, cx: &App) -> AnyElement {
        let running = rec::clock_text(cx);
        let record_label = running.as_ref().map_or_else(|| t("Record", "Aufnehmen").to_string(), |c| format!("Live · {c}"));
        let record = Button::new("record")
            .w_full()
            .outline()
            .accessibility_label(record_label.clone())
            .tooltip(record_label)
            .child(div().size_2().rounded_full().bg(Brand::recording(cx)))
            .on_click(move |_, _, cx| {
                if running.is_some() {
                    app::model(cx).update(cx, |m, cx| m.go(Route::Live, cx));
                } else {
                    rec::toggle_from_window(cx);
                }
            });
        let download = m.speech_download();
        let version = crate::update::version_line(m);
        Sidebar::new("sidebar")
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(true)
            .header(
                v_flex().w_full().gap_2().items_center().child(logo(26.)).child(record).child(icon_button("search", IconName::Search, t("Search", "Suchen"), {
                    let search = self.search.clone();
                    move |window, cx| open_search(search.clone(), window, cx)
                })),
            )
            .child(self.nav_items(m, cx))
            .footer(
                v_flex()
                    .w_full()
                    .gap_1()
                    .children(download.map(|d| {
                        let text = download_text(&d);
                        icon_button("download", IconName::ArrowDown, &text, |_, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::Transcription, cx)))
                    }))
                    .children(m.lic.state.status.sidebar().map(|text| {
                        icon_button("licence-line", IconName::Building2, &text, |_, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::License, cx)))
                    }))
                    .child(icon_button("settings", IconName::Settings, t("Settings", "Einstellungen"), |_, cx| {
                        app::model(cx).update(cx, |m, cx| m.open_settings(Section::Recording, cx))
                    }))
                    .child(icon_button("version", IconName::Info, &version, |_, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::About, cx)))),
            )
            .into_any_element()
    }

    /// "‹ Zurück", the heading, the search field, then the pages with a line between the three groups; with
    /// something typed in the search, the rows it finds instead of the pages.
    fn settings_sidebar(&self, m: &Model, current: Section, collapsed: bool, cx: &App) -> AnyElement {
        let back = if collapsed {
            icon_button("settings-back", IconName::ChevronLeft, t("Back", "Zurück"), |_, cx| app::model(cx).update(cx, |m, cx| m.back(cx))).into_any_element()
        } else {
            v_flex()
                .w_full()
                .gap_1()
                .child(footer_row("settings-back", IconName::ChevronLeft, t("Back", "Zurück"), |cx| app::model(cx).update(cx, |m, cx| m.back(cx))))
                .child(Label::new(t("Settings", "Einstellungen")).text_lg().font_semibold().px_2().pt_2())
                .child(
                    Input::new(&self.settings_search)
                        .prefix(Icon::new(IconName::Search).small())
                        .cleanable(true)
                        .accessibility_id("settings-search")
                        .aria_label(t("Search settings", "Einstellungen durchsuchen")),
                )
                .into_any_element()
        };
        let mut bar = Sidebar::new("settings-nav").collapsible(collapsed).collapsed(collapsed).header(back);
        let query = m.shell.settings_query.trim();
        if collapsed {
            bar = bar.child(SidebarMenu::new().child(
                SidebarMenuItem::new(t("Search settings", "Einstellungen durchsuchen"))
                    .id("settings-search-open")
                    .icon(IconName::Search)
                    .on_click({
                        let search = self.settings_search.clone();
                        move |_, window, cx| open_search(search.clone(), window, cx)
                    }),
            ));
        }
        if !query.is_empty() && !collapsed {
            let hits = shell::find_settings(query);
            let menu = if hits.is_empty() {
                SidebarMenu::new().child(SidebarMenuItem::new(format!("{} „{query}“", t("Nothing found for", "Nichts gefunden für"))).id("settings-nothing").disable(true))
            } else {
                SidebarMenu::new().children(hits.into_iter().enumerate().map(|(i, f)| {
                    let (section, title) = (f.section, f.title);
                    SidebarMenuItem::new(title)
                        .id(SharedString::from(format!("settings-hit-{i}")))
                        .icon(section.icon())
                        .accessibility_label(format!("{title}, {}", section.title()))
                        .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.jump_to_setting(section, title, cx)))
                }))
            };
            return bar.child(menu).into_any_element();
        }
        // Three groups: how recording becomes text · the app · licence and info.
        let groups: [&[Section]; 3] = [&[Section::Recording, Section::Transcription, Section::Summary], &[Section::General, Section::Privacy, Section::License], &[Section::About]];
        for (i, group) in groups.into_iter().enumerate() {
            let menu = SidebarMenu::new().children(group.iter().map(|s| {
                let s = *s;
                menu_item(s.id(), s.title(), s.icon(), s == current, move |cx| app::model(cx).update(cx, |m, cx| m.open_settings(s, cx)))
            }));
            bar = bar.child(if i == 0 { menu } else { menu.border_t_1().border_color(cx.theme().sidebar_border).pt_2().mt_1() });
        }
        bar.into_any_element()
    }
}

/// An icon-only button in the narrow sidebar: its name is both the tooltip and what a screen reader says.
fn icon_button(id: &'static str, icon: IconName, label: &str, go: impl Fn(&mut Window, &mut App) + 'static) -> Button {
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
    format!("{} · {}", t("Downloading the speech model", "Sprachmodell wird geladen"), d.text)
}

/// "Sprachmodell wird geladen · 42 % · 12 MB/s" with an X. A click on the text opens Settings → Transcription,
/// the X stops the download and the model that was active stays.
fn download_card(d: &SpeechDownload, cx: &App) -> AnyElement {
    let name = download_text(d);
    v_flex()
        .id("download-card")
        .w_full()
        .gap_1()
        .p_1()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted)
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap_1()
                .child(
                    Button::new("download-open")
                        .ghost()
                        .small()
                        .h_auto()
                        .py_1()
                        .flex_1()
                        .min_w_0()
                        .accessibility_label(name)
                        .child(
                            v_flex()
                                .w_full()
                                .items_start()
                                .child(Label::new(t("Downloading the speech model", "Sprachmodell wird geladen")).text_sm())
                                .child(super::muted(d.text.clone(), cx)),
                        )
                        .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::Transcription, cx))),
                )
                .child(
                    Button::new("download-cancel")
                        .ghost()
                        .small()
                        .icon(IconName::Close)
                        .min_w(px(28.))
                        .min_h(px(28.))
                        .accessibility_label(t("Cancel download", "Download abbrechen"))
                        .tooltip(t("Cancel download", "Download abbrechen"))
                        .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.cancel_speech_download(cx))),
                ),
        )
        .child(div().px_1().pb_1().child(match d.percent {
            Some(p) => Progress::new("download-bar").value(f32::from(p)).h_1(),
            None => Progress::new("download-bar").loading(true).h_1(),
        }))
        .into_any_element()
}

// ---- Window shortcuts ------------------------------------------------------------------------------------------------

impl MainView {
    /// The window's actions (App-UX "Tastatur"). They sit on the root element, so they work wherever the focus is
    /// inside the window, and a dialog (which holds the focus) keeps them out.
    pub(super) fn with_actions(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)))
            .on_action(cx.listener(|this, _: &GoHistory, window, cx| {
                this.model.update(cx, |m, cx| m.go(Route::History, cx));
                this.focus_list(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoAsk, _, cx| this.model.update(cx, |m, cx| m.go(Route::Ask, cx))))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                if !matches!(this.model.read(cx).route, Route::Settings { .. }) {
                    this.model.update(cx, |m, cx| m.open_settings(Section::Recording, cx));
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
                        m.shell.rename_on_open = true;
                        m.open_note(path, Route::History, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &DeleteSelected, window, cx| this.confirm_delete_selected(window, cx)))
    }

    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = matches!(self.model.read(cx).route, Route::Settings { .. });
        if !self.model.read(cx).config.onboarding.done {
            return;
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

    /// Del in the history: the same question as in the open note.
    fn confirm_delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.model.read(cx).selected_note() else { return };
        let (entry, with_audio) = self.model.update(cx, |m, _| {
            let e = m.history.entry(&path);
            let audio = e.as_ref().is_some_and(|e| m.history.deletes_audio(e));
            (e, audio)
        });
        let Some(entry) = entry else { return };
        let text = if with_audio {
            t("The note and its audio go to the bin. You can restore them from there.", "Die Notiz und ihr Audio kommen in den Papierkorb. Dort kannst du sie wiederherstellen.")
        } else if entry.app.is_some() {
            t("The note goes to the bin. You can restore it from there.", "Die Notiz kommt in den Papierkorb. Dort kannst du sie wiederherstellen.")
        } else {
            t("The note goes to the bin. The transcribed file stays where it is.", "Die Notiz kommt in den Papierkorb. Die transkribierte Datei bleibt, wo sie ist.")
        };
        super::settings::confirm(window, cx, t("Delete this conversation?", "Dieses Gespräch löschen?").into(), text.into(), t("Delete", "Löschen"), true, move |_, cx| {
            let entry = entry.clone();
            app::model(cx).update(cx, |m, cx| match m.history.delete(&entry) {
                Ok(()) => {
                    let _ = noforgetti_core::speakers::VoiceLibrary::update(|lib| lib.forget_note(&entry.path));
                    m.shell.selected = None;
                    m.refresh_history(cx);
                    m.toast = Some(t("Moved to the bin", "In den Papierkorb gelegt").into());
                }
                Err(e) => m.toast = Some(format!("{e:#}").into()),
            });
        });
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

