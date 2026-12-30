//! The window-level details of the main window that belong to no single page: the keyboard,
//! the one speech-model download the sidebar card shows, the keyboard selection in the history, the search
//! in the settings and the capture of a new global shortcut ("Ändern").
//!
//! The pages and the sidebar only read this state; the methods here are the one place that changes it.

use crate::app::{self, JobState, Model, Section};
use crate::hotkeys::{self, Which};
use crate::ui::onboarding::Download;
use gpui_kit::*;
use noforgetti_core::i18n::t;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

actions!(
    noforgetti_window,
    [
        FocusSearch,
        OpenPalette,
        GoHistory,
        GoAsk,
        GoAuto,
        OpenSettings,
        GoBack,
        ToggleRecord,
        TranscribeFile,
        ListUp,
        ListDown,
        ListFirst,
        ListLast,
        OpenSelected,
        RenameSelected,
        DeleteSelected,
    ]
);

/// Key context of the whole window, of the history list, and of the search field above it.
pub const WINDOW: &str = "Noforgetti";
pub const LIST: &str = "HistoryList";
pub const SEARCH: &str = "HistorySearch";

/// Binds the window shortcuts. Ctrl on Windows, Cmd on the Mac. Global shortcuts (start and
/// stop, discard) are separate (`hotkeys.rs`) and unaffected.
pub fn init(cx: &mut App) {
    let w = Some(WINDOW);
    let l = Some(LIST);
    // `KeyBinding::new` wants literals; once at start, a few leaked strings are the price of "Ctrl or Cmd".
    let m = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    let with_mod = |k: &str| -> &'static str { Box::leak(format!("{m}-{k}").into_boxed_str()) };
    let (f, k, k1, k2, k3, comma, r, o) =
        (with_mod("f"), with_mod("k"), with_mod("1"), with_mod("2"), with_mod("3"), with_mod(","), with_mod("r"), with_mod("o"));
    cx.bind_keys([
        KeyBinding::new(f, FocusSearch, w),
        KeyBinding::new(k, OpenPalette, w),
        KeyBinding::new(k1, GoHistory, w),
        KeyBinding::new(k2, GoAsk, w),
        KeyBinding::new(k3, GoAuto, w),
        KeyBinding::new(comma, OpenSettings, w),
        KeyBinding::new("escape", GoBack, w),
        KeyBinding::new(r, ToggleRecord, w),
        KeyBinding::new(o, TranscribeFile, w),
        KeyBinding::new("up", ListUp, l),
        KeyBinding::new("down", ListDown, l),
        KeyBinding::new("home", ListFirst, l),
        KeyBinding::new("end", ListLast, l),
        KeyBinding::new("enter", OpenSelected, l),
        KeyBinding::new("f2", RenameSelected, l),
        KeyBinding::new("delete", DeleteSelected, l),
        KeyBinding::new("up", ListUp, Some(SEARCH)),
        KeyBinding::new("down", ListDown, Some(SEARCH)),
        KeyBinding::new("enter", OpenSelected, Some(SEARCH)),
    ]);
    // As in the Finder.
    #[cfg(target_os = "macos")]
    cx.bind_keys([KeyBinding::new("cmd-backspace", DeleteSelected, l), KeyBinding::new("backspace", DeleteSelected, l)]);
    // While "Ändern" waits for a combination, every key press belongs to it, also those that are shortcuts
    // of the window (Ctrl+R) or end it (Esc).
    cx.intercept_keystrokes(|ev, _, cx| capture_key(&ev.keystroke, cx)).detach();
}

/// What the window remembers besides the settings: where the keyboard is, what the settings search found.
#[derive(Default)]
pub struct Shell {
    /// The history row the arrow keys are on.
    pub selected: Option<PathBuf>,
    /// The collapsed sidebar opened up for the search field, until the search ends.
    pub search_open: bool,
    /// The settings page one looked at last; "Einstellungen" opens there again.
    pub last_section: Option<Section>,
    /// What is typed in the settings search; a row or group with this title is shown in colour for a moment.
    pub settings_query: String,
    pub jump: Option<String>,
    /// The element to scroll into view (a settings row the search found, the selected history row) registers its
    /// anchor while it is drawn; the window scrolls to it once. `scroll` belongs to the content area.
    pub reveal: Cell<u8>,
    pub anchor: RefCell<Option<ScrollAnchor>>,
    pub scroll: ScrollHandle,
    pub list_focus: Option<FocusHandle>,
    /// The list takes the keyboard when it is drawn next (it may not be on the page yet, e.g. after Strg 1 from "Fragen").
    pub focus_list: Cell<bool>,
    /// F2 in the list opens the note with its title ready to type.
    pub rename_on_open: bool,
    /// A shortcut waits for its new combination (and the last refusal, to show beside the row).
    pub capture: Option<Which>,
    pub capture_error: Option<(Which, String)>,
    /// The system's own list keeps the app from starting at login; looked up when the page opens.
    pub autostart_off_elsewhere: bool,
    /// The watched folder is not there right now.
    pub watch_missing: bool,
    /// The settings could not be written, and the window has said so.
    pub save_failed: bool,
}

// ---- One speech-model download ------------------------------------------------------------------------------------

/// Where a running speech-model download comes from. The first start, the settings and the pipeline (a job that
/// needs a model) each fetch on their own; this is the one view the sidebar card and the cancel button use.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Settings,
    Start,
    Job(noforgetti_core::pipeline::JobId),
    /// The built-in model for summaries; it waits for the speech model.
    Summary,
}

pub struct SpeechDownload {
    /// "42 % · 12,3 MB/s"
    pub text: String,
    pub percent: Option<u8>,
    source: Source,
}

impl SpeechDownload {
    pub fn title(&self) -> &'static str {
        if self.source == Source::Summary { t("Loading the AI", "KI lädt") } else { t("Loading speech model", "Sprachmodell lädt") }
    }

    /// The settings page that shows more about it.
    pub fn section(&self) -> crate::app::Section {
        if self.source == Source::Summary { crate::app::Section::Summary } else { crate::app::Section::Transcription }
    }
}

impl Model {
    /// The model download that runs now, whoever started it.
    pub fn speech_download(&self) -> Option<SpeechDownload> {
        if let Some(j) = &self.settings.speech {
            return Some(SpeechDownload { text: j.progress.text(), percent: j.progress.percent(), source: Source::Settings });
        }
        if let Download::Running { percent, text } = &self.start.download {
            let text = if text.is_empty() { format!("{percent} %") } else { text.clone() };
            return Some(SpeechDownload { text, percent: Some(*percent), source: Source::Start });
        }
        let job = self.jobs.iter().find_map(|j| match &j.state {
            JobState::Model(text) => {
                let percent = text.split_once(" %").and_then(|(n, _)| n.trim().parse::<u8>().ok());
                Some(SpeechDownload { text: text.clone(), percent, source: Source::Job(j.id) })
            }
            _ => None,
        });
        job.or_else(|| self.settings.llm.as_ref().map(|j| SpeechDownload { text: j.progress.text(), percent: j.progress.percent(), source: Source::Summary }))
    }

    /// The X on the sidebar card: the download stops and the model that was active stays.
    pub fn cancel_speech_download(&mut self, cx: &mut Context<Self>) {
        match self.speech_download().map(|d| d.source) {
            Some(Source::Settings) => self.cancel_speech(cx),
            Some(Source::Start) => {
                self.start.cancel.store(true, Ordering::Relaxed);
                self.say(crate::app::Tone::Info, t("Download cancelled. The model is loaded with your next conversation.", "Download abgebrochen. Das Modell wird beim nächsten Gespräch geladen."));
            }
            Some(Source::Job(id)) => self.cancel_job(id, cx),
            Some(Source::Summary) => {
                self.cancel_llm(cx);
                self.say(crate::app::Tone::Info, t("Download cancelled. You can set up summaries under Settings → Summary.", "Download abgebrochen. Zusammenfassungen kannst du unter Einstellungen → Zusammenfassung einrichten."));
            }
            None => {}
        }
        cx.notify();
    }

    // ---- History: the keyboard ------------------------------------------------------------------------------------

    /// The notes the history shows now, in the order shown.
    pub fn visible_notes(&self) -> Vec<PathBuf> {
        match &self.hits {
            None => self.listed().into_iter().map(|e| e.path.clone()).collect(),
            Some(hits) => hits.iter().map(|h| h.entry.path.clone()).collect(),
        }
    }

    /// Moves the keyboard selection: `Some(delta)` steps, `None` with `to_end` jumps to the first or last row.
    pub fn select_step(&mut self, step: Step, cx: &mut Context<Self>) {
        let notes = self.visible_notes();
        if notes.is_empty() {
            return;
        }
        let at = self.shell.selected.as_ref().and_then(|p| notes.iter().position(|n| n == p));
        let to = match (step, at) {
            (Step::First, _) | (Step::Down, None) => 0,
            (Step::Last, _) | (Step::Up, None) => notes.len() - 1,
            (Step::Down, Some(i)) => (i + 1).min(notes.len() - 1),
            (Step::Up, Some(i)) => i.saturating_sub(1),
        };
        self.shell.selected = Some(notes[to].clone());
        self.rows = self.rows.max(to + crate::app::ROWS / 2);
        self.shell.reveal.set(3);
        cx.notify();
    }

    /// The row the keyboard is on, if it is still in the list.
    pub fn selected_note(&self) -> Option<PathBuf> {
        let p = self.shell.selected.as_ref()?;
        self.visible_notes().into_iter().find(|n| n == p)
    }

    /// Opens the note with its title ready to type.
    pub fn rename_note(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.shell.rename_on_open = true;
        self.open_note(path, crate::app::Route::History, cx);
    }

    // ---- Settings: search and jump ------------------------------------------------------------------------------

    /// The search field of the settings sidebar changed.
    pub fn set_settings_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.shell.settings_query = query;
        cx.notify();
    }

    /// A hit in the settings search was chosen: the page opens and the row is shown and coloured for a moment. The
    /// search stays, so the next hit is one click away; Esc ends it.
    pub fn jump_to_setting(&mut self, section: Section, title: &str, cx: &mut Context<Self>) {
        self.jump_to(Target::Page(section), title, cx);
    }

    /// Like `jump_to_setting`, also for the rows that live on the "Automatik" page.
    pub fn jump_to(&mut self, target: Target, title: &str, cx: &mut Context<Self>) {
        match target {
            Target::Page(section) => self.open_settings(section, cx),
            Target::Auto => self.go(crate::app::Route::Auto, cx),
        }
        self.shell.jump = Some(title.to_string());
        self.shell.reveal.set(3);
        let mine = title.to_string();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(2500)).await;
            let _ = this.update(cx, |m, cx| {
                if m.shell.jump.as_deref() == Some(mine.as_str()) {
                    m.shell.jump = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    // ---- Shortcuts: "Ändern" --------------------------------------------------------------------------------------

    pub fn begin_capture(&mut self, which: Which, cx: &mut Context<Self>) {
        self.shell.capture = Some(which);
        self.shell.capture_error = None;
        cx.notify();
    }

    pub fn end_capture(&mut self, cx: &mut Context<Self>) {
        self.shell.capture = None;
        cx.notify();
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Step {
    Up,
    Down,
    First,
    Last,
}

/// Where a row the settings search finds lives: a settings page, or the "Automatik" page of the main window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Page(Section),
    Auto,
}

impl Target {
    pub fn title(self) -> &'static str {
        match self {
            Target::Page(s) => s.title(),
            Target::Auto => t("Auto-record", "Automatik"),
        }
    }

    pub fn icon(self) -> gpui_kit::component::Icon {
        match self {
            Target::Page(s) => s.icon(),
            Target::Auto => gpui_kit::component::Icon::new(gpui_kit::assets::IconName::Zap),
        }
    }
}

use Target::{Auto, Page};

/// Row or group titles the settings search can find: where they live, the English and German title, and words
/// people look for that the title does not contain. Groups are listed too: a group has no row of its own for the
/// choices that sit in it.
const INDEX: &[(Target, &str, &str, &str)] = &[
    (Auto, "When a call starts", "Wenn ein Gespräch beginnt", "ask always only by hand automatic fragen immer aufnehmen von hand automatisch automatik meeting"),
    (Auto, "Detected apps", "Erkannte Apps", "teams zoom meet webex goto 3cx whatsapp slack telefonie meeting-apps automatik"),
    (Auto, "Remembered conversations", "Gemerkte Gespräche", "never always forget nie immer vergessen termine meetings"),
    (Page(Section::Recording), "While recording", "Während der Aufnahme", ""),
    (Page(Section::Recording), "Show the small display", "Kleine Anzeige zeigen", "overlay pill pille anzeige leiste"),
    (Page(Section::Recording), "Hide in screen shares", "In Bildschirmfreigaben verbergen", "screen sharing capture bildschirm teilen"),
    (Page(Section::Recording), "Take names from the call", "Namen aus dem Gespräch übernehmen", "teams zoom meet speakers sprecher mute stumm teilnehmer"),
    (Page(Section::Recording), "Start and stop recording", "Aufnahme starten und beenden", "shortcut hotkey keys kürzel tastenkombination ändern"),
    (Page(Section::Recording), "Discard recording", "Aufnahme verwerfen", "shortcut hotkey keys kürzel tastenkombination ändern delete löschen"),
    (Page(Section::Recording), "Devices", "Geräte", "audio"),
    (Page(Section::Recording), "Microphone", "Mikrofon", "input eingabe"),
    (Page(Section::Recording), "Speakers or headset", "Lautsprecher oder Headset", "output ausgabe kopfhörer headphones"),
    (Page(Section::Recording), "Check sound", "Ton prüfen", "test levels pegel"),
    (Page(Section::Recording), "Keep audio", "Audio aufbewahren", "days delete storage tage löschen speicher"),
    (Page(Section::Recording), "Keep transcripts", "Transkripte aufbewahren", "days delete words privacy retention tage löschen frist wortlaut datenschutz"),
    (Page(Section::Recording), "Discard short recordings", "Kurze Aufnahmen verwerfen", "test calls testanrufe seconds sekunden"),
    (Page(Section::Transcription), "Language of your calls", "Sprache der Gespräche", "automatic automatisch meetings"),
    (Page(Section::Transcription), "Speech model", "Sprachmodell", "parakeet whisper cohere download modell laden"),
    (Page(Section::Transcription), "Every word as spoken", "Jedes Wort wie gesprochen", "verbatim um interview wörtlich ähm füllwörter"),
    (Page(Section::Transcription), "Tell speakers apart", "Sprecher unterscheiden", "diarization"),
    (Page(Section::Transcription), "Recognise voices", "Stimmen wiedererkennen", "voiceprint stimmabdruck"),
    (Page(Section::Transcription), "Stored voices", "Gespeicherte Stimmen", "forget vergessen"),
    (Page(Section::Transcription), "Word list", "Wortliste", "vocabulary names wörterbuch"),
    (Page(Section::Transcription), "Names and technical terms", "Namen und Fachbegriffe", "vocabulary wörterbuch"),
    (Page(Section::Transcription), "Downloaded models", "Geladene Modelle", "storage delete speicher löschen"),
    (Page(Section::Summary), "Summarise every call", "Jedes Gespräch zusammenfassen", "automatic automatisch meeting"),
    (Page(Section::Summary), "Who writes the summary", "Wer zusammenfasst", "chatgpt openai claude gemini mistral ollama api key schlüssel built-in eingebaut"),
    (Page(Section::Summary), "Default template", "Standardvorlage", "prompt"),
    (Page(Section::Summary), "Templates", "Vorlagen", "prompt standard"),
    (Page(Section::General), "Notes folder", "Notizen-Ordner", "path pfad speicherort"),
    (Page(Section::General), "Watched folder", "Beobachteter Ordner", "watch import phone handy diktiergerät recorder automatisch"),
    (Page(Section::General), "Your name", "Dein Name", "me ich vorname"),
    (Page(Section::General), "Calendar", "Kalender", "google outlook icloud ics ical termine appointments verbinden link"),
    (Page(Section::General), "Language of the app", "Sprache der App", "english deutsch"),
    (Page(Section::General), "Appearance", "Darstellung", "dark light theme dunkel hell"),
    (Page(Section::General), "Start at login", "Beim Anmelden starten", "autostart startup"),
    (Page(Section::General), "Notifications", "Benachrichtigungen", "meldungen"),
    (Page(Section::Assistants), "Connect an assistant (MCP)", "Assistenten verbinden (MCP)", "ki ai claude chatgpt agent mcp"),
    (Page(Section::About), "Settings file", "Einstellungsdatei", "json"),
    (Page(Section::Privacy), "Read your calendar", "Deinen Kalender lesen", "internet google outlook icloud"),
    (Page(Section::Privacy), "Whole log", "Ganzes Protokoll", "connections verbindungen protokoll log"),
    (Page(Section::Privacy), "Offline mode", "Offline-Modus", "internet network netzwerk"),
    (Page(Section::Privacy), "Download speech models", "Sprachmodelle laden", "internet"),
    (Page(Section::Privacy), "Check for updates", "Nach Updates suchen", "internet"),
    (Page(Section::Privacy), "Summary through an online service", "Zusammenfassung über einen Online-Dienst", "cloud internet"),
    (Page(Section::Privacy), "Send crash reports", "Absturzberichte senden", "sentry error fehler"),
    (Page(Section::Privacy), "Remind me when a recording starts", "Beim Start einer Aufnahme erinnern", "consent einverständnis"),
    (Page(Section::Privacy), "Notice for the chat", "Hinweis für den Chat", "consent einverständnis meeting"),
    (Page(Section::About), "Check for updates automatically", "Automatisch nach Updates suchen", "version"),
    (Page(Section::About), "Receive beta versions", "Beta-Versionen erhalten", "preview vorabversion"),
    (Page(Section::About), "Send feedback", "Feedback senden", "bug problem idea idee"),
    (Page(Section::About), "Error log", "Fehlerprotokoll", "log logfile protokoll"),
    (Page(Section::About), "Licences", "Lizenzen", "open source libraries bibliotheken"),
];

pub struct Found {
    pub target: Target,
    pub title: &'static str,
}

/// What the settings search finds for `query`: every word has to appear in the title (this language) or in the
/// extra words. Pages themselves are found by their name, "Automatik" too.
pub fn find_settings(query: &str) -> Vec<Found> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return Vec::new();
    }
    // The rows that a Mac does not have (`ui::settings`).
    let elsewhere = ["Hide in screen shares", "Speakers or headset"];
    let rows = INDEX.iter().filter(|(_, en, ..)| !(cfg!(target_os = "macos") && elsewhere.contains(en))).map(|(s, en, de, kw)| (*s, t(en, de), *kw));
    let pages = Section::ALL.iter().map(|s| (Page(*s), s.title(), "")).chain([(Auto, Auto.title(), "")]);
    rows.chain(pages)
        .filter(|(_, title, kw)| {
            let hay = format!("{} {}", title.to_lowercase(), kw.to_lowercase());
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .map(|(target, title, _)| Found { target, title })
        .collect()
}

/// For the settings pages: is this the row the search jumped to?
pub fn is_jump_target(title: &str, cx: &App) -> bool {
    app::model(cx).read(cx).shell.jump.as_deref() == Some(title)
}

/// The page registers the element to scroll to; the window scrolls once after drawing.
pub fn anchor_for(cx: &App) -> ScrollAnchor {
    let m = app::model(cx).read(cx);
    let anchor = ScrollAnchor::for_handle(m.shell.scroll.clone());
    *m.shell.anchor.borrow_mut() = Some(anchor.clone());
    anchor
}

// ---- Capturing a shortcut --------------------------------------------------------------------------------------------

/// A key press while a shortcut waits for its combination. Esc ends the wait; a combination without a modifier or
/// one that is taken says why and keeps waiting.
fn capture_key(ks: &Keystroke, cx: &mut App) {
    let Some(which) = app::model(cx).read(cx).shell.capture else { return };
    // Only the main window's keys count (the card and the pill never have the keyboard).
    if !crate::main_window(cx).is_some_and(|h| cx.active_window() == Some(h)) {
        return;
    }
    cx.stop_propagation();
    let model = app::model(cx);
    if matches!(ks.key.as_str(), "control" | "alt" | "shift" | "platform" | "function") {
        return;
    }
    if ks.key == "escape" && !ks.modifiers.modified() {
        return model.update(cx, |m, cx| m.end_capture(cx));
    }
    let say = |text: String, cx: &mut App| model.update(cx, |m, cx| {
        m.shell.capture_error = Some((which, text));
        cx.notify();
    });
    let Some(combo) = hotkeys::combo_from(ks) else {
        return say(t("This key cannot be used.", "Diese Taste geht nicht.").into(), cx);
    };
    let other = {
        let c = &model.read(cx).config.recording;
        match which {
            Which::Record => c.hotkey_discard.clone(),
            Which::Discard => c.hotkey_record.clone(),
        }
    };
    match hotkeys::change(which, &combo, &other, cx) {
        Ok(()) => model.update(cx, |m, cx| {
            m.shell.capture = None;
            m.shell.capture_error = None;
            m.set(cx, |c| match which {
                Which::Record => c.recording.hotkey_record = combo,
                Which::Discard => c.recording.hotkey_discard = combo,
            });
        }),
        Err(e) => say(e, cx),
    }
}

/// A shortcut of this app was pressed: whether the settings page took it for the combination it waits for. The same one again
/// ends the wait, the other one is taken.
pub fn captured(pressed: Which, cx: &mut App) -> bool {
    let model = app::model(cx);
    let Some(which) = model.read(cx).shell.capture else { return false };
    if !crate::main_window(cx).is_some_and(|h| cx.active_window() == Some(h)) {
        return false;
    }
    model.update(cx, |m, cx| {
        if pressed == which {
            m.end_capture(cx);
        } else {
            m.shell.capture_error = Some((which, hotkeys::taken_by_other().into()));
            cx.notify();
        }
    });
    true
}

/// A short readout for the screen reader line of the whole window: what is going on with the recording.
pub fn announcement(cx: &App) -> String {
    use crate::recording::{After, read};
    read(cx, |c| match (&c.active, &c.after) {
        (Some(a), _) if a.paused => t("Recording paused", "Aufnahme pausiert").to_string(),
        (Some(a), _) if a.asking => t("Recording started. Keep it or discard it?", "Aufnahme gestartet. Behalten oder verwerfen?").to_string(),
        (Some(_), _) => t("Recording started", "Aufnahme gestartet").to_string(),
        (None, After::Writing { .. }) => t("Recording ended, writing the note", "Aufnahme beendet, Notiz wird geschrieben").to_string(),
        (None, After::Done { .. }) => t("Note ready", "Notiz fertig").to_string(),
        (None, After::Discarded) => t("Recording discarded", "Aufnahme verworfen").to_string(),
        (None, After::TooShort) => t("Too short for a note, nothing was kept", "Zu kurz für eine Notiz, nichts gespeichert").to_string(),
        _ => String::new(),
    })
}

/// "Transcription failed", spoken at once.
pub fn alert_text(cx: &App) -> String {
    use crate::recording::{After, read};
    read(cx, |c| match &c.after {
        After::Failed { .. } => t("Transcription failed", "Transkription fehlgeschlagen").to_string(),
        _ => String::new(),
    })
}

/// Progress of the model download is said at 25, 50 and 75 percent, not at every percent.
pub fn download_announcement(cx: &App) -> String {
    let Some(d) = app::model(cx).read(cx).speech_download() else { return String::new() };
    let base = d.title();
    match d.percent.map(|p| (p / 25 * 25).min(75)) {
        Some(q) if q >= 25 => format!("{base} {q} %"),
        _ => base.to_string(),
    }
}
