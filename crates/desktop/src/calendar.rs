//! The user's appointments while the app runs: read at the start, every quarter of an hour and when a call begins.
//! They stay in memory only. What the settings and the first start show of them is here too.

use crate::app::{self, Model};
use crate::recording;
use crate::ui::settings_state;
use crate::ui::widgets::{Field as _, hint, row_i, wide_row};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::calendar::{self, Appointment};
use noforgetti_core::hardware::since_boot;
use noforgetti_core::i18n::{german, t};
use noforgetti_core::note;
use std::collections::HashMap;
use std::time::Duration;

const DAY: i64 = 86_400;
/// Seconds between two looks into the calendars.
const EVERY: f64 = 15.0 * 60.0;

#[derive(Default)]
pub struct State {
    pub links: Vec<String>,
    /// Of all calendars together.
    appointments: Vec<Appointment>,
    /// Of those that lie on this computer: they also count in offline mode.
    here: Vec<Appointment>,
    /// What each link gave last, and why its latest reading failed.
    read: HashMap<String, (Vec<Appointment>, Option<String>)>,
    read_at: Option<f64>,
    reading: bool,
    /// A new link is being tried: its "Connect" waits.
    pub connecting: bool,
    /// Why the pasted link was not connected.
    problem: Option<String>,
    /// macOS keeps the calendars of this Mac to itself: only the system settings change that.
    #[cfg(target_os = "macos")]
    refused: bool,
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
                    if m.calendar.read_at.is_none_or(|at| since_boot() - at > EVERY) {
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

type Read = Vec<(String, Result<Vec<Appointment>, String>)>;

fn read_links(links: &[String]) -> Read {
    links.iter().map(|l| (l.clone(), calendar::fetch(l, now() - DAY, now() + 14 * DAY).map_err(|e| e.to_string()))).collect()
}

impl Model {
    /// The appointments of all calendars. In offline mode only those on this computer: nothing is fetched then.
    pub fn appointments(&self) -> &[Appointment] {
        if self.config.privacy.offline { &self.calendar.here } else { &self.calendar.appointments }
    }

    /// Whether a calendar is fetched from the internet, and not only read on this computer.
    pub fn fetches_calendar(&self) -> bool {
        self.calendar.links.iter().any(|link| link != calendar::THIS_MAC)
    }

    /// Whether this calendar is not read now, because it would have to be fetched.
    fn calendar_waits(&self, link: &str) -> bool {
        self.config.privacy.offline && link != calendar::THIS_MAC
    }

    /// The next conversation in the calendar, today or tomorrow.
    pub fn next_appointment(&self) -> Option<&Appointment> {
        calendar::next(self.appointments(), now()).filter(|a| days_until(a.start) <= 1)
    }

    /// Reads the calendars again. The old appointments stay until the new ones are there.
    fn read_calendar(&mut self, cx: &mut Context<Self>) {
        let links: Vec<String> = self.calendar.links.iter().filter(|link| !self.calendar_waits(link)).cloned().collect();
        if links.is_empty() || self.calendar.reading {
            return;
        }
        self.calendar.reading = true;
        settings_state::run_job(cx, move |_: &dyn Fn(())| read_links(&links), |m, ev, cx| {
            let settings_state::Ev::Done(read) = ev else { return };
            m.calendar.reading = false;
            m.calendar.read_at = Some(since_boot());
            m.take_appointments(read, cx);
        });
    }

    /// What was read. A link disconnected meanwhile no longer counts; one that fails keeps what it gave last.
    fn take_appointments(&mut self, read: Read, cx: &mut Context<Self>) {
        let s = &mut self.calendar;
        for (link, result) in read {
            if s.links.contains(&link) {
                let of_link = s.read.entry(link).or_default();
                match result {
                    Ok(appointments) => *of_link = (appointments, None),
                    Err(e) => of_link.1 = Some(e),
                }
            }
        }
        s.read.retain(|link, _| s.links.contains(link));
        s.appointments = s.read.values().flat_map(|(a, _)| a.clone()).collect();
        calendar::in_order(&mut s.appointments);
        s.here = s.read.get(calendar::THIS_MAC).map(|(a, _)| a.clone()).unwrap_or_default();
        cx.notify();
        cx.defer(recording::name_after_appointment);
    }

    /// A call begins: a moved or new appointment should count, so a list older than two minutes is read again.
    pub fn freshen_calendar(&mut self, cx: &mut Context<Self>) {
        if self.calendar.read_at.is_none_or(|at| since_boot() - at > 120.0) {
            self.read_calendar(cx);
        }
    }

    /// The pasted link changed: what was wrong with the one before no longer matters.
    pub fn calendar_link_typed(&mut self, cx: &mut Context<Self>) {
        if self.calendar.problem.take().is_some() {
            cx.notify();
        }
    }

    /// Whether a link stands in the field that nobody has tried yet.
    pub fn untried_calendar_link(&self, cx: &App) -> bool {
        self.calendar.problem.is_none() && !settings_state::ui(cx).calendar.read(cx).value().trim().is_empty()
    }

    /// "Connect": the link in the field is kept only once it has shown that it leads to a calendar. `then` runs when it did.
    pub fn connect_calendar(&mut self, then: Option<fn(&mut Self, &mut Context<Self>)>, cx: &mut Context<Self>) {
        let field = settings_state::ui(cx).calendar.clone();
        let pasted = field.read(cx).value().to_string();
        if self.calendar.connecting || pasted.trim().is_empty() {
            return;
        }
        let link = match calendar::clean_link(&pasted) {
            Ok(link) if self.calendar.links.contains(&link) => Err(t("This calendar is already connected.", "Dieser Kalender ist schon verbunden.").to_string()),
            Ok(_) if self.config.privacy.offline => Err(t("Offline mode is on: the calendar cannot be read.", "Der Offline-Modus ist an: Der Kalender lässt sich nicht lesen.").to_string()),
            Ok(link) => Ok(link),
            Err(e) => Err(e.to_string()),
        };
        cx.notify();
        let link = match link {
            Ok(link) => link,
            Err(why) => return self.calendar.problem = Some(why),
        };
        self.calendar.problem = None;
        self.calendar.connecting = true;
        settings_state::run_job(cx, move |_: &dyn Fn(())| read_links(&[link]), move |m, ev, cx| {
            let settings_state::Ev::Done(read) = ev else { return };
            m.calendar.connecting = false;
            cx.notify();
            let Some((link, result)) = read.first() else { return };
            let mut links = m.calendar.links.clone();
            links.push(link.clone());
            let kept = result.as_ref().map_err(String::clone).and_then(|_| calendar::keep_links(&links).map_err(|e| format!("{e:#}")));
            if let Err(why) = kept {
                m.calendar.problem = Some(why);
                return;
            }
            m.calendar.links = links;
            m.take_appointments(read, cx);
            let field = field.clone();
            cx.defer(move |cx| {
                if let Some(window) = crate::main_window(cx) {
                    let _ = window.update(cx, |_, window, cx| field.update(cx, |f, cx| f.set_value("", window, cx)));
                }
            });
            if let Some(then) = then {
                then(m, cx);
            }
        });
    }

    /// The calendars of this Mac: macOS asks the user once, then they are read like any other.
    #[cfg(target_os = "macos")]
    fn connect_this_mac(&mut self, cx: &mut Context<Self>) {
        use noforgetti_core::calendar_mac;
        if self.calendar.connecting {
            return;
        }
        (self.calendar.problem, self.calendar.refused, self.calendar.connecting) = (None, false, true);
        cx.notify();
        let work = move |_: &dyn Fn(())| calendar_mac::allowed().unwrap_or_else(calendar_mac::ask).then(|| read_links(&[calendar::THIS_MAC.to_string()]));
        settings_state::run_job(cx, work, |m, ev, cx| {
            let settings_state::Ev::Done(read) = ev else { return };
            m.calendar.connecting = false;
            cx.notify();
            let Some(read) = read else { return m.calendar.refused = true };
            let mut links = m.calendar.links.clone();
            links.insert(0, calendar::THIS_MAC.to_string());
            if let Err(e) = calendar::keep_links(&links) {
                return m.calendar.problem = Some(format!("{e:#}"));
            }
            m.calendar.links = links;
            m.take_appointments(read, cx);
        });
    }

    fn disconnect_calendar(&mut self, link: &str, cx: &mut Context<Self>) {
        let links: Vec<String> = self.calendar.links.iter().filter(|l| *l != link).cloned().collect();
        if let Err(e) = calendar::keep_links(&links) {
            self.calendar.problem = Some(format!("{e:#}"));
            return cx.notify();
        }
        self.calendar.links = links;
        self.take_appointments(Vec::new(), cx);
    }
}

fn local(unix: i64) -> time::PrimitiveDateTime {
    note::local_at(unix)
}

fn days_until(unix: i64) -> i64 {
    (local(unix).date() - note::local_now().date()).whole_days()
}

/// "14:00", "tomorrow 9:00", "Wed 9:00", "Wed, Dec 30, 9:00".
pub fn when(unix: i64) -> String {
    let at = local(unix);
    let clock = format!("{}:{:02}", at.hour(), at.minute());
    match days_until(unix) {
        0 => clock,
        1 => format!("{} {clock}", t("tomorrow", "morgen")),
        days => {
            let day = at.weekday().number_days_from_monday() as usize;
            let names = if german() { ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] } else { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] };
            match days {
                2..7 => format!("{} {clock}", names[day]),
                _ if german() => format!("{}, {}.{}., {clock}", names[day], at.day(), u8::from(at.month())),
                _ => format!("{}, {} {}, {clock}", names[day], &at.month().to_string()[..3], at.day()),
            }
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
            let read = s.read.get(link);
            let (of_link, failed) = read.map_or((&[][..], None), |(a, e)| (&a[..], e.as_ref()));
            let state = if m.calendar_waits(link) {
                t("Offline mode is on: the calendar is not read.", "Der Offline-Modus ist an: Der Kalender wird nicht gelesen.").to_string()
            } else if read.is_none() {
                t("Reading …", "Wird gelesen …").to_string()
            } else if let Some(why) = failed {
                if of_link.is_empty() { why.clone() } else { format!("{why} {}", t("Showing what was read last.", "Gezeigt wird, was zuletzt gelesen wurde.")) }
            } else if link != calendar::THIS_MAC && calendar::only_busy(of_link) {
                t("Connected, but this link only says when you are busy. When you create it, choose “Can view all details”.", "Verbunden, aber dieser Link verrät nur, wann du beschäftigt bist. Wähl beim Erstellen „Kann alle Details anzeigen“.").to_string()
            } else {
                match calendar::next(of_link, now()) {
                    Some(next) => format!("{} {}, {}", t("Connected. Next conversation:", "Verbunden. Nächstes Gespräch:"), next.title, when(next.start)),
                    None => t("Connected. No conversations in the next two weeks.", "Verbunden. Keine Gespräche in den nächsten zwei Wochen.").to_string(),
                }
            };
            let gone = link.clone();
            row_i(
                Lucide::CalendarDays,
                if link == calendar::THIS_MAC { t("The calendars of this Mac", "Die Kalender auf diesem Mac").to_string() } else { calendar::host(link).to_string() },
                Some(state.into()),
                Button::new(("calendar-off", i)).label(t("Disconnect", "Trennen")).small().outline().on_click(move |_, _, cx| {
                    app::model(cx).update(cx, |m, cx| m.disconnect_calendar(&gone, cx))
                }),
                cx,
            )
        })
        .collect();
    // One click instead of a link, where the computer knows the calendars itself.
    #[cfg(target_os = "macos")]
    if !s.links.iter().any(|link| link == calendar::THIS_MAC) {
        let (says, button) = if s.refused {
            let open = Button::new("calendar-allow").label(t("Open settings", "Einstellungen öffnen"));
            (
                t("macOS does not let Noforgetti read the calendar. You can allow it under Privacy & Security → Calendars.", "macOS lässt Noforgetti den Kalender nicht lesen. Erlauben kannst du es unter Datenschutz & Sicherheit → Kalender."),
                open.on_click(|_, _, cx| {
                    cx.open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars");
                    app::model(cx).update(cx, |m, cx| { m.calendar.refused = false; cx.notify() })
                }),
            )
        } else {
            let connect = Button::new("calendar-mac").label(t("Use", "Verwenden")).loading(s.connecting);
            (
                t("Conversations are then called like your appointments, and the note knows who was invited. macOS asks you once, nothing goes online.", "Gespräche heißen dann wie deine Termine, und die Notiz weiß, wer eingeladen war. macOS fragt dich einmal, nichts geht ins Internet."),
                connect.on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.connect_this_mac(cx))),
            )
        };
        rows.push(row_i(Lucide::CalendarDays, t("The calendars of this Mac", "Die Kalender auf diesem Mac"), Some(says.into()), button.small().outline(), cx));
    }
    // The link is for a calendar the Mac does not know, so it stays out of the way there.
    if cfg!(target_os = "macos") && !m.fetches_calendar() && (m.config.privacy.offline || !m.settings.is_open("calendar-link")) {
        // Offline it could not be fetched.
        if m.config.privacy.offline {
            return rows;
        }
        let more = Button::new("calendar-link").link().small().label(t("Connect another calendar with a link", "Anderen Kalender per Link verbinden"));
        rows.push(wide_row(h_flex().child(more.on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.toggle_open("calendar-link", cx))))));
        return rows;
    }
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
                    .child(Label::new(title).text_sm().line_height(crate::theme::scaled(20.)).font_medium())
                    .child(hint(t("Conversations are then called like your appointments, and the note knows who was invited.", "Gespräche heißen dann wie deine Termine, und die Notiz weiß, wer eingeladen war."), cx)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&field).field(cx).aria_label(t("Calendar link", "Kalender-Link"))))
                    .child(Button::new("calendar-on").outline().label(t("Connect", "Verbinden")).loading(s.connecting).disabled(empty).on_click(|_, _, cx| {
                        app::model(cx).update(cx, |m, cx| m.connect_calendar(None, cx))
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
                    .child(hint(how, cx)),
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
                "Settings → Calendar → Shared calendars → Publish a calendar: choose “Can view all details”, click “Publish”, copy the ICS link. If “Publish a calendar” is missing, your IT has switched it off.",
                "Einstellungen → Kalender → Freigegebene Kalender → Kalender veröffentlichen: „Kann alle Details anzeigen“ wählen, „Veröffentlichen“ klicken, ICS-Link kopieren. Fehlt „Kalender veröffentlichen“, hat deine IT es gesperrt.",
            ),
            "https://outlook.office.com/calendar/options/calendar/SharedCalendars",
        ),
        step(
            "calendar-apple",
            "iCloud",
            t(
                "Calendar information beside the calendar → turn on Public Calendar → Copy.",
                "Kalenderinformationen neben dem Kalender → Öffentlicher Kalender einschalten → Kopieren.",
            ),
            "https://www.icloud.com/calendar/",
        ),
    ]
}
