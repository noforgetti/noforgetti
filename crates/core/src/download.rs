//! Model downloads that survive company networks and flaky Wi-Fi: a download continues where it stopped, retries
//! by itself, is checked against its SHA-256, and archives unpack so that a failed or interrupted step never
//! leaves half a model behind.

use crate::http;
use crate::i18n::{self, t};
use anyhow::{Result, anyhow, bail};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// One lock per destination file, see [`download`].
static BUSY: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, std::sync::Arc<std::sync::Mutex<()>>>>> =
    std::sync::LazyLock::new(Default::default);

/// Tries per download; each one continues where the last stopped, so they are cheap.
const TRIES: u32 = 4;

/// A try that brought this much more was no failure: the count begins again.
const PIECE: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub done: u64,
    /// None until the server says how big the file is.
    pub total: Option<u64>,
    /// Bytes per second, smoothed so the readout does not jump.
    pub speed: f64,
}

impl Progress {
    pub fn percent(&self) -> Option<u8> {
        self.total.filter(|&t| t > 0).map(|t| (self.done.min(t) * 100 / t) as u8)
    }

    /// "42 % · noch 3 Min.", or "670 MB · 850 KB/s" while the size is unknown.
    pub fn text(&self) -> String {
        let amount = match self.percent() {
            Some(p) => format!("{p} %"),
            None => i18n::size(self.done),
        };
        if self.speed <= 0.0 {
            return amount;
        }
        if let Some(total) = self.total.filter(|&t| t > 0) {
            let minutes = (total.saturating_sub(self.done) as f64 / self.speed / 60.0).ceil() as u64;
            let left = match minutes {
                0 | 1 => t("almost done", "gleich fertig").to_string(),
                2..=90 => t("{} min left", "noch {} Min.").replace("{}", &minutes.to_string()),
                _ => t("{} h left", "noch {} Std.").replace("{}", &minutes.div_ceil(60).to_string()),
            };
            return format!("{amount} · {left}");
        }
        let speed = if self.speed >= 1_000_000.0 {
            let mb = format!("{:.1}", self.speed / 1_000_000.0);
            format!("{} MB/s", if i18n::german() { mb.replace('.', ",") } else { mb })
        } else {
            format!("{} KB/s", (self.speed / 1000.0).round())
        };
        format!("{amount} · {speed}")
    }
}

/// Company networks (Zscaler and the like) often block large downloads from unknown programs. The app only looks
/// for the files, so a models folder copied from another computer works as is.
pub fn blocked_hint() -> String {
    #[cfg(windows)]
    let dir = r"%APPDATA%\Noforgetti\models";
    #[cfg(target_os = "macos")]
    let dir = "~/Library/Application Support/Noforgetti/models";
    #[cfg(all(unix, not(target_os = "macos")))]
    let dir = "~/.local/share/noforgetti/models";
    t(
        "If a company network blocks the download, copy the folder {dir} from a computer where it worked; the guide explains how.",
        "Blockiert ein Firmennetz den Download, kopier den Ordner {dir} von einem Rechner, auf dem er geklappt hat; die Anleitung erklärt, wie.",
    )
    .replace("{dir}", dir)
}

/// Where an unfinished download of `dest` waits for the next try. A cancelled or failed download keeps it so the
/// next call continues; delete it when that download is no longer wanted (another model picked).
pub fn part_path(dest: &Path) -> PathBuf {
    with_suffix(dest, ".part")
}

/// Downloads `url` to `dest`. Writes `dest.part`, continues it with a Range request when one is there, retries
/// broken connections, checks size and SHA-256 (hex), and only then gives the file its name. `progress` is called
/// about ten times a second; `cancel` is checked between reads. A `.tar.bz2` that holds the wanted file (its name is
/// `dest`'s) is unpacked; size and SHA-256 are those of the file inside.
pub fn download(
    url: &str,
    dest: &Path,
    expected_sha256: Option<&str>,
    expected_size: Option<u64>,
    mut progress: impl FnMut(Progress),
    cancel: &AtomicBool,
) -> Result<()> {
    if !url.ends_with(".tar.bz2") || dest.extension().is_some_and(|e| e == "bz2") {
        return whole(url, dest, expected_sha256, expected_size, &mut progress, cancel);
    }
    let gate = gate(dest);
    let _held = gate.lock().unwrap_or_else(|e| e.into_inner());
    if fs::metadata(dest).is_ok_and(|m| expected_size.is_none_or(|size| m.len() == size)) {
        return Ok(());
    }
    if let (Some(size), Some(dir)) = (expected_size, dest.parent()) {
        check_room(dir, 2 * size)?; // the archive and what comes out of it
    }
    let archive = with_suffix(dest, ".tar.bz2");
    // Shown as if the file itself were loading, so several downloads in a row add up.
    let mut scaled = |p: Progress| {
        let part = |bytes: u64| match (expected_size, p.total) {
            (Some(size), Some(total)) if total > 0 => (bytes as f64 * size as f64 / total as f64) as u64,
            _ => bytes,
        };
        progress(Progress { done: part(p.done), total: expected_size.or(p.total), speed: part(p.speed as u64) as f64 });
    };
    whole(url, &archive, None, None, &mut scaled, cancel)?;
    let taken = take_out(&archive, dest, expected_sha256);
    let _ = fs::remove_file(&archive); // a wrong one must not be used again
    taken
}

/// Two downloads of the same file (the first start and the first recording, say) must not write one `.part` together:
/// the second waits here, then finds the file there and is done.
pub(crate) fn gate(dest: &Path) -> std::sync::Arc<std::sync::Mutex<()>> {
    BUSY.lock().unwrap_or_else(|e| e.into_inner()).entry(dest.to_path_buf()).or_default().clone()
}

/// Puts the file named like `dest` from a `.tar.bz2` there, once its SHA-256 fits.
pub(crate) fn take_out(archive: &Path, dest: &Path, expected_sha256: Option<&str>) -> Result<()> {
    let part = part_path(dest);
    let mut tar = tar::Archive::new(bzip2::read::MultiBzDecoder::new(io::BufReader::new(File::open(archive)?)));
    let taken = (|| {
        for entry in tar.entries()? {
            let mut entry = entry?;
            if entry.header().entry_type().is_file() && entry.path()?.file_name() == dest.file_name() {
                io::copy(&mut entry, &mut File::create(&part)?)?;
                return Ok(expected_sha256.is_none_or(|expected| sha256(&part).is_ok_and(|hash| hash.eq_ignore_ascii_case(expected))));
            }
        }
        anyhow::Ok(false)
    })();
    if !matches!(taken, Ok(true)) {
        let _ = fs::remove_file(&part);
    }
    match taken {
        Ok(true) => Ok(rename(&part, dest)?),
        Ok(false) => Err(anyhow!("{} {}", not_expected(), blocked_hint())),
        Err(e) => Err(anyhow!("{} {e:#}", t("Could not unpack the download:", "Der Download ließ sich nicht entpacken:"))),
    }
}

fn whole(url: &str, dest: &Path, expected_sha256: Option<&str>, expected_size: Option<u64>, mut progress: &mut dyn FnMut(Progress), cancel: &AtomicBool) -> Result<()> {
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir)?;
    }
    let gate = gate(dest);
    let _held = gate.lock().unwrap_or_else(|e| e.into_inner());
    if fs::metadata(dest).is_ok_and(|m| expected_size.is_none_or(|size| m.len() == size)) {
        return Ok(());
    }
    let part = part_path(dest);
    if let (Some(size), Some(dir)) = (expected_size, dest.parent()) {
        // What an earlier try left counts as done.
        check_room(dir, size.saturating_sub(fs::metadata(&part).map_or(0, |m| m.len())))?;
    }
    log::info!("Downloading {}", http::loggable(url));
    let mut tries = 0;
    let there = || fs::metadata(&part).map_or(0, |m| m.len());
    let fetched = loop {
        tries += 1;
        let before = there();
        match fetch(url, &part, expected_size, &mut progress, cancel) {
            Ok(()) => break Ok(()),
            Err(_) if cancel.load(Ordering::Relaxed) => return Err(cancelled()),
            Err(e) if e.is::<http::Offline>() => return Err(e),
            // A weak connection that gets a piece further each time gets there.
            Err(e) if e.is::<Final>() || tries == TRIES && there() < before + PIECE => break Err(e),
            Err(e) => {
                if there() >= before + PIECE {
                    tries = 1;
                }
                log::warn!("Download try {tries} of {} failed, trying again: {e:#}", http::loggable(url));
                // 1 s, 3 s, 9 s: long enough for a Wi-Fi hand-over, short enough that nobody gives up waiting.
                if !pause(Duration::from_secs(3u64.pow(tries - 1)), cancel) {
                    return Err(cancelled());
                }
            }
        }
    };
    let checked = fetched.and_then(|()| match expected_sha256 {
        Some(expected) if !sha256(&part)?.eq_ignore_ascii_case(expected) => {
            let _ = fs::remove_file(&part); // a wrong file must not be continued next time
            Err(anyhow!(not_expected()))
        }
        _ => Ok(()),
    });
    if let Err(e) = checked {
        log::warn!("Download of {} failed: {e:#}", http::loggable(url));
        // A block page or a cut connection behind a company proxy looks like any of these failures.
        return Err(anyhow!("{e:#} {}", blocked_hint()));
    }
    Ok(rename(&part, dest)?)
}

/// Room beside a download for moving it into place and for the system to breathe.
pub const SPARE: u64 = 1_000_000_000;

/// Says before a large download that the disk is too full for it; a small file just tries.
pub fn check_room(dir: &Path, bytes: u64) -> Result<()> {
    if bytes < 50_000_000 {
        return Ok(());
    }
    let needed = bytes + SPARE;
    if let Some(free) = free_space(dir).filter(|&f| f < needed) {
        bail!(t(
            "Not enough free disk space: the download needs {}, {} are free.",
            "Nicht genug freier Speicherplatz: Der Download braucht {}, frei sind {}."
        )
        .replacen("{}", &i18n::size(needed), 1)
        .replacen("{}", &i18n::size(free), 1));
    }
    Ok(())
}

/// Free bytes on the drive that holds `path` (which need not exist yet); None where it cannot be asked.
pub fn free_space(path: &Path) -> Option<u64> {
    let path = path.ancestors().find(|p| p.is_dir())?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut free = 0u64;
        (unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free)
    }
    #[cfg(target_os = "macos")]
    return crate::mac::free_space(path);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        None
    }
}

/// Whether the connection costs by the gigabyte: a phone's hotspot, a mobile plan, or one the user marked as such.
pub fn metered() -> bool {
    #[cfg(windows)]
    {
        use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};
        let cost = NetworkInformation::GetInternetConnectionProfile().and_then(|p| p.GetConnectionCost()).and_then(|c| c.NetworkCostType());
        matches!(cost, Ok(NetworkCostType::Fixed | NetworkCostType::Variable))
    }
    #[cfg(target_os = "macos")]
    return crate::mac::metered();
    #[cfg(not(any(windows, target_os = "macos")))]
    false
}

/// A failure that another try cannot fix (HTTP 404, a different file).
#[derive(Debug)]
struct Final(String);

impl std::fmt::Display for Final {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Final {}

fn cancelled() -> anyhow::Error {
    anyhow!(t("Download cancelled.", "Download abgebrochen."))
}

pub(crate) fn not_expected() -> &'static str {
    t("The download went wrong, nothing was installed. Please try again.", "Beim Laden ging etwas schief, nichts wurde installiert. Versuch es bitte noch einmal.")
}

/// One try: continues `part` where it ends if the server can, else starts it over.
fn fetch(url: &str, part: &Path, expected_size: Option<u64>, progress: &mut impl FnMut(Progress), cancel: &AtomicBool) -> Result<()> {
    let mut have = fs::metadata(part).map_or(0, |m| m.len());
    if expected_size.is_some_and(|size| have > size) {
        have = 0; // longer than the file can be: not ours
    }
    if have > 0 && expected_size == Some(have) {
        return Ok(()); // complete from an earlier try; the hash decides
    }
    let range = format!("bytes={have}-");
    let headers: &[(&str, &str)] = if have > 0 { &[("Range", &range)] } else { &[] };
    let mut response = http::get(url, headers)?;
    let content_range = response.header("Content-Range").map(str::to_string);
    let (start, total) = match response.status {
        206 => match content_range.as_deref().and_then(parse_content_range) {
            Some((start, total)) if start == have => (start, total),
            _ => {
                let _ = fs::remove_file(part);
                bail!("unexpected Content-Range {content_range:?}");
            }
        },
        200 => (0, response.content_length()),
        // Asked for bytes past the end: the part is already whole, or the file on the server changed.
        416 if have > 0 => {
            if content_range.as_deref().and_then(|r| r.strip_prefix("bytes */")?.parse().ok()) == Some(have) {
                return Ok(());
            }
            fs::remove_file(part)?;
            bail!("HTTP 416");
        }
        status => {
            let text = t("The server answered with HTTP {}.", "Der Server antwortete mit HTTP {}.").replace("{}", &status.to_string());
            // 408, 429 and 5xx pass; the rest (404, 403 from a filter) stays the same on the next try.
            if (400..500).contains(&status) && status != 408 && status != 429 {
                return Err(Final(text).into());
            }
            bail!(text);
        }
    };
    if let (Some(expected), Some(total)) = (expected_size, total)
        && expected != total
    {
        return Err(Final(not_expected().into()).into());
    }
    let total = total.or(expected_size);

    let mut file = if start == 0 { File::create(part)? } else { OpenOptions::new().append(true).open(part)? };
    let mut done = start;
    let mut buf = vec![0u8; 1 << 16];
    let mut meter = Meter::new(Instant::now());
    let mut reported: Option<Instant> = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        // Switched on meanwhile: what is there already stays for later.
        if http::stops(url) {
            return Err(http::Offline.into());
        }
        let n = response.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        done += n as u64;
        let now = Instant::now();
        let speed = meter.add(n as u64, now);
        if reported.is_none_or(|at| now - at >= Duration::from_millis(100)) {
            progress(Progress { done, total, speed });
            reported = Some(now);
        }
    }
    if let Some(total) = total
        && done != total
    {
        // The connection ended early without an error; the next try continues from here.
        bail!(io::Error::new(io::ErrorKind::UnexpectedEof, format!("ended after {done} of {total} bytes")));
    }
    progress(Progress { done, total: Some(done), speed: meter.rate });
    Ok(())
}

/// "bytes 100-999/1000" -> (100, Some(1000)); the total may be "*".
fn parse_content_range(value: &str) -> Option<(u64, Option<u64>)> {
    let (range, total) = value.strip_prefix("bytes ")?.split_once('/')?;
    let start = range.split_once('-')?.0.parse().ok()?;
    Some((start, total.parse().ok()))
}

/// Sleeps in small steps so a cancel lands quickly. False if cancelled.
fn pause(time: Duration, cancel: &AtomicBool) -> bool {
    let end = Instant::now() + time;
    while Instant::now() < end {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    !cancel.load(Ordering::Relaxed)
}

/// Download speed: a new sample at most every 0.2 s, blended 70/30 with the one before (as in 1.x), so the
/// readout follows real changes without flickering.
struct Meter {
    rate: f64,
    bytes: u64,
    since: Instant,
}

impl Meter {
    fn new(now: Instant) -> Self {
        Self { rate: 0.0, bytes: 0, since: now }
    }

    fn add(&mut self, bytes: u64, now: Instant) -> f64 {
        self.bytes += bytes;
        let seconds = now.duration_since(self.since).as_secs_f64();
        if seconds >= 0.2 {
            let sample = self.bytes as f64 / seconds;
            self.rate = if self.rate == 0.0 { sample } else { self.rate * 0.7 + sample * 0.3 };
            self.bytes = 0;
            self.since = now;
        }
        self.rate
    }
}

/// Copies a file that is known by its size and SHA-256, from a USB stick for example. Like a download it gets its name only
/// once every byte is proven right, so nothing depends on who carried it here.
pub fn copy(from: &Path, dest: &Path, expected_sha256: &str, size: u64, mut progress: impl FnMut(Progress), cancel: &AtomicBool) -> Result<()> {
    let gate = gate(dest);
    let _held = gate.lock().unwrap_or_else(|e| e.into_inner());
    if fs::metadata(dest).is_ok_and(|m| m.len() == size) {
        return Ok(());
    }
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir)?;
        check_room(dir, size)?;
    }
    let part = with_suffix(dest, ".copy");
    let copied = (|| {
        let (mut old, mut new, mut hasher) = (File::open(from)?, File::create(&part)?, Sha256::new());
        let (mut buf, mut done, mut meter, mut reported) = (vec![0u8; 1 << 20], 0, Meter::new(Instant::now()), None::<Instant>);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(cancelled());
            }
            let n = old.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            new.write_all(&buf[..n])?;
            done += n as u64;
            let now = Instant::now();
            let speed = meter.add(n as u64, now);
            if reported.is_none_or(|at| now - at >= Duration::from_millis(100)) {
                reported = Some(now);
                progress(Progress { done, total: Some(size), speed });
            }
        }
        // On a stick that is pulled out right away, what the system still holds back would be missing.
        new.sync_all()?;
        let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !hash.eq_ignore_ascii_case(expected_sha256) {
            let name = from.file_name().unwrap_or_default().to_string_lossy();
            bail!(t("“{}” is damaged. Download or copy it once more.", "„{}“ ist beschädigt. Lade oder kopier die Datei noch einmal.").replace("{}", &name));
        }
        Ok(())
    })();
    if let Err(e) = copied {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    Ok(rename(&part, dest)?)
}

pub fn sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Unpacks a `.tar.bz2` (sherpa-onnx models), `.zip` or `.tar.gz` (llama.cpp server) into `into`, replacing that folder as a
/// whole. It unpacks next to it first and renames at the end, so a failed or interrupted run leaves the old folder
/// or none, never half a model. A single top-level folder in the archive is unwrapped:
/// `extract("parakeet.tar.bz2", models/parakeet)` gives `models/parakeet/tokens.txt`. Entries that would land
/// outside (`../`) fail the whole archive.
pub fn extract(archive: &Path, into: &Path) -> Result<()> {
    let name = archive.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let temp = with_suffix(into, ".unpack");
    let _ = fs::remove_dir_all(&temp); // left by a crash
    fs::create_dir_all(&temp)?;
    let unpacked = if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        File::open(archive).map_err(anyhow::Error::from).and_then(|f| untar(bzip2::read::MultiBzDecoder::new(io::BufReader::new(f)), &temp))
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        File::open(archive).map_err(anyhow::Error::from).and_then(|f| untar(flate2::read::MultiGzDecoder::new(io::BufReader::new(f)), &temp))
    } else if name.ends_with(".zip") {
        // zip's extract refuses names that leave the folder and links that point outside.
        File::open(archive).map_err(anyhow::Error::from).and_then(|f| Ok(zip::ZipArchive::new(f)?.extract(&temp)?))
    } else {
        Err(anyhow!("unknown archive type: {name}"))
    };
    let placed = unpacked.and_then(|()| {
        let root = single_folder(&temp)?.unwrap_or_else(|| temp.clone());
        if into.exists() {
            fs::remove_dir_all(into)?;
        }
        Ok(rename(&root, into)?)
    });
    let _ = fs::remove_dir_all(&temp); // the empty wrapper, or what a failure left
    placed.map_err(|e| anyhow!("{} {e:#}", t("Could not unpack the download:", "Der Download ließ sich nicht entpacken:")))
}

fn untar(archive: impl Read, into: &Path) -> Result<()> {
    let mut tar = tar::Archive::new(archive);
    for entry in tar.entries()? {
        let mut entry = entry?;
        // unpack_in skips paths with ".." silently; an archive like that is broken or hostile, so stop.
        if !entry.unpack_in(into)? {
            bail!("unsafe path in archive: {}", entry.path()?.display());
        }
    }
    Ok(())
}

/// The only entry of `dir` if it is a folder.
fn single_folder(dir: &Path) -> Result<Option<PathBuf>> {
    let mut entries = fs::read_dir(dir)?;
    match (entries.next().transpose()?, entries.next()) {
        (Some(only), None) if only.file_type()?.is_dir() => Ok(Some(only.path())),
        _ => Ok(None),
    }
}

/// Virus scanners hold fresh .exe and .dll files open for a moment, and renaming their folder then fails with
/// "access denied" (rustup retries for the same reason). A few short waits get past it.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..10 {
        match fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => std::thread::sleep(Duration::from_millis(200)),
            done => return done,
        }
    }
    fs::rename(from, to)
}

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{Request, file, respond, serve};
    use std::sync::{Arc, Mutex};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nf-download-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The i18n tests switch the language while these run, so accept either.
    fn says(text: &str, en: &str, de: &str) -> bool {
        text.contains(en) || text.contains(de)
    }

    fn body() -> Vec<u8> {
        (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect()
    }

    fn hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Serves `body` with Range support and records each request's Range header.
    fn file_server(body: Vec<u8>) -> (String, Arc<Mutex<Vec<Option<String>>>>) {
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = ranges.clone();
        let url = serve(move |r: &Request| {
            seen.lock().unwrap().push(r.header("Range").map(str::to_string));
            file(r, &body)
        });
        (format!("{url}/model.onnx"), ranges)
    }

    fn run(url: &str, dest: &Path, sha: Option<&str>, size: Option<u64>) -> (Result<()>, Vec<Progress>) {
        let mut seen = Vec::new();
        let result = download(url, dest, sha, size, |p| seen.push(p), &AtomicBool::new(false));
        (result, seen)
    }

    #[test]
    fn downloads_checks_and_renames() {
        let (url, ranges) = file_server(body());
        let dest = scratch("fresh").join("model.onnx");
        let (result, progress) = run(&url, &dest, Some(&hex(&body()).to_uppercase()), Some(body().len() as u64));
        result.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body());
        assert!(!part_path(&dest).exists());
        assert_eq!(*ranges.lock().unwrap(), [None]);
        let last = progress.last().unwrap();
        assert_eq!((last.done, last.total, last.percent()), (300_000, Some(300_000), Some(100)));
    }

    #[test]
    fn two_downloads_of_one_file_fetch_it_once() {
        let (url, ranges) = file_server(body());
        let dest = scratch("twice").join("model.onnx");
        let (sha, size) = (hex(&body()), body().len() as u64);
        let threads: Vec<_> = (0..2)
            .map(|_| {
                let (url, dest, sha) = (url.clone(), dest.clone(), sha.clone());
                std::thread::spawn(move || run(&url, &dest, Some(&sha), Some(size)).0)
            })
            .collect();
        for t in threads {
            t.join().unwrap().unwrap();
        }
        assert_eq!(fs::read(&dest).unwrap(), body());
        assert_eq!(ranges.lock().unwrap().len(), 1, "the second caller must wait and find the file");
    }

    #[test]
    fn continues_a_part_with_a_range_request() {
        let (url, ranges) = file_server(body());
        let dest = scratch("resume").join("model.onnx");
        fs::write(part_path(&dest), &body()[..100_000]).unwrap();
        let (result, progress) = run(&url, &dest, Some(&hex(&body())), None);
        result.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body());
        assert_eq!(*ranges.lock().unwrap(), [Some("bytes=100000-".to_string())]);
        assert!(progress[0].done >= 100_000, "progress starts where the part ended");
    }

    #[test]
    fn starts_over_when_the_server_ignores_range() {
        let full = body();
        let url = serve(move |_| respond("200 OK", "", &full));
        let dest = scratch("no-range").join("model.onnx");
        fs::write(part_path(&dest), b"something else").unwrap();
        run(&url, &dest, Some(&hex(&body())), None).0.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body());
    }

    #[test]
    fn a_complete_part_only_needs_the_416_answer() {
        let (url, ranges) = file_server(body());
        let dest = scratch("complete").join("model.onnx");
        fs::write(part_path(&dest), body()).unwrap();
        run(&url, &dest, Some(&hex(&body())), None).0.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body());
        assert_eq!(*ranges.lock().unwrap(), [Some("bytes=300000-".to_string())]);
    }

    #[test]
    fn a_broken_connection_is_retried_and_continued() {
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = ranges.clone();
        let url = serve(move |r| {
            let mut seen = seen.lock().unwrap();
            seen.push(r.header("Range").map(str::to_string));
            let mut answer = file(r, &body());
            if seen.len() == 1 {
                answer.truncate(answer.len() - 200_000); // says 300 000 bytes, sends 100 000, hangs up
            }
            answer
        });
        let dest = scratch("broken").join("model.onnx");
        run(&url, &dest, Some(&hex(&body())), Some(300_000)).0.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body());
        let ranges = ranges.lock().unwrap();
        assert_eq!(ranges.len(), 2, "{ranges:?}");
        assert!(ranges[1].as_deref().is_some_and(|r| r != "bytes=0-"), "the second try continues: {ranges:?}");
    }

    #[test]
    fn a_wrong_file_leaves_nothing_behind() {
        let (url, _) = file_server(body());
        let dest = scratch("sha").join("model.onnx");
        let error = run(&url, &dest, Some(&hex(b"another file")), None).0.unwrap_err().to_string();
        assert!(says(&error, "download went wrong", "Beim Laden ging etwas schief") && error.contains("models"), "{error}");
        assert!(!dest.exists() && !part_path(&dest).exists());
    }

    #[test]
    fn a_different_size_or_a_404_is_not_retried() {
        let (url, ranges) = file_server(body());
        let dest = scratch("size").join("model.onnx");
        let error = run(&url, &dest, None, Some(12)).0.unwrap_err().to_string();
        assert!(says(&error, "download went wrong", "Beim Laden ging etwas schief"), "{error}");
        assert_eq!(ranges.lock().unwrap().len(), 1);

        let requests = Arc::new(Mutex::new(0));
        let count = requests.clone();
        let url = serve(move |_| {
            *count.lock().unwrap() += 1;
            respond("404 Not Found", "", b"")
        });
        let error = run(&url, &dest, None, None).0.unwrap_err().to_string();
        assert!(error.contains("404"), "{error}");
        assert_eq!(*requests.lock().unwrap(), 1);
    }

    #[test]
    fn cancel_stops_between_reads_and_keeps_the_part() {
        let (url, _) = file_server(body());
        let dest = scratch("cancel").join("model.onnx");
        let cancel = AtomicBool::new(false);
        let result = download(&url, &dest, None, None, |_| cancel.store(true, Ordering::Relaxed), &cancel);
        assert!(says(&result.unwrap_err().to_string(), "cancelled", "abgebrochen"));
        assert!(!dest.exists());
        let kept = fs::metadata(part_path(&dest)).unwrap().len();
        assert!(kept > 0 && kept < 300_000, "{kept}");
    }

    #[test]
    fn speed_is_smoothed() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut meter = Meter::new(start);
        assert_eq!(meter.add(100_000, at(100)), 0.0, "no sample before 0.2 s");
        assert_eq!(meter.add(150_000, at(250)), 1_000_000.0); // 250 KB in 0.25 s
        let after_burst = meter.add(2_500_000, at(500)); // one burst of 10 MB/s
        assert!((after_burst - 3_700_000.0).abs() < 1.0, "{after_burst}");
        assert_eq!(meter.add(1, at(600)), after_burst, "unchanged until the next 0.2 s");
    }

    #[test]
    fn progress_reads_like_the_old_app() {
        let p = Progress { done: 420, total: Some(1000), speed: 12_340_000.0 };
        assert!(["42 % · almost done", "42 % · gleich fertig"].contains(&p.text().as_str()), "{}", p.text());
        let p = Progress { done: 0, total: Some(6_000_000_000), speed: 10_000_000.0 };
        assert!(["0 % · 10 min left", "0 % · noch 10 Min."].contains(&p.text().as_str()), "{}", p.text());
        assert_eq!(Progress { done: 670_000_000, total: None, speed: 850_400.0 }.text(), "670 MB · 850 KB/s");
        assert_eq!(Progress { done: 0, total: Some(0), speed: 0.0 }.text(), "0 MB");
        assert_eq!(parse_content_range("bytes 100-999/1000"), Some((100, Some(1000))));
        assert_eq!(parse_content_range("bytes 0-9/*"), Some((0, None)));
    }

    fn tar_bz2(path: &Path, entries: &[(&str, &[u8])]) {
        let encoder = bzip2::write::BzEncoder::new(File::create(path).unwrap(), bzip2::Compression::fast());
        let mut tar = tar::Builder::new(encoder);
        for (name, data) in entries {
            let mut header = tar::Header::new_gnu();
            // Written raw, because set_path refuses ".." (the test needs a hostile archive).
            header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append(&header, *data).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
    }

    fn zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn takes_one_file_out_of_an_archive() {
        let dir = scratch("inside");
        let packed = dir.join("packed.tar.bz2");
        tar_bz2(&packed, &[("voices/README.md", b"hello"), ("voices/model.onnx", &body())]);
        let (url, ranges) = file_server(fs::read(&packed).unwrap());
        let url = url.replace(".onnx", ".tar.bz2");
        let dest = dir.join("models").join("model.onnx");
        let size = Some(body().len() as u64);
        assert!(run(&url, &dest, Some(&hex(b"another file")), size).0.is_err());
        assert_eq!(fs::read_dir(dest.parent().unwrap()).unwrap().count(), 0, "nothing stays of a wrong one");
        let (result, progress) = run(&url, &dest, Some(&hex(&body())), size);
        result.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body());
        assert_eq!(fs::read_dir(dest.parent().unwrap()).unwrap().count(), 1, "the archive is gone");
        assert_eq!(progress.last().unwrap().percent(), Some(100));
        run(&url, &dest, Some(&hex(&body())), size).0.unwrap();
        assert_eq!(ranges.lock().unwrap().len(), 2, "a file that is there is not loaded again");
    }

    #[test]
    fn extracts_and_unwraps_a_model_archive() {
        let dir = scratch("tar");
        let archive = dir.join("parakeet.tar.bz2");
        tar_bz2(&archive, &[("parakeet/tokens.txt", b"a b c"), ("parakeet/sub/encoder.onnx", b"0101")]);
        let into = dir.join("models").join("parakeet");
        fs::create_dir_all(&into).unwrap();
        fs::write(into.join("old.onnx"), b"old").unwrap();
        extract(&archive, &into).unwrap();
        assert_eq!(fs::read(into.join("tokens.txt")).unwrap(), b"a b c");
        assert_eq!(fs::read(into.join("sub").join("encoder.onnx")).unwrap(), b"0101");
        assert!(!into.join("old.onnx").exists(), "the old folder is replaced");
        assert!(!with_suffix(&into, ".unpack").exists());

        let archive = dir.join("llama.zip");
        zip(&archive, &[("llama-server.exe", b"MZ"), ("ggml.dll", b"MZ")]);
        let into = dir.join("llama");
        extract(&archive, &into).unwrap();
        assert_eq!(fs::read(into.join("llama-server.exe")).unwrap(), b"MZ");
        assert!(into.join("ggml.dll").exists());
    }

    #[test]
    fn refuses_archives_that_reach_outside() {
        let dir = scratch("evil");
        let into = dir.join("models").join("evil");
        for (archive, make) in [("evil.tar.bz2", tar_bz2 as fn(&Path, &[(&str, &[u8])])), ("evil.zip", zip)] {
            let archive = dir.join(archive);
            make(&archive, &[("good.txt", b"ok"), ("../escaped.txt", b"gotcha")]);
            let error = extract(&archive, &into).unwrap_err().to_string();
            assert!(says(&error, "Could not unpack", "nicht entpacken"), "{error}");
            assert!(!into.exists(), "no half folder");
            assert!(!with_suffix(&into, ".unpack").exists());
            assert!(!dir.join("models").join("escaped.txt").exists() && !dir.join("escaped.txt").exists());
        }
    }

    /// Run by hand: `cargo test -p noforgetti-core live_ -- --ignored --nocapture`. Goes through the system
    /// proxy (WinHTTP on Windows) to GitHub, which redirects to its CDN, then continues a half file there.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn live_download_and_resume_through_the_system_stack() {
        let url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx";
        let dir = scratch("live");
        let first = dir.join("first.onnx");
        let (result, _) = run(url, &first, None, None);
        result.unwrap();
        let whole = fs::read(&first).unwrap();
        assert!(whole.len() > 100_000, "{}", whole.len());
        let sha = sha256(&first).unwrap();
        println!("silero_vad.onnx: {} bytes, sha256 {sha}", whole.len());

        let second = dir.join("second.onnx");
        fs::write(part_path(&second), &whole[..whole.len() / 2]).unwrap();
        let (result, progress) = run(url, &second, Some(&sha), Some(whole.len() as u64));
        result.unwrap();
        assert_eq!(fs::read(&second).unwrap(), whole);
        assert!(progress[0].done >= whole.len() as u64 / 2, "continued, not restarted");
        println!("resumed: {}", progress.last().unwrap().text());
    }
}
