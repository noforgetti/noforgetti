//! Runs one long model job (summary, translation, answer) on its own thread and hands what it reports (status
//! lines, streamed text, the end) to a view or the model, which updates itself from it.

use crate::app::{self, Model, Tone};
use anyhow::Result;
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::i18n::t;
use noforgetti_core::note;
use noforgetti_core::summary::{self, Ctl, service};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

pub enum Progress<T> {
    Status(String),
    /// The next piece of the answer as it streams in.
    Text(String),
    Done(Result<T>),
}

/// Starts `work` on a thread. `cancel` is the flag behind the "Abbrechen" button.
pub fn spawn<T: Send + 'static>(cancel: Arc<AtomicBool>, work: impl FnOnce(&mut Ctl) -> Result<T> + Send + 'static) -> async_channel::Receiver<Progress<T>> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        // A Mac slows down an app whose window is closed, and goes to sleep while nobody touches it.
        #[cfg(target_os = "macos")]
        let _awake = noforgetti_core::mac::KeepAwake::new("Noforgetti writes a summary");
        let (status, text) = (tx.clone(), tx.clone());
        let mut ctl = Ctl::new(&cancel)
            .on_status(move |s| {
                let _ = status.send_blocking(Progress::Status(s.to_string()));
            })
            .on_text(move |piece| {
                let _ = text.send_blocking(Progress::Text(piece.to_string()));
            });
        let result = work(&mut ctl);
        drop(ctl);
        let _ = tx.send_blocking(Progress::Done(result));
    });
    rx
}

/// Delivers the job's reports to `handle` on the UI thread until it is done or `owner` is gone.
pub fn pump<V: 'static, T: Send + 'static>(
    rx: async_channel::Receiver<Progress<T>>,
    cx: &mut Context<V>,
    handle: impl Fn(&mut V, Progress<T>, &mut Context<V>) + 'static,
) {
    cx.spawn(async move |this, cx| {
        while let Ok(progress) = rx.recv().await {
            let done = matches!(progress, Progress::Done(_));
            if this.update(cx, |this, cx| handle(this, progress, cx)).is_err() || done {
                break;
            }
        }
    })
    .detach();
}

/// The reason in words, or none when the user cancelled (nothing red for that).
pub fn failure(e: &anyhow::Error) -> Option<String> {
    (!e.is::<noforgetti_core::summary::Cancelled>()).then(|| format!("{e:#}"))
}

// ---- Summaries asked for by hand --------------------------------------------------------------------------------------

/// A summary the user asked for. It belongs to the model and not to the page: the note may be left, or the window closed, long
/// before it is written.
pub struct ByHand {
    pub note: PathBuf,
    pub status: String,
    pub text: String,
    pub cancel: Arc<AtomicBool>,
    /// The summary it replaces, as the note had it when this one began.
    pub before: Option<String>,
    pub ended: Option<Ended>,
}

pub enum Ended {
    Written,
    Cancelled,
    Failed(String),
}

/// Says that nobody waits for it any more. A model on this computer that does not even notice is stopped after a while.
pub fn cancel(flag: &Arc<AtomicBool>) {
    flag.store(true, Ordering::Relaxed);
    let running: Weak<AtomicBool> = Arc::downgrade(flag);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        if running.strong_count() > 0 {
            summary::local::interrupt();
        }
    });
}

impl Model {
    /// "Zusammenfassen" on the page of a note.
    pub fn summarise_by_hand(&mut self, config: Config, note: PathBuf, template: Option<String>, cx: &mut Context<Self>) {
        let cancel = Arc::new(AtomicBool::new(false));
        self.note_work.retain(|(_, work)| work.strong_count() > 0);
        self.note_work.push((note.clone(), Arc::downgrade(&cancel)));
        self.by_hand.push(ByHand {
            note: note.clone(),
            status: t("Summarising …", "Fasse zusammen …").into(),
            text: String::new(),
            cancel: cancel.clone(),
            before: note::read(&note).ok().and_then(|text| summary::summary_section(&text).map(str::to_string)),
            ended: None,
        });
        let words = config.transcription.vocabulary.clone();
        let flag = Arc::downgrade(&cancel);
        let rx = spawn(cancel, move |ctl| {
            let app_names: Vec<&str> = noforgetti_core::detect::APPS.iter().map(|a| a.name).collect();
            let options = service::Options { template: template.as_deref(), vocabulary: &words, app_names: &app_names };
            service::summarize_note(&config, &note, &options, ctl)
        });
        pump(rx, cx, move |m: &mut Model, p, cx| m.by_hand_says(&flag, p, cx));
        cx.notify();
    }

    fn by_hand_says(&mut self, flag: &Weak<AtomicBool>, p: Progress<service::Summarised>, cx: &mut Context<Self>) {
        let Some(job) = self.by_hand.iter_mut().find(|job| flag.ptr_eq(&Arc::downgrade(&job.cancel))) else { return };
        let cancelled = job.cancel.load(Ordering::Relaxed);
        match p {
            Progress::Status(_) if cancelled => {}
            Progress::Status(status) => job.status = status,
            Progress::Text(piece) => job.text.push_str(&piece),
            Progress::Done(result) => {
                job.ended = Some(match result {
                    Ok(_) => Ended::Written,
                    Err(e) => failure(&e).filter(|_| !cancelled).map_or(Ended::Cancelled, Ended::Failed),
                });
                // The page of the note, if it is open, takes it first.
                let note = job.note.clone();
                cx.notify();
                return cx.defer(move |cx| ended_unseen(&note, cx));
            }
        }
        cx.notify();
    }

    /// The summary of this note that has ended, once.
    pub fn take_ended(&mut self, note: &Path) -> Option<ByHand> {
        let i = self.by_hand.iter().position(|job| job.note == note && job.ended.is_some())?;
        Some(self.by_hand.remove(i))
    }

    /// The summary that was replaced while nobody looked at the note, once.
    pub fn take_replaced(&mut self, note: &Path) -> Option<String> {
        let i = self.replaced.iter().position(|(of, _)| of == note)?;
        Some(self.replaced.remove(i).1)
    }

    /// Nothing is written into a note that is gone.
    pub fn note_deleted(&mut self, note: &Path, cx: &mut Context<Self>) {
        self.by_hand.iter().filter(|job| job.note == note).for_each(|job| cancel(&job.cancel));
        for id in self.pipeline.summaries_of(note) {
            self.cancel_job(id, cx);
        }
    }
}

/// A summary ended and no page showed it: what it replaced is kept for the next look at the note, and a failure is said.
fn ended_unseen(note: &Path, cx: &mut App) {
    let model = app::model(cx);
    let Some(job) = model.update(cx, |m, _| m.take_ended(note)) else { return };
    let title = noforgetti_core::note::read(note).ok().and_then(|text| noforgetti_core::note::title(&text)).unwrap_or_default();
    match job.ended {
        Some(Ended::Written) => {
            model.update(cx, |m, cx| {
                m.replaced.retain(|(of, _)| of != note);
                m.replaced.extend(job.before.map(|before| (note.to_path_buf(), before)));
                m.refresh_history(cx);
            });
            if cx.active_window().is_none() {
                crate::notify::summary_ready(cx, note, &title);
            }
        }
        Some(Ended::Failed(why)) => {
            let what = t("The summary did not work", "Die Zusammenfassung hat nicht geklappt");
            let why = if title.is_empty() { why } else { format!("{title}: {why}") };
            model.update(cx, |m, cx| {
                m.say(Tone::Error, format!("{what}. {why}"));
                cx.notify();
            });
            crate::notify::system(cx, &format!("nf:note:{}", note.display()), what, &why);
        }
        Some(Ended::Cancelled) | None => {}
    }
}
