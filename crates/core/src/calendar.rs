//! The user's appointments from the private link every calendar offers (.ics): so a conversation is called what the
//! appointment is called, and the note knows who was invited. No sign-in and no account: the app only fetches the
//! link. Whoever has it can read the calendar, so it is kept like a key and never written to a log.
//!
//! On a Mac the calendars of the Mac itself can be read, too, once the user allows it (`calendar_mac.rs`).

use crate::i18n::t;
use crate::summary::secrets::Secrets;
use crate::{http, names, transcript};
use anyhow::{Result, anyhow, bail};
use calcard::common::timezone::Tz;
use calcard::icalendar::dates::TimeOrDelta;
use calcard::icalendar::{ICalendarComponent, ICalendarParameterName as Param, ICalendarProperty as Prop, ICalendarStatus};
use chrono::{Datelike as _, TimeZone as _, Timelike as _};
use std::collections::{HashMap, HashSet};
use std::io::Read as _;

/// What the connection log shows instead of the link's path, which is the secret.
pub const SHOWN: &str = "/(your private calendar link)";
/// Stands among the links for the calendars of this Mac.
pub const THIS_MAC: &str = "mac:";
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

/// The part of a link that may be shown: the computer it leads to, without a name and password before it.
pub fn host(link: &str) -> &str {
    let place = link.split("://").nth(1).unwrap_or(link).split(['/', '?', '#']).next().unwrap_or_default();
    place.rsplit('@').next().unwrap_or_default()
}

/// Fetches a link and reads its appointments between the two moments (Unix seconds).
pub fn fetch(link: &str, from: i64, to: i64) -> Result<Vec<Appointment>> {
    #[cfg(target_os = "macos")]
    if link == THIS_MAC {
        return crate::calendar_mac::appointments(from, to);
    }
    fetch_link(link, from, to).map_err(|e| {
        // The address may stand in the error of a proxy or a parser.
        let said = format!("{e:#}").replace(link, host(link));
        log::warn!("calendar at {}: {said}", host(link));
        anyhow!(said)
    })
}

fn fetch_link(link: &str, from: i64, to: i64) -> Result<Vec<Appointment>> {
    // Microsoft 365 turns away programs that do not look like a browser in some organisations ("HTTP 500").
    let agent = concat!("Noforgetti/", env!("CARGO_PKG_VERSION"), " (Windows NT 10.0; Win64; x64) like Chrome/140");
    let headers = [("User-Agent", agent)];
    let answer = http::get_secret(link, if host(link).starts_with("outlook.") { &headers } else { &[] }, SHOWN)?;
    if matches!(answer.status, 401 | 403 | 404 | 410) {
        bail!(t("The calendar no longer accepts this link. Copy it again from the calendar's settings.", "Der Kalender nimmt diesen Link nicht mehr an. Kopier ihn in den Einstellungen des Kalenders neu."));
    }
    let mut body = Vec::new();
    answer.check()?.take(MOST_BYTES + 1).read_to_end(&mut body)?;
    if body.len() as u64 > MOST_BYTES {
        bail!(t("This calendar is too large.", "Dieser Kalender ist zu groß."));
    }
    read(body, from, to)
}

// ---- Reading ------------------------------------------------------------------------------------------------------

/// The appointments of a calendar file between two moments, in order. Cancelled, declined and all-day ones are left out.
pub fn read(ics: impl AsRef<[u8]>, from: i64, to: i64) -> Result<Vec<Appointment>> {
    let ics = unfold(ics.as_ref());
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
    in_order(&mut found);
    Ok(found)
}

/// In order of time, each once. The same appointment from two calendars may list the invited differently: one names the
/// user among them, the other does not, so the shorter list counts, unless it is empty.
pub fn in_order(all: &mut Vec<Appointment>) {
    all.sort_by(|a, b| (a.start, a.end, &a.title, a.people.is_empty(), a.people.len()).cmp(&(b.start, b.end, &b.title, b.people.is_empty(), b.people.len())));
    all.dedup_by(|b, a| {
        let same = (a.start, a.end, &a.title) == (b.start, b.end, &b.title);
        a.online |= same && b.online;
        same
    });
}

/// Long lines go on in the next one, which then starts with a blank. Joined before the bytes become text: some servers
/// cut in the middle of an umlaut.
fn unfold(ics: &[u8]) -> String {
    let mut out = Vec::with_capacity(ics.len());
    let mut i = 0;
    while i < ics.len() {
        let end = if ics[i..].starts_with(b"\r\n") { 2 } else { usize::from(ics[i] == b'\n') };
        if end > 0 && matches!(ics.get(i + end), Some(b' ' | b'\t')) {
            i += end + 1;
        } else {
            out.push(ics[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Takes the file apart: the time zones, every appointment with its moved and cancelled dates under one id, and the
/// address of whose calendar it is. Each series is then expanded on its own: together, one without an end would use up
/// the limit of all others.
fn split(ics: &str) -> (Vec<(String, String)>, HashMap<String, String>, Option<String>) {
    let (mut zones, mut series, mut owner) = (Vec::new(), HashMap::<String, String>::new(), None);
    let mut addresses: HashMap<String, HashSet<String>> = HashMap::new();
    let (mut block, mut inside, mut id, mut alarm) = (String::new(), "", String::new(), false);
    let mut here: Vec<String> = Vec::new();
    for line in ics.lines() {
        // By bytes: the fourteenth may lie in the middle of the "ö" of "ATTENDEE;CN=Jörg".
        let upper = String::from_utf8_lossy(&line.as_bytes()[..line.len().min(14)]).to_ascii_uppercase();
        if inside.is_empty() {
            if upper.starts_with("BEGIN:VEVENT") || upper.starts_with("BEGIN:VTIMEZON") {
                inside = if upper.starts_with("BEGIN:VEVENT") { "END:VEVENT" } else { "END:VTIMEZONE" };
                block.clear();
                id.clear();
                here.clear();
            } else if let Some(name) = line.strip_prefix("X-WR-CALNAME:").map(str::trim).filter(|n| n.contains('@')) {
                owner = Some(name.to_lowercase()); // Google calls a person's first calendar by their address
            }
        }
        // A reminder has an id of its own. And the revision number of a single changed date is higher than that of its
        // series; the reader would not match the two, and the date would stand at its old time as well.
        alarm |= upper.starts_with("BEGIN:VALARM");
        if !(inside.is_empty() || alarm || upper.starts_with("SEQUENCE")) {
            block.push_str(line);
            block.push_str("\r\n");
            if upper.starts_with("UID:") || upper.starts_with("UID;") {
                id = line.split_once(':').map_or("", |(_, v)| v).to_string();
            } else if (upper.starts_with("ATTENDEE") || upper.starts_with("ORGANIZER"))
                && let Some(at) = line.to_ascii_lowercase().rfind("mailto:")
            {
                here.push(line[at + 7..].trim().to_lowercase());
            }
            if upper.starts_with(inside) {
                if inside == "END:VEVENT" {
                    // Only now: the id may stand behind the people.
                    for address in here.drain(..) {
                        addresses.entry(address).or_default().insert(id.clone());
                    }
                    series.entry(std::mem::take(&mut id)).or_default().push_str(&block);
                } else {
                    zones.extend(zone(&block));
                }
                inside = "";
            }
        }
        alarm &= !upper.starts_with("END:VALARM");
    }
    (zones, series, owner.or_else(|| in_nearly_all(&addresses)))
}

/// Whose calendar it is, where the file does not say so: the one address that is in nearly all appointments with others.
fn in_nearly_all(addresses: &HashMap<String, HashSet<String>>) -> Option<String> {
    let all = addresses.values().flatten().collect::<HashSet<_>>().len();
    let most = addresses.values().map(HashSet::len).max().filter(|&n| n >= 3 && n * 10 >= all * 8)?;
    let mut often = addresses.iter().filter(|(_, ids)| ids.len() == most);
    let (address, _) = often.next()?;
    often.next().is_none().then(|| address.clone())
}

/// A time zone the file describes under a name nobody knows ("Customized Time Zone" in invitations from outside, long
/// display names from Exchange): that name, and a known one with the same offsets and the same change of the clocks.
fn zone(block: &str) -> Option<(String, String)> {
    let value = |line: &str, name: &str| line.strip_prefix(name).map(|v| v.trim().to_string());
    let name = block.lines().find_map(|l| value(l, "TZID:"))?;
    if !name.starts_with('(') && name.parse::<Tz>().is_ok() {
        return None;
    }
    let (mut standard, mut summer, mut part) = (None, None, "");
    for line in block.lines() {
        if let Some(begin) = line.strip_prefix("BEGIN:") {
            part = begin.trim();
        }
        let here = match part {
            "STANDARD" => &mut standard,
            "DAYLIGHT" => &mut summer,
            _ => continue,
        };
        let (minutes, month) = here.get_or_insert((0i32, 0u8));
        if let Some(offset) = value(line, "TZOFFSETTO:") {
            let digits = |from: usize| offset.get(from..from + 2).and_then(|d| d.parse::<i32>().ok()).unwrap_or(0);
            *minutes = (digits(1) * 60 + digits(3)) * if offset.starts_with('-') { -1 } else { 1 };
        } else if let Some(first) = value(line, "DTSTART:").filter(|_| *month == 0) {
            *month = first.get(4..6).and_then(|m| m.parse().ok()).unwrap_or(0);
        } else if let Some((_, rule)) = line.split_once("BYMONTH=") {
            *month = rule.split(';').next().and_then(|m| m.trim().parse().ok()).unwrap_or(0);
        }
    }
    let (minutes, back) = standard.or(summer)?;
    let forth = summer.filter(|(m, _)| *m != minutes).map_or(0, |(_, month)| month);
    let known = match (forth, back, minutes) {
        (3, 10, 0) => "Europe/London",
        (3, 10, 60) => "Europe/Berlin",
        (3, 10, 120) => "Europe/Helsinki",
        (3, 11, -240) => "America/Halifax",
        (3, 11, -300) => "America/New_York",
        (3, 11, -360) => "America/Chicago",
        (3, 11, -420) => "America/Denver",
        (3, 11, -480) => "America/Los_Angeles",
        (3, 11, -540) => "America/Anchorage",
        (_, _, 0) => "Etc/UTC",
        (_, _, 210) => "Asia/Tehran",
        (_, _, 270) => "Asia/Kabul",
        (_, _, 330) => "Asia/Kolkata",
        (_, _, 345) => "Asia/Kathmandu",
        (_, _, 390) => "Asia/Yangon",
        (_, _, 570) => "Australia/Darwin",
        // In these names the sign is the other way round.
        (_, _, m) if m % 60 == 0 => return Some((name, format!("Etc/GMT{:+}", -m / 60))),
        _ => return None,
    };
    Some((name, known.to_string()))
}

/// The last date of a series is given in UTC while its own times are local, or as a mere day; the reader compares the
/// two as they stand and would lose the last date. So it gets the form of the start.
fn with_local_end(text: String) -> String {
    let line = |name: &str| text.lines().find(|l| l.starts_with(name));
    let (Some(start), Some(until)) = (line("DTSTART"), line("RRULE").and_then(|l| l.split_once("UNTIL=")).map(|(_, u)| u.split(';').next().unwrap_or_default().trim())) else { return text };
    let utc = start.trim_end().ends_with('Z');
    let new = if until.len() == 8 && start.contains('T') {
        format!("{until}T235959{}", if utc { "Z" } else { "" })
    } else if let Some(Ok(at)) = until.strip_suffix('Z').filter(|_| !utc).map(|u| chrono::NaiveDateTime::parse_from_str(u, "%Y%m%dT%H%M%S")) {
        let zone = start.split_once("TZID=").and_then(|(_, z)| z.split([':', ';']).next()?.trim_matches('"').parse::<Tz>().ok()).unwrap_or_else(here);
        let l = zone.from_utc_datetime(&at).naive_local();
        format!("{:04}{:02}{:02}T{:02}{:02}{:02}", l.year(), l.month(), l.day(), l.hour(), l.minute(), l.second())
    } else {
        return text;
    };
    text.replace(&format!("UNTIL={until}"), &format!("UNTIL={new}"))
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

fn expand(zones: &[(String, String)], series: &str, owner: Option<&str>, from: i64, to: i64, found: &mut Vec<Appointment>) {
    let mut series = series.to_string();
    for (name, known) in zones.iter().filter(|_| series.contains("TZID")).cloned().collect::<Vec<_>>() {
        for (before, after) in [("\"", "\""), ("", ":"), ("", ";")] {
            let end = if after == "\"" { "" } else { after };
            series = series.replace(&format!("TZID={before}{name}{after}"), &format!("TZID={known}{end}"));
        }
    }
    let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}END:VCALENDAR\r\n", with_local_end(series));
    let calcard::Entry::ICalendar(calendar) = calcard::Parser::new(&text).entry() else { return };
    // The reader takes the dates of a series without a zone for local ones, even where they are in UTC.
    let utc = text.lines().find(|l| l.starts_with("DTSTART")).is_some_and(|l| l.trim_end().ends_with('Z'));
    // Thirty years of a daily appointment; more is a mistake in the file.
    let dates = calendar.expand_dates(if utc { chrono::Utc.into() } else { here() }, 11_000);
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
    if called_off(title) {
        return None;
    }
    let invited = event.entries.iter().filter(|e| matches!(e.name, Prop::Attendee | Prop::Organizer)).map(|who| {
        let said = |p: Param| who.parameter(&p).and_then(|v| v.as_text()).unwrap_or_default().to_string();
        let address = who.calendar_address().unwrap_or_default().to_lowercase();
        Invited {
            me: owner.is_some_and(|owner| address == owner),
            declined: said(Param::Partstat).eq_ignore_ascii_case("DECLINED"),
            thing: ["ROOM", "RESOURCE", "GROUP"].contains(&said(Param::Cutype).to_ascii_uppercase().as_str()),
            called: said(Param::Cn),
            address,
        }
    });
    let conference = event.entries.iter().any(|e| matches!(&e.name, Prop::Conference) || matches!(&e.name, Prop::Other(n) if n.eq_ignore_ascii_case("X-GOOGLE-CONFERENCE")));
    let everywhere = [text(Prop::Location), text(Prop::Description), text(Prop::Url)].join(" ");
    Some(Appointment { title: title.to_string(), start, end, people: others(invited, owner.is_some())?, online: conference || is_online(&everywhere) })
}

/// Somebody or something an appointment lists, whatever kind of calendar it comes from.
pub(crate) struct Invited {
    pub address: String,
    pub called: String,
    pub me: bool,
    pub declined: bool,
    /// A room, a projector, a mailing list.
    pub thing: bool,
}

/// Everyone invited but the user, each once. None when the user declined. `known`: the calendar says which one the user is.
pub(crate) fn others(invited: impl Iterator<Item = Invited>, known: bool) -> Option<Vec<String>> {
    let mut people: Vec<String> = Vec::new();
    for who in invited {
        if who.me {
            if who.declined {
                return None;
            }
            continue;
        }
        let address = who.address.to_lowercase();
        let called = who.called.trim().trim_matches('"');
        let name = if called.is_empty() || called.contains('@') { name_in(&address) } else { crate::names::tidy_name(called) };
        // Google's shared calendars and rooms have addresses of their own.
        let thing = who.thing || address.ends_with(".calendar.google.com");
        if !thing && !name.is_empty() && !transcript::is_me(&name) && !people.contains(&name) {
            people.push(name);
        }
    }
    // Where nothing says whose calendar it is: with "Paul" in the settings, the only Paul who is invited is the user.
    if !known && let Some(me) = transcript::my_name() {
        without_me(&mut people, &me);
    }
    Some(people)
}

/// Whether the place, the text or the link of an appointment leads to an online meeting.
pub(crate) fn is_online(text: &str) -> bool {
    let text = text.to_lowercase();
    ["teams.microsoft.com", "teams.live.com", "zoom.us/", "meet.google.com", "webex.com", "whereby.com", "meet.jit.si", "gotomeeting.com", "microsoft teams"].iter().any(|m| text.contains(m))
}

/// Whether the title says that somebody called the appointment off: Outlook puts it there.
pub(crate) fn called_off(title: &str) -> bool {
    ["Canceled:", "Cancelled:", "Abgesagt:"].iter().any(|c| title.starts_with(c))
}

fn without_me(people: &mut Vec<String>, me: &str) {
    let me = format!("{} ", me.to_lowercase());
    let mine = |name: &String| name.to_lowercase().starts_with(&me);
    if people.iter().filter(|p| mine(p)).count() == 1 {
        people.retain(|p| !mine(p));
    }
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
/// `phone`: a call on the phone or in a messenger. None when it is not clear: a wrong title is worse than none.
pub fn fitting<'a>(appointments: &'a [Appointment], at: i64, window: Option<&str>, phone: bool) -> Option<&'a Appointment> {
    let running: Vec<&Appointment> = appointments.iter().filter(|a| names_something(&a.title) && a.start - 10 * 60 <= at && at <= a.end + 5 * 60).collect();
    let only = |of: Vec<&'a Appointment>| if let [one] = of.as_slice() { Some(*one) } else { None };
    if let Some(window) = window.filter(|w| !names::is_generic_title(w)) {
        // The window names the call: the appointment must be the one of that name. A call from Mia during the weekly
        // meeting is not the weekly meeting.
        let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
        let window = plain(window);
        return only(running.into_iter().filter(|a| { let title = plain(&a.title); title == window || (title.len() > 5 && window.contains(&title)) || (window.len() > 5 && title.contains(&window)) }).collect());
    }
    // The phone rings whenever it likes, also when an appointment has just begun.
    if phone {
        return None;
    }
    let running = running.into_iter().filter(|a| with_others(a, appointments));
    // Later on it is as likely another call: the phone rings in the middle of a long meeting.
    let shared: Vec<&Appointment> = running.filter(|a| (a.start - at).abs() <= 15 * 60).collect();
    // One after the other: at its start the next one counts, not the one about to end.
    let starting: Vec<&Appointment> = shared.iter().copied().filter(|a| (a.start - at).abs() <= 10 * 60).collect();
    if starting.is_empty() { only(shared) } else { only(starting) }
}

/// Whether an appointment is one with others and not time kept free for oneself. A calendar that says nowhere who is
/// invited (Outlook's link) leaves that open, so there each one may be.
fn with_others(a: &Appointment, all: &[Appointment]) -> bool {
    let shared = |a: &Appointment| a.online || !a.people.is_empty();
    shared(a) || !all.iter().any(shared)
}

/// The next appointment with others, from `now` on: the one a conversation will probably belong to.
pub fn next(appointments: &[Appointment], now: i64) -> Option<&Appointment> {
    appointments.iter().find(|a| a.start > now && names_something(&a.title) && with_others(a, appointments))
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
    fn knows_the_user_among_the_invited() {
        let who = |called: &str, address: &str| Invited { called: called.into(), address: address.into(), me: false, declined: false, thing: false };
        let all = |mine: Invited| [who("Mia Schulz", "mia@example.com"), mine, who("", "ben.vogt@example.com"), Invited { thing: true, ..who("Room 3", "") }, who("Mia Schulz", "mia@example.com")];
        let me = Invited { me: true, ..who("Paul", "paul@example.com") };
        assert_eq!(others(all(me).into_iter(), true).unwrap(), ["Mia Schulz", "Ben Vogt"], "each once, no rooms, a name from the address");
        assert!(others(all(Invited { me: true, declined: true, ..who("Paul", "paul@example.com") }).into_iter(), true).is_none(), "declined");
        assert!(is_online("Join: https://meet.google.com/abc") && !is_online("Room 3"));
    }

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
        assert_eq!(host("https://mia:password@cloud.example.com/x"), "cloud.example.com");
    }

    /// The starts of the appointments in March 2026 (or June) of a file with these events and zones.
    fn starts(inside: &str) -> Vec<String> {
        let ics = format!("BEGIN:VCALENDAR\nVERSION:2.0\n{inside}\nEND:VCALENDAR\n");
        let all = read(ics, unix("2026-03-01 00:00"), unix("2026-06-08 00:00")).unwrap();
        all.iter().map(|a| { let d = time::OffsetDateTime::from_unix_timestamp(a.start).unwrap(); format!("{:02}-{:02} {:02}:{:02}", u8::from(d.month()), d.day(), d.hour(), d.minute()) }).collect()
    }

    #[test]
    fn a_changed_date_leaves_its_old_time() {
        // As Google writes it: only the changed dates have a higher revision.
        let series = |uid: &str, more: &str, moved: &str| format!("BEGIN:VEVENT\nUID:{uid}\nSEQUENCE:0\nSUMMARY:Jour fixe\nDTSTART:20260302T090000Z\nDTEND:20260302T093000Z\nRRULE:FREQ=WEEKLY;COUNT=3\n{more}END:VEVENT\nBEGIN:VEVENT\nUID:{uid}\nSEQUENCE:1\nRECURRENCE-ID:20260309T090000Z\nSUMMARY:Jour fixe\nDTSTART:20260310T140000Z\nDTEND:20260310T143000Z\nEND:VEVENT\n{moved}");
        let off = "BEGIN:VEVENT\nUID:a\nSEQUENCE:1\nRECURRENCE-ID:20260316T090000Z\nSTATUS:CANCELLED\nSUMMARY:Jour fixe\nDTSTART:20260316T090000Z\nDTEND:20260316T093000Z\nEND:VEVENT";
        assert_eq!(starts(&series("a", "", off)), ["03-02 09:00", "03-10 14:00"]);
        // Apple's reminder has an id of its own.
        let alarm = "BEGIN:VALARM\nX-WR-ALARMUID:bell\nUID:bell\nACTION:DISPLAY\nTRIGGER:-PT15M\nEND:VALARM\n";
        assert_eq!(starts(&series("a", alarm, off)), ["03-02 09:00", "03-10 14:00"]);
    }

    #[test]
    fn a_series_keeps_its_last_date() {
        let series = |start: &str, until: &str| starts(&format!("BEGIN:VEVENT\nUID:b\nSUMMARY:Jour fixe\nDTSTART{start}\nDURATION:PT30M\nRRULE:FREQ=WEEKLY;UNTIL={until};INTERVAL=1\nEND:VEVENT"));
        let berlin = ";TZID=W. Europe Standard Time:20260302T100000";
        assert_eq!(series(berlin, "20260316T090000Z"), ["03-02 09:00", "03-09 09:00", "03-16 09:00"], "Outlook's way");
        assert_eq!(series(berlin, "20260302T090000Z"), ["03-02 09:00"]);
        assert_eq!(series(";TZID=America/New_York:20260302T100000", "20260309T140000Z"), ["03-02 15:00", "03-09 14:00"]);
        assert_eq!(series(":20260302T090000Z", "20260316"), ["03-02 09:00", "03-09 09:00", "03-16 09:00"]);
        assert_eq!(series(":20260302T090000Z", "20260309T090000Z"), ["03-02 09:00", "03-09 09:00"]);
    }

    #[test]
    fn unknown_zone_names_are_read_by_their_rules() {
        let event = |zone: &str, day: &str| format!("BEGIN:VEVENT\nUID:c\nSUMMARY:Extern\nDTSTART;TZID={zone}:{day}T100000\nDTEND;TZID={zone}:{day}T110000\nEND:VEVENT");
        let india = "BEGIN:VTIMEZONE\nTZID:Customized Time Zone\nBEGIN:STANDARD\nDTSTART:16010101T000000\nTZOFFSETFROM:+0530\nTZOFFSETTO:+0530\nEND:STANDARD\nEND:VTIMEZONE\n";
        assert_eq!(starts(&format!("{india}{}", event("Customized Time Zone", "20260318"))), ["03-18 04:30"]);
        let warsaw = "(UTC+01:00) Sarajevo, Skopje, Warsaw, Zagreb";
        let rules = format!("BEGIN:VTIMEZONE\nTZID:{warsaw}\nBEGIN:STANDARD\nDTSTART:16010101T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10\nEND:STANDARD\nBEGIN:DAYLIGHT\nDTSTART:16010101T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3\nEND:DAYLIGHT\nEND:VTIMEZONE\n");
        assert_eq!(starts(&format!("{rules}{}", event(&format!("\"{warsaw}\""), "20260602"))), ["06-02 08:00"], "summer time counts");
        let ahead = india.replace("+0530", "+0800");
        assert_eq!(starts(&format!("{ahead}{}", event("Customized Time Zone", "20260318"))), ["03-18 02:00"]);
    }

    #[test]
    fn the_users_own_name_is_not_among_the_invited() {
        let left = |all: &[&str], me: &str| {
            let mut people = all.iter().map(|p| p.to_string()).collect();
            without_me(&mut people, me);
            people.join(", ")
        };
        assert_eq!(left(&["Paul Muster", "Mia Schulz"], "Paul"), "Mia Schulz");
        assert_eq!(left(&["Paul Muster", "Paul Vogt"], "Paul"), "Paul Muster, Paul Vogt", "which one is not clear");
        assert_eq!(left(&["Paula Muster"], "Paul"), "Paula Muster");
        // The id of an appointment may stand behind its people.
        let event = |id: u8, who: &str| format!("BEGIN:VEVENT\nATTENDEE:mailto:paul.muster@example.com\nATTENDEE:mailto:{who}@example.com\nUID:{id}\nSUMMARY:Call\nDTSTART:2026030{id}T090000Z\nDTEND:2026030{id}T100000Z\nEND:VEVENT\n");
        let ics = format!("BEGIN:VCALENDAR\n{}{}{}END:VCALENDAR", event(2, "mia.schulz"), event(3, "ben.vogt"), event(4, "mia.schulz"));
        let all = read(ics, unix("2026-03-01 00:00"), unix("2026-04-01 00:00")).unwrap();
        assert_eq!(all.iter().map(|a| a.people.join(",")).collect::<Vec<_>>(), ["Mia Schulz", "Ben Vogt", "Mia Schulz"]);
    }

    #[test]
    fn the_owner_is_the_one_in_nearly_all_appointments() {
        let event = |id: u8, who: &[&str]| format!("BEGIN:VEVENT\nUID:{id}\nSUMMARY:Call {id}\nDTSTART:2026030{id}T090000Z\nDTEND:2026030{id}T100000Z\n{}CONFERENCE;VALUE=URI:https://example.com/x\nEND:VEVENT\n", who.iter().map(|w| format!("ATTENDEE;PARTSTAT={}:mailto:{}@example.com\n", if w.starts_with('-') { "DECLINED" } else { "ACCEPTED" }, w.trim_start_matches('-'))).collect::<String>());
        let ics = format!("BEGIN:VCALENDAR\n{}{}{}{}END:VCALENDAR", event(2, &["paul.muster", "mia.schulz"]), event(3, &["paul.muster", "ben.vogt"]), event(4, &["Paul.Muster", "mia.schulz"]), event(5, &["-paul.muster", "ben.vogt"]));
        let all = read(ics, unix("2026-03-01 00:00"), unix("2026-04-01 00:00")).unwrap();
        assert_eq!(all.iter().map(|a| (a.people.join(","), a.online)).collect::<Vec<_>>(), [("Mia Schulz".into(), true), ("Ben Vogt".into(), true), ("Mia Schulz".into(), true)], "and what they declined does not count");
    }

    #[test]
    fn a_short_line_may_have_an_umlaut_anywhere() {
        let (_, series, _) = split("BEGIN:VEVENT\r\nUID:1\r\nSUMMARY:Angebot\r\nATTENDEE;CN=Jörg:mailto:joerg@example.com\r\nEND:VEVENT\r\n");
        assert!(series.values().any(|s| s.contains("CN=Jörg")), "{series:?}");
    }

    #[test]
    fn a_line_cut_inside_an_umlaut_is_whole_again() {
        assert_eq!(unfold(b"SUMMARY:M\xC3\r\n \xBCller\r\nX:1\n\t2\n"), "SUMMARY:Müller\r\nX:12\n");
    }

    #[test]
    fn the_appointment_is_only_taken_when_it_is_clear() {
        let at = |title: &str, start: i64, end: i64, people: &[&str]| Appointment { title: title.into(), start: start * 60, end: end * 60, people: people.iter().map(|p| p.to_string()).collect(), online: false };
        let day = [at("Focus time", 0, 600, &[]), at("Weekly sync", 600, 630, &["Mia"]), at("Offer Miller", 630, 660, &["Ben"]), at("Busy", 700, 730, &["Ben"]), at("Lunch", 800, 860, &[]), at("Doctor", 805, 830, &[])];
        let title = |minute: i64, window: Option<&str>| fitting(&day, minute * 60, window, false).map(|a| a.title.as_str());
        assert_eq!(title(598, None), Some("Weekly sync"));
        assert_eq!(title(615, Some("Teams-Gespräch")), Some("Weekly sync"), "a title that says nothing asks the calendar");
        assert_eq!(title(629, None), Some("Offer Miller"), "back to back, the next one counts");
        assert_eq!(title(615, Some("Mia Schulz")), None, "someone calls during the meeting");
        assert_eq!(title(615, Some("Weekly Sync")), Some("Weekly sync"));
        assert_eq!(fitting(&[at("Weekly sync", 600, 660, &["Mia"])], 630 * 60, None, false), None, "the phone rings in the middle of it");
        assert_eq!(fitting(&day, 602 * 60, None, true), None, "the phone rings at its beginning");
        let (focus, sync) = (at("Focus time", 600, 660, &[]), at("Weekly sync", 600, 660, &["Mia"]));
        assert_eq!(fitting(&[focus.clone(), sync.clone()], 600 * 60, None, false).map(|a| a.title.as_str()), Some("Weekly sync"));
        assert_eq!(fitting(&[focus.clone(), at("Later", 900, 960, &["Mia"])], 600 * 60, None, false), None, "nobody calls during time kept free");
        assert_eq!(fitting(&[focus], 600 * 60, None, false).map(|a| a.title.as_str()), Some("Focus time"), "a calendar that never says who comes");
        assert_eq!(fitting(&day, 632 * 60, Some("Offer Miller"), true).map(|a| a.title.as_str()), Some("Offer Miller"));
        assert_eq!(title(300, None), None, "hours into a blocked day");
        assert_eq!(title(705, None), None, "busy says nothing");
        assert_eq!(title(806, None), None, "two at once are not guessed");
        assert_eq!(next(&day, 610 * 60).map(|a| a.title.as_str()), Some("Offer Miller"));
        assert_eq!(next(&day[4..], 0).map(|a| a.title.as_str()), Some("Lunch"), "a calendar without any names shows what it has");
        let mut twice = vec![at("Sync", 1, 2, &["Mia", "Paul"]), at("Sync", 1, 2, &[]), at("Sync", 1, 2, &["Mia"])];
        in_order(&mut twice);
        assert_eq!(twice, [at("Sync", 1, 2, &["Mia"])]);
        assert!(only_busy(&day[3..4]) && !only_busy(&day));
    }
}
