//! Summarises a note with the chosen model and writes the result into it, between the title and the transcript, like
//! the summary at the top of a protocol. Summarising again replaces that section; the rest of the note stays
//! byte-identical. The section carries the AI label (see `note_text::apply_summary`).
//!
//! The note is only touched at the very end, in one atomic write: a failure, a refusal or "Abbrechen" leaves it as it was.

use super::note_text as nt;
use super::templates::{self, Custom, Template};
use super::{Answer, Ctl, titles};
use crate::config::Config;
use crate::i18n::t;
use crate::{names, speakers};
use anyhow::{Result, bail};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

#[derive(Default)]
pub struct Options<'a> {
    /// A template id; None picks one by the call's title.
    pub template: Option<&'a str>,
    /// The user's word list, so names the recognition got wrong are spelled right in the summary.
    pub vocabulary: &'a [String],
    /// Names of the recognised apps, so a title like "Zoom call" counts as generic and gets a real one.
    pub app_names: &'a [&'a str],
}

/// What a summary run produced.
#[derive(Debug, PartialEq)]
pub struct Summarised {
    pub summary: String,
    /// Who wrote it, as in the note's label: "Claude (claude-opus-5-5)".
    pub source: String,
    /// The new title, when the call only had a generic name.
    pub title: Option<String>,
}

/// Everything decided about a run before the first request.
#[derive(Debug)]
pub(crate) struct Plan {
    pub german: bool,
    /// The language to answer in, by its English name, when it is neither of the two the prompts are written in.
    pub language: Option<&'static str>,
    pub template: Template,
    pub instructions: String,
    pub transcript: String,
}

/// The prompt for a note: template by title, the note's language, word list, and a hint when the note has the user's
/// own points.
pub(crate) fn plan(note: &str, config: &Config, custom: &[Custom], options: &Options) -> Result<Plan> {
    let transcript = nt::extract_transcript(note);
    // A German call gets the German prompts also in an English app: a small model told in English to write German leaves
    // the headings in English.
    let spoken = spoken(&transcript);
    let german = nt::is_german(note) || spoken == Some("German");
    if !nt::has_transcript(&transcript) {
        bail!(t("The note contains no transcript to summarise.", "Die Notiz enthält kein Transkript, das sich zusammenfassen ließe."));
    }
    let all = templates::all(custom, german);
    let template = templates::pick(&all, &config.summary.default_template, &nt::title(note), options.template);
    let mut instructions = with_vocabulary(&templates::instructions(&template, german), options.vocabulary, german);
    if nt::my_notes_start(note).is_some() {
        instructions.push('\n');
        instructions.push_str(if german {
            "Unter „Meine Notizen“ stehen Stichpunkte, die die Person während des Gesprächs selbst notiert hat. Sie zeigen, was ihr wichtig ist: Greif jeden Punkt in der Zusammenfassung auf und ergänze ihn mit Details aus dem Transkript."
        } else {
            "Under \"My notes\" are points the person wrote down during the call. They show what matters to them: take up every point in the summary and add the details from the transcript."
        });
    }
    // A meeting in one room: every voice has a number, and none of them is known to be the user's.
    if !nt::has_own_lines(&transcript) {
        instructions.push('\n');
        instructions.push_str(if german {
            "In diesem Transkript steht nicht, welche Stimme die Person ist, die aufgenommen hat. Rate es nicht und schreib nirgends „Ich“."
        } else {
            "This transcript does not say which voice is the person who recorded it. Do not guess, and do not write \"Me\" anywhere."
        });
    }
    let language = if german { None } else { spoken };
    Ok(Plan { german, language, template, instructions: answer_in(&instructions, language), transcript })
}

/// The language of the call when it is not English. The app speaks German and English, and a note in English may well
/// be of a call in French: its summary is in French. In a German note it stays German, the language of its reader.
fn spoken(transcript: &str) -> Option<&'static str> {
    let start: String = transcript.chars().take(20_000).collect();
    let found = whatlang::detect(&start).filter(|l| l.is_reliable() && l.lang() != whatlang::Lang::Eng)?;
    Some(if found.lang() == whatlang::Lang::Nob { "Norwegian" } else { found.lang().eng_name() })
}

/// The English instructions with another language to answer in.
fn answer_in(instructions: &str, language: Option<&str>) -> String {
    match language {
        Some(language) => format!("{}\nWrite everything in {language}. Translate the section headings into {language} too; no English heading may remain.", instructions.replace("Answer in English", &format!("Answer in {language}"))),
        None => instructions.to_string(),
    }
}

fn with_vocabulary(instructions: &str, vocabulary: &[String], german: bool) -> String {
    let mut terms: Vec<&str> = vocabulary.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect();
    terms.dedup();
    // Thousands of them would leave a small model no room for the call.
    terms.truncate(crate::vocabulary::MAX_TERMS);
    if terms.is_empty() {
        return instructions.to_string();
    }
    let list = terms.join(", ");
    format!(
        "{instructions}\n{}",
        if german {
            format!("So werden Namen und Begriffe richtig geschrieben: {list}. Wenn das Transkript einen davon offensichtlich falsch erkannt hat, schreib ihn so.")
        } else {
            format!("This is how names and terms are spelled: {list}. Where the transcript clearly misheard one of them, write it this way.")
        }
    )
}

fn part_instructions(german: bool, vocabulary: &[String]) -> String {
    with_vocabulary(
        if german {
            "Das ist ein Teil eines längeren Transkripts aus automatischer Spracherkennung. Jede Zeile hat die Form „[Zeit] Sprecher: Text“. Notiere in Stichpunkten: Themen, Entscheidungen (nur klar Vereinbartes), Aufgaben (nur übernommene oder aufgetragene), offene Fragen. Nenne bei Entscheidungen und Aufgaben den Sprecher genau wie in der Zeile. Übernimm Namen, Zahlen und Termine wörtlich. Erfinde nichts. Keine Einleitung. Antworte auf Deutsch."
        } else {
            "This is one part of a longer transcript from automatic speech recognition. Each line reads \"[time] Speaker: text\". Note as bullets: topics, decisions (only what was clearly agreed), action items (only taken on or assigned), open questions. For decisions and action items name the speaker exactly as in the line. Copy names, numbers and dates word for word. Do not invent anything. No introduction. Answer in English."
        },
        vocabulary,
        german,
    )
}

/// One request, or for the models on this computer with their small context: summarise each part, then combine the
/// part summaries, so long calls fit.
fn summarize_in_parts(config: &Config, plan: &Plan, vocabulary: &[String], ctl: &mut Ctl) -> Result<Answer> {
    let name = super::name(config);
    let parts = match super::chunk_length(config) {
        Some(length) => nt::split_transcript(&plan.transcript, length),
        None => vec![plan.transcript.clone()],
    };
    if parts.len() == 1 {
        ctl.status(&t("{} is summarising the call…", "{} fasst das Gespräch zusammen …").replace("{}", &name));
        return ctl.chat(config, &plan.instructions, &plan.transcript, true);
    }
    log::info!("Summarising in {} parts", parts.len());
    let mut summaries = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        ctl.status(&t("Summarising part {} of {}…", "Teil {} von {} wird zusammengefasst …").replacen("{}", &(i + 1).to_string(), 1).replacen("{}", &parts.len().to_string(), 1));
        let answer = ctl.chat(config, &answer_in(&part_instructions(plan.german, vocabulary), plan.language), part, false)?;
        log::info!("Part {} of {}: {} characters", i + 1, parts.len(), answer.text.chars().count());
        summaries.push(format!("{} {}:\n{}", if plan.german { "Teil" } else { "Part" }, i + 1, answer.text.trim()));
    }
    // The user's own points stand before the transcript, so only the first part had them: word for word once more.
    summaries.extend(nt::my_notes(&plan.transcript).map(str::to_string));
    ctl.status(t("Combining the parts…", "Teile werden zusammengeführt …"));
    let instructions = format!(
        "{}\n{}",
        plan.instructions,
        if plan.german {
            "Statt des Transkripts bekommst du Stichpunkte zu seinen Teilen, in zeitlicher Reihenfolge. Fasse Gleiches zusammen. Wurde etwas später geändert, gilt der spätere Stand."
        } else {
            "Instead of the transcript you get notes on its parts, in order of time. Merge what belongs together. Where something changed later, the later version counts."
        }
    );
    ctl.chat(config, &instructions, &summaries.join("\n\n"), true)
}

/// A short title from the summary, or None when the model gives none that fits; never fails the summary.
fn suggest_title(config: &Config, summary: &str, plan: &Plan, app_names: &[&str], ctl: &mut Ctl) -> Result<Option<String>> {
    let system = if plan.german {
        "Du gibst Gesprächen einen kurzen, sachlichen Titel. Antworte nur mit dem Titel: höchstens sechs Wörter, ohne Anführungszeichen, ohne Datum, auf Deutsch."
    } else {
        "You give calls a short, factual title. Reply with the title only: at most six words, no quotes, no date. Answer in English."
    };
    let system = &answer_in(system, plan.language);
    // Without the headings: a small model made a title of them ("Summary, decisions and tasks").
    let excerpt: String = summary.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>().join("\n").chars().take(3000).collect();
    match ctl.chat(config, system, &excerpt, false) {
        Ok(answer) => {
            let title = titles::clean(&answer.text, app_names);
            log::info!("{}", if title.is_none() { "No usable title in the model's answer." } else { "The call got a title from its summary." });
            Ok(title)
        }
        // Cancelling and offline mode are not "no title".
        Err(e) if e.is::<super::Cancelled>() => Err(e),
        Err(e) => {
            log::warn!("No title from the summary: {e:#}");
            Ok(None)
        }
    }
}

/// Names for the numbered speakers ("Teilnehmer 2"), asked from the same model with the start of the transcript,
/// where people say who they are. Only names someone really said in the call are kept; they become suggestions
/// in the note that the user takes or dismisses. Never fails the summary.
fn suggest_names(config: &Config, transcript: &str, labels: &[String], ctl: &mut Ctl) -> Result<BTreeMap<String, String>> {
    let excerpt: String = transcript.chars().take(6000).collect();
    match ctl.chat(config, speakers::names_prompt(), &format!("{}\n\n{excerpt}", labels.join("\n")), false) {
        Ok(answer) => {
            let found = names::parse_suggested_names(&answer.text, labels, transcript);
            log::info!("{} of {} numbered speakers got a suggested name.", found.len(), labels.len());
            Ok(found)
        }
        Err(e) if e.is::<super::Cancelled>() => Err(e),
        Err(e) => {
            log::warn!("No speaker names from the model: {e:#}");
            Ok(BTreeMap::new())
        }
    }
}

/// Summarises the note at `path`, writes the summary into it and returns what was written. Failures are errors with a
/// localised message for the window; cancelling is [`super::Cancelled`], offline mode is [`crate::http::Offline`].
pub fn summarize_note(config: &Config, path: &Path, options: &Options, ctl: &mut Ctl) -> Result<Summarised> {
    let (text, _) = nt::read_note(path)?;
    let text = crate::note::ours(path, &text);
    // Who was invited is spelled right too.
    let mut vocabulary = crate::note::full_names(&crate::note::front_list(&text, "invited"));
    vocabulary.extend_from_slice(options.vocabulary);
    let options = &Options { template: options.template, vocabulary: &vocabulary, app_names: options.app_names };
    let plan = plan(&text, config, &templates::load_custom(), options)?;
    summarize(config, path, &text, plan, options, ctl, &now())
}

fn summarize(config: &Config, path: &Path, text: &str, plan: Plan, options: &Options, ctl: &mut Ctl, now: &str) -> Result<Summarised> {
    let watch = Instant::now();
    log::info!("Summarising {} characters ({}) with {:?} using template {}", plan.transcript.chars().count(), if plan.german { "de" } else { plan.language.unwrap_or("en") }, super::provider(config), plan.template.id);
    let Answer { text: raw, source } = summarize_in_parts(config, &plan, options.vocabulary, ctl)?;
    let summary = nt::clean(&raw, !plan.template.built_in);
    if summary.is_empty() {
        bail!(t("The model returned an empty summary.", "Das Modell hat eine leere Zusammenfassung geliefert."));
    }

    let old_title = nt::title(text);
    let new_title = if titles::is_generic(&old_title, options.app_names) { suggest_title(config, &summary, &plan, options.app_names, ctl)? } else { None };
    let labels = names::unnamed_speakers(text);
    let found_names = if labels.is_empty() { BTreeMap::new() } else { suggest_names(config, &plan.transcript, &labels, ctl)? };

    ctl.check()?;
    ctl.status(t("Writing the summary into the note…", "Zusammenfassung wird in die Notiz geschrieben …"));
    // Into the note as it is now, under the same lock as every other change to a note: a long run can overlap with
    // the recorder appending the next call, the user's live notes or a rename. A note renamed meanwhile is found
    // again by its date and start.
    let path = &crate::note::find_moved(path, text).unwrap_or_else(|| path.to_path_buf());
    let template_name = (plan.template.id != templates::STANDARD).then_some(plan.template.name.as_str());
    crate::note::update(path, |current| {
        // Speakers the user named while the model was writing: it still knew them by their old labels.
        let summary = crate::note::renamed_speakers(text, current).unwrap_or_default().iter().fold(summary.clone(), |s, (from, to)| crate::note::rename_in_summary(&s, from, to));
        let mut updated = nt::apply_summary(current, &summary, &source, now, template_name);
        if let Some(title) = &new_title {
            updated = titles::rename(&updated, &old_title, title);
        }
        for (label, name) in &found_names {
            updated = names::add_suggested_name(&updated, label, name);
        }
        updated
    })?;
    log::info!("Summary by {source} written after {} s", watch.elapsed().as_secs());
    Ok(Summarised { summary, source, title: new_title })
}

fn now() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    now.format(time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{respond, serve};
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    fn note(lines: usize) -> String {
        let mut text = "---\ntitle: \"Teams Meeting\"\nsource: noforgetti\n---\n# Teams Meeting\n\n## Transcript\n\n".to_string();
        for i in 0..lines {
            text.push_str(&format!("**[00:{:02}:{:02}] Me:** Line number {i} with some words to make it longer than a few characters.\n", i / 60, i % 60));
        }
        text
    }

    fn config(url: &str) -> Config {
        let mut c = Config::default();
        c.summary.provider = "ollama".into();
        c.summary.ollama_url = url.into();
        c.summary.ollama_model = "qwen-test".into();
        c
    }

    fn fake_ollama(calls: Arc<Mutex<Vec<(String, String)>>>) -> String {
        serve(move |r| {
            let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
            let (system, user) = (body["messages"][0]["content"].as_str().unwrap().to_string(), body["messages"][1]["content"].as_str().unwrap().to_string());
            let answer = if system.contains("short, factual title") {
                "\"Budget 2027\""
            } else if system.contains("This is one part") {
                "- part point"
            } else if system.contains("only have a number") {
                // Mia was introduced; "Eva" was never said, so that guess must not survive.
                "{\"Participant 1\": \"Mia\", \"Participant 2\": \"Eva\"}"
            } else {
                "### Short summary\nThey talked."
            };
            calls.lock().unwrap().push((system, user));
            let line = serde_json::json!({"message": {"content": answer}, "done": false}).to_string();
            respond("200 OK", "", format!("{line}\n{{\"done\":true}}\n").as_bytes())
        })
    }

    #[test]
    fn the_prompt_has_the_template_the_word_list_and_the_users_own_points() {
        let mut c = Config::default();
        c.summary.default_template = "standard".into();
        let words = vec!["Katio".to_string(), " ".into(), "Noforgetti".into()];
        let options = Options { vocabulary: &words, ..Options::default() };
        let plan = plan(&note(3), &c, &[], &options).unwrap();
        assert!(!plan.german && plan.template.id == "standard");
        assert!(plan.instructions.contains("### Short summary") && plan.instructions.contains("Katio, Noforgetti"));
        assert!(plan.transcript.starts_with("# Teams Meeting") && plan.transcript.contains("Line number 2"));
        assert_eq!(plan.language, None);

        // A meeting in one room: nobody in it is known to be the user.
        assert!(!plan.instructions.contains("which voice is the person"));
        let room = super::plan(&note(3).replace("] Me:", "] Participant 1:"), &c, &[], &Options::default()).unwrap();
        assert!(room.instructions.contains("which voice is the person"));

        // A French call in an app that speaks English: a French summary. In a German note it stays German.
        let french = "Bonjour à tous, nous allons parler de l'offre pour le cabinet et des dates du printemps. Je pense que le prix est encore trop élevé pour eux.";
        let call = note(1).replace("Line number 0", french);
        assert!(call.contains(french));
        let plan = super::plan(&call, &c, &[], &Options::default()).unwrap();
        assert_eq!(plan.language, Some("French"));
        assert!(plan.instructions.contains("Answer in French, in Markdown") && !plan.instructions.contains("Answer in English"));
        let german = call.replace("## Transcript", "## Transkript");
        assert_eq!(super::plan(&german, &c, &[], &Options::default()).unwrap().language, None);
        // A German call in an app that speaks English is asked about in German.
        let call = note(1).replace("Line number 0", "Guten Morgen zusammen, wir reden heute über das Angebot für die Kanzlei und über die Termine im Frühjahr. Ich glaube, der Preis ist ihnen noch zu hoch.");
        let plan = super::plan(&call, &c, &[], &Options::default()).unwrap();
        assert!(plan.german && plan.language.is_none() && plan.instructions.contains("### Kurzfassung"));

        let with_notes = note(2).replace("## Transcript", "## My notes\n\n- Preis\n\n## Transcript");
        assert!(super::plan(&with_notes, &c, &[], &Options::default()).unwrap().instructions.contains("take up every point"));
        // A title picks the template; an explicit id beats it.
        let standup = note(2).replace("Teams Meeting", "Daily Stand-up");
        assert_eq!(super::plan(&standup, &c, &[], &Options::default()).unwrap().template.id, "standup");
        assert_eq!(super::plan(&standup, &c, &[], &Options { template: Some("interview"), ..Options::default() }).unwrap().template.id, "interview");
        // Nothing spoken, nothing to summarise.
        assert!(super::plan("# Empty\n", &c, &[], &Options::default()).unwrap_err().to_string().contains("no transcript"));
    }

    #[test]
    fn a_short_call_is_one_request_and_the_note_gets_summary_label_and_title() {
        let calls = Arc::new(Mutex::new(vec![]));
        let url = fake_ollama(calls.clone());
        let dir = super::super::secrets::test_support::temp_dir("summarise-short");
        let path = dir.join("note.md");
        std::fs::write(&path, note(5)).unwrap();
        let (mut statuses, mut streamed) = (vec![], String::new());
        let cancel = AtomicBool::new(false);
        let mut ctl = Ctl::new(&cancel).on_status(|s| statuses.push(s.to_string())).on_text(|p| streamed.push_str(p));
        let done = summarize_note(&config(&url), &path, &Options::default(), &mut ctl).unwrap();
        drop(ctl);

        assert_eq!(done.source, "Ollama (qwen-test)");
        assert_eq!(done.title.as_deref(), Some("Budget 2027"));
        assert!(statuses[0].contains("qwen-test is summarising the call"), "{statuses:?}");
        assert!(streamed.contains("They talked."));
        // Summary request, then the title request; no part requests for a short call.
        assert_eq!(calls.lock().unwrap().len(), 2);

        let out = std::fs::read_to_string(&path).unwrap();
        assert!(out.contains("title: \"Budget 2027\"\nrecorded-as: \"Teams Meeting\"") && out.contains("\n# Budget 2027\n"), "{out}");
        assert!(out.contains("ai-generated: summary\nai-model: \"Ollama (qwen-test)\"\n---"));
        assert!(out.contains("## Summary\n\n### Short summary\nThey talked.\n\n_AI summary by Ollama (qwen-test) on "));
        assert!(out.find("## Summary").unwrap() < out.find("## Transcript").unwrap());

        // Again: replaced, not doubled; the real title now stays.
        calls.lock().unwrap().clear();
        let cancel = AtomicBool::new(false);
        summarize_note(&config(&url), &path, &Options::default(), &mut Ctl::new(&cancel)).unwrap();
        let again = std::fs::read_to_string(&path).unwrap();
        assert_eq!((again.matches("## Summary").count(), again.matches("ai-generated:").count(), calls.lock().unwrap().len()), (1, 1, 1));
    }

    #[test]
    fn numbered_speakers_get_names_that_were_said_as_suggestions() {
        let calls = Arc::new(Mutex::new(vec![]));
        let url = fake_ollama(calls.clone());
        let dir = super::super::secrets::test_support::temp_dir("summarise-names");
        let path = dir.join("note.md");
        let text = "---\ntitle: \"Budget talk\"\nsource: noforgetti\n---\n# Budget talk\n\n## Transcript\n\n**[00:00:01] Me:** Hello Mia, good to hear you.\n**[00:00:04] Participant 1:** Hi, Mia here.\n**[00:00:07] Participant 2:** And me.\n";
        std::fs::write(&path, text).unwrap();
        let cancel = AtomicBool::new(false);
        summarize_note(&config(&url), &path, &Options::default(), &mut Ctl::new(&cancel)).unwrap();

        let (system, user) = calls.lock().unwrap().iter().find(|(s, _)| s.contains("only have a number")).cloned().unwrap();
        assert!(!system.is_empty() && user.starts_with("Participant 1\nParticipant 2\n\n"), "{user}");
        let out = std::fs::read_to_string(&path).unwrap();
        assert_eq!(names::suggested_names(&out), [("Participant 1".to_string(), "Mia".to_string())]);
        // Taking it renames the speaker and settles the suggestion.
        let taken = crate::note::rename_speaker(&out, "Participant 1", "Mia");
        assert!(taken.contains("**[00:00:04] Mia:**") && names::suggested_names(&taken).is_empty());
    }

    #[test]
    fn a_long_call_is_summarised_in_parts_and_then_combined() {
        let calls = Arc::new(Mutex::new(vec![]));
        let url = fake_ollama(calls.clone());
        let dir = super::super::secrets::test_support::temp_dir("summarise-long");
        let path = dir.join("note.md");
        // Over 100 000 characters: two parts of at most 58 982.
        std::fs::write(&path, note(1000).replace("Teams Meeting", "Budget talk")).unwrap();
        let mut statuses = vec![];
        let cancel = AtomicBool::new(false);
        let mut ctl = Ctl::new(&cancel).on_status(|s| statuses.push(s.to_string()));
        summarize_note(&config(&url), &path, &Options::default(), &mut ctl).unwrap();
        drop(ctl);

        let calls = calls.lock().unwrap();
        let parts = calls.iter().filter(|(s, _)| s.contains("This is one part")).count();
        assert!(parts >= 2, "{parts}");
        let (system, user) = calls.last().unwrap();
        // The i18n tests switch the app language while this runs, so either language counts.
        assert!(system.contains("### Short summary") || system.contains("### Kurzfassung"), "the last request combines with the full instructions");
        assert!(user.starts_with("Part 1:\n- part point") || user.starts_with("Teil 1:\n- part point"), "{user}");
        let said = |en: &str, de: &str| statuses.iter().any(|s| s.contains(en) || s.contains(de));
        assert!(said("part 1 of", "Teil 1 von") && said("Combining", "zusammengeführt"), "{statuses:?}");
        assert_eq!(calls.len(), parts + 1, "no title request: the title was a real one");
    }

    #[test]
    fn cancelling_and_failing_leave_the_note_unchanged() {
        let dir = super::super::secrets::test_support::temp_dir("summarise-fail");
        let path = dir.join("note.md");
        std::fs::write(&path, note(3)).unwrap();
        let before = std::fs::read(&path).unwrap();

        let cancel = AtomicBool::new(true);
        let url = fake_ollama(Arc::new(Mutex::new(vec![])));
        let e = summarize_note(&config(&url), &path, &Options::default(), &mut Ctl::new(&cancel)).unwrap_err();
        assert!(e.is::<super::super::Cancelled>(), "{e:#}");

        // Nothing is set up: the reason is plain, and nothing goes anywhere.
        let none = AtomicBool::new(false);
        let e = summarize_note(&Config::default(), &path, &Options::default(), &mut Ctl::new(&none)).unwrap_err();
        assert!(e.to_string().contains("No AI model"), "{e}");

        // An empty answer is not a summary.
        let empty = serve(|_| respond("200 OK", "", b"{\"message\":{\"content\":\"<think>x</think>\"},\"done\":true}\n"));
        let e = summarize_note(&config(&empty), &path, &Options::default(), &mut Ctl::new(&none)).unwrap_err();
        assert!(e.to_string().contains("empty answer") || e.to_string().contains("nichts geantwortet"), "{e}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn online_providers_are_refused_in_offline_mode_before_anything_is_read_or_sent() {
        let dir = super::super::secrets::test_support::temp_dir("summarise-offline");
        let path = dir.join("note.md");
        std::fs::write(&path, note(3)).unwrap();
        let mut c = Config::default();
        c.summary.provider = "api".into();
        c.privacy.offline = true;
        let never = AtomicBool::new(false);
        let e = summarize_note(&c, &path, &Options::default(), &mut Ctl::new(&never)).unwrap_err();
        assert!(e.is::<crate::http::Offline>(), "{e:#}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), note(3));
    }

    /// Summarises a small German note with the real built-in model, then checks the label and the layout.
    #[test]
    #[ignore = "starts the real built-in model"]
    fn live_the_built_in_model_summarises_a_note() {
        let model = &super::super::local::MODELS[0];
        if !super::super::local::is_installed(model) {
            eprintln!("built-in model not installed here, skipped");
            return;
        }
        let dir = super::super::secrets::test_support::temp_dir("live-summary");
        let path = dir.join("note.md");
        std::fs::write(
            &path,
            "---\ntitle: \"Teams Meeting\"\nsource: noforgetti\n---\n# Teams Meeting\n\n## Transkript\n\n\
             **[00:00:02] Ich:** Hallo Mia, schön dass du Zeit hast. Wir müssen das Angebot für die Firma Falke bis Freitag verschicken.\n\
             **[00:00:09] Teilnehmer 1:** Ja, ich schreibe den Entwurf heute und schicke ihn dir morgen früh zur Durchsicht.\n\
             **[00:00:16] Ich:** Gut. Der Preis bleibt bei zwölftausend Euro, das haben wir mit dem Chef so abgesprochen.\n",
        )
        .unwrap();
        let mut config = Config::default();
        config.summary.provider = "local".into();
        config.summary.local_model = model.id.into();
        let cancel = AtomicBool::new(false);
        let mut streamed = 0;
        let started = Instant::now();
        let mut ctl = Ctl::new(&cancel).on_text(|p| streamed += p.len());
        let done = summarize_note(&config, &path, &Options::default(), &mut ctl).unwrap();
        drop(ctl);
        eprintln!("{} s, title {:?}\n{}", started.elapsed().as_secs(), done.title, done.summary);
        let out = std::fs::read_to_string(&path).unwrap();
        assert!(out.contains("ai-generated: summary") && out.contains("_KI-Zusammenfassung von Qwen 3.5 4B"), "{out}");
        assert!(out.find("## Zusammenfassung").unwrap() < out.find("## Transkript").unwrap() && streamed > 0);
        super::super::local::stop();
    }
}
