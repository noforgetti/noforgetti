//! One note: back to where one came from, title, date and length, tools, the summary, speaker
//! shares, the user's own notes, the transcript, and the player. The page is one virtualised list, so a note of two
//! hours scrolls as smoothly as one of five minutes: only the rows on screen are built.
//!
//! The view lives as long as the window; `show` points it at a note. The jobs (summary, translation) run on their
//! own threads and report back through `job`.

use super::widgets::Field as _;
use super::job::{self, Progress};
use super::note_doc::{self, Doc, Item, Part};
use super::rich::{BULLET, DONE, TODO};
use super::rich_field::{FieldEvent, RichField};
use super::widgets::{entry, entry_danger, muted};
use crate::app::{self, Model, Route, Tone};
use crate::player::{self, Player};
use crate::shell::FocusSearch;
use crate::theme::{Brand, scaled};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::history::{self, Entry};
use noforgetti_core::i18n::{duration, t};
use noforgetti_core::speakers::VoiceLibrary;
use noforgetti_core::summary::{self, evidence, templates, translate};
use noforgetti_core::{audio_file, export, names, note, spoken, transcript, vocabulary};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Read,
    Edit,
}

/// What the page knows about the note's audio.
enum Audio {
    /// The note never had audio (kept for 0 days) or is not recorded by Noforgetti.
    None,
    /// Listed in the note but deleted since.
    Gone,
    Ready(Vec<player::Part>),
}

enum SummaryJob {
    Idle,
    Running { status: String, text: String, cancel: Arc<AtomicBool> },
    Failed { message: String, not_set_up: bool },
}

enum Translation {
    None,
    Running { status: String, cancel: Arc<AtomicBool> },
    Done { language: String, text: String },
    Failed(String),
}

/// One line of the page's list.
#[derive(Clone, Copy)]
enum Row {
    Title,
    Tools,
    Missing,
    Notice,
    Suggestion(usize),
    Summary,
    Translation,
    Shares,
    MyNotes,
    /// A section the user added in the text.
    Own(usize),
    /// A piece that is being edited.
    Field(usize),
    TranscriptHead,
    Item(usize),
    Empty,
    End,
}

/// A piece of the note while it is edited.
struct Piece {
    part: Part,
    field: Entity<RichField>,
    /// Its Markdown in `origin`.
    before: String,
    _sub: Subscription,
}

pub struct NoteView {
    path: PathBuf,
    /// Which opening of a note this is (`Model::note_opened`); a new opening reads the file again.
    opened: u64,
    text: Option<String>,
    /// The file as it was read last: another program, or the summary written in the background, changes it.
    stamp: Option<(std::time::SystemTime, u64)>,
    /// The automatic summary is on its way.
    coming: bool,
    title: String,
    entry: Option<Entry>,
    doc: Doc,
    suggestions: Vec<(String, String)>,
    audio: Audio,
    rows: Vec<Row>,
    list: ListState,
    mode: Mode,
    /// What can be typed in while the note is edited, and which of them had the cursor last.
    pieces: Vec<Piece>,
    active: usize,
    /// The file the pieces were taken from.
    origin: String,
    /// The same with what was saved from the pieces since: what others changed is told by it.
    base: String,
    /// The piece somebody types in is not what the file says: others have changed it, and it is shown once the cursor leaves.
    behind: bool,
    /// The note as it was before most of it was deleted in this editor went to the bin.
    binned: bool,
    /// Where typed text lies that could not go into the note.
    beside: Option<PathBuf>,
    saved: bool,
    save_gen: u64,
    title_input: Entity<InputState>,
    renaming: bool,
    player: Option<Player>,
    /// A call is being recorded.
    recording: bool,
    /// Seconds of audio in each part.
    lengths: Vec<f64>,
    /// How fast it plays, in percent; stays for the next note.
    speed: u32,
    /// When each word was said, counted from the start of the call.
    heard: Vec<spoken::Turn>,
    /// The times of the words in the current line.
    times: Vec<f64>,
    /// The place clicked before anything played.
    place: Option<f64>,
    /// The line that is being corrected, its field, and whether the audio plays on afterwards.
    line: Option<usize>,
    line_input: Entity<TextareaState>,
    resume: bool,
    /// A word that was just put right and stands in the note more often: as it was heard, right, and how often.
    misheard: Option<(String, String, usize)>,
    /// The note before and after each correction, for "undo".
    undo: Vec<(String, String)>,
    ticking: bool,
    slider: Entity<SliderState>,
    /// The user holds the slider: the player does not move it meanwhile.
    dragging: bool,
    /// The turn the page was opened at or the player is at; shown in lime.
    current: Option<usize>,
    /// The line, the word and the second drawn last while playing.
    seen: (Option<usize>, Option<usize>, u64),
    /// Searching the transcript (Ctrl+F): the field, the lines that contain the words, and which of them is shown.
    finding: bool,
    find_input: Entity<InputState>,
    hits: Vec<usize>,
    hit: usize,
    summary: SummaryJob,
    /// The summary that "Summarise again" replaced, with its ticked boxes: one click brings it back.
    other_summary: Option<String>,
    /// Speakers changed since the summary was written, and it still goes by the old ones.
    old_speakers: bool,
    translation: Translation,
    copied: Option<&'static str>,
    announce: SharedString,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

fn find_hint() -> &'static str {
    t("Search the transcript", "Transkript durchsuchen")
}

impl NoteView {
    /// The search field keeps the hint it was made with.
    pub fn language_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_input.update(cx, |s, cx| s.set_placeholder(find_hint(), window, cx));
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title_input = cx.new(|cx| InputState::new(window, cx));
        let slider = cx.new(|_| SliderState::new().min(0.0).max(1.0).step(1.0));
        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder(find_hint()));
        let line_input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 40).submit_on_enter(true));
        let subs = vec![
            cx.subscribe_in(&line_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { shift: false, .. } => this.finish_line(true, window, cx),
                // Another window or a menu over it is no reason to close the line.
                InputEvent::Blur if window.is_window_active() => this.save_line(cx),
                _ => {}
            }),
            cx.subscribe_in(&title_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => {
                    this.commit_title(cx);
                    // Back to the note, so its keys work again.
                    this.focus.focus(window, cx);
                }
                // Another program in front, to copy the name from it: the field stays open.
                InputEvent::Blur if window.is_window_active() => this.commit_title(cx),
                _ => {}
            }),
            cx.subscribe(&find_input, |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => this.find(cx),
                InputEvent::PressEnter { shift, .. } => this.next_hit(if *shift { -1 } else { 1 }, cx),
                _ => {}
            }),
            cx.subscribe(&slider, |this, _, ev: &SliderEvent, cx| match ev {
                SliderEvent::Change(_) => this.dragging = true,
                SliderEvent::Release(v) => {
                    this.dragging = false;
                    this.seek(v.end() as f64, cx);
                }
            }),
            cx.observe(&app::model(cx), |this, _, cx| this.follow_summary(cx)),
            cx.observe(&crate::recording::state(cx), |this, call, cx| {
                let recording = call.read(cx).active.is_some();
                if recording && !std::mem::replace(&mut this.recording, recording) {
                    this.stop_playing(cx);
                }
                this.recording = recording;
            }),
            // Typed less than a moment ago, and the window closes or the app quits: saved now, or it is gone.
            cx.on_release(|this, cx| {
                this.write_line(cx);
                this.save_typed(cx);
                this.keep_title(cx);
            }),
            cx.on_app_quit(|this, cx| {
                this.write_line(cx);
                this.save_typed(cx);
                this.keep_title(cx);
                async {}
            }),
        ];
        Self {
            path: PathBuf::new(),
            opened: u64::MAX,
            text: None,
            stamp: None,
            coming: false,
            title: String::new(),
            entry: None,
            doc: Doc::default(),
            suggestions: Vec::new(),
            misheard: None,
            audio: Audio::None,
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(600.)),
            mode: Mode::Read,
            pieces: Vec::new(),
            active: 0,
            origin: String::new(),
            behind: false,
            base: String::new(),
            binned: false,
            beside: None,
            saved: true,
            save_gen: 0,
            title_input,
            renaming: false,
            player: None,
            recording: false,
            lengths: Vec::new(),
            speed: 100,
            heard: Vec::new(),
            times: Vec::new(),
            place: None,
            line: None,
            line_input,
            resume: false,
            undo: Vec::new(),
            ticking: false,
            slider,
            dragging: false,
            current: None,
            seen: Default::default(),
            finding: false,
            find_input,
            hits: Vec::new(),
            hit: 0,
            summary: SummaryJob::Idle,
            other_summary: None,
            old_speakers: false,
            translation: Translation::None,
            copied: None,
            announce: SharedString::default(),
            focus: cx.focus_handle(),
            _subs: subs,
        }
    }

    /// Points the view at the route's note. Opening a note (again) reads it fresh; coming back from the settings
    /// keeps what was there.
    pub fn show(&mut self, path: &PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let (opened, at) = app::model(cx).update(cx, |m, _| (m.note_opened, m.note_seek.take()));
        if opened != self.opened || *path != self.path {
            // What was just typed belongs to the note it was typed in, not to the one opened now.
            let before = self.path.clone();
            let renamed = self.keep_title(cx);
            let path = renamed.as_ref().filter(|_| *path == before).unwrap_or(path);
            if self.mode == Mode::Edit {
                self.save(cx);
                self.saved = true;
                self.save_gen += 1;
            }
            if self.write_line(cx) == Some(false) && self.line.is_some() {
                let typed = self.line_input.read(cx).value().to_string();
                self.rescue(&typed, cx);
            }
            self.line = None;
            self.misheard = None;
            self.undo.clear();
            self.place = None;
            self.opened = opened;
            if *path != self.path {
                self.summary = SummaryJob::Idle;
                self.other_summary = None;
                self.old_speakers = false;
                self.text = None;
                // A translation is only shown, never kept: nobody waits for it any more.
                if let Translation::Running { cancel, .. } = &self.translation {
                    cancel.store(true, Ordering::Relaxed);
                }
                self.translation = Translation::None;
            }
            self.player = None;
            self.path = path.clone();
            self.mode = Mode::Read;
            self.finding = false;
            self.load(cx);
            self.follow_summary(cx);
            if let Some(before) = app::model(cx).update(cx, |m, _| m.take_replaced(path)) {
                self.other_summary = Some(before);
            }
            self.focus.focus(window, cx);
        } else if self.mode == Mode::Read && !self.renaming && self.line.is_none() && !matches!(self.summary, SummaryJob::Running { .. }) && self.stamp != stamp(path) {
            self.reload_keeping_place(cx);
        } else if self.mode == Mode::Edit && self.saved && !self.renaming && self.line.is_none() && (self.stamp != stamp(path) || self.behind && !self.typing(window, cx)) {
            self.take_over(window, cx);
        }
        let coming = app::model(cx).read(cx).pipeline.summarises(path);
        if coming != self.coming {
            self.coming = coming;
            self.refresh_row(|r| matches!(r, Row::Tools));
            cx.notify();
        }
        if let Some(secs) = at {
            self.place = Some(secs);
            self.follow(secs);
            if let Some(row) = self.current.and_then(|i| self.row_of(i)) {
                self.list.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.) });
            }
            cx.notify();
        }
    }

    /// The open note's title, for the window's title (taskbar, screen readers).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The note has the keyboard (Esc, F2, Entf, Strg E and the player keys are its own then).
    pub fn owns_keys(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Reads the file and rebuilds everything shown from it.
    fn load(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        self.stamp = stamp(&path);
        self.entry = history::entry(&path, &noforgetti_core::paths::recordings_dir());
        self.title = self
            .entry
            .as_ref()
            .map(|e| e.title.clone())
            .unwrap_or_else(|| path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        match note::read(&path) {
            Ok(text) => {
                self.lengths = self.entry.as_ref().map(part_lengths).unwrap_or_default();
                let starts: Vec<f64> = (0..self.lengths.len()).map(|i| self.lengths[..i].iter().sum()).collect();
                self.doc = note_doc::parse(&text, &starts);
                self.suggestions = names::suggested_names(&text);
                self.old_speakers = match (&self.doc.summary, &self.text) {
                    (Some(summary), Some(before)) => self.old_speakers || note::renamed_speakers(before, &text).is_none_or(|names| names.iter().any(|(old, _)| summary.contains(old.as_str()))),
                    _ => false,
                };
                self.audio = self.audio_of(&text, cx);
                self.heard = self.entry.iter().flat_map(|e| &e.parts).zip(&starts).filter_map(|(part, start)| Some((part.audio.first()?, *start as f32))).flat_map(|(audio, start)| {
                    let mut turns = spoken::load(audio);
                    turns.iter_mut().flat_map(|turn| &mut turn.words).for_each(|at| *at += start);
                    turns
                }).collect();
                self.text = Some(text);
            }
            Err(_) => {
                self.text = None;
                self.doc = Doc::default();
                self.suggestions.clear();
                self.audio = Audio::None;
            }
        }
        self.current = None;
        self.times.clear();
        self.rebuild();
        self.list.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) });
        cx.notify();
    }

    fn audio_of(&self, text: &str, cx: &App) -> Audio {
        let parts: Vec<player::Part> = self
            .entry
            .iter()
            .flat_map(|e| e.parts.iter())
            .filter(|p| !p.audio.is_empty())
            .map(|p| player::Part { files: p.audio.clone() })
            .collect();
        if !parts.is_empty() {
            Audio::Ready(parts)
        } else if !note::front_list(text, "audio").is_empty() {
            let _ = cx;
            Audio::Gone
        } else {
            Audio::None
        }
    }

    /// The rows the list shows now. Called whenever what is shown changes; the list keeps its place.
    fn rebuild(&mut self) {
        let mut rows = vec![Row::Title, Row::Tools];
        if self.text.is_none() {
            rows = vec![Row::Title, Row::Missing];
        } else if self.mode == Mode::Edit {
            rows.truncate(1);
            rows.extend((0..self.pieces.len()).map(Row::Field));
        } else {
            if matches!(self.summary, SummaryJob::Failed { .. }) {
                rows.push(Row::Notice);
            }
            rows.extend((0..self.suggestions.len()).map(Row::Suggestion));
            if self.doc.summary.is_some() || matches!(self.summary, SummaryJob::Running { .. }) {
                rows.push(Row::Summary);
            }
            if !matches!(self.translation, Translation::None) {
                rows.push(Row::Translation);
            }
            if self.doc.shares.len() > 1 {
                rows.push(Row::Shares);
            }
            if self.doc.my_notes.is_some() {
                rows.push(Row::MyNotes);
            }
            rows.extend((0..self.doc.own.len()).map(Row::Own));
        }
        if self.text.is_some() {
            if self.doc.has_transcript {
                rows.push(Row::TranscriptHead);
            }
            if self.doc.items.is_empty() && self.doc.has_transcript {
                rows.push(Row::Empty);
            }
            rows.extend((0..self.doc.items.len()).map(Row::Item));
        }
        rows.push(Row::End);
        let old = self.list.item_count();
        self.rows = rows;
        self.list.splice(0..old, self.rows.len());
    }

    /// Only the summary card changed (text streams in): measure that row again, keep the rest.
    fn refresh_row(&mut self, row: impl Fn(&Row) -> bool) {
        if let Some(i) = self.rows.iter().position(row) {
            self.list.splice(i..i + 1, 1);
        }
    }

    fn back_route(&self, cx: &App) -> Route {
        match &app::model(cx).read(cx).route {
            Route::Note { back, .. } => (**back).clone(),
            _ => Route::History,
        }
    }

    fn say(&mut self, text: &str) {
        // The live region only speaks when its text changes: a zero-width mark tells "Kopiert" twice apart.
        self.announce = if self.announce.as_ref() == text { format!("{text}\u{200b}").into() } else { text.into() };
    }

    // ---- Playing -----------------------------------------------------------------------------------------------

    fn play_from(&mut self, secs: f64, cx: &mut Context<Self>) {
        self.without_broken_player();
        let Audio::Ready(parts) = &self.audio else { return };
        self.place = None;
        match &self.player {
            Some(p) => {
                p.seek(secs);
                p.set_playing(true);
            }
            None => {
                debug_assert!(!parts.is_empty());
                self.player = Some(Player::start(self.parts(), note_doc::mine(&self.doc.items), secs, self.speed, true));
            }
        }
        self.follow(secs);
        self.start_ticking(cx);
        cx.notify();
    }

    /// Goes to the line of the transcript that begins at `seconds`, as a point of the summary names it, and plays it.
    fn show_place(&mut self, seconds: u32, cx: &mut Context<Self>) {
        let clock = |stamp: &str| stamp.split(':').try_fold(0u32, |sum, part| Some(sum * 60 + part.parse::<u32>().ok()?));
        let turn = self.doc.items.iter().find_map(|item| match item {
            Item::Turn(turn) if clock(&turn.stamp) == Some(seconds) => Some(turn.secs),
            _ => None,
        });
        let Some(secs) = turn else { return };
        self.place = Some(secs);
        self.follow(secs);
        if let Some(row) = self.current.and_then(|i| self.row_of(i)) {
            // With the line before it: an answer without its question says little.
            self.list.scroll_to(ListOffset { item_ix: row.saturating_sub(1), offset_in_item: px(0.) });
        }
        if matches!(self.audio, Audio::Ready(_)) {
            self.play_from(secs, cx);
        }
        cx.notify();
    }

    /// The files of the recording, part by part; none when there is no sound.
    fn parts(&self) -> Vec<player::Part> {
        match &self.audio {
            Audio::Ready(parts) => parts.iter().map(|p| player::Part { files: p.files.clone() }).collect(),
            _ => Vec::new(),
        }
    }

    /// Makes the line said at `secs` the current one.
    fn follow(&mut self, secs: f64) {
        let current = note_doc::turn_at(&self.doc.items, secs);
        if current != self.current || self.times.is_empty() {
            self.current = current;
            self.times = current.map(|i| self.times_of(i, None)).unwrap_or_default();
        }
    }

    /// When each word of line `i` was said, or of the `text` that is to take its place.
    fn times_of(&self, i: usize, text: Option<&str>) -> Vec<f64> {
        let Some(Item::Turn(turn)) = self.doc.items.get(i) else { return Vec::new() };
        let next = self.doc.items[i + 1..].iter().find_map(|item| if let Item::Turn(next) = item { Some(next.secs) } else { None });
        spoken::times(text.unwrap_or(&turn.text), turn.secs, next.unwrap_or(turn.secs + 90.0), &self.heard)
    }

    /// Where the audio is, or will start.
    fn now(&self) -> Option<f64> {
        self.player.as_ref().map(Player::position).or(self.place)
    }

    /// The word of the current line that is heard now.
    fn word(&self) -> Option<usize> {
        let now = self.now()?;
        self.times.partition_point(|at| *at <= now + 0.05).checked_sub(1)
    }

    /// Goes to the word at byte `at` of line `i`. What plays goes on from there, otherwise it starts there next.
    fn go_to_word(&mut self, i: usize, at: usize, cx: &mut Context<Self>) {
        let Some(Item::Turn(turn)) = self.doc.items.get(i) else { return };
        if !matches!(self.audio, Audio::Ready(_)) {
            return;
        }
        let before = turn.text[..turn.text.floor_char_boundary(at)].split_whitespace().count();
        let inside = turn.text[..turn.text.floor_char_boundary(at)].ends_with(|c: char| !c.is_whitespace());
        let word = if inside { before.saturating_sub(1) } else { before };
        let Some(secs) = self.times_of(i, None).get(word).copied() else { return };
        match &self.player {
            Some(p) => p.seek(secs),
            None => self.place = Some(secs),
        }
        self.current = Some(i);
        self.times = self.times_of(i, None);
        cx.notify();
    }

    /// The page is left, or a recording begins: what plays would go on unseen, or into it.
    pub fn stop_playing(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.player.as_ref().filter(|p| p.playing()) {
            p.set_playing(false);
            cx.notify();
        }
    }

    fn set_speed(&mut self, percent: u32, cx: &mut Context<Self>) {
        self.speed = percent;
        if let Some(p) = &self.player {
            p.set_speed(percent);
        }
        cx.notify();
    }

    /// A player that failed (the headset is gone) does not start again; the next one may find another device.
    fn without_broken_player(&mut self) {
        if let Some(p) = self.player.as_ref().filter(|p| p.error().is_some()) {
            self.place = Some(p.position());
            self.player = None;
        }
    }

    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        self.without_broken_player();
        match &self.player {
            Some(p) if p.playing() => p.set_playing(false),
            Some(p) => p.set_playing(true),
            None => self.play_from(self.place.or(self.current_secs()).unwrap_or(0.0), cx),
        }
        // Whoever starts it somewhere in the transcript sees the line it plays; on the summary the page stays put.
        let in_transcript = matches!(self.rows.get(self.list.logical_scroll_top().item_ix), Some(Row::Item(_)));
        if in_transcript
            && self.player.as_ref().is_some_and(|p| p.playing())
            && let Some(row) = self.current.and_then(|i| self.row_of(i))
        {
            self.reveal(row);
        }
        self.start_ticking(cx);
        cx.notify();
    }

    fn seek(&mut self, secs: f64, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return self.play_from(secs, cx) };
        p.seek(secs);
        self.follow(secs);
        cx.notify();
    }

    fn current_secs(&self) -> Option<f64> {
        match self.doc.items.get(self.current?)? {
            Item::Turn(t) => Some(t.secs),
            _ => None,
        }
    }

    /// While audio plays the page follows it ten times a second; paused, nothing runs.
    fn start_ticking(&mut self, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let go = this.update(cx, |this, cx| this.tick(cx)).unwrap_or(false);
                if !go {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(p) = &self.player else {
            self.ticking = false;
            return false;
        };
        let (pos, playing) = (p.position(), p.playing());
        let before = self.current;
        self.follow(pos);
        // The transcript follows the player while the line just heard is in sight; who scrolled away, corrects a line or
        // writes stays there.
        if playing
            && self.mode == Mode::Read
            && self.line.is_none()
            && self.current != before
            && let (Some(old), Some(new)) = (before.and_then(|i| self.row_of(i)), self.current.and_then(|i| self.row_of(i)))
            && self.list.bounds_for_item(old).is_some_and(|b| b.intersects(&self.list.viewport_bounds()))
        {
            self.reveal(new);
        }
        // Drawn again only when something looks different: the word, the line, or the clock.
        let seen = (self.current, self.word(), pos as u64);
        if seen != std::mem::replace(&mut self.seen, seen) || !playing {
            cx.notify();
        }
        if !playing {
            self.ticking = false;
        }
        playing
    }

    /// Where line `i` of the transcript stands in the list.
    fn row_of(&self, i: usize) -> Option<usize> {
        self.rows.iter().position(|r| matches!(r, Row::Item(k) if *k == i))
    }

    /// Scrolls only as far as needed, with the next line in sight too.
    fn reveal(&self, row: usize) {
        self.list.scroll_to_reveal_item((row + 1).min(self.rows.len() - 1));
        self.list.scroll_to_reveal_item(row);
    }

    // ---- Search in the transcript ------------------------------------------------------------------------------

    fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Edit || !self.has_words() {
            return cx.propagate(); // the search of all conversations
        }
        self.finding = true;
        self.find_input.focus_handle(cx).focus(window, cx);
        self.find(cx);
    }

    fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = false;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn find_words(&self, cx: &App) -> String {
        self.find_input.read(cx).value().trim().to_lowercase()
    }

    fn find(&mut self, cx: &mut Context<Self>) {
        let words = self.find_words(cx);
        self.hits = if words.is_empty() { Vec::new() } else { note_doc::turns_with(&self.doc.items, &words) };
        self.hit = 0;
        self.next_hit(0, cx);
    }

    fn next_hit(&mut self, step: isize, cx: &mut Context<Self>) {
        if !self.hits.is_empty() {
            self.hit = (self.hit as isize + step).rem_euclid(self.hits.len() as isize) as usize;
            if let Some(row) = self.row_of(self.hits[self.hit]) {
                self.reveal(row);
            }
        }
        self.announce = self.find_count(cx).into();
        cx.notify();
    }

    fn find_count(&self, cx: &App) -> String {
        if self.find_words(cx).is_empty() {
            String::new()
        } else if self.hits.is_empty() {
            t("Nothing found", "Nichts gefunden").to_string()
        } else {
            format!("{} {} {}", self.hit + 1, t("of", "von"), self.hits.len())
        }
    }

    fn find_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let none = self.hits.is_empty();
        column(
            h_flex()
                .w_full()
                .gap_1()
                .pb_2()
                .items_center()
                .child(div().flex_1().child(Input::new(&self.find_input).field(cx).small().prefix(Icon::new(IconName::Search).small()).aria_label(t("Search the transcript", "Transkript durchsuchen"))))
                .child(div().px_2().child(muted(self.find_count(cx), cx)))
                .child(
                    Button::new("find-previous")
                        .ghost()
                        .small()
                        .icon(IconName::ChevronUp)
                        .disabled(none)
                        .accessibility_label(t("Previous place", "Vorige Stelle"))
                        .on_click(cx.listener(|this, _, _, cx| this.next_hit(-1, cx))),
                )
                .child(
                    Button::new("find-next")
                        .ghost()
                        .small()
                        .icon(IconName::ChevronDown)
                        .disabled(none)
                        .accessibility_label(t("Next place", "Nächste Stelle"))
                        .on_click(cx.listener(|this, _, _, cx| this.next_hit(1, cx))),
                )
                .child(
                    Button::new("find-close")
                        .ghost()
                        .small()
                        .icon(IconName::Close)
                        .accessibility_label(t("Close search", "Suche schließen"))
                        .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
                ),
        )
    }

    // ---- Title -------------------------------------------------------------------------------------------------

    pub fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.text.is_none() || self.renaming {
            return;
        }
        let title = self.title.clone();
        self.title_input.update(cx, |i, cx| {
            i.set_value(title, window, cx);
            i.select_all(window, cx);
        });
        self.renaming = true;
        self.title_input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub fn commit_title(&mut self, cx: &mut Context<Self>) {
        if !self.renaming {
            return;
        }
        if self.keep_title(cx).is_some() {
            self.load(cx);
        }
        cx.notify();
    }

    /// Gives the note the title in the open title field, and says where it lies now when it got one.
    fn keep_title(&mut self, cx: &mut App) -> Option<PathBuf> {
        if !std::mem::take(&mut self.renaming) {
            return None;
        }
        let new = self.title_input.read(cx).value().trim().to_string();
        if new.is_empty() || new == self.title {
            return None;
        }
        let path = note::rename(&self.path, &new).map_err(|e| toast(cx, Tone::Error, format!("{e:#}"))).ok()?;
        let _ = VoiceLibrary::update(|lib| lib.move_note(&self.path, &path));
        let before = std::mem::replace(&mut self.path, path.clone());
        app::model(cx).update(cx, |m, cx| {
            m.note_moved(&before, &path, &new);
            m.refresh_history(cx);
            // Another note may be on its way in already.
            if let Route::Note { path: shown, .. } = &mut m.route
                && *shown == before
            {
                *shown = path.clone();
            }
        });
        Some(path)
    }

    // ---- Speakers ----------------------------------------------------------------------------------------------

    /// Asks for a name: for `who` in the whole note, or, with the time of a `line`, for whoever says that line.
    fn name_dialog(&mut self, who: String, line: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.as_deref().unwrap_or("");
        let suggestion = self.suggestions.iter().find(|(l, _)| *l == who).map(|(_, n)| n.clone());
        let nameless = noforgetti_core::speakers::is_numbered(&who) || [t("Participants", "Teilnehmer"), "Participants", "Teilnehmer"].contains(&who.as_str());
        let own_name = app::model(cx).read(cx).config.general.name.trim().to_string();
        let prefill = suggestion.unwrap_or_else(|| match () {
            _ if nameless || line.is_some() => String::new(),
            _ if transcript::is_me(&who) && !own_name.is_empty() => own_name,
            _ => who.clone(),
        });
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Name", "Name")));
        input.update(cx, |i, cx| {
            i.set_value(prefill, window, cx);
            i.select_all(window, cx);
        });
        // Who was invited and is not in the note yet: one click instead of typing.
        let taken: Vec<String> = self.doc.shares.iter().map(|(name, _)| name.clone()).collect();
        let invited: Vec<String> = note::front_list(text, "invited").into_iter().filter(|p| !p.contains('@') && !taken.contains(p)).take(12).collect();
        // The box below the name: what the user is called in every call, or a voice to recognise, if the recording has one.
        let (settings, everywhere) = (app::model(cx).read(cx), line.is_none());
        let me = everywhere && transcript::is_me(&who) && !settings.policy.locked("general.name");
        let voice = everywhere && !me && settings.config.transcription.remember_voices && VoiceLibrary::load().recent_voice(&self.path, &who).is_some();
        let ticked = Rc::new(Cell::new(me));
        // Somebody in the note who is called that already, however it is typed.
        let same = {
            let (taken, who) = (taken, who.clone());
            Rc::new(move |name: &str| taken.iter().find(|other| **other != who && other.to_lowercase() == name.to_lowercase()).cloned())
        };
        let apply = {
            let (view, who, line, ticked, same, path) = (cx.entity(), who.clone(), line.clone(), ticked.clone(), same.clone(), self.path.clone());
            Rc::new(move |typed: &str, cx: &mut App| {
                let Some(name) = note::clean_speaker_name(typed) else { return false };
                let name = same(&name).unwrap_or(name);
                view.update(cx, |this, cx| match &line {
                    // A click on "Note ready" opened another note behind the question: its speakers are not these.
                    _ if this.path != path => toast(cx, Tone::Info, t("Another note is open by now, so nothing was changed.", "Inzwischen ist eine andere Notiz offen. Es wurde nichts geändert.").to_string()),
                    Some(clock) => this.give_line(clock, &who, &name, cx),
                    None => this.rename_speaker(&who, &name, ticked.get(), cx),
                });
                true
            })
        };
        // Enter in the field does what the button does.
        {
            let apply = apply.clone();
            cx.subscribe_in(&input, window, move |_, input, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    let (typed, apply) = (input.read(cx).value().to_string(), apply.clone());
                    // Not from here: this view is being changed right now, and `apply` changes it too.
                    window.defer(cx, move |window, cx| {
                        if apply(&typed, cx) {
                            window.close_dialog(cx);
                        }
                    });
                }
            })
            .detach();
        }
        let focus_once = Cell::new(true);
        window.open_alert_dialog(cx, move |dialog, window, cx| {
            if focus_once.replace(false) {
                input.focus_handle(cx).focus(window, cx);
            }
            let typed = input.read(cx).value().trim().to_string();
            let label = if everywhere { t("Name in this note", "Name in dieser Notiz") } else { t("Name", "Name") };
            let mut body = v_flex().gap_3().w_full().child(muted(label, cx)).child(Input::new(&input).field(cx).aria_label(label));
            if !invited.is_empty() {
                body = body.child(h_flex().flex_wrap().gap_2().children(invited.iter().enumerate().map(|(i, name)| {
                    let (input, person) = (input.clone(), name.clone());
                    Button::new(("invited", i)).small().outline().rounded_full().label(name.clone()).on_click(move |_, window, cx| {
                        input.update(cx, |f, cx| f.set_value(person.clone(), window, cx))
                    })
                })));
            }
            let joined = if everywhere { same(&typed) } else { None };
            if let Some(other) = &joined {
                body = body.child(muted(t("{} is already in this note. Both become one person, which cannot be undone.", "{} gibt es in dieser Notiz schon. Beide werden eine Person, das lässt sich nicht rückgängig machen.").replace("{}", other), cx));
            }
            if me || voice {
                let ticked = ticked.clone();
                let shown = joined.clone().unwrap_or(if typed.is_empty() { t("this person", "diese Person").to_string() } else { typed.clone() });
                body = body.child(
                    super::widgets::check(
                        "remember-voice",
                        if me {
                            t("That is my name, in all conversations.", "So heiße ich, in allen Gesprächen.").to_string()
                        } else {
                            t("Recognise this voice in future conversations. Only if {} agrees.", "Diese Stimme in künftigen Gesprächen erkennen. Nur, wenn {} einverstanden ist.").replace("{}", &shown)
                        },
                    )
                        .checked(ticked.get())
                        .on_click(move |on, _, _| ticked.set(*on)),
                );
            }
            let (input, apply) = (input.clone(), apply.clone());
            let ok = match (&joined, everywhere) {
                (Some(_), _) => t("Join", "Zusammenlegen"),
                (None, true) => t("Rename", "Umbenennen"),
                (None, false) => t("Apply", "Übernehmen"),
            };
            dialog
                .title(if everywhere { t("Who is “{}”?", "Wer ist „{}“?").replace("{}", &who) } else { t("Who says this line?", "Wer sagt diese Zeile?").to_string() })
                .child(body)
                .show_cancel(true)
                .button_props(DialogButtonProps::default().ok_text(ok).cancel_text(t("Cancel", "Abbrechen")).on_ok(move |_, _, cx| {
                    let typed = input.read(cx).value().to_string();
                    apply(&typed, cx)
                }))
        });
    }

    /// Renames a speaker in the whole note. `ticked`: remembers the voice, or for the user's own lines their name.
    fn rename_speaker(&mut self, from: &str, to: &str, ticked: bool, cx: &mut Context<Self>) {
        let own = transcript::is_me(from);
        if !self.change(|text| note::rename_speaker(text, from, to), cx) {
            return;
        }
        // The voice gets the name as well, which "undo" would not take back.
        self.undo.clear();
        let _ = VoiceLibrary::update(|lib| lib.rename(&self.path, from, to, ticked && !own));
        if own && ticked {
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.general.name = to.to_string()));
        }
        self.other_summary = self.other_summary.take().map(|s| note::rename_in_summary(&s, from, to));
        app::model(cx).update(cx, |m, _| {
            for job in m.by_hand.iter_mut().filter(|job| job.note == self.path) {
                job.before = job.before.take().map(|s| note::rename_in_summary(&s, from, to));
            }
        });
        self.say(&t("Renamed", "Umbenannt"));
        app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
        self.reload_keeping_place(cx);
    }

    /// Gives the line at `clock` from `from` to `to`, only that line.
    fn give_line(&mut self, clock: &str, from: &str, to: &str, cx: &mut Context<Self>) {
        if !self.change(|text| note::set_line_speaker(text, clock, from, to), cx) {
            return;
        }
        self.say(&t("Line moved to {}", "Zeile zu {} verschoben").replace("{}", to));
        app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
        self.reload_keeping_place(cx);
    }

    /// Changes the note's file. When nothing changes, another program was faster: the page shows the file as it is now.
    fn change(&mut self, edit: impl FnOnce(&str) -> String, cx: &mut App) -> bool {
        let mut step = None;
        let edit = |text: &str| {
            let new = edit(text);
            step = Some((text.to_string(), new.clone()));
            new
        };
        match note::update(&self.path.clone(), edit) {
            Ok(true) => {
                self.undo.extend(step);
                if self.undo.len() > 50 {
                    self.undo.remove(0);
                }
                return true;
            }
            Ok(false) => {
                self.stamp = None; // the page reads the file again
                self.line = None;
                toast(cx, Tone::Info, t("The note was changed elsewhere. Please try again.", "Die Notiz wurde inzwischen woanders geändert. Bitte noch einmal.").to_string());
            }
            Err(e) => toast(cx, Tone::Error, format!("{e:#}")),
        }
        false
    }

    // ---- Correcting a line -------------------------------------------------------------------------------------

    /// Turns line `i` into a field, with the cursor at byte `at`.
    fn edit_line(&mut self, i: usize, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.save_line(cx);
        // It could not be saved and is still open: the other line waits, or what was typed would be gone.
        if self.line.is_some() {
            return;
        }
        let Some(Item::Turn(turn)) = self.doc.items.get(i) else { return };
        let text = turn.text.lines().next().unwrap_or_default().trim().to_string();
        let at = text.floor_char_boundary(at);
        self.resume = self.player.as_ref().is_some_and(|p| p.playing());
        if let Some(p) = &self.player {
            p.set_playing(false);
        }
        self.line = Some(i);
        self.line_input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.set_selected_range(at..at, cx);
        });
        self.line_input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Writes the corrected line into the note. `None`: nothing was changed; `Some(false)`: it could not be saved.
    fn write_line(&mut self, cx: &mut App) -> Option<bool> {
        let i = self.line?;
        let Some(Item::Turn(turn)) = self.doc.items.get(i).cloned() else { return None };
        let typed = self.line_input.read(cx).value().to_string();
        let old = turn.text.lines().next().unwrap_or_default().trim();
        let pieces: Vec<&str> = typed.lines().map(str::trim).filter(|piece| !piece.is_empty()).collect();
        if pieces == [old] {
            return None;
        }
        // Each piece of a line that was cut starts with its first word, a second after the one before at the earliest.
        let times = self.times_of(i, Some(&pieces.join(" ")));
        let part = turn.secs - turn.stamp.split(':').fold(0.0, |secs, n| secs * 60.0 + n.parse::<f64>().unwrap_or(0.0));
        let (mut word, mut last) = (0, turn.secs - part);
        let new: Vec<(String, String)> = pieces
            .iter()
            .enumerate()
            .map(|(k, piece)| {
                if k > 0 {
                    last = times.get(word).map_or(0.0, |at| (at - part).floor()).max(last + 1.0);
                }
                word += piece.split_whitespace().count();
                let secs = last as u64;
                (format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60), piece.to_string())
            })
            .collect();
        let saved = self.change(|text| note::set_line_text(text, &turn.stamp, &turn.who, old, &new), cx);
        if !saved && self.line.is_none() {
            // Another program changed this very line, and the field closes.
            self.rescue(&typed, cx);
        }
        Some(saved)
    }

    /// What was typed and has no place in the note goes where the user can take it from.
    fn rescue(&self, typed: &str, cx: &mut App) {
        crate::clipboard::copy_text(typed.to_string(), cx);
        toast(cx, Tone::Warning, t("The line could not be saved. Your text is on the clipboard.", "Die Zeile ließ sich nicht speichern. Dein Text liegt in der Zwischenablage.").to_string());
    }

    /// Saves the line and closes its field. It stays open when the note could not be written.
    fn save_line(&mut self, cx: &mut Context<Self>) {
        if self.line.is_none() {
            return;
        }
        let before = self.line.map(|i| self.said(i).lines().next().unwrap_or_default().trim().to_string()).unwrap_or_default();
        let saved = self.write_line(cx);
        if saved == Some(false) && self.line.is_some() {
            return;
        }
        self.line = None;
        if saved == Some(true) {
            self.say(&t("Saved", "Gespeichert"));
            app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
            self.reload_keeping_place(cx);
            self.misheard = note::corrected_word(&before, &self.line_input.read(cx).value()).and_then(|(from, to)| {
                let times = note::count_word(self.text.as_ref()?, &from);
                (times > 0).then_some((from, to, times))
            });
        }
        cx.notify();
    }

    /// Enter and Esc: back to the page, and the audio plays on if it did before.
    fn finish_line(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        if save {
            self.save_line(cx);
        } else {
            self.line = None;
        }
        if self.line.is_some() {
            return;
        }
        self.focus.focus(window, cx);
        if std::mem::take(&mut self.resume) && self.player.as_ref().is_some_and(|p| !p.playing()) {
            self.toggle_play(cx);
        }
        cx.notify();
    }

    /// The word that was just put right, everywhere in the note, and into the word list for the next calls.
    fn replace_everywhere(&mut self, cx: &mut Context<Self>) {
        let Some((from, to, _)) = self.misheard.take() else { return };
        if self.change(|text| note::replace_word(text, &from, &to), cx) {
            self.say(&t("Replaced", "Ersetzt"));
            app::model(cx).update(cx, |m, cx| {
                m.set(cx, |c| c.transcription.vocabulary = vocabulary::with(&c.transcription.vocabulary, &to));
                m.refresh_history(cx);
            });
            self.reload_keeping_place(cx);
        }
        cx.notify();
    }

    /// Offers it.
    fn misheard_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (from, to, times) = self.misheard.as_ref()?;
        let again = match times {
            1 => t("“{0}” is in this note once more.", "„{0}“ steht noch einmal in dieser Notiz."),
            _ => t("“{0}” is in this note {2} more times.", "„{0}“ steht noch {2}-mal in dieser Notiz."),
        };
        let row = h_flex()
            .w_full()
            .gap_3()
            .pb_4()
            .items_center()
            .flex_wrap()
            .child(Label::new(again.replace("{2}", &times.to_string()).replace("{0}", from)))
            .child(
                Button::new("replace-everywhere")
                    .small()
                    .primary()
                    .label(t("Replace and remember “{}”", "„{}“ einsetzen und merken").replace("{}", to))
                    .tooltip(t("Also goes into the word list, so it is spelled right in the next calls.", "Kommt auch in die Wortliste, damit es in den nächsten Gesprächen stimmt."))
                    .on_click(cx.listener(|this, _, _, cx| this.replace_everywhere(cx))),
            )
            .child(Button::new("replace-not").small().ghost().label(t("No", "Nein")).on_click(cx.listener(|this, _, _, cx| {
                this.misheard = None;
                cx.notify();
            })));
        Some(column(row))
    }

    /// Takes the last correction back, unless the note changed since.
    /// "Alles davor entfernen" at line `i`: the small talk before a meeting, or what was still heard after it.
    fn cut(&mut self, i: usize, before: bool, cx: &mut Context<Self>) {
        let Some(Item::Turn(turn)) = self.doc.items.get(i) else { return };
        let (nth, clock) = (self.doc.items[..i].iter().filter(|item| matches!(item, Item::Turn(_))).count(), turn.stamp.clone());
        let whole = note::read(&self.path).unwrap_or_default();
        if self.change(|text| note::cut_transcript(text, nth, &clock, before), cx) {
            let undo = if cfg!(target_os = "macos") { "⌘Z" } else { t("Ctrl+Z", "Strg+Z") };
            // "Undo" ends with the next change and with the page. An hour of talk must not be gone for good by then.
            let said = match bin_copy(&self.path, &whole) {
                Ok(()) => super::in_bin("Removed. {undo} brings it back. The note as it was before is in the {}.", "Entfernt. Mit {undo} kommt es zurück. Die Notiz von vorher liegt im Papierkorb.").to_string(),
                Err(e) => {
                    log::warn!("the note as it was could not be put into the bin: {e:#}");
                    t("Removed. {undo} brings it back.", "Entfernt. Mit {undo} kommt es zurück.").to_string()
                }
            };
            toast(cx, Tone::Success, said.replace("{undo}", undo));
        }
        self.reload_keeping_place(cx);
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        let Some((before, after)) = self.undo.pop() else { return };
        if note::update(&self.path.clone(), |text| if text == after { before.clone() } else { text.to_string() }).is_ok_and(|changed| changed) {
            self.say(&t("Undone", "Rückgängig gemacht"));
            app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
            self.reload_keeping_place(cx);
        } else {
            self.undo.clear();
            toast(cx, Tone::Info, t("The note has changed since, so this can no longer be undone.", "Die Notiz hat sich seitdem geändert. Das lässt sich nicht mehr zurücknehmen.").into());
        }
    }

    fn take_suggestion(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some((label, name)) = self.suggestions.get(i).cloned() {
            self.rename_speaker(&label, &name, false, cx);
        }
    }

    fn dismiss_suggestion(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some((label, _)) = self.suggestions.get(i).cloned() {
            let _ = note::update(&self.path.clone(), |text| names::drop_suggested_name(text, &label));
            self.reload_keeping_place(cx);
        }
    }

    /// Reads the file again without moving the list (a rename changed lines far from the top).
    fn reload_keeping_place(&mut self, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        self.load(cx);
        if let Some(now) = self.now() {
            self.follow(now);
        }
        self.list.scroll_to(top);
    }

    // ---- Summary and translation -------------------------------------------------------------------------------

    fn summarise(&mut self, template: Option<String>, on_this_computer: bool, cx: &mut Context<Self>) {
        if matches!(self.summary, SummaryJob::Running { .. }) {
            return;
        }
        if self.coming || app::model(cx).read(cx).note_work.iter().any(|(note, work)| *note == self.path && work.strong_count() > 0) {
            return toast(cx, Tone::Info, t("This conversation is already being summarised.", "Dieses Gespräch wird gerade zusammengefasst.").to_string());
        }
        let mut config = app::model(cx).read(cx).config.clone();
        if on_this_computer {
            config.summary.provider = "local".into();
        }
        self.say(&t("Summarising …", "Fasse zusammen …"));
        let path = self.path.clone();
        app::model(cx).update(cx, |m, cx| m.summarise_by_hand(config, path, template, cx));
        self.follow_summary(cx);
    }

    /// The summary the user asked for, as far as it is. It goes on in the model while another page is open.
    fn follow_summary(&mut self, cx: &mut Context<Self>) {
        let model = app::model(cx);
        let now = model.read(cx).by_hand.iter().find(|job| job.note == self.path).map(|job| (job.status.clone(), job.text.clone(), job.cancel.clone(), job.ended.is_some()));
        match (now, &mut self.summary) {
            (Some((.., true)), _) => {
                if let Some(job) = model.update(cx, |m, _| m.take_ended(&self.path)) {
                    self.summary_ended(job, cx);
                }
            }
            (Some((status, text, ..)), SummaryJob::Running { status: shown, text: written, .. }) => {
                if (&status, &text) != (&*shown, &*written) {
                    (*shown, *written) = (status, text);
                    self.refresh_row(|r| matches!(r, Row::Summary));
                    cx.notify();
                }
            }
            (Some((status, text, cancel, _)), _) => {
                self.summary = SummaryJob::Running { status, text, cancel };
                self.rebuild();
                cx.notify();
            }
            (None, SummaryJob::Running { .. }) => {
                self.summary = SummaryJob::Idle;
                self.rebuild();
                cx.notify();
            }
            (None, _) => {}
        }
    }

    fn summary_ended(&mut self, job: job::ByHand, cx: &mut Context<Self>) {
        self.summary = SummaryJob::Idle;
        let looking = cx.active_window().is_some();
        match job.ended {
            Some(job::Ended::Written) => {
                self.say(&t("Summary ready", "Zusammenfassung fertig"));
                self.other_summary = job.before;
                self.old_speakers = false;
                app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
                // Whoever reads on or corrects a line further down stays there; the line is saved first.
                if self.line.is_none() && !self.renaming && self.mode == Mode::Read {
                    self.reload_keeping_place(cx);
                } else {
                    self.stamp = None;
                    self.rebuild();
                }
                if !looking {
                    crate::notify::summary_ready(cx, &self.path, &self.title);
                }
            }
            Some(job::Ended::Failed(message)) => {
                let what = t("The summary did not work", "Die Zusammenfassung hat nicht geklappt");
                self.say(&what);
                // Seen on the page itself, unless another one is open.
                if !matches!(&app::model(cx).read(cx).route, Route::Note { path, .. } if *path == self.path) {
                    toast(cx, Tone::Error, format!("{what}. {}: {message}", self.title));
                }
                if !looking {
                    crate::notify::system(cx, &format!("nf:note:{}", self.path.display()), what, &message);
                }
                let not_set_up = matches!(summary::destination(&app::model(cx).read(cx).config), summary::Destination::NotSet);
                self.summary = SummaryJob::Failed { message, not_set_up };
                self.rebuild();
            }
            Some(job::Ended::Cancelled) | None => self.rebuild(),
        }
        cx.notify();
    }

    /// Changes the summary for the one it replaced, and back again.
    fn swap_summary(&mut self, cx: &mut Context<Self>) {
        let Some(other) = self.other_summary.take() else { return };
        let mut replaced = None;
        let result = note::update(&self.path.clone(), |text| {
            replaced = summary::summary_section(text).map(str::to_string);
            summary::put_summary(text, &other)
        });
        if let Err(e) = result {
            self.other_summary = Some(other);
            return toast(cx, Tone::Error, format!("{e:#}"));
        }
        self.other_summary = replaced;
        self.say(&t("Other version shown", "Andere Fassung wird gezeigt"));
        app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
        self.reload_keeping_place(cx);
    }

    fn cancel_summary(&mut self, cx: &mut Context<Self>) {
        if let SummaryJob::Running { cancel, .. } = &self.summary {
            job::cancel(cancel);
            // A model on this computer finishes the piece it is reading first.
            app::model(cx).update(cx, |m, _| {
                m.by_hand.iter_mut().filter(|job| job.note == self.path).for_each(|job| job.status = t("Cancelling …", "Wird abgebrochen …").into());
            });
            self.follow_summary(cx);
        }
        self.refresh_row(|r| matches!(r, Row::Summary));
        cx.notify();
    }

    fn translate(&mut self, code: &'static str, language: &'static str, cx: &mut Context<Self>) {
        let Some(text) = self.text.clone() else { return };
        let config = app::model(cx).read(cx).config.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.translation = Translation::Running { status: t("Translating …", "Übersetze …").into(), cancel: cancel.clone() };
        self.rebuild();
        let flag = cancel.clone();
        // The summary when there is one, else the whole note.
        let whole = self.doc.summary.is_none();
        let rx = job::spawn(cancel, move |ctl| translate::translate(&config, &text, code, whole, ctl));
        job::pump(rx, cx, move |this: &mut Self, p, cx| {
            // Another note is open by now: this text must not stand there as if it were that note's.
            if !matches!(&this.translation, Translation::Running { cancel, .. } if Arc::ptr_eq(cancel, &flag)) {
                return;
            }
            match p {
                Progress::Status(s) => {
                    if let Translation::Running { status, .. } = &mut this.translation {
                        *status = s;
                    }
                }
                Progress::Text(_) => {}
                Progress::Done(Ok(text)) => {
                    this.translation = Translation::Done { language: language.to_string(), text };
                    this.rebuild();
                }
                Progress::Done(Err(e)) => {
                    this.translation = job::failure(&e).map_or(Translation::None, Translation::Failed);
                    this.rebuild();
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    // ---- Copy, export, folder, delete --------------------------------------------------------------------------

    fn copy(&mut self, what: &'static str, text: String, cx: &mut Context<Self>) {
        crate::clipboard::copy_markdown(&text, cx);
        self.copied = Some(what);
        self.say(&t("Copied", "Kopiert"));
        toast(cx, Tone::Success, t("Copied", "Kopiert").to_string());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn export(&mut self, kind: ExportKind, cx: &mut Context<Self>) {
        let Some(text) = self.text.clone() else { return };
        let stem = note::safe_file_name(&self.title, 80);
        let suggested = format!("{stem}.{}", kind.extension());
        let dir = self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        let (lengths, heard) = (self.lengths.clone(), self.heard.clone());
        let (parts, mine) = (self.parts(), note_doc::mine(&self.doc.items));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(target))) = rx.await else { return };
            let (tx, done) = async_channel::bounded(1);
            // Hours of sound take a while, and the message at the end comes from nowhere without this one.
            if kind == ExportKind::Audio {
                let _ = this.update(cx, |_, cx| toast(cx, Tone::Info, t("Saving the recording …", "Die Aufnahme wird gespeichert …").to_string()));
            }
            // A PDF of a long call takes a moment: off the UI thread.
            std::thread::spawn(move || {
                if kind == ExportKind::Audio {
                    let _ = tx.send_blocking(player::save(&parts, &mine, &target).map(|_| target));
                    return;
                }
                let body = note::body(&text);
                let result = match kind {
                    ExportKind::Word => export::docx(body),
                    ExportKind::Interview => export::interview(body, &lengths, &heard).and_then(|text| export::docx(&text)),
                    ExportKind::Pdf => export::pdf(body),
                    ExportKind::Srt => export::subtitles(body, &lengths, &heard, false).map(String::into_bytes),
                    ExportKind::Vtt => export::subtitles(body, &lengths, &heard, true).map(String::into_bytes),
                    ExportKind::Audio => unreachable!("saved above"),
                }
                .and_then(|bytes| std::fs::write(&target, bytes).map_err(Into::into).map(|_| target));
                let _ = tx.send_blocking(result);
            });
            let Ok(result) = done.recv().await else { return };
            let _ = this.update(cx, |this, cx| match result {
                Ok(target) => {
                    this.say(&t("Saved", "Gespeichert"));
                    app::model(cx).update(cx, |m, cx| {
                        m.say_saved(target);
                        cx.notify();
                    });
                }
                Err(e) => toast(cx, Tone::Error, format!("{e:#}")),
            });
        })
        .detach();
    }

    /// The transcript made again from the kept audio, with the model and speaker separation of today. The rest
    /// of the note stays; names go along where a voice speaks at the same times as before.
    fn confirm_transcribe_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let title = self.entry.as_ref().map(|e| e.title.clone()).unwrap_or_default();
        // A call has the user's own voice on a track of its own; a single file, or a microphone in the middle of the
        // table, holds everybody.
        let own = self.doc.items.iter().any(|i| matches!(i, Item::Turn(t) if transcript::is_me(&t.who)));
        let call = own && note::front_list(self.text.as_deref().unwrap_or_default(), "audio").len() > 1;
        let people = Rc::new(Cell::new(0u8));
        window.open_alert_dialog(cx, move |dialog, _, cx| {
            let (path, title) = (path.clone(), title.clone());
            let choices = (0..=noforgetti_core::speakers::MOST_PEOPLE).map(|n| {
                let (chosen, people) = (people.get() == n, people.clone());
                let label = if n == 0 { t("Automatic", "Automatisch").to_string() } else { n.to_string() };
                super::segment(Button::new(("people", usize::from(n))).label(label), chosen, cx).on_click(move |_, window, _| {
                    people.set(n);
                    window.refresh();
                })
            });
            let choice = h_flex().child(super::segments(choices.collect::<Vec<_>>(), cx).flex_shrink(1.).flex_wrap());
            let people = people.clone();
            dialog
                .child(
                    v_flex()
                        .gap_2()
                        .child(muted(if call { t("How many others spoke?", "Wie viele andere haben gesprochen?") } else { t("How many people spoke?", "Wie viele Personen haben gesprochen?") }, cx))
                        .child(choice),
                )
                .title(t("Transcribe this conversation again?", "Dieses Gespräch neu transkribieren?"))
                .description(t(
                    "Noforgetti writes the transcript again from the recording. Title, summary, your notes and the speakers' names stay. What you corrected in the transcript yourself is replaced, and lines you removed come back.",
                    "Noforgetti schreibt das Transkript aus der Aufnahme neu. Titel, Zusammenfassung, deine Notizen und die Namen der Sprecher bleiben. Was du im Transkript selbst verbessert hast, wird ersetzt, und entfernte Zeilen kommen zurück.",
                ))
                .show_cancel(true)
                .button_props(
                    DialogButtonProps::default()
                        .ok_text(t("Transcribe again", "Neu transkribieren"))
                        .cancel_text(t("Cancel", "Abbrechen"))
                        .on_ok(move |_, _, cx| {
                            let (path, title) = (path.clone(), title.clone());
                            app::model(cx).update(cx, |m, cx| m.transcribe_again(path, title, people.get(), cx));
                            true
                        }),
                )
        });
    }

    fn confirm_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let recordings = noforgetti_core::paths::recordings_dir();
        let Some(entry) = history::entry(&path, &recordings) else { return };
        let with_audio = history::deletes_audio(&entry, &app::model(cx).read(cx).entries, &recordings);
        let description = if with_audio {
            super::in_bin("The note and its audio go to the {}. You can restore them from there.", "Die Notiz und ihr Audio kommen in den Papierkorb. Dort kannst du sie wiederherstellen.")
        } else if entry.app.is_some() {
            super::in_bin("The note goes to the {}. You can restore it from there.", "Die Notiz kommt in den Papierkorb. Dort kannst du sie wiederherstellen.")
        } else {
            super::in_bin("The note goes to the {}. Your original file stays where it is.", "Die Notiz kommt in den Papierkorb. Deine ursprüngliche Datei bleibt, wo sie ist.")
        };
        let view = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (view, entry) = (view.clone(), entry.clone());
            dialog
                .title(super::delete_question(&entry.title))
                .description(description.clone())
                .show_cancel(true)
                .button_props(
                    DialogButtonProps::default()
                        .ok_text(t("Delete", "Löschen"))
                        .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                        .cancel_text(t("Cancel", "Abbrechen"))
                        .on_ok(move |_, _, cx| {
                            view.update(cx, |this, cx| this.delete(&entry, cx));
                            true
                        }),
                )
        });
    }

    fn delete(&mut self, entry: &Entry, cx: &mut Context<Self>) {
        self.player = None;
        let result = history::delete(entry, &app::model(cx).read(cx).entries, &noforgetti_core::paths::recordings_dir());
        match result {
            Ok(()) => {
                let path = entry.path.clone();
                let _ = noforgetti_core::speakers::VoiceLibrary::update(|lib| lib.forget_note(&path));
                app::model(cx).update(cx, |m, cx| {
                    m.note_deleted(&path, cx);
                    m.refresh_history(cx);
                    m.back(cx);
                });
                toast(cx, Tone::Success, super::in_bin("Moved to the {}", "In den Papierkorb gelegt").to_string());
            }
            Err(e) => toast(cx, Tone::Error, format!("{e:#}")),
        }
    }

    // ---- Editing -----------------------------------------------------------------------------------------------

    fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == mode || self.text.is_none() {
            return;
        }
        self.save_line(cx);
        // The line could not be saved and is still open.
        if self.line.is_some() || mode == Mode::Edit && note::read(&self.path).is_err() {
            return;
        }
        // The line at the top of the page stays there: only what stands above the transcript looks different then.
        let top = self.list.logical_scroll_top();
        let item = if let Some(Row::Item(i)) = self.rows.get(top.item_ix) { Some(*i) } else { None };
        if mode == Mode::Edit {
            self.beside = None;
            self.binned = false;
            self.saved = true;
            self.pieces.clear();
            self.active = 0;
            self.finding = false;
            self.mode = mode;
            self.take_over(window, cx);
        } else {
            self.save(cx);
            self.mode = mode;
            self.load(cx);
            self.pieces.clear();
            if let Some(now) = self.now() {
                self.follow(now);
            }
        }
        let (at, offset) = (item.and_then(|i| self.row_of(i)), top.offset_in_item);
        self.list.scroll_to(ListOffset { item_ix: at.unwrap_or(0), offset_in_item: if at.is_some() { offset } else { px(0.) } });
        match self.pieces.first().filter(|_| at.is_none()) {
            Some(piece) => piece.field.focus_handle(cx).focus(window, cx),
            None => self.focus.focus(window, cx),
        }
        cx.notify();
    }

    /// Reads the file for editing: at the start, and when somebody else has changed it since (a summary has arrived, another
    /// program). A piece in which nothing is new keeps its cursor and what can be undone.
    fn take_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(text) = note::read(&self.path) else { return };
        let parts = note_doc::parts(&text);
        let same = |piece: &Piece, cx: &App| parts.iter().any(|(part, markdown)| *part == piece.part && piece.field.read(cx).write(markdown) == *markdown);
        self.stamp = stamp(&self.path);
        // Somebody types at the very place that changed. Saving puts both together, as long as `base` stays what it is.
        self.behind = self.pieces.iter().any(|piece| piece.field.focus_handle(cx).contains_focused(window, cx) && !same(piece, cx));
        if self.behind {
            return;
        }
        let mut old = std::mem::take(&mut self.pieces);
        for (part, markdown) in parts {
            if let Some(at) = old.iter().position(|piece| piece.part == part) {
                let mut piece = old.swap_remove(at);
                if piece.field.read(cx).write(&markdown) != markdown {
                    piece.field.update(cx, |field, cx| field.show(&markdown, window, cx));
                }
                piece.before = markdown;
                self.pieces.push(piece);
                continue;
            }
            let (label, hint) = match part {
                Part::Summary => (t("Edit the summary", "Zusammenfassung bearbeiten"), ""),
                Part::MyNotes => (t("Edit my notes", "Meine Notizen bearbeiten"), t("Write down what matters to you …", "Schreib auf, was dir wichtig ist …")),
                Part::Own(_) => (t("Edit the section", "Abschnitt bearbeiten"), ""),
            };
            let field = cx.new(|cx| RichField::new(&markdown, label, hint, window, cx));
            let sub = cx.subscribe_in(&field, window, |this, field, ev, window, cx| {
                if matches!(ev, FieldEvent::Changed) {
                    this.edited(cx);
                }
                // Where the cursor is now is known once it has been drawn.
                let field = field.downgrade();
                cx.on_next_frame(window, move |_, window, cx| {
                    cx.on_next_frame(window, move |this, window, cx| {
                        if let Some(field) = field.upgrade() {
                            this.keep_in_sight(&field, window, cx);
                        }
                    });
                    cx.notify();
                });
            });
            self.pieces.push(Piece { part, field, before: markdown, _sub: sub });
        }
        self.active = self.active.min(self.pieces.len().saturating_sub(1));
        self.origin = text.clone();
        self.base = text;
        self.reload_keeping_place(cx);
    }

    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.pieces.iter().any(|piece| piece.field.focus_handle(cx).contains_focused(window, cx))
    }

    /// Scrolls the page when the cursor leaves it.
    fn keep_in_sight(&mut self, field: &Entity<RichField>, window: &mut Window, cx: &mut Context<Self>) {
        let (page, Some(cursor)) = (self.list.viewport_bounds(), field.read(cx).cursor(cx)) else { return };
        if !field.focus_handle(cx).contains_focused(window, cx) || page.size.height < px(80.) {
            return;
        }
        let room = px(24.);
        let by = if cursor.bottom() + room > page.bottom() {
            cursor.bottom() + room - page.bottom()
        } else if cursor.top() - room < page.top() {
            cursor.top() - room - page.top()
        } else {
            return;
        };
        self.list.scroll_by(by);
        cx.notify();
    }

    /// The note with what stands in the pieces now.
    fn typed(&self, cx: &App) -> String {
        let new = self.pieces.iter().filter_map(|piece| {
            let markdown = piece.field.read(cx).write(&piece.before);
            (markdown != piece.before).then_some((piece.part, markdown))
        });
        note_doc::with_parts(&self.origin, &new.collect::<Vec<_>>())
    }

    /// Does something to the piece with the cursor, for a button above the page.
    fn on_piece(&mut self, window: &mut Window, cx: &mut Context<Self>, change: impl FnOnce(&mut RichField, &mut Window, &mut Context<RichField>)) {
        if let Some(piece) = self.pieces.get(self.active) {
            piece.field.update(cx, |field, cx| change(field, window, cx));
            piece.field.focus_handle(cx).focus(window, cx);
        }
    }

    /// The buttons while the note is edited, and whether everything is saved.
    fn edit_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let field = self.pieces.get(self.active).map(|piece| piece.field.read(cx));
        let (heading, bold, sign) = field.map_or((false, false, None), |field| (field.is_heading(cx), field.is_bold(cx), field.list_sign(cx)));
        let button = |id: &'static str, icon: Lucide, text: &'static str, on: bool| Button::new(id).ghost().small().icon(Icon::new(icon)).toggled(on).tooltip(text).accessibility_label(text);
        column(
            h_flex()
                .pb_2()
                .gap_1()
                .items_center()
                .child(button("edit-heading", Lucide::Heading, t("Heading", "Überschrift"), heading).on_click(cx.listener(|this, _, window, cx| this.on_piece(window, cx, |field, window, cx| field.heading(window, cx)))))
                .child(button("edit-bold", Lucide::Bold, if cfg!(target_os = "macos") { t("Bold (⌘B)", "Fett (⌘B)") } else { t("Bold (Ctrl+B)", "Fett (Strg+B)") }, bold).on_click(cx.listener(|this, _, window, cx| this.on_piece(window, cx, |field, window, cx| field.bold(window, cx)))))
                .child(button("edit-list", Lucide::List, t("List", "Liste"), sign == Some(BULLET)).on_click(cx.listener(|this, _, window, cx| this.on_piece(window, cx, |field, window, cx| field.list(BULLET, window, cx)))))
                .child(button("edit-task", Lucide::ListTodo, t("Task", "Aufgabe"), matches!(sign, Some(TODO | DONE))).on_click(cx.listener(|this, _, window, cx| this.on_piece(window, cx, |field, window, cx| field.list(TODO, window, cx)))))
                .child(div().flex_1())
                .child(muted(if self.saved { t("Saved", "Gespeichert") } else { t("Not saved", "Nicht gespeichert") }, cx).text_xs()),
        )
    }

    /// A piece as a card like the ones one reads, with an edge that says one can write in it.
    fn piece(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(piece) = self.pieces.get(i) else { return div() };
        let heading = match piece.part {
            Part::Summary => Some(t("Summary", "Zusammenfassung")),
            Part::MyNotes => Some(t("My notes", "Meine Notizen")),
            // Its heading is part of the text.
            Part::Own(_) => None,
        };
        let here = piece.field.focus_handle(cx).contains_focused(window, cx);
        let focus = piece.field.focus_handle(cx);
        div().child(
            v_flex()
                .id(("piece", i))
                .gap_2()
                .px(px(20.))
                .py(px(16.))
                .my_2()
                .rounded(px(12.))
                .border_1()
                .border_color(if here { Brand::field_edge(cx) } else { cx.theme().input })
                .bg(cx.theme().group_box)
                .cursor_text()
                // Also beside the words, a click means the text.
                .on_click(move |_, window, cx| {
                    if !focus.contains_focused(window, cx) {
                        focus.focus(window, cx);
                    }
                })
                .when_some(heading, |el, heading| el.child(Label::new(heading).text_size(scaled(17.)).line_height(scaled(24.)).font_semibold()))
                .child(piece.field.clone()),
        )
    }

    /// Typing: saved a moment after the last key.
    fn edited(&mut self, cx: &mut Context<Self>) {
        self.saved = false;
        self.save_gen += 1;
        let serial = self.save_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(800)).await;
            let _ = this.update(cx, |this, cx| {
                if this.save_gen == serial {
                    this.save(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saved {
            return;
        }
        self.save_typed(cx);
        app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
        cx.notify();
    }

    /// Writes the editor's text into the note, without touching the list: also used while everything closes.
    fn save_typed(&mut self, cx: &mut App) {
        if self.saved || self.mode != Mode::Edit {
            return;
        }
        let new = self.typed(cx);
        let base = self.base.clone();
        let head = note::frontmatter(&base).len();
        // "Select all" and one key empties a note, and leaving the editor ends "undo".
        if !self.binned && (new.len().saturating_sub(head)) * 2 < base.len() - head {
            self.binned = true;
            match bin_copy(&self.path, &base) {
                Ok(()) => toast(cx, Tone::Info, super::in_bin("A lot was deleted. The note as it was before is in the {}.", "Hier wurde viel gelöscht. Die Notiz von vorher liegt im Papierkorb.").to_string()),
                Err(e) => log::warn!("the note as it was could not be put into the bin: {e:#}"),
            }
        }
        // A summary may have arrived while the user typed: both changes go in when they touch different places.
        // `base` stays what the editor shows plus its saved typing, so the next save merges against that again.
        let (mut merged, mut alone) = (false, false);
        let result = note::update(&self.path, |cur| match note_doc::merge(&base, &new, cur) {
            Some(both) => {
                (merged, alone) = (true, cur == base || cur == new);
                both
            }
            None => cur.to_string(),
        });
        match result {
            Ok(_) if merged => {
                self.base = new;
                // Nobody else had a hand in it: the page knows what the file says.
                if alone {
                    self.stamp = stamp(&self.path);
                }
                self.saved = true;
                if let Some(file) = self.beside.take() {
                    let _ = std::fs::remove_file(file);
                }
                self.say(&t("Saved", "Gespeichert"));
            }
            Ok(_) => {
                // Typed at the very place that changed: the text is kept beside the note, never dropped.
                let text = match self.keep_beside(&new) {
                    Some(file) => format!("{} {}", t("The note changed at the same place meanwhile. Your text is in", "Die Notiz hat sich an derselben Stelle geändert. Dein Text liegt in"), file.display()),
                    None => t("The note changed in the meantime. Your text was not saved.", "Die Notiz hat sich inzwischen geändert. Dein Text wurde nicht gespeichert.").to_string(),
                };
                toast(cx, Tone::Warning, text);
            }
            // Open in Word, the disk full, the folder gone: the text must survive leaving the note.
            Err(e) => {
                let text = match self.keep_beside(&new) {
                    Some(file) => format!("{e:#} {} {}", t("Your text is in", "Dein Text liegt in"), file.display()),
                    None => format!("{e:#}"),
                };
                toast(cx, Tone::Error, text);
            }
        }
    }

    /// Keeps typed text that cannot go into the note: beside it, or in the data folder when its own folder takes nothing.
    /// One file per editing, never over one from before.
    fn keep_beside(&mut self, text: &str) -> Option<PathBuf> {
        let name = self.path.with_extension(t("unsaved.txt", "nicht gespeichert.txt"));
        let fallback = noforgetti_core::paths::data_dir().join("unsaved").join(name.file_name()?);
        let new = |file: PathBuf| note::unique(file);
        for file in self.beside.take().into_iter().chain([new(name), new(fallback)]) {
            let _ = file.parent().map(std::fs::create_dir_all);
            if std::fs::write(&file, text).is_ok() {
                self.beside = Some(file.clone());
                return Some(file);
            }
        }
        None
    }
}

/// When a file was changed last, and its size.
fn stamp(path: &std::path::Path) -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Puts a copy of the note, as it was, into the bin.
fn bin_copy(path: &std::path::Path, text: &str) -> anyhow::Result<()> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let copy = note::unique(path.with_file_name(format!("{name} ({}).md", t("before", "vorher"))));
    std::fs::write(&copy, text)?;
    note::to_bin(&copy).inspect_err(|_| {
        let _ = std::fs::remove_file(&copy);
    })
}

#[derive(Clone, Copy, PartialEq)]
enum ExportKind {
    Word,
    Interview,
    Pdf,
    Srt,
    Vtt,
    /// What was recorded, both sides in one file.
    Audio,
}

impl ExportKind {
    fn extension(self) -> &'static str {
        match self {
            ExportKind::Word | ExportKind::Interview => "docx",
            ExportKind::Pdf => "pdf",
            ExportKind::Srt => "srt",
            ExportKind::Vtt => "vtt",
            ExportKind::Audio => "wav",
        }
    }
}

pub fn toast(cx: &mut App, tone: Tone, text: String) {
    app::model(cx).update(cx, |m, cx| {
        m.say(tone, text);
        cx.notify();
    });
}

impl Model {
    /// Opens a note; `at` is the second to show first (a source in "Fragen"), if any.
    pub fn open_note_at(&mut self, path: PathBuf, back: Route, at: Option<f64>, cx: &mut Context<Self>) {
        self.note_opened += 1;
        self.note_seek = at;
        self.route = Route::Note { path, back: Box::new(back) };
        cx.notify();
    }
}

// ---- Drawing -----------------------------------------------------------------------------------------------------

impl Render for NoteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_slider(window, cx);
        let back = self.back_route(cx);
        let back_label = match back {
            Route::Ask => t("Ask", "Fragen"),
            Route::Live => "Live",
            _ => t("Conversations", "Gespräche"),
        };
        let view = cx.entity();
        let editing = self.mode == Mode::Edit;
        let can_edit = self.text.is_some();
        let top = h_flex()
            .w_full()
            .px_6()
            .pt_4()
            .pb_2()
            .items_center()
            .justify_between()
            .child(
                Button::new("note-back")
                    .ghost()
                    .icon(IconName::ChevronLeft)
                    .label(back_label)
                    .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.back(cx))),
            )
            .when(can_edit, |el| {
                let read = super::segment(Button::new("mode-read").label(t("Read", "Lesen")), !editing, cx).on_click(cx.listener(|this, _, window, cx| this.set_mode(Mode::Read, window, cx)));
                let edit = super::segment(Button::new("mode-edit").label(t("Edit", "Bearbeiten")), editing, cx).on_click(cx.listener(|this, _, window, cx| this.set_mode(Mode::Edit, window, cx)));
                el.child(super::segments([read, edit], cx))
            });

        let bar = if editing {
            // The buttons belong to the piece somebody writes in.
            if let Some(at) = self.pieces.iter().position(|piece| piece.field.focus_handle(cx).contains_focused(window, cx)) {
                self.active = at;
            }
            Some(self.edit_bar(cx))
        } else {
            None
        };
        let rows_view = view.clone();
        let page = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(list(self.list.clone(), move |ix, window, cx| rows_view.update(cx, |this, cx| this.row(ix, window, cx))).size_full());

        v_flex()
            .id("note-view")
            .key_context("Note")
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.key(ev, window, cx)))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| this.open_find(window, cx)))
            .child(top)
            .when(self.finding && !editing, |el| el.child(self.find_bar(cx)))
            .children(bar)
            .children(self.misheard_bar(cx))
            .child(page)
            .child(self.player_bar(cx))
            .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("note-live", self.announce.clone())))
    }
}

impl NoteView {
    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let plain = !k.modifiers.control && !k.modifiers.alt && !k.modifiers.platform;
        // Space on a focused button presses the button, it does not start the player as well.
        let on_control = window.focused(cx).is_some_and(|f| f != self.focus && f.tab_stop);
        // A page is what one sees, less a line or two to keep the place.
        let page = (f32::from(self.list.viewport_bounds().size.height) - 60.).max(60.);
        match k.key.as_str() {
            "escape" if self.renaming => {
                self.renaming = false;
                self.focus.focus(window, cx);
                cx.notify();
            }
            "escape" if self.line.is_some() => self.finish_line(false, window, cx),
            // While typing, too.
            // On the Mac the space bar with Control changes the keyboard's language.
            "space" if k.modifiers.control && !cfg!(target_os = "macos") => self.toggle_play(cx),
            "p" if k.modifiers.platform && cfg!(target_os = "macos") => self.toggle_play(cx),
            "escape" if self.finding => self.close_find(window, cx),
            "escape" if self.mode == Mode::Edit => self.set_mode(Mode::Read, window, cx),
            "b" if self.mode == Mode::Edit && self.line.is_none() && !self.renaming && (k.modifiers.control || k.modifiers.platform) && !k.modifiers.alt => self.on_piece(window, cx, |field, window, cx| field.bold(window, cx)),
            "escape" => app::model(cx).update(cx, |m, cx| m.back(cx)),
            _ if self.finding && self.find_input.focus_handle(cx).is_focused(window) => {}
            _ if self.renaming || self.line.is_some() || (self.mode == Mode::Edit) && !((k.modifiers.control || k.modifiers.platform) && k.key == "e") => {}
            "enter" if plain && !on_control && self.current.is_some() => {
                let i = self.current.unwrap_or_default();
                let at = self.word().and_then(|word| note_doc::word(self.said(i), word)).map_or(0, |word| word.start);
                self.edit_line(i, at, window, cx);
                // The Enter that opens the field is not also typed into it.
                cx.stop_propagation();
            }
            "z" if (k.modifiers.control || k.modifiers.platform) && !k.modifiers.shift => self.undo(cx),
            "space" if plain && !on_control => self.toggle_play(cx),
            "left" if plain && !on_control => self.nudge(-5.0, cx),
            "right" if plain && !on_control => self.nudge(5.0, cx),
            "up" if plain => self.scroll(-60., cx),
            "down" if plain => self.scroll(60., cx),
            "pageup" if plain => self.scroll(-page, cx),
            "pagedown" if plain => self.scroll(page, cx),
            "home" if plain => self.scroll(-f32::MAX / 4., cx),
            "end" if plain => {
                self.list.scroll_to_end();
                cx.notify();
            }
            "f2" => self.start_rename(window, cx),
            "delete" => self.confirm_delete(window, cx),
            "backspace" if k.modifiers.platform => self.confirm_delete(window, cx),
            "e" if k.modifiers.control || k.modifiers.platform => {
                let to = if self.mode == Mode::Read { Mode::Edit } else { Mode::Read };
                self.set_mode(to, window, cx);
            }
            _ => {}
        }
    }

    /// The words of line `i`.
    fn said(&self, i: usize) -> &str {
        if let Some(Item::Turn(turn)) = self.doc.items.get(i) { &turn.text } else { "" }
    }

    /// The slider follows the player (and knows how long the audio is) unless the user is dragging it.
    fn sync_slider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pos = self.now().unwrap_or(0.0) as f32;
        let len = self.player.as_ref().map(|p| p.length()).filter(|len| *len > 0.0).unwrap_or_else(|| self.lengths.iter().sum()) as f32;
        if self.dragging {
            return;
        }
        self.slider.update(cx, |s, cx| {
            if len > 0.0 && (s.max_value() - len).abs() > 0.5 {
                s.set_max(len, window, cx);
            }
            if (s.value().end() - pos).abs() > 0.4 {
                s.set_value(pos, window, cx);
            }
        });
    }

    fn nudge(&mut self, delta: f64, cx: &mut Context<Self>) {
        if let Some(p) = &self.player {
            let to = (p.position() + delta).clamp(0.0, p.length().max(1.0));
            self.seek(to, cx);
        }
    }

    fn scroll(&mut self, by: f32, cx: &mut Context<Self>) {
        self.list.scroll_by(px(by));
        cx.notify();
    }

    fn row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(ix).copied() else { return div().into_any_element() };
        match row {
            Row::Title => column(self.title_block(window, cx)),
            Row::Tools => column(self.tools(cx)),
            Row::Missing => column(self.missing(cx)),
            Row::Notice => column(self.notice(cx)),
            Row::Suggestion(i) => column(self.suggestion(i, cx)),
            Row::Summary => column(self.summary_card(cx)),
            Row::Translation => column(self.translation_card(cx)),
            Row::Shares => column(self.shares(cx)),
            Row::MyNotes => column(self.card(t("My notes", "Meine Notizen"), None, self.doc.my_notes.clone().unwrap_or_default(), Some(Part::MyNotes), "my-notes", cx)),
            Row::Field(i) => column(self.piece(i, window, cx)),
            Row::Own(i) => {
                let (heading, text) = &self.doc.own[i];
                let heading = if heading.is_empty() { t("Added", "Ergänzt") } else { heading };
                column(self.card(heading, None, text.trim().to_string(), Some(Part::Own(i)), &format!("own-{i}"), cx))
            }
            Row::TranscriptHead => column(self.transcript_head(cx)),
            Row::Empty => column(muted(t("No speech was detected in this recording.", "In dieser Aufnahme wurde keine Sprache erkannt."), cx)),
            // Named per line: with one name for all of them a screen reader would read only the first line of the call.
            Row::Item(i) => column(div().id(("line", i)).child(self.item(i, cx))),
            Row::End => div().h(px(24.)).into_any_element(),
        }
    }

    fn title_block(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let entry = self.entry.clone();
        let meta = entry.as_ref().map(|e| meta_line(e)).unwrap_or_default();
        let title = if self.renaming {
            Input::new(&self.title_input).field(cx).aria_label(t("Title", "Titel")).into_any_element()
        } else if self.text.is_some() {
            div()
                .id("note-title")
                .cursor_pointer()
                .rounded_md()
                .px_1()
                .mx(px(-4.))
                .hover(|s| s.bg(cx.theme().list_hover))
                .tooltip(|window, cx| Tooltip::new(t("Click to rename", "Klicken zum Umbenennen")).build(window, cx))
                .on_click(cx.listener(|this, _, window, cx| this.start_rename(window, cx)))
                .child(Label::new(self.title.clone()).text_size(scaled(22.)).line_height(scaled(30.)).font_semibold())
                .into_any_element()
        } else {
            Label::new(self.title.clone()).text_size(scaled(22.)).line_height(scaled(30.)).font_semibold().into_any_element()
        };
        v_flex()
            .gap(px(6.))
            .pt_2()
            .child(title)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(muted(meta, cx))
                    .when(self.text.is_some() && !self.renaming, |el| {
                        let project = self.text.as_deref().and_then(noforgetti_core::project::of);
                        el.child(super::project::note_button(&self.path, &self.title, project))
                    })
                    .when(entry.as_ref().is_some_and(|e| e.recovered), |el| el.child(super::badge(t("Recovered", "Wiederhergestellt"), cx))),
            )
    }

    fn missing(&self, cx: &mut Context<Self>) -> Div {
        let path = self.path.clone();
        v_flex()
            .gap_3()
            .py_4()
            .child(Label::new(t("The note could not be read", "Die Notiz ließ sich nicht lesen")).font_semibold())
            .child(muted(t("The file was moved or deleted. The folder shows what is still there.", "Die Datei wurde verschoben oder gelöscht. Im Ordner siehst du, was noch da ist."), cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(Button::new("show-folder").primary().label(super::show_in_folder_label()).on_click({
                        let path = path.clone();
                        move |_, _, cx| show_in_folder(&path, cx)
                    }))
                    .child(Button::new("remove-note").outline().label(t("Remove from the list", "Aus der Liste entfernen")).on_click(|_, _, cx| {
                        app::model(cx).update(cx, |m, cx| {
                            m.refresh_history(cx);
                            m.back(cx);
                        })
                    })),
            )
    }

    /// The tools line: the main action on the left, four icons on the right.
    fn tools(&mut self, cx: &mut Context<Self>) -> Div {
        let view = cx.entity();
        let running = matches!(self.summary, SummaryJob::Running { .. });
        let has_summary = self.doc.summary.is_some();
        let main: AnyElement = if running {
            Button::new("summarise").primary().loading(true).disabled(true).label(t("Summarising …", "Fasse zusammen …")).into_any_element()
        } else if has_summary {
            let text = self.doc.summary.clone().unwrap_or_default();
            let copied = self.copied == Some("summary");
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("copy-summary")
                        .primary()
                        .icon(if copied { IconName::Check } else { IconName::Copy })
                        .label(if copied { t("Copied", "Kopiert") } else { t("Copy summary", "Zusammenfassung kopieren") })
                        .on_click(cx.listener(move |this, _, _, cx| this.copy("summary", evidence::without_times(&text), cx))),
                )
                // Without the words of the call there is nothing to summarise again.
                .when(self.has_words(), |el| el.child(self.again_menu(view.clone(), cx)))
                .when(self.other_summary.is_some(), |el| {
                    el.child(
                        Button::new("other-summary")
                            .ghost()
                            .label(t("Other version", "Andere Fassung"))
                            .tooltip(t("Switch between the summary before and after", "Zwischen der Zusammenfassung davor und danach wechseln"))
                            .on_click(cx.listener(|this, _, _, cx| this.swap_summary(cx))),
                    )
                })
                .into_any_element()
        } else if !self.has_words() {
            muted(t("Nothing was said in this conversation.", "In diesem Gespräch wurde nichts gesagt."), cx).into_any_element()
        } else {
            Button::new("summarise")
                .primary()
                .when(self.coming, |b| b.disabled(true).loading(true).label(t("Being summarised …", "Wird zusammengefasst …")))
                .when(!self.coming, |b| b.label(t("Summarise", "Zusammenfassen")))
                .on_click(cx.listener(|this, _, _, cx| this.summarise(None, false, cx)))
                .into_any_element()
        };

        let icons = h_flex()
            .gap_1()
            .child({
                let view = view.clone();
                Button::new("translate")
                    .ghost()
                    .icon(Lucide::Languages)
                    .accessibility_label(t("Translate: choose a language", "Übersetzen: Sprache wählen"))
                    .tooltip(t("Translate", "Übersetzen"))
                    .dropdown_menu(move |menu, _, _| {
                        let mut menu = menu.scrollable(true);
                        for (code, _, native) in translate::LANGUAGES {
                            let view = view.clone();
                            menu = menu.item(PopupMenuItem::new(native).on_click(move |_, _, cx| view.update(cx, |this, cx| this.translate(code, native, cx))));
                        }
                        menu
                    })
            })
            .child({
                let view = view.clone();
                let sound = matches!(self.audio, Audio::Ready(_));
                Button::new("export")
                    .ghost()
                    .icon(Lucide::Download)
                    .accessibility_label(t("Export", "Exportieren"))
                    .tooltip(t("Export", "Exportieren"))
                    .dropdown_menu(move |menu, _, _| {
                        let mut entries = vec![
                            (ExportKind::Word, Lucide::FileText, t("Word document (.docx)", "Word-Dokument (.docx)")),
                            (ExportKind::Pdf, Lucide::FileText, t("PDF document (.pdf)", "PDF-Dokument (.pdf)")),
                            (ExportKind::Interview, Lucide::Quote, t("Interview transcript, for MAXQDA and others (.docx)", "Interview-Transkript, etwa für MAXQDA (.docx)")),
                            (ExportKind::Srt, Lucide::Captions, t("Subtitles (.srt)", "Untertitel (.srt)")),
                            (ExportKind::Vtt, Lucide::Captions, t("Subtitles (.vtt)", "Untertitel (.vtt)")),
                        ];
                        if sound {
                            entries.push((ExportKind::Audio, Lucide::AudioLines, t("Recording (.wav)", "Aufnahme (.wav)")));
                        }
                        entries.into_iter().fold(menu, |menu, (kind, icon, label)| {
                            let view = view.clone();
                            menu.item(entry(icon, label).on_click(move |_, _, cx| view.update(cx, |this, cx| this.export(kind, cx))))
                        })
                    })
            })
            .child({
                let view = view.clone();
                let path = self.path.clone();
                // Only while the audio is still kept.
                let again = matches!(self.audio, Audio::Ready(_));
                let transcript = self.has_words();
                Button::new("more")
                    .ghost()
                    .icon(IconName::Ellipsis)
                    .accessibility_label(t("More", "Mehr"))
                    .tooltip(t("More", "Mehr"))
                    .dropdown_menu(move |menu, _, _| {
                        let (v1, v2, v3, v4, v5, v6) = (view.clone(), view.clone(), view.clone(), view.clone(), view.clone(), view.clone());
                        let (p1, p2, p3) = (path.clone(), path.clone(), path.clone());
                        let menu = if transcript {
                            menu.item(entry(IconName::Copy, t("Copy transcript", "Transkript kopieren")).on_click(move |_, _, cx| v5.update(cx, |this, cx| this.copy_transcript(cx))))
                                .item(entry(IconName::Search, t("Search the transcript", "Transkript durchsuchen")).on_click(move |_, window, cx| v4.update(cx, |this, cx| this.open_find(window, cx))))
                                .item(entry(Lucide::MessageCircleQuestionMark, t("Ask about this conversation", "Dieses Gespräch fragen")).on_click(move |_, _, cx| {
                                    let (path, title) = (p3.clone(), v6.read(cx).title.clone());
                                    app::model(cx).update(cx, |m, cx| m.ask_about(path, title, cx))
                                }))
                                .item(PopupMenuItem::separator())
                        } else {
                            menu
                        };
                        let menu = menu.item(entry(Lucide::Pencil, t("Rename", "Umbenennen")).on_click(move |_, window, cx| v1.update(cx, |this, cx| this.start_rename(window, cx))));
                        let menu = if again {
                            menu.item(entry(IconName::RefreshCw, t("Transcribe again", "Neu transkribieren")).on_click(move |_, window, cx| v3.update(cx, |this, cx| this.confirm_transcribe_again(window, cx))))
                        } else {
                            menu
                        };
                        menu.item(entry(IconName::ExternalLink, t("Open in another app", "In anderem Programm öffnen")).on_click(move |_, _, cx| cx.open_with_system(&p1)))
                            .item(entry(IconName::FolderOpen, super::show_in_folder_label()).on_click(move |_, _, cx| show_in_folder(&p2, cx)))
                            .item(PopupMenuItem::separator())
                            .item(entry_danger(Lucide::Trash, t("Delete", "Löschen")).on_click(move |_, window, cx| v2.update(cx, |this, cx| this.confirm_delete(window, cx))))
                    })
            });
        h_flex().w_full().py(px(12.)).gap_3().items_center().justify_between().flex_wrap().child(main).child(icons)
    }

    fn copy_transcript(&mut self, cx: &mut Context<Self>) {
        let transcript = self.text.as_deref().map(noforgetti_core::history::transcript_text).unwrap_or_default();
        self.copy("transcript", transcript, cx);
    }

    /// Whether the note holds words of the call: nothing may have been said, or they were deleted after a while.
    fn has_words(&self) -> bool {
        self.doc.items.iter().any(|item| matches!(item, Item::Turn(_)))
    }

    /// "Transkript", and beside it what one does with it.
    fn transcript_head(&self, cx: &mut Context<Self>) -> Div {
        let copied = self.copied == Some("transcript");
        if !self.has_words() {
            return h_flex().pt_4().pb_1().child(Label::new(t("Transcript", "Transkript")).text_size(scaled(17.)).line_height(scaled(24.)).font_semibold());
        }
        h_flex()
            .pt_4()
            .pb_1()
            .gap_1()
            .items_center()
            .child(Label::new(t("Transcript", "Transkript")).flex_1().text_size(scaled(17.)).line_height(scaled(24.)).font_semibold())
            .child(
                Button::new("find-transcript")
                    .ghost()
                    .small()
                    .icon(IconName::Search)
                    .accessibility_label(t("Search the transcript", "Transkript durchsuchen"))
                    .tooltip(t("Search the transcript", "Transkript durchsuchen"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_find(window, cx))),
            )
            .child(
                Button::new("copy-transcript")
                    .ghost()
                    .small()
                    .icon(if copied { IconName::Check } else { IconName::Copy })
                    .accessibility_label(t("Copy transcript", "Transkript kopieren"))
                    .tooltip(t("Copy transcript", "Transkript kopieren"))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_transcript(cx))),
            )
    }

    /// "Neu zusammenfassen" with the choice of template.
    fn again_menu(&self, view: Entity<NoteView>, cx: &App) -> impl IntoElement {
        let _ = cx;
        let german = note::is_german(self.text.as_deref().unwrap_or(""));
        let all = templates::all(&templates::load_custom(), german);
        let v2 = view.clone();
        gpui_kit::component::button::DropdownButton::new("summarise-again")
            .outline()
            .button(Button::new("summarise-again-main").label(t("Summarise again", "Neu zusammenfassen")).on_click(move |_, _, cx| v2.update(cx, |this, cx| this.summarise(None, false, cx))))
            .menu_accessibility_label(t("Choose a template", "Vorlage wählen"))
            .dropdown_menu(move |mut menu, _, _| {
                for template in &all {
                    let (view, id) = (view.clone(), template.id.clone());
                    menu = menu.item(PopupMenuItem::new(template.name.clone()).on_click(move |_, _, cx| {
                        let id = id.clone();
                        view.update(cx, |this, cx| this.summarise(Some(id), false, cx))
                    }));
                }
                menu
            })
    }

    fn notice(&self, cx: &mut Context<Self>) -> Div {
        let SummaryJob::Failed { message, not_set_up } = &self.summary else { return div() };
        let danger = cx.theme().danger;
        let on_computer = noforgetti_core::summary::local::supported() && summary::provider(&app::model(cx).read(cx).config) != summary::Provider::Local;
        v_flex()
            .gap_2()
            .p_3()
            .rounded(px(12.))
            .border_1()
            .border_color(danger)
            .child(h_flex().gap_2().items_center().child(Icon::new(IconName::TriangleAlert).small().text_color(danger)).child(Label::new(t("The summary did not work", "Die Zusammenfassung hat nicht geklappt")).font_semibold()))
            .child(muted(format!("{message}{} {}", if message.ends_with(['.', '!', '?']) { "" } else { "." }, t("The note is unchanged.", "Die Notiz ist unverändert.")), cx))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(if *not_set_up {
                        Button::new("notice-setup")
                            .primary()
                            .label(t("Set up", "Einrichten"))
                            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(app::Section::Summary, cx)))
                    } else {
                        Button::new("notice-retry").primary().label(t("Try again", "Erneut versuchen")).on_click(cx.listener(|this, _, _, cx| this.summarise(None, false, cx)))
                    })
                    .when(on_computer && !*not_set_up, |el| {
                        el.child(
                            Button::new("notice-local")
                                .outline()
                                .label(t("Summarise on this computer", "Auf diesem Rechner zusammenfassen"))
                                .on_click(cx.listener(|this, _, _, cx| this.summarise(None, true, cx))),
                        )
                    }),
            )
    }

    fn suggestion(&self, i: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let (label, name) = self.suggestions.get(i).cloned().unwrap_or_default();
        h_flex()
            .id(("suggestion", i))
            .gap_3()
            .py_1()
            .items_center()
            .flex_wrap()
            .child(
                h_flex()
                    .min_w_0()
                    .gap_3()
                    .child(Icon::new(IconName::Info).small().flex_none().text_color(cx.theme().muted_foreground))
                    .child(div().min_w_0().child(t("Is “{0}” perhaps {1}? It sounds like it from the call.", "Ist „{0}“ vielleicht {1}? Das klingt im Gespräch so.").replace("{0}", &label).replace("{1}", &name))),
            )
            .child(
                Button::new(("take-name", i))
                    .small()
                    .primary()
                    .label(t("Use {}", "{} übernehmen").replace("{}", &name))
                    .on_click(cx.listener(move |this, _, _, cx| this.take_suggestion(i, cx))),
            )
            .child(Button::new(("drop-name", i)).small().ghost().label(t("No", "Nein")).on_click(cx.listener(move |this, _, _, cx| this.dismiss_suggestion(i, cx))))
    }

    /// The box of a task on the page was clicked.
    fn tick_task(&mut self, part: Part, marker: std::ops::Range<usize>, done: bool, shown: &str, cx: &mut Context<Self>) {
        let changed = self.change(
            |text| {
                let Some((_, old)) = note_doc::parts(text).into_iter().find(|(p, markdown)| *p == part && markdown.contains(shown)) else { return text.to_string() };
                let mut new = shown.to_string();
                if new.get(marker.clone()).is_none_or(|marker| !marker.starts_with('[')) {
                    return text.to_string();
                }
                new.replace_range(marker, if done { "[x]" } else { "[ ]" });
                note_doc::with_parts(text, &[(part, old.replacen(shown, &new, 1))])
            },
            cx,
        );
        if changed {
            self.reload_keeping_place(cx);
        }
    }

    /// A card with a heading and Markdown below it.
    fn card(&self, heading: &str, mark: Option<String>, markdown: String, part: Option<Part>, id: &str, cx: &mut Context<Self>) -> Div {
        let (view, clicked, shown) = (cx.entity().downgrade(), cx.entity().downgrade(), markdown.clone());
        // Every point of a summary leads to the place where it was said.
        let markdown = if part == Some(Part::Summary) { evidence::with_links(&markdown) } else { markdown };
        let linked = markdown.clone();
        v_flex()
            .gap_2()
            .px(px(20.))
            .py(px(16.))
            .my_2()
            .rounded(px(12.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().group_box)
            .child(
                h_flex()
                    // Named per card: summary and own notes can both be there, and a screen reader needs to tell them apart.
                    .id(SharedString::from(format!("{id}-heading")))
                    .gap_2()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .child(Label::new(heading.to_string()).text_size(scaled(17.)).line_height(scaled(24.)).font_semibold())
                    .when_some(mark, |el, m| el.child(muted(m, cx).text_xs())),
            )
            .child(super::markdown(format!("{id}-{}", self.path.display()), markdown).selectable(true).when_some(part, |text, part| {
                text.on_task_toggle(move |ev, _, cx| {
                    let Some(marker) = evidence::without_links(&shown, &linked, ev.marker_range()) else { return };
                    let _ = view.update(cx, |this, cx| this.tick_task(part, marker, ev.checked(), &shown, cx));
                })
                .on_link_click(move |url, event, _, cx| match evidence::place_of(url) {
                    Some(seconds) => {
                        let _ = clicked.update(cx, |this, cx| this.show_place(seconds, cx));
                    }
                    None => super::open_link(url, event, cx),
                })
            }))
    }

    fn summary_card(&mut self, cx: &mut Context<Self>) -> Div {
        match &self.summary {
            SummaryJob::Running { status, text, .. } => {
                let status = status.clone();
                let text = text.clone();
                v_flex()
                    .gap_2()
                    .p_4()
                    .my_2()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().group_box)
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .justify_between()
                            .child(Label::new(t("Summary", "Zusammenfassung")).font_semibold())
                            .child(Button::new("cancel-summary").small().ghost().label(t("Cancel", "Abbrechen")).on_click(cx.listener(|this, _, _, cx| this.cancel_summary(cx)))),
                    )
                    .child(muted(status, cx))
                    .when(text.is_empty(), |el| el.child(placeholder_lines(cx)))
                    .when(!text.is_empty(), |el| el.child(super::markdown(format!("stream-{}", self.path.display()), text)))
            }
            _ => {
                let model = self.doc.ai_model.clone();
                let mark = match model {
                    Some(m) => format!("{} · {m}", t("AI-generated", "KI-erstellt")),
                    None => t("AI-generated", "KI-erstellt").to_string(),
                };
                let card = self.card(t("Summary", "Zusammenfassung"), Some(mark), self.doc.summary.clone().unwrap_or_default(), Some(Part::Summary), "summary", cx);
                card.when(self.old_speakers, |el| {
                    el.child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .flex_wrap()
                            .child(muted(t("The speakers have changed since this was written.", "Die Sprecher haben sich seitdem geändert."), cx))
                            .child(Button::new("summary-new-speakers").small().outline().label(t("Summarise again", "Neu zusammenfassen")).on_click(cx.listener(|this, _, _, cx| this.summarise(None, false, cx)))),
                    )
                })
            }
        }
    }

    fn translation_card(&mut self, cx: &mut Context<Self>) -> Div {
        let heading = |language: &str| format!("{} · {language}", t("Translation", "Übersetzung"));
        match &self.translation {
            Translation::Running { status, cancel } => {
                let cancel = cancel.clone();
                v_flex()
                    .gap_2()
                    .p_4()
                    .my_2()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().group_box)
                    .child(
                        h_flex()
                            .justify_between()
                            .child(Label::new(t("Translation", "Übersetzung")).font_semibold())
                            .child(Button::new("cancel-translation").small().ghost().label(t("Cancel", "Abbrechen")).on_click(cx.listener(move |this, _, _, cx| {
                                cancel.store(true, Ordering::Relaxed);
                                // What still comes belongs to no running translation and is left aside.
                                this.translation = Translation::None;
                                this.rebuild();
                                cx.notify();
                            }))),
                    )
                    .child(h_flex().gap_2().items_center().child(super::widgets::busy(cx)).child(muted(status.clone(), cx)))
                    .child(placeholder_lines(cx))
            }
            Translation::Done { language, text } => {
                let (h, text) = (heading(language), text.clone());
                let copy_text = text.clone();
                self.card(&h, Some(t("AI-generated", "KI-erstellt").to_string()), text, None, "translation", cx).child(
                    h_flex()
                        .gap_2()
                        .child(Button::new("copy-translation").small().outline().label(t("Copy", "Kopieren")).on_click(cx.listener(move |this, _, _, cx| this.copy("translation", copy_text.clone(), cx))))
                        .child(Button::new("close-translation").small().ghost().label(t("Close", "Schließen")).on_click(cx.listener(|this, _, _, cx| {
                            this.translation = Translation::None;
                            this.rebuild();
                            cx.notify();
                        }))),
                )
            }
            Translation::Failed(message) => v_flex()
                .gap_2()
                .p_3()
                .rounded(px(12.))
                .border_1()
                .border_color(cx.theme().danger)
                .child(Label::new(t("The translation did not work", "Die Übersetzung hat nicht geklappt")).font_semibold())
                .child(muted(message.clone(), cx))
                .child(Button::new("close-translation").small().ghost().label(t("Close", "Schließen")).on_click(cx.listener(|this, _, _, cx| {
                    this.translation = Translation::None;
                    this.rebuild();
                    cx.notify();
                }))),
            Translation::None => div(),
        }
    }

    fn shares(&self, cx: &mut Context<Self>) -> Div {
        // A colour of its own for each of them; a large round would fill lines with "0 %".
        let named = if self.doc.shares.len() > 6 { 5 } else { self.doc.shares.len() };
        v_flex()
            .gap_2()
            .py_2()
            .child(
                h_flex().w_full().h(px(8.)).rounded_full().overflow_hidden().gap(px(2.)).children(self.doc.shares.iter().enumerate().map(|(i, (_, share))| {
                    div().h_full().w(relative(*share)).bg(Brand::voice(i, cx))
                })),
            )
            .child(h_flex().gap_4().flex_wrap().children(self.doc.shares.iter().take(named).enumerate().map(|(i, (who, share))| {
                let (view, name) = (cx.entity(), who.clone());
                h_flex()
                    .id(("share", i))
                    .gap_1p5()
                    .items_center()
                    .child(div().size(px(8.)).rounded_full().bg(Brand::voice(i, cx)))
                    .child(muted(format!("{who} {} %", (share * 100.0).round() as u32), cx))
                    // Whoever wants to give a voice its name looks here first.
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(t("Rename {}", "{} umbenennen").replace("{}", who))
                    .tooltip(|window, cx| Tooltip::new(t("Rename", "Umbenennen")).build(window, cx))
                    .on_click(move |_, window, cx| view.update(cx, |this, cx| this.name_dialog(name.clone(), None, window, cx)))
            })))
            .when(self.doc.shares.len() > named, |el| {
                let rest: f32 = self.doc.shares[named..].iter().map(|(_, share)| share).sum();
                el.child(muted(t("{n} others {p} %", "{n} weitere {p} %").replace("{n}", &(self.doc.shares.len() - named).to_string()).replace("{p}", &((rest * 100.0).round() as u32).to_string()), cx))
            })
    }

    /// One line of the transcript.
    fn item(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(item) = self.doc.items.get(i).cloned() else { return div().into_any_element() };
        let words = if self.finding { self.find_words(cx) } else { String::new() };
        let hit = self.finding && self.hits.get(self.hit) == Some(&i);
        match item {
            Item::Marker(text) => div().py_1().child(muted(text, cx)).into_any_element(),
            Item::Part(text) => div().pt_3().pb_1().child(Label::new(text).font_semibold().text_sm()).into_any_element(),
            Item::Turn(turn) => {
                let playable = matches!(self.audio, Audio::Ready(_));
                let current = self.current == Some(i);
                let (secs, who) = (turn.secs, turn.who.clone());
                let time: AnyElement = if playable {
                    Button::new(("time", i))
                        .ghost()
                        .xsmall()
                        .child(h_flex().w_full().justify_start().child(Label::new(turn.clock.clone()).text_sm().text_color(cx.theme().muted_foreground)))
                        .accessibility_label(format!("{} {}", t("Play from here", "Ab hier abspielen"), turn.clock))
                        .on_click(cx.listener(move |this, _, _, cx| this.play_from(secs, cx)))
                        .into_any_element()
                } else {
                    muted(turn.clock.clone(), cx).into_any_element()
                };
                let editing = self.line == Some(i);
                h_flex()
                    .group("line")
                    .w_full()
                    .gap_3()
                    .py_1p5()
                    .px_2()
                    .mx(px(-8.))
                    .rounded_md()
                    .items_start()
                    .when(current || hit, |el| el.bg(Brand::accent_soft(cx)))
                    .child(div().w(scaled(72.)).flex_none().child(time))
                    .child({
                        // Rename the speaker everywhere, or give only this line to another voice of the call (the
                        // separation put it with the wrong person).
                        let others: Vec<String> = self.doc.shares.iter().map(|(w, _)| w.clone()).filter(|w| *w != who).collect();
                        let (view, clock) = (cx.entity(), turn.stamp.clone());
                        div().w(scaled(120.)).flex_none().child(
                            Button::new(("who", i))
                                .ghost()
                                .xsmall()
                                .w_full()
                                .child(h_flex().w_full().justify_start().child(Label::new(turn.who.clone()).font_semibold().truncate()))
                                .tooltip(t("Change the speaker", "Sprecher ändern"))
                                .accessibility_label(t("Change speaker {} at {}", "Sprecher {} um {} ändern").replacen("{}", &turn.who, 1).replacen("{}", &turn.clock, 1))
                                .dropdown_menu(move |menu, _, _| {
                                    let (v, w) = (view.clone(), who.clone());
                                    let mut menu = menu.scrollable(true).item(
                                        PopupMenuItem::new(t("Rename everywhere…", "Überall umbenennen…")).on_click(move |_, window, cx| v.update(cx, |this, cx| this.name_dialog(w.clone(), None, window, cx))),
                                    );
                                    menu = menu.separator().label(t("Only this line:", "Nur diese Zeile:"));
                                    for other in &others {
                                        let (v, from, to, clock) = (view.clone(), who.clone(), other.clone(), clock.clone());
                                        menu = menu.item(PopupMenuItem::new(other.clone()).on_click(move |_, _, cx| v.update(cx, |this, cx| this.give_line(&clock, &from, &to, cx))));
                                    }
                                    let (v, from, clock) = (view.clone(), who.clone(), clock.clone());
                                    menu.item(PopupMenuItem::new(t("Someone else…", "Jemand anderes…")).on_click(move |_, window, cx| v.update(cx, |this, cx| this.name_dialog(from.clone(), Some(clock.clone()), window, cx))))
                                }),
                        )
                    })
                    .child(div().flex_1().min_w_0().map(|el| if editing { el.child(self.line_field(playable, cx)) } else { el.child(self.words(i, &turn.text, &words, playable, cx)) }))
                    .child(
                        // Seen only where the mouse is: the page stays a text to read.
                        div().flex_none().when(!editing, |el| el.invisible().group_hover("line", |el| el.visible())).when(editing, |el| el.invisible()).child(
                            Button::new(("edit-line", i))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(gpui_kit::assets::IconName::Pencil))
                                .tooltip(t("Correct this line (double-click)", "Zeile korrigieren (Doppelklick)"))
                                .accessibility_label(t("Correct the line at {}", "Zeile um {} korrigieren").replace("{}", &turn.clock))
                                .on_click(cx.listener(move |this, _, window, cx| this.edit_line(i, usize::MAX, window, cx))),
                        ),
                    )
                    .context_menu({
                        let (view, text) = (cx.entity(), turn.text.clone());
                        // Nothing to take away before the first line or after the last.
                        let more = |range: &[Item]| range.iter().any(|item| matches!(item, Item::Turn(_)));
                        let (before, after) = (more(&self.doc.items[..i]), more(&self.doc.items[i + 1..]));
                        move |menu, _, _| {
                            let (v1, v2, v3, v4, text) = (view.clone(), view.clone(), view.clone(), view.clone(), text.clone());
                            menu.when(playable, |menu| menu.item(entry(IconName::Play, t("Play from here", "Ab hier abspielen")).on_click(move |_, _, cx| v1.update(cx, |this, cx| this.play_from(secs, cx)))))
                                .item(entry(Lucide::Pencil, t("Correct this line", "Zeile korrigieren")).on_click(move |_, window, cx| v2.update(cx, |this, cx| this.edit_line(i, usize::MAX, window, cx))))
                                .item(entry(IconName::Copy, t("Copy this line", "Zeile kopieren")).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))))
                                .when(before || after, |menu| menu.item(PopupMenuItem::separator()))
                                .when(before, |menu| menu.item(entry(Lucide::ArrowUpToLine, t("Remove everything before", "Alles davor entfernen")).on_click(move |_, _, cx| v3.update(cx, |this, cx| this.cut(i, true, cx)))))
                                .when(after, |menu| menu.item(entry(Lucide::ArrowDownToLine, t("Remove everything after", "Alles danach entfernen")).on_click(move |_, _, cx| v4.update(cx, |this, cx| this.cut(i, false, cx)))))
                        }
                    })
                    .into_any_element()
            }
        }
    }

    fn speed_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (view, speed) = (cx.entity(), self.speed);
        Button::new("speed")
            .ghost()
            .small()
            .label(times_label(speed))
            .tooltip(t("Speed", "Tempo"))
            .accessibility_label(format!("{} {}", t("Speed", "Tempo"), times_label(speed)))
            .dropdown_menu(move |menu, _, _| {
                [50, 75, 100, 125, 150, 200].into_iter().fold(menu, |menu, percent| {
                    let view = view.clone();
                    menu.item(PopupMenuItem::new(times_label(percent)).checked(percent == speed).on_click(move |_, _, cx| view.update(cx, |this, cx| this.set_speed(percent, cx))))
                })
            })
    }

    /// What was said in line `i`. A click goes to a word, a double-click corrects the line. While the note is edited, one
    /// click is enough for that.
    fn words(&self, i: usize, text: &str, find: &str, playable: bool, cx: &mut Context<Self>) -> AnyElement {
        let found = HighlightStyle { color: Some(cx.theme().blue), ..Default::default() };
        let heard = HighlightStyle { background_color: Some(Brand::switch_on(cx).opacity(0.45)), ..Default::default() };
        let now = if self.current == Some(i) { self.word().and_then(|word| note_doc::word(text, word)) } else { None };
        let marks = combine_highlights(note_doc::places(text, find).into_iter().map(|place| (place, found)), now.map(|word| (word, heard)));
        let said = StyledText::new(text.to_string()).with_highlights(marks);
        let layout = said.layout().clone();
        div()
            .id(("said", i))
            .role(Role::Label)
            .aria_value(text.to_string())
            .text_size(scaled(15.))
            .line_height(scaled(22.))
            .when(playable, |el| el.cursor_pointer())
            .when(self.mode == Mode::Edit, |el| el.cursor_text())
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                let at = layout.index_for_position(ev.position()).unwrap_or_else(|near| near);
                if ev.click_count() > 1 || this.mode == Mode::Edit { this.edit_line(i, at, window, cx) } else { this.go_to_word(i, at, cx) }
            }))
            .child(said)
            .into_any_element()
    }

    /// The field in place of a line's words, and below it the three keys worth knowing.
    fn line_field(&self, playable: bool, cx: &App) -> AnyElement {
        let mut keys = t("Enter saves · Shift+Enter cuts the line", "Enter speichert · Umschalt+Enter teilt die Zeile").to_string();
        if playable {
            keys += if cfg!(target_os = "macos") { t(" · ⌘P plays", " · ⌘P spielt") } else { t(" · Ctrl+Space plays", " · Strg+Leertaste spielt") };
        }
        // Letters and line breaks stay where they were: the frame, with the field's own margins of 10 and 8, stands out
        // around the text instead of pushing it aside.
        let field = Textarea::new(&self.line_input).field(cx).appearance(false).p_0().text_size(scaled(15.)).line_height(scaled(22.)).aria_label(t("Correct the line", "Zeile korrigieren"));
        let frame = div().mx(px(-11.)).mt(px(-9.)).rounded(cx.theme().radius).border_1().border_color(cx.theme().foreground).bg(cx.theme().background).child(field);
        v_flex().gap_1().child(frame).child(muted(keys, cx)).into_any_element()
    }

    /// Below the list: the player, or the line that says why there is none.
    fn player_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        // As high as the sidebar's footer (its padding, the menu button, the gap and the line above them), so the
        // two lines run at one height across the window.
        let height = px(12. + 36. + 10. + 1.);
        let ground = cx.theme().background;
        let frame = |content: AnyElement| h_flex().w_full().min_h(height).flex_none().border_t_1().border_color(border).bg(ground).justify_center().child(div().w_full().max_w(px(860.)).px_6().child(content)).into_any_element();
        match &self.audio {
            Audio::None => div().into_any_element(),
            Audio::Gone => {
                let days = app::model(cx).read(cx).config.recording.keep_audio_days;
                let text = if days > 0 {
                    t("The audio was deleted after {} days. The note stays.", "Das Audio wurde nach {} Tagen gelöscht. Die Notiz bleibt.").replace("{}", &days.to_string())
                } else {
                    t("The audio was deleted. The note stays.", "Das Audio wurde gelöscht. Die Notiz bleibt.").to_string()
                };
                frame(muted(text, cx).into_any_element())
            }
            Audio::Ready(_) => {
                let (playing, len) = self.player.as_ref().map_or((false, 0.0), |p| (p.playing(), p.length()));
                let pos = self.now().unwrap_or(0.0);
                let len = if len > 0.0 { len } else { self.lengths.iter().sum() };
                let error = self.player.as_ref().and_then(|p| p.error());
                let opening = error.is_none() && self.player.as_ref().is_some_and(|p| p.playing() && p.length() == 0.0);
                let content = v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(
                                Button::new("play")
                                    .ghost()
                                    // A packed or foreign file is unpacked first, which takes seconds for a long call.
                                    .loading(opening)
                                    .icon(crate::filled(if playing { "pause" } else { "play" }))
                                    .accessibility_label(if playing { t("Pause", "Pause") } else { t("Play", "Abspielen") })
                                    .on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx))),
                            )
                            .child(div().flex_1().child(Slider::new(&self.slider).accessibility_label(t("Position", "Position"))))
                            // An unknown length is left out rather than shown as "0:00".
                            .child(muted(if len > 0.0 { format!("{} / {}", clock(pos), clock(len)) } else { clock(pos) }, cx))
                            .child(self.speed_button(cx)),
                    )
                    .when_some(error, |el, e| el.child(Label::new(e).text_sm().text_color(cx.theme().danger)));
                frame(content.into_any_element())
            }
        }
    }
}

/// "1,25×".
fn times_label(percent: u32) -> String {
    let number = f64::from(percent) / 100.0;
    if noforgetti_core::i18n::german() { format!("{number}×").replace('.', ",") } else { format!("{number}×") }
}

/// Wraps a row's content to the reading width.
fn column(content: impl IntoElement) -> AnyElement {
    h_flex().w_full().justify_center().child(div().w_full().max_w(px(860.)).px_6().child(content)).into_any_element()
}

/// How long the audio of each part is. The note itself only knows whole minutes, and with those a click on a line of the
/// second part would play the wrong place.
fn part_lengths(e: &Entry) -> Vec<f64> {
    let seconds = |p: &noforgetti_core::history::Part| {
        let audio = p.audio.iter().filter_map(|f| audio_file::stated_duration(f)).fold(0.0, f64::max);
        if audio > 0.0 { audio } else { p.duration.as_seconds_f64() }
    };
    e.parts.iter().map(seconds).collect()
}

fn clock(secs: f64) -> String {
    noforgetti_core::i18n::clock(secs.max(0.0) as u64)
}

fn placeholder_lines(cx: &App) -> impl IntoElement {
    v_flex().gap_2().children([0.95, 0.8, 0.6].map(|w| div().h(px(10.)).w(relative(w)).rounded_full().bg(cx.theme().muted)))
}

pub fn show_in_folder(path: &std::path::Path, cx: &mut App) {
    if path.exists() {
        cx.reveal_path(path);
    } else if let Some(dir) = path.parent() {
        cx.open_with_system(dir);
    }
}

/// "Heute", "Gestern" or the date.
pub(super) fn day_label(day: time::Date) -> String {
    match (note::local_now().date() - day).whole_days() {
        0 => t("Today", "Heute").into(),
        1 => t("Yesterday", "Gestern").into(),
        _ => crate::tray::day(day, true),
    }
}

/// "Heute, 13:50 · 24 min · Teams".
fn meta_line(e: &Entry) -> String {
    let day = format!("{}, {:02}:{:02}", day_label(e.start.date()), e.start.hour(), e.start.minute());
    [Some(day), Some(duration(e.duration.as_seconds_f64())), e.app.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}
