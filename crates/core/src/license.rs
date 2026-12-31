//! Settings → Licence: the open-source licence, the one-time hint to support Noforgetti, and the
//! support package of a company.
//!
//! Noforgetti is GPL-3.0 and free for everyone.
//! Companies may buy a support package; its proof is a JSON file signed with ECDSA P-256, like the supporter
//! licence that the licence server (`services/license`) issues, checked offline against `docs/signing/noforgetti-license.pub.pem`. The
//! user loads it (Settings → Licence, or a double-click on a `.nflicense`), IT places one for every user of the
//! computer in the machine folder. Only near its end date does `renew` fetch the renewed file, sending the
//! licence ID and nothing else. Nothing is ever locked, with or without the file.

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
/// What "Support Noforgetti…" shows and explains (the licence server's own support page).
pub const SUPPORT_URL: &str = "https://license.noforgetti.com/support";
pub const PORTAL_URL: &str = "https://license.noforgetti.com/portal";
/// The hint to support Noforgetti comes once, this many days after the first start.
pub const HINT_AFTER_DAYS: i64 = 30;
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

/// A verified support package or supporter licence.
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
    /// The supporter licence (plan "supporter"): a thank-you, not a package. Bought once it never runs out; monthly
    /// it runs with the subscription and renews like a package.
    pub supporter: bool,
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

/// The licence IT placed for every user of this computer, if its file is genuine.
pub fn for_everyone() -> Option<License> {
    let store = Store::installed();
    store.load(&store.machine, true)
}

/// "Load licence file…" and a double-click on a `.nflicense`: checks the file and, when it is genuine, keeps
/// a copy as the user's file. The error is a sentence for the user.
pub fn import(path: &Path) -> Result<License> {
    Store::installed().import(path)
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

/// Remembers the first start, from which the support hint counts. Returns whether the config changed (save it then).
pub fn note_first_start(config: &mut Config, today: Date) -> bool {
    // A date in the future comes from a clock that was wrong at the first start; it counts from today then.
    if config.license.first_seen.is_some_and(|first| first <= today) {
        return false;
    }
    config.license.first_seen = Some(today);
    true
}

/// Call when the support hint was shown; it never comes again. Save the config afterwards.
pub fn hint_shown(config: &mut Config, today: Date) {
    config.license.reminder_shown = Some(today);
}

/// Reads the licence files and works out what to show. `recording` keeps the hint away during a call.
pub fn state(config: &Config, policy: &Policy, today: Date, recording: bool) -> LicenseState {
    LicenseState::new(current(today), config, policy, today, recording)
}

/// What the Licence page, the sidebar line and the one-time support hint show.
#[derive(Clone, Debug, PartialEq)]
pub struct LicenseState {
    pub status: Status,
    /// Show "Enjoying Noforgetti?" (`hint_dialog`) now, when the window opens: 30 days after the first start,
    /// once ever, never during a recording, never where an organisation manages the installation and never with a
    /// package. Call `hint_shown` once it is shown.
    pub hint_due: bool,
}

/// The states of Settings → Licence.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// No package: free, as for everyone.
    Free,
    /// The user supports Noforgetti (a supporter licence that has not run out): a thank-you, nothing else.
    Supporter(License),
    Licensed(License),
    Expired(License),
    /// A package IT placed for every user of this computer.
    FromIt(License),
    FromItExpired(License),
}

impl LicenseState {
    /// The rules without touching any file: `current` is the licence that counts.
    pub fn new(current: Option<License>, config: &Config, policy: &Policy, today: Date, recording: bool) -> Self {
        let status = match current {
            Some(l) if l.supporter && !l.expired(today) => Status::Supporter(l),
            // A monthly supporter who cancelled is simply free again: no warning, nothing to renew.
            Some(l) if l.supporter => Status::Free,
            Some(l) if l.machine && l.expired(today) => Status::FromItExpired(l),
            Some(l) if l.machine => Status::FromIt(l),
            Some(l) if l.expired(today) => Status::Expired(l),
            Some(l) => Status::Licensed(l),
            None => Status::Free,
        };
        let hint_due = status == Status::Free
            && !recording
            && !policy.managed()
            && config.license.reminder_shown.is_none()
            && config.license.first_seen.is_some_and(|first| today - first >= Duration::days(HINT_AFTER_DAYS));
        Self { status, hint_due }
    }
}

/// One block of licence text: the card on Settings → Licence, or the support hint.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Drawn in the warning colour.
    pub warn: bool,
    /// The small line above the title; empty in the dialog.
    pub kicker: String,
    pub title: String,
    pub body: String,
    /// In this order; `Action` says what each one does.
    pub actions: Vec<Action>,
}

/// The buttons and links of the licence card and the hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Primary: opens the dialog with the ways to support (`support_dialog`).
    ChooseSupport,
    /// Opens the checkout for this way to support.
    Support(Tier),
    /// Link: opens the support page, where monthly and once can be any amount.
    OtherAmount,
    /// Opens the page with the support packages for companies.
    ForOrganisations,
    /// File picker, then `import`.
    LoadFile,
    LoadOtherFile,
    /// Opens the customer portal.
    Manage,
    /// Primary: opens the page with the support packages.
    Renew,
    /// Copies `Status::it_note`.
    CopyItNote,
    /// Closes the hint.
    Later,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::ChooseSupport => t("Support Noforgetti…", "Noforgetti unterstützen…"),
            Action::Support(tier) => tier.label(),
            Action::OtherAmount => t("Once, or another amount…", "Einmalig oder eigener Betrag…"),
            Action::ForOrganisations => t("See the support packages", "Support-Pakete ansehen"),
            Action::LoadFile => t("Load licence file…", "Lizenzdatei laden…"),
            Action::LoadOtherFile => t("Load another file…", "Andere Datei laden…"),
            Action::Manage => t("Manage", "Verwalten"),
            Action::Renew => t("Renew", "Verlängern"),
            Action::CopyItNote => t("Copy a note for IT", "Hinweis für die IT kopieren"),
            Action::Later => t("No thanks", "Nein danke"),
        }
    }

    /// The page it opens, for the actions that open one.
    pub fn url(self) -> Option<&'static str> {
        match self {
            Action::Support(tier) => Some(tier.url()),
            Action::OtherAmount => Some(SUPPORT_URL),
            Action::ForOrganisations | Action::Renew => Some(t("https://noforgetti.com/business/#packages", "https://noforgetti.com/de/firmen/#packages")),
            Action::Manage => Some(PORTAL_URL),
            _ => None,
        }
    }
}

/// The monthly amounts the app offers (cancel any time). Each buys the supporter licence through its own checkout
/// behind the licence server (`/support/<key>`); once, and any other amount, are on the support page (`OtherAmount`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Monthly3,
    Monthly10,
    Monthly15,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Monthly3, Tier::Monthly10, Tier::Monthly15];

    pub fn label(self) -> &'static str {
        match self {
            Tier::Monthly3 => t("€3 a month", "3 € im Monat"),
            Tier::Monthly10 => t("€10 a month", "10 € im Monat"),
            Tier::Monthly15 => t("€15 a month", "15 € im Monat"),
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Tier::Monthly3 => "https://license.noforgetti.com/support/m3",
            Tier::Monthly10 => "https://license.noforgetti.com/support/m10",
            Tier::Monthly15 => "https://license.noforgetti.com/support/m15",
        }
    }
}

/// Why support, in the words of the dialogs: one developer, and real costs.
fn why_support() -> &'static str {
    t(
        "I build Noforgetti on my own, and it stays free and open source. The server, the Windows certificate \
         and the Apple developer account still cost money. If you like, chip in. You get an invoice, and the monthly \
         amounts can be cancelled any time.",
        "Ich baue Noforgetti allein, und es bleibt kostenlos und Open Source. Server, das Zertifikat für \
         Windows und das Apple-Konto für den Mac kosten trotzdem Geld. Wenn du magst, hilf mit. Es gibt eine Rechnung, \
         und die monatlichen Beträge sind jederzeit kündbar.",
    )
}

/// "Support Noforgetti…": the ways to support, with the reason.
pub fn support_dialog() -> Card {
    Card {
        warn: false,
        kicker: String::new(),
        title: t("Support Noforgetti", "Noforgetti unterstützen").into(),
        body: format!(
            "{} {}",
            why_support(),
            t("You get a supporter licence: the app says thank you and stops asking.", "Du bekommst eine Unterstützer-Lizenz: Die App sagt Danke und fragt nicht mehr.")
        ),
        actions: Tier::ALL.iter().map(|tier| Action::Support(*tier)).chain([Action::OtherAmount]).collect(),
    }
}

impl Status {
    /// The line above Settings in the sidebar; `None` when there is nothing to say.
    pub fn sidebar(&self) -> Option<String> {
        match self {
            Status::Expired(_) | Status::FromItExpired(_) => Some(t("Package expired", "Paket abgelaufen").into()),
            Status::Free | Status::Supporter(_) | Status::Licensed(_) | Status::FromIt(_) => None,
        }
    }

    /// The card on Settings → Licence. IT's package offers no portal or file buttons.
    pub fn card(&self) -> Card {
        use Action::*;
        let card = |warn, kicker: &str, title: &str, body: &str, actions: &[Action]| Card {
            warn,
            kicker: kicker.into(),
            title: title.into(),
            body: body.into(),
            actions: actions.to_vec(),
        };
        let package = t("Support package", "Support-Paket");
        let expired = t("Expired", "Abgelaufen");
        let still = t("Noforgetti keeps working as before.", "Noforgetti läuft weiter wie bisher.");
        match self {
            Status::Free => card(
                false,
                t("Open source · GPL-3.0", "Open Source · GPL-3.0"),
                t("Free for everyone", "Kostenlos für alle"),
                t(
                    "Privately, at work and in organisations of any size. Nothing is ever locked. If Noforgetti helps you, \
                     chip in for the server, the Windows certificate and the Apple developer account: monthly from €3 or \
                     once, at an amount you choose.",
                    "Privat, im Job und in Organisationen jeder Größe. Gesperrt wird nie etwas. Wenn dir Noforgetti hilft, \
                     hilf mit bei Server, Zertifikat für Windows und Apple-Konto für den Mac: \
                     monatlich ab 3 € oder einmalig, den Betrag wählst du.",
                ),
                &[ChooseSupport, LoadFile],
            ),
            Status::Supporter(l) => card(
                false,
                t("Supporter", "Unterstützer"),
                &if l.name.is_empty() { t("Thank you!", "Danke!").to_string() } else { t("Thank you, {name}!", "Danke, {name}!").replace("{name}", &l.name) },
                &if l.valid_until.year() >= 2099 {
                    t(
                        "You support Noforgetti and help keep it free for everyone. This licence never runs out, and \
                         Noforgetti will not ask again.",
                        "Du unterstützt Noforgetti und hilfst, dass es für alle kostenlos bleibt. Diese Lizenz läuft nie ab, und \
                         Noforgetti fragt nicht mehr.",
                    )
                    .to_string()
                } else {
                    format!(
                        "{} {}",
                        t("You support Noforgetti every month and help keep it free for everyone.", "Du unterstützt Noforgetti jeden Monat und hilfst, dass es für alle kostenlos bleibt."),
                        t("Cancel any time under Manage.", "Kündigen geht jederzeit unter „Verwalten“.")
                    )
                },
                // Monthly: the portal is where it is cancelled.
                if l.valid_until.year() >= 2099 { &[] } else { &[Manage] },
            ),
            Status::Licensed(l) => card(
                false,
                package,
                &licensed_to(l),
                &format!("{} · {} · {}. {}", seats(l), until(l), number(l), t("Questions? Write to hello@noforgetti.com.", "Fragen? Schreib an hello@noforgetti.com.")),
                &[LoadOtherFile],
            ),
            Status::Expired(l) => card(true, package, expired, &format!("{} {still}", ran_out(l)), &[Renew, LoadFile]),
            Status::FromIt(l) => card(
                false,
                package,
                &licensed_to(l),
                &format!("{} · {}. {}", seats(l), until(l), t("Provided by your IT.", "Von deiner IT bereitgestellt.")),
                &[],
            ),
            Status::FromItExpired(l) => card(
                true,
                package,
                expired,
                &format!("{} {}", ran_out(l), t("Your IT can renew it. Everything keeps working.", "Deine IT kann es verlängern. Alles funktioniert weiter.")),
                &[CopyItNote],
            ),
        }
    }

    /// The card under it, for whoever has no support package yet: companies can buy one. The price is on the page it
    /// opens, so that an old version never names a wrong one.
    pub fn company_card(&self) -> Option<Card> {
        matches!(self, Status::Free | Status::Supporter(_)).then(|| Card {
            warn: false,
            kicker: t("Support packages", "Support-Pakete").into(),
            title: t("Support for your company", "Support für deine Firma").into(),
            body: t(
                "Support by email straight from the developer, with rollout, rules and bugs. The package also pays for the further \
                 development of Noforgetti. One flat price a year for the whole company, paid by card or invoice.",
                "Support per E-Mail direkt vom Entwickler, beim Verteilen, bei Regeln und bei Fehlern. Das Paket bezahlt auch die \
                 Weiterentwicklung von Noforgetti. Ein fester Preis im Jahr für die ganze Firma, mit Karte oder auf Rechnung.",
            )
            .into(),
            actions: vec![Action::ForOrganisations],
        })
    }

    /// What "Copy a note for IT" puts on the clipboard: what ran out and where the renewed file goes.
    pub fn it_note(&self) -> Option<String> {
        let Status::FromItExpired(l) = self else { return None };
        let path = paths::machine_dir().join(FILE_NAME).display().to_string();
        let guide = t("https://noforgetti.com/deploy/", "https://noforgetti.com/de/verteilen/");
        let note = t(
            "The Noforgetti support package {id} on this computer ran out on {date}. For a new licence file write to \
             hello@noforgetti.com and place it at {path} (guide: {guide}).",
            "Das Noforgetti-Support-Paket {id} auf diesem Rechner ist am {date} abgelaufen. Eine neue Lizenzdatei gibt \
             es per E-Mail an hello@noforgetti.com, sie gehört nach {path} (Anleitung: {guide}).",
        );
        Some(
            note.replace("{id}", &l.id)
                .replace("{date}", &date_text(l.valid_until))
                .replace("{guide}", guide)
                .replace("{path}", &path),
        )
    }
}

/// The one-time "Enjoying Noforgetti?" hint. `calls` and `seconds` are what was recorded since the first start;
/// with nothing recorded that sentence is left out.
pub fn hint_dialog(calls: u64, seconds: f64) -> Card {
    let since = if calls == 0 {
        String::new()
    } else {
        // Whole hours as words ("31 hours"); under an hour "42 min", never "0 hours".
        let time = if seconds >= 3600.0 { count((seconds / 3600.0).round() as u64, "hour", "hours", "Stunde", "Stunden") } else { duration(seconds) };
        format!(
            "{} ",
            t("Since you started: {calls}, {time}.", "Seit dem Start: {calls}, {time}.")
                .replace("{calls}", &count(calls, "call", "calls", "Gespräch", "Gespräche"))
                .replace("{time}", &time)
        )
    };
    Card {
        warn: false,
        kicker: String::new(),
        title: t("Enjoying Noforgetti?", "Gefällt dir Noforgetti?").into(),
        body: format!(
            "{since}{} {} {}",
            why_support(),
            t("For companies there are support packages with help by email.", "Für Firmen gibt es Support-Pakete mit Hilfe per E-Mail."),
            t("This question comes only this once.", "Diese Frage kommt nur dieses eine Mal.")
        ),
        actions: Tier::ALL.iter().map(|tier| Action::Support(*tier)).chain([Action::OtherAmount, Action::ForOrganisations, Action::Later]).collect(),
    }
}

/// Under the card, always.
pub fn fine_print() -> &'static str {
    t("You may use, study, change and share Noforgetti.", "Du darfst Noforgetti nutzen, prüfen, ändern und weitergeben.")
}

fn seats(l: &License) -> String {
    count(l.seats.into(), "person", "people", "Person", "Personen")
}

fn until(l: &License) -> String {
    t("valid until {date}", "gültig bis {date}").replace("{date}", &date_text(l.valid_until))
}

fn number(l: &License) -> String {
    t("no. {id}", "Nr. {id}").replace("{id}", &l.id)
}

fn licensed_to(l: &License) -> String {
    if l.name.is_empty() { t("Active", "Aktiv").into() } else { t("For {name}", "Für {name}").replace("{name}", &l.name) }
}

/// "Muster GmbH's package ran out on 18 Dec 2026." or, without a name, "The package ran out on …".
fn ran_out(l: &License) -> String {
    let sentence = if l.name.is_empty() {
        t("The package ran out on {date}.", "Das Paket ist am {date} abgelaufen.")
    } else {
        t("{name}'s package ran out on {date}.", "Das Paket von {name} ist am {date} abgelaufen.")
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
            .min_by_key(|l| (l.expired(today), l.supporter, std::cmp::Reverse(l.valid_until)))?;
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
        write_atomic(&self.user, &text).context(t("The licence could not be saved", "Die Lizenz ließ sich nicht speichern"))?;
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
/// exactly the ASCII of the `license` field: no JSON canonicalisation.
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
        supporter: text("plan") == Some("supporter"),
    })
}

fn not_a_licence() -> &'static str {
    t("This is not a Noforgetti licence file.", "Das ist keine Noforgetti-Lizenzdatei.")
}

/// Base64url as the server writes it (no padding); padded input is accepted too.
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
    crate::paths::read_text(path)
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
        License { id: ID.into(), name: name.into(), seats: 12, valid_until: until, machine, supporter: false }
    }

    /// Another test switches the language for a moment, so texts are checked in either language.
    fn either(text: &str, en: &str, de: &str) -> bool {
        text == en || text == de
    }

    #[test]
    fn reads_a_licence_signed_by_the_server() {
        let l = parse(WORKER_FILE, &worker_key(), false).unwrap();
        assert_eq!(l, License { id: "NF-TEST1-TEST2".into(), name: "Kanzlei Müller".into(), seats: 3, valid_until: date!(2028 - 01 - 17), machine: false, supporter: false });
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
        assert_eq!(s.current(today).unwrap(), License { id: ID.into(), name: "Me".into(), seats: 1, valid_until: date!(2028 - 01 - 31), machine: false, supporter: false });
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
    fn the_support_hint_comes_once_thirty_days_after_the_first_start() {
        let none = Policy::default();
        let start = date!(2026 - 12 - 18);
        let mut c = Config::default();
        let due = |c: &Config, today: Date, recording: bool| LicenseState::new(None, c, &none, today, recording).hint_due;

        assert!(!due(&c, start + Duration::days(400), false), "never without a first start");
        assert!(note_first_start(&mut c, start));
        assert!(!note_first_start(&mut c, start + Duration::days(5)), "the first start stays");
        assert_eq!(c.license.first_seen, Some(start));
        assert!(!due(&c, start + Duration::days(29), false));
        let day = start + Duration::days(30);
        assert!(due(&c, day, false));
        assert!(!due(&c, day, true), "never while recording");
        // Never with a package, valid or not, and never where an organisation manages Noforgetti.
        assert!(!LicenseState::new(Some(license("", day, false)), &c, &none, day + Duration::days(30), false).hint_due);
        let managed = Policy::from_map(BTreeMap::from([("privacy.offline".to_string(), Value::from(1))]));
        assert!(!LicenseState::new(None, &c, &managed, day, false).hint_due);
        // Once shown, never again.
        hint_shown(&mut c, day);
        assert!(!due(&c, day + Duration::days(365), false));
    }

    #[test]
    fn a_supporter_licence_says_thank_you_and_never_asks() {
        let k = key(1);
        let l = parse(&sign(&k, r#"{"id":"NF-AAAAA-BBBBB","name":"Mia","plan":"supporter","validUntil":"2100-01-31"}"#), k.verifying_key(), false).unwrap();
        assert!(l.supporter);
        let mut c = Config::default();
        note_first_start(&mut c, date!(2026 - 01 - 01));
        let state = LicenseState::new(Some(l.clone()), &c, &Policy::default(), date!(2027 - 01 - 01), false);
        assert_eq!(state.status, Status::Supporter(l));
        assert!(!state.hint_due);
        assert!(either(&state.status.card().title, "Thank you, Mia!", "Danke, Mia!"));
        // A monthly supporter who cancelled is free again, without a warning.
        let ran_out = License { supporter: true, valid_until: date!(2026 - 12 - 31), ..license("Mia", date!(2026 - 12 - 31), false) };
        let state = LicenseState::new(Some(ran_out), &c, &Policy::default(), date!(2027 - 01 - 01), false);
        assert_eq!((state.status.clone(), state.status.sidebar()), (Status::Free, None));
        // A package IT placed counts over the thank-you.
        let s = store("supporter", &k);
        place(&s.user, &sign(&k, r#"{"id":"NF-SUPPO-RTER1","plan":"supporter","validUntil":"2100-01-31"}"#));
        place(&s.machine, &file(&k, ID, "IT GmbH", 50, "2027-12-31"));
        assert_eq!(s.current(date!(2027 - 06 - 01)).unwrap().id, ID);
    }

    #[test]
    fn packages_and_organisations() {
        let none = Policy::default();
        let managed = Policy::from_map(BTreeMap::from([("privacy.offline".to_string(), Value::from(1))]));
        let c = Config::default();
        let today = date!(2026 - 12 - 18);
        let at = |l: Option<License>, policy: &Policy| LicenseState::new(l, &c, policy, today, false).status;

        // Without a package everyone is free, managed or not.
        assert_eq!(at(None, &none), Status::Free);
        assert_eq!(at(None, &managed), Status::Free);
        let valid = license("Muster GmbH", date!(2027 - 12 - 18), false);
        let old = license("Muster GmbH", date!(2026 - 12 - 17), false);
        assert_eq!(at(Some(valid.clone()), &none), Status::Licensed(valid.clone()));
        assert_eq!(at(Some(old.clone()), &none), Status::Expired(old.clone()));
        let it = License { machine: true, ..valid.clone() };
        let it_old = License { machine: true, ..old.clone() };
        assert_eq!(at(Some(it.clone()), &managed), Status::FromIt(it));
        assert_eq!(at(Some(it_old.clone()), &none), Status::FromItExpired(it_old));
        assert_eq!(at(Some(valid.clone()), &managed), Status::Licensed(valid));
    }

    #[test]
    fn every_state_has_its_card_line_and_buttons() {
        use Action::*;
        let named = license("Muster GmbH", date!(2027 - 12 - 18), false);
        let unnamed = License { name: String::new(), seats: 1, ..named.clone() };
        let it = License { machine: true, ..named.clone() };
        let cases = [
            (Status::Free, None, vec![ChooseSupport, LoadFile]),
            (Status::Supporter(License { supporter: true, valid_until: date!(2100 - 01 - 31), ..named.clone() }), None, vec![]),
            (Status::Supporter(License { supporter: true, ..named.clone() }), None, vec![Manage]),
            (Status::Licensed(named.clone()), None, vec![LoadOtherFile]),
            (Status::Licensed(unnamed.clone()), None, vec![LoadOtherFile]),
            (Status::Expired(named.clone()), Some(("Package expired", "Paket abgelaufen")), vec![Renew, LoadFile]),
            (Status::FromIt(it.clone()), None, vec![]),
            (Status::FromItExpired(it.clone()), Some(("Package expired", "Paket abgelaufen")), vec![CopyItNote]),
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
            // The packages are offered to whoever has none.
            assert_eq!(status.company_card().is_some(), matches!(status, Status::Free | Status::Supporter(_)), "{status:?}");
        }

        // A name fills its sentence; without one there is no sentence with a gap.
        assert!(either(&Status::Licensed(named.clone()).card().title, "For Muster GmbH", "Für Muster GmbH"));
        let card = Status::Licensed(unnamed.clone()).card();
        assert!(either(&card.title, "Active", "Aktiv"));
        assert!(card.body.starts_with("1 person · valid until 18 Dec 2027 · no. NF-AAAAA-BBBBB.") || card.body.starts_with("1 Person · gültig bis 18.12.2027 · Nr. NF-AAAAA-BBBBB."), "{}", card.body);
        assert!(Status::Expired(named).card().body.contains("Muster GmbH"));
        let body = Status::Expired(unnamed).card().body;
        assert!(body.starts_with("The package ran out on 18 Dec 2027.") || body.starts_with("Das Paket ist am 18.12.2027 abgelaufen."), "{body}");
        assert!(Status::FromItExpired(it).it_note().unwrap().contains(ID));
        assert_eq!(Action::ChooseSupport.url(), None);
        let urls: Vec<_> = Tier::ALL.iter().map(|tier| Action::Support(*tier).url().unwrap()).collect();
        assert_eq!(urls.iter().filter(|u| u.starts_with(SUPPORT_URL)).count(), 3);
        assert_eq!(support_dialog().actions.len(), 4);
        assert_eq!(Action::OtherAmount.url(), Some(SUPPORT_URL));
        assert_eq!(Action::LoadFile.url(), None);
    }

    #[test]
    fn the_hint_names_what_was_recorded() {
        let card = hint_dialog(46, 31.0 * 3600.0);
        assert_eq!(card.actions.len(), 6);
        assert!(card.actions.contains(&Action::ForOrganisations));
        assert_eq!(card.actions.last(), Some(&Action::Later));
        assert!(card.body.contains("46") && card.body.contains("31"), "{}", card.body);
        assert!(hint_dialog(1, 42.0 * 60.0).body.contains("42 min"));
        let empty = hint_dialog(0, 0.0).body;
        assert!(!empty.contains("Since") && !empty.contains("Seit") && !empty.contains("  ") && !empty.starts_with(' '), "{empty}");
    }
}
