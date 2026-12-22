//! The user's appointments while the app runs: read at the start, every quarter of an hour and when a call begins.
//! They stay in memory only. What the settings and the first start show of them is here too.

use crate::app::{self, Model};
use crate::recording;
use crate::ui::settings_state;
use crate::ui::widgets::{muted, row_i, wide_row};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::calendar::{self, Appointment};
use noforgetti_core::i18n::{german, t};
use noforgetti_core::note;
use std::time::{Duration, Instant};

const DAY: i64 = 86_400;
const EVERY: Duration = Duration::from_secs(15 * 60);

#[derive(Default)]
pub struct State {
    pub links: Vec<String>,
    pub appointments: Vec<Appointment>,
    read_at: Option<Instant>,
    /// Being read right now; for a new link its "Connect" waits.
    reading: bool,
    /// Why the last reading failed, for the settings.
    problem: Option<String>,
    /// Start and title of the next conversation as last shown; the page is drawn again when it changes.
    shown: Option<(i64, String)>,
}

pub fn setup(cx: &mut App) {
    app::model(cx).update(cx, |m, cx| {
        m.calendar.links = calendar::links();
        m.read_calendar(cx);
    });
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(60)).await;
            cx.update(|cx| {
                app::model(cx).update(cx, |m, cx| {
                    if m.calendar.read_at.is_none_or(|at| at.elapsed() > EVERY) {
                        m.read_calendar(cx);
                    }
                    let next = m.next_appointment().map(|a| (a.start, a.title.clone()));
                    if next != m.calendar.shown {
                        m.calendar.shown = next;
                        cx.notify();
                    }
                })
            });
        }
    })
    .detach();
}

fn now() -> i64 {
    recording::unix_now() as i64
}

impl Model {
    /// The next conversation in the calendar, today or tomorrow.
    pub fn next_appointment(&self) -> Option<&Appointment> {
        calendar::next(&self.calendar.appointments, now()).filter(|a| days_until(a.start) <= 1)
    }

    /// Reads the calendars again. The old appointments stay until the new ones are there.
    fn read_calendar(&mut self, cx: &mut Context<Self>) {
        if self.calendar.links.is_empty() || self.calendar.reading || self.config.privacy.offline {
            return;
        }
        let links = self.calendar.links.clone();
        self.calendar.reading = true;
        settings_state::run_job(cx, move |_: &dyn Fn(())| calendar::fetch_all(&links, now() - DAY, now() + 14 * DAY), |m, ev, cx| {
            let settings_state::Ev::Done((appointments, problem)) = ev else { return };
            m.calendar.reading = false;
            m.calendar.read_at = Some(Instant::now());
            m.calendar.problem = problem.map(|e| format!("{e:#}"));
            // Without a connection what was read earlier is still right.
            if m.calendar.problem.is_none() || !appointments.is_empty() {
                m.calendar.appointments = appointments;
            }
            cx.notify();
            cx.defer(recording::name_after_appointment);
        });
    }

    /// A call begins: a moved or new appointment should count, so a list older than two minutes is read again.
    pub fn freshen_calendar(&mut self, cx: &mut Context<Self>) {
        if self.calendar.read_at.is_none_or(|at| at.elapsed() > Duration::from_secs(120)) {
            self.read_calendar(cx);
        }
    }

    /// "Connect": the link is kept only once it has shown that it leads to a calendar.
    fn connect_calendar(&mut self, pasted: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.calendar.problem = None;
        let link = match calendar::clean_link(pasted) {
            Ok(link) => link,
            Err(e) => {
                self.calendar.problem = Some(e.to_string());
                return cx.notify();
            }
        };
        if self.calendar.reading || self.calendar.links.contains(&link) {
            return;
        }
        self.calendar.reading = true;
        cx.notify();
        let field = settings_state::ui(cx).calendar.clone();
        let window = window.window_handle();
        let tried = link.clone();
        settings_state::run_job(cx, move |_: &dyn Fn(())| calendar::fetch_all(&[tried], now() - DAY, now() + 14 * DAY), move |m, ev, cx| {
            let settings_state::Ev::Done((appointments, problem)) = ev else { return };
            m.calendar.reading = false;
            let mut links = m.calendar.links.clone();
            links.push(link.clone());
            match problem.map_or_else(|| calendar::keep_links(&links), Err) {
                Err(e) => m.calendar.problem = Some(format!("{e:#}")),
                Ok(()) => {
                    m.calendar.links = links;
                    m.calendar.read_at = Some(Instant::now());
                    m.calendar.appointments.extend(appointments);
                    m.calendar.appointments.sort_by_key(|a| a.start);
                    let field = field.clone();
                    cx.defer(move |cx| {
                        let _ = window.update(cx, |_, window, cx| field.update(cx, |f, cx| f.set_value("", window, cx)));
                    });
                }
            }
            cx.notify();
        });
    }

    fn disconnect_calendar(&mut self, link: &str, cx: &mut Context<Self>) {
        let links: Vec<String> = self.calendar.links.iter().filter(|l| *l != link).cloned().collect();
        if let Err(e) = calendar::keep_links(&links) {
            self.calendar.problem = Some(format!("{e:#}"));
            return cx.notify();
        }
        self.calendar = State { links, reading: self.calendar.reading, ..State::default() };
        self.read_calendar(cx);
        cx.notify();
    }
}

fn local(unix: i64) -> time::PrimitiveDateTime {
    note::local_now() + time::Duration::seconds(unix - now())
}

fn days_until(unix: i64) -> i64 {
    (local(unix).date() - note::local_now().date()).whole_days()
}

/// "14:00", "tomorrow 9:00", "Wed 9:00".
pub fn when(unix: i64) -> String {
    let at = local(unix);
    let clock = format!("{}:{:02}", at.hour(), at.minute());
    match days_until(unix) {
        0 => clock,
        1 => format!("{} {clock}", t("tomorrow", "morgen")),
        _ => {
            let day = at.weekday().number_days_from_monday() as usize;
            let names = if german() { ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] } else { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] };
            format!("{} {clock}", names[day])
        }
    }
}

/// The calendars and the field for one more, as rows for the settings and the first start.
pub fn rows(m: &Model, cx: &App) -> Vec<AnyElement> {
    let s = &m.calendar;
    let mut rows: Vec<AnyElement> = s
        .links
        .iter()
        .enumerate()
        .map(|(i, link)| {
            let state = if m.config.privacy.offline {
                t("Offline mode is on: the calendar is not read.", "Der Offline-Modus ist an: Der Kalender wird nicht gelesen.").to_string()
            } else if s.links.len() == 1 && calendar::only_busy(&s.appointments) {
                t("Connected, but this link only says when you are busy. When you create it, choose “Can view all details”.", "Verbunden, aber dieser Link verrät nur, wann du beschäftigt bist. Wähl beim Erstellen „Kann alle Details anzeigen“.").to_string()
            } else {
                match calendar::next(&s.appointments, now()) {
                    Some(next) => format!("{} {}, {}", t("Connected. Next conversation:", "Verbunden. Nächstes Gespräch:"), next.title, when(next.start)),
                    None => t("Connected. No conversations in the next two weeks.", "Verbunden. Keine Gespräche in den nächsten zwei Wochen.").to_string(),
                }
            };
            let gone = link.clone();
            row_i(
                Lucide::CalendarDays,
                calendar::host(link).to_string(),
                Some(state.into()),
                Button::new(("calendar-off", i)).label(t("Disconnect", "Trennen")).small().outline().on_click(move |_, _, cx| {
                    app::model(cx).update(cx, |m, cx| m.disconnect_calendar(&gone, cx))
                }),
                cx,
            )
        })
        .collect();
    let open = m.settings.is_open("calendar-help");
    let field = settings_state::ui(cx).calendar.clone();
    let empty = field.read(cx).value().trim().is_empty();
    let title = if s.links.is_empty() { t("Connect your calendar", "Kalender verbinden") } else { t("Connect another calendar", "Weiteren Kalender verbinden") };
    rows.push(wide_row(
        v_flex()
            .gap(px(10.))
            .child(
                v_flex()
                    .gap(px(2.))
                    .child(Label::new(title).text_sm().line_height(px(20.)).font_medium())
                    .child(muted(t("Conversations are then called like your appointments, and the note knows who was invited.", "Gespräche heißen dann wie deine Termine, und die Notiz weiß, wer eingeladen war."), cx).text_size(px(13.)).line_height(px(18.))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&field).aria_label(t("Calendar link", "Kalender-Link"))))
                    .child(Button::new("calendar-on").outline().label(t("Connect", "Verbinden")).loading(s.reading && !empty).disabled(empty).on_click(move |_, window, cx| {
                        let pasted = field.read(cx).value().to_string();
                        app::model(cx).update(cx, |m, cx| m.connect_calendar(&pasted, window, cx))
                    })),
            )
            .when_some(s.problem.clone(), |el, why| el.child(Label::new(why).text_sm().text_color(cx.theme().danger)))
            .child(h_flex().child(
                Button::new("calendar-help")
                    .link()
                    .small()
                    .label(if open { t("Hide the steps", "Anleitung ausblenden") } else { t("Where do I find the link?", "Wo finde ich den Link?") })
                    .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.toggle_open("calendar-help", cx))),
            ))
            .when(open, |el| el.children(steps(cx))),
    ));
    rows
}

/// Where each calendar hides its link, in the words of its own menus.
fn steps(cx: &App) -> Vec<Div> {
    let step = |id: &'static str, name: &'static str, how: &'static str, url: &'static str| {
        h_flex()
            .gap_3()
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(Label::new(name).text_sm().font_medium())
                    .child(muted(how, cx).text_size(px(13.)).line_height(px(18.))),
            )
            .child(Button::new(id).small().ghost().label(t("Open", "Öffnen")).on_click(move |_, _, cx| cx.open_url(url)))
    };
    vec![
        step(
            "calendar-google",
            "Google",
            t(
                "Settings → your calendar on the left → Integrate calendar → copy “Secret address in iCal format”.",
                "Einstellungen → links deinen Kalender wählen → Kalender integrieren → „Privatadresse im iCal-Format“ kopieren.",
            ),
            "https://calendar.google.com/calendar/r/settings",
        ),
        step(
            "calendar-outlook",
            "Outlook, Microsoft 365",
            t(
                "Settings → Calendar → Shared calendars → Publish a calendar, with “Can view all details” → copy the ICS link.",
                "Einstellungen → Kalender → Freigegebene Kalender → Kalender veröffentlichen, mit „Kann alle Details anzeigen“ → ICS-Link kopieren.",
            ),
            "https://outlook.office.com/calendar/options/calendar/SharedCalendars",
        ),
        step(
            "calendar-apple",
            "iCloud",
            t(
                "Share icon beside the calendar → Public calendar → copy the link.",
                "Teilen-Symbol neben dem Kalender → Öffentlicher Kalender → Link kopieren.",
            ),
            "https://www.icloud.com/calendar/",
        ),
    ]
}
