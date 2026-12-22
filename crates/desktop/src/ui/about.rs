//! Settings → Info: the card with the version and the update state, then Updates, Help and
//! About. The state is one of eight, and "not checked yet" and "failed" are never shown as "up to date".

use super::settings::switch_row;
use super::widgets::{group, muted, page, wide_row, row_i};
use crate::app::{self, Model};
use crate::theme::Brand;
use crate::update::State;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::i18n::{german, t};
use noforgetti_core::update::Version;

const WEBSITE: &str = "https://noforgetti.com/";
const GITHUB: &str = "https://github.com/noforgetti/noforgetti";
/// The licence texts travel inside the program (copies of `LICENSE` and `THIRD-PARTY-NOTICES.md`), so the list of
/// licences opens offline and always matches this version.
// The notices (name, contributions, the MIT parts) first, then the GPL itself.
const LICENCE_TEXT: &str = concat!(include_str!("../../../../NOTICE.md"), "\n\n---\n\n", include_str!("../../../../LICENSE"));
const NOTICES_TEXT: &str = include_str!("../../../../THIRD-PARTY-NOTICES.md");

/// Writes a bundled text as `<data folder>/licenses/<name>` (a plain .txt opens in any editor, a .md often in none)
/// and opens it. A byte order mark makes Notepad read the umlauts as UTF-8.
pub(super) fn open_bundled(name: &str, text: &str, cx: &mut App) {
    let dir = noforgetti_core::paths::data_dir().join("licenses");
    let path = dir.join(name);
    let body = format!("\u{feff}{text}");
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::read_to_string(&path).map_or(true, |old| old != body) {
        let _ = std::fs::write(&path, &body);
    }
    cx.open_with_system(&path);
}

pub(super) fn open_licence_terms(cx: &mut App) {
    open_bundled("LICENSE.txt", LICENCE_TEXT, cx);
}

pub fn render(m: &Model, cx: &App) -> Div {
    let lang = |en: &'static str, de: &'static str| if german() { de } else { en };
    page(t("About", "Info"), None, cx)
        .child(card(m, cx))
        .child(this_computer(cx))
        .child(group(Some(t("Updates", "Updates")), m.policy.locked("updates.auto") || m.policy.locked("updates.beta"), vec![
            switch_row(Lucide::RefreshCw, t("Check for updates automatically", "Automatisch nach Updates suchen"),
                Some(t("At the start, then once a day. Nothing is ever installed during a recording.", "Beim Start und dann einmal am Tag. Installiert wird nie während einer Aufnahme.").into()),
                switch(m, "updates.auto", m.config.updates.auto, |c, v| c.updates.auto = v, false), cx),
            switch_row(Lucide::FlaskConical, t("Receive beta versions", "Beta-Versionen erhalten"),
                Some(t("Earlier, less tested.", "Früher dran, weniger erprobt.").into()),
                // Switching it on looks at once, so the answer to the click is on the card.
                switch(m, "updates.beta", m.config.updates.beta, |c, v| c.updates.beta = v, true), cx),
        ], cx))
        .child(group(Some(t("Help", "Hilfe")), false, vec![
            row_i(Lucide::BookOpen, t("Guide", "Anleitung"), None,
                link_button("guide", t("Open", "Öffnen"), lang("https://noforgetti.com/help/", "https://noforgetti.com/de/hilfe/")), cx),
            row_i(Lucide::MessageSquare, t("Send feedback", "Feedback senden"), Some(t("Something is stuck, or you like something?", "Etwas klemmt, oder etwas gefällt dir?").into()),
                Button::new("feedback").label(t("Write…", "Schreiben…")).small().on_click(|_, window, cx| super::feedback::show(window, cx)), cx),
            row_i(Lucide::ScrollText, t("Error log", "Fehlerprotokoll"), Some(t("Helps when something doesn't work.", "Hilft, wenn etwas nicht funktioniert.").into()),
                Button::new("open-log").label(t("Open", "Öffnen")).small().on_click(|_, _, cx| {
                    let dir = noforgetti_core::paths::logs_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    cx.open_with_system(&dir);
                }), cx),
            row_i(Lucide::FileCog, t("Settings file", "Einstellungsdatei"), Some(t("For options that don't appear here.", "Für Optionen, die hier nicht auftauchen.").into()),
                Button::new("open-settings-file").label(t("Open", "Öffnen")).small().on_click(|_, _, cx| {
                    let file = noforgetti_core::paths::settings_file();
                    cx.open_with_system(&file);
                }), cx),
        ], cx))
        .child(group(Some(t("About Noforgetti", "Über Noforgetti")), false, vec![
            wide_row(v_flex().gap_0p5()
                .child(Label::new(t("Free for everyone, privately and at work.", "Kostenlos für alle, privat und im Job.")))
                .child(muted(t("Open source under the GNU GPL 3.0. No ads, no account, no data trading.", "Open Source unter der GNU GPL 3.0. Keine Werbung, kein Konto, kein Datenhandel."), cx))),
            row_i(Lucide::Scale, t("Licence terms", "Lizenzbedingungen"), Some(t("The full text of the GNU GPL 3.0.", "Der volle Text der GNU GPL 3.0, auf Englisch.").into()),
                Button::new("licence-terms").label(t("Read", "Lesen")).small().outline().on_click(|_, _, cx| open_licence_terms(cx)), cx),
            row_i(Lucide::Library, t("Licences", "Lizenzen"), Some(t("Speech models and libraries that Noforgetti uses.", "Sprachmodelle und Bibliotheken, die Noforgetti nutzt.").into()),
                Button::new("licences").label(t("List of licences", "Liste der Lizenzen")).small().outline().on_click(|_, _, cx| open_bundled("THIRD-PARTY-NOTICES.txt", NOTICES_TEXT, cx)), cx),
            wide_row(h_flex().gap_2()
                .child(link_button("website", t("Website", "Webseite"), WEBSITE))
                .child(link_button("imprint", t("Legal notice", "Impressum"), lang("https://noforgetti.com/#imprint", "https://noforgetti.com/de/#imprint")))
                .child(link_button("privacy", t("Privacy", "Datenschutz"), lang("https://noforgetti.com/#privacy", "https://noforgetti.com/de/#privacy")))
                .child(link_button("github", "GitHub", GITHUB))),
        ], cx))
}

/// "Dieser Rechner": what the computer brings and what that means, from the tiers measured on 2026-12-19
/// (`noforgetti_core::hardware`). Plain facts and one verdict, so nobody has to know what a thread is to read it.
fn this_computer(cx: &App) -> Div {
    use noforgetti_core::hardware::{self, Fit, LocalSummary};
    let pc = hardware::machine();
    let (low, high) = pc.hour_minutes();
    let cpu = match (pc.cpu.is_empty(), pc.arm64) {
        (true, _) => format!("{} Threads", pc.threads),
        (false, false) => format!("{} · {} Threads", pc.cpu, pc.threads),
        (false, true) => format!("{} · {} Threads · ARM64", pc.cpu, pc.threads),
    };
    let hour = t("An hour of call is transcribed here in about {a} to {b} minutes.", "Eine Stunde Gespräch ist hier nach etwa {a} bis {b} Minuten transkribiert.")
        .replace("{a}", &low.to_string()).replace("{b}", &high.to_string());
    let (verdict, more) = match pc.fit() {
        Fit::Good => (t("Well suited", "Gut geeignet"), hour),
        Fit::Enough => (t("Good enough", "Reicht"), hour),
        Fit::Below => (
            t("Below the recommendation", "Unter der Empfehlung"),
            format!("{} {}", t("Recording works, transcribing takes a while.", "Aufnehmen geht, das Transkribieren dauert."), hour),
        ),
    };
    let summary = match pc.local_summary() {
        LocalSummary::Large => t(
            "Both models fit, Qwen 3.5 9B too. With graphics in the processor or a graphics card an hour of call is summarised in one to two minutes, without them it takes clearly longer.",
            "Beide Modelle passen, auch Qwen 3.5 9B. Mit einer Grafik im Prozessor oder einer Grafikkarte ist eine Stunde Gespräch in ein bis zwei Minuten zusammengefasst, ohne dauert es deutlich länger.",
        ),
        LocalSummary::Small => t(
            "Qwen 3.5 4B fits. The more careful 9B needs 16 GB of memory.",
            "Qwen 3.5 4B passt. Das sorgfältigere 9B braucht 16 GB Arbeitsspeicher.",
        ),
        LocalSummary::None => t(
            "Summaries on the computer need at least 8 GB of memory. Use ChatGPT or an API key for them instead.",
            "Für Zusammenfassungen auf dem Rechner sind mindestens 8 GB Arbeitsspeicher nötig. Nimm dafür ChatGPT oder einen API-Schlüssel.",
        ),
    };
    let ram = if pc.ram_gb == 0 { t("Unknown", "Unbekannt").to_string() } else { format!("{} GB", pc.ram_gb) };
    group(Some(t("This computer", "Dieser Rechner")), false, vec![
        row_i(Lucide::Cpu, t("Processor", "Prozessor"), Some(cpu.into()), div(), cx),
        row_i(Lucide::MemoryStick, t("Memory", "Arbeitsspeicher"), Some(ram.into()), div(), cx),
        row_i(Lucide::Timer, verdict, Some(more.into()), div(), cx),
        row_i(Lucide::Sparkles, t("Summaries on this computer", "Zusammenfassung auf diesem Rechner"), Some(summary.into()), div(), cx),
        wide_row(muted(t(
            "Recommended: 16 GB of memory and a processor with 8 threads or more. At least: 8 GB and 4 threads. While transcribing the speech model uses about 1.5 GB of memory; each model takes 1 to 6 GB on the disk.",
            "Empfohlen: 16 GB Arbeitsspeicher und ein Prozessor mit 8 Threads oder mehr. Mindestens: 8 GB und 4 Threads. Beim Transkribieren belegt das Sprachmodell rund 1,5 GB Arbeitsspeicher, jedes Modell braucht 1 bis 6 GB auf der Festplatte.",
        ), cx)),
    ], cx)
}

/// A ghost button that opens an address in the browser.
fn link_button(id: &'static str, label: &str, url: &'static str) -> Button {
    Button::new(id).label(label.to_string()).small().outline().on_click(move |_, _, cx| cx.open_url(url))
}

fn switch(m: &Model, key: &'static str, on: bool, set: fn(&mut Config, bool), check_when_on: bool) -> super::settings::Calm {
    let locked = m.policy.locked(key);
    super::settings::Calm::new(key).checked(on).disabled(locked).on_click(move |checked: &bool, _, cx| {
        let checked = *checked;
        app::model(cx).update(cx, |m, cx| {
            m.set(cx, |c| set(c, checked));
            if checked && check_when_on {
                m.check_updates(cx);
            }
        });
    })
}

/// "Noforgetti 2.0.0" with what the update state says, and the buttons of that state.
fn card(m: &Model, cx: &App) -> Div {
    let version = Version::current();
    let (status, buttons, extra) = status(m, cx);
    let border = cx.theme().border;
    v_flex()
        .gap_3()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(border)
        .bg(cx.theme().group_box)
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(super::logo(48.))
                .child(v_flex().flex_1().min_w_0().gap_0p5().child(Label::new(format!("Noforgetti {version}")).text_lg().font_semibold()).child(status))
                .child(h_flex().gap_2().flex_none().children(buttons)),
        )
        .children(extra)
}

type Parts = (Div, Vec<AnyElement>, Option<AnyElement>);

/// The status line, the buttons and what goes under the header of the card, for the current state.
fn status(m: &Model, cx: &App) -> Parts {
    let u = &m.updates;
    let accent = Brand::accent(cx);
    let line = |text: String| h_flex().gap_2().items_center().child(Label::new(text));
    let check = |id: &'static str, label: &str, disabled: bool| {
        Button::new(id).label(label.to_string()).small().disabled(disabled).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.check_updates(cx))).into_any_element()
    };
    let muted_line = |text: String| h_flex().child(muted(text, cx));

    // The organisation or the offline switch decide before anything else, unless a download is already here.
    if m.updates_managed() {
        return (muted_line(t("Updates come from your organisation", "Updates kommen von deiner Organisation").into()), vec![], None);
    }
    if m.config.privacy.offline && !matches!(u.state, State::Ready(..)) {
        let off = Button::new("offline-off")
            .label(t("Turn off offline mode", "Offline-Modus ausschalten"))
            .small()
            .disabled(m.policy.locked("privacy.offline"))
            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.privacy.offline = false)))
            .into_any_element();
        return (muted_line(t("Offline mode is on. Noforgetti is not looking for updates.", "Offline-Modus ist an. Noforgetti sucht nicht nach Updates.").into()), vec![off], None);
    }
    match &u.state {
        State::Unchecked => (muted_line(t("Not yet checked for updates", "Noch nicht nach Updates gesucht").into()), vec![check("check", t("Check now", "Jetzt prüfen"), false)], None),
        State::Checking => (muted_line(t("Checking …", "Prüfe …").into()), vec![check("check", t("Check now", "Jetzt prüfen"), true)], None),
        State::UpToDate(at) => {
            let ago = at.elapsed().as_secs() / 60;
            let when = match (ago, german()) {
                (0, true) => "gerade eben".to_string(),
                (0, false) => "just now".to_string(),
                (1..=59, true) => format!("vor {ago} Min."),
                (1..=59, false) => format!("{ago} min ago"),
                (_, true) => format!("vor {} Std.", ago / 60),
                (_, false) => format!("{} h ago", ago / 60),
            };
            let text = format!("✓ {} · {} {when}", t("Up to date", "Aktuell"), t("checked", "geprüft"));
            (line(text).text_color(cx.theme().success), vec![check("check", t("Check now", "Jetzt prüfen"), false)], None)
        }
        State::Available(found) => {
            let notes = Button::new("whats-new")
                .label(t("What's new?", "Was ist neu?"))
                .small()
                .ghost()
                .tooltip(t("Opens the changes", "Öffnet die Änderungen"))
                .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| {
                    m.updates.notes_open = !m.updates.notes_open;
                    cx.notify();
                }))
                .into_any_element();
            let install = Button::new("install-update")
                .label(t("Install", "Installieren"))
                .small()
                .primary()
                .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.download_update(cx)))
                .into_any_element();
            let head = h_flex().gap_2().items_center().child(div().size_2().rounded_full().bg(accent)).child(
                Label::new(t("Version {v} is available", "Version {v} ist da").replace("{v}", &found.version.to_string())),
            );
            let notes_box = u.notes_open.then(|| {
                let text = if found.notes.is_empty() { t("No notes for this version.", "Keine Hinweise zu dieser Version.").to_string() } else { found.notes.clone() };
                div().p_3().rounded_md().bg(cx.theme().muted).child(Label::new(text).text_sm()).into_any_element()
            });
            (head, vec![notes, install], notes_box)
        }
        State::Downloading(found, p) => {
            let amount = p.percent().map_or_else(|| noforgetti_core::i18n::size(p.done), |c| format!("{c} %"));
            let cancel = Button::new("cancel-download")
                .label(t("Cancel", "Abbrechen"))
                .small()
                .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.cancel_download(cx)))
                .into_any_element();
            let bar = Progress::new("update-progress").value(p.percent().map_or(0.0, f32::from)).loading(p.total.is_none()).h_1().into_any_element();
            let _ = found;
            (muted_line(format!("{} {amount}", t("Downloading update …", "Update wird geladen …"))), vec![cancel], Some(bar))
        }
        State::Ready(found, _) => {
            let text = if u.install_when_idle {
                format!("{} {}", t("Update {v} is ready.", "Update {v} ist bereit.").replace("{v}", &found.version.to_string()), t("It will be installed after the recording.", "Es wird nach der Aufnahme installiert."))
            } else {
                t("Update {v} is ready.", "Update {v} ist bereit.").replace("{v}", &found.version.to_string())
            };
            let restart = (!u.install_when_idle).then(|| {
                Button::new("restart-install")
                    .label(t("Restart and install", "Neu starten und installieren"))
                    .small()
                    .primary()
                    .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.restart_and_install(cx)))
                    .into_any_element()
            });
            (line(text), restart.into_iter().collect(), None)
        }
        State::Failed(why) => {
            let retry = Button::new("retry")
                .label(t("Try again", "Erneut versuchen"))
                .small()
                .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| {
                    m.updates.state = State::Unchecked;
                    m.check_updates(cx);
                }))
                .into_any_element();
            (line(why.clone()).text_color(cx.theme().danger), vec![retry], None)
        }
    }
}
