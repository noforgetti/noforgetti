//! Settings: eight sections, each a page of groups. Every change saves at once.
//! What the organisation fixes shows the lock badge and cannot be changed here. This file has the shared
//! controls, the pages Recording, General, Privacy and AI assistants, the "Automatik" page of the main window
//! (what happens when a call starts; it is a place of its own, not a settings page) and the dispatch;
//! Transcription and Summary live in `settings_speech.rs` and `settings_summary.rs`.

use super::widgets::Field as _;
use super::settings_state::ui;
use super::widgets::{group, muted, page, row, row_i, wide_row};
use crate::app::{self, Model, Section, Tone};
use crate::hotkeys::Which;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::detect::{self, Group};
use noforgetti_core::i18n::{self, t};
use noforgetti_core::recorder::{self, Side};
use std::rc::Rc;

pub fn render(section: Section, m: &Model, cx: &App) -> AnyElement {
    match section {
        Section::Recording => recording(m, cx),
        Section::Transcription => super::settings_speech::render(m, cx),
        Section::Summary => super::settings_summary::render(m, cx),
        Section::General => general(m, cx),
        Section::Privacy => privacy(m, cx),
        Section::Assistants => assistants(m, cx),
        Section::License => super::license::render(m, cx),
        Section::About => super::about::render(m, cx),
    }
    .into_any_element()
}

// ---- Shared controls ---------------------------------------------------------------------------------------------

/// A switch bound to one setting. `key` is the setting's path, used for the lock and as the element id.
pub(super) fn switch(m: &Model, key: &'static str, on: bool, set: fn(&mut Config, bool)) -> Calm {
    let locked = m.policy.locked(key);
    Calm::new(key).checked(on).disabled(locked).on_click(move |checked: &bool, _, cx| {
        let checked = *checked;
        app::model(cx).update(cx, |m, cx| m.set(cx, |c| set(c, checked)));
    })
}

/// The app's switch. "On" is the lime track with a small near-black knob and a fine dark edge, so the knob stands
/// out in light and dark mode alike (the kit's white knob vanished on lime); "off" keeps the kit's grey track and
/// light knob. Built from the same parts as the kit's switch: keyboard, focus ring, spring and screen reader stay.
pub struct Calm {
    id: ElementId,
    checked: bool,
    disabled: bool,
    /// What a screen reader calls it.
    label: Option<SharedString>,
    on_click: Option<std::rc::Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
}

impl Calm {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), checked: false, disabled: false, label: None, on_click: None }
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn on_click(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(std::rc::Rc::new(f));
        self
    }
}

impl IntoElement for Calm {
    type Element = ViewElement<Self>;
    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for Calm {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::{LogicalStyledExt as _, Switch as BaseSwitch, SwitchThumb, SwitchTrack, spring};
        use gpui_kit::component::ThemeStyled as _;
        let (width, height, knob, inset) = (px(36.), px(20.), px(12.), px(4.));
        let ink = gpui_kit::rgb(0x1F1F1C);
        let focus = window.use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle()).read(cx).clone();
        let ring = focus.is_focused(window) && window.last_input_was_keyboard();
        let travel = if self.checked { width - knob - inset * 2 } else { px(0.) };
        let x = spring((self.id.clone(), "thumb"), travel, cx.theme().motion_tokens().spring_move.with_travel(!self.disabled), window, cx);
        let track: gpui_kit::Hsla = if self.checked { crate::theme::Brand::switch_on(cx) } else { cx.theme().switch };
        let thumb: gpui_kit::Hsla = if self.checked { ink.into() } else { cx.theme().switch_thumb };
        BaseSwitch::new(self.id.clone())
            .checked(self.checked)
            .disabled(self.disabled)
            .when_some(self.label, |this, label| this.accessibility_label(label))
            .when_some(self.on_click, |this, f| this.on_change(move |next, _, window, cx| f(&next, window, cx)))
            .track_focus(&focus)
            .child(
                SwitchTrack::new((self.id.clone(), "track"))
                    .checked(self.checked)
                    .disabled(self.disabled)
                    .w(width)
                    .h(height)
                    .flex_shrink_0()
                    .rounded(height)
                    .flex()
                    .items_center()
                    .border_1()
                    .border_color(if self.checked { gpui_kit::Hsla::from(ink).opacity(0.55) } else { cx.theme().transparent })
                    .p(inset - px(1.))
                    .bg(if self.disabled { track.opacity(0.5) } else { track })
                    .when(ring, |this| this.focus_ring_style(window, cx))
                    .child(SwitchThumb::new(self.checked).rounded(knob).size(knob).inset_s(x, cx).bg(thumb)),
            )
    }
}

/// A row whose control is a switch: a screen reader calls the switch by the row's title.
pub(super) fn switch_row(icon: Lucide, title: &str, description: Option<SharedString>, switch: Calm, cx: &App) -> AnyElement {
    row_i(icon, title.to_string(), description, switch.label(title.to_string()), cx)
}

/// One radio row with its explanation underneath, for choices with consequences.
#[allow(clippy::too_many_arguments)]
pub(super) fn choice(
    id: impl Into<ElementId>,
    title: &str,
    description: &str,
    badge: Option<&str>,
    checked: bool,
    locked: bool,
    pick: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    wide_row(
        Radio::new(id)
            .checked(checked)
            .disabled(locked)
            .on_click(move |_, window, cx| pick(window, cx))
            .child(
                v_flex()
                    .pr(px(24.)) // the radio's dot and gap push its text column 24 px past the right edge
                    .gap_1()
                    .flex_1()
                    .min_w_0()
                    .child(
                        // As high as the kit's own first line, or the mark sits above the middle of the words.
                        h_flex()
                            .h(crate::theme::scaled(17.5))
                            .gap_2()
                            .child(Label::new(title.to_string()).text_sm().font_medium())
                            .when_some(badge, |el, b| el.child(super::badge(b, cx))),
                    )
                    .child(super::widgets::hint(description.to_string(), cx)),
            ),
    )
}

/// What a menu entry does when picked.
pub(super) type Pick = Rc<dyn Fn(&mut Window, &mut App)>;

/// A button that opens a menu of (text, chosen, action). `items` is asked when the menu opens, so device and
/// model lists are read at that moment and not on every frame.
pub(super) fn menu(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    locked: bool,
    items: impl Fn() -> Vec<(String, bool, Pick)> + 'static,
) -> impl IntoElement {
    Button::new(id).label(label).small().outline().dropdown_caret(true).disabled(locked).dropdown_menu(move |menu, _, _| {
        items().into_iter().fold(menu.max_h(px(320.)).scrollable(true), |menu, (text, checked, pick)| {
            menu.item(PopupMenuItem::new(text).checked(checked).on_click(move |_, window, cx| pick(window, cx)))
        })
    })
}

/// A choice from a list that sets one setting.
pub(super) fn select<V: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    current: V,
    locked: bool,
    options: impl Fn() -> Vec<(V, String)> + 'static,
    set: fn(&mut Config, V),
) -> impl IntoElement {
    menu(id, label, locked, move || {
        options()
            .into_iter()
            .map(|(value, text)| {
                let checked = value == current;
                let pick: Pick = Rc::new(move |_: &mut Window, cx: &mut App| {
                    let value = value.clone();
                    app::model(cx).update(cx, |m, cx| m.set(cx, |c| set(c, value)));
                });
                (text, checked, pick)
            })
            .collect()
    })
}

/// "5 von 5" with an arrow: opens or closes the list under the row.
pub(super) fn opener(id: &'static str, label: String, open: bool) -> impl IntoElement {
    Button::new(id).label(label).small().outline().dropdown_caret(true).aria_expanded(open).on_click(move |_, _, cx| {
        app::model(cx).update(cx, |m, cx| m.toggle_open(id, cx));
    })
}

/// A confirmation in the window's own dialog: "Abbrechen" closes it and changes nothing.
pub(crate) fn confirm(window: &mut Window, cx: &mut App, title: String, text: String, ok: &str, danger: bool, on_ok: impl Fn(&mut Window, &mut App) + 'static) {
    let on_ok: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(on_ok);
    let (title, text, ok): (SharedString, SharedString, SharedString) = (title.into(), text.into(), ok.to_string().into());
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let on_ok = on_ok.clone();
        dialog
            .title(title.clone())
            .description(text.clone())
            .confirm()
            .ok_text(ok.clone())
            .cancel_text(t("Cancel", "Abbrechen"))
            .when(danger, |d| d.ok_variant(ButtonVariant::Danger))
            .on_ok(move |_, window, cx| {
                on_ok(window, cx);
                true
            })
    });
}

/// A level meter: a bar and its name, for "Ton prüfen".
fn meter(id: &'static str, name: &str, level: f32, cx: &App) -> AnyElement {
    // RMS of speech is 0.02 to 0.2; the square root spreads that over the bar.
    let value = (level.sqrt() * 180.0).clamp(0.0, 100.0);
    h_flex()
        .gap_3()
        .items_center()
        .child(div().w(crate::theme::scaled(110.)).child(muted(name.to_string(), cx).id((id, 0usize))))
        .child(div().flex_1().rounded_full().bg(cx.theme().muted).child(Progress::new(id).value(value).h_2()))
        .into_any_element()
}

pub(super) fn middle_cut(path: &str, max: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max {
        return path.to_string();
    }
    let (head, tail) = (max / 3, max - max / 3 - 1);
    format!("{}…{}", chars[..head].iter().collect::<String>(), chars[chars.len() - tail..].iter().collect::<String>())
}

// ---- Recording ----------------------------------------------------------------------------------------------------

/// "Take names from the call". On the Mac it is on only when macOS allows it, too; switching it on asks for that.
fn names_switch(m: &Model, on: bool) -> Calm {
    #[cfg(target_os = "macos")]
    {
        use noforgetti_core::detect::callwin;
        switch(m, "recording.read_call_window", on && callwin::allowed(), |c, v| {
            c.recording.read_call_window = v;
            if v && !callwin::allowed() {
                callwin::ask();
            }
        })
    }
    #[cfg(not(target_os = "macos"))]
    switch(m, "recording.read_call_window", on, |c, v| c.recording.read_call_window = v)
}

/// How long the words of a call stay in its note. A shorter time asks first: what goes then is gone.
fn keep_transcripts(m: &Model) -> impl IntoElement + use<> {
    let now = m.config.recording.keep_transcript_days;
    let label = |days: i32| if days <= 0 { t("Forever", "Immer").to_string() } else { i18n::count(days as u64, "day", "days", "Tag", "Tage") };
    let set = |days: i32, cx: &mut App| {
        app::model(cx).update(cx, |m, cx| {
            m.set(cx, |c| c.recording.keep_transcript_days = days);
            m.clean_up_audio(cx);
        })
    };
    menu("keep-transcripts", label(now), m.policy.locked("recording.keep_transcript_days"), move || {
        [7, 30, 90, 180, 365, -1]
            .into_iter()
            .map(|days| {
                let pick: Pick = Rc::new(move |window: &mut Window, cx: &mut App| {
                    if days <= 0 || days == now {
                        return set(days, cx);
                    }
                    let model = app::model(cx).read(cx);
                    let old = noforgetti_core::retention::old_transcripts(&model.entries, days, noforgetti_core::note::local_now().date()).count();
                    let mut text = t(
                        "Transcript and audio of a conversation are then deleted for good after {}. Summary, action items and your notes stay. A conversation without a summary stays as it is.",
                        "Transkript und Audio eines Gesprächs werden dann nach {} endgültig gelöscht. Zusammenfassung, Aufgaben und deine Notizen bleiben. Ein Gespräch ohne Zusammenfassung bleibt, wie es ist.",
                    ).replace("{}", &i18n::count(days as u64, "day", "days", "Tag", "Tagen"));
                    if old > 0 {
                        text += &format!(" {}", t("{} are older already: theirs go now.", "{} sind schon älter: Bei ihnen passiert das jetzt gleich.").replace("{}", &i18n::count(old as u64, "conversation", "conversations", "Gespräch", "Gespräche")));
                    }
                    confirm(window, cx, t("Delete old transcripts?", "Alte Transkripte löschen?").into(), text, t("Delete", "Löschen"), true, move |_, cx| set(days, cx));
                });
                (label(days), days == now || days <= 0 && now <= 0, pick)
            })
            .collect()
    })
}

fn recording(m: &Model, cx: &App) -> Div {
    let c = &m.config.recording;
    page(t("Recording", "Aufnahme"), None, cx).child(group(Some(t("While recording", "Während der Aufnahme")), false, [
            Some(switch_row(Lucide::Eye, t("Show the small display", "Kleine Anzeige zeigen"),
                Some(t("At the edge of the screen, with time, pause and stop.", "Am Bildschirmrand, mit Zeit, Pause und Stopp.").into()),
                switch(m, "recording.show_pill", c.show_pill, |c, v| c.recording.show_pill = v), cx)),
            // A Mac no longer keeps windows out of recordings of the screen.
            (!cfg!(target_os = "macos")).then(|| switch_row(Lucide::EyeOff, t("Hide in screen shares", "In Bildschirmfreigaben verbergen"),
                Some(t("The others then can't see the card and the small display.", "Karte und Anzeige sind für die anderen dann nicht zu sehen.").into()),
                switch(m, "recording.hide_in_screen_share", c.hide_in_screen_share, |c, v| c.recording.hide_in_screen_share = v), cx)),
            Some(switch_row(Lucide::Users, t("Take names from the call", "Namen aus dem Gespräch übernehmen"),
                Some(if cfg!(target_os = "macos") {
                    t("Reads in the window of Teams, Zoom and Google Meet who is there, who is speaking and whether you are muted. That stays on your computer. macOS calls the permission for it Accessibility.", "Liest im Fenster von Teams, Zoom und Google Meet, wer dabei ist, wer spricht und ob du stumm bist. Das bleibt auf deinem Rechner. Die Erlaubnis dafür heißt in macOS „Bedienungshilfen“.")
                } else {
                    t("Reads in the window of Teams, Zoom and Google Meet who is there, who is speaking and whether you are muted. That stays on your computer.", "Liest im Fenster von Teams, Zoom und Google Meet, wer dabei ist, wer spricht und ob du stumm bist. Das bleibt auf deinem Rechner.")
                }.into()),
                names_switch(m, c.read_call_window), cx)),
            Some(row_i(Lucide::Keyboard, t("Start and stop recording", "Aufnahme starten und beenden"),
                Some(super::chrome::hotkey_note(Which::Record, t("Works everywhere, even when the window is closed.", "Gilt überall, auch wenn das Fenster zu ist."), m)),
                super::chrome::hotkey_control(Which::Record, &c.hotkey_record, m, cx), cx)),
            Some(row_i(Lucide::Keyboard, t("Discard recording", "Aufnahme verwerfen"),
                Some(super::chrome::hotkey_note(Which::Discard, t("Asks first.", "Fragt vorher nach."), m)),
                super::chrome::hotkey_control(Which::Discard, &c.hotkey_discard, m, cx), cx)),
        ].into_iter().flatten().collect(), cx))
        .child(devices_group(m, cx))
        .child(group(Some(t("Recordings", "Aufnahmen")), false, vec![
            row_i(Lucide::HardDrive, t("Keep audio", "Audio aufbewahren"),
                Some(t("For listening again. One hour takes about 100 MB. The note always stays.", "Zum Nachhören. Eine Stunde braucht etwa 100 MB. Die Notiz bleibt immer.").into()),
                select("keep-audio",
                    match c.keep_audio_days {
                        0 => t("Never", "Nie").to_string(),
                        -1 => t("Forever", "Immer").to_string(),
                        d => i18n::count(d as u64, "day", "days", "Tag", "Tage"),
                    },
                    c.keep_audio_days, m.policy.locked("recording.keep_audio_days"),
                    || vec![(0, t("Never", "Nie").into()), (7, t("7 days", "7 Tage").into()), (30, t("30 days", "30 Tage").into()), (90, t("90 days", "90 Tage").into()), (-1, t("Forever", "Immer").into())],
                    |c, v| c.recording.keep_audio_days = v),
                cx),
            row_i(Lucide::FileX, t("Keep transcripts", "Transkripte aufbewahren"),
                Some(t("After that the words and the audio go. The summary and your notes stay.", "Danach gehen Wortlaut und Audio. Zusammenfassung und deine Notizen bleiben.").into()),
                keep_transcripts(m),
                cx),
            row_i(Lucide::Timer, t("Discard short recordings", "Kurze Aufnahmen verwerfen"),
                Some(t("Test calls, for example.", "Zum Beispiel Testanrufe.").into()),
                select("min-seconds",
                    if c.minimum_seconds == 0 { t("never", "nie").to_string() } else { t("under {} seconds", "unter {} Sekunden").replace("{}", &c.minimum_seconds.to_string()) },
                    c.minimum_seconds, m.policy.locked("recording.minimum_seconds"),
                    || [0u32, 10, 20, 30, 60].into_iter().map(|s| (s, if s == 0 { t("never", "nie").to_string() } else { t("under {} seconds", "unter {} Sekunden").replace("{}", &s.to_string()) })).collect(),
                    |c, v| c.recording.minimum_seconds = v),
                cx),
        ], cx))
}

// ---- Automatik ---------------------------------------------------------------------------------------------------------

/// The "Automatik" page: what happens when a call starts, which apps count as one, and the conversations the card was
/// told to remember. A banner on top while the automatic is paused, with the way to switch it back on.
pub fn auto_page(m: &Model, cx: &App) -> AnyElement {
    let c = &m.config.recording;
    let mode_locked = m.policy.locked("recording.start_mode");
    let mode = |id: &'static str, title, desc, badge, value: &'static str| {
        choice(id, title, desc, badge, c.start_mode == value, mode_locked, move |_, cx| {
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.recording.start_mode = value.into()))
        }, cx)
    };
    let paused = c.automation_paused_until.filter(|until| *until > crate::recording::unix_now());
    page(t("Auto-record", "Automatik"), Some(t(
        "Noforgetti notices calls by itself. Here you decide what happens then.",
        "Noforgetti erkennt Gespräche von selbst. Hier legst du fest, was dann passiert.")), cx)
        .children(paused.map(|until| {
            let text = if until == u64::MAX {
                t("Auto-record is paused until you switch it back on.", "Die Automatik ist pausiert, bis du sie wieder einschaltest.").to_string()
            } else {
                t("Auto-record is paused until {}.", "Die Automatik ist pausiert bis {}.").replace("{}", &crate::tray::until_text(until))
            };
            super::widgets::notice_card(text, Button::new("auto-on").label(t("Switch back on", "Wieder einschalten")).small().primary()
                .on_click(|_, _, cx| crate::tray::resume_automatic(cx)), cx)
        }))
        .child(
            group(Some(t("When a call starts", "Wenn ein Gespräch beginnt")), mode_locked, vec![
                mode("mode-ask", t("Ask first", "Erst fragen"),
                    t("Records at once and asks you: keep or discard?", "Nimmt sofort auf und fragt dich: behalten oder verwerfen?"),
                    Some(t("Recommended", "Empfohlen")), "Ask"),
                mode("mode-always", t("Always record", "Immer aufnehmen"),
                    t("Every detected call is recorded.", "Jedes erkannte Gespräch wird aufgenommen."),
                    None, "Always"),
                mode("mode-manual", t("Only by hand", "Nur von Hand"),
                    t("Nothing starts by itself. You press “Record”.", "Nichts startet von selbst. Du drückst auf „Aufnehmen“."),
                    None, "Manual"),
            ], cx),
        )
        .child(apps_group(m, cx))
        .child(remembered_group(m, cx))
        .into_any_element()
}

/// "Erkannte Apps": which apps start a recording, a list that opens under its row, and the remembered meetings.
fn apps_group(m: &Model, cx: &App) -> Div {
    let c = &m.config.recording;
    let locked = m.policy.locked("recording.disabled_apps");
    let mut rows: Vec<AnyElement> = Vec::new();
    for (key, g) in [("apps-meetings", Group::Meetings), ("apps-phone", Group::Phone)] {
        let apps: Vec<_> = detect::apps::here().filter(|a| a.group == g).collect();
        let on = apps.iter().filter(|a| a.is_on(&c.disabled_apps)).count();
        // Up to five names in full, else the first three and "and 13 more".
        let names: Vec<&str> = apps.iter().map(|a| a.short).collect();
        let summary = if names.len() <= 5 {
            names.join(", ")
        } else {
            format!("{} {}", names[..3].join(", "), t("and {} more", "und {} weitere").replace("{}", &(names.len() - 3).to_string()))
        };
        let open = m.settings.is_open(key);
        rows.push(row(g.label(), Some(summary.into()), opener(key, t("{} of {}", "{} von {}").replacen("{}", &on.to_string(), 1).replacen("{}", &apps.len().to_string(), 1), open), cx));
        if open {
            for app in apps {
                let place = match (app.windows.is_empty(), app.browser_title.is_some()) {
                    // The Mac says that a page is in a call, not which one it is.
                    _ if cfg!(target_os = "macos") => (app.id == "Browser").then(|| t("Every call in the browser", "Jedes Gespräch im Browser")),
                    (true, true) => Some(t("In the browser", "Im Browser")),
                    (false, true) => Some(t("App and browser", "App und Browser")),
                    _ => None,
                };
                let id = app.id;
                rows.push(row(app.name, place.map(Into::into),
                    Calm::new(SharedString::from(format!("app-{id}"))).label(app.name).checked(app.is_on(&c.disabled_apps)).disabled(locked).on_click(move |on: &bool, _, cx| {
                        let on = *on;
                        app::model(cx).update(cx, |m, cx| m.set(cx, |c| {
                            c.recording.disabled_apps.retain(|d| !d.eq_ignore_ascii_case(id));
                            if !on {
                                c.recording.disabled_apps.push(id.to_string());
                            }
                        }));
                    }), cx));
            }
        }
    }
    group(Some(t("Detected apps", "Erkannte Apps")), locked, rows, cx)
}

/// The titles the card was told "always" or "never" for, open as two lists, each with "Vergessen".
fn remembered_group(m: &Model, cx: &App) -> Div {
    let c = &m.config.recording;
    let locked = m.policy.locked("recording.disabled_apps");
    let mut rows: Vec<AnyElement> = Vec::new();
    if c.always_titles.is_empty() && c.never_titles.is_empty() {
        rows.push(row(t("None yet", "Noch keine"),
            Some(t("When a call starts, you can choose “don't ask again” on the card. Such calls are listed here.", "Beginnt ein Gespräch, kannst du auf der Karte „nicht mehr fragen“ wählen. Solche Gespräche stehen dann hier.").into()), div(), cx));
    }
    for (titles, is_always) in [(&c.always_titles, true), (&c.never_titles, false)] {
        for (i, title) in titles.iter().enumerate() {
            let forget = title.clone();
            rows.push(row(title.clone(), Some(if is_always { t("Always record", "Immer aufnehmen") } else { t("Never record", "Nie aufnehmen") }.into()),
                Button::new(SharedString::from(format!("forget-{is_always}-{i}"))).label(t("Forget", "Vergessen")).small().outline().disabled(locked).on_click(move |_, _, cx| {
                    let forget = forget.clone();
                    app::model(cx).update(cx, |m, cx| m.set(cx, |c| {
                        let list = if is_always { &mut c.recording.always_titles } else { &mut c.recording.never_titles };
                        list.retain(|t| *t != forget);
                    }));
                }), cx));
        }
    }
    group(Some(t("Remembered conversations", "Gemerkte Gespräche")), locked, rows, cx)
}

fn devices_group(m: &Model, cx: &App) -> Div {
    let c = &m.config.recording;
    let default = t("Default device", "Standardgerät");
    let device = |id: &'static str, side: Side, current: &str, locked: bool, set: fn(&mut Config, String)| {
        let label = if current.is_empty() { default.to_string() } else { current.to_string() };
        select(id, label, current.to_string(), locked, move || {
            let mut all = vec![(String::new(), default.to_string())];
            all.extend(recorder::list_devices(side).into_iter().map(|n| (n.clone(), n)));
            all
        }, set)
    };
    let recording_now = crate::recording::state(cx).read(cx).active.is_some();
    let mut rows = vec![
        row_i(Lucide::Mic, t("Microphone", "Mikrofon"), Some(t("Your voice.", "Deine Stimme.").into()),
            device("mic", Side::Mic, &c.microphone, m.policy.locked("recording.microphone"), |c, v| c.recording.microphone = v), cx),
    ];
    // On the Mac everything that is played is heard, on whichever device.
    if !cfg!(target_os = "macos") {
        rows.push(row_i(Lucide::Headphones, t("Speakers or headset", "Lautsprecher oder Headset"), Some(t("This is where you hear the others.", "Hier hörst du die anderen.").into()),
            device("playback", Side::System, &c.playback, m.policy.locked("recording.playback"), |c, v| c.recording.playback = v), cx));
    }
    // Not while a real recording runs: it holds the devices.
    if !recording_now {
        let checking = m.settings.sound.is_some();
        rows.push(row_i(Lucide::AudioLines, t("Check sound", "Ton prüfen"),
            Some(if checking { t("Say something and play something. Both levels should move.", "Sag etwas und spiel etwas ab. Beide Pegel sollten sich bewegen.") } else { t("Shows both levels without recording.", "Zeigt beide Pegel, ohne aufzunehmen.") }.into()),
            Button::new("sound-check").label(if checking { t("Stop", "Stopp") } else { t("Check", "Prüfen") }).small().outline()
                .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.toggle_sound_check(cx))), cx));
        if let Some(s) = &m.settings.sound {
            rows.push(wide_row(v_flex().gap_2().when(s.nothing_heard(), |el| el.child(Label::new(super::onboarding::silent_microphone()).text_sm().text_color(cx.theme().warning))).child(meter("meter-mic", t("Me", "Ich"), s.mic, cx)).child(meter("meter-system", t("Participants", "Teilnehmer"), s.system, cx))));
        }
    }
    group(Some(t("Devices", "Geräte")), false, rows, cx)
}

// ---- General ---------------------------------------------------------------------------------------------------------

fn general(m: &Model, cx: &App) -> Div {
    let c = &m.config.general;
    let folder = m.config.notes_dir().display().to_string();
    let language_name = |code: &str| match code {
        "de" => "Deutsch".to_string(),
        "en" => "English".to_string(),
        _ => format!("{} ({})", t("Same as system", "Wie das System"), if i18n::system_is_german() { "Deutsch" } else { "English" }),
    };
    page(t("General", "Allgemein"), None, cx)
        .child(group(Some(t("Notes", "Notizen")), m.policy.locked("general.notes_folder"), vec![
            row_i(Lucide::FolderOpen, t("Notes folder", "Notizen-Ordner"), Some(middle_cut(&folder, 52).into()),
                h_flex().gap_2()
                    .child(Button::new("open-notes").label(t("Open", "Öffnen")).small().outline().on_click(|_, _, cx| super::open_notes_folder(cx)))
                    .child(Button::new("change-notes").label(t("Change…", "Ändern…")).small().outline().disabled(m.policy.locked("general.notes_folder")).on_click(|_, window, cx| super::pick_notes_folder(window, cx))),
                cx),
            {
                let watched = c.watch_folder.trim().to_string();
                let locked = m.policy.locked("general.watch_folder");
                let detail = if watched.is_empty() {
                    t("New audio files put there are transcribed by themselves, for example recordings a phone syncs.", "Neue Audiodateien darin werden von selbst transkribiert, etwa Aufnahmen, die ein Handy dorthin synchronisiert.").to_string()
                } else if m.shell.watch_missing {
                    format!("{} · {}", middle_cut(&watched, 52), t("cannot be reached right now", "gerade nicht erreichbar"))
                } else {
                    middle_cut(&watched, 52)
                };
                row_i(Lucide::FolderInput, t("Watched folder", "Beobachteter Ordner"), Some(detail.into()),
                    h_flex().gap_2()
                        .when(!watched.is_empty(), |el| el.child(Button::new("watch-off").label(t("Stop watching", "Nicht mehr beobachten")).small().outline().disabled(locked)
                            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.general.watch_folder = String::new()))))
                        )
                        .child(Button::new("watch-pick").label(if watched.is_empty() { t("Choose…", "Wählen…") } else { t("Change…", "Ändern…") }).small().outline().disabled(locked)
                            .on_click(|_, window, cx| super::pick_watch_folder(window, cx))),
                    cx)
            },
        ], cx))
        .child(group(Some(t("You", "Du")), false, vec![
            row_i(Lucide::UserRound, t("Your name", "Dein Name"), Some(t("Appears in new notes and summaries instead of “Me”.", "Steht in neuen Notizen und Zusammenfassungen statt „Ich“.").into()),
                div().w(crate::theme::scaled(208.)).child(Input::new(&super::settings_state::ui(cx).name).field(cx).aria_label(t("Your name", "Dein Name"))), cx),
        ], cx))
        .child(group(Some(t("Calendar", "Kalender")), false, crate::calendar::rows(m, cx), cx))
        .child(group(Some(t("Language and appearance", "Sprache und Darstellung")), false, vec![
            row_i(Lucide::Globe, t("Language of the app", "Sprache der App"), Some(t("For menus, windows and new notes.", "Für Menüs, Fenster und neue Notizen.").into()),
                select("language", language_name(&c.language), c.language.clone(), m.policy.locked("general.language"),
                    move || ["auto", "de", "en"].map(|l| (l.to_string(), language_name(l))).to_vec(),
                    |c, v| c.general.language = v), cx),
            row_i(Lucide::Palette, t("Appearance", "Darstellung"), None,
                super::segmented("appearance",
                    vec![("System".to_string(), t("System", "System").to_string()), ("Light".into(), t("Light", "Hell").into()), ("Dark".into(), t("Dark", "Dunkel").into())],
                    c.appearance.clone(), m.policy.locked("general.appearance"), |c, v| c.general.appearance = v, cx), cx),
        ], cx))
        .child(group(Some(t("Start and notices", "Start und Hinweise")), false, vec![
            switch_row(Lucide::Power, t("Start at login", "Beim Anmelden starten"),
                Some(match (c.autostart && m.shell.autostart_off_elsewhere, cfg!(target_os = "macos")) {
                    (false, _) => t("Noforgetti is then ready for your calls.", "Noforgetti ist dann gleich bereit für deine Gespräche."),
                    (true, true) => t("Switched off in the System Settings, under Login Items. You can allow it again there.", "In den Systemeinstellungen unter „Anmeldeobjekte“ ausgeschaltet. Dort kannst du es wieder erlauben."),
                    (true, false) => t("Switched off in the Task Manager. Switch it off and on again here, and it starts again.", "Im Task-Manager ausgeschaltet. Schalte es hier aus und wieder ein, dann startet es wieder mit."),
                }.into()),
                switch(m, "general.autostart", c.autostart, |c, v| c.general.autostart = v), cx),
            switch_row(Lucide::Bell, t("Notifications", "Benachrichtigungen"),
                Some(t("Only when there is something you can do: note ready, problem, update.", "Nur, wenn du etwas tun kannst: fertige Notiz, Problem, Update.").into()),
                switch(m, "general.notifications", c.notifications, |c, v| c.general.notifications = v), cx),
        ], cx))
}

// ---- AI assistants -------------------------------------------------------------------------------------------------------

/// For AI assistants (MCP): the snippet to copy into an assistant's settings, shown at once.
fn assistants(m: &Model, cx: &App) -> Div {
    let _ = m;
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "noforgetti".into());
    let snippet = format!("{{\n  \"mcpServers\": {{\n    \"noforgetti\": {{\n      \"command\": {},\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}", serde_json_string(&exe));
    let copy = snippet.clone();
    page(t("AI assistants", "KI-Assistenten"), Some(t(
        "Let Claude Desktop, Cursor and others look things up in your notes. They can read, but not change anything.",
        "Lass Claude Desktop, Cursor und andere in deinen Notizen nachschlagen. Sie können lesen, aber nichts ändern.")), cx)
        .child(group(Some(t("Connect an assistant (MCP)", "Assistenten verbinden (MCP)")), false, vec![
            wide_row(v_flex().gap_3()
                .child(muted(t("Add this to the settings of your assistant:", "Trag das in die Einstellungen deines Assistenten ein:"), cx))
                .child(muted(t("In VS Code the first word is “servers” instead of “mcpServers”.", "In VS Code heißt das erste Wort „servers“ statt „mcpServers“."), cx))
                .child(div().p_3().rounded(px(8.)).bg(cx.theme().muted).font_family(cx.theme().mono_font_family.clone()).child(Label::new(snippet).text_sm()))
                .child(h_flex().child(Button::new("mcp-copy").label(t("Copy", "Kopieren")).small().outline().on_click(move |_, _, cx| crate::clipboard::copy_text(copy.clone(), cx))))),
            wide_row(muted(t("What the assistant reads goes to its own provider. Noforgetti itself sends nothing.", "Was der Assistent liest, geht an seinen eigenen Anbieter. Noforgetti selbst sendet nichts."), cx)),
        ], cx))
}

/// A string as JSON text, for the assistant's settings snippet (backslashes in Windows paths).
fn serde_json_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// "25.12. 16:20" from the log's "2026-12-25 16:20:07".
fn when(at: &str) -> String {
    let parts = || {
        let date = at.get(..10)?;
        let mut n = date.split('-').map(|p| p.parse::<i32>().ok());
        let (y, m, d) = (n.next()??, n.next()??, n.next()??);
        let day = time::Date::from_calendar_date(y, u8::try_from(m).ok()?.try_into().ok()?, u8::try_from(d).ok()?).ok()?;
        Some(format!("{} {}", crate::tray::day(day, false), at.get(11..16)?))
    };
    parts().unwrap_or_else(|| at.to_string())
}

/// Models brought in on a stick, and a folder with app and models for a computer that never goes online.
fn without_internet(m: &Model, cx: &App) -> Vec<AnyElement> {
    use crate::offline::{self, Kind};
    let job = m.settings.carrying.as_ref();
    let control = |kind: Kind, id: &'static str, label: &'static str, start: fn(&mut App)| match job {
        Some(job) if job.kind == kind => h_flex().gap_3().items_center()
            .child(muted(job.progress.text(), cx))
            .child(Button::new((id, 1usize)).label(t("Cancel", "Abbrechen")).small().outline().on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.stop_carrying(cx))))
            .into_any_element(),
        _ => Button::new(id).label(label).small().outline().disabled(job.is_some()).on_click(move |_, _, cx| start(cx)).into_any_element(),
    };
    let load = m.load_to_pack();
    let mut rows = vec![
        row_i(Lucide::FolderInput, t("Bring in models", "Modelle einlesen"),
            Some(t("From a stick or a folder, also just as downloaded elsewhere. Every file is checked.", "Von einem Stick oder aus einem Ordner, auch so, wie sie woanders heruntergeladen wurden. Jede Datei wird geprüft.").into()),
            control(Kind::Bring, "bring-models", t("Choose…", "Auswählen…"), offline::pick_models), cx),
        row_i(Lucide::HardDrive, t("Offline package", "Offline-Paket"),
            Some(t("App and models in one folder, {}. Take it to the other computer and open Noforgetti in it: nothing goes online there.", "App und Modelle in einem Ordner, {}. Bring ihn auf den anderen Rechner und öffne darin Noforgetti: Dort geht nichts ins Internet.")
                .replace("{}", &noforgetti_core::i18n::size(load.size())).into()),
            control(Kind::Pack, "pack-offline", t("Create…", "Erstellen…"), offline::pick_pack_folder), cx),
    ];
    if noforgetti_core::summary::local::supported() {
        rows.push(row(t("With summaries", "Mit Zusammenfassungen"),
            Some(t("Adds the built-in model that writes them.", "Legt das eingebaute Modell dazu, das sie schreibt.").into()),
            Calm::new("pack-summaries").label(t("With summaries", "Mit Zusammenfassungen")).checked(load.summaries.is_some()).disabled(job.is_some()).on_click(|on: &bool, _, cx| {
                let on = *on;
                app::model(cx).update(cx, |m, cx| {
                    m.settings.pack_summaries = Some(on);
                    cx.notify();
                })
            }), cx));
    }
    rows
}

// ---- Privacy -----------------------------------------------------------------------------------------------------------

fn privacy(m: &Model, cx: &App) -> Div {
    let p = &m.config.privacy;
    let offline = p.offline;
    let state = |text: &str| muted(text.to_string(), cx).into_any_element();
    let off = || state(t("Off", "Aus"));
    let speech = noforgetti_core::models::selected(&m.config.transcription.model);
    let speech_done = noforgetti_core::models::missing(speech, m.config.transcription.separate_speakers).is_empty();
    let online = match noforgetti_core::summary::destination(&m.config) {
        noforgetti_core::summary::Destination::Online(who) => Some(who),
        _ => None,
    };
    let mut rows: Vec<AnyElement> = vec![
        switch_row(Lucide::WifiOff, t("Offline mode", "Offline-Modus"),
            Some(t("Noforgetti then opens no connection at all. Only a model you click on is still loaded, after a question.", "Noforgetti öffnet dann keine einzige Verbindung. Nur ein Modell, das du anklickst, wird nach einer Rückfrage noch geladen.").into()),
            Calm::new("privacy.offline").checked(offline).disabled(m.policy.locked("privacy.offline")).on_click(|on: &bool, window, cx| crate::offline::switch(*on, window, cx)), cx),
        row_i(Lucide::ArrowDown, t("Download speech models", "Sprachmodelle laden"),
            Some(t("Once, from Hugging Face and GitHub.", "Einmalig, von Hugging Face und GitHub.").into()),
            if speech_done { state(t("Done", "Erledigt")) } else if offline { off() } else { state(t("On", "An")) }, cx),
        row_i(Lucide::RefreshCw, t("Check for updates", "Nach Updates suchen"),
            Some(t("At the start and once a day at GitHub, without personal data.", "Beim Start und einmal am Tag bei GitHub, ohne persönliche Daten.").into()),
            if offline { off() } else { switch(m, "updates.auto", m.config.updates.auto, |c, v| c.updates.auto = v).label(t("Check for updates", "Nach Updates suchen")).into_any_element() }, cx),
        row_i(Lucide::Cloud, t("Summary through an online service", "Zusammenfassung über einen Online-Dienst"),
            Some(match (m.config.summary.provider.as_str(), &online) {
                (_, None) => t("Not set up.", "Nicht eingerichtet.").into(),
                ("api", _) => t("The transcript goes to the chosen provider.", "Das Transkript geht an den gewählten Anbieter.").into(),
                (_, Some(who)) => t("The transcript goes to {}.", "Das Transkript geht an {}.").replace("{}", who).into(),
            }),
            h_flex().gap_3().items_center()
                .child(if online.is_some() && !offline { state(t("On", "An")) } else { off() })
                .child(Button::new("change-summary").label(t("Change", "Ändern")).small().outline().on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::Summary, cx)))), cx),
        row_i(Lucide::CalendarDays, t("Read your calendar", "Deinen Kalender lesen"),
            Some(if !m.fetches_calendar() {
                if m.calendar.links.is_empty() { t("Not set up.", "Nicht eingerichtet.") } else { t("Only on this Mac.", "Nur auf diesem Mac.") }.into()
            } else {
                t("Fetched from your calendar at start, with each recording and every quarter of an hour. Nothing from your conversations is sent.", "Wird beim Start, bei jeder Aufnahme und jede Viertelstunde von deinem Kalender geholt. Aus deinen Gesprächen wird nichts gesendet.").into()
            }),
            if !m.fetches_calendar() || offline { off() } else { state(t("On", "An")) }, cx),
        row_i(Lucide::MessageSquare, t("Send feedback", "Feedback senden"),
            Some(t("Only when you click “Send”.", "Nur, wenn du auf „Senden“ klickst.").into()),
            if offline { off() } else { state(t("On click", "Auf Klick")) }, cx),
        row_i(Lucide::Bug, t("Send crash reports", "Absturzberichte senden"),
            Some(t("The error and the last lines of the log, cleaned of names. No recordings, no transcripts.", "Der Fehler und die letzten Zeilen des Protokolls, von Namen bereinigt. Keine Aufnahmen, keine Transkripte.").into()),
            if offline { off() } else { switch(m, "privacy.crash_reports", p.crash_reports, |c, v| c.privacy.crash_reports = v).label(t("Send crash reports", "Absturzberichte senden")).into_any_element() }, cx),
    ];
    if noforgetti_core::license::current(noforgetti_core::license::today()).is_some() {
        rows.push(row_i(Lucide::KeyRound, t("Renew licence", "Lizenz verlängern"),
            Some(t("Shortly before it runs out, sends only the licence number.", "Kurz vor Ablauf, sendet nur die Lizenznummer.").into()),
            if offline { off() } else { state(t("On", "An")) }, cx));
    }
    if offline {
        rows.push(wide_row(muted(t("Offline mode is on: no updates, no online summaries, no feedback.", "Offline-Modus ist an: keine Updates, keine Online-Zusammenfassung, kein Feedback."), cx)));
    }
    rows.push(wide_row(muted(t("There are no other connections. Each one is written down below as it happens.",
        "Mehr Verbindungen gibt es nicht. Jede steht unten im Protokoll, sobald sie passiert."), cx)));
    let notice_text = m.config.consent_notice();
    let notice_default = notice_text == noforgetti_core::config::default_consent_notice();
    let journal = noforgetti_core::http::journal::recent(8);
    let latest = if journal.is_empty() {
        wide_row(muted(t("None yet. Every connection to the internet appears here with its time, server and result.",
            "Noch keine. Jede Verbindung ins Internet erscheint hier mit Zeit, Server und Ergebnis."), cx))
    } else {
        wide_row(v_flex().gap_3().children(journal.iter().enumerate().map(|(i, e)| {
            h_flex().id(("connection", i)).gap_4().items_center().justify_between()
                .child(v_flex().min_w_0().gap(px(2.))
                    .child(Label::new(e.purpose()).text_sm().font_medium())
                    .child(super::widgets::hint(format!("{} · {}", e.host, when(&e.at)), cx)))
                .child(super::widgets::hint(e.result(), cx).flex_none())
        })))
    };
    let connections = vec![
        latest,
        row_i(Lucide::ScrollText, t("Whole log", "Ganzes Protokoll"),
            Some(t("Every connection with time, server and path. Check it against your firewall.",
                "Jede Verbindung mit Zeit, Server und Pfad. Prüf es gern mit deiner Firewall nach.").into()),
            Button::new("open-connections").label(t("Open", "Öffnen")).small().outline().on_click(|_, _, cx| {
                let file = noforgetti_core::http::journal::file();
                // No connection yet, no file: then the folder it will be in.
                let target = if file.exists() { file } else { noforgetti_core::paths::logs_dir() };
                let _ = std::fs::create_dir_all(noforgetti_core::paths::logs_dir());
                cx.open_with_system(&target);
            }), cx),
        wide_row(muted(t("Downloads from GitHub and Hugging Face are passed on to their download servers; a firewall shows those too.",
            "Downloads von GitHub und Hugging Face werden an deren Download-Server weitergereicht; eine Firewall zeigt auch diese."), cx)),
    ];
    page(t("Privacy", "Datenschutz"),
        Some(t("Recording, transcript and note are made on this computer and stay here.",
               "Aufnahme, Transkript und Notiz entstehen auf diesem Rechner und bleiben hier.")), cx)
        .child(group(Some(t("What goes online", "Was ins Internet geht")), false, rows, cx))
        .child(group(Some(t("Computers without internet", "Rechner ohne Internet")), false, without_internet(m, cx), cx))
        .child(group(Some(t("Latest connections", "Letzte Verbindungen")), false, connections, cx))
        .child(group(Some(t("Consent", "Einverständnis")), false, vec![
            switch_row(Lucide::BellRing, t("Remind me when a recording starts", "Beim Start einer Aufnahme erinnern"),
                Some(t("One line on the card: “Does everyone know?”", "Ein Satz auf der Karte: „Wissen alle Bescheid?“").into()),
                switch(m, "privacy.consent_reminder", p.consent_reminder, |c, v| c.privacy.consent_reminder = v), cx),
            row_i(Lucide::MessageSquare, t("Notice for the chat", "Hinweis für den Chat"),
                Some(t("Copied with one click from the card or the icon.", "Über die Karte oder das Symbol mit einem Klick kopiert.").into()),
                h_flex().gap_2()
                    .child(Button::new("notice-copy").label(t("Copy", "Kopieren")).small().outline().on_click(move |_, _, cx| crate::clipboard::copy_text(notice_text.clone(), cx)))
                    .child(Button::new("notice-reset").label(t("Reset", "Zurücksetzen")).small().outline().disabled(notice_default).on_click(|_, window, cx| {
                        app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.privacy.consent_notice = String::new()));
                        let text = noforgetti_core::config::default_consent_notice();
                        ui(cx).notice.clone().update(cx, |f, cx| f.set_value(text, window, cx));
                        app::model(cx).update(cx, |m, _| m.say(Tone::Success, t("Default text restored", "Standardtext wiederhergestellt")));
                    })), cx),
            wide_row(Textarea::new(&ui(cx).notice).field(cx).aria_label(t("Notice for the chat", "Hinweis für den Chat"))),
        ], cx))
}
