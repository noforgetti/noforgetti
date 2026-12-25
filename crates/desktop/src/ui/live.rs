//! "Live": the page for a running call and for the minutes after it. Header with the clock and
//! the controls, the title, two level meters, the live transcript on the left and the user's own notes on the
//! right. After the stop it says that the note is being written, then opens it.

use super::widgets::OwnMenu as _;
use super::widgets::muted;
use crate::app::{self, JobState, Route};
use crate::recording::{self as rec, After, Call, LiveStatus};
use crate::theme::{Brand, scaled};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::{clock, t};
use noforgetti_core::recorder::{Side, Warning};

pub struct LiveView {
    title: Entity<InputState>,
    notes: Entity<TextareaState>,
    /// The recording the two fields were last filled for.
    bound: Option<std::path::PathBuf>,
    lines: ScrollHandle,
    shown_lines: usize,
    /// The last few levels of each side, for the two small waveforms (one sample every `WAVE_STEP`).
    wave: [std::collections::VecDeque<f32>; 2],
    wave_at: Option<std::time::Instant>,
    _subs: Vec<Subscription>,
}

/// How many bars a waveform keeps (enough to fill the widest box; the oldest are cut off at the left), and how often
/// it moves on by one.
const WAVE_BARS: usize = 120;
const WAVE_STEP: std::time::Duration = std::time::Duration::from_millis(90);

impl LiveView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let call = rec::state(cx);
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(t("Title of the conversation", "Titel des Gesprächs")));
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx).rows(14).placeholder(t("One point per line. The summary builds on them.", "Ein Punkt pro Zeile. Die Zusammenfassung baut darauf auf."))
        });
        let _subs = vec![
            cx.observe(&call, |_, _, cx| cx.notify()),
            // The title is taken while typing: the call may end before the user leaves the field.
            cx.subscribe(&title, |_, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let text = input.read(cx).value().to_string();
                    cx.defer(move |cx| rec::set_title(cx, &text));
                }
            }),
            // "Wird beim Tippen gespeichert."
            cx.subscribe(&notes, |_, field, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = field.read(cx).value().to_string();
                    cx.defer(move |cx| rec::set_notes(cx, &text));
                }
            }),
        ];
        Self { title, notes, bound: None, lines: ScrollHandle::new(), shown_lines: 0, wave: Default::default(), wave_at: None, _subs }
    }

    /// A new recording starts with its own title and no notes; the live transcript starts too. A window opened again
    /// during the call shows what was typed before: an empty field would overwrite it at the next key.
    fn bind(&mut self, dir: Option<std::path::PathBuf>, title: String, window: &mut Window, cx: &mut Context<Self>) {
        if dir.is_some() && dir != self.bound {
            let typed = rec::read(cx, |c| c.live.notes.clone());
            self.title.update(cx, |s, cx| s.set_value(title, window, cx));
            self.notes.update(cx, |s, cx| s.set_value(typed, window, cx));
            self.bound = dir;
            cx.defer(rec::start_live);
            // Moves the two waveforms for as long as this recording runs.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(WAVE_STEP).await;
                    let runs = this.update(cx, |this, cx| {
                        cx.notify();
                        rec::read(cx, |c| c.active.as_ref().is_some_and(|a| Some(&a.dir) == this.bound.as_ref()))
                    });
                    if !runs.unwrap_or(false) {
                        break;
                    }
                }
            })
            .detach();
        } else if dir.is_some() && self.title.read(cx).value().trim() != title && rec::read(cx, |c| c.active.as_ref().is_some_and(|a| !a.named)) {
            // The call's real name turned up later.
            self.title.update(cx, |s, cx| s.set_value(title, window, cx));
        }
    }
}

/// 0..1 for the meter from an RMS value: speech sits around -35 to -15 dBFS.
fn level_fraction(rms: f32) -> f32 {
    ((20.0 * rms.max(1e-5).log10() + 60.0) / 50.0).clamp(0.0, 1.0)
}

/// One side's level as a small waveform: thin rounded bars that move from right to left, calm when nobody speaks.
/// Lime for the own voice, a quieter tone for the others; amber when that side stays silent.
fn meter(id: &'static str, label: &str, wave: &std::collections::VecDeque<f32>, mine: bool, warn: bool, cx: &App) -> impl IntoElement {
    let color = if warn { cx.theme().warning } else if mine { Brand::accent(cx) } else { cx.theme().muted_foreground };
    let pad = WAVE_BARS.saturating_sub(wave.len());
    h_flex()
        .id(id)
        .flex_1()
        .min_w_0()
        .h(scaled(44.))
        .px(px(16.))
        .gap(px(14.))
        .items_center()
        .rounded(px(12.))
        .border_1()
        .border_color(if warn { cx.theme().warning } else { cx.theme().border })
        .bg(cx.theme().group_box)
        .child(div().w(scaled(84.)).flex_none().child(muted(label.to_string(), cx)))
        .child(
            h_flex().flex_1().min_w_0().h(px(24.)).items_center().justify_end().gap(px(3.)).overflow_hidden().children(
                std::iter::repeat_n(0.0, pad).chain(wave.iter().copied()).enumerate().map(move |(i, rms)| {
                    let h = 3.0 + 21.0 * level_fraction(rms).powf(1.3);
                    div().id(("bar", i)).w(px(3.)).h(px(h)).flex_none().rounded_full().bg(color.opacity(if rms > 0.0 { 1.0 } else { 0.35 }))
                }),
            ),
        )
}

fn notice(text: String, button: Option<(&'static str, &'static str, fn(&mut App))>, cx: &App) -> impl IntoElement {
    h_flex()
        .id(SharedString::from(text.clone()))
        .w_full()
        .gap_3()
        .items_center()
        .px_4()
        .py_3()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().warning)
        .bg(cx.theme().group_box)
        .child(Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning))
        // A long text wraps instead of pushing the button out of the box.
        .child(div().flex_1().min_w_0().child(Label::new(text)))
        .when_some(button, |el, (id, label, act)| el.child(Button::new(id).flex_shrink_0().label(label).on_click(move |_, _, cx| act(cx))))
}

impl Render for LiveView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (dir, title) = rec::read(cx, |c| (c.active.as_ref().map(|a| a.dir.clone()), c.active.as_ref().map(|a| a.title.clone()).unwrap_or_default()));
        self.bind(dir, title, window, cx);
        let call_entity = rec::state(cx);
        let call = call_entity.read(cx);
        let model = app::model(cx);
        let m = model.read(cx);
        let page = v_flex().w_full().max_w(px(1100.)).mx_auto().gap(px(20.)).px(px(32.)).pt(px(24.)).pb(px(32.));

        // ---- header ----
        let Some(a) = &call.active else {
            self.wave = Default::default();
            self.wave_at = None;
            return page.child(self.after(call, m, cx)).into_any_element();
        };
        // The waveforms move on at a steady pace, whatever the rate of redraws; paused, they rest.
        let now = std::time::Instant::now();
        if !a.paused && self.wave_at.is_none_or(|at| now.duration_since(at) >= WAVE_STEP) {
            self.wave_at = Some(now);
            for (wave, level) in self.wave.iter_mut().zip([a.levels.0, a.levels.1]) {
                wave.push_back(level);
                while wave.len() > WAVE_BARS {
                    wave.pop_front();
                }
            }
        }
        let (dot, state_text) = if a.paused {
            (cx.theme().warning, format!("{} · {}", t("Paused", "Pausiert"), clock(a.seconds())))
        } else if a.receiving {
            (Brand::recording(cx), format!("{} · {}", t("Recording", "Aufnahme läuft"), clock(a.seconds())))
        } else {
            (cx.theme().warning, t("Starting …", "Starte …").to_string())
        };
        let header = h_flex()
            .w_full()
            .items_center()
            .gap_3()
            .child(div().size(px(10.)).rounded_full().bg(dot.opacity(0.22)).flex().items_center().justify_center().child(div().size(px(6.)).rounded_full().bg(dot)))
            .child(Label::new(state_text).text_size(scaled(22.)).line_height(scaled(30.)).font_semibold())
            .child(div().flex_1())
            // The card's question can be answered here too: the card itself is out of reach for the keyboard.
            .when(a.asking, |el| {
                el.child(Button::new("live-keep").rounded_full().px(px(16.)).label(t("Keep", "Behalten")).on_click(|_, _, cx| rec::keep(cx, false)))
            })
            // "Verwerfen" is one step away in a menu, not a neighbour of Pause and Stop that a hurried click can hit.
            .child(
                Button::new("live-more")
                    .ghost()
                    .icon(IconName::Ellipsis)
                    .accessibility_label(t("More", "Mehr"))
                    .tooltip(t("More", "Mehr"))
                    .dropdown_menu(|menu, _, _| {
                        menu.item(PopupMenuItem::new(t("Discard recording…", "Aufnahme verwerfen…")).on_click(|_, _, cx| rec::request_discard(cx)))
                    }),
            )
            .child(
                Button::new("live-pause")
                    .rounded_full()
                    .px(px(16.))
                    .label(if a.paused { t("Resume", "Weiter") } else { t("Pause", "Pause") })
                    .on_click(|_, _, cx| rec::pause_or_resume(cx)),
            )
            .child(
                Button::new("live-stop")
                    .primary()
                    .rounded_full()
                    .px(px(18.))
                    .child(Label::new(t("Stop", "Stopp")).text_sm().font_semibold().text_color(cx.theme().primary_foreground))
                    .accessibility_label(t("Stop", "Stopp"))
                    .on_click(|_, _, cx| rec::stop(cx)),
            );

        // ---- problems ----
        let mic_warn = a.warnings.iter().any(|w| matches!(w, Warning::MicSilent | Warning::MicBlocked));
        let sys_warn = a.warnings.contains(&Warning::SystemSilent);
        let warnings = v_flex()
            .gap_2()
            .children(a.warnings.iter().enumerate().map(|(i, w)| {
                let id = if i == 0 { "device-a" } else { "device-b" };
                let button = match w {
                    Warning::MicBlocked => (id, t("Open settings", "Einstellungen öffnen"), rec::open_mic_settings as fn(&mut App)),
                    _ => (id, t("Choose device", "Gerät wählen"), rec::choose_device as fn(&mut App)),
                };
                notice(w.text().to_string(), Some(button), cx).into_any_element()
            }))
            .when_some(a.write_failed.clone(), |el, e| {
                el.child(notice(format!("{} {e}", t("The recording cannot be saved. Is the disk full? Then free some space.", "Die Aufnahme lässt sich nicht speichern. Ist die Festplatte voll? Dann schaff etwas Platz.")), None, cx))
            });
        let device_notice = a.notice.clone().map(|text| {
            h_flex().gap_2().items_center().child(Icon::new(IconName::Info).small().text_color(Brand::accent(cx))).child(Label::new(text).text_sm()).into_any_element()
        });

        // ---- the two columns ----
        let (me, others) = (t("Me", "Ich"), t("Participants", "Teilnehmer"));
        // The last ten minutes or so: a whole day of lines would be laid out again for every step of the waveforms.
        const SHOWN: usize = 150;
        let count = call.live.lines.len();
        let first = count.saturating_sub(SHOWN);
        let lines = call.live.lines[first..].to_vec();
        // Follow the newest line, like a chat, but not away from someone who has scrolled up to read.
        if count != self.shown_lines {
            self.shown_lines = count;
            if -self.lines.offset().y >= self.lines.max_offset().y - px(60.) {
                self.lines.scroll_to_bottom();
            }
        }
        let live_status = match call.live.status {
            LiveStatus::Idle | LiveStatus::Loading => Some(t("Loading the speech model …", "Das Sprachmodell wird geladen …")),
            LiveStatus::NoModel => Some(t(
                "The preview needs the speech model, which is not on this computer yet. The note is written after the call.",
                "Die Vorschau braucht das Sprachmodell, das noch nicht auf diesem Rechner ist. Die Notiz entsteht nach dem Gespräch.",
            )),
            LiveStatus::Running if lines.is_empty() => Some(t("Waiting for speech …", "Warte auf Sprache …")),
            LiveStatus::Running => None,
        };
        let said = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(Label::new(t("What is being said", "Was gesagt wird")).font_semibold())
            .child(
                v_flex()
                    .id("live-lines")
                    .track_scroll(&self.lines)
                    .overflow_y_scroll()
                    .h(px(330.))
                    .gap(px(10.))
                    .p(px(16.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().group_box)
                    .when_some(live_status, |el, text| el.child(muted(text, cx)))
                    .children(lines.into_iter().enumerate().map(|(i, l)| {
                        let who = if l.side == Side::Mic { me } else { others };
                        // An id per line: two lines with the same speaker or words must not look like one element
                        // to the screen reader tree.
                        v_flex()
                            .id(("live-line", first + i))
                            .gap_0p5()
                            .child(Label::new(who.to_string()).text_xs().font_semibold().text_color(if l.side == Side::Mic { Brand::accent(cx) } else { cx.theme().muted_foreground }))
                            .child(Label::new(l.text))
                            .into_any_element()
                    })),
            )
            .child(muted(t("A preview. The finished note, with everyone told apart, comes after the call.", "Vorschau. Die fertige Notiz mit getrennten Stimmen kommt nach dem Gespräch."), cx));
        let notes = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(Label::new(t("Your notes", "Deine Notizen")).font_semibold())
            // As tall as the transcript beside it but quieter: no filled box, only a fine edge, so the transcript reads
            // as the main thing and this as a sheet to write on. The hint is the placeholder, so both columns end level.
            .child(
                Textarea::new(&self.notes).own_menu()
                    .aria_label(t("Your notes", "Deine Notizen"))
                    .h(px(330.))
                    .bg(transparent_black())
                    .border_color(cx.theme().border.opacity(0.6)),
            )
            .child(muted(t("Saved as you type.", "Wird beim Tippen gespeichert."), cx));

        page.child(header)
            // A pencil says the title can be changed; otherwise the field reads like fixed text.
            .child(Input::new(&self.title).own_menu().aria_label(t("Title", "Titel")).prefix(Icon::new(gpui_kit::assets::IconName::Pencil).small().text_color(cx.theme().muted_foreground)))
            .child(h_flex().w_full().gap(px(16.)).child(meter("meter-me", t("Me", "Ich"), &self.wave[0], true, mic_warn, cx)).child(meter("meter-others", t("Participants", "Teilnehmer"), &self.wave[1], false, sys_warn, cx)))
            .child(warnings)
            .children(device_notice)
            .child(h_flex().w_full().items_start().gap_6().child(said).child(notes))
            .into_any_element()
    }
}

impl LiveView {
    /// What the page says without a running call: the note being written, the note ready, or nothing to see.
    fn after(&self, call: &Call, m: &app::Model, cx: &App) -> AnyElement {
        let card = |body: AnyElement| {
            v_flex().gap_3().p_5().rounded_lg().border_1().border_color(cx.theme().border).bg(cx.theme().group_box).child(body)
        };
        match &call.after {
            After::Writing { job, .. } => {
                let percent = m.jobs.iter().find(|j| j.id == *job).and_then(|j| match j.state {
                    JobState::Transcribing(f) => Some((f * 100.0) as u32),
                    _ => None,
                });
                card(
                    v_flex()
                        .gap_3()
                        .child(Label::new(format!("{}{}", t("Recorded. Writing the note …", "Aufgenommen. Die Notiz wird geschrieben …"), percent.map_or(String::new(), |p| format!(" {p} %")))).text_lg().font_semibold())
                        .child(Progress::new("live-progress").value(percent.unwrap_or(0) as f32))
                        .child(h_flex().child(Button::new("to-history").label(t("To conversations", "Zu den Gesprächen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.go(Route::History, cx)))))
                        .into_any_element(),
                )
                .into_any_element()
            }
            After::Done { note, .. } => {
                let note = note.clone();
                let said = if call.live.notes.trim().is_empty() {
                    t("You can read it now.", "Du kannst sie jetzt lesen.")
                } else {
                    t("What you wrote during the call is in it.", "Was du im Gespräch notiert hast, steht darin.")
                };
                card(
                    v_flex()
                        .gap_3()
                        .child(Label::new(t("The note is ready", "Die Notiz ist fertig")).text_lg().font_semibold())
                        .child(muted(said, cx))
                        .child(h_flex().child(Button::new("open-note").primary().label(t("Open note", "Notiz öffnen")).on_click(move |_, _, cx| {
                            let note = note.clone();
                            app::model(cx).update(cx, |m, cx| m.open_note(note, Route::Live, cx));
                        })))
                        .into_any_element(),
                )
                .into_any_element()
            }
            After::TooShort => card(
                v_flex()
                    .gap_3()
                    .child(Label::new(t("Too short for a note", "Zu kurz für eine Notiz")).text_lg().font_semibold())
                    .child(muted(t("The recording lasted only a few seconds, so nothing was kept.", "Die Aufnahme dauerte nur ein paar Sekunden, deshalb wurde nichts gespeichert."), cx))
                    .child(h_flex().child(Button::new("live-again").primary().label(t("Record again", "Noch einmal aufnehmen")).on_click(|_, _, cx| rec::toggle(cx))))
                    .into_any_element(),
            )
            .into_any_element(),
            After::Failed { error, .. } => card(
                v_flex()
                    .gap_3()
                    .child(Label::new(t("The note could not be written", "Die Notiz ließ sich nicht schreiben")).text_lg().font_semibold())
                    .child(muted(error.clone(), cx))
                    .child(h_flex().child(Button::new("to-history").label(t("To conversations", "Zu den Gesprächen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.go(Route::History, cx)))))
                    .into_any_element(),
            )
            .into_any_element(),
            _ => card(
                v_flex()
                    .gap_3()
                    .child(Label::new(t("No recording is running", "Es läuft keine Aufnahme")).text_lg().font_semibold())
                    .child(muted(t("Start one with “Record”, or let Noforgetti notice the next call.", "Starte eine mit „Aufnehmen“, oder lass Noforgetti das nächste Gespräch erkennen."), cx))
                    .child(h_flex().child(Button::new("live-start").primary().label(t("Start recording", "Aufnahme starten")).on_click(|_, _, cx| rec::toggle(cx))))
                    .into_any_element(),
            )
            .into_any_element(),
        }
    }
}
