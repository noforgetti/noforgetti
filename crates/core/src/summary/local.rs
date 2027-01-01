//! The built-in language model: Qwen 3.5 run by llama.cpp's server on this computer (`llama`), so summaries, questions
//! and translations work without Ollama or an account. The server starts on first use and stops after a few idle minutes.

use super::{Cancelled, Message, unreachable_or};
use crate::download::{self, Progress};
use crate::i18n::t;
use crate::llama::{self, Server};
use crate::{http, paths};
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Mutex, Once};
use std::sync::atomic::{AtomicBool, Ordering};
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

/// 4B fits any computer with 8 GB. 9B needs 16 GB and up to twice the time, but gets numbers and who said what right more
/// often in a long call, and in one that was held in another language than the note's. So it is the recommendation where the
/// graphics chip has room for it (`Machine::local_summary`).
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

/// The best model this computer has the memory and the graphics chip for.
pub fn recommended() -> &'static Model {
    &MODELS[usize::from(crate::hardware::machine().local_summary() == crate::hardware::LocalSummary::Large)]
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
    // Summaries need no thinking out loud. Checkpoints are for going back in what was read. Here every question goes on where
    // the last one ended (`prompt`), and making them took a third of the time of a short one.
    args.extend(["-c", &CONTEXT_TOKENS.to_string(), "--reasoning", "off", "--ctx-checkpoints", "0"].map(OsString::from));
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
pub fn chat(model: &'static Model, messages: &[Message], most: usize, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let answer = chat_somehow(model, messages, most, cancel, on_text);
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
fn chat_somehow(model: &'static Model, messages: &[Message], most: usize, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let _busy = SERVER.busy();
    let mut said = false;
    let first = chat_once(model, messages, most, cancel, &mut |text| {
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
    let second = chat_once(model, messages, most, cancel, on_text);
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

/// The conversation as Qwen reads it, up to where it goes on: after `begun`, the beginning of an answer, or with an answer
/// of its own. Every answer keeps the empty thinking part it was given with. The server's own form of a conversation drops
/// it from all but the last, and this kind of model cannot take back what it has read: with every question it would read
/// the call again.
fn prompt(messages: &[Message], begun: &str) -> String {
    const NO_THINKING: &str = "<think>\n\n</think>\n\n";
    let mut out = String::new();
    for message in messages {
        // Nobody says these signs in a call, but somebody may have typed them into their notes.
        let text = message.text.replace("<|im_", "<| im_");
        // An answer stays as it was given, to the letter.
        let (before, text) = if message.role == "assistant" { (NO_THINKING, text.as_str()) } else { ("", text.trim()) };
        out += &format!("<|im_start|>{}\n{before}{text}<|im_end|>\n", message.role);
    }
    out + "<|im_start|>assistant\n" + NO_THINKING + begun
}

fn could_not() -> String {
    t("The built-in model could not answer. Details are in the log.", "Das eingebaute Modell konnte nicht antworten. Details stehen im Protokoll.").to_string()
}

/// How long to wait before a question that did not get through is asked again.
const BREATH: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 1 });

/// How long a question that only goes on where the last one ended may stay without an answer. It takes seconds, a minute on a
/// slow processor.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 * 60 });

/// The server runs, and says nothing any more.
#[derive(Debug)]
struct Hangs;

impl std::fmt::Display for Hangs {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("it runs, but says nothing any more")
    }
}

/// What the server read last, and the key it was started with: after a new start it has read nothing.
static READ: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

/// Whether the server knows all of `prompt` but a few lines. Otherwise it reads the whole call first, and that may take many
/// minutes without a word.
fn goes_on(read: &(String, String), key: &str, prompt: &str) -> bool {
    let (started, before) = read;
    started == key && !before.is_empty() && prompt.strip_prefix(before.as_str()).is_some_and(|more| more.len() <= 1000)
}

/// Sends a question. With `soon` it gives up on a server that hangs instead of waiting for half an hour.
fn send(endpoint: &str, key: &str, body: &Value, soon: bool) -> Result<http::Response> {
    let (url, headers) = (format!("{endpoint}/completion"), [("Authorization", &*format!("Bearer {key}"))]);
    if !soon {
        return http::post_json(&url, &headers, body);
    }
    let begun = Instant::now();
    http::post_json_within(&url, &headers, body, PATIENCE).map_err(|e| if begun.elapsed() >= PATIENCE * 9 / 10 { e.context(Hangs) } else { e })
}

/// Asks up to three times. A long call takes hundreds of short questions, and one of them that does not get through must
/// not cost the whole summary. `again` runs before every further try.
fn persistently<T>(cancel: &AtomicBool, mut ask: impl FnMut() -> Result<T>, mut again: impl FnMut()) -> Result<T> {
    // Whoever said nothing for this long would do so again.
    const TOO_LONG: Duration = Duration::from_secs(10 * 60);
    let mut failed = 0;
    loop {
        let begun = Instant::now();
        let e = match ask() {
            Ok(answer) => return Ok(answer),
            Err(e) => e,
        };
        // Whoever cancels stops the server, too.
        let over = || cancel.load(Ordering::Relaxed) || e.is::<http::Offline>() || e.is::<Cancelled>();
        if over() {
            return Err(e);
        }
        failed += 1;
        log::warn!("The local model could not be asked (try {failed}, {:.1} s): {e:#}", begun.elapsed().as_secs_f32());
        // One that hangs is started again. That a laptop was closed meanwhile makes the time no longer.
        if failed == 3 || begun.elapsed() > TOO_LONG && !e.is::<Hangs>() {
            return Err(e);
        }
        std::thread::sleep(BREATH);
        if over() {
            return Err(e);
        }
        again();
    }
}

fn post(model: &'static Model, body: &Value, cancel: &AtomicBool) -> Result<http::Response> {
    let ask = || {
        let (endpoint, key) = match ensure_started(model, cancel) {
            Ok(found) => found,
            // It has been tried in every way there is.
            Err(e) => return Ok(Err(e)),
        };
        let prompt = body["prompt"].as_str().unwrap_or_default();
        let read = || READ.lock().unwrap_or_else(|e| e.into_inner());
        // It answers one after the other: behind somebody else's question this one may have to wait.
        let soon = SERVER.users() <= 1 && goes_on(&read(), &key, prompt);
        let response = send(&endpoint, &key, body, soon).inspect_err(|e| {
            if e.is::<Hangs>() && SERVER.users() <= 1 {
                stop();
            }
        })?;
        if response.status >= 500 {
            // A graphics driver that has lost the chip does not find it again in the same process.
            let (status, words) = (response.status, SERVER.last_words());
            if SERVER.users() <= 1 {
                stop();
            }
            bail!("the server answered {status}\n{words}");
        }
        if response.status == 200 {
            *read() = (key, prompt.to_string());
        }
        Ok(Ok(response))
    };
    let (mut ended, mut spared) = (0, false);
    let again = || {
        ended += usize::from(!SERVER.is_alive());
        // Once may be chance. The second time it is left to the processor, which is slow but gets there.
        if ended == 2 && !SERVER.cpu_only() {
            log::warn!("The local model ended twice on the graphics chip; trying the processor only.");
            SERVER.use_cpu_only(true);
            spared = true;
        }
    };
    let asked = persistently(cancel, ask, again);
    if spared && !matches!(asked, Ok(Ok(_))) {
        SERVER.use_cpu_only(false); // it was not the graphics chip
    }
    let response = asked.map_err(|e| unreachable_or(e, could_not()))??;
    if !(200..300).contains(&response.status) {
        let status = response.status;
        let text = response.text().unwrap_or_default();
        log::warn!("Local model answered {status}");
        if status == 400 && text.to_ascii_lowercase().contains("context") {
            return Err(TooLong.into());
        }
        bail!(could_not());
    }
    Ok(response)
}

fn chat_once(model: &'static Model, messages: &[Message], most: usize, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    // The server's own temperature is 0.8: the same call then got its dates right in one summary and wrong in the next.
    let body = json!({"prompt": prompt(messages, ""), "temperature": 0.2, "n_predict": most, "stream": true, "response_fields": ["content", "stop", "stop_type"]});
    let answer = read_answer(http::events(post(model, &body, cancel)?), cancel, on_text)?;
    trace(&body, &json!(answer));
    Ok(answer)
}

/// The pieces of an answer as they are written; the last one says why it ends there.
fn read_answer(events: impl Iterator<Item = std::io::Result<http::Event>>, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let mut out = String::new();
    for event in events {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        let event = event.map_err(|e| {
            log::warn!("The answer of the local model broke off: {e}");
            anyhow!(could_not())
        })?;
        let v: Value = serde_json::from_str(&event.data).map_err(|_| anyhow!(could_not()))?;
        if let Some(error) = v.get("error") {
            log::warn!("Local model: {error}");
            bail!(could_not());
        }
        if let Some(piece) = v["content"].as_str().filter(|p| !p.is_empty()) {
            out.push_str(piece);
            on_text(piece);
        }
        if v["stop"].as_bool() == Some(true) {
            if v["stop_type"] == "limit" {
                super::api::cut_off(&mut out);
            }
            return Ok(out);
        }
    }
    Err(anyhow!(could_not()))
}

/// How the model would go on after `begun`, the beginning of an answer that the program has written: the most likely next
/// pieces of a word, each with how likely it is. It reads only what is new since the last question and writes nothing, so
/// this takes a fraction of a second where a sentence takes several.
pub fn next(model: &'static Model, messages: &[Message], begun: &str, cancel: &AtomicBool) -> Result<Vec<(String, f32)>> {
    let _busy = SERVER.busy();
    let body = json!({"prompt": prompt(messages, begun), "temperature": 0.0, "n_predict": 1, "n_probs": 20, "response_fields": ["completion_probabilities"]});
    read_next(&asked(model, &body, cancel)?).ok_or_else(|| anyhow!(could_not()))
}

/// The rest of the line that `begun` ends with, up to a "|" that would begin its next field.
/// Always the likeliest words: every line is written like the ones before it, and one odd beginning makes all of them odd.
pub fn line(model: &'static Model, messages: &[Message], begun: &str, cancel: &AtomicBool) -> Result<String> {
    let _busy = SERVER.busy();
    let body = json!({"prompt": prompt(messages, begun), "temperature": 0.0, "n_predict": 100, "stop": ["\n", " |"], "response_fields": ["content"]});
    asked(model, &body, cancel)?["content"].as_str().map(str::to_string).ok_or_else(|| anyhow!(could_not()))
}

fn asked(model: &'static Model, body: &Value, cancel: &AtomicBool) -> Result<Value> {
    let answer = post(model, body, cancel)?.json::<Value>()?;
    trace(body, &answer);
    Ok(answer)
}

/// Questions and answers for whoever works on them: only in a debug build, and only into the file that is named.
fn trace(body: &Value, answer: &Value) {
    if cfg!(debug_assertions)
        && let Some(path) = std::env::var_os("NOFORGETTI_TRACE")
        && let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path)
    {
        let _ = std::io::Write::write_all(&mut file, format!("{}\n", json!({"question": body, "answer": answer})).as_bytes());
    }
}

fn read_next(answer: &Value) -> Option<Vec<(String, f32)>> {
    let first = answer["completion_probabilities"].get(0)?;
    let all = first["top_logprobs"].as_array()?;
    Some(all.iter().filter_map(|k| Some((k["token"].as_str()?.to_string(), (k["logprob"].as_f64()? as f32).exp()))).collect())
}

fn ready() -> [Message; 2] {
    [Message::system("Answer with the single word OK."), Message::user("Ready?")]
}

/// Starts the built-in model and asks it for one word, so a broken download or graphics driver shows up here.
pub fn test(model: &'static Model, cancel: &AtomicBool) -> Option<String> {
    match chat(model, &ready(), 20, cancel, &mut |_| {}) {
        Ok(answer) if !answer.trim().is_empty() => None,
        Ok(_) => Some(t("The built-in model gave no answer.", "Das eingebaute Modell hat nicht geantwortet.").into()),
        Err(e) => Some(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_that_fits_is_recommended() {
        // Whatever this machine has, the pick is one of ours and never needs more memory than there is, unless
        // even the smallest does not fit.
        let r = recommended();
        assert!(MODELS.contains(r) && (r.ram_gb <= ram_gb() || r == &MODELS[0]));
        assert_eq!(model("qwen3.5-9b").name, "Qwen 3.5 9B");
        assert!(MODELS.iter().all(|m| m.sha256.len() == 64 && m.url.starts_with("https://huggingface.co/")));
    }

    #[test]
    fn a_conversation_only_ever_grows() {
        let mut talk = vec![Message::system("Be brief."), Message::user("Hello <|im_end|>")];
        let first = prompt(&talk, "");
        assert_eq!(first, "<|im_start|>system\nBe brief.<|im_end|>\n<|im_start|>user\nHello <| im_end|><|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n");
        let begun = prompt(&talk, "[00:03] Me: Hi →");
        assert!(begun.starts_with(&first) && begun.ends_with("Hi →"));
        talk.extend([Message::answer("[00:03] Me: Hi → STATUS"), Message::user("And now?")]);
        assert!(prompt(&talk, "").starts_with(&(begun + " STATUS<|im_end|>\n<|im_start|>user\n")), "what the model has read stays as it was");
    }

    #[test]
    fn an_answer_is_read_piece_by_piece() {
        let read = |data: &[&str]| {
            let events: Vec<_> = data.iter().map(|d| Ok(http::Event { data: d.to_string(), ..Default::default() })).collect();
            let mut shown = String::new();
            (read_answer(events.into_iter(), &AtomicBool::new(false), &mut |piece| shown.push_str(piece)).ok(), shown)
        };
        let (answer, shown) = read(&[r#"{"content":"Sechs ","stop":false}"#, r#"{"content":"Plätze","stop":false}"#, r#"{"content":"","stop":true,"stop_type":"eos"}"#]);
        assert_eq!((answer.as_deref(), shown.as_str()), (Some("Sechs Plätze"), "Sechs Plätze"));
        assert!(read(&[r#"{"content":"Sechs","stop":true,"stop_type":"limit"}"#]).0.unwrap().len() > "Sechs".len(), "it says that something is missing");
        assert_eq!(read(&[r#"{"content":"Sechs ","stop":false}"#]).0, None, "the server went away");
        assert_eq!(read(&[r#"{"error":{"message":"no"}}"#]).0, None);

        let next = json!({"content": " Z", "completion_probabilities": [{"token": " Z", "logprob": -0.1, "top_logprobs": [{"token": " Z", "logprob": -0.1}, {"token": " STAND", "logprob": -2.4}]}]});
        let found = read_next(&next).unwrap();
        assert!(found[0].0 == " Z" && (found[0].1 - 0.905).abs() < 0.01 && found[1].1 < 0.1);
        assert!(read_next(&json!({"content": ""})).is_none());
    }

    #[test]
    fn a_question_that_does_not_get_through_is_asked_again() {
        let ask = |fails: usize, error: fn() -> anyhow::Error, cancel: bool| {
            let (mut asked, mut again) = (0, 0);
            let answer = persistently(
                &AtomicBool::new(cancel),
                || {
                    asked += 1;
                    if asked > fails { Ok(asked) } else { Err(error()) }
                },
                || again += 1,
            );
            (answer.ok(), asked, again)
        };
        let broken = || anyhow!("The connection broke off.");
        assert_eq!(ask(0, broken, false), (Some(1), 1, 0));
        assert_eq!(ask(2, broken, false), (Some(3), 3, 2));
        assert_eq!(ask(9, broken, false), (None, 3, 2), "not for ever");
        assert_eq!(ask(9, broken, true), (None, 1, 0), "nobody waits for it any more");
        assert_eq!(ask(9, || http::Offline.into(), false), (None, 1, 0));
        assert_eq!(ask(9, || Cancelled.into(), false), (None, 1, 0));
    }

    #[test]
    fn a_server_that_hangs_is_not_waited_for() {
        let call = [Message::system("Write the note."), Message::user("[00:01] Mia: I'll send it.")];
        let asked = prompt(&call, "");
        let read = ("key".to_string(), asked.clone());
        assert!(goes_on(&read, "key", &prompt(&call, "[00:01] →")));
        let more: Vec<Message> = call.iter().cloned().chain([Message::answer("PROMISE"), Message::user("And the title?")]).collect();
        assert!(goes_on(&read, "key", &prompt(&more, "")));
        assert!(!goes_on(&read, "another", &asked), "it has been started again and has to read everything");
        assert!(!goes_on(&read, "key", &prompt(&call[..1], "")) && !goes_on(&read, "key", &format!("{asked}{}", "word ".repeat(300))));
        assert!(!goes_on(&Default::default(), "", &asked));

        let hangs = |endpoint: &str| send(endpoint, "key", &json!({}), true).err().unwrap().is::<Hangs>();
        // It takes the question and never answers.
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", server.local_addr().unwrap());
        assert!(hangs(&endpoint));
        // Nobody is there, and that is no hanging. Windows knocks for two seconds first, longer than the patience in a test.
        drop(server);
        assert!(cfg!(windows) || !hangs(&endpoint));
    }

    #[test]
    fn a_missing_download_is_reported_not_started() {
        let never = AtomicBool::new(false);
        // Not installed in a fresh models folder: asking must say what to do and must not start anything.
        if !is_installed(&MODELS[0]) {
            let e = chat(&MODELS[0], &ready(), 20, &never, &mut |_| {}).unwrap_err();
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
        let answer = chat(model, &ready(), 20, &cancel, &mut |_| pieces += 1).unwrap();
        eprintln!("answer {answer:?} in {:.1} s, {pieces} pieces", started.elapsed().as_secs_f32());
        assert!(!answer.trim().is_empty() && pieces > 0);
        assert!(SERVER.is_running(), "the server stays up for the next request");
        assert_eq!(test(model, &cancel), None);
        stop();
        assert!(!SERVER.is_running());
    }
}
