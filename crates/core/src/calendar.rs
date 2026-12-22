//! The user's appointments from the private link every calendar offers (.ics): so a conversation is called what the
//! appointment is called, and the note knows who was invited. No sign-in and no account: the app only fetches the
//! link. Whoever has it can read the calendar, so it is kept like a key and never written to a log.

use crate::i18n::t;
use crate::summary::secrets::Secrets;
use crate::{http, names, transcript};
use anyhow::{Result, anyhow, bail};
use calcard::common::timezone::Tz;
use calcard::icalendar::dates::TimeOrDelta;
use calcard::icalendar::{ICalendarComponent, ICalendarParameterName as Param, ICalendarProperty as Prop, ICalendarStatus};
use std::collections::HashMap;
use std::io::Read as _;

/// What the connection log shows instead of the link's path, which is the secret.
pub const SHOWN: &str = "/(your private calendar link)";
/// The name the links are kept under among the keys, one per line.
const KEPT: &str = "calendar";
/// No calendar anybody uses is larger; an answer without end must not fill the memory.
const MOST_BYTES: u64 = 40_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Appointment {
    pub title: String,
    /// Unix seconds.
    pub start: i64,
    pub end: i64,
    /// Everyone invited but the user, by name or, where the calendar knows none, by address. No rooms or equipment.
    pub people: Vec<String>,
    /// It has a link to an online meeting.
    pub online: bool,
}

// ---- The links ----------------------------------------------------------------------------------------------------

pub fn links() -> Vec<String> {
    Secrets::new().get(KEPT).ok().flatten().unwrap_or_default().lines().map(str::to_string).collect()
}

pub fn keep_links(links: &[String]) -> Result<()> {
    Secrets::new().set(KEPT, &links.join("\n"))
}

/// The address to fetch from what the user pasted: `webcal://` is https, and spaces around it do not count. Without
/// encryption only from a calendar on this computer.
pub fn clean_link(pasted: &str) -> Result<String> {
    let link = pasted.trim().trim_matches(['<', '>', '"']);
    let lower = link.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("webcal://").or_else(|| lower.strip_prefix("webcals://")) {
        return Ok(format!("https://{}", &link[link.len() - rest.len()..]));
    }
    let here = ["http://localhost:", "http://127.0.0.1:"].iter().any(|h| lower.starts_with(h));
    if !(lower.starts_with("https://") || here) || link.contains(char::is_whitespace) {
        bail!(t("This is not a calendar link. It starts with https:// or webcal://.", "Das ist kein Kalender-Link. Er beginnt mit https:// oder webcal://."));
    }
    Ok(link.to_string())
}

/// The part of a link that may be shown: the computer it leads to.
pub fn host(link: &str) -> &str {
    link.split("://").nth(1).unwrap_or(link).split(['/', '?', '#']).next().unwrap_or_default()
}

/// Fetches a link and reads its appointments between the two moments (Unix seconds).
pub fn fetch(link: &str, from: i64, to: i64) -> Result<Vec<Appointment>> {
    let answer = http::get_secret(link, SHOWN)?;
    if matches!(answer.status, 401 | 403 | 404 | 410) {
        bail!(t("The calendar no longer accepts this link. Copy it again from the calendar's settings.", "Der Kalender nimmt diesen Link nicht mehr an. Kopier ihn in den Einstellungen des Kalenders neu."));
    }
    let mut body = Vec::new();
    answer.check()?.take(MOST_BYTES).read_to_end(&mut body)?;
    read(&String::from_utf8_lossy(&body), from, to)
}

// ---- Reading ------------------------------------------------------------------------------------------------------

/// The appointments of a calendar file between two moments, in order. Cancelled, declined and all-day ones are left out.
pub fn read(ics: &str, from: i64, to: i64) -> Result<Vec<Appointment>> {
    let ics = ics.trim_start_matches('\u{feff}').trim_start();
    if !ics.get(..15).is_some_and(|b| b.eq_ignore_ascii_case("BEGIN:VCALENDAR")) {
        bail!(t(
            "This link leads to a web page, not to a calendar. You need the link that ends in .ics or is called “iCal”.",
            "Dieser Link führt auf eine Webseite, nicht zu einem Kalender. Du brauchst den Link, der auf .ics endet oder „iCal“ heißt."
        ));
    }
    let (zones, series, owner) = split(ics);
    let mut found = Vec::new();
    for text in series.into_values().filter(|s| may_matter(s, from, to)) {
        expand(&zones, &text, owner.as_deref(), from, to, &mut found);
    }
    found.sort_by(|a, b| (a.start, &a.title).cmp(&(b.start, &b.title)));
    found.dedup();
    Ok(found)
}

/// Takes the file apart: the time zones, and every appointment with its moved and cancelled dates under one id. Each
/// series is then expanded on its own: together, one without an end would use up the limit of all others.
fn split(ics: &str) -> (String, HashMap<String, String>, Option<String>) {
    let (mut zones, mut series, mut owner) = (String::new(), HashMap::<String, String>::new(), None);
    let (mut block, mut inside, mut id, mut in_id) = (String::new(), "", String::new(), false);
    for line in ics.lines() {
        let upper = line.get(..12.min(line.len())).unwrap_or_default().to_ascii_uppercase();
        if inside.is_empty() {
            if upper.starts_with("BEGIN:VEVENT") || upper.starts_with("BEGIN:VTIMEZ") {
                inside = if upper.starts_with("BEGIN:VEVENT") { "END:VEVENT" } else { "END:VTIMEZON" };
                block.clear();
                id.clear();
            } else if let Some(name) = line.strip_prefix("X-WR-CALNAME:").map(str::trim).filter(|n| n.contains('@')) {
                owner = Some(name.to_lowercase()); // Google calls a person's first calendar by their address
            }
        }
        if inside.is_empty() {
            continue;
        }
        block.push_str(line);
        block.push_str("\r\n");
        // A long id goes on in the next line, which then starts with a blank.
        if let Some(rest) = line.strip_prefix([' ', '\t']).filter(|_| in_id) {
            id.push_str(rest);
        } else {
            in_id = upper.starts_with("UID:") || upper.starts_with("UID;");
            if in_id {
                id = line.split_once(':').map_or("", |(_, v)| v).to_string();
            }
        }
        if upper.starts_with(inside) {
            if inside == "END:VEVENT" { series.entry(std::mem::take(&mut id)).or_default() } else { &mut zones }.push_str(&block);
            inside = "";
        }
    }
    (zones, series, owner)
}

/// Whether a series can have a date in the time asked for; years of single past appointments are not worth reading.
fn may_matter(text: &str, from: i64, to: i64) -> bool {
    if text.contains("\nRDATE") {
        return true;
    }
    let day = |unix: i64| time::OffsetDateTime::from_unix_timestamp(unix).map_or(0, |d| d.year() * 10_000 + i32::from(u8::from(d.month())) * 100 + i32::from(d.day()));
    let (from, to) = (day(from - 3 * 86_400), day(to + 3 * 86_400));
    let date = |after: &str| -> Option<i32> { after.get(..8)?.parse().ok() };
    let starts: Vec<i32> = text.lines().filter(|l| l.starts_with("DTSTART") || l.starts_with("DTEND")).filter_map(|l| date(l.rsplit(':').next()?)).collect();
    if starts.is_empty() || starts.iter().any(|&d| from <= d && d <= to) {
        return true;
    }
    let Some(rule) = text.lines().find(|l| l.starts_with("RRULE")) else { return false };
    starts.iter().any(|&d| d <= to) && rule.split_once("UNTIL=").and_then(|(_, u)| date(u)).is_none_or(|until| until >= from)
}

fn expand(zones: &str, series: &str, owner: Option<&str>, from: i64, to: i64, found: &mut Vec<Appointment>) {
    let zones = if series.contains("TZID") { zones } else { "" };
    let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{zones}{series}END:VCALENDAR\r\n");
    let calcard::Entry::ICalendar(calendar) = calcard::Parser::new(&text).entry() else { return };
    // Thirty years of a daily appointment; more is a mistake in the file.
    let dates = calendar.expand_dates(here(), 11_000);
    for date in dates.events {
        let start = date.start.timestamp();
        let end = match date.end {
            TimeOrDelta::Time(end) => end.timestamp(),
            TimeOrDelta::Delta(length) => start + length.num_seconds(),
        };
        if end < from || start > to {
            continue;
        }
        let Some(event) = calendar.components.get(date.comp_id as usize) else { continue };
        if let Some(appointment) = appointment(event, owner, start, end) {
            found.push(appointment);
        }
    }
}

fn appointment(event: &ICalendarComponent, owner: Option<&str>, start: i64, end: i64) -> Option<Appointment> {
    let all_day = event.property(&Prop::Dtstart).and_then(|p| p.values.first()?.as_partial_date_time()).is_some_and(|d| !d.has_time());
    if all_day || end <= start || event.status() == Some(&ICalendarStatus::Cancelled) {
        return None;
    }
    let text = |what: Prop| event.property(&what).and_then(|p| p.values.first()?.as_text()).unwrap_or_default().trim();
    let title = text(Prop::Summary);
    // Outlook puts the state into the title of an appointment someone else called off.
    if ["Canceled:", "Cancelled:", "Abgesagt:"].iter().any(|c| title.starts_with(c)) {
        return None;
    }
    let mut people: Vec<String> = Vec::new();
    for who in event.entries.iter().filter(|e| matches!(e.name, Prop::Attendee | Prop::Organizer)) {
        let said = |p: Param| who.parameter(&p).and_then(|v| v.as_text()).unwrap_or_default().to_string();
        if owner.is_some() && who.calendar_address().map(str::to_lowercase).as_deref() == owner {
            if said(Param::Partstat).eq_ignore_ascii_case("DECLINED") {
                return None;
            }
            continue;
        }
        let address = who.calendar_address().unwrap_or_default().to_lowercase();
        let called = said(Param::Cn).trim().trim_matches('"').to_string();
        let name = if called.is_empty() || called.contains('@') { name_in(&address) } else { called };
        // Google's shared calendars and rooms have addresses of their own.
        let thing = address.ends_with(".calendar.google.com") || ["ROOM", "RESOURCE", "GROUP"].contains(&said(Param::Cutype).to_ascii_uppercase().as_str());
        if !thing && !name.is_empty() && !transcript::is_me(&name) && !people.contains(&name) {
            people.push(name);
        }
    }
    let everywhere = [text(Prop::Location), text(Prop::Description), text(Prop::Url)].join(" ").to_lowercase();
    let online = ["teams.microsoft.com", "teams.live.com", "zoom.us/", "meet.google.com", "webex.com", "whereby.com", "meet.jit.si", "gotomeeting.com"]
        .iter()
        .any(|m| everywhere.contains(m))
        || event.entries.iter().any(|e| matches!(&e.name, Prop::Other(n) if n.eq_ignore_ascii_case("X-GOOGLE-CONFERENCE")));
    Some(Appointment { title: title.to_string(), start, end, people, online })
}

/// The person an address belongs to, where it says so: mia.schulz@example.com is Mia Schulz, info@example.com stays.
fn name_in(address: &str) -> String {
    let parts: Vec<&str> = address.split('@').next().unwrap_or_default().split('.').collect();
    if parts.len() != 2 || parts.iter().any(|p| p.chars().count() < 2 || !p.chars().all(|c| c.is_alphabetic() || c == '-')) {
        return address.to_string();
    }
    let capital = |p: &str| p.split('-').map(|w| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>()).collect::<Vec<_>>().join("-");
    format!("{} {}", capital(parts[0]), capital(parts[1]))
}

/// This computer's time zone, for the rare appointment without one. Its offset of today: such an appointment weeks
/// away, behind a change of the clocks, would be an hour off.
fn here() -> Tz {
    let offset = (crate::note::local_now().assume_utc() - time::OffsetDateTime::now_utc()).whole_seconds();
    let minutes = (offset as f64 / 60.0).round() as i32;
    chrono::FixedOffset::east_opt(minutes * 60).map_or(Tz::UTC, Tz::Fixed)
}

/// A calendar shared as "busy" only: it knows when, but not what.
pub fn only_busy(appointments: &[Appointment]) -> bool {
    !appointments.is_empty() && appointments.iter().all(|a| !names_something(&a.title))
}

fn names_something(title: &str) -> bool {
    let bare = ["busy", "beschäftigt", "gebucht", "belegt", "free", "frei", "tentative", "mit vorbehalt", "away", "abwesend", "out of office", "termin", "private appointment", "privater termin"];
    !title.is_empty() && !bare.contains(&title.to_lowercase().as_str())
}

// ---- Which appointment a conversation belongs to --------------------------------------------------------------------

/// The appointment a conversation that starts at `at` belongs to. `window` is the call window's title, if it says one.
/// None when it is not clear: a wrong title is worse than none.
pub fn fitting<'a>(appointments: &'a [Appointment], at: i64, window: Option<&str>) -> Option<&'a Appointment> {
    let running: Vec<&Appointment> = appointments.iter().filter(|a| names_something(&a.title) && a.start - 10 * 60 <= at && at <= a.end + 5 * 60).collect();
    let only = |of: Vec<&'a Appointment>| if let [one] = of.as_slice() { Some(*one) } else { None };
    if let Some(window) = window.filter(|w| !names::is_generic_title(w)) {
        // The window names the call: the appointment must be the one of that name. A call from Mia during the weekly
        // meeting is not the weekly meeting.
        let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
        let window = plain(window);
        return only(running.into_iter().filter(|a| { let title = plain(&a.title); title == window || (title.len() > 5 && window.contains(&title)) || (window.len() > 5 && title.contains(&window)) }).collect());
    }
    // Hours into a blocked afternoon ("focus time") a recording has nothing to do with it, unless others are invited.
    let shared: Vec<&Appointment> = running.into_iter().filter(|a| (a.start - at).abs() <= 15 * 60 || a.online || !a.people.is_empty()).collect();
    // One after the other: at its start the next one counts, not the one about to end.
    let starting: Vec<&Appointment> = shared.iter().copied().filter(|a| (a.start - at).abs() <= 10 * 60).collect();
    if starting.is_empty() { only(shared) } else { only(starting) }
}

/// The next appointment with others, from `now` on: the one a conversation will probably belong to.
pub fn next(appointments: &[Appointment], now: i64) -> Option<&Appointment> {
    appointments.iter().find(|a| a.start > now && names_something(&a.title) && (a.online || !a.people.is_empty()))
}

/// Fetches all links; the appointments that could be read, and the first problem.
pub fn fetch_all(links: &[String], from: i64, to: i64) -> (Vec<Appointment>, Option<anyhow::Error>) {
    let (mut all, mut problem) = (Vec::new(), None);
    for link in links {
        match fetch(link, from, to) {
            Ok(mut some) => all.append(&mut some),
            Err(e) => {
                // The address may stand in the error of a proxy or a parser.
                let said = format!("{e:#}").replace(link.as_str(), host(link));
                log::warn!("calendar at {}: {said}", host(link));
                problem = problem.or(Some(anyhow!(said)));
            }
        }
    }
    all.sort_by(|a, b| (a.start, &a.title).cmp(&(b.start, &b.title)));
    all.dedup();
    (all, problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unix(text: &str) -> i64 {
        time::PrimitiveDateTime::parse(text, time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]")).unwrap().assume_utc().unix_timestamp()
    }

    /// Endless weekly series in Outlook's zone name from last year, one date moved, one called off, one skipped; a
    /// single appointment of Google's kind; an all-day one; an old one.
    const FILE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:me@example.com\r\n\
BEGIN:VEVENT\r\nUID:weekly-\r\n 1\r\nSUMMARY:Weekly sync\r\nDTSTART;TZID=W. Europe Standard Time:20250106T100000\r\nDTEND;TZID=W. Europe Standard Time:20250106T103000\r\nRRULE:FREQ=WEEKLY\r\nEXDATE;TZID=W. Europe Standard Time:20260309T100000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:weekly-1\r\nSUMMARY:Weekly sync (moved)\r\nRECURRENCE-ID;TZID=W. Europe Standard Time:20260316T100000\r\nDTSTART;TZID=W. Europe Standard Time:20260317T150000\r\nDTEND;TZID=W. Europe Standard Time:20260317T153000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:weekly-1\r\nSUMMARY:Weekly sync\r\nSTATUS:CANCELLED\r\nRECURRENCE-ID;TZID=W. Europe Standard Time:20260323T100000\r\nDTSTART;TZID=W. Europe Standard Time:20260323T100000\r\nDTEND;TZID=W. Europe Standard Time:20260323T103000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:one\r\nSUMMARY:Angebot Müller\\, Runde 2\r\nDTSTART:20260318T130000Z\r\nDTEND:20260318T140000Z\r\nORGANIZER;CN=Mia Schulz:mailto:mia@example.com\r\nATTENDEE;CUTYPE=INDIVIDUAL;PARTSTAT=ACCEPTED;CN=me@example.com:mailto:me@example.com\r\nATTENDEE;CUTYPE=INDIVIDUAL;PARTSTAT=NEEDS-ACTION;CN=Ben Vogt:mailto:ben@exam\r\n ple.com\r\nATTENDEE;CN=jonas.vogel@example.com:mailto:jonas.vogel@example.com\r\nATTENDEE:mailto:info@example.com\r\nATTENDEE;CUTYPE=RESOURCE;CN=Raum 3:mailto:raum@example.com\r\nLOCATION:https://meet.google.com/abc-defg-hij\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:no\r\nSUMMARY:Declined\r\nDTSTART:20260318T130000Z\r\nDTEND:20260318T140000Z\r\nATTENDEE;PARTSTAT=DECLINED:mailto:me@example.com\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:day\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20260318\r\nDTEND;VALUE=DATE:20260319\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:old\r\nSUMMARY:Old\r\nDTSTART:20190318T130000Z\r\nDTEND:20190318T140000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn series_exceptions_and_clock_change_come_out_right() {
        let all = read(FILE, unix("2026-03-01 00:00"), unix("2026-04-08 00:00")).unwrap();
        let seen: Vec<(&str, i64)> = all.iter().map(|a| (a.title.as_str(), a.start)).collect();
        assert_eq!(
            seen,
            [
                ("Weekly sync", unix("2026-03-02 09:00")),
                ("Weekly sync (moved)", unix("2026-03-17 14:00")),
                ("Angebot Müller, Runde 2", unix("2026-03-18 13:00")),
                // Summer time since 29 March: ten o'clock there is an hour earlier in UTC.
                ("Weekly sync", unix("2026-03-30 08:00")),
                ("Weekly sync", unix("2026-04-06 08:00")),
            ]
        );
        assert_eq!(all[2].people, ["Mia Schulz", "Ben Vogt", "Jonas Vogel", "info@example.com"], "no room and not the user");
        assert!(all[2].online && !all[0].online);
        assert_eq!(all[0].end - all[0].start, 1800);
    }

    #[test]
    fn a_web_page_is_not_a_calendar() {
        assert!(read("<!DOCTYPE html><title>Sign in</title>", 0, 1).is_err());
        assert_eq!(read("\u{feff}BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n", 0, 1).unwrap(), []);
        assert_eq!(clean_link(" webcal://p01.example.com/published/2/SECRET ").unwrap(), "https://p01.example.com/published/2/SECRET");
        assert!(clean_link("http://example.com/a.ics").is_err() && clean_link("my calendar").is_err());
        assert_eq!(host("https://calendar.google.com/calendar/ical/x/private-SECRET/basic.ics"), "calendar.google.com");
    }

    #[test]
    fn the_appointment_is_only_taken_when_it_is_clear() {
        let at = |title: &str, start: i64, end: i64, people: &[&str]| Appointment { title: title.into(), start: start * 60, end: end * 60, people: people.iter().map(|p| p.to_string()).collect(), online: false };
        let day = [at("Focus time", 0, 600, &[]), at("Weekly sync", 600, 630, &["Mia"]), at("Offer Miller", 630, 660, &["Ben"]), at("Busy", 700, 730, &["Ben"]), at("Lunch", 800, 860, &[]), at("Doctor", 805, 830, &[])];
        let title = |minute: i64, window: Option<&str>| fitting(&day, minute * 60, window).map(|a| a.title.as_str());
        assert_eq!(title(598, None), Some("Weekly sync"));
        assert_eq!(title(615, Some("Teams-Gespräch")), Some("Weekly sync"), "a title that says nothing asks the calendar");
        assert_eq!(title(629, None), Some("Offer Miller"), "back to back, the next one counts");
        assert_eq!(title(615, Some("Mia Schulz")), None, "someone calls during the meeting");
        assert_eq!(title(615, Some("Weekly Sync")), Some("Weekly sync"));
        assert_eq!(title(300, None), None, "hours into a blocked day");
        assert_eq!(title(705, None), None, "busy says nothing");
        assert_eq!(title(806, None), None, "two at once are not guessed");
        assert_eq!(next(&day, 610 * 60).map(|a| a.title.as_str()), Some("Offer Miller"));
        assert!(only_busy(&day[3..4]) && !only_busy(&day));
    }
}
