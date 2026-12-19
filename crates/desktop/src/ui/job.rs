//! Runs one long model job (summary, translation, answer) on its own thread and hands what it reports (status
//! lines, streamed text, the end) to a view or the model, which updates itself from it.

use anyhow::Result;
use gpui_kit::*;
use noforgetti_core::summary::Ctl;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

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
