//! The command line for scripts, RMM tools, AutoHotkey and support:
//! `--version`, `--help`, `--start-recording`, `--stop-recording`, `--toggle-recording`, `--show-live` (sent to the
//! running Noforgetti), and `--transcribe`, `--summarize`, `--selftest`, `--policy` (headless: no window, a result and an
//! exit code).
//! `--mcp`, `--install`, `--uninstall` and `--update` live where they always did (`main.rs`, `install.rs`, `update.rs`).
//!
//! The exe is a window app, so a script's console is attached first (`attach_console`), as `--update` does.

use crate::instance::{self, Request};
use noforgetti_core::config::Config;
use noforgetti_core::i18n::t;
use noforgetti_core::recorder::{self, Event, Options, Recording, Side};
use noforgetti_core::summary::{self, Ctl, service};
use noforgetti_core::transcribe::Line;
use noforgetti_core::{audio_file, detect, export, keep, models, note, pipeline, policy, spoken};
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
        let (files, model) = files_and_model(args);
        let format = value("--format", 1).unwrap_or("md".into()).to_ascii_lowercase();
        if files.is_empty() || (has("--out") && value("--out", 1).is_none()) || !FORMATS.contains(&format.as_str()) {
            return Some(usage_error(&format!(
                "--transcribe <file or folder>... [Parakeet|Cohere|Canary|Omnilingual|Whisper] [--out <folder> [--format {}]]",
                FORMATS.join("|")
            )));
        }
        return Some(transcribe_files(&files, model, value("--out", 1).map(PathBuf::from), &format));
    }
    if has("--retranscribe") {
        attach_console();
        return Some(match value("--retranscribe", 1) {
            Some(note) => retranscribe(Path::new(&note)),
            None => usage_error("--retranscribe <note.md>"),
        });
    }
    if has("--summarize") {
        attach_console();
        return Some(match value("--summarize", 1) {
            Some(note) => summarize(Path::new(&note), value("--summarize", 2), value("--summarize", 3)),
            None => usage_error("--summarize <note.md> [Local [qwen3.5-4b|qwen3.5-9b]|Ollama|ChatGPT|Claude|OpenRouter|OpenAI|Gemini|Mistral|Groq|DeepSeek|xAI|Custom]"),
        });
    }
    if has("--selftest") {
        attach_console();
        let seconds = value("--selftest", 1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(6).clamp(2, 600);
        return Some(selftest(seconds));
    }
    if has("--policy") {
        attach_console();
        let (report, good) = policy::report();
        println!("{report}");
        return Some(i32::from(!good));
    }
    if has("--policy-templates") {
        attach_console();
        return Some(match value("--policy-templates", 1).map(|folder| policy::write_templates(Path::new(&folder))) {
            Some(Ok(())) => 0,
            Some(Err(e)) => {
                eprintln!("{e}");
                1
            }
            None => usage_error("--policy-templates <folder>"),
        });
    }
    #[cfg(target_os = "macos")]
    if has("--audio-programs") {
        print!("{}", noforgetti_core::detect::report());
        return Some(0);
    }
    #[cfg(any(windows, target_os = "macos"))]
    if has("--call-window") {
        attach_console();
        print!("{}", noforgetti_core::detect::callwin::describe());
        return Some(0);
    }
    None
}

/// How the program is called on a command line.
const PROGRAM: &str = if cfg!(windows) { "Noforgetti.exe" } else { "noforgetti" };

fn usage_error(usage: &str) -> i32 {
    eprintln!("Usage: {PROGRAM} {usage}");
    2
}

/// "Noforgetti 0.9.0 (x64)": enough for an RMM tool to tell which build is installed.
pub fn version_line() -> String {
    let arch = if noforgetti_core::arch::arm64() { if noforgetti_core::arch::emulated() { "x64 on ARM64" } else { "ARM64" } } else { "x64" };
    format!("Noforgetti {} ({arch})", env!("CARGO_PKG_VERSION"))
}

/// Lines of the help that mean nothing elsewhere.
const WINDOWS_ONLY: [&str; 5] = ["--install", "--policy-templates", "for everyone on this computer", "--with-models also", "--offline also"];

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
        "  Noforgetti.exe --transcribe <file or folder>... [model] [--out <folder> [--format md|txt|srt|vtt|docx|pdf]]",
        "                                       Transcribe files into a folder, one text each; without --out into a test folder.",
        "  Noforgetti.exe --retranscribe <note>  Make a note's transcript again from its kept audio, in place.",
        "  Noforgetti.exe --summarize <note> [provider] Summarise a note, in place.",
        "  Noforgetti.exe --selftest [seconds]  Check devices, call detection, recording and packing the audio.",
        "  Noforgetti.exe --call-window       What is recognised in a running Teams call, names and texts blanked out.",
        #[cfg(target_os = "macos")]
        "  Noforgetti.exe --audio-programs      Programs that use sound or keep the Mac awake, as call detection sees them.",
        "  Noforgetti.exe --install [--silent] [--no-launch]       Install or update for this user.",
        "  Noforgetti.exe --install --all-users [--with-models] [--offline] [--silent]",
        "                                       Install or update for everyone on this computer, as administrator or SYSTEM.",
        "                                       --with-models also puts the models there, once for all of them.",
        "                                       --offline also fixes offline mode, so that nobody can go online with it.",
        "  Noforgetti.exe --uninstall [--silent] [--remove-data]   Remove Noforgetti (the notes stay).",
        "  Noforgetti.exe --offline-package <folder> [--model <id>] [--with-summaries [id]]",
        "                                       Pack this program and its models for a computer without internet.",
        "  Noforgetti.exe --update [--silent] [--beta]             Look for an update and install it.",
        "  Noforgetti.exe --policy              Show the rules of the organisation on this computer and whether each one counts.",
        "  Noforgetti.exe --policy-templates <folder>  Write the templates for Group Policy and Intune (ADMX) there.",
        "  Noforgetti.exe --mcp                 Let an AI assistant read your notes (stdin and stdout).",
        "",
        "Exit codes: 0 done, 1 failed or not running, 2 wrong use.",
    ]
    .into_iter()
    .filter(|line| cfg!(windows) || !WINDOWS_ONLY.iter().any(|w| line.contains(w)))
    .map(|line| match line.split_once("Noforgetti.exe") {
        // A shorter name, and what it does still in one column.
        Some((before, rest)) if !cfg!(windows) => {
            let (what, does) = rest.split_once("  ").map_or((rest, None), |(what, does)| (what, Some(does)));
            format!("{before}noforgetti{what}{}", does.map(|d| format!("      {d}")).unwrap_or_default()).replace("in the tray", "in the menu bar")
        }
        _ => line.to_string(),
    })
    .collect::<Vec<_>>()
    .join("\n")
}

pub fn attach_console() {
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

/// What `--transcribe --out` can write, by file extension.
const FORMATS: [&str; 6] = ["md", "txt", "srt", "vtt", "docx", "pdf"];

/// The files after `--transcribe`, up to the next switch. A last word that is no file is the name of a model.
fn files_and_model(args: &[String]) -> (Vec<PathBuf>, Option<String>) {
    let mut given: Vec<PathBuf> =
        args.iter().skip_while(|a| !a.eq_ignore_ascii_case("--transcribe")).skip(1).take_while(|a| !a.starts_with("--")).map(PathBuf::from).collect();
    let model = (given.len() > 1).then(|| given.pop_if(|last| last.extension().is_none() && !last.exists())).flatten();
    (given, model.map(|m| m.to_string_lossy().into_owned()))
}

fn transcribe_files(files: &[PathBuf], model: Option<String>, out: Option<PathBuf>, format: &str) -> i32 {
    let mut config = Config::load();
    noforgetti_core::http::set_offline(config.privacy.offline);
    if let Some(wanted) = model {
        match models::offered().find(|m| m.id.eq_ignore_ascii_case(&wanted) || m.name.eq_ignore_ascii_case(&wanted)) {
            Some(m) => config.transcription.model = m.id.to_string(),
            None => {
                eprintln!("{}: {}", t("Unknown model", "Unbekanntes Modell"), models::offered().map(|m| m.id).collect::<Vec<_>>().join(", "));
                return 2;
            }
        }
    }
    let mut written = Vec::new();
    let mut code = 0;
    let files = with_folders(files);
    for file in &files {
        let target = out.as_ref().map(|dir| dir.join(file.file_stem().unwrap_or_default()).with_added_extension(format));
        if let Some(target) = &target {
            if written.contains(target) {
                eprintln!("{}: {}", file.display(), t("another file has the same name", "eine andere Datei heißt genauso"));
                code = 1;
                continue;
            }
            written.push(target.clone());
            // A text that is there may have been corrected by hand. It also lets a long list go on where it stopped.
            if target.exists() {
                eprintln!("{}: {}", target.display(), t("already there, skipped", "schon da, übersprungen"));
                continue;
            }
        }
        code = code.max(transcribe_file(file, &config, target.as_deref()));
    }
    if files.is_empty() {
        eprintln!("{}", t("No audio or video files there.", "Dort sind keine Audio- oder Videodateien."));
        return 1;
    }
    code
}

/// The files, and for a folder the recordings in it: the shells of Windows leave `*.mp3` as it is.
fn with_folders(given: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in given {
        match std::fs::read_dir(path) {
            Ok(inside) => {
                let mut inside: Vec<PathBuf> = inside.flatten().map(|e| e.path()).filter(|p| audio_file::is_supported(p)).collect();
                inside.sort();
                files.extend(inside);
            }
            Err(_) => files.push(path.clone()),
        }
    }
    files
}

/// The transcript in the format its file extension names.
fn in_format(note: &str, seconds: f64, lines: &[Line], extension: &str) -> anyhow::Result<Vec<u8>> {
    let (body, heard) = (note::body(note), spoken::turns(lines));
    Ok(match extension {
        "txt" => export::plain_text(body).into_bytes(),
        "srt" | "vtt" => export::subtitles(body, &[seconds], &heard, extension == "vtt")?.into_bytes(),
        "docx" => export::docx(body)?,
        "pdf" => export::pdf(body)?,
        _ => note.as_bytes().to_vec(),
    })
}

fn transcribe_file(file: &Path, config: &Config, target: Option<&Path>) -> i32 {
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let result = pipeline::ensure_models(config, &cancel, &mut |percent, text| println!("{text}{}", percent.map(|p| format!(" {p} %")).unwrap_or_default()))
        .and_then(|()| {
            let mut last = 0;
            // Two of these may run at the same time.
            pipeline::import(file, &format!("import-cli-{}", std::process::id()), config, &mut |f| {
                let percent = (f * 100.0) as u32 / 10 * 10;
                if percent != last {
                    last = percent;
                    println!("  {percent} %");
                }
            }, &cancel)
        })
        .and_then(|(meeting, transcript, seconds)| {
            let lines = pipeline::lines(&transcript);
            let path = match target {
                Some(target) => {
                    let extension = target.extension().and_then(|e| e.to_str()).unwrap_or_default();
                    let bytes = in_format(&note::new_note(&meeting, &lines), seconds, &transcript.lines, extension)?;
                    std::fs::create_dir_all(target.parent().unwrap_or(target))?;
                    // Under its name only once it is whole: a file that is there counts as done.
                    let part = target.with_added_extension("part");
                    note::write_through(&part, &bytes)?;
                    std::fs::rename(&part, target)?;
                    target.to_path_buf()
                }
                None => {
                    let path = note::write(&sandbox(), &meeting, &lines)?;
                    if let Some(audio) = meeting.audio.first() {
                        spoken::keep(audio, &transcript.lines);
                    }
                    path
                }
            };
            Ok((path, meeting.model, meeting.remark, lines.len(), seconds))
        });
    match result {
        Ok((path, model, remark, lines, seconds)) => {
            if !remark.is_empty() {
                println!("{remark}");
            }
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

/// Checks in this order: settings, devices, call detection, a short recording,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_last_word_that_is_no_file_names_the_model() {
        let read = |line: &str| files_and_model(&line.split(' ').map(String::from).collect::<Vec<_>>());
        let files = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(read("--transcribe a.mp3"), (files(&["a.mp3"]), None));
        assert_eq!(read("--transcribe a.mp3 b.wav --out texts"), (files(&["a.mp3", "b.wav"]), None));
        assert_eq!(read("--transcribe a.mp3 b.wav Cohere --out texts"), (files(&["a.mp3", "b.wav"]), Some("Cohere".into())));
        assert_eq!(read("--transcribe --out texts"), (files(&[]), None));
    }

    #[test]
    fn a_folder_stands_for_the_recordings_in_it() {
        let dir = std::env::temp_dir().join(format!("nf-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        ["b.mp3", "a.WAV", "notes.txt"].iter().for_each(|name| std::fs::write(dir.join(name), "").unwrap());
        let alone = PathBuf::from("alone.mp3");
        assert_eq!(with_folders(&[dir.clone(), alone.clone()]), [dir.join("a.WAV"), dir.join("b.mp3"), alone]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_format_of_the_command_line_can_be_written() {
        let start = time::PlainDateTime::MIN + time::Duration::days(4_000_000);
        let meeting = note::Meeting {
            title: "Interview".into(),
            app: None,
            call_start: start,
            start,
            end: start + time::Duration::seconds(5),
            model: "Parakeet".into(),
            audio: Vec::new(),
            recovered: false,
            pauses: Vec::new(),
            remark: String::new(),
        };
        let heard = vec![Line { text: "Hello there.".into(), start: 1.0, end: 2.0, words: vec![1.0, 1.5], speaker: "Me".into() }];
        let transcript = noforgetti_core::transcribe::Transcript { lines: heard.clone(), ..Default::default() };
        let text = note::new_note(&meeting, &pipeline::lines(&transcript));
        for format in FORMATS {
            let bytes = in_format(&text, 5.0, &heard, format).unwrap();
            let start: &[u8] = match format {
                "docx" => b"PK",
                "pdf" => b"%PDF",
                "vtt" => b"WEBVTT",
                "srt" => b"1",
                "md" => b"---",
                _ => b"",
            };
            assert!(bytes.starts_with(start) && !bytes.is_empty(), "{format}");
        }
    }
}
