//! The kinds of summary: which sections, and for which calls (words in the title) it is picked. The built-in templates
//! come in the note's language; the user's own live in `templates.json` in the data folder. A call gets the first
//! template one of whose keywords is in its title, otherwise the default template.

use crate::paths;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const STANDARD: &str = "standard";

#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub id: String,
    pub name: String,
    /// The sections as Markdown with `###` headings and a line of guidance under each.
    pub sections: String,
    /// "Für Titel mit: …": words separated by commas, semicolons or line breaks.
    pub keywords: String,
    pub built_in: bool,
}

/// A template of the user's, as stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Custom {
    pub id: String,
    pub name: String,
    pub instructions: String,
    pub keywords: String,
}

fn file() -> PathBuf {
    paths::data_dir().join("templates.json")
}

pub fn load_custom() -> Vec<Custom> {
    let text = match paths::read_text(&file()) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        // In another encoding it cannot be used, and is kept like a broken one (an empty text is no list).
        Err(e) => {
            log::warn!("templates.json cannot be read: {e}");
            String::new()
        }
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        // The next change writes the file anew: what somebody typed into it by hand stays beside it.
        log::warn!("templates.json unreadable: {e}");
        let _ = std::fs::copy(file(), file().with_extension("json.broken"));
        Vec::new()
    })
}

pub fn save_custom(templates: &[Custom]) -> Result<()> {
    std::fs::create_dir_all(paths::data_dir())?;
    // Held by another program right now, it holds templates that are not in this list.
    if let Err(e) = paths::read_text(&file())
        && !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData)
    {
        return Err(e.into());
    }
    let tmp = file().with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(templates)?)?;
    std::fs::rename(&tmp, file())?;
    Ok(())
}

/// A fresh id for a new template of the user's.
pub fn new_id() -> String {
    format!("own-{}", super::secrets::hex(&super::secrets::random_bytes(4)))
}

/// The built-in templates, then the user's own.
pub fn all(custom: &[Custom], german: bool) -> Vec<Template> {
    let mut all = built_in(german);
    all.extend(custom.iter().map(|c| Template { id: c.id.clone(), name: c.name.clone(), sections: c.instructions.clone(), keywords: c.keywords.clone(), built_in: false }));
    all
}

/// The template `id` if it exists; otherwise the one the title asks for, or the default.
pub fn pick(all: &[Template], default_id: &str, title: &str, id: Option<&str>) -> Template {
    if let Some(chosen) = id.and_then(|id| all.iter().find(|t| t.id == id)) {
        return chosen.clone();
    }
    // The user's own templates first: they are more specific than the built-in ones.
    let own_first = all.iter().filter(|t| !t.built_in).chain(all.iter().filter(|t| t.built_in));
    for template in own_first {
        if words(&template.keywords).any(|w| has_word(title, w)) {
            return template.clone();
        }
    }
    all.iter().find(|t| t.id == default_id).unwrap_or(&all[0]).clone()
}

fn words(keywords: &str) -> impl Iterator<Item = &str> {
    keywords.split([',', ';', '\n']).map(str::trim).filter(|w| !w.is_empty())
}

/// Whole words only: "demo" must not pick "Demonstration", nor "retro" "Retrofit". Case does not matter.
fn has_word(text: &str, word: &str) -> bool {
    let (text, word) = (text.to_lowercase(), word.to_lowercase());
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(&word).any(|(at, _)| edge(text[..at].chars().next_back()) && edge(text[at + word.len()..].chars().next()))
}

/// The full instructions for a summary with `template`.
pub fn instructions(template: &Template, german: bool) -> String {
    let intro = if german {
        "Du bekommst das Transkript eines Gesprächs. \"Ich\"{name} ist die Person, die das Gespräch aufgenommen hat. \"Andere\", \"Teilnehmer\", \"Teilnehmer 1\", \"Teilnehmer 2\" und so weiter sind die anderen, jede Nummer eine eigene Stimme; andere Sprechernamen sind die Namen dieser Personen.\n\
         Das Transkript stammt aus einer automatischen Spracherkennung: Einzelne Wörter, Namen und Fachbegriffe können falsch erkannt sein, manche Passagen fehlen. Erschließe die Bedeutung aus dem Zusammenhang, erfinde aber nichts, was nicht gesagt wurde. Wenn etwas unklar bleibt, schreib das. Zahlen, Beträge und Termine übernimmst du genau so, wie sie gesagt wurden. Eine Entscheidung ist nur, worauf man sich klar geeinigt hat; ein Vorschlag ist keine."
    } else {
        "You receive the transcript of a call. \"Me\"{name} is the person who recorded it. \"Others\", \"Participants\", \"Participant 1\", \"Participant 2\" and so on are the others, each number a different voice; other speaker names are those people's names.\n\
         The transcript comes from automatic speech recognition: single words, names and terms may be misheard and some passages may be missing. Infer the meaning from context, but do not invent anything that was not said. If something stays unclear, say so. Copy numbers, amounts and dates exactly as they were said. A decision is only what people clearly agreed on; a proposal is not one."
    };
    // With a name in the settings, the notes carry it instead of "Me".
    let name = match crate::transcript::my_name() {
        Some(name) => format!(" {} \"{name}\"", if german { "oder" } else { "or" }),
        None => String::new(),
    };
    let intro = intro.replace("{name}", &name);
    let form = match (template.built_in, german) {
        (true, true) => "Antworte auf Deutsch in Markdown mit genau diesen Abschnitten. Gibt es zu einem Abschnitt nichts, lass auch seine Überschrift weg; schreib nie „Keine“ oder „Nicht erwähnt“. Ans Ende jedes Stichpunkts kommt in eckigen Klammern die Zeit der Zeile, in der es gesagt wurde, etwa [02:30]:",
        (true, false) => "Answer in English, in Markdown, with exactly these sections. If there is nothing for a section, leave out its heading too; never write \"None\" or \"Not mentioned\". At the end of every bullet the time of the line in which it was said goes in square brackets, such as [02:30]:",
        (false, true) => "Antworte auf Deutsch in Markdown, Abschnitte als Überschriften mit ###. So soll die Zusammenfassung aussehen:",
        (false, false) => "Answer in English, in Markdown, with sections as ### headings. This is what the summary should look like:",
    };
    let end = if german { "Keine Einleitung und kein Schlusssatz." } else { "No introduction and no closing sentence." };
    [intro.as_str(), form, template.sections.trim(), end].join("\n")
}

/// What several templates ask for in the same words. A small model names someone for every task when the form demands
/// a name, and turns proposals into tasks, so both are ruled out here.
fn common(sections: &str, german: bool) -> String {
    let (short, decisions, tasks, open, topics) = if german {
        (
            "Ein bis drei Sätze: worum es ging und was dabei herauskam.",
            "Ein Stichpunkt je Entscheidung, nur wenn jemand zugestimmt hat.",
            "Was jemand selbst übernommen hat („ich mache das“), was ihm aufgetragen wurde und er nicht abgelehnt hat, und was ausdrücklich noch jemand übernehmen muss. Eine Idee („man könnte mal …“) ist keine Aufgabe.\nForm: \"- [ ] Name: Was (bis wann)\". Name ist die Sprecherbezeichnung genau wie im Transkript; bei „ich mache das“ ist es der Sprecher dieser Zeile. Ist unklar, wer es macht, schreib \"- [ ] Offen: Was\". Ohne genannten Termin keine Klammer.",
            "Nur was bis zum Ende des Gesprächs niemand beantworten konnte oder ausdrücklich offen blieb; keine eigenen Fragen.",
            "Was besprochen wurde, nach Themen geordnet: je Thema eine Überschrift mit #### und darunter Stichpunkte, eine Aussage je Stichpunkt als kurzer ganzer Satz. Nimm die Einzelheiten mit, die jemand später nachschlagen will: Zahlen, Namen, Termine, Gründe, Ergebnisse, Ratschläge. Das ganze Gespräch zählt, auch das Ende; Begrüßung und Technik lässt du weg. Bei einem kurzen Gespräch reichen ein, zwei Stichpunkte ohne Überschrift.",
        )
    } else {
        (
            "One to three sentences: what it was about and what came out of it.",
            "One bullet per decision, only where someone agreed.",
            "What someone took on (\"I'll do it\"), what someone was asked to do and did not refuse, and what was said to still need someone. An idea (\"we could …\") is no action item.\nFormat: \"- [ ] Name: What (by when)\". Name is the speaker label exactly as in the transcript; for \"I'll do it\" it is the speaker of that line. If it is unclear who does it, write \"- [ ] Open: What\". No brackets without a stated date.",
            "Only what nobody could answer by the end of the call or what was explicitly left open; no questions of your own.",
            "What was talked about, by topic: a heading with #### for each topic and bullets under it, one statement per bullet as a short full sentence. Keep the details somebody will want to look up later: numbers, names, dates, reasons, results, advice. The whole call counts, the end too; leave out greetings and technical trouble. For a short call one or two bullets without a heading are enough.",
        )
    };
    [("{short}", short), ("{decisions}", decisions), ("{tasks}", tasks), ("{open}", open), ("{topics}", topics)].iter().fold(sections.to_string(), |text, (place, words)| text.replace(place, words))
}

fn built_in(german: bool) -> Vec<Template> {
    // (id, name en, name de, sections en, sections de, keywords)
    let rows: [(&str, &str, &str, &str, &str, &str); 7] = [
        (
            STANDARD,
            "Standard",
            "Standard",
            "### Short summary\n{short}\n### Decisions\n{decisions}\n### Action items\n{tasks}\n### Open questions\n{open}\n### Discussed\n{topics}",
            "### Kurzfassung\n{short}\n### Entscheidungen\n{decisions}\n### Aufgaben\n{tasks}\n### Offene Fragen\n{open}\n### Besprochen\n{topics}",
            "",
        ),
        (
            "standup",
            "Stand-up",
            "Stand-up",
            "### Per person\nFor each person a short list: done, next, blocked.\n### Blockers\nWhat stops someone, and who can help.\n### Action items\n{tasks}",
            "### Pro Person\nFür jede Person kurz: erledigt, als Nächstes, blockiert.\n### Blocker\nWas jemanden aufhält und wer helfen kann.\n### Aufgaben\n{tasks}",
            "standup, stand-up, daily, scrum",
        ),
        (
            "customer",
            "Customer call",
            "Kundengespräch",
            "### Short summary\n{short}\n### What the customer needs\nTheir request, problem or wishes, in their words where possible.\n### Agreed\nOffers, prices, dates and promises from both sides.\n### Action items\n{tasks}\n### Next contact\n### Open questions\n{open}\n### Discussed\n{topics}",
            "### Kurzfassung\n{short}\n### Anliegen des Kunden\nWunsch, Problem oder Bedarf, möglichst in seinen Worten.\n### Vereinbart\nAngebote, Preise, Termine und Zusagen beider Seiten.\n### Aufgaben\n{tasks}\n### Nächster Kontakt\n### Offene Fragen\n{open}\n### Besprochen\n{topics}",
            "kunde, kundin, kundentermin, angebot, vertrieb, customer, client, sales, demo, prospect",
        ),
        (
            "interview",
            "Interview",
            "Bewerbungsgespräch",
            "### Short summary\n{short}\n### Experience and skills\nWhat the candidate said about their background.\n### Questions from the candidate\n### Next steps\nOnly report what was said; do not rate the person.\n### Discussed\n{topics}",
            "### Kurzfassung\n{short}\n### Erfahrung und Kenntnisse\nWas die Person über ihren Werdegang gesagt hat.\n### Fragen der Person\n### Nächste Schritte\nGib nur wieder, was gesagt wurde; bewerte die Person nicht.\n### Besprochen\n{topics}",
            "interview, bewerbung, bewerbungsgespräch, vorstellungsgespräch, kandidat, candidate, hiring",
        ),
        (
            "oneonone",
            "One-on-one",
            "Einzelgespräch",
            "### Feedback\nGiven in both directions.\n### Agreed\n### Action items\n{tasks}\n### For next time\n### Discussed\n{topics}",
            "### Feedback\nIn beide Richtungen.\n### Vereinbart\n### Aufgaben\n{tasks}\n### Für das nächste Gespräch\n### Besprochen\n{topics}",
            "1:1, 1on1, one-on-one, jour fixe, mitarbeitergespräch, feedbackgespräch",
        ),
        (
            "workshop",
            "Workshop",
            "Workshop",
            "### Goal\n### Ideas\nGrouped by topic, with who brought them up.\n### Decisions\n{decisions}\n### Action items\n{tasks}\n### Open questions\n{open}\n### Discussed\n{topics}",
            "### Ziel\n### Ideen\nNach Thema gruppiert, mit wem sie kamen.\n### Entscheidungen\n{decisions}\n### Aufgaben\n{tasks}\n### Offene Fragen\n{open}\n### Besprochen\n{topics}",
            "workshop, brainstorming, retro, retrospektive, planning, kickoff, kick-off",
        ),
        // Never picked by a title: it is for "Summarise again" when a mail to the others is due.
        (
            "followup",
            "Follow-up email",
            "Nachfass-Mail",
            "### Subject\nOne short line.\n### Email\nA short, friendly email from \"Me\" to the others, ready to send: thanks for the call, what was agreed, who does what by when, the next step. Leave out names, dates and promises that were not mentioned.",
            "### Betreff\nEine kurze Zeile.\n### E-Mail\nEine kurze, freundliche E-Mail von \"Ich\" an die anderen, fertig zum Verschicken: Dank für das Gespräch, was vereinbart wurde, wer was bis wann macht, der nächste Schritt. Lass Namen, Termine und Zusagen weg, die nicht genannt wurden.",
            "",
        ),
    ];
    rows.iter()
        .map(|&(id, en, de, sections_en, sections_de, keywords)| Template {
            id: id.into(),
            name: if german { de } else { en }.into(),
            sections: common(if german { sections_de } else { sections_en }, german),
            keywords: keywords.into(),
            built_in: true,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mine(id: &str, keywords: &str) -> Custom {
        Custom { id: id.into(), name: id.into(), instructions: "### Notes\nShort.".into(), keywords: keywords.into() }
    }

    #[test]
    fn a_title_picks_a_template_by_whole_words() {
        let all = all(&[], false);
        let pick = |title: &str| super::pick(&all, STANDARD, title, None).id;
        assert_eq!(pick("Daily Stand-up Team Blau"), "standup");
        assert_eq!(pick("Kundentermin Müller"), "customer");
        assert_eq!(pick("Retro Q4"), "workshop");
        assert_eq!(pick("Retrofit der Halle"), STANDARD, "'retro' is not a word of 'Retrofit'");
        assert_eq!(pick("Demonstration"), STANDARD);
        assert_eq!(pick("Jour fixe Mia"), "oneonone");
        assert_eq!(pick("Jour fixe Vertrieb"), "customer", "the first template in the list wins");
        assert_eq!(pick(""), STANDARD);
    }

    #[test]
    fn own_templates_win_over_built_in_ones_and_an_explicit_id_wins_over_all() {
        let all = all(&[mine("own-1", "Vertrieb; Angebot")], true);
        assert_eq!(pick(&all, STANDARD, "Angebot für Müller", None).id, "own-1");
        assert_eq!(pick(&all, STANDARD, "Angebot für Müller", Some("interview")).id, "interview");
        assert_eq!(pick(&all, STANDARD, "x", Some("gone")).id, STANDARD);
        assert_eq!(pick(&all, "own-1", "nothing matches", None).id, "own-1", "the configured default applies without a match");
        assert_eq!(pick(&all, "deleted", "nothing matches", None).id, STANDARD);
    }

    #[test]
    fn instructions_say_what_to_write_in_the_notes_language() {
        let all_en = all(&[mine("own-1", "x")], false);
        let standard = instructions(&all_en[0], false);
        assert!(standard.contains("exactly these sections") && standard.contains("### Short summary") && standard.contains("do not invent"));
        assert!(all_en.iter().chain(&all(&[], true)).all(|t| !t.sections.contains('{')), "every shared part is filled in");
        let own = instructions(all_en.last().unwrap(), true);
        assert!(own.contains("So soll die Zusammenfassung aussehen") && own.contains("### Notes"));
        assert_eq!(all(&[], true)[0].name, "Standard");
        assert_eq!(all(&[], true)[3].name, "Bewerbungsgespräch");
    }

    #[test]
    fn custom_templates_survive_a_round_trip_on_disk() {
        let dir = super::super::secrets::test_support::temp_dir("templates");
        let path = dir.join("templates.json");
        let list = vec![mine("own-a", "a, b")];
        std::fs::write(&path, serde_json::to_string(&list).unwrap()).unwrap();
        let back: Vec<Custom> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, list);
        assert!(new_id().starts_with("own-") && new_id() != new_id());
    }
}
