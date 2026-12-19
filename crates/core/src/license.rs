//! The Business licence and everything the app says about it.
//!
//! A licence is a JSON file signed with ECDSA P-256 by the licence server (`services/license`), checked
//! offline against `docs/signing/noforgetti-license.pub.pem`. The user loads it (Settings → Licence, or a
//! double-click on a `.nflicense`), IT places one for every user of the computer in the machine folder.
//! Only near its end date does `renew` fetch the renewed file, sending the licence ID and nothing else.
//!
//! Nothing is ever locked. The licence only states that business use is paid for; `state` turns it, the
//! answer to "Private or Business?" and the 30-day trial into what the Licence page, the sidebar line and
//! the weekly reminder show (wording from the App-UX report, section "Lizenz").

use crate::config::Config;
use crate::i18n::{count, duration, german, t};
use crate::{paths, policy::Policy};
use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use serde_json::Value;
use std::path::{Path, PathBuf};
use time::{Date, Duration, macros::format_description};

pub const SERVER_URL: &str = "https://license.noforgetti.com";
pub const BUY_URL: &str = "https://license.noforgetti.com/buy";
pub const PORTAL_URL: &str = "https://license.noforgetti.com/portal";
/// Business may be tried this long without a licence; the day it was chosen is day 1.
pub const TRIAL_DAYS: i64 = 30;
/// What the "Load licence file…" picker offers. The server names its files `<Name>.nflicense`, older
/// downloads are `.json`; the content is the same, and `import` checks the content, not the name.
pub const FILE_EXTENSIONS: [&str; 2] = ["nflicense", "json"];

/// A file signed with any other key is rejected.
const PUBLIC_KEY_PEM: &str = include_str!("../../../docs/signing/noforgetti-license.pub.pem");
const FORMAT: &str = "noforgetti-license/1";
const FILE_NAME: &str = "license.json";
/// Licence files are a few hundred bytes; a big file is not one and is not read into memory.
const MAX_FILE: u64 = 64 * 1024;
/// Renewal asks from this many days before the end date until this many after it: early enough that a
/// paid renewal arrives before anything shows "expired", and long enough after it to pick up one paid late.
const RENEW_BEFORE: i64 = 45;
const RENEW_AFTER: i64 = 60;
/// The reminder after the trial comes at most this often.
const REMINDER_EVERY: i64 = 7;

/// A verified Business licence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct License {
    pub id: String,
    /// The company or person it was sold to; may be empty.
    pub name: String,
    pub seats: u32,
    /// Last day the licence counts (paid period plus the server's 30 days of grace).
    pub valid_until: Date,
    /// Placed by IT for every user of this computer (or renewed by the app from such a file).
    pub machine: bool,
}

impl License {
    pub fn expired(&self, today: Date) -> bool {
        today > self.valid_until
    }
}

/// Today in local time, the day all dates here are compared with.
pub fn today() -> Date {
    time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc()).date()
}

/// The licence that counts, from the user's and the machine's file; `None` when there is none. Reads and
/// verifies both files, so call it when something changed, not on every frame.
pub fn current(today: Date) -> Option<License> {
    Store::installed().current(today)
}

/// "Load licence file…" and a double-click on a `.nflicense`: checks the file and, when it is genuine, keeps
/// a copy as the user's licence and marks the use as Business (save the config afterwards). The error is a
/// sentence for the user.
pub fn import(path: &Path, config: &mut Config, today: Date) -> Result<License> {
    let license = Store::installed().import(path)?;
    set_business(config, true, today);
    Ok(license)
}

/// Removes the user's own licence file. The machine file is IT's and stays.
pub fn remove_user_license() -> Result<()> {
    Store::installed().remove_user()
}

/// From 45 days before the end date until 60 days after it, fetches the newest file for this licence ID and
/// keeps it when it is genuine and lasts longer. A paid renewal thus reaches every computer by itself, even
/// one where IT placed the file. Call it a few minutes after start and then once a day; any failure just
/// waits for the next try. `fetch` does a GET and returns the body (the app plugs in its HTTP client). In
/// offline mode nothing is requested at all. Returns the renewed licence, if there was one.
pub fn renew(config: &Config, today: Date, fetch: impl Fn(&str) -> Result<Vec<u8>>) -> Option<License> {
    Store::installed().renew(today, config.privacy.offline, fetch)
}

/// The answer to "Private or Business?" (first start, Settings → Licence). Choosing Business starts the
/// trial; it starts only once, so switching back and forth never restarts it. Save the config afterwards.
pub fn set_business(config: &mut Config, business: bool, today: Date) {
    config.license.usage = if business { "business" } else { "private" }.into();
    if business {
        config.license.business_since.get_or_insert(today);
    }
}

/// Call when the weekly reminder was shown; it then stays away for a week. Save the config afterwards.
pub fn reminder_shown(config: &mut Config, today: Date) {
    config.license.reminder_shown = Some(today);
}

/// Reads the licence files and works out what to show. `recording` keeps the reminder away during a call.
pub fn state(config: &Config, policy: &Policy, today: Date, recording: bool) -> LicenseState {
    LicenseState::new(current(today), config, policy, today, recording)
}

/// What the Licence page, the sidebar line and the weekly reminder show.
#[derive(Clone, Debug, PartialEq)]
pub struct LicenseState {
    pub status: Status,
    /// Show "Your Business trial is over" (`reminder_dialog`) now, when the window opens: trial over, no
    /// recording running, not shown in the last week. Call `reminder_shown` once it is shown.
    pub reminder_due: bool,
}

/// The nine states of Settings → Licence (licensed with and without a name share `Licensed`).
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Private use, or not asked yet: free, nothing to remind of.
    Private,
    /// Business within the trial: 30 on the day it was chosen, 1 on its last day.
    Trial { days_left: u32 },
    TrialOver,
    Licensed(License),
    Expired(License),
    /// A licence IT placed for every user of this computer.
    FromIt(License),
    FromItExpired(License),
    /// The organisation manages this installation (it set rules) but placed no licence.
    ManagedMissing,
}

impl LicenseState {
    /// The rules without touching any file: `current` is the licence that counts.
    pub fn new(current: Option<License>, config: &Config, policy: &Policy, today: Date, recording: bool) -> Self {
        let usage = config.license.usage.as_str();
        let status = match current {
            Some(l) if l.machine && l.expired(today) => Status::FromItExpired(l),
            Some(l) if l.machine => Status::FromIt(l),
            Some(l) if l.expired(today) => Status::Expired(l),
            Some(l) => Status::Licensed(l),
            // Where IT rolls Noforgetti out, the company decided, so it is Business; unless IT fixed "private"
            // by rule, as schools, clubs and authorities may (they use it for free).
            None if policy.managed() && !(policy.locked("license.usage") && usage == "private") => Status::ManagedMissing,
            None if usage == "business" => match trial_days_left(config, today) {
                0 => Status::TrialOver,
                days_left => Status::Trial { days_left },
            },
            None => Status::Private,
        };
        let reminder_due = status == Status::TrialOver
            && !recording
            && config.license.reminder_shown.is_none_or(|shown| today - shown >= Duration::days(REMINDER_EVERY));
        Self { status, reminder_due }
    }
}

fn trial_days_left(config: &Config, today: Date) -> u32 {
    // Choosing Business records the day; should it be missing, the trial starts now rather than being over.
    let since = config.license.business_since.unwrap_or(today);
    (TRIAL_DAYS - (today - since).whole_days()).clamp(0, TRIAL_DAYS) as u32
}

/// One block of licence text: the card on Settings → Licence, or the weekly dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Drawn in the warning colour.
    pub warn: bool,
    /// The small line above the title ("Business", "Private"); empty in the dialog.
    pub kicker: String,
    pub title: String,
    pub body: String,
    /// In this order; `Action` says what each one does.
    pub actions: Vec<Action>,
}

/// The buttons and links of the licence card and dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// `set_business(true)`.
    SwitchToBusiness,
    /// Link: opens the page for companies.
    BuyForTeam,
    /// Primary: opens the shop.
    Buy,
    /// File picker, then `import`.
    LoadFile,
    LoadOtherFile,
    /// Link: asks "Switch to Private?" with the tick box, then `set_business(false)`.
    PrivateAfterAll,
    /// Opens the customer portal.
    Manage,
    /// Primary: opens the customer portal.
    Renew,
    /// Copies `Status::it_note`.
    CopyItNote,
    /// Closes the weekly dialog.
    Later,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::SwitchToBusiness => t("Switch to Business", "Zu Business wechseln"),
            Action::BuyForTeam => t("Buy for your team", "Für dein Team kaufen"),
            Action::Buy => t("Buy a licence", "Lizenz kaufen"),
            Action::LoadFile => t("Load licence file…", "Lizenzdatei laden…"),
            Action::LoadOtherFile => t("Load another file…", "Andere Datei laden…"),
            Action::PrivateAfterAll => t("I only use Noforgetti privately after all", "Ich nutze Noforgetti doch nur privat"),
            Action::Manage => t("Manage", "Verwalten"),
            Action::Renew => t("Renew", "Verlängern"),
            Action::CopyItNote => t("Copy a note for IT", "Hinweis für die IT kopieren"),
            Action::Later => t("Later", "Später"),
        }
    }

    /// The page it opens, for the actions that open one.
    pub fn url(self) -> Option<&'static str> {
        match self {
            Action::BuyForTeam => Some(t("https://noforgetti.com/business/", "https://noforgetti.com/de/firmen/")),
            Action::Buy => Some(BUY_URL),
            Action::Manage | Action::Renew => Some(PORTAL_URL),
            _ => None,
        }
    }
}

impl Status {
    /// The line above Settings in the sidebar; `None` when there is nothing to say.
    pub fn sidebar(&self) -> Option<String> {
        match self {
            Status::Trial { days_left } => Some(t("Business trial · {n} left", "Business-Test · noch {n}").replace("{n}", &days(*days_left))),
            Status::TrialOver => Some(t("Business without a licence", "Business ohne Lizenz").into()),
            Status::Expired(_) | Status::FromItExpired(_) => Some(t("Licence expired", "Lizenz abgelaufen").into()),
            Status::ManagedMissing => Some(t("Licence missing", "Lizenz fehlt").into()),
            Status::Private | Status::Licensed(_) | Status::FromIt(_) => None,
        }
    }

    /// The card on Settings → Licence. With a valid licence there is no switch between Private and Business,
    /// and IT's licence offers no shop, portal or file buttons.
    pub fn card(&self) -> Card {
        use Action::*;
        let card = |warn, kicker: &str, title: &str, body: &str, actions: &[Action]| Card {
            warn,
            kicker: kicker.into(),
            title: title.into(),
            body: body.into(),
            actions: actions.to_vec(),
        };
        let business = "Business";
        let expired = t("Licence expired", "Lizenz abgelaufen");
        match self {
            Status::Private => card(
                false,
                t("Private", "Privat"),
                t("Free", "Kostenlos"),
                private_blurb(),
                &[SwitchToBusiness, BuyForTeam],
            ),
            Status::Trial { days_left } => card(
                false,
                business,
                &t("Trial, {n} left", "Test, noch {n}").replace("{n}", &days(*days_left)),
                t(
                    "Everything works as always. After that, Business costs €39 per person per year, invoice included.",
                    "Alles funktioniert wie immer. Danach kostet Business 39 € pro Person und Jahr, mit Rechnung.",
                ),
                &[Buy, LoadFile, PrivateAfterAll],
            ),
            Status::TrialOver => card(
                true,
                business,
                t("No licence", "Ohne Lizenz"),
                t(
                    "Your trial is over. Noforgetti keeps working as before. For business use you now need a licence: \
                     €39 per person per year, invoice included.",
                    "Dein Test ist vorbei. Noforgetti läuft weiter wie bisher. Für die geschäftliche Nutzung brauchst du \
                     jetzt eine Lizenz: 39 € pro Person und Jahr, mit Rechnung.",
                ),
                &[Buy, LoadFile, PrivateAfterAll],
            ),
            // Without a name the title is just "Licensed": never "Licensed to ." with a gap.
            Status::Licensed(l) if l.name.is_empty() => card(
                false,
                business,
                t("Licensed", "Lizenziert"),
                &format!("{} · {} · {}.", seats(l), until(l), number(l)),
                &[Manage],
            ),
            Status::Licensed(l) => card(
                false,
                business,
                &licensed_to(l),
                &format!("{} · {} · {}. {}", seats(l), until(l), number(l), t("Renewals arrive by themselves.", "Verlängerungen kommen von selbst an.")),
                &[Manage, LoadOtherFile],
            ),
            Status::Expired(l) => card(
                true,
                business,
                expired,
                &format!(
                    "{} {}",
                    ran_out(l),
                    t(
                        "Everything keeps working. For business use it has to be renewed.",
                        "Alles funktioniert weiter. Für die geschäftliche Nutzung muss sie verlängert werden."
                    )
                ),
                &[Renew, LoadFile],
            ),
            Status::FromIt(l) => card(
                false,
                business,
                &licensed_to(l),
                &format!("{} · {}. {}", seats(l), until(l), t("Provided by your IT.", "Von deiner IT bereitgestellt.")),
                &[],
            ),
            Status::FromItExpired(l) => card(
                true,
                business,
                expired,
                &format!("{} {}", ran_out(l), t("Your IT can renew it. Everything keeps working.", "Deine IT kann sie verlängern. Alles funktioniert weiter.")),
                &[CopyItNote],
            ),
            Status::ManagedMissing => card(
                true,
                t("Managed by your organisation", "Verwaltet von deiner Organisation"),
                t("Licence missing", "Lizenz fehlt"),
                t(
                    "Your organisation set up Noforgetti but did not add a licence. Let your IT know. Everything keeps working.",
                    "Deine Organisation hat Noforgetti eingerichtet, aber keine Lizenz hinterlegt. Sag deiner IT Bescheid. \
                     Alles funktioniert weiter.",
                ),
                &[CopyItNote],
            ),
        }
    }

    /// What "Copy a note for IT" puts on the clipboard: what is missing and where the file goes.
    pub fn it_note(&self) -> Option<String> {
        let path = paths::machine_dir().join(FILE_NAME).display().to_string();
        let guide = t("https://noforgetti.com/deploy/", "https://noforgetti.com/de/verteilen/");
        let note = match self {
            Status::ManagedMissing => t(
                "Noforgetti is set up on this computer without a Business licence. Licences cost €39 per person per \
                 year: {buy}. For every user of this computer, place the licence file at {path} (guide: {guide}).",
                "Noforgetti ist auf diesem Rechner ohne Business-Lizenz eingerichtet. Lizenzen kosten 39 € pro Person \
                 und Jahr: {buy}. Für alle Benutzer dieses Rechners gehört die Lizenzdatei nach {path} (Anleitung: {guide}).",
            )
            .replace("{buy}", BUY_URL),
            Status::FromItExpired(l) => t(
                "The Noforgetti Business licence {id} on this computer ran out on {date}. Renew it in the customer \
                 portal ({portal}) and place the new licence file at {path} (guide: {guide}).",
                "Die Noforgetti-Business-Lizenz {id} auf diesem Rechner ist am {date} abgelaufen. Verlängern geht im \
                 Kundenportal ({portal}), die neue Lizenzdatei gehört nach {path} (Anleitung: {guide}).",
            )
            .replace("{id}", &l.id)
            .replace("{date}", &date_text(l.valid_until))
            .replace("{portal}", PORTAL_URL),
            _ => return None,
        };
        Some(note.replace("{guide}", guide).replace("{path}", &path))
    }
}

/// The weekly "Your Business trial is over" dialog. `calls` and `seconds` are what was recorded since
/// Business was chosen; with nothing recorded that sentence is left out.
pub fn reminder_dialog(calls: u64, seconds: f64) -> Card {
    let since = if calls == 0 {
        String::new()
    } else {
        // Whole hours as words ("31 hours"); under an hour "42 min", never "0 hours".
        let time = if seconds >= 3600.0 { count((seconds / 3600.0).round() as u64, "hour", "hours", "Stunde", "Stunden") } else { duration(seconds) };
        format!(
            " {}",
            t("Since you started: {calls}, {time}.", "Seit dem Start: {calls}, {time}.")
                .replace("{calls}", &count(calls, "meeting", "meetings", "Gespräch", "Gespräche"))
                .replace("{time}", &time)
        )
    };
    Card {
        warn: false,
        kicker: String::new(),
        title: t("Your Business trial is over", "Dein Business-Test ist vorbei").into(),
        body: t(
            "Noforgetti keeps working as before.{since} For business use you now need a licence: €39 per person per year, \
             invoice included.",
            "Noforgetti läuft weiter wie bisher.{since} Für die geschäftliche Nutzung brauchst du jetzt eine Lizenz: 39 € \
             pro Person und Jahr, mit Rechnung.",
        )
        .replace("{since}", &since),
        actions: vec![Action::Buy, Action::LoadFile, Action::Later, Action::PrivateAfterAll],
    }
}

/// "Private" card text, also on the first-start step: who may use Noforgetti for free.
pub fn private_blurb() -> &'static str {
    t(
        "For yourself, and at work in organisations with fewer than 250 people.",
        "Für dich selbst, und im Job in Organisationen mit weniger als 250 Personen.",
    )
}

/// "Business" card text on the first-start step: the three cases in short (`who_applies` spells them out).
pub fn business_blurb() -> &'static str {
    t(
        "From 250 people, organisations that hand it out, and the self-employed. 30 days free.",
        "Ab 250 Personen, Organisationen, die es verteilen, und Selbstständige. 30 Tage gratis.",
    )
}

/// "Who is it for?" under the first-start cards: the same rule as a sentence.
pub fn who_applies() -> &'static str {
    t(
        "Business applies if one of these is true: your organisation has 250 or more people (no matter who installed \
         Noforgetti), your organisation hands it out to its people, or you are self-employed. Otherwise Private is \
         free, at work too.",
        "Business gilt, wenn eins davon zutrifft: Deine Organisation hat 250 oder mehr Personen (egal, wer Noforgetti \
         installiert hat), deine Organisation verteilt es an ihre Leute, oder du bist selbstständig. Sonst ist Privat \
         kostenlos, auch im Job.",
    )
}

/// Under the card, always.
pub fn fine_print() -> &'static str {
    t(
        "Free for you: privately, and at work in organisations with fewer than 250 people. Business: organisations with \
         250 or more people, organisations that hand Noforgetti out, and the self-employed. The app is the same for \
         everyone, and nothing is ever locked.",
        "Kostenlos für dich: privat und im Job in Organisationen mit weniger als 250 Personen. Business: Organisationen \
         ab 250 Personen, Organisationen, die Noforgetti verteilen, und Selbstständige. Die App ist für alle dieselbe, \
         gesperrt wird nie etwas.",
    )
}

fn days(n: u32) -> String {
    count(n.into(), "day", "days", "Tag", "Tage")
}

fn seats(l: &License) -> String {
    count(l.seats.into(), "seat", "seats", "Platz", "Plätze")
}

fn until(l: &License) -> String {
    t("valid until {date}", "gültig bis {date}").replace("{date}", &date_text(l.valid_until))
}

fn number(l: &License) -> String {
    t("no. {id}", "Nr. {id}").replace("{id}", &l.id)
}

fn licensed_to(l: &License) -> String {
    if l.name.is_empty() { t("Licensed", "Lizenziert").into() } else { t("Licensed to {name}", "Lizenziert für {name}").replace("{name}", &l.name) }
}

/// "Muster GmbH's licence ran out on 18 Dec 2026." or, without a name, "The licence ran out on …".
fn ran_out(l: &License) -> String {
    let sentence = if l.name.is_empty() {
        t("The licence ran out on {date}.", "Die Lizenz ist am {date} abgelaufen.")
    } else {
        t("{name}'s licence ran out on {date}.", "Die Lizenz von {name} ist am {date} abgelaufen.")
    };
    // The name goes in last, so a name containing "{date}" stays as written.
    sentence.replace("{date}", &date_text(l.valid_until)).replace("{name}", &l.name)
}

/// "18.12.2027" in German, "18 Dec 2027" in English.
fn date_text(d: Date) -> String {
    let format = if german() { format_description!("[day].[month].[year]") } else { format_description!("[day padding:none] [month repr:short] [year]") };
    d.format(format).unwrap_or_default()
}

/// The two licence files and the key that must have signed them. Tests point it at a temp folder and a
/// throwaway key; the app uses `installed()`.
struct Store {
    user: PathBuf,
    machine: PathBuf,
    key: VerifyingKey,
}

impl Store {
    fn installed() -> Self {
        Self {
            user: paths::data_dir().join(FILE_NAME),
            machine: paths::machine_dir().join(FILE_NAME),
            key: PUBLIC_KEY_PEM.parse().expect("the embedded licence key is a valid P-256 public key"),
        }
    }

    /// A valid licence beats an expired one, the later end date beats the earlier, and on a tie the user's
    /// file counts (as the IT guide on the website says).
    fn current(&self, today: Date) -> Option<License> {
        let machine = self.load(&self.machine, true);
        let mut best = [self.load(&self.user, false), machine.clone()]
            .into_iter()
            .flatten()
            .min_by_key(|l| (l.expired(today), std::cmp::Reverse(l.valid_until)))?;
        // A renewal of IT's licence lands in the user's folder, but it is still the one IT provided.
        if machine.is_some_and(|m| m.id == best.id) {
            best.machine = true;
        }
        Some(best)
    }

    fn load(&self, path: &Path, machine: bool) -> Option<License> {
        // Paths name the user's folder, so the log says which file instead.
        let which = if machine { "machine" } else { "user" };
        let text = match read_small(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                log::warn!("{which} licence file unreadable: {e}");
                return None;
            }
        };
        parse(&text, &self.key, machine).inspect_err(|e| log::warn!("{which} licence file ignored: {e}")).ok()
    }

    fn import(&self, path: &Path) -> Result<License> {
        let text = match read_small(path) {
            Ok(text) => text,
            // Too big, or not text at all.
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => return Err(anyhow::Error::msg(not_a_licence())),
            Err(e) => return Err(anyhow::anyhow!("{} ({e})", t("The file could not be read.", "Die Datei ließ sich nicht lesen."))),
        };
        let license = parse(&text, &self.key, false).map_err(anyhow::Error::msg)?;
        // The file is kept exactly as signed; it is the proof of licence.
        write_atomic(&self.user, &text).context(t("The licence could not be saved.", "Die Lizenz ließ sich nicht speichern."))?;
        log::info!("licence loaded, valid until {}", license.valid_until);
        Ok(license)
    }

    fn remove_user(&self) -> Result<()> {
        match std::fs::remove_file(&self.user) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn renew(&self, today: Date, offline: bool, fetch: impl Fn(&str) -> Result<Vec<u8>>) -> Option<License> {
        if offline {
            return None;
        }
        let current = self.current(today)?;
        if current.valid_until > today + Duration::days(RENEW_BEFORE) || current.valid_until < today - Duration::days(RENEW_AFTER) {
            return None;
        }
        let url = format!("{SERVER_URL}/license/latest?id={}", query_escape(&current.id));
        let text = match fetch(&url).and_then(|body| Ok(String::from_utf8(body)?)) {
            Ok(text) => text,
            Err(e) => {
                // The ID fetches the licence file from the server, so it stays out of the log.
                log::warn!("licence renewal check failed: {}", e.to_string().replace(&current.id, "…"));
                return None;
            }
        };
        let renewed = parse(&text, &self.key, false).ok().filter(|r| r.id == current.id && r.valid_until > current.valid_until)?;
        if let Err(e) = write_atomic(&self.user, &text) {
            log::warn!("renewed licence could not be saved: {e}");
            return None;
        }
        log::info!("licence renewed, valid until {}", renewed.valid_until);
        Some(License { machine: current.machine, ..renewed })
    }
}

/// Verifies the signature and reads the payload; otherwise a sentence for the user. The server signs the
/// base64url text of the payload itself (WebCrypto, SHA-256, signature as raw r‖s), so the bytes checked are
/// exactly the ASCII of the `license` field: no JSON canonicalisation, the same check as the first version did.
fn parse(text: &str, key: &VerifyingKey, machine: bool) -> Result<License, &'static str> {
    let changed = t("The licence file was changed or is not from Noforgetti.", "Die Lizenzdatei wurde verändert oder stammt nicht von Noforgetti.");
    let file: Value = serde_json::from_str(text).map_err(|_| not_a_licence())?;
    let field = |name: &str| file.get(name).and_then(Value::as_str).filter(|s| !s.is_empty());
    let (Some(FORMAT), Some(payload), Some(signature)) = (field("format"), field("license"), field("signature")) else {
        return Err(not_a_licence());
    };
    let signature = Signature::from_slice(&decode(signature).ok_or_else(not_a_licence)?).map_err(|_| changed)?;
    key.verify(payload.as_bytes(), &signature).map_err(|_| changed)?;

    let body: Value = decode(payload).and_then(|bytes| serde_json::from_slice(&bytes).ok()).ok_or_else(not_a_licence)?;
    let text = |name: &str| body.get(name).and_then(Value::as_str);
    let valid_until = text("validUntil").and_then(|s| Date::parse(s, format_description!("[year]-[month]-[day]")).ok());
    let (Some(id), Some(valid_until)) = (text("id"), valid_until) else { return Err(not_a_licence()) };
    Ok(License {
        id: id.into(),
        name: text("name").unwrap_or_default().trim().into(),
        // Missing or odd seat counts mean one seat, as before.
        seats: body.get("seats").and_then(Value::as_i64).map_or(1, |n| n.clamp(1, u32::MAX.into()) as u32),
        valid_until,
        machine,
    })
}

fn not_a_licence() -> &'static str {
    t("This is not a Noforgetti licence file.", "Das ist keine Noforgetti-Lizenzdatei.")
}

/// Base64url as the server writes it (no padding); padded input is accepted too, as the first version did.
fn decode(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s.trim_end_matches('=')).ok()
}

fn query_escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn read_small(path: &Path) -> std::io::Result<String> {
    if std::fs::metadata(path)?.len() > MAX_FILE {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "too big for a licence file"));
    }
    std::fs::read_to_string(path)
}

/// Temp file, then rename: a crash mid-write never leaves half a licence where a whole one was.
fn write_atomic(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{SigningKey, signature::Signer};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use time::macros::date;

    // Signed by services/license/worker.js (WebCrypto) with a throwaway key, in the pretty-printed form the
    // server sends: proves the server's signature format is the one checked here. The key's PEM lines are
    // wrapped at 64 characters, as RFC 7468 asks and the PEM parser insists.
    const WORKER_KEY: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEqekFR77sEyTZ5EVHrgR8L+eZ4NHI
tFNEazIPtVJjnjwf/3u8Hl2GKMHnvFdfCfqcML27/2J/vl+n4/g+Xci5BA==
-----END PUBLIC KEY-----
";
    const WORKER_FILE: &str = r#"{
  "format": "noforgetti-license/1",
  "license": "eyJpZCI6Ik5GLVRFU1QxLVRFU1QyIiwibmFtZSI6IkthbnpsZWkgTcO8bGxlciIsInNlYXRzIjozLCJwbGFuIjoicHJvZmVzc2lvbmFsIiwiaXNzdWVkIjoiMjAyNi0xMi0xOCIsInZhbGlkVW50aWwiOiIyMDI4LTAxLTE3In0",
  "signature": "LkC4FJsS7_xFd3AiWxKVXXL6nyy2NTLBJw1Pik_xQ44YN6f9cT3_zUrWnt-NhBYkBXUt5ZQ-hek1pb9zMdzV8A"
}
"#;
    const ID: &str = "NF-AAAAA-BBBBB";

    fn worker_key() -> VerifyingKey {
        WORKER_KEY.parse().unwrap()
    }

    /// A throwaway key; RFC 6979 signing needs no randomness, so the tests are repeatable.
    fn key(seed: u8) -> SigningKey {
        SigningKey::from_slice(&[seed; 32]).unwrap()
    }

    /// Signs like `signLicence` in worker.js.
    fn sign(key: &SigningKey, payload: &str) -> String {
        let license = URL_SAFE_NO_PAD.encode(payload);
        let signature: Signature = key.sign(license.as_bytes());
        format!(r#"{{"format":"{FORMAT}","license":"{license}","signature":"{}"}}"#, URL_SAFE_NO_PAD.encode(signature.to_bytes()))
    }

    fn file(key: &SigningKey, id: &str, name: &str, seats: u32, until: &str) -> String {
        sign(key, &format!(r#"{{"id":"{id}","name":"{name}","seats":{seats},"plan":"professional","validUntil":"{until}"}}"#))
    }

    fn store(test: &str, key: &SigningKey) -> Store {
        let dir = std::env::temp_dir().join(format!("noforgetti-license-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store { user: dir.join("user").join(FILE_NAME), machine: dir.join("machine").join(FILE_NAME), key: *key.verifying_key() }
    }

    fn place(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn license(name: &str, until: Date, machine: bool) -> License {
        License { id: ID.into(), name: name.into(), seats: 12, valid_until: until, machine }
    }

    /// Another test switches the language for a moment, so texts are checked in either language.
    fn either(text: &str, en: &str, de: &str) -> bool {
        text == en || text == de
    }

    #[test]
    fn reads_a_licence_signed_by_the_server() {
        let l = parse(WORKER_FILE, &worker_key(), false).unwrap();
        assert_eq!(l, License { id: "NF-TEST1-TEST2".into(), name: "Kanzlei Müller".into(), seats: 3, valid_until: date!(2028 - 01 - 17), machine: false });
        assert!(!l.expired(date!(2028 - 01 - 17)));
        assert!(l.expired(date!(2028 - 01 - 18)));
    }

    #[test]
    fn rejects_a_changed_payload_or_another_key() {
        // Same signature, payload edited.
        let tampered = WORKER_FILE.replace("\"eyJ", "\"eyK");
        let error = parse(&tampered, &worker_key(), false).unwrap_err();
        assert!(error.contains("changed") || error.contains("verändert"));
        // Genuine file, but the app's own key did not sign it (this also proves the embedded key loads).
        assert!(parse(WORKER_FILE, &Store::installed().key, false).is_err());
        // A file signed by someone else's key.
        assert!(parse(&file(&key(9), ID, "X", 1, "2030-01-01"), &worker_key(), false).is_err());
    }

    #[test]
    fn rejects_files_that_are_not_licences() {
        let k = key(1);
        let not_licences = [
            String::new(),
            "not json".into(),
            "{}".into(),
            "[]".into(),
            r#"{"format":"noforgetti-license/1","license":"","signature":""}"#.into(),
            r#"{"format":"other","license":"eyJ9","signature":"AA"}"#.into(),
            r#"{"format":"noforgetti-license/1","license":"eyJ9","signature":"not base64!"}"#.into(),
            // Genuinely signed, but the payload is not a licence.
            sign(&k, "not json"),
            sign(&k, r#"{"id":"NF-AAAAA-BBBBB","validUntil":"next year"}"#),
            sign(&k, r#"{"name":"no id","validUntil":"2027-01-01"}"#),
        ];
        for text in &not_licences {
            assert!(parse(text, k.verifying_key(), false).is_err(), "accepted {text:?}");
        }
    }

    #[test]
    fn missing_name_and_seats_fall_back() {
        let k = key(1);
        let l = parse(&sign(&k, r#"{"id":"NF-AAAAA-BBBBB","validUntil":"2027-12-31"}"#), k.verifying_key(), true).unwrap();
        assert_eq!((l.name.as_str(), l.seats, l.machine), ("", 1, true));
        let l = parse(&sign(&k, r#"{"id":"NF-AAAAA-BBBBB","name":"  ","seats":0,"validUntil":"2027-12-31"}"#), k.verifying_key(), false).unwrap();
        assert_eq!((l.name.as_str(), l.seats), ("", 1));
        // Padded base64, as some tools write it, is fine too.
        let padded = WORKER_FILE.replace("8A\"", "8A==\"");
        assert!(parse(&padded, &worker_key(), false).is_ok());
    }

    #[test]
    fn the_licence_that_counts() {
        let k = key(1);
        let s = store("current", &k);
        let today = date!(2027 - 06 - 01);
        assert_eq!(s.current(today), None);

        place(&s.machine, &file(&k, "NF-MACHI-NE111", "IT GmbH", 50, "2027-12-31"));
        assert!(s.current(today).unwrap().machine);

        // An expired licence of the user's does not hide IT's valid one.
        place(&s.user, &file(&k, ID, "Me", 1, "2027-01-31"));
        assert_eq!(s.current(today).unwrap().id, "NF-MACHI-NE111");
        // A valid one that lasts longer counts, and so does one with the same end date.
        place(&s.user, &file(&k, ID, "Me", 1, "2028-01-31"));
        assert_eq!(s.current(today).unwrap(), License { id: ID.into(), name: "Me".into(), seats: 1, valid_until: date!(2028 - 01 - 31), machine: false });
        place(&s.user, &file(&k, ID, "Me", 1, "2027-12-31"));
        assert!(!s.current(today).unwrap().machine);
        // A forged user file is ignored.
        place(&s.user, &file(&key(9), ID, "Me", 1, "2030-01-01"));
        assert!(s.current(today).unwrap().machine);
        // IT's licence renewed into the user's folder is still IT's.
        place(&s.user, &file(&k, "NF-MACHI-NE111", "IT GmbH", 50, "2028-12-31"));
        let renewed = s.current(today).unwrap();
        assert_eq!((renewed.valid_until, renewed.machine), (date!(2028 - 12 - 31), true));

        s.remove_user().unwrap();
        s.remove_user().unwrap();
        assert_eq!(s.current(today).unwrap().valid_until, date!(2027 - 12 - 31));
    }

    #[test]
    fn import_keeps_only_genuine_files() {
        let k = key(1);
        let s = store("import", &k);
        let dir = s.user.parent().unwrap().parent().unwrap().join("downloads");

        // Signed with another key: refused, nothing copied.
        let bogus = dir.join("bogus.nflicense");
        place(&bogus, &file(&key(9), ID, "X", 1, "2030-01-01"));
        assert!(s.import(&bogus).is_err());
        assert!(!s.user.exists());
        // Not a licence at all, too big, or missing: a sentence, nothing copied.
        let big = dir.join("big.json");
        place(&big, &"x".repeat(100_000));
        let error = s.import(&big).unwrap_err().to_string();
        assert!(either(&error, "This is not a Noforgetti licence file.", "Das ist keine Noforgetti-Lizenzdatei."));
        assert!(s.import(&dir.join("missing.json")).is_err());
        assert!(!s.user.exists());

        // Genuine, in either file type: kept byte for byte as the user's licence.
        let text = file(&k, ID, "Praxis Lindner", 1, "2027-12-31");
        for name in ["Praxis Lindner.nflicense", "noforgetti-license.json"] {
            place(&dir.join(name), &text);
            assert_eq!(s.import(&dir.join(name)).unwrap().name, "Praxis Lindner");
            assert_eq!(std::fs::read_to_string(&s.user).unwrap(), text);
        }
        assert_eq!(s.current(date!(2027 - 06 - 01)).unwrap().id, ID);
    }

    #[test]
    fn a_licence_near_its_end_fetches_the_renewed_file_by_itself() {
        let k = key(1);
        let s = store("renew", &k);
        place(&s.machine, &file(&k, ID, "Kanzlei Müller", 3, "2027-12-31"));
        let reply = RefCell::new(file(&k, ID, "Kanzlei Müller", 5, "2028-12-31"));
        let asked = RefCell::new(Vec::new());
        let fetch = |url: &str| {
            asked.borrow_mut().push(url.to_string());
            Ok(reply.borrow().clone().into_bytes())
        };

        // Far from the end, or offline, nothing is asked; 46 days before is still too far.
        assert_eq!(s.renew(date!(2027 - 06 - 01), false, fetch), None);
        assert_eq!(s.renew(date!(2027 - 11 - 15), false, fetch), None);
        assert_eq!(s.renew(date!(2027 - 12 - 01), true, fetch), None);
        assert!(asked.borrow().is_empty());

        // 45 days before: the newer file lands in the user's folder, also when IT placed the old one.
        let renewed = s.renew(date!(2027 - 11 - 16), false, fetch).unwrap();
        assert_eq!(*asked.borrow(), ["https://license.noforgetti.com/license/latest?id=NF-AAAAA-BBBBB"]);
        assert_eq!((renewed.seats, renewed.valid_until, renewed.machine), (5, date!(2028 - 12 - 31), true));
        assert_eq!(s.current(date!(2027 - 11 - 16)), Some(renewed));

        // The same file again, a foreign one, another licence's or a failed request change nothing.
        let today = date!(2028 - 12 - 01);
        assert_eq!(s.renew(today, false, fetch), None);
        *reply.borrow_mut() = file(&key(9), ID, "X", 9, "2030-12-31");
        assert_eq!(s.renew(today, false, fetch), None);
        *reply.borrow_mut() = file(&k, "NF-OTHER-11111", "X", 9, "2030-12-31");
        assert_eq!(s.renew(today, false, fetch), None);
        assert_eq!(s.renew(today, false, |_: &str| Err(anyhow::anyhow!("no connection"))), None);
        assert_eq!(asked.borrow().len(), 4);
        assert_eq!(s.current(today).unwrap().valid_until, date!(2028 - 12 - 31));

        // Until 60 days after the end date it keeps asking, then it stops.
        let before = asked.borrow().len();
        assert_eq!(s.renew(date!(2029 - 03 - 01), false, fetch), None);
        assert_eq!(s.renew(date!(2029 - 03 - 02), false, fetch), None);
        assert_eq!(asked.borrow().len(), before + 1);
    }

    #[test]
    fn private_and_the_business_trial() {
        let none = Policy::default();
        let start = date!(2026 - 12 - 18);
        let at = |config: &Config, today: Date| LicenseState::new(None, config, &none, today, false);
        let mut c = Config::default();
        assert_eq!(at(&c, start).status, Status::Private);
        set_business(&mut c, false, start);
        assert_eq!(at(&c, start).status, Status::Private);

        set_business(&mut c, true, start);
        assert_eq!(at(&c, start).status, Status::Trial { days_left: 30 });
        assert_eq!(at(&c, start + Duration::days(29)).status, Status::Trial { days_left: 1 });
        let over = start + Duration::days(30);
        assert_eq!(at(&c, over).status, Status::TrialOver);

        // Switching to Private and back never restarts the trial.
        set_business(&mut c, false, over);
        assert_eq!(at(&c, over).status, Status::Private);
        set_business(&mut c, true, over);
        assert_eq!(at(&c, over).status, Status::TrialOver);
        // Without a recorded start the trial begins rather than being over.
        c.license.business_since = None;
        assert_eq!(at(&c, over).status, Status::Trial { days_left: 30 });
    }

    #[test]
    fn the_reminder_comes_at_most_weekly_and_never_while_recording() {
        let none = Policy::default();
        let mut c = Config::default();
        let start = date!(2026 - 12 - 18);
        set_business(&mut c, true, start);
        let due = |c: &Config, today: Date, recording: bool| LicenseState::new(None, c, &none, today, recording).reminder_due;

        assert!(!due(&c, start + Duration::days(29), false), "not during the trial");
        let day = start + Duration::days(40);
        assert!(due(&c, day, false));
        assert!(!due(&c, day, true));
        reminder_shown(&mut c, day);
        assert!(!due(&c, day, false));
        assert!(!due(&c, day + Duration::days(6), false));
        assert!(due(&c, day + Duration::days(7), false));
        // Never with a licence, expired or not, and never for Private.
        assert!(!LicenseState::new(Some(license("", day, false)), &c, &none, day + Duration::days(30), false).reminder_due);
        set_business(&mut c, false, day);
        assert!(!due(&c, day + Duration::days(30), false));
    }

    #[test]
    fn licences_and_organisations() {
        let none = Policy::default();
        let managed = Policy::from_map(BTreeMap::from([("privacy.offline".to_string(), Value::from(1))]));
        let c = Config::default();
        let today = date!(2026 - 12 - 18);
        let at = |l: Option<License>, policy: &Policy| LicenseState::new(l, &c, policy, today, false).status;

        let valid = license("Muster GmbH", date!(2027 - 12 - 18), false);
        let old = license("Muster GmbH", date!(2026 - 12 - 17), false);
        assert_eq!(at(Some(valid.clone()), &none), Status::Licensed(valid.clone()));
        assert_eq!(at(Some(old.clone()), &none), Status::Expired(old.clone()));
        let it = License { machine: true, ..valid.clone() };
        let it_old = License { machine: true, ..old.clone() };
        assert_eq!(at(Some(it.clone()), &managed), Status::FromIt(it));
        assert_eq!(at(Some(it_old.clone()), &none), Status::FromItExpired(it_old));
        // A user's licence counts in a managed installation too.
        assert_eq!(at(Some(valid.clone()), &managed), Status::Licensed(valid));

        // Managed without a licence: missing, whatever the user answered...
        assert_eq!(at(None, &managed), Status::ManagedMissing);
        let mut private = Config::default();
        set_business(&mut private, false, today);
        assert_eq!(LicenseState::new(None, &private, &managed, today, false).status, Status::ManagedMissing);
        // ...unless the organisation fixed "private" by rule.
        let free = Policy::from_map(BTreeMap::from([("license.usage".to_string(), Value::from("private"))]));
        free.apply(&mut private);
        assert_eq!(LicenseState::new(None, &private, &free, today, false).status, Status::Private);
    }

    #[test]
    fn every_state_has_its_card_line_and_buttons() {
        use Action::*;
        let named = license("Muster GmbH", date!(2027 - 12 - 18), false);
        let unnamed = License { name: String::new(), seats: 1, ..named.clone() };
        let it = License { machine: true, ..named.clone() };
        let cases = [
            (Status::Private, None, vec![SwitchToBusiness, BuyForTeam]),
            (Status::Trial { days_left: 23 }, Some(("Business trial · 23 days left", "Business-Test · noch 23 Tage")), vec![Buy, LoadFile, PrivateAfterAll]),
            (Status::TrialOver, Some(("Business without a licence", "Business ohne Lizenz")), vec![Buy, LoadFile, PrivateAfterAll]),
            (Status::Licensed(named.clone()), None, vec![Manage, LoadOtherFile]),
            (Status::Licensed(unnamed.clone()), None, vec![Manage]),
            (Status::Expired(named.clone()), Some(("Licence expired", "Lizenz abgelaufen")), vec![Renew, LoadFile]),
            (Status::FromIt(it.clone()), None, vec![]),
            (Status::FromItExpired(it.clone()), Some(("Licence expired", "Lizenz abgelaufen")), vec![CopyItNote]),
            (Status::ManagedMissing, Some(("Licence missing", "Lizenz fehlt")), vec![CopyItNote]),
        ];
        for (status, line, actions) in cases {
            let card = status.card();
            assert_eq!(card.actions, actions, "{status:?}");
            assert_eq!(status.sidebar().is_some(), line.is_some(), "{status:?}");
            if let (Some(text), Some((en, de))) = (status.sidebar(), line) {
                assert!(either(&text, en, de), "{text}");
            }
            assert!(!card.title.is_empty() && !card.body.is_empty() && !card.body.contains("  "), "{card:?}");
            assert!(card.actions.iter().all(|a| !a.label().is_empty()));
            assert_eq!(status.it_note().is_some(), actions == [CopyItNote]);
        }

        // A name fills its sentence; without one there is no sentence with a gap.
        assert!(either(&Status::Licensed(named.clone()).card().title, "Licensed to Muster GmbH", "Lizenziert für Muster GmbH"));
        let card = Status::Licensed(unnamed.clone()).card();
        assert!(either(&card.title, "Licensed", "Lizenziert"));
        assert!(either(&card.body, "1 seat · valid until 18 Dec 2027 · no. NF-AAAAA-BBBBB.", "1 Platz · gültig bis 18.12.2027 · Nr. NF-AAAAA-BBBBB."));
        assert!(Status::Expired(named).card().body.contains("Muster GmbH"));
        let body = Status::Expired(unnamed).card().body;
        assert!(body.starts_with("The licence ran out on 18 Dec 2027.") || body.starts_with("Die Lizenz ist am 18.12.2027 abgelaufen."), "{body}");
        assert!(Status::FromItExpired(it).it_note().unwrap().contains(ID));
        assert_eq!(Action::Buy.url(), Some(BUY_URL));
        assert_eq!(Action::LoadFile.url(), None);
    }

    #[test]
    fn the_reminder_dialog_names_what_was_recorded() {
        let card = reminder_dialog(46, 31.0 * 3600.0);
        assert_eq!(card.actions, [Action::Buy, Action::LoadFile, Action::Later, Action::PrivateAfterAll]);
        assert!(card.body.contains("46") && card.body.contains("31"), "{}", card.body);
        assert!(reminder_dialog(1, 42.0 * 60.0).body.contains("42 min"));
        let empty = reminder_dialog(0, 0.0).body;
        assert!(!empty.contains("Since") && !empty.contains("Seit") && !empty.contains("  "), "{empty}");
    }
}
