//! Every audio and video format people bring must convert to the 16 kHz mono the models read, odd files must still
//! work, and broken ones must fail fast instead of hanging. The fixtures come from `scripts/audio-formats.ps1 -NoTest`
//! (needs ffmpeg) through NOFORGETTI_FORMAT_FIXTURES; without it these tests pass without checking anything.
//! `cargo test -p noforgetti-core --release --test audio_formats -- --nocapture` prints the whole matrix.

use noforgetti_core::audio_file;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn fixtures(sub: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("NOFORGETTI_FORMAT_FIXTURES")?).join(sub);
    dir.is_dir().then_some(dir)
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect();
    files.sort();
    files
}

struct Converted {
    seconds: f64,
    /// Loudest 100 ms window (RMS, 0..1).
    peak: f32,
    took: Duration,
}

/// Converts on another thread so a hang shows up as a failure instead of a stuck test run.
fn convert(file: &Path, timeout: Duration) -> Result<anyhow::Result<Converted>, &'static str> {
    let (file, (tx, rx)) = (file.to_owned(), mpsc::channel());
    std::thread::spawn(move || {
        let wav = std::env::temp_dir().join(format!("nf-fmt-{}-{}.wav", std::process::id(), file.file_name().unwrap().to_string_lossy()));
        let started = Instant::now();
        let result = audio_file::convert(&file, &wav).map(|seconds| {
            let took = started.elapsed();
            let samples: Vec<f32> = hound::WavReader::open(&wav).unwrap().samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
            let peak = samples.chunks(1600).map(|w| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt()).fold(0f32, f32::max);
            assert_eq!(samples.len() as f64 / 16_000.0, seconds, "the WAV and the reported length differ");
            Converted { seconds, peak, took }
        });
        let _ = std::fs::remove_file(&wav);
        let _ = tx.send(result);
    });
    rx.recv_timeout(timeout).map_err(|e| match e {
        mpsc::RecvTimeoutError::Timeout => "hangs",
        mpsc::RecvTimeoutError::Disconnected => "panicked",
    })
}

/// None when fine, else what is wrong; prints one line of the matrix either way.
fn check(file: &Path, seconds: f64, expect_sound: bool) -> Option<String> {
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    // Hours of audio must not take minutes before transcription even starts.
    let allowed = (seconds / 120.0).max(5.0);
    let problem = match convert(file, Duration::from_secs_f64(allowed * 3.0)) {
        Err(hang) => Some(hang.to_string()),
        Ok(Err(e)) => Some(format!("not decoded: {e:#}")),
        Ok(Ok(c)) => {
            let header = audio_file::duration(file).map_or_else(|e| format!("error {e:#}"), |s| format!("{s:.2}s"));
            println!("{name:<36} {:>8.2}s  header {header:<9} peak {:.4}  {:>6} ms", c.seconds, c.peak, c.took.as_millis());
            if (c.seconds - seconds).abs() > (seconds * 0.01).max(0.6) {
                Some(format!("{:.2}s instead of {seconds:.2}s", c.seconds))
            } else if expect_sound && c.peak < 0.01 {
                Some("silent".into())
            } else if !expect_sound && c.peak > 0.001 {
                Some("noise in silence".into())
            } else if c.took.as_secs_f64() > allowed {
                Some(format!("{:.0}s to convert", c.took.as_secs_f64()))
            } else {
                None
            }
        }
    };
    if let Some(p) = &problem {
        println!("{name:<36} FAILED: {p}");
    }
    problem.map(|p| format!("{name}: {p}"))
}

#[test]
fn every_format_converts_to_the_full_length_with_sound() {
    let Some(dir) = fixtures("") else { return };
    let seconds: f64 = std::fs::read_to_string(dir.join("seconds.txt")).unwrap().trim().parse().unwrap();
    let files: Vec<_> = files(&dir).into_iter().filter(|f| f.extension().is_none_or(|e| e != "txt")).collect();
    assert!(files.len() >= if cfg!(windows) { 20 } else { 17 }, // without Windows' own formats
        "only {} fixtures", files.len());
    let failures: Vec<String> = files.iter().filter_map(|f| check(f, seconds, true)).collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn odd_files_convert_too() {
    let Some(dir) = fixtures("edge") else { return };
    let failures: Vec<String> = files(&dir)
        .iter()
        .filter_map(|f| {
            let name = f.file_stem().unwrap().to_string_lossy();
            let seconds = name.rsplit_once("__").unwrap().1.parse().unwrap();
            check(f, seconds, !name.starts_with("silence"))
        })
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn broken_files_fail_fast() {
    let Some(dir) = fixtures("broken") else { return };
    let mut failures = Vec::new();
    for file in files(&dir) {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        match convert(&file, Duration::from_secs(20)) {
            Err(hang) => failures.push(format!("{name}: {hang}")),
            Ok(Err(e)) => println!("{name:<36} fails as it should: {e:#}"),
            // A file cut off in the middle may give its first part, but garbage must not give sound.
            Ok(Ok(c)) if c.peak > 0.01 && !name.contains("cut-off") => {
                failures.push(format!("{name}: decoded {:.1}s of sound from garbage", c.seconds))
            }
            Ok(Ok(c)) => println!("{name:<36} decoded {:.2}s, peak {:.4}", c.seconds, c.peak),
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
