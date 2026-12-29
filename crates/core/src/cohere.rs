//! Cohere Transcribe 2, the speech model that runs on the graphics chip: llama.cpp's server hears one passage after the
//! other (`llama`). It stays in memory only as long as somebody transcribes with it.

use crate::i18n::t;
use crate::llama::{Busy, Server};
use crate::models::SpeechModel;
use crate::recorder::RATE;
use crate::http;
use anyhow::{Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use std::ffi::OsString;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

static SERVER: Server = Server::new();

/// A passage takes seconds on the graphics chip and about a minute on a slow processor.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// Louder than this, somewhere in a passage, and there was more than a quiet room.
const LOUD: f32 = 0.02;

pub struct Cohere {
    model: &'static str,
    args: Vec<OsString>,
    /// Tells the model how to write and in which language.
    task: String,
    /// `None` only while it is dropped.
    busy: Option<Busy>,
}

impl Cohere {
    /// Starts the server, or joins the one that runs for the live text. `language`: `None` lets the model hear it.
    /// `verbatim` keeps every "um" and every word said twice.
    pub fn start(models: &Path, model: &'static SpeechModel, language: Option<&str>, verbatim: bool) -> Result<Self> {
        let file = |sound: bool| model.files.iter().find(|f| f.name().starts_with("mmproj") == sound).map(|f| models.join(f.path).into_os_string());
        let (Some(text), Some(sound)) = (file(false), file(true)) else { bail!("{} has no files", model.id) };
        let cohere = Self {
            model: model.id,
            args: vec!["-m".into(), text, "--mmproj".into(), sound, "-c".into(), "4096".into()],
            task: format!("<|{}|><|{}|>", if verbatim { "verbatim" } else { "clean" }, language.unwrap_or("unklang")),
            busy: Some(SERVER.busy()),
        };
        cohere.server()?;
        Ok(cohere)
    }

    fn server(&self) -> Result<(String, String)> {
        SERVER.ensure_started(self.model, &self.args, &AtomicBool::new(false)).map_err(|e| {
            log::error!("speech model: {e:#}");
            // By these words `pipeline` looks for a damaged file.
            anyhow!("could not load the model").context(t("The speech model could not start. Details are in the log.", "Das Sprachmodell ließ sich nicht starten. Details stehen im Protokoll."))
        })
    }

    /// What is said in a passage of up to half a minute. Now and then the model answers a passage with nothing although
    /// somebody speaks; shifted by a moment of silence it hears it.
    pub fn hear(&self, samples: &[f32]) -> Result<String> {
        let text = self.listen(samples)?;
        if !text.is_empty() || !samples.iter().any(|s| s.abs() > LOUD) {
            return Ok(text);
        }
        let shifted = [&vec![0.0; RATE as usize / 2], samples].concat();
        let text = self.listen(&shifted)?;
        log::info!("nothing heard in {:.1} s, and {} at the second try", samples.len() as f32 / RATE as f32, if text.is_empty() { "again nothing" } else { "something" });
        Ok(text)
    }

    /// One passage, as the model answers it. It is asked twice, with a new server if that one has ended, then
    /// once more without the graphics chip, whose driver may be at fault.
    fn listen(&self, samples: &[f32]) -> Result<String> {
        let sound = STANDARD.encode(wav(samples));
        let body = json!({"model": "local", "temperature": 0, "max_tokens": 512, "messages": [
            {"role": "system", "content": self.task},
            {"role": "user", "content": [{"type": "input_audio", "input_audio": {"data": sound, "format": "wav"}}]},
        ]});
        let ask = || -> Result<String> {
            let (endpoint, key) = self.server()?;
            let answer = http::post_json_within(&format!("{endpoint}/v1/chat/completions"), &[("Authorization", &format!("Bearer {key}"))], &body, PATIENCE)?;
            if answer.status != 200 {
                let status = answer.status;
                bail!("{status}: {}", answer.text().unwrap_or_default());
            }
            let answer: serde_json::Value = answer.json()?;
            answer["choices"][0]["message"]["content"].as_str().map(|text| text.trim().to_string()).ok_or_else(|| anyhow!("no text in the answer"))
        };
        let seconds = samples.len() as f32 / RATE as f32;
        let interrupted = INTERRUPTED.load(Ordering::Relaxed);
        for again in [false, true] {
            match ask() {
                Ok(text) => return Ok(text),
                Err(e) => log::warn!("the speech model did not hear {seconds:.1} s: {e:#}"),
            }
            if INTERRUPTED.load(Ordering::Relaxed) != interrupted {
                bail!("interrupted");
            }
            if again {
                SERVER.use_cpu_only(true);
                SERVER.stop();
            }
        }
        ask().inspect_err(|_| SERVER.use_cpu_only(false)) // it was not the graphics chip
    }
}

static INTERRUPTED: AtomicU32 = AtomicU32::new(0);

/// The user cancelled, and the model still does not answer: a graphics driver that hangs would keep them waiting for minutes.
/// Not while somebody else listens with it too.
pub fn interrupt() {
    if SERVER.users() == 1 {
        INTERRUPTED.fetch_add(1, Ordering::Relaxed);
        SERVER.stop();
    }
}

impl Drop for Cohere {
    fn drop(&mut self) {
        self.busy = None;
        SERVER.stop_unless_used();
    }
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 1].iter().flat_map(|n| n.to_le_bytes())); // PCM, one channel
    out.extend([RATE, RATE * 2].iter().flat_map(|n| n.to_le_bytes()));
    out.extend([2u16, 16].iter().flat_map(|n| n.to_le_bytes()));
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passage_is_sent_as_a_file_every_program_reads() {
        let sound: Vec<f32> = (0..1600).map(|i| (i as f32 * 0.1).sin() / 2.0).collect();
        let mut read = hound::WavReader::new(std::io::Cursor::new(wav(&sound))).unwrap();
        assert_eq!((read.spec().sample_rate, read.spec().channels, read.spec().bits_per_sample), (RATE, 1, 16));
        let back: Vec<f32> = read.samples::<i16>().map(|s| f32::from(s.unwrap()) / 32767.0).collect();
        assert!(back.len() == sound.len() && back.iter().zip(&sound).all(|(a, b)| (a - b).abs() < 0.001));
    }

    /// Needs the downloaded model and a 16 kHz recording: `NOFORGETTI_TEST_WAV=… cargo test -p noforgetti-core live_ --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "starts the real speech model"]
    fn live_a_server_that_dies_is_started_again_and_the_last_user_ends_it() {
        let model = crate::models::get("cohere").unwrap();
        let samples = crate::transcribe::read_wav(Path::new(&std::env::var("NOFORGETTI_TEST_WAV").unwrap())).unwrap();
        let piece = &samples[..samples.len().min(20 * RATE as usize)];
        let start = || Cohere::start(&crate::paths::models_dir(), model, None, false).unwrap();
        let (one, two) = (start(), start());
        let text = one.hear(piece).unwrap();
        eprintln!("{text}");
        assert!(!text.is_empty());
        SERVER.stop(); // as if it had crashed
        assert_eq!(two.hear(piece).unwrap(), text);
        drop(one);
        assert!(SERVER.is_running());
        SERVER.use_cpu_only(true);
        SERVER.stop();
        let began = std::time::Instant::now();
        eprintln!("processor only: {} ({:.0} s)", two.hear(piece).unwrap(), began.elapsed().as_secs_f32());
        SERVER.use_cpu_only(false);
        assert_eq!(two.hear(&vec![0.0; 3 * RATE as usize]).unwrap(), "", "silence is nothing");
        drop(two);
        assert!(!SERVER.is_running());
    }
}
