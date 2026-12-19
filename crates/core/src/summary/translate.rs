//! Translates a note's summary, or the whole note, into one of the 14 languages offered, with the model chosen for
//! summaries. The result is shown in the window (it is not written into the note), where it carries the same
//! "KI-erstellt" mark as a summary.

use super::note_text as nt;
use super::Ctl;
use crate::config::Config;
use crate::i18n::t;
use anyhow::{Result, anyhow, bail};

/// (code, English name for the prompt, native name for the list).
pub const LANGUAGES: [(&str, &str, &str); 14] = [
    ("en", "English", "English"),
    ("de", "German", "Deutsch"),
    ("fr", "French", "Français"),
    ("es", "Spanish", "Español"),
    ("it", "Italian", "Italiano"),
    ("nl", "Dutch", "Nederlands"),
    ("pl", "Polish", "Polski"),
    ("pt", "Portuguese", "Português"),
    ("tr", "Turkish", "Türkçe"),
    ("uk", "Ukrainian", "Українська"),
    ("cs", "Czech", "Čeština"),
    ("ru", "Russian", "Русский"),
    ("zh", "Chinese (simplified)", "中文"),
    ("ja", "Japanese", "日本語"),
];

/// Parts small enough for the models on this computer to translate in one go; the answer is about as long as the
/// question, so they are smaller than summary parts.
const PART_LENGTH: usize = 6000;

pub(crate) fn system_prompt(language: &str) -> String {
    format!(
        "Translate the Markdown text you receive into {language}. Keep the Markdown exactly: headings, lists, checkboxes, bold and links.\n\
         Do not translate timestamps such as [00:01:02], speaker names before a colon, names of people or companies, or product names.\n\
         Output only the translation, without any note or explanation."
    )
}

/// Translates the note's summary (`whole` false) or everything below its metadata (`whole` true) into the language
/// with this code. The note is read as text; nothing is written.
pub fn translate(config: &Config, note: &str, code: &str, whole: bool, ctl: &mut Ctl) -> Result<String> {
    let Some((_, language, _)) = LANGUAGES.iter().find(|l| l.0 == code) else { bail!(t("Unknown language.", "Unbekannte Sprache.")) };
    let text = if whole {
        nt::without_frontmatter(note)
    } else {
        nt::summary_text(note).ok_or_else(|| {
            anyhow!(t(
                "This note has no summary yet. Summarise it first, or translate the whole note.",
                "Diese Notiz hat noch keine Zusammenfassung. Fasse sie zuerst zusammen oder übersetze die ganze Notiz."
            ))
        })?
    };
    let system = system_prompt(language);
    let parts = nt::split_transcript(&text, PART_LENGTH);
    let mut translated = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        ctl.status(&if parts.len() == 1 {
            t("{} is translating…", "{} übersetzt …").replace("{}", &super::name(config))
        } else {
            t("Translating part {} of {}…", "Übersetze Teil {} von {} …").replacen("{}", &(i + 1).to_string(), 1).replacen("{}", &parts.len().to_string(), 1)
        });
        translated.push(ctl.chat(config, &system, part, parts.len() == 1)?.text.trim().to_string());
    }
    log::info!("Translated {} into {code} in {} part(s).", if whole { "a note" } else { "a summary" }, parts.len());
    Ok(translated.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{respond, serve};
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    fn fake(seen: Arc<Mutex<Vec<(String, String)>>>) -> Config {
        let url = serve(move |r| {
            let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
            let user = body["messages"][1]["content"].as_str().unwrap().to_string();
            seen.lock().unwrap().push((body["messages"][0]["content"].as_str().unwrap().to_string(), user.clone()));
            let line = serde_json::json!({"message": {"content": format!("T:{}", user.chars().take(12).collect::<String>())}, "done": true});
            respond("200 OK", "", format!("{line}\n").as_bytes())
        });
        let mut c = Config::default();
        c.summary.provider = "ollama".into();
        c.summary.ollama_url = url;
        c.summary.ollama_model = "m".into();
        c
    }

    const NOTE: &str = "---\ntitle: \"X\"\n---\n# X\n\n## Summary\n\n### Short summary\nThey agreed.\n\n_AI summary by M on 2026-12-18 14:05. Please review before sharing._\n\n## Transcript\n\n**[00:00:01] Me:** Hello\n";

    #[test]
    fn fourteen_languages_with_unique_codes() {
        assert_eq!(LANGUAGES.len(), 14);
        let mut codes: Vec<_> = LANGUAGES.iter().map(|l| l.0).collect();
        codes.dedup();
        assert_eq!(codes.len(), 14);
    }

    #[test]
    fn the_summary_is_translated_by_default_and_the_whole_note_on_request() {
        let seen = Arc::new(Mutex::new(vec![]));
        let config = fake(seen.clone());
        let cancel = AtomicBool::new(false);
        let out = translate(&config, NOTE, "fr", false, &mut Ctl::new(&cancel)).unwrap();
        assert_eq!(out, "T:### Short su");
        {
            let seen = seen.lock().unwrap();
            assert!(seen[0].0.contains("into French") && seen[0].0.contains("Keep the Markdown exactly"));
            assert_eq!(seen[0].1, "### Short summary\nThey agreed.", "only the summary text goes out, no label, no transcript");
        }

        seen.lock().unwrap().clear();
        translate(&config, NOTE, "ja", true, &mut Ctl::new(&cancel)).unwrap();
        let seen = seen.lock().unwrap();
        assert!(seen[0].0.contains("Japanese"));
        assert!(seen[0].1.starts_with("# X") && seen[0].1.contains("## Transcript") && !seen[0].1.contains("title:"));
    }

    #[test]
    fn long_notes_go_in_parts_and_bad_requests_say_why() {
        let seen = Arc::new(Mutex::new(vec![]));
        let config = fake(seen.clone());
        let cancel = AtomicBool::new(false);
        let long = format!("# X\n\n{}", "A line of the call that goes on.\n".repeat(500));
        let mut statuses = vec![];
        let mut ctl = Ctl::new(&cancel).on_status(|s| statuses.push(s.to_string()));
        let out = translate(&config, &long, "es", true, &mut ctl).unwrap();
        drop(ctl);
        let parts = seen.lock().unwrap().len();
        assert!(parts >= 3 && out.matches("T:").count() == parts, "{parts}");
        assert!(statuses[0].contains("part 1 of"), "{statuses:?}");

        assert!(translate(&config, "# X\n", "fr", false, &mut Ctl::new(&cancel)).unwrap_err().to_string().contains("no summary yet"));
        assert!(translate(&config, NOTE, "xx", false, &mut Ctl::new(&cancel)).unwrap_err().to_string().contains("Unknown language"));
    }
}
