//! The built-in language model: Qwen 3.5 run by llama.cpp's server on this computer, so summaries, questions and
//! translations work without Ollama or an account. Both downloads are pinned and checked against SHA-256. The server
//! starts on first use, listens on 127.0.0.1 only, and stops after a few idle minutes and together with the app.
//!
//! Windows only for now (the Vulkan build uses any graphics chip and falls back to the processor). The Mac side adds
//! llama.cpp's Metal build, a `.tar.gz` that `download::extract` does not read yet.

use super::api::read_chat_stream;
use super::{Cancelled, unreachable_or};
use crate::download::{self, Progress};
use crate::i18n::t;
use crate::{http, paths};
use anyhow::{Result, anyhow, bail};
use serde_json::json;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};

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

const BUILD: &str = "b13335";

/// How long an unused server keeps the model in memory, so follow-up questions answer quickly. Shorter where the memory is
/// needed for other things.
fn idle_for() -> Duration {
    Duration::from_secs(if ram_gb() < 16 { 60 } else { 5 * 60 })
}

/// Loading 3 GB takes a few seconds from an SSD, longer from a busy disk.
const START_WITHIN: Duration = Duration::from_secs(3 * 60);

struct Runtime {
    url: String,
    sha256: &'static str,
    bytes: u64,
}

/// The pinned llama.cpp release for this system; None where the built-in model does not run yet.
fn runtime() -> Option<Runtime> {
    #[cfg(windows)]
    {
        let (arch, sha256, bytes) = if crate::arch::arm64() {
            ("arm64", "781bd1f6e7d79cbfc8d0f6359e8e781b9da235dce3172700c8630de85b802ff7", 18_840_618)
        } else {
            ("x64", "fa8d292503cb37e6962828649550eeef45418c5ebb31a8503a1fef11199174cf", 30_545_104)
        };
        Some(Runtime { url: format!("https://github.com/ggml-org/llama.cpp/releases/download/{BUILD}/llama-{BUILD}-bin-win-vulkan-{arch}.zip"), sha256, bytes })
    }
    #[cfg(not(windows))]
    None
}

pub fn supported() -> bool {
    runtime().is_some()
}

pub fn dir() -> PathBuf {
    paths::models_dir().join("llm")
}

fn runtime_dir() -> PathBuf {
    dir().join(format!("llama-{BUILD}-{}", if crate::arch::arm64() { "arm64" } else { "x64" }))
}

fn server_exe() -> PathBuf {
    runtime_dir().join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" })
}

fn path_of(model: &Model) -> PathBuf {
    dir().join(model.file)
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
    let out = Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()?;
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
    let needed = download_size(recommended()) + download::SPARE;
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

pub fn is_installed(model: &Model) -> bool {
    server_exe().exists() && path_of(model).exists()
}

/// What is still missing for this model, in bytes, for the settings page.
pub fn download_size(model: &Model) -> u64 {
    let runtime = if server_exe().exists() { 0 } else { runtime().map_or(0, |r| r.bytes) };
    runtime + if path_of(model).exists() { 0 } else { model.bytes }
}

/// Downloads what is missing and unpacks the runtime. `progress` covers both downloads as one.
pub fn install(model: &Model, mut progress: impl FnMut(Progress), cancel: &AtomicBool) -> Result<()> {
    let Some(rt) = runtime() else { bail!(t("The built-in model is not available on this system yet.", "Das eingebaute Modell gibt es auf diesem System noch nicht.")) };
    std::fs::create_dir_all(dir())?;
    let total = download_size(model).max(1);

    download::check_room(&dir(), total)?;

    let mut before = 0;
    if !server_exe().exists() {
        let zip = dir().join("runtime.zip");
        download::download(&rt.url, &zip, Some(rt.sha256), Some(rt.bytes), |p| progress(Progress { done: before + p.done, total: Some(total), speed: p.speed }), cancel)?;
        download::extract(&zip, &runtime_dir())?;
        let _ = std::fs::remove_file(&zip);
        // Older builds left behind by an update of Noforgetti.
        for old in std::fs::read_dir(dir())?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("llama-") && e.path() != runtime_dir()) {
            let _ = std::fs::remove_dir_all(old.path());
        }
        before = rt.bytes;
    }
    if !path_of(model).exists() {
        download::download(model.url, &path_of(model), Some(model.sha256), Some(model.bytes), |p| progress(Progress { done: before + p.done, total: Some(total), speed: p.speed }), cancel)?;
    }
    progress(Progress { done: total, total: Some(total), speed: 0.0 });
    log::info!("Local language model ready: {} with llama.cpp {BUILD}", model.name);
    Ok(())
}

/// Deletes a model; with the last one also the runtime.
pub fn uninstall(model: &Model) -> Result<()> {
    if BUSY.load(Ordering::SeqCst) > 0 {
        bail!(t(
            "The built-in model is working right now. Remove it once the summary is done.",
            "Das eingebaute Modell arbeitet gerade. Entferne es, wenn die Zusammenfassung fertig ist."
        ));
    }
    stop();
    let _ = std::fs::remove_file(path_of(model));
    if !MODELS.iter().any(|m| path_of(m).exists()) {
        let _ = std::fs::remove_dir_all(dir());
    }
    Ok(())
}

// ---- The server -------------------------------------------------------------------------------------------------

struct Running {
    child: Child,
    endpoint: String,
    key: String,
    model: &'static str,
    last_used: Instant,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
/// One start at a time; requests that find a running server do not wait for it.
static STARTING: Mutex<()> = Mutex::new(());
static BUSY: AtomicUsize = AtomicUsize::new(0);
/// A broken graphics driver can crash the server while it loads; the processor always works, and is remembered.
static CPU_ONLY: AtomicBool = AtomicBool::new(false);
static WATCHER: Once = Once::new();

fn running() -> MutexGuard<'static, Option<Running>> {
    RUNNING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Counts a request in flight, so the idle timer never cuts off a long summary, and restarts the countdown at the end.
struct Busy;

impl Busy {
    fn new() -> Self {
        BUSY.fetch_add(1, Ordering::SeqCst);
        Busy
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.fetch_sub(1, Ordering::SeqCst);
        if let Some(r) = running().as_mut() {
            r.last_used = Instant::now();
        }
    }
}

/// Stops the server. The app calls this on exit; a crash is covered by the job object (Windows).
pub fn stop() {
    if let Some(mut r) = running().take() {
        let _ = r.child.kill();
        let _ = r.child.wait();
    }
}

/// Memory for something else, where there is little of it: a server that only waits for the next question goes.
pub fn make_room() {
    if ram_gb() < 16 && BUSY.load(Ordering::SeqCst) == 0 {
        stop();
    }
}

fn watch_idle() {
    WATCHER.call_once(|| {
        std::thread::spawn(|| {
            loop {
                std::thread::sleep(Duration::from_secs(15));
                let idle = running().as_ref().is_some_and(|r| r.last_used.elapsed() > idle_for());
                if idle && BUSY.load(Ordering::SeqCst) == 0 {
                    log::info!("Local model stopped after being idle.");
                    stop();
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
    let _start = STARTING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = running().as_mut()
        && r.model == model.id
        && r.child.try_wait().ok().flatten().is_none()
    {
        r.last_used = Instant::now();
        return Ok((r.endpoint.clone(), r.key.clone()));
    }
    stop(); // another model was chosen meanwhile, or the server died
    let cpu_first = CPU_ONLY.load(Ordering::Relaxed);
    if let Some(found) = launch(model, cpu_first, cancel)? {
        return Ok(found);
    }
    if !cpu_first {
        log::warn!("Local model failed on the graphics chip; trying the processor only.");
        CPU_ONLY.store(true, Ordering::Relaxed);
        if let Some(found) = launch(model, true, cancel)? {
            return Ok(found);
        }
    }
    bail!(t("The built-in model could not start. Details are in the log.", "Das eingebaute Modell ließ sich nicht starten. Details stehen im Protokoll."))
}

/// Starts the server and waits until it answers; None when it stopped while loading.
fn launch(model: &'static Model, cpu_only: bool, cancel: &AtomicBool) -> Result<Option<(String, String)>> {
    let port = free_port()?;
    // The server allows any web page to call it (CORS), so it only answers with this per-start key.
    let key = super::secrets::hex(&super::secrets::random_bytes(16));
    let threads = (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).max(1);
    let mut command = Command::new(server_exe());
    command
        .current_dir(runtime_dir())
        .arg("-m")
        .arg(path_of(model))
        .args(["--host", "127.0.0.1", "--port", &port.to_string(), "-c", &CONTEXT_TOKENS.to_string(), "-np", "1", "-t", &threads.to_string()])
        // Summaries need no thinking out loud, and nothing may go online.
        .args(["--reasoning", "off", "--no-webui", "--offline", "--api-key", &key])
        // Its cache of earlier requests grew by 2 GB over one long call. A few checkpoints of 50 MB are enough for the next
        // question about the same call to be answered at once.
        .args(["--cache-ram", "0", "--ctx-checkpoints", "3"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if ram_gb() >= 16 {
        // Read straight into place, the model is there three times as fast. Where memory is short it stays mapped, so that
        // the system can drop parts of it instead of writing them to the page file.
        command.args(["--load-mode", "none"]);
    }
    if cpu_only {
        command.args(["--device", "none"]);
    }
    #[cfg(windows)]
    // CREATE_NO_WINDOW and BELOW_NORMAL_PRIORITY_CLASS: whatever the user does meanwhile, a call above all, comes first.
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000 | 0x4000);
    let mut child = command.spawn().map_err(|e| {
        log::warn!("Could not start the local model: {e}");
        anyhow!(t("The built-in model could not start.", "Das eingebaute Modell ließ sich nicht starten."))
    })?;
    keep_with_us(&child);
    let output = Arc::new(Mutex::new(VecDeque::new()));
    // Unread pipes fill up and stall the server, so both are drained into a short ring.
    if let Some(out) = child.stdout.take() {
        drain(out, output.clone());
    }
    if let Some(err) = child.stderr.take() {
        drain(err, output.clone());
    }
    let endpoint = format!("http://127.0.0.1:{port}");
    *running() = Some(Running { child, endpoint: endpoint.clone(), key: key.clone(), model: model.id, last_used: Instant::now() });
    watch_idle();

    let started = Instant::now();
    while started.elapsed() < START_WITHIN {
        if cancel.load(Ordering::Relaxed) {
            stop();
            return Err(Cancelled.into());
        }
        {
            let mut guard = running();
            let Some(r) = guard.as_mut().filter(|r| r.endpoint == endpoint) else {
                bail!(t("The built-in model was stopped while it started.", "Das eingebaute Modell wurde beim Starten angehalten."));
            };
            if r.child.try_wait().ok().flatten().is_some() {
                let tail: Vec<String> = output.lock().map(|o| o.iter().rev().take(15).rev().cloned().collect()).unwrap_or_default();
                log::warn!("Local model stopped while loading ({}):\n{}", if cpu_only { "processor" } else { "graphics chip" }, tail.join("\n"));
                *guard = None;
                return Ok(None);
            }
        }
        // 503 while it loads, 200 when it is ready.
        if http::get(&format!("{endpoint}/health"), &[]).is_ok_and(|r| r.status == 200) {
            let note: Vec<String> = output.lock().map(|o| o.iter().filter(|l| l.contains("Vulkan") || l.contains("offloaded")).take(3).cloned().collect()).unwrap_or_default();
            log::info!("Local model loaded in {:.1} s ({threads} threads). {}", started.elapsed().as_secs_f32(), note.join(" | "));
            return Ok(Some((endpoint, key)));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    stop();
    bail!(t("The built-in model took too long to start.", "Das eingebaute Modell hat zu lange zum Starten gebraucht."))
}

fn drain(pipe: impl std::io::Read + Send + 'static, output: Arc<Mutex<VecDeque<String>>>) {
    std::thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(|l| l.ok()) {
            if let Ok(mut o) = output.lock() {
                o.push_back(line);
                if o.len() > 200 {
                    o.pop_front();
                }
            }
        }
    });
}

fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    Ok(listener.local_addr()?.port())
}

/// Puts the server into a job that Windows closes with Noforgetti, so a crash never leaves 3 GB of model in memory.
fn keep_with_us(child: &Child) {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use std::sync::OnceLock;
        use windows_sys::Win32::System::JobObjects::*;
        static JOB: OnceLock<usize> = OnceLock::new();
        unsafe {
            let job = *JOB.get_or_init(|| {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if job.is_null() {
                    return 0;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, std::ptr::from_ref(&info).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32);
                job as usize
            });
            if job != 0 && AssignProcessToJobObject(job as _, child.as_raw_handle() as _) == 0 {
                log::warn!("Could not tie the local model to Noforgetti.");
            }
        }
    }
    #[cfg(not(windows))]
    let _ = child;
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

/// One chat request; starts the server first if needed. A graphics driver can load the model and still fail or say
/// nothing when it should answer: then the processor does it, now and until the app ends. Not while another answer is
/// being written, which a restart would cut off.
pub fn chat(model: &'static Model, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let _busy = Busy::new();
    let mut said = false;
    let first = chat_once(model, system, user, cancel, &mut |text| {
        said |= !text.trim().is_empty();
        on_text(text);
    });
    let failed = match &first {
        Ok(answer) => answer.trim().is_empty(),
        Err(e) => !e.is::<Cancelled>() && !e.is::<TooLong>(),
    };
    if !failed || said || cancel.load(Ordering::Relaxed) || CPU_ONLY.load(Ordering::Relaxed) || !is_installed(model) || BUSY.load(Ordering::SeqCst) > 1 {
        return first;
    }
    log::warn!("The local model gave no answer on the graphics chip; trying the processor only. {}", first.err().map(|e| format!("{e:#}")).unwrap_or_default());
    CPU_ONLY.store(true, Ordering::Relaxed);
    stop();
    let second = chat_once(model, system, user, cancel, on_text);
    if second.as_ref().map_or(true, |answer| answer.trim().is_empty()) {
        CPU_ONLY.store(false, Ordering::Relaxed); // it was not the graphics chip
    }
    second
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
            assert_eq!(BUSY.load(Ordering::SeqCst), 0);
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_free_port_and_disk_space_can_be_asked() {
        assert!(free_port().unwrap() > 0);
        assert!(download::free_space(&std::env::temp_dir()).unwrap() > 0);
        assert!(ram_gb() >= 1);
    }

    /// Needs the downloaded runtime and model (the first version's `%APPDATA%\Noforgetti\models\llm` is the same
    /// folder): `cargo test -p noforgetti-core live_ -- --ignored --nocapture`.
    #[test]
    #[ignore = "starts the real built-in model"]
    fn live_the_built_in_model_starts_streams_and_stops() {
        let model = &MODELS[0];
        if !is_installed(model) {
            eprintln!("built-in model not installed here, skipped");
            return;
        }
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        let mut pieces = 0;
        let answer = chat(model, "Answer with the single word OK.", "Ready?", &cancel, &mut |_| pieces += 1).unwrap();
        eprintln!("answer {answer:?} in {:.1} s, {pieces} pieces", started.elapsed().as_secs_f32());
        assert!(!answer.trim().is_empty() && pieces > 0);
        assert!(running().is_some(), "the server stays up for the next request");
        assert_eq!(test(model, &cancel), None);
        stop();
        assert!(running().is_none());
    }
}
