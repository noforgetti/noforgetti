//! The settings, as one JSON file in the data folder. Every field has a default and unknown or missing fields
//! are fine, so a newer or older version can read the file. Settings take effect at once; there is no "Save".
//! What the organisation fixes by policy (see `policy`) overrides the file and cannot be changed in the app.

use crate::{paths, policy};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub license: License,
    pub recording: Recording,
    pub transcription: Transcription,
    pub summary: Summary,
    pub privacy: Privacy,
    pub updates: Updates,
    pub onboarding: Onboarding,
    /// The file could not be read as it was, and something in it is at its default now.
    #[serde(skip)]
    pub damaged: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct General {
    /// The user's name in notes and summaries; empty: "Ich" / "Me".
    pub name: String,
    /// "auto" (system), "de" or "en".
    pub language: String,
    /// "System", "Light" or "Dark".
    pub appearance: String,
    pub autostart: bool,
    pub notifications: bool,
    /// Empty means `paths::default_notes_dir()`.
    pub notes_folder: String,
    /// Last size and place of the main window, in logical pixels; none on the first start.
    pub window: Option<WindowPlace>,
    /// The first time the window is closed, a notification says the app keeps running; only once.
    pub told_about_tray: bool,
    /// The newest version a system message has announced: once for each.
    pub told_about_update: String,
    /// A program and its arguments that runs after every note is written (`{note}`, `{title}`, `{date}` are filled
    /// in); for scripts that file or forward the note. Only in the settings file. Empty: none.
    pub after_note_command: String,
    /// A folder whose new audio files are transcribed by themselves (recordings a phone syncs there); empty: none.
    pub watch_folder: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct WindowPlace {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
    /// Which first-start size rule the window was opened with. A place saved under an older rule is dropped once, so
    /// everyone gets the calmer size of the current rule; what one resizes after that is kept.
    #[serde(default)]
    pub rule: u8,
}

impl WindowPlace {
    /// 2 (2026-12-19): about 62 × 72 % of the work area, at most 1200 × 820; before that 72 × 82 %, at most 1480 × 1000.
    pub const RULE: u8 = 2;
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct License {
    /// The first start; the one-time support hint counts from here.
    pub first_seen: Option<time::Date>,
    /// When the support hint was shown; it never comes again.
    pub reminder_shown: Option<time::Date>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Recording {
    /// "Ask", "Always" or "Manual".
    pub start_mode: String,
    /// Ids of detected apps that are switched off (see `detect::APPS`).
    pub disabled_apps: Vec<String>,
    /// Calls remembered with "don't ask again" on the card.
    pub always_titles: Vec<String>,
    pub never_titles: Vec<String>,
    pub show_pill: bool,
    pub hide_in_screen_share: bool,
    pub hotkey_record: String,
    pub hotkey_discard: String,
    /// Empty means the system default device.
    pub microphone: String,
    pub playback: String,
    /// Days to keep audio after the note is written: 0 never, -1 forever.
    pub keep_audio_days: i32,
    /// Days to keep the words of a call that has a summary; -1 forever.
    pub keep_transcript_days: i32,
    /// Shorter recordings are discarded (test calls).
    pub minimum_seconds: u32,
    /// A recording stops by itself after this long (forgotten calls).
    pub max_hours: f32,
    /// Reads names and "muted" from the window of a Teams call while it is recorded.
    pub read_call_window: bool,
    /// "Pause automation": no automatic recording until then (Unix seconds); `u64::MAX` means until switched on.
    pub automation_paused_until: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Transcription {
    /// Model id, see `models::SPEECH`.
    pub model: String,
    /// "auto" or a language code ("de", "en", ...).
    pub language: String,
    pub separate_speakers: bool,
    pub remember_voices: bool,
    pub vocabulary: Vec<String>,
    /// Keep every "um" and every word said twice, as interviews for research need it. Only some models can do either
    /// (`SpeechModel::takes_verbatim`).
    pub verbatim: bool,
    /// How many voices the others' track holds, when the user said so for this one note; 0 = found out. Never saved.
    #[serde(skip)]
    pub people: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Summary {
    pub auto: bool,
    /// "local", "chatgpt", "api", "ollama" or "" (not set up).
    pub provider: String,
    /// Built-in model id ("qwen3.5-4b", "qwen3.5-9b").
    pub local_model: String,
    /// API provider id ("anthropic", "openai", "gemini", "mistral", "openrouter", ...), the model, and whether
    /// the user allowed sending transcripts in the background after each call.
    pub api_provider: String,
    pub api_model: String,
    pub background_consent: bool,
    /// Address of "Own server (OpenAI-compatible)", e.g. http://localhost:1234/v1 for LM Studio.
    pub custom_endpoint: String,
    /// Model of the ChatGPT plan; empty takes the first one OpenAI lists for it.
    pub chatgpt_model: String,
    pub ollama_url: String,
    pub ollama_model: String,
    /// The template used when none matches the title.
    pub default_template: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Privacy {
    /// No connection at all: no updates, no model downloads, no licence renewal, no feedback, no online summary.
    pub offline: bool,
    /// The line "Does everyone know?" on the card. Off by default: whether and how to ask is the user's call and
    /// differs by country; who wants the reminder switches it on.
    pub consent_reminder: bool,
    /// Empty means the default text in the current language.
    pub consent_notice: String,
    pub crash_reports: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Updates {
    pub auto: bool,
    pub beta: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Onboarding {
    /// The last step finished; 0 = not started. Restarting continues at the same step.
    pub step: u8,
    pub done: bool,
    /// "Should Noforgetti summarise calls too?" was shown once after the first note.
    pub summary_hint_shown: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            name: String::new(),
            language: "auto".into(),
            appearance: "System".into(),
            autostart: true,
            notifications: true,
            notes_folder: String::new(),
            window: None,
            told_about_tray: false,
            told_about_update: String::new(),
            after_note_command: String::new(),
            watch_folder: String::new(),
        }
    }
}

impl Default for Recording {
    fn default() -> Self {
        Self {
            start_mode: "Ask".into(),
            disabled_apps: Vec::new(),
            always_titles: Vec::new(),
            never_titles: Vec::new(),
            show_pill: true,
            hide_in_screen_share: false,
            hotkey_record: "Ctrl+Alt+R".into(),
            // An F key: Ctrl+Alt is AltGr, and AltGr with X types a letter or sign on several keyboards (Polish, Czech, Hungarian).
            // The upper row of a Mac's keyboard dims the screen and plays music.
            hotkey_discard: if cfg!(target_os = "macos") { "Ctrl+Alt+X" } else { "Ctrl+Alt+F10" }.into(),
            microphone: String::new(),
            playback: String::new(),
            read_call_window: true,
            keep_audio_days: 30,
            keep_transcript_days: -1,
            minimum_seconds: 20,
            max_hours: 6.0,
            automation_paused_until: None,
        }
    }
}

impl Default for Transcription {
    fn default() -> Self {
        Self { model: "parakeet".into(), language: "auto".into(), separate_speakers: true, remember_voices: false, vocabulary: Vec::new(), people: 0, verbatim: false }
    }
}

impl Default for Summary {
    fn default() -> Self {
        Self {
            auto: false,
            provider: String::new(),
            local_model: String::new(),
            api_provider: "anthropic".into(),
            api_model: String::new(),
            background_consent: false,
            custom_endpoint: String::new(),
            chatgpt_model: String::new(),
            ollama_url: "http://localhost:11434".into(),
            ollama_model: String::new(),
            default_template: "standard".into(),
        }
    }
}

impl Default for Privacy {
    fn default() -> Self {
        Self { offline: false, consent_reminder: false, consent_notice: String::new(), crash_reports: false }
    }
}

impl Default for Updates {
    fn default() -> Self {
        Self { auto: true, beta: false }
    }
}

/// Whether the settings file says anything about `setting`.
fn names(file: &Path, setting: &str) -> bool {
    let json = paths::read_text(file).ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    json.is_some_and(|json| json.pointer(setting).is_some())
}

impl Config {
    pub fn notes_dir(&self) -> PathBuf {
        if self.general.notes_folder.trim().is_empty() { paths::default_notes_dir() } else { PathBuf::from(&self.general.notes_folder) }
    }

    pub fn consent_notice(&self) -> String {
        if self.privacy.consent_notice.trim().is_empty() { default_consent_notice().into() } else { self.privacy.consent_notice.clone() }
    }

    /// Loads the file, then lays the organisation's rules over it. A file that is there but cannot be read is
    /// kept as `settings.json.broken` and the defaults are used, so a typo in a hand-edited file never stops the
    /// app from starting. Those defaults keep every recording: the user's choice of how long to keep audio is
    /// unknown, and a default of 30 days must not delete what they meant to keep for ever.
    pub fn load() -> Self {
        let mut config = Self::read(&paths::settings_file());
        let policy = policy::Policy::load();
        policy.apply(&mut config);
        // Where nobody has chosen a speech model it is the best one for this computer, also for a file transcribed from the
        // command line before the first start, and with settings of the IT that leave it out.
        if !policy.locked("transcription.model") && !names(&paths::settings_file(), "/transcription/model") {
            let (model, language) = crate::models::recommended_here(&config.general.language);
            config.transcription.model = model.id.into();
            if !policy.locked("transcription.language") && !names(&paths::settings_file(), "/transcription/language") {
                config.transcription.language = language;
            }
        }
        config
    }

    /// When the settings file was written last, and its size: tells a change by hand from the app's own.
    pub fn stamp() -> Option<(std::time::SystemTime, u64)> {
        let meta = std::fs::metadata(paths::settings_file()).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    fn read(file: &Path) -> Self {
        // A virus scanner or a sync client can hold the file for a moment: a failed read is tried again before the
        // file counts as broken, because the defaults would be saved over the user's settings.
        let mut read = paths::read_text(file);
        for _ in 0..10 {
            match &read {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound && e.kind() != std::io::ErrorKind::InvalidData => {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    read = paths::read_text(file);
                }
                _ => break,
            }
        }
        let parsed = match &read {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Config::default(),
            Err(e) => Err(e.to_string()),
            Ok(text) => serde_json::from_str(text).map_err(|e| e.to_string()),
        };
        parsed.unwrap_or_else(|e| {
            log::warn!("settings.json unreadable ({e}), using defaults for what is wrong in it and keeping all audio");
            let _ = std::fs::copy(file, file.with_extension("json.broken"));
            let all: serde_json::Value = read.ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
            let mut config = Self::what_fits(&all);
            if !all.pointer("/recording/keep_audio_days").is_some_and(|days| days.is_i64()) {
                config.recording.keep_audio_days = -1;
            }
            // Whoever has settings has been through the first start.
            config.onboarding.done = true;
            config.damaged = true;
            config
        })
    }

    /// The settings of a file in which one of them has a value that cannot be: every other one as it is there.
    fn what_fits(all: &serde_json::Value) -> Self {
        let mut good = serde_json::json!({});
        for (section, settings) in all.as_object().into_iter().flatten() {
            good[section] = serde_json::json!({});
            for (name, value) in settings.as_object().into_iter().flatten() {
                let before = good[section].clone();
                good[section][name] = value.clone();
                if serde_json::from_value::<Config>(good.clone()).is_err() {
                    good[section] = before;
                }
            }
        }
        serde_json::from_value(good).unwrap_or_default()
    }

    /// Writes atomically (temp file, then rename), so a crash mid-write never leaves half a file. Locked
    /// settings are written as they are; the rules are applied again on every load anyway.
    pub fn save(&self) -> Result<()> {
        let file = paths::settings_file();
        std::fs::create_dir_all(file.parent().unwrap_or(&paths::data_dir()))?;
        let tmp = file.with_extension("json.tmp");
        crate::note::write_through(&tmp, serde_json::to_string_pretty(self)?.as_bytes()).with_context(|| format!("write {}", tmp.display()))?;
        std::fs::rename(&tmp, &file).with_context(|| format!("replace {}", file.display()))?;
        Ok(())
    }
}

pub fn default_consent_notice() -> &'static str {
    crate::i18n::t(
        "Heads-up: I'm recording this call and transcribing it on my computer, for my own notes only. Is that OK with everyone?",
        "Kurzer Hinweis: Ich nehme dieses Gespräch auf und lasse es nur für meine Notizen auf meinem Rechner transkribieren. Ist das für alle in Ordnung?",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_fields_fall_back_to_defaults() {
        let c: Config = serde_json::from_str(r#"{"recording":{"start_mode":"Manual"},"something_new":1}"#).unwrap();
        assert_eq!(c.recording.start_mode, "Manual");
        assert_eq!(c.recording.minimum_seconds, 20);
        assert!(c.general.notifications);
        assert_eq!(c.transcription.model, "parakeet");
    }

    #[test]
    fn a_broken_file_is_kept_and_its_defaults_keep_all_audio() {
        let dir = std::env::temp_dir().join(format!("nf-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        assert_eq!(Config::read(&file).recording.keep_audio_days, 30, "no file yet: the usual defaults");
        std::fs::write(&file, "\u{feff}{\"recording\":{\"keep_audio_days\":-1,\"start_mode\":\"Manual\"}}").unwrap();
        assert_eq!(Config::read(&file).recording.start_mode, "Manual", "a byte order mark is fine");
        std::fs::write(&file, "{\"recording\":{\"keep_audio_days\":").unwrap();
        assert_eq!(Config::read(&file).recording.keep_audio_days, -1, "a broken file deletes nothing");
        assert!(file.with_extension("json.broken").exists());
        // One wrong value costs that value, not the notes folder or the first start all over again.
        std::fs::write(&file, r#"{"general":{"notes_folder":"D:\\Notes"},"recording":{"keep_audio_days":90,"max_hours":"six"},"summary":"on"}"#).unwrap();
        let config = Config::read(&file);
        assert_eq!((config.general.notes_folder.as_str(), config.recording.keep_audio_days, config.recording.max_hours), ("D:\\Notes", 90, 6.0));
        assert!(config.damaged && config.onboarding.done);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_model_counts_as_chosen_only_when_the_file_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let chosen = |text: &str| {
            std::fs::write(&file, text).unwrap();
            names(&file, "/transcription/model")
        };
        assert!(!names(&file, "/transcription/model"), "no settings yet");
        assert!(!chosen(r#"{"general":{"language":"de"},"transcription":{"separate_speakers":false}}"#));
        assert!(!chosen("{ broken"));
        assert!(chosen(r#"{"transcription":{"model":"parakeet"}}"#));
    }

    #[test]
    fn round_trips() {
        let mut c = Config::default();
        c.license.first_seen = Some(time::macros::date!(2026 - 12 - 18));
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
