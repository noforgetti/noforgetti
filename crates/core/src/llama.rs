//! llama.cpp's server on this computer. It runs what sherpa-onnx cannot: the built-in language model (`summary::local`)
//! and Cohere's speech model (`cohere`), each in a server of its own. The download is pinned and checked against SHA-256.
//! A server listens on 127.0.0.1 only and ends together with the app.
//!
//! Windows gets the Vulkan build, which uses any graphics chip but Qualcomm's and falls back to the processor; a Mac the Metal
//! build.

use crate::i18n::t;
use crate::models::ModelFile;
use crate::summary::Cancelled;
use crate::{download, http, paths};
use anyhow::{Result, anyhow, bail};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const BUILD: &str = "b13335";

/// Loading 3 GB takes a few seconds from an SSD, longer from a busy disk.
const START_WITHIN: Duration = Duration::from_secs(5 * 60);

static X64: ModelFile = ModelFile {
    path: "llm/llama-b13335-x64.zip",
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-win-vulkan-x64.zip",
    sha256: "fa8d292503cb37e6962828649550eeef45418c5ebb31a8503a1fef11199174cf",
    size: 30_545_104,
};
static ARM64: ModelFile = ModelFile {
    path: "llm/llama-b13335-arm64.zip",
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-win-vulkan-arm64.zip",
    sha256: "781bd1f6e7d79cbfc8d0f6359e8e781b9da235dce3172700c8630de85b802ff7",
    size: 18_840_618,
};

static MAC: ModelFile = ModelFile {
    path: "llm/llama-b13335-arm64.tar.gz",
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-macos-arm64.tar.gz",
    sha256: "b2b4a5f84587254a49bdfe3a42ccd4678a15c87484d864e44a6f43f44defe2e6",
    size: 17_596_964,
};

/// The releases for all systems, for the guide that links them.
#[cfg(test)]
pub(crate) fn runtimes() -> std::array::IntoIter<&'static ModelFile, 3> {
    [&X64, &ARM64, &MAC].into_iter()
}

/// The pinned llama.cpp release for this system; None where it does not run yet.
pub(crate) fn runtime() -> Option<&'static ModelFile> {
    if cfg!(windows) {
        Some(if crate::arch::arm64() { &ARM64 } else { &X64 })
    } else {
        cfg!(all(target_os = "macos", target_arch = "aarch64")).then_some(&MAC)
    }
}

/// What another computer with this system may need: for Windows one release per kind of processor, since nobody asks which
/// one is in the computer a stick is carried to.
pub(crate) fn to_carry() -> Vec<&'static ModelFile> {
    if cfg!(windows) { vec![&X64, &ARM64] } else { runtime().into_iter().collect() }
}

pub fn supported() -> bool {
    runtime().is_some()
}

/// What has to be downloaded before a server can start. It is unpacked at its first start.
pub fn missing() -> Option<&'static ModelFile> {
    runtime().filter(|zip| !server_exe().exists() && !zip.present())
}

/// Whether a server can start, apart from its model.
pub fn installed() -> bool {
    supported() && missing().is_none()
}

fn dir() -> PathBuf {
    paths::models_dir().join("llm")
}

/// Microsoft's C++ runtime, which llama.cpp's releases need and a freshly installed Windows does not have. Beside the server
/// it also wins over an old one in Windows, with which newer programs crash. Empty if the build found none (build.rs).
#[cfg(windows)]
static RUNTIME: [(&str, &[u8]); 3] = [
    ("msvcp140.dll", include_bytes!(concat!(env!("OUT_DIR"), "/msvcp140.dll"))),
    ("vcruntime140.dll", include_bytes!(concat!(env!("OUT_DIR"), "/vcruntime140.dll"))),
    ("vcruntime140_1.dll", include_bytes!(concat!(env!("OUT_DIR"), "/vcruntime140_1.dll"))),
];
#[cfg(not(windows))]
static RUNTIME: [(&str, &[u8]); 0] = [];

/// Lays the runtime beside the server, also where one written half stayed behind.
fn add_runtime(server: &Path) {
    for (name, bytes) in RUNTIME.iter().filter(|(_, bytes)| !bytes.is_empty()) {
        let file = server.join(name);
        if std::fs::metadata(&file).map_or(0, |m| m.len()) != bytes.len() as u64
            && let Err(e) = std::fs::write(&file, bytes)
        {
            log::warn!("{name} could not be put beside the model's server: {e}");
        }
    }
}

const SERVER: &str = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };

fn runtime_name() -> String {
    format!("llama-{BUILD}-{}", if crate::arch::arm64() { "arm64" } else { "x64" })
}

/// Installed for everyone, it lies beside the program: companies often let programs start only from there. Beside a
/// program in the downloads folder anything may lie, so it has to come from an administrator.
fn runtime_dir() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(runtime_name())));
    beside.filter(|d| d.join(SERVER).is_file() && crate::policy::placed_by_admin(&d.join(SERVER))).unwrap_or_else(|| dir().join(runtime_name()))
}

fn server_exe() -> PathBuf {
    runtime_dir().join(SERVER)
}

/// Unpacks the download, once.
fn unpack() -> Result<()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _held = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    if server_exe().exists() {
        add_runtime(&runtime_dir());
        return Ok(());
    }
    unpack_into(&dir())?;
    if let Some(zip) = runtime() {
        let _ = std::fs::remove_file(paths::models_dir().join(zip.path));
    }
    Ok(())
}

/// Unpacks the download into its folder below `folder`. What an update of Noforgetti left behind there goes.
pub fn unpack_into(folder: &Path) -> Result<()> {
    let target = folder.join(runtime_name());
    let Some(zip) = runtime() else { bail!(t("The built-in model is not available on this system yet.", "Das eingebaute Modell gibt es auf diesem System noch nicht.")) };
    if !target.join(SERVER).exists() {
        place(&zip.local(), &dir().join(runtime_name()), &target)?;
    }
    add_runtime(&target);
    for old in std::fs::read_dir(folder)?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("llama-") && e.path() != target) {
        let _ = std::fs::remove_dir_all(old.path());
    }
    Ok(())
}

/// Unpacks the download. A models folder somebody copied from a computer that already used it has the unpacked files
/// instead, and those are just as good.
fn place(zip: &Path, unpacked: &Path, target: &Path) -> Result<()> {
    if zip.is_file() || !unpacked.join(SERVER).is_file() {
        return download::extract(zip, target);
    }
    std::fs::create_dir_all(target)?;
    let mut files = std::fs::read_dir(unpacked)?.collect::<std::io::Result<Vec<_>>>()?;
    // The server last: half a copy must not look like a whole one.
    files.sort_by_key(|file| file.file_name() == SERVER);
    for file in files {
        std::fs::copy(file.path(), target.join(file.file_name()))?;
    }
    Ok(())
}

/// Deletes llama.cpp once no model is left that needs it.
pub fn remove_if_unused() {
    let language = crate::summary::local::MODELS.iter().any(|m| dir().join(m.file).exists() || crate::summary::local::for_everyone(m));
    let speech = crate::models::SPEECH.iter().any(|m| m.engine == crate::models::Engine::Cohere && m.installed());
    if !language && !speech {
        let _ = std::fs::remove_dir_all(dir());
    }
}

struct Running {
    child: Child,
    endpoint: String,
    key: String,
    model: &'static str,
    last_used: Instant,
    output: Arc<Mutex<VecDeque<String>>>,
}

/// One server at a time with one model.
pub struct Server {
    running: Mutex<Option<Running>>,
    /// One start at a time; requests that find a running server do not wait for it.
    starting: Mutex<()>,
    busy: AtomicUsize,
    /// A broken graphics driver can crash the server while it loads; the processor always works, and is remembered.
    cpu_only: AtomicBool,
}

/// Counts whoever needs the server, so that nobody stops it meanwhile, and restarts the countdown at the end.
pub struct Busy(&'static Server);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.busy.fetch_sub(1, Ordering::SeqCst);
        if let Some(r) = self.0.running().as_mut() {
            r.last_used = Instant::now();
        }
    }
}

impl Server {
    pub const fn new() -> Self {
        Self { running: Mutex::new(None), starting: Mutex::new(()), busy: AtomicUsize::new(0), cpu_only: AtomicBool::new(false) }
    }

    fn running(&self) -> MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(test)]
    pub fn is_running(&self) -> bool {
        self.running().is_some()
    }

    pub fn busy(&'static self) -> Busy {
        self.busy.fetch_add(1, Ordering::SeqCst);
        Busy(self)
    }

    /// How many need it right now.
    pub fn users(&self) -> usize {
        self.busy.load(Ordering::SeqCst)
    }

    pub fn cpu_only(&self) -> bool {
        self.cpu_only.load(Ordering::Relaxed)
    }

    /// Whether its next start leaves the graphics chip alone.
    pub fn use_cpu_only(&self, on: bool) {
        self.cpu_only.store(on, Ordering::Relaxed);
    }

    /// Whether it runs and has not ended by itself.
    pub fn is_alive(&self) -> bool {
        self.running().as_mut().is_some_and(|r| r.child.try_wait().is_ok_and(|status| status.is_none()))
    }

    /// The last lines it wrote about itself; what it was asked is not in them.
    pub fn last_words(&self) -> String {
        self.running().as_ref().map(|r| last_lines(&r.output)).unwrap_or_default()
    }

    /// Stops the server. A crash of the app is covered by `keep_with_us`.
    pub fn stop(&self) {
        if let Some(mut r) = self.running().take() {
            // On the Mac the child is the shell that watches over the server: closing its input ends both.
            #[cfg(not(windows))]
            drop(r.child.stdin.take());
            #[cfg(windows)]
            let _ = r.child.kill();
            let _ = r.child.wait();
        }
    }

    /// Stops it if nobody needs it, and waits for a start that is under way.
    pub fn stop_unless_used(&self) {
        let _start = self.starting.lock().unwrap_or_else(|e| e.into_inner());
        if self.users() == 0 {
            self.stop();
        }
    }

    /// Whether nobody has asked it anything for this long.
    pub fn idle(&self, time: Duration) -> bool {
        self.users() == 0 && self.running().as_ref().is_some_and(|r| r.last_used.elapsed() > time)
    }

    /// Endpoint and API key of the running server for `model`, starting one with `args` if needed.
    pub fn ensure_started(&self, model: &'static str, args: &[OsString], cancel: &AtomicBool) -> Result<(String, String)> {
        let _start = self.starting.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(r) = self.running().as_mut()
            && r.model == model
        {
            match r.child.try_wait().ok().flatten() {
                None => {
                    r.last_used = Instant::now();
                    return Ok((r.endpoint.clone(), r.key.clone()));
                }
                Some(status) => log::warn!("{model} ended by itself ({status}):\n{}", last_lines(&r.output)),
            }
        }
        self.stop(); // another model was chosen meanwhile, or the server died
        unpack()?;
        let cpu_first = self.cpu_only() || leaves_graphics_alone();
        if let Some(found) = self.launch(model, args, cpu_first, cancel)? {
            return Ok(found);
        }
        if !cpu_first {
            log::warn!("{model} failed on the graphics chip; trying the processor only.");
            self.use_cpu_only(true);
            if let Some(found) = self.launch(model, args, true, cancel)? {
                return Ok(found);
            }
            self.use_cpu_only(false); // it was not the graphics chip
        }
        bail!(t("The built-in model could not start. Details are in the log.", "Das eingebaute Modell ließ sich nicht starten. Details stehen im Protokoll."))
    }

    /// Starts the server and waits until it answers; None when it stopped while loading.
    fn launch(&self, model: &'static str, args: &[OsString], cpu_only: bool, cancel: &AtomicBool) -> Result<Option<(String, String)>> {
        let port = free_port()?;
        // The server allows any web page to call it (CORS), so it only answers with this per-start key.
        let key = crate::summary::secrets::hex(&crate::summary::secrets::random_bytes(16));
        let threads = (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).max(1);
        #[cfg(windows)]
        let mut command = Command::new(server_exe());
        #[cfg(not(windows))]
        let mut command = watched(&server_exe());
        command
            .current_dir(runtime_dir())
            .args(args)
            .args(["--host", "127.0.0.1", "--port", &port.to_string(), "-np", "1", "-t", &threads.to_string()])
            // Nothing may go online.
            .args(["--no-webui", "--offline"])
            // Not as an argument: other users of this computer can read those.
            .env("LLAMA_API_KEY", &key)
            // Its cache of earlier requests grew by 2 GB over one long call.
            .args(["--cache-ram", "0"])
            .stdin(if cfg!(windows) { Stdio::null() } else { Stdio::piped() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if cfg!(windows) && crate::summary::local::ram_gb() >= 16 {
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
            log::warn!("Could not start {model}: {e}");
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
        *self.running() = Some(Running { child, endpoint: endpoint.clone(), key: key.clone(), model, last_used: Instant::now(), output: output.clone() });

        let started = Instant::now();
        while started.elapsed() < START_WITHIN {
            if cancel.load(Ordering::Relaxed) {
                self.stop();
                return Err(Cancelled.into());
            }
            {
                let mut guard = self.running();
                let Some(r) = guard.as_mut().filter(|r| r.endpoint == endpoint) else {
                    bail!(t("The built-in model was stopped while it started.", "Das eingebaute Modell wurde beim Starten angehalten."));
                };
                if r.child.try_wait().ok().flatten().is_some() {
                    log::warn!("{model} stopped while loading ({}):\n{}", if cpu_only { "processor" } else { "graphics chip" }, last_lines(&output));
                    *guard = None;
                    return Ok(None);
                }
            }
            // 503 while it loads, 200 when it is ready.
            if http::get(&format!("{endpoint}/health"), &[]).is_ok_and(|r| r.status == 200) {
                let note: Vec<String> = output.lock().map(|o| o.iter().filter(|l| ["Vulkan", "MTL0", "offloaded"].iter().any(|w| l.contains(w))).take(3).cloned().collect()).unwrap_or_default();
                log::info!("{model} loaded in {:.1} s ({threads} threads). {}", started.elapsed().as_secs_f32(), note.join(" | "));
                return Ok(Some((endpoint, key)));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        self.stop();
        bail!(t("The built-in model took too long to start.", "Das eingebaute Modell hat zu lange zum Starten gebraucht."))
    }
}

/// Windows on ARM has Qualcomm's graphics chip, and on it this release of llama.cpp may write nonsense without any error
/// (ggml-org/llama.cpp#28290, mended after it in #30821). The processor there is a strong one.
fn leaves_graphics_alone() -> bool {
    cfg!(windows) && crate::arch::arm64()
}

fn last_lines(output: &Mutex<VecDeque<String>>) -> String {
    output.lock().map(|o| o.iter().rev().take(15).rev().cloned().collect::<Vec<_>>().join("\n")).unwrap_or_default()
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

/// A shell that runs the server behind everything else, and ends it when its own input closes. That happens when this app
/// ends in whatever way: a Mac has nothing that ends a program together with the one that started it.
#[cfg(not(windows))]
fn watched(server: &Path) -> Command {
    const WATCH: &str = r#"exec 3<&0
nice -n 5 "$0" "$@" 3<&- </dev/null & server=$!
{ read -r _ <&3; kill $server; sleep 3; kill -9 $server; } >/dev/null 2>&1 & watch=$!
wait $server; code=$?
kill $watch 2>/dev/null
exit $code"#;
    let mut command = Command::new("/bin/sh");
    command.args(["-c", WATCH]).arg(server);
    command
}

/// Puts the server into a job that Windows closes with Noforgetti, so a crash never leaves 3 GB of model in memory.
/// Elsewhere `watched` does it.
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

#[cfg(all(test, not(windows)))]
mod watch_tests {
    use super::*;

    /// The number of the process the shell runs, once it does.
    fn started(marker: &str) -> Option<i32> {
        (0..100).find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            let out = Command::new("pgrep").args(["-f", &format!("^/bin/sleep {marker}")]).output().ok()?;
            String::from_utf8_lossy(&out.stdout).lines().next()?.parse().ok()
        })
    }

    fn gone(marker: &str) -> bool {
        (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            Command::new("pgrep").args(["-f", &format!("^/bin/sleep {marker}")]).output().is_ok_and(|o| o.stdout.is_empty())
        })
    }

    #[test]
    fn the_server_ends_with_whoever_started_it() {
        // Stopped on purpose: the input closes, and the shell is waited for.
        let mut child = watched(Path::new("/bin/sleep")).arg("97531.5").stdin(Stdio::piped()).spawn().unwrap();
        assert!(started("97531.5").is_some());
        drop(child.stdin.take());
        child.wait().unwrap();
        assert!(gone("97531.5"));

        // Its owner is killed: nobody closes anything, the system does.
        let owner = r#"( sleep 97532 & exec sleep 97532 ) | "$@""#;
        let watched = watched(Path::new("/bin/sleep"));
        let mut owner = Command::new("/bin/sh").args(["-c", owner, "owner"]).arg(watched.get_program()).args(watched.get_args()).arg("97533.5").spawn().unwrap();
        assert!(started("97533.5").is_some());
        Command::new("pkill").args(["-9", "-f", "^sleep 97532"]).status().unwrap();
        assert!(gone("97533.5"));
        let _ = owner.wait();

        // It ends by itself: so does the shell, with the same code.
        let mut child = self::watched(Path::new("/usr/bin/false")).stdin(Stdio::piped()).spawn().unwrap();
        let _open = child.stdin.take(); // `wait` would close it
        assert_eq!(child.wait().unwrap().code(), Some(1));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_server_gets_a_whole_runtime() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("msvcp140.dll"), b"MZ half").unwrap();
        add_runtime(dir.path());
        for name in ["msvcp140.dll", "vcruntime140.dll"] {
            let file = std::fs::read(dir.path().join(name)).unwrap();
            assert!(file.starts_with(b"MZ") && file.len() > 50_000, "{name}: {}", file.len());
        }
    }

    /// The IT copies the models of a computer that already used them: there the download was unpacked and is gone.
    #[test]
    fn a_copied_models_folder_brings_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let (zip, unpacked, target) = (dir.path().join("llama.zip"), dir.path().join("models"), dir.path().join("program"));
        assert!(place(&zip, &unpacked, &target).is_err());
        std::fs::create_dir(&unpacked).unwrap();
        for name in [SERVER, "ggml.dll"] {
            std::fs::write(unpacked.join(name), name).unwrap();
        }
        place(&zip, &unpacked, &target).unwrap();
        assert_eq!(std::fs::read(target.join(SERVER)).unwrap(), SERVER.as_bytes());
        assert!(target.join("ggml.dll").is_file() && unpacked.join(SERVER).is_file());
    }
}
