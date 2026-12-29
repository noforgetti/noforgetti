//! The built-in language model: Qwen 3.5 run by llama.cpp's server on this computer (`llama`), so summaries, questions
//! and translations work without Ollama or an account. The server starts on first use and stops after a few idle minutes.

use super::api::read_chat_stream;
use super::{Cancelled, unreachable_or};
use crate::download::{self, Progress};
use crate::i18n::t;
use crate::llama::{self, Server};
use crate::{http, paths};
use anyhow::{Result, bail};
use serde_json::json;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// A model running on this computer (Qwen 3.5, 4B or 9B parameters).
#[derive(Debug, PartialEq)]
pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    /// Memory the computer needs to run it comfortably.
    pub ram_gb: u64,
}

/// 4B fits any computer with 8 GB; 9B needs 16 GB but invents far fewer details, so it is the recommendation
/// wherever it fits.
pub static MODELS: [Model; 2] = [
    Model {
        id: "qwen3.5-4b",
        name: "Qwen 3.5 4B",
        file: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/resolve/8d43d974efc48399cb58957ad49c8b26bf5a109c/Qwen3.5-4B-Q4_K_M.gguf",
        sha256: "217002fa8008ef4fc6d548353a3aebef055a96e6ff8e0e2c0953ef8254a89c14",
        bytes: 3_032_091_584,
        ram_gb: 8,
    },
    Model {
        id: "qwen3.5-9b",
        name: "Qwen 3.5 9B",
        file: "Qwen3.5-9B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf",
        sha256: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
        bytes: 5_680_522_464,
        ram_gb: 16,
    },
];

/// Enough for a good hour of talk; longer calls are summarised in parts.
pub const CONTEXT_TOKENS: usize = 32768;

/// How long an unused server keeps the model in memory, so follow-up questions answer quickly. Shorter where the memory is
/// needed for other things.
fn idle_for() -> Duration {
    Duration::from_secs(if ram_gb() < 16 { 60 } else { 5 * 60 })
}

pub fn supported() -> bool {
    llama::supported()
}

pub fn dir() -> PathBuf {
    paths::models_dir().join("llm")
}

fn path_of(model: &Model) -> PathBuf {
    crate::models::locate(&format!("llm/{}", model.file), model.bytes)
}

/// The one the IT put on this computer for everyone; a user cannot remove it.
pub fn for_everyone(model: &Model) -> bool {
    !path_of(model).starts_with(dir())
}

/// Physical memory in GB, rounded; the model choice depends on it. 0 when it cannot be read.
pub fn ram_gb() -> u64 {
    total_ram().map_or(0, |bytes| (bytes as f64 / 1_073_741_824.0).round() as u64)
}

#[cfg(windows)]
fn total_ram() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys)
}

#[cfg(target_os = "macos")]
fn total_ram() -> Option<u64> {
    let out = std::process::Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn total_ram() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb: u64 = info.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.trim().trim_end_matches("kB").trim().parse().ok()?;
    Some(kb * 1024)
}

/// The largest model this computer has the memory for.
pub fn recommended() -> &'static Model {
    let ram = ram_gb();
    MODELS.iter().rfind(|m| m.ram_gb <= ram).unwrap_or(&MODELS[0])
}

/// Whether the recommended model runs well here: the system has a runtime and the memory is known to be enough.
pub fn fits() -> bool {
    supported() && recommended().ram_gb <= ram_gb()
}

/// Whether the recommended model may come by itself: the disk has room and the connection is not a phone's or another
/// one that costs by the gigabyte.
pub fn easy_to_fetch() -> bool {
    let there = std::fs::metadata(download::part_path(&path_of(recommended()))).map_or(0, |m| m.len());
    let needed = download_size(recommended()).saturating_sub(there) + download::SPARE;
    download::free_space(&paths::models_dir()).is_none_or(|free| free > needed) && !download::metered()
}

/// The model with this id. Without a known one: the recommended model if it is downloaded, else any downloaded one,
/// else the recommended one (to offer for download).
pub fn model(id: &str) -> &'static Model {
    MODELS.iter().find(|m| m.id == id).unwrap_or_else(|| {
        let best = recommended();
        if is_installed(best) { best } else { MODELS.iter().rfind(|m| is_installed(m)).unwrap_or(best) }
    })
}

/// Whether the model lies here. The program that runs it is small beside it and comes with its first question if it is
/// missing: a newer version of the app brings a newer one, and that must not cost anybody the gigabytes again.
pub fn is_installed(model: &Model) -> bool {
    supported() && path_of(model).exists()
}

/// What is still missing for this model, in bytes, for the settings page.
pub fn download_size(model: &Model) -> u64 {
    llama::missing().map_or(0, |zip| zip.size) + if path_of(model).exists() { 0 } else { model.bytes }
}

/// Downloads what is missing. `progress` covers both downloads as one.
pub fn install(model: &Model, mut progress: impl FnMut(Progress), cancel: &AtomicBool) -> Result<()> {
    if !supported() {
        bail!(t("The built-in model is not available on this system yet.", "Das eingebaute Modell gibt es auf diesem System noch nicht."));
    }
    std::fs::create_dir_all(dir())?;
    // Each download looks for its own room: what an earlier try left there counts as done.
    let total = download_size(model).max(1);
    let mut before = 0;
    if let Some(zip) = llama::missing() {
        download::download(zip.url, &zip.local(), Some(zip.sha256), Some(zip.size), |p| progress(Progress { done: before + p.done, total: Some(total), speed: p.speed }), cancel)?;
        before = zip.size;
    }
    if !path_of(model).exists() {
        download::download(model.url, &path_of(model), Some(model.sha256), Some(model.bytes), |p| progress(Progress { done: before + p.done, total: Some(total), speed: p.speed }), cancel)?;
    }
    progress(Progress { done: total, total: Some(total), speed: 0.0 });
    log::info!("Local language model ready: {} with llama.cpp {}", model.name, llama::BUILD);
    Ok(())
}

/// Deletes a model; with the last one also llama.cpp.
pub fn uninstall(model: &Model) -> Result<()> {
    if SERVER.users() > 0 {
        bail!(t(
            "The built-in model is working right now. Remove it once the summary is done.",
            "Das eingebaute Modell arbeitet gerade. Entferne es, wenn die Zusammenfassung fertig ist."
        ));
    }
    stop();
    let _ = std::fs::remove_file(dir().join(model.file));
    llama::remove_if_unused();
    Ok(())
}

// ---- The server -------------------------------------------------------------------------------------------------

static SERVER: Server = Server::new();
static WATCHER: Once = Once::new();

pub fn stop() {
    SERVER.stop();
}

/// Cancelled, and it still reads the text without a word: it ends, unless it works for somebody else too.
pub fn interrupt() {
    if SERVER.users() == 1 {
        SERVER.stop();
    }
}

/// Memory for something else, where there is little of it: a server that only waits for the next question goes.
pub fn make_room() {
    if ram_gb() < 24 {
        SERVER.stop_unless_used();
    }
}

fn watch_idle() {
    WATCHER.call_once(|| {
        std::thread::spawn(|| {
            loop {
                std::thread::sleep(Duration::from_secs(15));
                if SERVER.idle(idle_for()) {
                    log::info!("Local model stopped after being idle.");
                    SERVER.stop_unless_used();
                }
            }
        });
    });
}

/// Endpoint and API key of a running server for `model`, starting one if needed.
fn ensure_started(model: &'static Model, cancel: &AtomicBool) -> Result<(String, String)> {
    if !is_installed(model) {
        bail!(t("Download the built-in model on the Summary page first.", "Lade zuerst das eingebaute Modell auf der Seite Zusammenfassung herunter."));
    }
    if let Some(zip) = llama::missing() {
        download::download(zip.url, &zip.local(), Some(zip.sha256), Some(zip.size), |_| {}, cancel).map_err(|e| if cancel.load(Ordering::Relaxed) { Cancelled.into() } else { e })?;
    }
    let mut args: Vec<OsString> = vec!["-m".into(), path_of(model).into()];
    // Summaries need no thinking out loud. A few checkpoints of 50 MB are enough for the next question about the same call
    // to be answered at once.
    args.extend(["-c", &CONTEXT_TOKENS.to_string(), "--reasoning", "off", "--ctx-checkpoints", "3"].map(OsString::from));
    let found = SERVER.ensure_started(model.id, &args, cancel)?;
    watch_idle();
    Ok(found)
}

/// More text than the model can take in: no other chip would change that.
#[derive(Debug)]
struct TooLong;

impl std::fmt::Display for TooLong {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(t("The text is too long for the built-in model.", "Der Text ist zu lang für das eingebaute Modell."))
    }
}

impl std::error::Error for TooLong {}

/// One chat request; starts the server first if needed.
pub fn chat(model: &'static Model, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let answer = chat_somehow(model, system, user, cancel, on_text);
    // Stopped to make room for a call it fails as well, and then nobody has the time to read gigabytes.
    let failed = answer.as_ref().is_err_and(|e| !e.is::<Cancelled>() && !e.is::<TooLong>() && !e.is::<http::Offline>());
    if failed && !cancel.load(Ordering::Relaxed) && remove_if_damaged(model) {
        bail!(t(
            "The file of the built-in model was damaged and has been removed. Download it again on the Summary page.",
            "Die Datei des eingebauten Modells war beschädigt und wurde entfernt. Lade es auf der Seite Zusammenfassung noch einmal herunter."
        ));
    }
    answer
}

/// A graphics driver can load the model and still fail or say
/// nothing when it should answer: then the processor does it, now and until the app ends. Not while another answer is
/// being written, which a restart would cut off.
fn chat_somehow(model: &'static Model, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let _busy = SERVER.busy();
    let mut said = false;
    let first = chat_once(model, system, user, cancel, &mut |text| {
        said |= !text.trim().is_empty();
        on_text(text);
    });
    let failed = match &first {
        Ok(answer) => answer.trim().is_empty(),
        Err(e) => !e.is::<Cancelled>() && !e.is::<TooLong>(),
    };
    if !failed || said || cancel.load(Ordering::Relaxed) || SERVER.cpu_only() || !is_installed(model) || SERVER.users() > 1 {
        return first;
    }
    log::warn!("The local model gave no answer on the graphics chip; trying the processor only. {}", first.err().map(|e| format!("{e:#}")).unwrap_or_default());
    SERVER.use_cpu_only(true);
    stop();
    let second = chat_once(model, system, user, cancel, on_text);
    if second.as_ref().map_or(true, |answer| answer.trim().is_empty()) {
        SERVER.use_cpu_only(false); // it was not the graphics chip
    }
    second
}

/// A file of the right size whose content is not what was downloaded (a disk error) would fail the same way for ever.
fn remove_if_damaged(model: &Model) -> bool {
    let file = dir().join(model.file);
    let damaged = file.is_file() && download::sha256(&file).is_ok_and(|hash| !hash.eq_ignore_ascii_case(model.sha256));
    if damaged {
        log::warn!("{} is damaged and goes", model.file);
        stop();
        SERVER.use_cpu_only(false); // it was not the graphics chip
    }
    damaged && std::fs::remove_file(file).is_ok()
}

/// The answer has no thinking part: `--reasoning off`, and the service strips a stray `<think>` block anyway.
fn chat_once(model: &'static Model, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let (endpoint, key) = ensure_started(model, cancel)?;
    // The server's own temperature is 0.8: the same call then got its dates right in one summary and wrong in the next.
    // The limit is twice the longest summary: a small model that starts to repeat itself would go on for an hour.
    let body = json!({"model": "local", "temperature": 0.2, "max_tokens": 4096, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}], "stream": true});
    let auth = format!("Bearer {key}");
    let could_not = || t("The built-in model could not answer. Details are in the log.", "Das eingebaute Modell konnte nicht antworten. Details stehen im Protokoll.").to_string();
    let response = http::post_json(&format!("{endpoint}/v1/chat/completions"), &[("Authorization", &auth)], &body).map_err(|e| unreachable_or(e, could_not()))?;
    if !(200..300).contains(&response.status) {
        let status = response.status;
        let text = response.text().unwrap_or_default();
        log::warn!("Local model answered {status}");
        if status == 400 && text.to_ascii_lowercase().contains("context") {
            return Err(TooLong.into());
        }
        bail!(could_not());
    }
    Ok(read_chat_stream(response, model.name, cancel, on_text)?.text)
}

/// Starts the built-in model and asks it for one word, so a broken download or graphics driver shows up here.
pub fn test(model: &'static Model, cancel: &AtomicBool) -> Option<String> {
    match chat(model, "Answer with the single word OK.", "Ready?", cancel, &mut |_| {}) {
        Ok(answer) if !answer.trim().is_empty() => None,
        Ok(_) => Some(t("The built-in model gave no answer.", "Das eingebaute Modell hat nicht geantwortet.").into()),
        Err(e) => Some(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_model_that_fits_is_recommended() {
        // Whatever this machine has, the pick is one of ours and never needs more memory than there is, unless
        // even the smallest does not fit.
        let r = recommended();
        assert!(MODELS.contains(r) && (r.ram_gb <= ram_gb() || r == &MODELS[0]));
        assert_eq!(model("qwen3.5-9b").name, "Qwen 3.5 9B");
        assert!(MODELS.iter().all(|m| m.sha256.len() == 64 && m.url.starts_with("https://huggingface.co/")));
    }

    #[test]
    fn a_missing_download_is_reported_not_started() {
        let never = AtomicBool::new(false);
        // Not installed in a fresh models folder: asking must say what to do and must not start anything.
        if !is_installed(&MODELS[0]) {
            let e = chat(&MODELS[0], "s", "u", &never, &mut |_| {}).unwrap_err();
            assert!(e.to_string().contains("Download the built-in model"), "{e}");
            assert_eq!(SERVER.users(), 0);
        }
    }

    #[cfg(windows)]
    #[test]
    fn disk_space_and_memory_can_be_asked() {
        assert!(download::free_space(&std::env::temp_dir()).unwrap() > 0);
        assert!(ram_gb() >= 1);
    }

    /// Needs the downloaded runtime and model: `cargo test -p noforgetti-core live_ -- --ignored --nocapture`.
    #[test]
    #[ignore = "starts the real built-in model"]
    fn live_the_built_in_model_starts_streams_and_stops() {
        let model = &MODELS[0];
        if !is_installed(model) {
            eprintln!("built-in model not installed here, skipped");
            return;
        }
        let cancel = AtomicBool::new(false);
        let started = std::time::Instant::now();
        let mut pieces = 0;
        let answer = chat(model, "Answer with the single word OK.", "Ready?", &cancel, &mut |_| pieces += 1).unwrap();
        eprintln!("answer {answer:?} in {:.1} s, {pieces} pieces", started.elapsed().as_secs_f32());
        assert!(!answer.trim().is_empty() && pieces > 0);
        assert!(SERVER.is_running(), "the server stays up for the next request");
        assert_eq!(test(model, &cancel), None);
        stop();
        assert!(!SERVER.is_running());
    }
}
