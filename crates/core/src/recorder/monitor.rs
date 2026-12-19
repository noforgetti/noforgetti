//! Notices when a track stays silent for too long, so the user hears about a muted headset or a call that
//! plays on another device while it can still be fixed. Thresholds are those of the first version.

use crate::i18n::t;

/// A muted headset delivers (near-)digital silence; an open microphone picks up room noise, breathing or
/// typing above -60 dBFS within a minute.
pub const SILENCE_PEAK: f32 = 0.001;
pub const MIC_SILENT_AFTER: f64 = 60.0;
/// Later than the microphone: the others may simply not have spoken yet in the first minutes.
pub const SYSTEM_SILENT_AFTER: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// "Dein Mikrofon liefert keinen Ton."
    MicSilent,
    /// "Von den anderen kommt kein Ton."
    SystemSilent,
}

impl Warning {
    /// The full sentence for the Live page.
    pub fn text(self) -> &'static str {
        match self {
            Warning::MicSilent => t(
                "Your microphone delivers no sound. For a minute now. Is it muted, or is the wrong device selected?",
                "Dein Mikrofon liefert keinen Ton. Seit einer Minute. Ist es stumm geschaltet oder das falsche Gerät gewählt?",
            ),
            Warning::SystemSilent => t(
                "No sound comes from the others. If they have spoken already, the call may be playing on a different device.",
                "Von den anderen kommt kein Ton. Falls sie schon gesprochen haben, läuft das Gespräch vielleicht über ein anderes Gerät.",
            ),
        }
    }

    /// The few words for the pill.
    pub fn short(self) -> &'static str {
        match self {
            Warning::MicSilent => t("Microphone muted?", "Mikrofon stumm?"),
            Warning::SystemSilent => t("No sound from the others", "Kein Ton von den anderen"),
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
    /// The microphone had sound since the others last did: someone is talking and nothing comes back.
    mic_since_sys: bool,
}

impl SilenceMonitor {
    pub fn update(&mut self, now: f64, mic_peak: f32, system_peak: f32) -> Vec<Change> {
        let mut out = Vec::new();
        let mic = mic_peak > SILENCE_PEAK;
        let sys = system_peak > SILENCE_PEAK;
        if mic {
            self.mic_heard = now;
            self.mic_since_sys = true;
        }
        if sys {
            self.sys_heard = now;
            self.mic_since_sys = mic;
        }
        let mic_silent = now - self.mic_heard >= MIC_SILENT_AFTER;
        let sys_silent = now - self.sys_heard >= SYSTEM_SILENT_AFTER && self.mic_since_sys;
        flip(&mut self.mic_warned, mic_silent, Warning::MicSilent, &mut out);
        flip(&mut self.sys_warned, sys_silent, Warning::SystemSilent, &mut out);
        out
    }
}

fn flip(warned: &mut bool, silent: bool, w: Warning, out: &mut Vec<Change>) {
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
            out.extend(m.update(t, mic, sys).into_iter().map(|c| (t, c)));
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
