//! "Live": the page for a running call and for the minutes after it. Header with the clock and
//! the controls, the title, two level meters, the live transcript on the left and the user's own notes on the
//! right. After the stop it says that the note is being written, then opens it.

use super::widgets::Field as _;
use super::widgets::muted;
use crate::app::{self, Route};
use crate::recording::{self as rec, After, Call, LiveStatus};
use crate::theme::{Brand, scaled};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::DropdownMenu as _;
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

fn title_hint() -> &'static str {
    t("Title of the conversation", "Titel des Gesprächs")
}

fn notes_hint() -> &'static str {
    t("One point per line", "Ein Punkt pro Zeile")
}

impl LiveView {
    /// The fields keep the hints they were made with.
    pub fn language_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.title.update(cx, |s, cx| s.set_placeholder(title_hint(), window, cx));
        self.notes.update(cx, |s, cx| s.set_placeholder(notes_hint(), window, cx));
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let call = rec::state(cx);
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(title_hint()));
        let notes = cx.new(|cx| TextareaState::new(window, cx).rows(14).placeholder(notes_hint()));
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
fn meter(id: &'static str, label: &str, wave: &std::collections::VecDeque<f32>, mine: bool, warn: bool, button: Option<Button>, cx: &App) -> impl IntoElement {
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
        .children(button)
}

fn notice(text: String, icon: Icon, button: Option<(&'static str, &'static str, fn(&mut App))>, cx: &App) -> impl IntoElement {
    h_flex()
        .id(SharedString::from(text.clone()))
        .w_full()
        .gap_3()
        .items_center()
        .px_4()
        .py_3()
        .rounded(px(12.))
        .border_1()
        .border_color(cx.theme().warning)
        .bg(cx.theme().group_box)
        .child(icon.text_color(cx.theme().warning))
        // A long text wraps instead of pushing the button out of the box.
        .child(div().flex_1().min_w_0().child(Label::new(text)))
        .when_some(button, |el, (id, label, act)| el.child(Button::new(id).outline().small().flex_shrink_0().label(label).on_click(move |_, _, cx| act(cx))))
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
        // The title as large as on the finished note, to be typed over. The field is as wide as its words, so the pencil
        // stands right behind them.
        let words = self.title.read(cx).value();
        let font = Font { weight: FontWeight::SEMIBOLD, ..window.text_style().font() };
        let run = TextRun { len: words.len(), font, color: cx.theme().foreground, background_color: None, underline: None, strikethrough: None };
        let wide = if words.is_empty() { px(280.) } else { window.text_system().shape_line(words, scaled(24.).to_pixels(window.rem_size()), &[run], None).width + px(48.) };
        let title = Input::new(&self.title)
            .field(cx)
            .aria_label(t("Title", "Titel"))
            .suffix(Icon::new(gpui_kit::assets::IconName::Pencil).small().text_color(cx.theme().muted_foreground))
            .border_color(transparent_black())
            .bg(transparent_black())
            .h(scaled(40.))
            .w(wide)
            .max_w_full()
            .px(px(0.))
            .text_size(scaled(24.))
            .line_height(scaled(34.))
            .font_semibold();
        let header = h_flex()
            .w_full()
            .items_center()
            .gap_2()
            .child(
                v_flex().flex_1().min_w_0().gap(px(2.)).child(title).child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().size(px(8.)).flex_none().rounded_full().bg(dot))
                        .child(Label::new(state_text).text_sm().font_medium()),
                ),
            )
            // The card's question can be answered here too: the card itself is out of reach for the keyboard.
            .when(a.asking, |el| {
                el.child(Button::new("live-keep").outline().rounded_full().px(px(16.)).label(t("Keep", "Behalten")).on_click(|_, _, cx| rec::keep(cx, false)))
            })
            // "Verwerfen" is one step away in a menu, not a neighbour of Pause and Stop that a hurried click can hit.
            .child(
                Button::new("live-more")
                    .ghost()
                    .icon(IconName::Ellipsis)
                    .accessibility_label(t("More", "Mehr"))
                    .tooltip(t("More", "Mehr"))
                    .dropdown_menu(|menu, _, _| {
                        menu.item(super::widgets::entry_danger(gpui_kit::assets::IconName::Trash, t("Discard recording…", "Aufnahme verwerfen…")).on_click(|_, _, cx| rec::request_discard(cx)))
                    }),
            )
            .child(
                Button::new("live-pause")
                    .outline()
                    .rounded_full()
                    .px(px(16.))
                    .icon(crate::filled(if a.paused { "play" } else { "pause" }).small())
                    .label(if a.paused { t("Resume", "Weiter") } else { t("Pause", "Pause") })
                    .on_click(|_, _, cx| rec::pause_or_resume(cx)),
            )
            .child(
                Button::new("live-stop")
                    .primary()
                    .rounded_full()
                    .px(px(18.))
                    .icon(crate::filled("square").small().text_color(cx.theme().primary_foreground))
                    .child(Label::new(t("Stop", "Stopp")).text_sm().font_semibold().text_color(cx.theme().primary_foreground))
                    .accessibility_label(t("Stop", "Stopp"))
                    .on_click(|_, _, cx| rec::stop(cx)),
            );

        // ---- problems ----
        let mic_warn = a.warnings.iter().any(|w| matches!(w, Warning::MicSilent | Warning::MicBlocked));
        let sys_warn = a.warnings.iter().any(|w| matches!(w, Warning::SystemSilent | Warning::SystemBlocked));
        let problem = || Icon::new(IconName::TriangleAlert);
        let warnings = v_flex()
            .gap_2()
            .children(a.warnings.iter().enumerate().map(|(i, w)| {
                let id = ["warning-a", "warning-b", "warning-c"][i.min(2)];
                let button = match w {
                    Warning::MicBlocked => (id, t("Open settings", "Einstellungen öffnen"), rec::open_mic_settings as fn(&mut App)),
                    Warning::SystemBlocked => (id, t("Open settings", "Einstellungen öffnen"), rec::open_system_audio_settings as fn(&mut App)),
                    Warning::Still => (id, t("Stop recording", "Aufnahme beenden"), rec::stop as fn(&mut App)),
                    Warning::Paused => (id, t("Resume", "Weiter"), rec::pause_or_resume as fn(&mut App)),
                    _ => (id, t("Choose device", "Gerät wählen"), rec::choose_device as fn(&mut App)),
                };
                notice(w.text().to_string(), problem(), Some(button), cx).into_any_element()
            }))
            .when(a.without_me, |el| {
                let text = t("Your microphone is not being recorded. The others in the call still hear you.", "Dein Mikrofon wird gerade nicht aufgenommen. Die anderen im Gespräch hören dich trotzdem.");
                el.child(notice(text.to_string(), Icon::new(gpui_kit::assets::IconName::MicOff), Some(("microphone-back", t("Record it again", "Wieder aufnehmen"), rec::microphone_off_or_on)), cx))
            })
            .when_some(a.write_failed.clone(), |el, e| {
                el.child(notice(format!("{} {e}", t("The recording cannot be saved. Is the disk full? Then free some space.", "Die Aufnahme lässt sich nicht speichern. Ist die Festplatte voll? Dann schaff etwas Platz.")), problem(), None, cx))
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
            LiveStatus::Failed => Some(t("The preview could not start. The note is written after the call.", "Die Vorschau ließ sich nicht starten. Die Notiz entsteht nach dem Gespräch.")),
            LiveStatus::Running if lines.is_empty() => Some(t("Waiting for speech …", "Warte auf Sprache …")),
            LiveStatus::Running => None,
        };
        // The two columns fill what the head and the warnings leave of the window, and stay usable in a low one.
        let above = 330. + 69. * (a.warnings.len() + usize::from(a.write_failed.is_some()) + usize::from(a.without_me)) as f32 + if a.notice.is_some() { 41. } else { 0. };
        let tall = px((f32::from(window.viewport_size().height) - above).clamp(260., 900.));
        let same = |i: usize| i > 0 && lines[i - 1].side == lines[i].side;
        let follows: Vec<bool> = (0..lines.len()).map(same).collect();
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
                    .h(tall)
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
                            .when(i > 0, |el| el.pt(px(if follows[i] { 4. } else { 14. })))
                            // The name once, over everything somebody says in a row.
                            .when(!follows[i], |el| el.child(Label::new(who.to_string()).text_xs().font_semibold().text_color(if l.side == Side::Mic { Brand::accent(cx) } else { cx.theme().muted_foreground })))
                            .child(Label::new(l.text))
                            .into_any_element()
                    })),
            )
            .child(muted(t("A preview. The finished note follows.", "Vorschau. Die fertige Notiz folgt."), cx));
        let notes = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(Label::new(t("Your notes", "Deine Notizen")).font_semibold())
            // As tall as the transcript beside it but quieter: no filled box, only a fine edge, so the transcript reads
            // as the main thing and this as a sheet to write on. The hint is the placeholder, so both columns end level.
            .child(
                Textarea::new(&self.notes).field(cx)
                    .aria_label(t("Your notes", "Deine Notizen"))
                    .h(tall)
                    .rounded(px(12.))
                    .bg(transparent_black())
                    .border_color(cx.theme().border.opacity(0.6)),
            )
            .child(muted(t("The summary builds on them.", "Fließt in die Zusammenfassung ein."), cx));

        let microphone = Button::new("live-microphone")
            .ghost()
            .small()
            .rounded_full()
            .mr(px(-8.))
            .icon(if a.without_me { Icon::new(gpui_kit::assets::IconName::MicOff).text_color(cx.theme().warning) } else { Icon::new(gpui_kit::assets::IconName::Mic) })
            .accessibility_label(rec::microphone_label(a.without_me))
            .tooltip(rec::microphone_label(a.without_me))
            .on_click(|_, _, cx| rec::microphone_off_or_on(cx));
        page.child(header)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(24.))
                    .child(meter("meter-me", t("Me", "Ich"), &self.wave[0], true, mic_warn || a.without_me, Some(microphone), cx))
                    .child(meter("meter-others", t("Participants", "Teilnehmer"), &self.wave[1], false, sys_warn, None, cx)),
            )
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
            v_flex().gap_3().p_5().rounded(px(12.)).border_1().border_color(cx.theme().border).bg(cx.theme().group_box).child(body)
        };
        match &call.after {
            After::Writing { job, .. } => {
                let (status, done) = m.jobs.iter().find(|j| j.id == *job).map(|j| j.progress()).unwrap_or_default();
                card(
                    v_flex()
                        .gap_3()
                        .child(Label::new(t("Recorded. Writing the note …", "Aufgenommen. Die Notiz wird geschrieben …")).text_lg().font_semibold())
                        .child(Progress::new("live-progress").value(done.unwrap_or(0.) * 100.).loading(done.is_none()))
                        // What it waits for, too: the model, or a folder that cannot be reached.
                        .when(!status.is_empty(), |el| el.child(muted(status, cx)))
                        .child(h_flex().child(Button::new("to-history").outline().label(t("To conversations", "Zu den Gesprächen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.go(Route::History, cx)))))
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
                    .child(muted(t("The recording was shorter than your minimum, so nothing was kept.", "Die Aufnahme war kürzer als deine Mindestdauer, deshalb wurde nichts gespeichert."), cx))
                    .child(h_flex().child(Button::new("live-again").primary().label(t("Record again", "Noch einmal aufnehmen")).on_click(|_, _, cx| rec::toggle(cx))))
                    .into_any_element(),
            )
            .into_any_element(),
            After::Failed { error, .. } => card(
                v_flex()
                    .gap_3()
                    .child(Label::new(t("The note could not be written", "Die Notiz ließ sich nicht schreiben")).text_lg().font_semibold())
                    .child(muted(error.clone(), cx))
                    .child(h_flex().child(Button::new("to-history").outline().label(t("To conversations", "Zu den Gesprächen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.go(Route::History, cx)))))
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
