//! `session.json` in every recording folder: what the audio files cannot say, written from the first
//! second on. After a crash it is what lets the next start turn the folder back into a note.

use super::wav;
use super::{RATE, Tracks};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub const FILE: &str = "session.json";
/// Lies in the folder of a recording the user has thrown away, for as long as that cannot be deleted.
pub const DISCARDED: &str = "discarded";

/// "Fragen" mode: until the user has answered the card, a crash must still keep the recording.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    /// The card is still open (or there was none: "always record" and manual starts are `Kept`).
    #[default]
    Pending,
    Kept,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Still being recorded, or the app died while it was. Without a note either way: `find_waiting` looks for both.
    #[default]
    Recording,
    /// Finished cleanly or recovered; the files are valid and wait for the note.
    Stopped,
}

/// A pause, for the note: "(Aufnahme pausiert 14:10–14:14)".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pause {
    /// Where in the audio the pause fell, in seconds from its start (the paused time is not in the file).
    pub at: f64,
    /// Wall-clock start and end, Unix seconds. `to` is empty while paused.
    pub from: u64,
    pub to: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub version: u32,
    /// Unix seconds.
    pub started: u64,
    pub ended: Option<u64>,
    /// The detected app ("Teams"), if the call was detected; empty for a manual start.
    pub app: Option<String>,
    pub title: String,
    /// Who was invited, from the calendar's appointment for this call; names or mail addresses, not the user.
    pub people: Vec<String>,
    pub decision: Decision,
    pub state: State,
    pub pauses: Vec<Pause>,
    /// Seconds of audio on disk at the last update.
    pub audio_seconds: f64,
    pub updated: u64,
    /// The note is written (or the recording was thrown away): nothing is left to do for this folder. A
    /// stopped recording without it still waits for its note, e.g. after a failure or the app ending.
    pub done: bool,
    /// How often a start of the app took this recording up again. One that brings the app down while it is
    /// transcribed would otherwise do so at every start.
    pub tries: u32,
}

impl Session {
    pub fn new(title: &str, app: Option<String>, decision: Decision, now: u64) -> Self {
        Self { version: 1, started: now, app, title: title.to_owned(), decision, updated: now, ..Self::default() }
    }

    pub fn begin_pause(&mut self, at: f64, now: u64) {
        if self.pauses.last().is_none_or(|p| p.to.is_some()) {
            self.pauses.push(Pause { at, from: now, to: None });
        }
    }

    /// The computer slept for `seconds` until `now`: a pause nobody pressed.
    pub fn slept(&mut self, at: f64, seconds: f64, now: u64) {
        self.pauses.push(Pause { at, from: now.saturating_sub(seconds as u64), to: Some(now) });
    }

    pub fn end_pause(&mut self, now: u64) {
        if let Some(p) = self.pauses.last_mut().filter(|p| p.to.is_none()) {
            p.to = Some(now);
        }
    }

    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE);
        serde_json::from_str(&std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?)
            .with_context(|| format!("parse {}", path.display()))
    }

    /// Atomic (temp file, rename): a crash while saving never leaves half a file.
    pub fn save(&self, dir: &Path) -> Result<()> {
        let path = dir.join(FILE);
        let tmp = dir.join("session.json.tmp");
        let mut file = std::fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut file, serde_json::to_string_pretty(self)?.as_bytes())?;
        // On the disk before it takes the old one's place: after a power cut it would be there, but empty.
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, &path).with_context(|| format!("replace {}", path.display()))
    }
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A recording the app did not finish: it was killed, crashed or lost power.
#[derive(Debug)]
pub struct Unfinished {
    pub dir: PathBuf,
    pub session: Session,
}

/// The session in `dir`. One that cannot be read, with audio beside it, is a recording that something went wrong with: it
/// must not stay unseen.
fn load_or_guess(dir: &Path) -> Option<Session> {
    if let Ok(session) = Session::load(dir) {
        return Some(session);
    }
    let audio = ["mic.wav", "system.wav"].iter().find_map(|name| std::fs::metadata(dir.join(name)).ok())?;
    let began = audio.created().or_else(|_| audio.modified()).ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    log::warn!("{} has audio but no readable session file", dir.display());
    Some(Session::new("", None, Decision::Kept, began))
}

/// The folders of all calls recorded so far. "Transcribe again" cut off in the middle leaves both tracks in its work
/// folder: that is not a call nobody has written up.
pub fn folders(recordings_dir: &Path) -> Vec<PathBuf> {
    let items = std::fs::read_dir(recordings_dir).into_iter().flatten().flatten();
    items.filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).filter(|dir| !crate::retention::is_scratch(dir)).collect()
}

/// Every one of `folders` that has not become a note yet: crashed ones (state `Recording`) and finished ones whose
/// transcription failed, was cut off by the app ending, or could not write the note. Oldest first. Run
/// `recover` on each before using the audio. The folders are listed at start-up, before a new recording begins: only then
/// can none of them be live. Reading them may take its time after that (years of calls, a virus scanner).
pub fn find_waiting(folders: Vec<PathBuf>) -> Vec<Unfinished> {
    let thrown_away = |dir: &PathBuf| dir.join(DISCARDED).exists();
    folders.iter().filter(|dir| thrown_away(dir)).for_each(|dir| {
        if let Err(e) = std::fs::remove_dir_all(dir) {
            log::warn!("a discarded recording cannot be deleted yet: {e}");
        }
    });
    let mut found: Vec<Unfinished> = folders
        .into_iter()
        .filter(|dir| !thrown_away(dir))
        .filter_map(|dir| Some(Unfinished { session: load_or_guess(&dir)?, dir }))
        .filter(|u| !u.session.done)
        .collect();
    found.sort_by_key(|u| u.session.started);
    found
}

/// The note is written: this folder is only kept audio from now on, and the days it is kept count from here.
pub fn mark_done(dir: &Path) {
    match Session::load(dir) {
        Ok(mut s) => {
            s.done = true;
            s.updated = unix_now();
            if let Err(e) = s.save(dir) {
                log::warn!("could not mark a recording as finished: {e:#}");
            }
        }
        Err(e) => log::warn!("recording folder without a session: {e:#}"),
    }
}

/// Makes a crashed recording usable: repairs both WAV headers from the file lengths, pads the shorter
/// track so both are equally long, and marks the session stopped. Nothing but the last second or so is lost.
/// An error, with everything left as it is, when a file is held by another program: the next start tries again.
pub fn recover(dir: &Path) -> Result<Tracks> {
    let mut session = load_or_guess(dir).unwrap_or_else(|| Session::new("", None, Decision::Kept, unix_now()));
    let (mic, system) = (dir.join("mic.wav"), dir.join("system.wav"));
    // A track that is missing or damaged counts as empty, so the other one is still saved; the damaged file stays beside it.
    let mut lengths = Vec::new();
    for path in [&mic, &system] {
        lengths.push(match wav::repair(path) {
            Ok(len) => len,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {
                log::warn!("track {} could not be repaired ({e}); starting it empty", path.display());
                if e.kind() == ErrorKind::InvalidData {
                    std::fs::rename(path, path.with_extension("broken.wav"))?;
                }
                wav::WavWriter::create(path)?.finalize()?;
                0
            }
            Err(e) => return Err(e).with_context(|| format!("open {}", path.display())),
        });
    }
    let longest = lengths.iter().copied().max().unwrap_or(0);
    for (path, &len) in [&mic, &system].into_iter().zip(&lengths) {
        if len < longest {
            let mut w = wav::WavWriter::open_existing(path)?;
            w.append(&vec![0i16; (longest - len) as usize])?;
            w.finalize()?;
        }
    }
    let duration = longest as f64 / RATE as f64;
    session.state = State::Stopped;
    session.audio_seconds = duration;
    // A pause that was open when the app died ends then, not hours later at the next start.
    session.end_pause(session.updated);
    session.updated = unix_now();
    session.save(dir)?;
    Ok(Tracks { mic, system, duration, pauses: session.pauses })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_without_its_session_keeps_the_day_it_was_made() {
        let dir = tempfile::tempdir().unwrap();
        wav::WavWriter::create(&dir.path().join("mic.wav")).unwrap().finalize().unwrap();
        std::fs::write(dir.path().join(FILE), "").unwrap();
        let made = load_or_guess(dir.path()).unwrap().started;
        std::thread::sleep(std::time::Duration::from_millis(1100));
        recover(dir.path()).unwrap();
        assert_eq!(Session::load(dir.path()).unwrap().started, made);
    }

    #[test]
    fn pauses_are_kept_with_audio_position_and_clock_time() {
        let mut s = Session::new("1:1", None, Decision::Kept, 1000);
        s.begin_pause(10.0, 1010);
        s.begin_pause(10.5, 1011); // already paused: ignored
        s.end_pause(1014);
        s.end_pause(1015); // not paused: ignored
        s.begin_pause(30.0, 1040);
        assert_eq!(s.pauses, vec![Pause { at: 10.0, from: 1010, to: Some(1014) }, Pause { at: 30.0, from: 1040, to: None }]);
    }

    #[test]
    fn a_damaged_track_is_kept_beside_the_rescued_call() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        Session::new("Call", None, Decision::Kept, 5).save(dir).unwrap();
        let mut good = wav::WavWriter::create(&dir.join("system.wav")).unwrap();
        good.append(&[1; 1600]).unwrap();
        // Written to by a recording that runs: hands off, whatever its session says.
        assert!(recover(dir).is_err());
        good.finalize().unwrap();
        std::fs::write(dir.join("mic.wav"), [7; 5000]).unwrap();
        assert_eq!(recover(dir).unwrap().duration, 0.1);
        assert_eq!(std::fs::metadata(dir.join("mic.broken.wav")).unwrap().len(), 5000);
        // Only the first bytes are gone: the sound is still there.
        std::fs::write(dir.join("mic.wav"), [vec![0; 44], vec![7; 6400]].concat()).unwrap();
        assert_eq!(recover(dir).unwrap().duration, 0.2);
    }

    #[test]
    fn session_survives_a_round_trip_and_unknown_fields() {
        let dir = std::env::temp_dir().join(format!("nf-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::new("Title", Some("Teams".into()), Decision::Pending, 5);
        s.save(&dir).unwrap();
        let back = Session::load(&dir).unwrap();
        assert_eq!((back.title.as_str(), back.app.as_deref(), back.decision), ("Title", Some("Teams"), Decision::Pending));
        s.decision = Decision::Kept;
        s.save(&dir).unwrap();
        std::fs::write(dir.join(FILE), r#"{"title":"x","decision":"kept","future":1}"#).unwrap();
        assert_eq!(Session::load(&dir).unwrap().decision, Decision::Kept);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_crashed_folder_is_found_and_recovered() {
        let root = std::env::temp_dir().join(format!("nf-recover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let crashed = root.join("1");
        let done = root.join("2");
        for d in [&crashed, &done] {
            std::fs::create_dir_all(d).unwrap();
        }
        let mut session = Session::new("Call", None, Decision::Pending, 100);
        session.begin_pause(3.0, 190);
        session.updated = 200;
        session.save(&crashed).unwrap();
        let mut finished = Session::new("Done", None, Decision::Kept, 50);
        finished.state = State::Stopped;
        finished.save(&done).unwrap();
        // 3 s on the microphone, 2.5 s on the other track; neither header was ever finalised.
        for (name, secs) in [("mic.wav", 3.0), ("system.wav", 2.5)] {
            let mut w = wav::WavWriter::create(&crashed.join(name)).unwrap();
            w.append(&vec![100i16; (secs * RATE as f64) as usize]).unwrap();
        }

        // What "Transcribe again" leaves when the app ends in the middle of it: both tracks, no session.
        let again = root.join("redo-3");
        std::fs::create_dir_all(&again).unwrap();
        for name in ["mic.wav", "system.wav"] {
            std::fs::copy(crashed.join(name), again.join(name)).unwrap();
        }

        // `done` is the only thing that ends the wait: a stopped recording without a note is still waiting.
        let found = find_waiting(folders(&root));
        assert_eq!(found.iter().map(|u| (u.session.title.as_str(), u.session.state)).collect::<Vec<_>>(), [("Done", State::Stopped), ("Call", State::Recording)]);
        mark_done(&done);
        assert_eq!(find_waiting(folders(&root)).len(), 1);
        // Thrown away, but a virus scanner held it then: it goes now and never becomes a note.
        let unwanted = root.join("4");
        std::fs::create_dir_all(&unwanted).unwrap();
        std::fs::copy(crashed.join("mic.wav"), unwanted.join("mic.wav")).unwrap();
        std::fs::write(unwanted.join(DISCARDED), "").unwrap();
        assert_eq!(find_waiting(folders(&root)).len(), 1);
        assert!(!unwanted.exists());

        let tracks = recover(&crashed).unwrap();
        assert!((tracks.duration - 3.0).abs() < 1e-6);
        assert_eq!(tracks.pauses, [Pause { at: 3.0, from: 190, to: Some(200) }], "it died in a pause, which did not last until today");
        for p in [&tracks.mic, &tracks.system] {
            assert_eq!(hound::WavReader::open(p).unwrap().duration(), 3 * RATE, "{}", p.display());
        }
        assert_eq!(find_waiting(folders(&root))[0].session.state, State::Stopped, "a recovered folder no longer counts as crashed");
        let _ = std::fs::remove_dir_all(&root);
    }
}
