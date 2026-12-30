//! From audio to note: every recorded call and every imported file goes through one queue, one job at a time
//! (one speech model in memory at most). Missing models are downloaded first. The app sees every step as an
//! event, so the history can show „Wird transkribiert … 40 %“ the moment a recording stops or a file is dropped.

use crate::config::{self, Config};
use crate::recorder;
use crate::transcribe::{self, Transcript};
use crate::transcript::{Line, Speaker};
use crate::{ahead, audio_file, callnames, foreign, hardware, keep, mend, models, names, note, paths, spoken, summary};
use anyhow::Result;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use time::PrimitiveDateTime;

pub type JobId = u64;

/// What a job turns into a note.
#[derive(Clone, Debug)]
pub enum Source {
    /// A recording: the folder with `mic.wav` and `system.wav`. The user's live notes are in `notes.txt` there.
    Call { dir: PathBuf, meta: CallMeta },
    /// An audio or video file the user dropped or picked.
    File(PathBuf),
    /// "Jedes Gespräch zusammenfassen": summarises a note that was just written. It runs in the same queue,
    /// so the speech model and the language model are never loaded at the same time.
    Summary { note: PathBuf, title: String },
    /// "Neu transkribieren": the transcript of an existing note made again from its kept audio, with the current
    /// model and speaker separation. Everything else in the note stays.
    /// `people`: how many of the others spoke, if the user knows; 0 = found out.
    Redo { note: PathBuf, title: String, people: u8 },
}

#[derive(Clone, Debug)]
pub struct CallMeta {
    pub title: String,
    pub app: Option<String>,
    pub call_start: PrimitiveDateTime,
    pub start: PrimitiveDateTime,
    pub end: PrimitiveDateTime,
    pub recovered: bool,
    pub pauses: Vec<(PrimitiveDateTime, PrimitiveDateTime)>,
}

#[derive(Clone, Debug)]
pub enum Event {
    /// A job is waiting; the history shows its line at once.
    Queued { id: JobId, title: String },
    /// A speech or speaker model is being downloaded before the job can start.
    Model { id: JobId, percent: Option<u8>, text: String },
    Progress { id: JobId, fraction: f32 },
    /// Something other than transcribing is going on ("Wird zusammengefasst …", "Notizen-Ordner nicht erreichbar …").
    Status { id: JobId, text: String },
    Done { id: JobId, note: PathBuf, title: String, seconds: f64 },
    /// The recording was shorter than the minimum: no note, nothing kept.
    Discarded { id: JobId },
    /// The audio is kept; `Pipeline::retry` tries again, `Pipeline::discard` lets it go.
    Failed { id: JobId, error: String },
    /// The user stopped it. `kept`: a recording, which waits for `Pipeline::retry` or `discard` like a failed one.
    Cancelled { id: JobId, kept: bool },
    /// The automatic summary is in the note.
    Summarised { id: JobId, note: PathBuf, title: String },
    /// The automatic summary did not work. The note is as it was.
    SummaryFailed { id: JobId, error: String },
}

struct Job {
    id: JobId,
    source: Source,
    cancel: Arc<AtomicBool>,
}

/// A job that is not over yet.
struct Listed {
    id: JobId,
    source: Source,
    cancel: Arc<AtomicBool>,
    /// The worker has taken it up; until then it can go without a trace.
    begun: bool,
}

/// What became of a job that was cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// It is being worked on and ends at the next opportunity; an event says so.
    Soon,
    /// It was still waiting. `kept`: as in `Event::Cancelled`.
    AtOnce { kept: bool },
}

struct Inner {
    tx: Sender<Job>,
    next: AtomicU64,
    listed: Mutex<Vec<Listed>>,
    /// The notes whose summary is being written or waits its turn.
    summaries: Mutex<Vec<PathBuf>>,
    /// What failed (or was cancelled) stays here, so "Erneut versuchen" has something to run again.
    failed: Mutex<HashMap<JobId, Source>>,
}

impl Inner {
    fn submit(&self, source: Source) -> JobId {
        if let Source::Summary { note, title } = &source {
            summary::wait(note, title);
            self.summaries.lock().unwrap().push(note.clone());
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.listed.lock().unwrap().push(Listed { id, source: source.clone(), cancel: cancel.clone(), begun: false });
        let _ = self.tx.send(Job { id, source, cancel });
        id
    }

    /// Takes a job up, unless it was cancelled while it waited: what it is about as it is now, for a note may have another
    /// name since.
    fn begin(&self, id: JobId) -> Option<Source> {
        let mut listed = self.listed.lock().unwrap();
        let job = listed.iter_mut().find(|j| j.id == id)?;
        job.begun = true;
        Some(job.source.clone())
    }

    /// A summary is over, or will not be written.
    fn forget_summary(&self, note: &Path) {
        summary::waits_no_more(note);
        let mut summaries = self.summaries.lock().unwrap();
        if let Some(i) = summaries.iter().position(|n| n == note) {
            summaries.remove(i);
        }
    }

    /// What was cancelled is only kept if it is a recording: a file is still where it was, and so is a note.
    fn set_aside_cancelled(&self, id: JobId, source: &Source) -> bool {
        let kept = matches!(source, Source::Call { .. });
        if kept {
            self.failed.lock().unwrap().insert(id, source.clone());
        }
        kept
    }
}

#[derive(Clone)]
pub struct Pipeline(Arc<Inner>);

impl Pipeline {
    /// `config` is read at the start of every job, so a change in the settings applies to the next one.
    /// `events` is called on the worker thread.
    pub fn start(config: Arc<Mutex<Config>>, events: impl Fn(Event) + Send + 'static) -> Self {
        let (tx, rx) = channel::<Job>();
        let inner = Arc::new(Inner { tx, next: AtomicU64::new(1), listed: Mutex::new(Vec::new()), summaries: Mutex::new(Vec::new()), failed: Mutex::new(HashMap::new()) });
        let worker = inner.clone();
        std::thread::Builder::new().name("pipeline".into()).spawn(move || work(rx, config, events, worker)).expect("start the pipeline thread");
        Self(inner)
    }

    pub fn enqueue(&self, source: Source) -> JobId {
        self.0.submit(source)
    }

    /// Whether the automatic summary of this note is on its way.
    pub fn summarises(&self, note: &Path) -> bool {
        self.0.summaries.lock().unwrap().iter().any(|n| n == note)
    }

    /// Stops a waiting or running job (the X on its line). A cancelled recording keeps its audio and its line
    /// offers „Erneut versuchen“.
    pub fn cancel(&self, id: JobId) -> Stopped {
        let mut listed = self.0.listed.lock().unwrap();
        let Some(i) = listed.iter().position(|j| j.id == id) else { return Stopped::Soon };
        listed[i].cancel.store(true, Ordering::Relaxed);
        if listed[i].begun {
            let (inner, summary) = (self.0.clone(), matches!(listed[i].source, Source::Summary { .. }));
            // It looks at the flag between two passages. One that hangs in the middle of one is not waited for.
            let _ = std::thread::Builder::new().name("cancel".into()).spawn(move || {
                std::thread::sleep(PATIENCE);
                if inner.listed.lock().unwrap().iter().any(|j| j.id == id && j.begun && j.cancel.load(Ordering::Relaxed)) {
                    log::info!("job {id} does not stop by itself");
                    if summary { summary::local::interrupt() } else { crate::cohere::interrupt() }
                }
            });
            return Stopped::Soon;
        }
        let job = listed.remove(i);
        drop(listed);
        if let Source::Summary { note, .. } = &job.source {
            self.0.forget_summary(note);
        }
        Stopped::AtOnce { kept: self.0.set_aside_cancelled(id, &job.source) }
    }

    /// The user gave a note another name, and its file with it: whatever works on it, waits to or may be tried again follows.
    pub fn note_moved(&self, from: &Path, to: &Path) {
        summary::moved(from, to);
        self.0.summaries.lock().unwrap().iter_mut().filter(|n| *n == from).for_each(|n| *n = to.to_path_buf());
        let follow = |source: &mut Source| {
            if let Source::Summary { note, .. } | Source::Redo { note, .. } = source
                && note == from
            {
                *note = to.to_path_buf();
            }
        };
        self.0.listed.lock().unwrap().iter_mut().for_each(|job| follow(&mut job.source));
        self.0.failed.lock().unwrap().values_mut().for_each(follow);
    }

    /// The jobs that summarise this note or wait to.
    pub fn summaries_of(&self, wanted: &Path) -> Vec<JobId> {
        self.0.listed.lock().unwrap().iter().filter(|j| matches!(&j.source, Source::Summary { note, .. } if note == wanted)).map(|j| j.id).collect()
    }

    /// Whether "Verwerfen" on this line would throw a recording away, and not only the line.
    pub fn holds_recording(&self, id: JobId) -> bool {
        matches!(self.0.failed.lock().unwrap().get(&id), Some(Source::Call { .. }))
    }

    /// „Erneut versuchen“ on a failed line: the same job again, under a new id. None when there is nothing to retry.
    pub fn retry(&self, id: JobId) -> Option<JobId> {
        let source = self.0.failed.lock().unwrap().remove(&id)?;
        Some(self.0.submit(source))
    }

    /// A recording that is not tried again by itself: it waits like a failed one, for "Erneut versuchen" or "Verwerfen".
    pub fn set_aside(&self, source: Source) -> JobId {
        let id = self.0.next.fetch_add(1, Ordering::Relaxed);
        self.0.failed.lock().unwrap().insert(id, source);
        id
    }

    /// „Verwerfen“ on a failed line: the recording goes to the recycle bin, as a note does. Nothing else holds this call.
    pub fn discard(&self, id: JobId) {
        if let Some(Source::Call { dir, .. }) = self.0.failed.lock().unwrap().remove(&id)
            // The tests leave the user's bin alone. A folder that has no bin (a network drive) is deleted.
            && (cfg!(test) || note::bin().delete(&dir).is_err())
        {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// How long a cancelled job may take to notice it.
const PATIENCE: Duration = Duration::from_secs(8);

/// How long to wait before looking at an unreachable notes folder again.
const FOLDER_RETRY: Duration = Duration::from_secs(30);

/// The next job: the note of a call comes before a folder full of files, and both before the summary of an earlier call. One
/// that `waits` stays where it is, and what arrives meanwhile is looked at first.
fn next_job(rx: &Receiver<Job>, waiting: &mut VecDeque<Job>, waits: impl Fn(&Job) -> bool, look: Duration) -> Option<Job> {
    loop {
        waiting.extend(rx.try_iter());
        let first = |wanted: fn(&Source) -> bool| waiting.iter().position(|j| wanted(&j.source));
        let next = first(|s| matches!(s, Source::Call { .. })).or_else(|| first(|s| !matches!(s, Source::Summary { .. }))).unwrap_or(0);
        let came = match waiting.get(next) {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(job) if waits(job) => rx.recv_timeout(look),
            Some(_) => return waiting.remove(next),
        };
        match came {
            Ok(job) => waiting.push_back(job),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
}

fn title(source: &Source) -> String {
    match source {
        Source::Call { meta, .. } => meta.title.clone(),
        Source::File(path) => file_title(path),
        Source::Summary { title, .. } | Source::Redo { title, .. } => title.clone(),
    }
}

/// Memory in GB that has to be free for this job while a call runs, so that the call keeps its own.
fn needs(source: &Source, config: &Config) -> f64 {
    match source {
        Source::Summary { .. } if summary::provider(config) == summary::Provider::Local => summary::local::model(&config.summary.local_model).bytes as f64 / 1e9 + 2.0,
        Source::Summary { .. } => 0.0,
        _ => 1.8 + models::selected(&config.transcription.model).size() as f64 / 1e9,
    }
}

/// Whether a call is being recorded and less than `gb` of memory is free: then the call comes first.
fn call_needs_it(gb: f64) -> bool {
    recorder::running() && hardware::free_ram_gb().is_some_and(|free| free < gb)
}

fn work(rx: Receiver<Job>, config: Arc<Mutex<Config>>, events: impl Fn(Event), inner: Arc<Inner>) {
    let (mut waiting, told) = (VecDeque::new(), std::cell::Cell::new(0));
    let waits = |job: &Job| {
        let wait = !job.cancel.load(Ordering::Relaxed) && call_needs_it(needs(&job.source, &config.lock().unwrap()));
        if wait && told.replace(job.id) != job.id {
            log::info!("job {} waits for the call to end, there is little memory", job.id);
            events(Event::Queued { id: job.id, title: title(&job.source) });
            events(Event::Status { id: job.id, text: crate::i18n::t("Waits until your call is over …", "Wartet, bis dein Gespräch vorbei ist …").into() });
        }
        wait
    };
    while let Some(mut job) = next_job(&rx, &mut waiting, &waits, Duration::from_secs(2)) {
        let Some(source) = inner.begin(job.id) else { continue };
        job.source = source;
        let title = title(&job.source);
        events(Event::Queued { id: job.id, title: title.clone() });
        // A panic in a decoder or a model must cost this job, not the queue: every later call would wait for ever.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&job, &config, &events))).unwrap_or_else(|panic| {
            let what = panic.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default();
            Err(anyhow::anyhow!("{} ({what})", crate::i18n::t("Something went wrong with this file. Try again, or send us feedback.", "Bei dieser Datei ist etwas schiefgegangen. Versuch es noch einmal, oder schick uns Feedback.")))
        });
        if matches!(result, Ok(Outcome::Later)) {
            // It waits again, and can be cancelled or renamed like any other that waits.
            if let Some(listed) = inner.listed.lock().unwrap().iter_mut().find(|j| j.id == job.id) {
                listed.begun = false;
            }
            waiting.push_front(job);
            continue;
        }
        {
            let mut listed = inner.listed.lock().unwrap();
            // Its note may have another name by now.
            if let Some(i) = listed.iter().position(|j| j.id == job.id) {
                job.source = listed.remove(i).source;
            }
        }
        let summary_job = matches!(job.source, Source::Summary { .. });
        // Done, failed or cancelled. One that the end of the app cut off is still on the list at the next start.
        if let Source::Summary { note, .. } = &job.source {
            inner.forget_summary(note);
        }
        match result {
            Ok(Outcome::Note(done)) => {
                events(Event::Done { id: job.id, note: done.note.clone(), title, seconds: done.seconds });
                let config = config.lock().unwrap().clone();
                // The hook sees the note as it is now; it may summarise it itself, which is why it does not wait.
                // A transcript made again keeps the note's summary: replacing it is the user's call (the note page
                // offers "Neu zusammenfassen"), and the after-note command already ran for this note.
                if done.redone {
                    continue;
                }
                note::run_after_note_command(&config.general.after_note_command, &done.note, &done.title, done.day);
                // Nothing was said: nothing to summarise, and no failure to report.
                let spoken = note::read(&done.note).is_ok_and(|text| summary::has_transcript(&summary::extract_transcript(&text)));
                if spoken && config.summary.auto && summary::background_allowed(&config) && !summary::model_missing(&config) {
                    inner.submit(Source::Summary { note: done.note, title: done.title });
                }
            }
            Ok(Outcome::Later) => unreachable!("back in the queue above"),
            Ok(Outcome::Discarded) => events(Event::Discarded { id: job.id }),
            Ok(Outcome::Summarised(old)) => {
                let note = if let Source::Summary { note, .. } = &job.source { note.clone() } else { old };
                events(Event::Summarised { id: job.id, note, title })
            }
            // "Abbrechen" on the summary line is not a failure: the line just goes.
            Err(e) if summary_job && (e.is::<summary::Cancelled>() || job.cancel.load(Ordering::Relaxed)) => events(Event::Discarded { id: job.id }),
            Err(e) if summary_job => {
                log::warn!("summary job {} failed: {e:#}", job.id);
                events(Event::SummaryFailed { id: job.id, error: plain(&e) });
            }
            // By the flag, too: a download that is stopped has an error of its own.
            Err(e) if e.is::<transcribe::Cancelled>() || job.cancel.load(Ordering::Relaxed) => {
                log::info!("job {} cancelled", job.id);
                let kept = inner.set_aside_cancelled(job.id, &job.source);
                events(Event::Cancelled { id: job.id, kept });
            }
            Err(e) => {
                log::warn!("job {} failed: {e:#}", job.id);
                let mut error = plain(&e);
                // A model that does not load may have a damaged file of the right size: it goes, and "Erneut
                // versuchen" downloads it again instead of failing the same way for ever.
                if format!("{e:#}").contains("could not load") {
                    let model = models::selected(&config.lock().unwrap().transcription.model);
                    if models::remove_damaged(model) > 0 {
                        error = format!(
                            "{error} {}",
                            crate::i18n::t("A damaged model file was removed; \"Try again\" downloads it anew.", "Eine beschädigte Modelldatei wurde entfernt; „Erneut versuchen“ lädt sie neu.")
                        );
                    }
                }
                inner.failed.lock().unwrap().insert(job.id, job.source.clone());
                events(Event::Failed { id: job.id, error });
            }
        }
    }
}

/// Seconds up to which a call in which nobody spoke is a lobby or a ringing, not a conversation.
const SILENT_CALL: f64 = 300.0;

/// The recording being transcribed right now.
static TAKEN_UP: Mutex<Option<PathBuf>> = Mutex::new(None);

fn count_try(dir: &Path, by: i32) {
    if let Ok(mut s) = recorder::Session::load(dir) {
        s.tries = s.tries.saturating_add_signed(by);
        let _ = s.save(dir);
    }
}

/// The recording being transcribed did not bring the app down: it is done with, or the user quits in the middle of it.
pub fn let_go() {
    if let Some(dir) = TAKEN_UP.lock().unwrap().take() {
        count_try(&dir, -1);
    }
}

/// Whether next to nothing can be heard in a track: less than two seconds above a whisper.
fn quiet(track: &Path) -> bool {
    !track.exists() || transcribe::read_wav(track).is_ok_and(|s| crate::echo::levels(&s).iter().filter(|l| **l > 0.01).count() < 100)
}

/// A call with one other person: it carries their full name ("Jahresplanung" is one word and no name), or one was invited
/// and the window showed nobody else. "Contoso Nord" looks like a name too: a window with several people settles it.
fn one_to_one(invited: &[String], title: &str, marks: &[callnames::Mark]) -> bool {
    let one = callnames::one_other(marks);
    let named = (one || !callnames::anyone(marks)) && names::caller_name(title).is_some_and(|name| name.contains(' '));
    match invited.len() {
        0 => named,
        1 => one || named,
        _ => false,
    }
}

enum Outcome {
    Note(Finished),
    Discarded,
    Summarised(PathBuf),
    /// A call began and needs the memory: again after it.
    Later,
}

struct Finished {
    note: PathBuf,
    title: String,
    seconds: f64,
    /// The day of the call, for the after-note command.
    day: time::Date,
    /// The transcript of an existing note was made again.
    redone: bool,
}

/// While a note is written, the whole program steps back behind the others: the next call may be running already, and
/// its picture and sound come first. (The recording itself has the system's audio priority either way.)
struct Polite {
    /// A Mac slows down an app without a window, and goes to sleep while nobody touches it.
    #[cfg(target_os = "macos")]
    _awake: crate::mac::KeepAwake,
}

impl Polite {
    fn new() -> Self {
        set_background(true);
        Self {
            #[cfg(target_os = "macos")]
            _awake: crate::mac::KeepAwake::new("Noforgetti writes a note"),
        }
    }
}

impl Drop for Polite {
    fn drop(&mut self) {
        set_background(false);
        if !recorder::running() {
            hardware::rest();
        }
    }
}

#[cfg(windows)]
fn set_background(on: bool) {
    use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, NORMAL_PRIORITY_CLASS, SetPriorityClass};
    // Safety: plain calls on this process; a refusal changes nothing.
    unsafe { SetPriorityClass(GetCurrentProcess(), if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }) };
}

/// This thread, and with it those the speech model starts for its work.
#[cfg(target_os = "macos")]
fn set_background(on: bool) {
    if on { crate::mac::give_way() } else { crate::mac::take_turn() }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn set_background(_on: bool) {}

/// How the recording in `dir` is transcribed, and who was invited to it: their names are spelled right.
pub fn call_settings(dir: &Path, config: &Config) -> (config::Transcription, Vec<String>) {
    let mut settings = config.transcription.clone();
    let invited = recorder::Session::load(dir).map(|s| s.people).unwrap_or_default();
    // First, for of a long list only the beginning is used.
    settings.vocabulary.splice(0..0, note::full_names(&invited));
    (settings, invited)
}

fn run(job: &Job, shared: &Mutex<Config>, events: &impl Fn(Event)) -> Result<Outcome> {
    let id = job.id;
    let config = shared.lock().unwrap().clone();
    let _polite = Polite::new();
    if let Source::Summary { note, .. } = &job.source {
        // Summarised by hand while it waited here: that one stays.
        if note::read(note).is_ok_and(|text| note::has_summary(&text)) {
            return Ok(Outcome::Discarded);
        }
        // Deleted meanwhile (and not on a drive that is away): there is nothing to say about it.
        if !note.exists() && note.parent().is_some_and(Path::is_dir) {
            return Ok(Outcome::Discarded);
        }
        return summarise(id, note, &config, &job.cancel, events);
    }
    ensure_models(&config, &job.cancel, &mut |percent, text| events(Event::Model { id, percent, text }))?;
    summary::local::make_room();
    let mut progress = |fraction: f32| events(Event::Progress { id, fraction });
    match &job.source {
        Source::Call { dir, meta } => {
            let seconds = (meta.end - meta.start).as_seconds_f64();
            // A detected call is held to the minimum, which catches a ringing that never became a call. A recording
            // started by hand is the user's (a first test, a short voice memo): only a slip of the finger goes.
            let minimum = if meta.app.is_some() { f64::from(config.recording.minimum_seconds) } else { 3.0 };
            // A track that cannot be read counts as empty, but it may hold the whole call: that is nobody's to delete but the user's.
            let damaged = ["mic.broken.wav", "system.broken.wav"].iter().any(|f| dir.join(f).exists());
            if seconds < minimum && damaged {
                anyhow::bail!("{} {}", crate::i18n::t("The recording is damaged and cannot be read. It is still there:", "Die Aufnahme ist beschädigt und lässt sich nicht lesen. Sie liegt noch hier:"), dir.display());
            }
            if seconds < minimum {
                log::info!("recording shorter than {minimum} s, discarded");
                let _ = std::fs::remove_dir_all(dir);
                return Ok(Outcome::Discarded);
            }
            let (mic, system) = (dir.join("mic.wav"), dir.join("system.wav"));
            let (settings, invited) = call_settings(dir, &config);
            // Counted only while it is transcribed: a recording that brings the app down then must not do so at every
            // start, but one that waited for a model or a folder is no such case.
            count_try(dir, 1);
            *TAKEN_UP.lock().unwrap() = Some(dir.clone());
            let marks = callnames::marks(dir);
            let transcript = transcribe::transcribe_call(
                Some(&mic).filter(|p| p.exists()).map(|p| p.as_path()),
                Some(&system).filter(|p| p.exists()).map(|p| p.as_path()),
                &marks,
                &settings,
                &mut progress,
                &job.cancel,
            );
            let_go();
            let mut transcript = transcript?;
            let notes = typed_notes(dir);
            let typed = notes.as_deref().unwrap_or_default();
            // A call app that only waited in a lobby or rang: nobody said a word, nothing was typed, and it was short.
            // Something in the microphone or a voice on the other side that did not become words keeps its note and its
            // audio, though.
            let silent = !damaged && transcript.lines.is_empty() && transcript.unheard < 5.0 && quiet(&mic);
            if silent && notes.as_ref().is_ok_and(|typed| typed.trim().is_empty()) && meta.app.is_some() && seconds < SILENT_CALL {
                log::info!("nobody spoke in these {seconds:.0} s, no note");
                let _ = std::fs::remove_dir_all(dir);
                return Ok(Outcome::Discarded);
            }
            if !transcript.room && one_to_one(&invited, &meta.title, &marks) {
                one_voice_unless_clear(&mut transcript);
            }
            let keep = config.recording.keep_audio_days != 0;
            let meeting = note::Meeting {
                title: meta.title.clone(),
                app: meta.app.clone(),
                call_start: meta.call_start,
                start: meta.start,
                end: meta.end,
                model: models::selected(&config.transcription.model).name.to_string(),
                audio: if keep { vec![mic.clone(), system.clone()] } else { Vec::new() },
                recovered: meta.recovered,
                pauses: meta.pauses.clone(),
                remark: String::new(),
            };
            let path = write_when_reachable(|| shared.lock().unwrap().notes_dir(), &meeting, &lines(&transcript), &job.cancel, FOLDER_RETRY, || {
                events(Event::Status { id, text: crate::i18n::t("The notes folder cannot be reached. Trying again …", "Der Notizen-Ordner ist nicht erreichbar. Neuer Versuch …").into() })
            })?;
            // What the user typed during the call goes in before anyone reads the note (the summary builds on it).
            let typed_kept = notes.is_ok() && (typed.trim().is_empty() || add_typed_notes(&path, typed));
            if !invited.is_empty() && let Err(e) = note::update(&path, |text| note::with_invited(text, &invited)) {
                log::warn!("the invited people were not added to the note: {e:#}");
            }
            keep_voices(&path, transcript.voiceprints.clone(), &config);
            // One voice on the other side, with one person invited or in a window named after a person (a Teams or
            // WhatsApp call with Mia): suggest that name for "Teilnehmer"; the note offers it to take with one click.
            if let Some(name) = one_caller(&transcript, &meta.title, meta.app.as_deref(), &invited)
                && let Err(e) = note::update(&path, |text| names::add_suggested_name(text, &Speaker::Others.label(), &name))
            {
                log::warn!("the caller's name was not suggested: {e:#}");
            }
            // From here the recording is finished business: never transcribed again, even if the app dies now.
            recorder::mark_done(dir);
            if !typed_kept {
                log::warn!("the user's notes stay in {}", dir.join("notes.txt").display());
            }
            if keep || !typed_kept {
                if typed_kept {
                    let _ = std::fs::remove_file(dir.join("notes.txt"));
                }
                let _ = std::fs::remove_file(dir.join(ahead::FILE));
                spoken::keep(&mic, &transcript.lines);
                keep::compress_call(dir, &path);
            } else {
                let _ = std::fs::remove_dir_all(dir);
            }
            Ok(Outcome::Note(Finished { note: path, title: meta.title.clone(), seconds, day: meta.call_start.date(), redone: false }))
        }
        Source::File(file) => {
            let (meeting, transcript, seconds) = import(file, &format!("import-{id}"), &config, &mut progress, &job.cancel)?;
            let path = write_when_reachable(|| shared.lock().unwrap().notes_dir(), &meeting, &lines(&transcript), &job.cancel, FOLDER_RETRY, || {
                events(Event::Status { id, text: crate::i18n::t("The notes folder cannot be reached. Trying again …", "Der Notizen-Ordner ist nicht erreichbar. Neuer Versuch …").into() })
            })?;
            if let Some(audio) = meeting.audio.first() {
                spoken::keep(audio, &transcript.lines);
            }
            keep_voices(&path, transcript.voiceprints, &config);
            Ok(Outcome::Note(Finished { note: path, title: meeting.title, seconds, day: meeting.call_start.date(), redone: false }))
        }
        Source::Redo { note: path, title, people } => {
            let mut config = config.clone();
            if *people > 0 {
                config.transcription.people = *people;
                config.transcription.separate_speakers = true;
            }
            let (seconds, day, path) = redo(path, &paths::recordings_dir().join(format!("redo-{id}")), &config, &mut progress, &job.cancel)?;
            Ok(Outcome::Note(Finished { note: path, title: title.clone(), seconds, day, redone: true }))
        }
        Source::Summary { .. } => unreachable!("handled above"),
    }
}

/// "Neu transkribieren" without the queue, for the command line (`--retranscribe`): the note's transcript made again
/// from its audio. Returns the audio's length in seconds.
pub fn retranscribe(path: &Path, config: &Config, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<f64> {
    let work = paths::recordings_dir().join(format!("redo-cli-{}", std::process::id()));
    redo(path, &work, config, progress, cancel).map(|(seconds, ..)| seconds)
}

/// Makes the transcript of the note at `path` again from the audio its frontmatter lists: a call's two tracks
/// (`mic.*` and `system.*`, as the recording folder keeps them) or the one file that was transcribed. The same
/// rules as for a new call apply, with the model and speaker separation chosen now. Returns the audio's length,
/// the call's day and where the note lies by then. `work` is a scratch folder for the converted tracks, gone again afterwards.
fn redo(path: &Path, work: &Path, config: &Config, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<(f64, time::Date, PathBuf)> {
    use crate::i18n::t;
    let text = note::read(path)?;
    let model = models::selected(&config.transcription.model).name;
    anyhow::ensure!(
        note::retranscribed(&text, &[], model).is_some(),
        t("This note cannot be transcribed again: it was recorded in several parts or has no transcript.", "Diese Notiz lässt sich nicht neu transkribieren: Sie wurde in mehreren Teilen aufgenommen oder hat kein Transkript.")
    );
    let files: Vec<PathBuf> = crate::history::listed_audio(path, &text, &paths::recordings_dir()).into_iter().filter(|p| p.is_file()).collect();
    anyhow::ensure!(!files.is_empty(), t("The audio of this conversation is no longer there.", "Das Audio dieses Gesprächs ist nicht mehr da."));
    // "mic.flac" in a recording folder; "<date>_<title>_mic.m4a" beside a note.
    let track = |name: &str| {
        files.iter().find(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).is_some_and(|s| s == name || s.ends_with(&format!("_{name}"))))
    };
    let (mic, system) = match (track("mic"), track("system")) {
        (Some(m), Some(s)) => (Some(m), s),
        _ => (None, &files[0]),
    };
    let window = system.parent().map(callnames::marks).unwrap_or_default();
    // The rule for one-to-one calls goes by the call window's title, which the user may have renamed since.
    let call_title = system.parent().and_then(|d| recorder::Session::load(d).ok()).map(|s| s.title).or_else(|| note::title(&text)).unwrap_or_default();

    std::fs::create_dir_all(work)?;
    let invited = note::front_list(&text, "invited");
    let mut settings = config.transcription.clone();
    // First, for of a long list only the beginning is used.
    settings.vocabulary.splice(0..0, note::full_names(&invited));
    let transcript = (|| {
        let wav = |file: &Path, name: &str| -> Result<(PathBuf, f64)> {
            let out = work.join(name);
            let seconds = audio_file::convert(file, &out)?;
            Ok((out, seconds))
        };
        let Some(mic) = mic else { return transcribe_import(system, work, &settings, progress, cancel) };
        let mic = Some(wav(mic, "mic.wav")?);
        let (system, seconds) = wav(system, "system.wav")?;
        let mut transcript = transcribe::transcribe_call(mic.as_ref().map(|(p, _)| p.as_path()), Some(&system), &window, &settings, progress, cancel)?;
        if config.transcription.people == 0 && mic.is_some() && !transcript.room && one_to_one(&invited, &call_title, &window) {
            one_voice_unless_clear(&mut transcript);
        }
        Ok::<_, anyhow::Error>((seconds, transcript))
    })();
    let _ = std::fs::remove_dir_all(work);
    let (seconds, transcript) = transcript?;

    let lines = lines(&transcript);
    let mut kept = HashMap::new();
    // That took a while, and meanwhile the note may have been given another name.
    let path = &note::find_moved(path, &text).unwrap_or_else(|| path.to_path_buf());
    // The note may have changed meanwhile (a summary, the user's own notes): the transcript goes into it as it is now.
    note::update(path, |now| {
        kept = note::kept_names(now, &lines);
        note::retranscribed(now, &lines, model).unwrap_or_else(|| now.to_string())
    })?;
    spoken::keep(&files[0], &transcript.lines);
    // A name that stayed keeps its voice too.
    let prints = transcript.voiceprints.clone().into_iter().map(|(label, print)| (kept.get(&label).cloned().unwrap_or(label), print)).collect();
    keep_voices(path, prints, config);
    let app = note::front_value(&text, "app");
    if mic.is_some() && let Some(name) = one_caller(&transcript, &call_title, app.as_deref(), &invited) {
        let _ = note::update(path, |text| names::add_suggested_name(text, &Speaker::Others.label(), &name));
    }
    let day = note::front_value(&text, "date")
        .and_then(|d| time::Date::parse(&d, time::macros::format_description!("[year]-[month]-[day]")).ok())
        .unwrap_or_else(|| note::local_now().date());
    Ok((seconds, day, path.clone()))
}

/// Turns an audio or video file into what a note is made of, or takes over the transcript another program made of it (the
/// command line's `--transcribe` calls this too).
/// `work` names the scratch folder in the recordings folder, which is gone again when this returns.
pub fn import(file: &Path, work: &str, config: &Config, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<(note::Meeting, Transcript, f64)> {
    if let Some(brought) = foreign::read(file)? {
        let start = file_time(brought.audio.as_deref().unwrap_or(file));
        let spoken = brought.lines.iter().fold(0.0, |end: f64, line| end.max(line.end.into()));
        let seconds = brought.audio.as_deref().and_then(audio_file::stated_duration).unwrap_or(spoken);
        let meeting = note::Meeting {
            title: file_title(file),
            app: None,
            call_start: start,
            start,
            end: start + time::Duration::seconds_f64(seconds),
            model: brought.by.into(),
            audio: brought.audio.into_iter().collect(),
            recovered: false,
            pauses: Vec::new(),
            remark: String::new(),
        };
        return Ok((meeting, Transcript { lines: brought.lines, told_apart: true, ..Default::default() }, seconds));
    }
    let work = paths::recordings_dir().join(work);
    std::fs::create_dir_all(&work)?;
    let transcript = transcribe_import(file, &work, &config.transcription, progress, cancel);
    let _ = std::fs::remove_dir_all(&work);
    let (seconds, transcript) = transcript?;
    let start = file_time(file);
    let meeting = note::Meeting {
        title: file_title(file),
        app: None,
        call_start: start,
        start,
        end: start + time::Duration::seconds_f64(seconds),
        model: models::selected(&config.transcription.model).name.to_string(),
        // The original stays where it is; the note only points to it.
        audio: vec![file.to_path_buf()],
        recovered: false,
        pauses: Vec::new(),
        remark: audio_file::cut_short(file, seconds).unwrap_or_default(),
    };
    Ok((meeting, transcript, seconds))
}

/// The length and transcript of one audio file. Where left and right are the two sides of a call or an interview, each is
/// heard by itself: who said what is known then, and nothing is lost when both talk at once. `work` is a scratch folder.
fn transcribe_import(file: &Path, work: &Path, settings: &config::Transcription, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<(f64, Transcript)> {
    // A file that cannot be read says so in `convert`.
    if !settings.separate_speakers || settings.people == 1 || !audio_file::two_sides(file).unwrap_or(false) {
        let wav = work.join("audio.wav");
        let seconds = audio_file::convert(file, &wav)?;
        return Ok((seconds, transcribe::transcribe_file(&wav, settings, progress, cancel)?));
    }
    log::info!("left and right are two sides of a talk");
    let (left, right) = (work.join("left.wav"), work.join("right.wav"));
    let seconds = audio_file::convert_channel(file, Some(0), &left)?;
    audio_file::convert_channel(file, Some(1), &right)?;
    // With two people it is one on each side; how more of them are spread nobody said.
    let settings = config::Transcription { people: u8::from(settings.people == 2), ..settings.clone() };
    let mut side = |own: &Path, other: &Path, from: f32| {
        let mut side = transcribe::transcribe_side(own, other, &settings, &mut |p| progress(from + p / 2.0), cancel)?;
        one_voice_unless_clear(&mut side);
        Ok::<_, anyhow::Error>(side)
    };
    let sides = [side(&left, &right, 0.0)?, side(&right, &left, 0.5)?];
    Ok((seconds, transcribe::join_sides(sides)))
}

/// The automatic summary of a note, as one more job: the line says so, "Abbrechen" stops it.
fn summarise(id: JobId, note: &Path, config: &Config, cancel: &AtomicBool, events: &impl Fn(Event)) -> Result<Outcome> {
    events(Event::Status { id, text: crate::i18n::t("Summarising …", "Wird zusammengefasst …").into() });
    let names: Vec<&str> = crate::detect::APPS.iter().map(|a| a.name).collect();
    let options = summary::service::Options { template: None, vocabulary: &config.transcription.vocabulary, app_names: &names };
    let mut ctl = summary::Ctl::new(cancel).on_status(|text| events(Event::Status { id, text: text.to_string() }));
    let (over, gave_way) = (AtomicBool::new(false), AtomicBool::new(false));
    let result = std::thread::scope(|s| {
        // The next call began: a language model beside it would leave a small computer no memory.
        let watch = s.spawn(|| {
            while !over.load(Ordering::Relaxed) {
                if summary::provider(config) == summary::Provider::Local && call_needs_it(1.0) {
                    log::info!("job {id} makes room for the call");
                    gave_way.store(true, Ordering::Relaxed);
                    cancel.store(true, Ordering::Relaxed);
                    // It reads a long call for a minute without a word; the memory is needed now.
                    summary::local::stop();
                    return;
                }
                std::thread::park_timeout(Duration::from_secs(2));
            }
        });
        let result = summary::service::summarize_note(config, note, &options, &mut ctl);
        over.store(true, Ordering::Relaxed);
        watch.thread().unpark();
        result
    });
    match result {
        Err(_) if gave_way.load(Ordering::Relaxed) => {
            cancel.store(false, Ordering::Relaxed);
            Ok(Outcome::Later)
        }
        result => result.map(|_| Outcome::Summarised(note.to_path_buf())),
    }
}

/// Writes the note, and while the notes folder cannot be reached (a network drive that is away, a USB stick that
/// is out) waits and looks again instead of giving up: the transcript is done, and the audio stays until it fits.
/// `folder` is asked every time, so a folder the user changes meanwhile counts. Only "Abbrechen" ends the wait.
/// With "Recognise voices" on, the note's unnamed voices are kept (90 days), so naming "Participant 2" in it later
/// remembers that voice. A note transcribed again replaces the prints of its old voices, whose numbers no longer
/// fit.
fn keep_voices(path: &Path, prints: HashMap<String, Vec<f32>>, config: &Config) {
    if !config.transcription.remember_voices {
        return;
    }
    if let Err(e) = crate::speakers::VoiceLibrary::update(|lib| lib.keep_recent(path, prints)) {
        log::warn!("the voices of the note were not kept: {e:#}");
    }
}

/// What the user typed during the call. A virus scanner can hold the file for a moment, and "cannot be read" is not
/// "nothing typed": then an error, and the file stays.
fn typed_notes(dir: &Path) -> std::io::Result<String> {
    let file = dir.join("notes.txt");
    for _ in 0..5 {
        match std::fs::read_to_string(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => log::warn!("the typed notes cannot be read: {e}"),
            read => return Ok(read.unwrap_or_default()),
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    std::fs::read_to_string(&file)
}

/// The notes typed during the call, into the note. A note that was just created can be held for a moment by a
/// virus scanner or a sync client, so it is tried a few times; if the note still cannot be replaced, the notes
/// go into a text file next to it. Returns whether they are safe in one of the two.
fn add_typed_notes(path: &Path, typed: &str) -> bool {
    for attempt in 0..5 {
        match note::update(path, |text| note::apply_my_notes(text, typed)) {
            Ok(_) => return true,
            Err(e) => {
                log::warn!("the user's notes were not added to the note (try {}): {e:#}", attempt + 1);
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
    let beside = path.with_extension(crate::i18n::t("my notes.txt", "Meine Notizen.txt"));
    std::fs::write(&beside, typed).inspect_err(|e| log::warn!("the user's notes could not be kept beside the note either: {e:#}")).is_ok()
}

fn write_when_reachable(folder: impl Fn() -> PathBuf, meeting: &note::Meeting, lines: &[Line], cancel: &AtomicBool, every: Duration, mut waiting: impl FnMut()) -> Result<PathBuf> {
    loop {
        let dir = folder();
        match std::fs::create_dir_all(&dir) {
            Ok(()) => return note::write(&dir, meeting, lines),
            Err(e) => log::warn!("notes folder unreachable: {e}"),
        }
        waiting();
        let until = std::time::Instant::now() + every;
        while std::time::Instant::now() < until {
            if cancel.load(Ordering::Relaxed) {
                return Err(transcribe::Cancelled.into());
            }
            std::thread::sleep(Duration::from_millis(200).min(every));
        }
    }
}

/// Downloads whatever the selected model, the speech detector and the speaker models still need.
pub fn ensure_models(config: &Config, cancel: &AtomicBool, progress: &mut dyn FnMut(Option<u8>, String)) -> Result<()> {
    let model = models::selected(&config.transcription.model);
    for file in models::missing(model, config.transcription.separate_speakers) {
        log::info!("downloading model file {}", file.name());
        // The cause goes into the one line the window shows ("offline mode", "no connection", a proxy refusing):
        // the file name alone tells the user nothing to do.
        mend::fetch(file, |p| progress(p.percent(), p.text()), cancel).map_err(|e| {
            if cancel.load(Ordering::Relaxed) {
                e
            } else if e.is::<crate::http::Offline>() {
                // Everything there is to say, in the one line at the recording.
                anyhow::anyhow!(crate::i18n::t(
                    "A model is missing, and offline mode is on. Bring it in from a stick under Settings → Privacy, or load it once under Settings → Transcription.",
                    "Ein Modell fehlt, und der Offline-Modus ist an. Lies es unter Einstellungen → Datenschutz von einem Stick ein, oder lade es einmal unter Einstellungen → Transkription.",
                ))
            } else {
                anyhow::anyhow!("{} {}: {e:#}", crate::i18n::t("Could not download", "Konnte nicht laden:"), file.name())
            }
        })?;
    }
    Ok(())
}

/// A call whose window is named after one person: the other side is one voice, unless speaker separation found a
/// second voice that really talks (a fifth of the other side's speech and at least half a minute). One-to-one calls
/// on a compressed line came out as two to ten voices; a group call that happens to carry a person's name in its
/// window keeps its voices.
fn one_voice_unless_clear(t: &mut Transcript) {
    let me = transcribe::me_label();
    let beside = std::mem::take(&mut t.beside);
    let theirs = |speaker: &String| speaker != me && !beside.contains(speaker);
    let mut talk: HashMap<String, f32> = HashMap::new();
    for l in t.lines.iter().filter(|l| theirs(&l.speaker)) {
        *talk.entry(l.speaker.clone()).or_default() += l.end - l.start;
    }
    let total: f32 = talk.values().sum();
    // Names from the call's own window say it better than the voices do: two of them stay, one takes the rest along. One
    // on a few words only is a saved voice that sounded like them.
    let names: Vec<&String> = talk.keys().filter(|s| matches!(speaker(s), Speaker::Named(_))).collect();
    let other = match names[..] {
        [one] if talk[one] >= 0.2 * total => one.clone(),
        [] | [_] => transcribe::others_label().to_string(),
        _ => return,
    };
    let mut shares: Vec<f32> = talk.values().copied().collect();
    shares.sort_by(|a, b| b.total_cmp(a));
    if shares.get(1).is_some_and(|&second| second >= 0.2 * total && second >= 30.0) {
        return;
    }
    // The one voice's print goes along: that of whoever talked most.
    let most = t.voiceprints.keys().filter(|l| theirs(l)).max_by(|a, b| talk.get(*a).unwrap_or(&0.0).total_cmp(talk.get(*b).unwrap_or(&0.0))).cloned();
    let print = most.and_then(|label| t.voiceprints.remove(&label));
    t.voiceprints.retain(|label, _| !theirs(label));
    t.voiceprints.extend(print.map(|p| (other.clone(), p)));
    for l in t.lines.iter_mut().filter(|l| theirs(&l.speaker)) {
        l.speaker = other.clone();
    }
}

/// The caller's name from the invitation or the window when the other side spoke with one voice. Speaker separation numbers
/// two or more voices; not told apart, "Teilnehmer" may be several people, so then nothing is suggested. One word is
/// a name only in a phone or chat app: "Mia" calls on WhatsApp, "Jahresplanung" is an appointment.
fn one_caller(t: &Transcript, title: &str, app: Option<&str>, invited: &[String]) -> Option<String> {
    let speakers: Vec<Speaker> = lines(t).into_iter().map(|l| l.speaker).collect();
    let one_voice = t.told_apart && speakers.contains(&Speaker::Others) && !speakers.iter().any(|s| matches!(s, Speaker::Participant(_)));
    let name = || match invited {
        [one] if !one.contains('@') => Some(one.clone()),
        _ => names::caller_name(title).filter(|name| name.contains(' ') || crate::detect::APPS.iter().any(|a| a.group == crate::detect::Group::Phone && app == Some(a.short))),
    };
    one_voice.then(name).flatten()
}

/// The transcription's speaker labels become the note's speakers.
pub fn lines(t: &Transcript) -> Vec<Line> {
    t.lines
        .iter()
        .map(|l| Line { start: l.start as f64, end: l.end as f64, speaker: speaker(&l.speaker), text: l.text.clone() })
        .collect()
}

fn speaker(label: &str) -> Speaker {
    if label == transcribe::me_label() {
        return Speaker::Me;
    }
    if label == transcribe::others_label() {
        return Speaker::Others;
    }
    for prefix in ["Participant ", "Teilnehmer "] {
        if let Some(n) = label.strip_prefix(prefix).and_then(|n| n.parse().ok()) {
            return Speaker::Participant(n);
        }
    }
    Speaker::Named(label.to_string())
}

/// "Sprachnachricht von Jonas.opus" -> "Sprachnachricht von Jonas".
fn file_title(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| crate::i18n::t("File", "Datei").into())
}

/// When the file was made (its modification time), which is when the conversation in it happened far more
/// often than "now".
fn file_time(path: &Path) -> PrimitiveDateTime {
    let local = |t: std::time::SystemTime| {
        let utc = time::OffsetDateTime::from(t);
        let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
        let l = utc.to_offset(offset);
        PrimitiveDateTime::new(l.date(), l.time())
    };
    std::fs::metadata(path).and_then(|m| m.modified()).map(local).unwrap_or_else(|_| note::local_now())
}

/// The message for the history line: the first sentence a person can act on, without the chain of causes.
fn plain(e: &anyhow::Error) -> String {
    note::no_room(e).map_or_else(|| e.to_string(), String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaker_labels_map_to_note_speakers() {
        assert_eq!(speaker(transcribe::me_label()), Speaker::Me);
        assert_eq!(speaker("Teilnehmer 2"), Speaker::Participant(2));
        assert_eq!(speaker("Participant 3"), Speaker::Participant(3));
        assert_eq!(speaker("Mia"), Speaker::Named("Mia".into()));
    }

    fn meeting() -> note::Meeting {
        let t = time::macros::datetime!(2026-12-19 10:00);
        note::Meeting { title: "Call".into(), app: None, call_start: t, start: t, end: t + time::Duration::minutes(5), model: "m".into(), audio: Vec::new(), recovered: false, pauses: Vec::new(), remark: String::new() }
    }

    #[test]
    fn a_call_named_after_a_person_keeps_a_second_voice_only_when_it_really_talks() {
        let _german = crate::i18n::test_language(true);
        let line = |start: f32, end: f32, who: &str| transcribe::Line { start, end, speaker: who.into(), text: "x".into(), words: vec![start] };
        let call = |second: f32| Transcript {
            lines: vec![line(0.0, 5.0, "Ich"), line(5.0, 200.0, "Teilnehmer 1"), line(200.0, 200.0 + second, "Teilnehmer 2")],
            ..Default::default()
        };
        // A phantom: 8 s of 203 s.
        let mut one = call(8.0);
        one_voice_unless_clear(&mut one);
        assert!(one.lines.iter().skip(1).all(|l| l.speaker == "Teilnehmer"), "{:?}", one.lines);
        assert_eq!(one.lines[0].speaker, "Ich");
        // A second person who talks two minutes: a group call that carries a person's name.
        let mut two = call(120.0);
        one_voice_unless_clear(&mut two);
        assert_eq!(two.lines[2].speaker, "Teilnehmer 2");
        // The one voice keeps the print of whoever talked most, and a saved name on the phantom does not take the call over.
        let mut tom = call(8.0);
        tom.lines[2].speaker = "Tom".into();
        tom.voiceprints = [("Teilnehmer 1".to_string(), vec![1.0]), ("Tom".to_string(), vec![2.0])].into();
        one_voice_unless_clear(&mut tom);
        assert!(tom.lines.iter().skip(1).all(|l| l.speaker == "Teilnehmer"), "{:?}", tom.lines);
        assert_eq!(tom.voiceprints, [("Teilnehmer".to_string(), vec![1.0])].into());
        // A colleague at the user's own microphone is no phantom.
        let mut beside = call(8.0);
        beside.lines.push(line(210.0, 240.0, "Teilnehmer 3"));
        beside.beside = vec!["Teilnehmer 3".into()];
        one_voice_unless_clear(&mut beside);
        assert_eq!(beside.lines.iter().map(|l| l.speaker.as_str()).collect::<Vec<_>>(), ["Ich", "Teilnehmer", "Teilnehmer", "Teilnehmer 3"]);
        // The window named the voice: the phantom goes to that name, and only its voiceprint stays.
        let mut named = call(8.0);
        named.lines[1].speaker = "Mia Schulz".into();
        named.voiceprints = [("Mia Schulz".to_string(), vec![1.0]), ("Teilnehmer 2".to_string(), vec![2.0])].into();
        one_voice_unless_clear(&mut named);
        assert_eq!(named.lines[2].speaker, "Mia Schulz");
        assert_eq!(named.voiceprints.len(), 1);
        let mut both = call(8.0);
        (both.lines[1].speaker, both.lines[2].speaker) = ("Mia Schulz".into(), "Ben Vogt".into());
        one_voice_unless_clear(&mut both);
        assert_eq!(both.lines[2].speaker, "Ben Vogt");
    }

    #[test]
    fn a_note_comes_before_a_summary_and_both_can_wait_for_the_call() {
        let (tx, rx) = channel();
        let job = |id, source| Job { id, source, cancel: Default::default() };
        let summary = |id| job(id, Source::Summary { note: "a.md".into(), title: "A".into() });
        tx.send(summary(1)).unwrap();
        tx.send(summary(2)).unwrap();
        tx.send(job(3, Source::File("b.wav".into()))).unwrap();
        let mut waiting = VecDeque::new();
        let (looks, tx_count) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
        let waits = |_: &Job| looks.replace(looks.get() + 1) < 3;
        assert_eq!(next_job(&rx, &mut waiting, waits, Duration::from_millis(1)).unwrap().id, 3);
        assert_eq!(looks.get(), 4, "looked again until there was room");
        let order: Vec<_> = (0..2).map(|_| next_job(&rx, &mut waiting, |_| false, Duration::ZERO).unwrap().id).collect();
        assert_eq!(order, [1, 2]);
        // A folder full of files is waiting when a call ends: its note comes next.
        let t = time::macros::datetime!(2026-12-19 10:00);
        let meta = CallMeta { title: "Call".into(), app: None, call_start: t, start: t, end: t, recovered: false, pauses: Vec::new() };
        for source in [Source::Summary { note: "a.md".into(), title: "A".into() }, Source::File("c.wav".into()), Source::File("d.wav".into()), Source::Call { dir: "1".into(), meta }] {
            tx.send(job(4 + tx_count.replace(tx_count.get() + 1), source)).unwrap();
        }
        let order: Vec<_> = (0..4).map(|_| next_job(&rx, &mut waiting, |_| false, Duration::ZERO).unwrap().id).collect();
        assert_eq!(order, [7, 5, 6, 4]);
        drop(tx);
        assert!(next_job(&rx, &mut waiting, |_| false, Duration::ZERO).is_none());
    }

    #[test]
    fn an_appointments_title_is_no_person() {
        let several = ["Mia Schulz".to_string(), "Ben Vogt".to_string()];
        assert!(one_to_one(&[], "Mia Schulz", &[]) && one_to_one(&several[..1], "Mia Schulz", &[]));
        assert!(!one_to_one(&[], "Jahresplanung", &[]) && !one_to_one(&several, "Mia Schulz", &[]));
        assert!(!one_to_one(&[], "Produkt Vorstellung", &[]));
        let shown = [callnames::Mark { others: several.to_vec(), ..Default::default() }];
        assert!(!one_to_one(&[], "Contoso Nord", &shown) && one_to_one(&[], "Mia Schulz", &[callnames::Mark { others: several[..1].to_vec(), ..Default::default() }]));
        let call = Transcript { lines: vec![transcribe::Line { start: 0.0, end: 5.0, speaker: transcribe::others_label().into(), text: "x".into(), words: vec![0.0] }], told_apart: true, ..Default::default() };
        let name = |title: &str, app: &str| one_caller(&call, title, Some(app), &[]);
        assert_eq!((name("Jahresplanung", "Teams"), name("Mia", "WhatsApp"), name("Mia Schulz", "Teams")), (None, Some("Mia".into()), Some("Mia Schulz".into())));
    }

    #[test]
    fn quitting_while_a_recording_is_transcribed_is_no_crash() {
        let dir = tempfile::tempdir().unwrap();
        recorder::Session { tries: 1, ..Default::default() }.save(dir.path()).unwrap();
        count_try(dir.path(), 1);
        assert_eq!(recorder::Session::load(dir.path()).unwrap().tries, 2);
        *TAKEN_UP.lock().unwrap() = Some(dir.path().to_path_buf());
        let_go();
        let_go();
        assert_eq!(recorder::Session::load(dir.path()).unwrap().tries, 1, "taken back once");
    }

    /// "Neu transkribieren" from start to end with the installed models: a note whose transcript is wrong gets
    /// the words of its kept recording, and the user's own notes stay.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn a_note_is_transcribed_again_from_its_recording() {
        use crate::transcribe::live::say;
        let dir = tempfile::tempdir().unwrap();
        let (mic, system) = (dir.path().join("mic.wav"), dir.path().join("system.wav"));
        say(&system, &[("Katja", "Guten Morgen. Das Angebot für die Kanzlei Müller ist fertig und geht heute raus.")]);
        say(&mic, &[("Stefan", "Sehr gut, dann schicke ich am Nachmittag die Rechnung.")]);
        let m = note::Meeting { title: "Weekly".into(), audio: vec![mic, system], ..meeting() };
        let path = note::write(&dir.path().join("notes"), &m, &[Line { start: 0.0, end: 1.0, speaker: Speaker::Others, text: "Falsch gehört.".into() }]).unwrap();
        note::update(&path, |t| note::apply_my_notes(t, "- mein Punkt")).unwrap();

        let (seconds, day, written) = redo(&path, &dir.path().join("work"), &Config::default(), &mut |_| {}, &AtomicBool::new(false)).unwrap();
        let text = note::read(&path).unwrap();
        println!("{text}");
        assert!(seconds > 2.0 && day == m.call_start.date() && written == path);
        assert!(!text.contains("Falsch gehört"));
        assert!(text.contains("Angebot") && text.contains("Rechnung"), "both tracks are in the new transcript");
        assert!(text.contains("- mein Punkt"), "the user's notes stay");
        assert!(!dir.path().join("work").exists(), "the scratch folder is gone");
    }

    #[test]
    fn an_unreachable_notes_folder_is_waited_for_not_given_up_on() {
        let root = tempfile::tempdir().unwrap();
        // The "drive" is a file: nothing can be created below it until it goes away.
        let blocker = root.path().join("drive");
        std::fs::write(&blocker, b"x").unwrap();
        let (mut waited, cancel) = (0, AtomicBool::new(false));
        let path = write_when_reachable(|| blocker.join("Noforgetti"), &meeting(), &[], &cancel, Duration::from_millis(1), || {
            waited += 1;
            let _ = std::fs::remove_file(&blocker);
        })
        .unwrap();
        assert_eq!(waited, 1);
        assert!(path.starts_with(blocker.join("Noforgetti")) && path.is_file());
    }

    #[test]
    fn cancelling_ends_the_wait_with_the_audio_kept() {
        let root = tempfile::tempdir().unwrap();
        let blocker = root.path().join("drive");
        std::fs::write(&blocker, b"x").unwrap();
        let cancel = AtomicBool::new(true);
        let e = write_when_reachable(|| blocker.join("n"), &meeting(), &[], &cancel, Duration::from_secs(60), || {}).unwrap_err();
        assert!(e.downcast_ref::<transcribe::Cancelled>().is_some());
    }

    #[test]
    fn a_failed_recording_can_be_retried_or_discarded() {
        // No worker: the test plays the worker's part, so nothing depends on timing or on models.
        let (tx, rx) = channel();
        let pipeline = Pipeline(Arc::new(Inner { tx, next: AtomicU64::new(10), listed: Mutex::new(Vec::new()), summaries: Mutex::new(Vec::new()), failed: Mutex::new(HashMap::new()) }));
        let dir = tempfile::tempdir().unwrap();
        let call = dir.path().join("1");
        std::fs::create_dir_all(&call).unwrap();
        let t = time::macros::datetime!(2026-12-19 10:00);
        let meta = CallMeta { title: "Call".into(), app: None, call_start: t, start: t, end: t + time::Duration::minutes(5), recovered: false, pauses: Vec::new() };
        let source = Source::Call { dir: call.clone(), meta };
        pipeline.0.failed.lock().unwrap().insert(3, source);

        let again = pipeline.retry(3).expect("it can be retried");
        let job = rx.try_recv().expect("the same job is queued again");
        assert_eq!(job.id, again);
        assert!(matches!(&job.source, Source::Call { dir, .. } if *dir == call));
        assert!(pipeline.retry(3).is_none(), "only once per failure");
        assert!(call.exists(), "a failed recording keeps its audio");

        pipeline.0.failed.lock().unwrap().insert(4, job.source);
        pipeline.discard(4);
        assert!(!call.exists(), "Verwerfen deletes the audio");
    }

    #[test]
    fn a_job_that_waits_can_be_cancelled_at_once() {
        let (tx, rx) = channel();
        let inner = Arc::new(Inner { tx, next: AtomicU64::new(1), listed: Mutex::new(Vec::new()), summaries: Mutex::new(Vec::new()), failed: Mutex::new(HashMap::new()) });
        let pipeline = Pipeline(inner.clone());
        let t = time::macros::datetime!(2026-12-19 10:00);
        let meta = CallMeta { title: "Call".into(), app: None, call_start: t, start: t, end: t, recovered: false, pauses: Vec::new() };
        let call = pipeline.enqueue(Source::Call { dir: "1".into(), meta });
        let file = pipeline.enqueue(Source::File("a.wav".into()));
        let running = pipeline.enqueue(Source::File("b.wav".into()));
        assert!(inner.begin(running).is_some());
        assert_eq!(pipeline.cancel(running), Stopped::Soon, "the worker says when it is over");
        // A recording stays and can be tried again, a file is simply left alone.
        assert_eq!((pipeline.cancel(call), pipeline.cancel(file)), (Stopped::AtOnce { kept: true }, Stopped::AtOnce { kept: false }));
        assert!(pipeline.holds_recording(call) && !pipeline.holds_recording(file));
        let jobs: Vec<Job> = rx.try_iter().collect();
        assert!(inner.begin(jobs[0].id).is_none() && inner.begin(jobs[1].id).is_none(), "the worker passes them over");
        // Renamed while it waits: the worker finds it under its new name.
        let again = pipeline.enqueue(Source::Redo { note: "old.md".into(), title: "A".into(), people: 0 });
        pipeline.note_moved(Path::new("old.md"), Path::new("new.md"));
        assert!(matches!(inner.begin(again), Some(Source::Redo { note, .. }) if note == Path::new("new.md")));
        // And while it runs, or once it has failed: "try again" would look for a file that is gone.
        inner.failed.lock().unwrap().insert(99, Source::Redo { note: "new.md".into(), title: "A".into(), people: 0 });
        pipeline.note_moved(Path::new("new.md"), Path::new("newer.md"));
        let is_newer = |source: Option<&Source>| matches!(source, Some(Source::Redo { note, .. }) if note == Path::new("newer.md"));
        assert!(is_newer(inner.listed.lock().unwrap().iter().find(|j| j.id == again).map(|j| &j.source)));
        assert!(is_newer(inner.failed.lock().unwrap().get(&99)));
        assert!(pipeline.retry(call).is_some() && pipeline.retry(file).is_none());
    }

    #[test]
    fn file_titles_drop_the_extension() {
        assert_eq!(file_title(Path::new("C:/x/Sprachnachricht von Jonas.opus")), "Sprachnachricht von Jonas");
    }
}
