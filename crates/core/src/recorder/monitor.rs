//! Notices when a track stays silent for too long, so the user hears about a muted headset or a call that
//! plays on another device while it can still be fixed.

use crate::i18n::t;
use std::collections::VecDeque;

/// A muted headset delivers (near-)digital silence; an open microphone picks up room noise, breathing or
/// typing above -60 dBFS within a minute.
pub const SILENCE_PEAK: f32 = 0.001;
pub const MIC_SILENT_AFTER: f64 = 60.0;
/// Without a sound for this long, and again after as long, the system is asked whether it blocks the microphone.
const ASK_AFTER: f64 = 3.0;
/// Later than the microphone: the others may simply not have spoken yet in the first minutes.
pub const SYSTEM_SILENT_AFTER: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// "Windows sperrt dein Mikrofon."
    MicBlocked,
    /// "Dein Mikrofon liefert keinen Ton."
    MicSilent,
    /// "Von den anderen kommt kein Ton."
    SystemSilent,
    /// macOS keeps the sound of other programs from this one.
    SystemBlocked,
    /// Nobody has spoken on either side for so long that the recording may have been forgotten.
    Still,
    /// Paused for so long that going on may have been forgotten.
    Paused,
}

impl Warning {
    /// The full sentence for the Live page.
    pub fn text(self) -> &'static str {
        match self {
            Warning::MicBlocked if cfg!(windows) => t(
                "Windows blocks the microphone. Your voice is missing from the note until you allow it.",
                "Windows sperrt das Mikrofon. Deine Stimme fehlt in der Notiz, bis du es erlaubst.",
            ),
            Warning::MicBlocked => t(
                "macOS blocks the microphone. Your voice is missing from the note until you allow it.",
                "macOS sperrt das Mikrofon. Deine Stimme fehlt in der Notiz, bis du es erlaubst.",
            ),
            Warning::MicSilent => t(
                "Nothing has come from your microphone for a minute. Is it muted, or is the wrong device selected?",
                "Seit einer Minute kommt von deinem Mikrofon nichts. Ist es stumm geschaltet oder das falsche Gerät gewählt?",
            ),
            Warning::SystemBlocked => t(
                "macOS doesn't let Noforgetti hear the others. Their part is missing from the note until you allow it.",
                "macOS lässt Noforgetti die anderen nicht hören. Ihr Teil fehlt in der Notiz, bis du es erlaubst.",
            ),
            Warning::SystemSilent => t(
                "No sound comes from the others. If they have spoken already, the call may be playing on a different device.",
                "Von den anderen kommt kein Ton. Falls sie schon gesprochen haben, läuft das Gespräch vielleicht über ein anderes Gerät.",
            ),
            Warning::Still => t(
                "Nobody has spoken for ten minutes. If the conversation is over, you can stop the recording.",
                "Seit zehn Minuten spricht niemand. Ist das Gespräch vorbei, kannst du die Aufnahme beenden.",
            ),
            Warning::Paused => t(
                "The recording has been paused for ten minutes. If the conversation goes on, resume it.",
                "Die Aufnahme ist seit zehn Minuten pausiert. Geht das Gespräch weiter, dann setz sie fort.",
            ),
        }
    }

    /// The few words for the pill.
    pub fn short(self) -> &'static str {
        match self {
            Warning::MicBlocked => t("Microphone blocked", "Mikrofon gesperrt"),
            Warning::MicSilent => t("Microphone muted?", "Mikrofon stumm?"),
            Warning::SystemSilent | Warning::SystemBlocked => t("No sound from the others", "Kein Ton von den anderen"),
            Warning::Still => t("Already over?", "Schon vorbei?"),
            Warning::Paused => t("Still paused", "Noch pausiert"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Started(Warning),
    Ended(Warning),
}

/// Fed once per tick with the peak of each track; times are recording seconds (pauses excluded).
#[derive(Default)]
pub struct SilenceMonitor {
    mic_heard: f64,
    sys_heard: f64,
    mic_warned: bool,
    sys_warned: bool,
    /// What the system said when it was asked last, and when that was.
    blocked: bool,
    asked: f64,
    blocked_warned: bool,
    /// The same for the sound of the others.
    sys_blocked: bool,
    sys_asked: f64,
    sys_blocked_warned: bool,
    /// The microphone had sound since the others last did: someone is talking and nothing comes back.
    mic_since_sys: bool,
}

impl SilenceMonitor {
    /// The user does not want the microphone recorded: its silence is no problem until `now`, and none that was reported goes on.
    pub fn microphone_off(&mut self, now: f64) {
        self.mic_heard = now;
        self.blocked = false;
    }

    /// `blocked` asks the system whether it keeps the microphone from apps, `system_blocked` whether it keeps what the
    /// others say from this one.
    pub fn update(&mut self, now: f64, mic_peak: f32, system_peak: f32, blocked: impl FnOnce() -> bool, system_blocked: impl FnOnce() -> bool) -> Vec<Change> {
        let mut out = Vec::new();
        let mic = mic_peak > SILENCE_PEAK;
        let sys = system_peak > SILENCE_PEAK;
        if mic {
            self.mic_heard = now;
            self.mic_since_sys = true;
            self.blocked = false;
        } else if now - self.mic_heard.max(self.asked) >= ASK_AFTER {
            self.asked = now;
            self.blocked = blocked();
        }
        if sys {
            self.sys_heard = now;
            self.mic_since_sys = mic;
            self.sys_blocked = false;
        } else if now - self.sys_heard.max(self.sys_asked) >= ASK_AFTER {
            self.sys_asked = now;
            self.sys_blocked = system_blocked();
        }
        // One warning about the microphone at a time: the one that says why.
        let mic_silent = now - self.mic_heard >= MIC_SILENT_AFTER && !self.blocked;
        let sys_silent = now - self.sys_heard >= SYSTEM_SILENT_AFTER && self.mic_since_sys && !self.sys_blocked;
        flip(&mut self.blocked_warned, self.blocked, Warning::MicBlocked, &mut out);
        flip(&mut self.mic_warned, mic_silent, Warning::MicSilent, &mut out);
        flip(&mut self.sys_blocked_warned, self.sys_blocked, Warning::SystemBlocked, &mut out);
        flip(&mut self.sys_warned, sys_silent, Warning::SystemSilent, &mut out);
        out
    }
}

/// Notices that nobody speaks any more: a recording started by hand has no call whose end would end it.
#[derive(Default)]
pub struct Stillness {
    /// The loudness of each track at every tick of the last `STILL_AFTER` seconds.
    tracks: [VecDeque<f32>; 2],
    looked: f64,
    warned: bool,
}

const STILL_AFTER: f64 = 600.0;
/// A pause this long (in seconds) is mentioned once.
pub const PAUSED_AFTER: f64 = 600.0;
/// Seconds between two looks at it.
const LOOK: f64 = 10.0;

impl Stillness {
    /// Fed once per tick with the loudness (RMS) of each track; `now` in recording seconds.
    pub fn update(&mut self, now: f64, mic: f32, system: f32) -> Option<Change> {
        for (track, level) in self.tracks.iter_mut().zip([mic, system]) {
            track.push_back(level);
        }
        if now - self.looked < LOOK {
            return None;
        }
        self.looked = now;
        // By the clock and not by the count: a busy computer ticks less often.
        let ticks = (self.tracks[0].len() as f64 * STILL_AFTER / now.min(STILL_AFTER + LOOK)) as usize;
        for track in &mut self.tracks {
            track.drain(..track.len().saturating_sub(ticks));
        }
        let still = now >= STILL_AFTER && self.tracks.iter().all(nobody_speaks);
        let mut out = Vec::new();
        flip(&mut self.warned, still, Warning::Still, &mut out);
        out.pop()
    }
}

/// Speech goes up and down, a room or a fan stays the same: nobody speaks where less than a fiftieth of the time is louder
/// than a whisper and clearly above the quietest moments. (Not above the middle: that is speech where somebody talks a lot.)
fn nobody_speaks(track: &VecDeque<f32>) -> bool {
    let mut levels: Vec<f32> = track.iter().copied().collect();
    levels.sort_unstable_by(f32::total_cmp);
    let at = |share: f64| levels.get((levels.len() as f64 * share) as usize).copied().unwrap_or(0.0);
    at(0.98) < 0.003f32.max(3.0 * at(0.1))
}

pub fn flip(warned: &mut bool, silent: bool, w: Warning, out: &mut Vec<Change>) {
    if silent != *warned {
        *warned = silent;
        out.push(if silent { Change::Started(w) } else { Change::Ended(w) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the monitor at 10 ticks a second and returns every change with its time.
    fn run(from: f64, to: f64, m: &mut SilenceMonitor, mic: f32, sys: f32) -> Vec<(f64, Change)> {
        let mut out = Vec::new();
        let mut t = from;
        while t < to {
            t += 0.1;
            out.extend(m.update(t, mic, sys, || false, || false).into_iter().map(|c| (t, c)));
        }
        out
    }

    #[test]
    fn muted_microphone_is_reported_after_a_minute_and_clears_when_sound_returns() {
        let mut m = SilenceMonitor::default();
        let got = run(0.0, 59.0, &mut m, 0.0, 0.0);
        assert!(got.is_empty());
        let got = run(59.0, 61.0, &mut m, 0.0, 0.0);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1, Change::Started(Warning::MicSilent));
        assert!((got[0].0 - 60.0).abs() < 0.11);
        // Reported once, not on every tick.
        assert!(run(61.0, 100.0, &mut m, 0.0, 0.0).is_empty());
        assert_eq!(run(100.0, 100.2, &mut m, 0.05, 0.0)[0].1, Change::Ended(Warning::MicSilent));
    }

    #[test]
    fn a_microphone_switched_off_on_purpose_is_no_problem() {
        let mut m = SilenceMonitor::default();
        assert_eq!(run(0.0, 61.0, &mut m, 0.0, 0.1).len(), 1);
        m.microphone_off(61.0);
        assert_eq!(run(61.0, 61.2, &mut m, 0.0, 0.1)[0].1, Change::Ended(Warning::MicSilent));
        for second in 62..400 {
            m.microphone_off(second.into());
            assert!(run(second.into(), f64::from(second) + 1.0, &mut m, 0.0, 0.1).is_empty());
        }
        // On again, and it really is silent: reported as at the start.
        assert_eq!(run(400.0, 470.0, &mut m, 0.0, 0.1).iter().map(|(_, c)| *c).collect::<Vec<_>>(), [Change::Started(Warning::MicSilent)]);
    }

    #[test]
    fn a_blocked_microphone_is_reported_at_once_and_instead_of_a_muted_one() {
        let mut m = SilenceMonitor::default();
        let mut run = |from: u32, to: u32, mic: f32, blocked: bool| -> Vec<(u32, Change)> { (from..to).flat_map(|t| m.update(t.into(), mic, 0.1, || blocked, || false).into_iter().map(move |c| (t, c))).collect() };
        // Blocked in the settings, but there is sound: nothing to say.
        assert!(run(1, 20, 0.1, true).is_empty());
        assert_eq!(run(20, 200, 0.0, true), [(22, Change::Started(Warning::MicBlocked))]);
        // Allowed again, and still not a sound: now it may be muted.
        assert_eq!(run(200, 210, 0.0, false).iter().map(|(_, c)| *c).collect::<Vec<_>>(), [Change::Ended(Warning::MicBlocked), Change::Started(Warning::MicSilent)]);
        assert_eq!(run(210, 211, 0.1, false), [(210, Change::Ended(Warning::MicSilent))]);
    }

    #[test]
    fn others_who_may_not_be_heard_are_reported_at_once() {
        let mut m = SilenceMonitor::default();
        let mut run = |from: u32, to: u32, system: f32, blocked: bool| -> Vec<Change> { (from..to).flat_map(|t| m.update(t.into(), 0.1, system, || false, || blocked)).collect() };
        assert_eq!(run(0, 300, 0.0, true), [Change::Started(Warning::SystemBlocked)], "and not a second time as silent");
        assert_eq!(run(300, 310, 0.1, false), [Change::Ended(Warning::SystemBlocked)]);
    }

    #[test]
    fn a_forgotten_recording_is_noticed_and_a_quiet_listener_is_not() {
        // Every tenth of a second: a room that hums, and in it somebody who speaks in some of the minutes.
        let run = |s: &mut Stillness, minutes: std::ops::Range<u32>, room: f32, voice: f32, system: f32| -> Vec<(u32, Change)> {
            (minutes.start * 600..minutes.end * 600)
                .filter_map(|n| {
                    let syllable = if n / 3 % 4 != 0 { voice } else { 0.0 };
                    s.update(f64::from(n) / 10.0, room + syllable, if n / 3 % 2 == 0 { system } else { 0.0 }).map(|c| (n / 600, c))
                })
                .collect()
        };
        for room in [0.0002, 0.004, 0.02] {
            let mut s = Stillness::default();
            assert!(run(&mut s, 0..30, room, 0.1, 0.0).is_empty(), "I speak, room {room}");
            assert!(run(&mut s, 30..39, room, 0.0, 0.0).is_empty(), "a break");
            let told = run(&mut s, 39..90, room, 0.0, 0.0);
            assert!(matches!(told[..], [(39..=41, Change::Started(Warning::Still))]), "said once: {told:?}");
            let back = run(&mut s, 90..95, room, 0.1, 0.0);
            assert!(matches!(back[..], [(90, Change::Ended(Warning::Still))]), "{back:?}");
        }
        // A talk somebody only listens to.
        assert!(run(&mut Stillness::default(), 0..60, 0.0005, 0.0, 0.05).is_empty());
    }

    #[test]
    fn room_noise_counts_as_sound() {
        let mut m = SilenceMonitor::default();
        assert!(run(0.0, 300.0, &mut m, 0.002, 0.002).is_empty());
    }

    #[test]
    fn no_sound_from_the_others_needs_the_microphone_to_have_been_heard() {
        // The others are silent for ten minutes, but the user never spoke: nothing to warn about.
        let mut m = SilenceMonitor::default();
        let got = run(0.0, 600.0, &mut m, 0.0, 0.0);
        assert!(got.iter().all(|(_, c)| *c == Change::Started(Warning::MicSilent)));

        // The user speaks for two minutes and nothing comes back.
        let mut m = SilenceMonitor::default();
        assert!(run(0.0, 119.0, &mut m, 0.1, 0.0).is_empty());
        let got = run(119.0, 121.0, &mut m, 0.1, 0.0);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1, Change::Started(Warning::SystemSilent));
        assert_eq!(run(121.0, 121.2, &mut m, 0.1, 0.3)[0].1, Change::Ended(Warning::SystemSilent));
    }
}
