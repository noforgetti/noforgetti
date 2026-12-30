//! The daily audio clean-up: "Keep audio" (Recording settings) says how many days the recordings stay after
//! the note is written. Notes are never touched, and neither is audio Noforgetti did not record itself
//! (a transcribed voice message in Downloads): as with deleting a call, only files inside the recordings
//! folder go (`history::deletes_audio`). Audio of a call that is still being transcribed has no note yet,
//! so it is never listed here and never deleted.

use crate::history::Entry;
use std::path::{Component, Path};
use std::time::{Duration, SystemTime};

/// Deletes the audio of `entries` that is older than `days` (0 and negative values keep: 0 means the
/// pipeline already deleted it right after the note, -1 means forever). Returns how many files went.
pub fn delete_old_audio(entries: &[Entry], recordings: &Path, days: i32, now: SystemTime) -> usize {
    if days <= 0 {
        return 0;
    }
    let limit = Duration::from_secs(days as u64 * 86_400);
    let mut deleted = 0;
    for file in entries.iter().flat_map(|e| &e.parts).flat_map(|p| &p.audio) {
        let old = std::fs::metadata(file).and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > limit));
        if old && inside(file, recordings) && std::fs::remove_file(file).is_ok() {
            deleted += 1;
            drop_without_audio(file, recordings);
        }
    }
    if deleted > 0 {
        log::info!("Audio clean-up: {deleted} files older than {days} days deleted.");
    }
    deleted
}

/// Takes the words of calls that are older than `days` out of their notes ("Keep transcripts"; 0 and less keep them), and
/// their audio with it, from which they could be written down again. Only where a summary says what the call was about.
/// Returns how many notes changed.
pub fn delete_old_transcripts(entries: &[Entry], recordings: &Path, days: i32, today: time::Date) -> usize {
    let mut changed = 0;
    for entry in old_transcripts(entries, days, today) {
        let mut gone = false;
        let result = crate::note::update(&entry.path, |text| match crate::note::without_transcript(text, today) {
            Some(bare) => {
                gone = true;
                bare
            }
            None => text.to_string(),
        });
        match result {
            Ok(true) if gone => {
                changed += 1;
                for file in entry.parts.iter().flat_map(|p| &p.audio).filter(|f| inside(f, recordings)) {
                    crate::spoken::forget(file);
                    let _ = std::fs::remove_file(file);
                    drop_without_audio(file, recordings);
                }
            }
            Ok(_) => {}
            Err(e) => log::warn!("a transcript stays for now, its note could not be written: {e:#}"),
        }
    }
    if changed > 0 {
        log::info!("Transcript clean-up: {changed} transcripts older than {days} days deleted.");
    }
    changed
}

/// The calls `delete_old_transcripts` takes the words from.
pub fn old_transcripts(entries: &[Entry], days: i32, today: time::Date) -> impl Iterator<Item = &Entry> {
    entries.iter().filter(move |e| days > 0 && e.has_summary && !e.excerpt.is_empty() && (today - e.start.date()).whole_days() > i64::from(days))
}

fn has_audio(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut items| items.any(|i| i.is_ok_and(|i| i.path().extension().is_some_and(|e| e == "wav" || e == "flac"))))
}

/// What the user typed and no note could take in: it is kept for good.
fn has_typed(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("notes.txt")).is_ok_and(|t| !t.trim().is_empty())
}

/// Whether `dir` is the folder of a call that goes when `files` go: it holds no other audio and nothing typed.
pub(crate) fn holds_only(dir: &Path, files: &[std::path::PathBuf], recordings: &Path) -> bool {
    let audio = |f: &std::path::PathBuf| f.extension().is_some_and(|e| e == "wav" || e == "flac");
    inside(dir, recordings) && !has_typed(dir) && std::fs::read_dir(dir).is_ok_and(|items| items.flatten().map(|i| i.path()).filter(audio).all(|f| files.contains(&f)))
}

/// The folder of a call goes with its last audio file, and with it what else tells of the call: its title, who was
/// invited, when each word was said. `file` is the audio that just went.
fn drop_without_audio(file: &Path, recordings: &Path) {
    if let Some(dir) = file.parent().filter(|dir| inside(dir, recordings) && !has_audio(dir) && !has_typed(dir)) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A work folder of an import or a "transcribe again", not a recorded call.
pub(crate) fn is_scratch(dir: &Path) -> bool {
    dir.file_name().is_some_and(|n| ["import-", "redo-"].iter().any(|p| n.to_string_lossy().starts_with(p)))
}

/// Clears what notes cannot point at: leftovers of imports (older than a day: a running import works in one), and call folders that are finished (their note is
/// written or the call was thrown away) but hold no audio any more, or hold audio nobody asked to keep longer than
/// `days` (-1: kept for ever; 0, never keeping audio, also clears what an earlier setting kept). A folder that still
/// waits for its note is never removed.
pub fn sweep(recordings: &Path, days: i32, now_unix: u64) -> usize {
    let mut removed = 0;
    for dir in std::fs::read_dir(recordings).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let age = std::fs::metadata(&dir).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| now_unix.saturating_sub(t.as_secs()));
        // Work folders of an import or a "transcribe again" (left behind when the app ended in the middle).
        let import = age > 86_400 && is_scratch(&dir);
        let finished = crate::recorder::Session::load(&dir).ok().filter(|s| s.done);
        // "Never" (0) also clears audio kept under an earlier setting: who switches to never keeping audio means it.
        let expired = |s: &crate::recorder::Session| days == 0 || (days > 0 && now_unix > s.updated.saturating_add(days as u64 * 86_400));
        if !has_typed(&dir) && (import || finished.as_ref().is_some_and(|s| !has_audio(&dir) || expired(s))) && std::fs::remove_dir_all(&dir).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// True when `path` lies strictly inside `dir`; `..` never does (a hand-edited note must not reach elsewhere).
pub(crate) fn inside(path: &Path, dir: &Path) -> bool {
    if path.components().any(|c| c == Component::ParentDir) {
        return false;
    }
    let fold = |p: &Path| {
        let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        if cfg!(any(windows, target_os = "macos")) { p.to_string_lossy().to_lowercase().into() } else { p }
    };
    let (path, dir): (std::path::PathBuf, std::path::PathBuf) = (fold(path), fold(dir));
    path != dir && path.starts_with(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Part;
    use time::macros::datetime;

    fn entry(audio: Vec<std::path::PathBuf>) -> Entry {
        Entry {
            path: "n.md".into(),
            title: "t".into(),
            start: datetime!(2026-12-01 10:00),
            duration: time::Duration::minutes(5),
            app: None,
            parts: vec![Part { start: datetime!(2026-12-01 10:00), duration: time::Duration::minutes(5), audio }],
            excerpt: String::new(),
            model: String::new(),
            has_summary: true,
            recovered: false,
            project: None,
        }
    }

    #[test]
    fn only_old_audio_inside_the_recordings_folder_goes() {
        let root = tempfile::tempdir().unwrap();
        let recordings = root.path().join("recordings");
        let call = recordings.join("100");
        std::fs::create_dir_all(&call).unwrap();
        let (mic, system) = (call.join("mic.wav"), call.join("system.wav"));
        let foreign = root.path().join("Downloads").join("voice.wav");
        std::fs::create_dir_all(foreign.parent().unwrap()).unwrap();
        for f in [&mic, &system, &foreign] {
            std::fs::write(f, b"x").unwrap();
        }
        let entries = [entry(vec![mic.clone(), system.clone(), foreign.clone()])];
        let later = SystemTime::now() + Duration::from_secs(31 * 86_400);

        assert_eq!(delete_old_audio(&entries, &recordings, 30, SystemTime::now()), 0, "not old yet");
        assert_eq!(delete_old_audio(&entries, &recordings, -1, later), 0, "forever");
        assert_eq!(delete_old_audio(&entries, &recordings, 0, later), 0, "never keep is the pipeline's job");
        assert_eq!(delete_old_audio(&entries, &recordings, 30, later), 2);
        assert!(!mic.exists() && !system.exists() && !call.exists(), "the call's folder goes with its audio");
        assert!(foreign.exists(), "audio the user brought is theirs");
    }

    #[test]
    fn sweep_removes_only_finished_or_import_folders() {
        use crate::recorder::{Decision, Session, State};
        let root = tempfile::tempdir().unwrap();
        let make = |name: &str, done: bool, state: State, audio: bool, updated: u64| {
            let dir = root.path().join(name);
            std::fs::create_dir_all(&dir).unwrap();
            let mut s = Session::new("t", None, Decision::Kept, updated);
            (s.done, s.state, s.updated) = (done, state, updated);
            s.save(&dir).unwrap();
            if audio {
                std::fs::write(dir.join("mic.flac"), b"x").unwrap();
            }
        };
        let now = crate::recorder::unix_now();
        make("waiting", false, State::Stopped, true, 1); // no note yet: precious, however old
        make("crashed", false, State::Recording, true, 1);
        make("fresh", true, State::Stopped, true, now - 86_400); // kept audio inside its days
        make("old", true, State::Stopped, true, now - 31 * 86_400);
        make("empty", true, State::Stopped, false, now);
        make("typed", true, State::Stopped, false, 1);
        std::fs::write(root.path().join("typed/notes.txt"), "Preis nachfragen").unwrap(); // no note took it in
        std::fs::create_dir_all(root.path().join("import-7")).unwrap();
        std::fs::create_dir_all(root.path().join("redo-8")).unwrap();
        // Two days later: the scratch folders are stale by now, and "fresh" is still inside its 30 days.
        let later = now + 2 * 86_400;
        assert_eq!(sweep(root.path(), 30, later), 4);
        for kept in ["waiting", "crashed", "fresh"] {
            assert!(root.path().join(kept).exists(), "{kept}");
        }
        assert_eq!(sweep(root.path(), -1, later), 0, "forever keeps what has audio");
        assert_eq!(sweep(root.path(), 0, later), 1, "switched to never: the kept audio goes, the waiting stays");
        for kept in ["waiting", "crashed", "typed"] {
            assert!(root.path().join(kept).exists(), "{kept}");
        }
    }

    #[test]
    fn a_path_with_dotdot_is_not_inside() {
        assert!(!inside(Path::new("/a/recordings/../secret.wav"), Path::new("/a/recordings")));
        assert!(inside(Path::new("/a/recordings/1/mic.wav"), Path::new("/a/recordings")));
    }

    #[test]
    fn old_words_go_only_where_a_summary_stays() {
        let dir = tempfile::tempdir().unwrap();
        let recordings = dir.path().join("recordings");
        let folder = dir.path().join("notes").join(crate::note::MEETINGS_FOLDER);
        std::fs::create_dir_all(recordings.join("call")).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let (own, foreign) = (recordings.join("call").join("mic.flac"), dir.path().join("voice message.flac"));
        std::fs::write(&own, "x").unwrap();
        std::fs::write(&foreign, "x").unwrap();
        let summary = "## Summary\n\nWe agreed. [00:01]\n\n_AI summary by Qwen on 2026-10-01 10:10. Please review before sharing._\n\n";
        let note = |name: &str, day: &str, summary: &str, audio: &Path| {
            let text = format!("---\ntitle: \"{name}\"\ndate: {day}\nstart: 10:00\nsource: noforgetti\naudio:\n  - \"{}\"\ntags:\n  - meeting\n---\n\n# {name}\n\n> [!info] Recorded {day} 10:00–10:30 (30m)\n\n{summary}## Transcript\n\n**[00:00:01] Mia:** Secret.\n", audio.display().to_string().replace('\\', "\\\\"));
            std::fs::write(folder.join(format!("{name}.md")), text).unwrap();
        };
        note("old", "2026-10-01", summary, &own);
        note("foreign", "2026-10-01", summary, &foreign);
        note("bare", "2026-10-01", "", &own);
        note("new", "2026-12-20", summary, &own);
        let mut history = crate::history::History::new(&dir.path().join("notes"), &recordings);
        let today = time::macros::date!(2026 - 12 - 31);
        let entries = history.entries();
        assert_eq!(entries.len(), 4);
        for days in [-1, 0, 91] {
            assert_eq!(delete_old_transcripts(&entries, &recordings, days, today), 0, "{days}");
        }
        assert_eq!(old_transcripts(&entries, 90, today).count(), 2);
        assert_eq!(delete_old_transcripts(&entries, &recordings, 90, today), 2);
        let read = |name: &str| std::fs::read_to_string(folder.join(format!("{name}.md"))).unwrap();
        assert!(!read("old").contains("Secret") && read("old").contains("We agreed.") && !read("foreign").contains("Secret"));
        assert!(read("bare").contains("Secret") && read("new").contains("Secret"));
        assert!(!own.exists() && foreign.exists(), "its own audio went, a file of the user's never does");
        let entries = history.entries();
        assert_eq!((entries.len(), delete_old_transcripts(&entries, &recordings, 90, today)), (4, 0), "they stay in the history and are done");
    }
}
