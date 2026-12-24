//! The command line, as the first version had it, for scripts, RMM tools, AutoHotkey and support:
//! `--version`, `--help`, `--start-recording`, `--stop-recording`, `--toggle-recording`, `--show-live` (sent to the
//! running Noforgetti), and `--transcribe`, `--summarize`, `--selftest` (headless: no window, a result and an exit code).
//! `--mcp`, `--install`, `--uninstall` and `--update` live where they always did (`main.rs`, `install.rs`, `update.rs`).
//!
//! The exe is a window app, so a script's console is attached first (`attach_console`), as `--update` does.

use crate::instance::{self, Request};
use noforgetti_core::config::Config;
use noforgetti_core::i18n::t;
use noforgetti_core::recorder::{self, Event, Options, Recording, Side};
use noforgetti_core::summary::{self, Ctl, service};
use noforgetti_core::{audio_file, detect, keep, models, note, pipeline};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Handles the command-line switches; the exit code, or None when this start is a normal one.
pub fn run(args: &[String]) -> Option<i32> {
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag));
    let value = |flag: &str, n: usize| args.iter().position(|a| a.eq_ignore_ascii_case(flag)).and_then(|i| args.get(i + n)).filter(|v| !v.starts_with("--")).cloned();
    let remote = [
        ("--start-recording", Request::StartRecording),
        ("--stop-recording", Request::StopRecording),
        ("--toggle-recording", Request::ToggleRecording),
        ("--show-live", Request::ShowLive),
    ];
    if has("--version") {
        attach_console();
        println!("{}", version_line());
        return Some(0);
    }
    if has("--help") || has("-h") || has("-?") {
        attach_console();
        println!("{}", usage());
        return Some(0);
    }
    if let Some((_, request)) = remote.iter().find(|(flag, _)| has(flag)) {
        attach_console();
        if instance::send(request) {
            return Some(0);
        }
        eprintln!("{}", t("Noforgetti is not running.", "Noforgetti läuft nicht."));
        return Some(1);
    }
    if has("--transcribe") {
        attach_console();
        return Some(match value("--transcribe", 1) {
            Some(file) => transcribe_file(Path::new(&file), value("--transcribe", 2)),
            None => usage_error("Noforgetti.exe --transcribe <audio-file> [Parakeet|Cohere|Canary|Omnilingual|Whisper]"),
        });
    }
    if has("--retranscribe") {
        attach_console();
        return Some(match value("--retranscribe", 1) {
            Some(note) => retranscribe(Path::new(&note)),
            None => usage_error("Noforgetti.exe --retranscribe <note.md>"),
        });
    }
    if has("--summarize") {
        attach_console();
        return Some(match value("--summarize", 1) {
            Some(note) => summarize(Path::new(&note), value("--summarize", 2), value("--summarize", 3)),
            None => usage_error("Noforgetti.exe --summarize <note.md> [Local [qwen3.5-4b|qwen3.5-9b]|Ollama|ChatGPT|Claude|OpenRouter|OpenAI|Gemini|Mistral|Groq|DeepSeek|xAI|Custom]"),
        });
    }
    if has("--selftest") {
        attach_console();
        let seconds = value("--selftest", 1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(6).clamp(2, 600);
        return Some(selftest(seconds));
    }
    #[cfg(windows)]
    if has("--call-window") {
        attach_console();
        print!("{}", noforgetti_core::detect::callwin::describe());
        return Some(0);
    }
    None
}

fn usage_error(usage: &str) -> i32 {
    eprintln!("Usage: {usage}");
    2
}

/// "Noforgetti 0.9.0 (x64)": enough for an RMM tool to tell which build is installed.
pub fn version_line() -> String {
    let arch = if noforgetti_core::arch::arm64() { if noforgetti_core::arch::emulated() { "x64 on ARM64" } else { "ARM64" } } else { "x64" };
    format!("Noforgetti {} ({arch})", env!("CARGO_PKG_VERSION"))
}

fn usage() -> String {
    [
        "Noforgetti: records calls and writes notes on this computer.",
        "",
        "  Noforgetti.exe                       Start in the tray (normal use).",
        "  Noforgetti.exe --version             Print the version and exit.",
        "  Noforgetti.exe --start-recording     Start recording in the running Noforgetti.",
        "  Noforgetti.exe --stop-recording      Stop recording in the running Noforgetti.",
        "  Noforgetti.exe --toggle-recording    Start or stop recording in the running Noforgetti.",
        "  Noforgetti.exe --show-live           Open the Live page of the running recording.",
        "  Noforgetti.exe --transcribe <file> [model]   Transcribe a file into a test folder and print where the note is.",
        "  Noforgetti.exe --retranscribe <note>  Make a note's transcript again from its kept audio, in place.",
        "  Noforgetti.exe --summarize <note> [provider] Summarise a note, in place.",
        "  Noforgetti.exe --selftest [seconds]  Check devices, call detection, recording and packing the audio.",
        "  Noforgetti.exe --call-window       What is recognised in a running Teams call, names and texts blanked out.",
        "  Noforgetti.exe --install [--silent] [--no-launch]       Install or update for this user.",
        "  Noforgetti.exe --uninstall [--silent] [--remove-data]   Remove Noforgetti (the notes stay).",
        "  Noforgetti.exe --update [--silent] [--beta]             Look for an update and install it.",
        "  Noforgetti.exe --mcp                 Let an AI assistant read your notes (stdin and stdout).",
        "",
        "Exit codes: 0 done, 1 failed or not running, 2 wrong use.",
    ]
    .join("\n")
}

fn attach_console() {
    #[cfg(windows)]
    // SAFETY: attaches to the console of the process that started us; no memory is involved.
    unsafe {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS).ok();
    }
}

/// Where the commands that only look put their notes: never the user's real notes folder, so trying models on
/// one's own recording does not fill the history.
fn sandbox() -> PathBuf {
    std::env::temp_dir().join("noforgetti-selftest").join("notes")
}

fn transcribe_file(file: &Path, model: Option<String>) -> i32 {
    let mut config = Config::load();
    noforgetti_core::http::set_offline(config.privacy.offline);
    if let Some(wanted) = model {
        match models::SPEECH.iter().find(|m| m.id.eq_ignore_ascii_case(&wanted) || m.name.eq_ignore_ascii_case(&wanted)) {
            Some(m) => config.transcription.model = m.id.to_string(),
            None => {
                eprintln!("{}: {}", t("Unknown model", "Unbekanntes Modell"), models::SPEECH.iter().map(|m| m.id).collect::<Vec<_>>().join(", "));
                return 2;
            }
        }
    }
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let result = pipeline::ensure_models(&config, &cancel, &mut |percent, text| println!("{text}{}", percent.map(|p| format!(" {p} %")).unwrap_or_default()))
        .and_then(|()| {
            let mut last = 0;
            pipeline::import(file, "import-cli", &config, &mut |f| {
                let percent = (f * 100.0) as u32 / 10 * 10;
                if percent != last {
                    last = percent;
                    println!("  {percent} %");
                }
            }, &cancel)
        })
        .and_then(|(meeting, transcript, seconds)| {
            let lines = pipeline::lines(&transcript);
            let path = note::write(&sandbox(), &meeting, &lines)?;
            if let Some(audio) = meeting.audio.first() {
                noforgetti_core::spoken::keep(audio, &transcript.lines);
            }
            Ok((path, meeting.model, lines.len(), seconds))
        });
    match result {
        Ok((path, model, lines, seconds)) => {
            println!("{} · {} · {lines} {} · {:.1} s", model, noforgetti_core::i18n::duration(seconds), t("lines", "Zeilen"), started.elapsed().as_secs_f64());
            println!("{}", path.display());
            0
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    }
}

/// "Neu transkribieren" from the command line: the note's transcript made again from its kept audio, with the model
/// and speaker separation in the settings. Title, summary and the user's notes stay.
fn retranscribe(note: &Path) -> i32 {
    let config = Config::load();
    noforgetti_core::http::set_offline(config.privacy.offline);
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let mut last = 0;
    let result = pipeline::ensure_models(&config, &cancel, &mut |percent, text| println!("{text}{}", percent.map(|p| format!(" {p} %")).unwrap_or_default()))
        .and_then(|()| {
            pipeline::retranscribe(note, &config, &mut |f| {
                let percent = (f * 100.0) as u32 / 10 * 10;
                if percent != last {
                    last = percent;
                    println!("  {percent} %");
                }
            }, &cancel)
        });
    match result {
        Ok(seconds) => {
            println!("{} · {} · {:.1} s", models::selected(&config.transcription.model).name, noforgetti_core::i18n::duration(seconds), started.elapsed().as_secs_f64());
            println!("{}", note.display());
            0
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    }
}

fn summarize(note: &Path, provider: Option<String>, local_model: Option<String>) -> i32 {
    let mut config = Config::load();
    noforgetti_core::http::set_offline(config.privacy.offline);
    if let Some(name) = provider {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "local" => config.summary.provider = "local".into(),
            "ollama" => config.summary.provider = "ollama".into(),
            "chatgpt" => config.summary.provider = "chatgpt".into(),
            other => {
                let id = if other == "claude" { "anthropic" } else { other };
                if summary::api::find(id).is_none() {
                    eprintln!("{}: {name}", t("Unknown provider", "Unbekannter Anbieter"));
                    return 2;
                }
                config.summary.provider = "api".into();
                config.summary.api_provider = id.into();
            }
        }
    }
    if let Some(m) = local_model {
        config.summary.local_model = m;
    }
    if config.summary.provider.eq_ignore_ascii_case("local") && !summary::local::is_installed(summary::local::model(&config.summary.local_model)) {
        eprintln!("{}", t("The built-in model is not installed. Install it on the Summary page in the settings.", "Das eingebaute Modell ist nicht installiert. Installiere es in den Einstellungen auf der Seite Zusammenfassung."));
        return 1;
    }
    let cancel = AtomicBool::new(false);
    let names: Vec<&str> = detect::APPS.iter().map(|a| a.name).collect();
    let options = service::Options { template: None, vocabulary: &config.transcription.vocabulary, app_names: &names };
    let mut ctl = Ctl::new(&cancel).on_status(|s| println!("{s}"));
    match service::summarize_note(&config, note, &options, &mut ctl) {
        Ok(done) => {
            println!("{}", done.source);
            println!("{}", note.display());
            0
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    }
}

/// What the first version's self-test checked, in the same order: settings, devices, call detection, a short recording,
/// reading it back and packing it. The report is also written to `%TEMP%\noforgetti-selftest.txt`.
fn selftest(seconds: u64) -> i32 {
    let mut report = Vec::new();
    let mut say = |line: String| {
        println!("{line}");
        report.push(line);
    };
    let config = Config::load();
    say(version_line());
    say("\n=== Configuration ===".into());
    say(format!("Settings file : {}", noforgetti_core::paths::settings_file().display()));
    say(format!("Notes folder  : {} (exists: {})", config.notes_dir().display(), config.notes_dir().is_dir()));
    let model = models::selected(&config.transcription.model);
    say(format!("Speech model  : {} (installed: {})", model.name, models::missing(model, false).is_empty()));

    say("\n=== Audio devices ===".into());
    for (label, side, chosen) in [("Microphones", Side::Mic, &config.recording.microphone), ("Playback", Side::System, &config.recording.playback)] {
        say(format!("{label} (chosen: {}):", if chosen.is_empty() { "system default" } else { chosen }));
        recorder::list_devices(side).iter().for_each(|d| say(format!("  - {d}")));
    }

    say("\n=== Call detection ===".into());
    say(format!("Programs using a microphone now: {:?}", detect::Probe::new().mic_users()));
    say(format!("Microphone blocked by the system: {}", detect::microphone_blocked()));

    say(format!("\n=== Recording {seconds} s ==="));
    let dir = std::env::temp_dir().join("noforgetti-selftest").join("recording");
    let _ = std::fs::remove_dir_all(&dir);
    let mut code = 0;
    match Recording::start_with(&dir, Options::from_config(&config.recording)) {
        Err(e) => {
            say(format!("FAILED: {e:#}"));
            code = 1;
        }
        Ok(rec) => {
            let (mut mic_peak, mut system_peak) = (0f32, 0f32);
            let end = Instant::now() + Duration::from_secs(seconds);
            while Instant::now() < end {
                while let Ok(event) = rec.events.try_recv() {
                    if let Event::Levels { mic, system } = event {
                        (mic_peak, system_peak) = (mic_peak.max(mic), system_peak.max(system));
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            say(format!("Microphone signal : peak level {mic_peak:.4} ({})", if mic_peak > 0.001 { "signal" } else { "silent" }));
            say(format!("Playback signal   : peak level {system_peak:.4} ({})", if system_peak > 0.001 { "signal" } else { "silent until something plays" }));
            match rec.stop() {
                Err(e) => {
                    say(format!("FAILED to finish: {e:#}"));
                    code = 1;
                }
                Ok(tracks) => {
                    say(format!("Duration: {:.1} s", tracks.duration));
                    say("\n=== Reading and packing ===".into());
                    for file in [&tracks.mic, &tracks.system] {
                        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        let size = std::fs::metadata(file).map_or(0, |m| m.len() / 1024);
                        match (audio_file::duration(file), keep::compress(file)) {
                            (Ok(length), Ok(flac)) => {
                                say(format!("{name}: {size} KB, {length:.1} s -> {} {} KB", flac.file_name().unwrap_or_default().to_string_lossy(), std::fs::metadata(&flac).map_or(0, |m| m.len() / 1024)));
                                let _ = std::fs::remove_file(flac);
                            }
                            (a, b) => {
                                say(format!("{name}: FAILED (read: {:?}, pack: {:?})", a.err().map(|e| e.to_string()), b.err().map(|e| e.to_string())));
                                code = 1;
                            }
                        }
                    }
                }
            }
        }
    }
    say(format!("\nSelf-test {}. Speak during the recording to see a signal on the microphone.", if code == 0 { "complete" } else { "FAILED" }));
    let path = std::env::temp_dir().join("noforgetti-selftest.txt");
    let _ = std::fs::write(&path, report.join("\n"));
    println!("(report written to {})", path.display());
    code
}
