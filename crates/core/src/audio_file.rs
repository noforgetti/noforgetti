//! Opens the audio and video files people bring (recordings, voice messages, videos with sound) and turns them
//! into the 16 kHz mono the speech models read.
//!
//! Decoders, tried in this order and chosen by content, never by extension alone (`.ogg`, `.opus` and even `.mp3`
//! are used loosely):
//! - AMR-NB voice memos (`#!AMR`): `amr-nb`, pure Rust.
//! - Everything symphonia demuxes: MP3, AAC/ALAC in MP4/M4A/M4B/MOV/3GP, FLAC, Ogg Vorbis, WAV (8 to 32 bit, float,
//!   multichannel), AIFF/AIFC, CAF, MKV/WebM; Opus (WhatsApp and Telegram voice messages) via `symphonia-opus`.
//! - Windows only: Media Foundation for the rest (WMA, WMV, ASF, AVI, codecs symphonia lacks such as AC-3).
//!   TODO(mac): AVFoundation for AVI and AC-3 on macOS; WMA/WMV/ASF have no decoder there at all yet.

use crate::i18n::t;
use crate::recorder::RATE;
use crate::resample::Resampler;
use anyhow::{Context, Result, anyhow, bail};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Every extension Noforgetti transcribes (without the dot), for open-file dialogs and dropped folders.
#[cfg(windows)]
pub const EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "m4b", "aac", "wav", "wave", "flac", "ogg", "oga", "opus", "webm", "wma", "aif", "aiff", "aifc", "amr",
    "3gp", "3g2", "mp4", "m4v", "mov", "mkv", "mka", "avi", "wmv", "asf",
];
/// Windows' own formats need Windows.
#[cfg(not(windows))]
pub const EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "m4b", "aac", "wav", "wave", "flac", "ogg", "oga", "opus", "webm", "aif", "aiff", "aifc", "amr",
    "3gp", "3g2", "mp4", "m4v", "mov", "mkv", "mka",
];

/// Whether the file's extension is one of [`EXTENSIONS`].
pub fn is_supported(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Dropped paths as files to transcribe: a folder gives its audio files (not its subfolders), sorted by name;
/// any other path stays as it is, so an unsupported file still gets its own clear error later.
pub fn expand(paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for path in paths {
        let path = path.as_ref();
        if path.is_dir() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(path)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|f| f.is_file() && is_supported(f))
                .collect();
            files.sort_by_key(|f| f.to_string_lossy().to_lowercase());
            out.extend(files);
        } else {
            out.push(path.to_owned());
        }
    }
    out
}

/// A folder whose new audio files are transcribed by themselves, such as the one a phone's recorder app syncs to.
/// What was there when the folder was chosen counts as done, so choosing a folder of old recordings does not queue
/// them all. A file counts once it has not changed for `settled` (a sync may still be writing it); a file changed
/// later (same name, new recording) counts again. The list of done files lives in `state`. A file counts as done
/// only once its job ended: one still waiting when the app ends is taken up again at the next start.
pub struct Watched {
    folder: PathBuf,
    state: PathBuf,
    done: std::collections::HashSet<String>,
    /// How often a file could not be transcribed.
    failed: std::collections::HashMap<String, u8>,
    /// Handed out by `take_new`, waiting for `finished`.
    queued: std::collections::HashMap<PathBuf, String>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct WatchedState {
    folder: String,
    done: Vec<String>,
    #[serde(default)]
    failed: std::collections::HashMap<String, u8>,
}

impl Watched {
    /// The watch over `folder`, its done list kept in the file `state`.
    pub fn open(folder: &Path, state: &Path) -> Self {
        let saved: WatchedState = std::fs::read_to_string(state).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut w = Self { folder: folder.to_owned(), state: state.to_owned(), done: Default::default(), failed: Default::default(), queued: Default::default() };
        if saved.folder == folder.to_string_lossy() {
            (w.done, w.failed) = (saved.done.into_iter().collect(), saved.failed);
        } else {
            // A new folder: what is in it already is not new.
            w.done = w.present(std::time::Duration::ZERO).into_iter().map(|(_, key)| key).collect();
            w.save();
        }
        w
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Audio files that arrived or changed since the last look and have not changed for `settled`; each is handed
    /// out once, and counts as done when `finished` says its job ended.
    pub fn take_new(&mut self, settled: std::time::Duration) -> Vec<PathBuf> {
        let new: Vec<(PathBuf, String)> =
            self.present(settled).into_iter().filter(|(_, key)| !self.done.contains(key) && !self.queued.values().any(|k| k == key)).collect();
        self.queued.extend(new.iter().cloned());
        new.into_iter().map(|(path, _)| path).collect()
    }

    /// The job for `path` ended (note written or cancelled): it is not taken up again.
    pub fn finished(&mut self, path: &Path) {
        if let Some(key) = self.queued.remove(path) {
            self.failed.remove(&key);
            self.done.insert(key);
            self.save();
        }
    }

    /// The job for `path` failed. False when the file is not there now, as with a network drive that is away: then it is
    /// taken up again once it is back. A file that is there gets another chance at the next start, for the speech model may
    /// have been missing, and after three it is left alone.
    pub fn failed(&mut self, path: &Path) -> bool {
        if !path.is_file() {
            self.queued.remove(path);
            return false;
        }
        if let Some(key) = self.queued.get(path).cloned() {
            let times = self.failed.entry(key).or_default();
            *times += 1;
            if *times >= 3 {
                self.finished(path);
            } else {
                self.save();
            }
        }
        true
    }

    /// The folder's audio files that have not changed for `settled`, each with a key of name, size and time.
    fn present(&self, settled: std::time::Duration) -> Vec<(PathBuf, String)> {
        let now = std::time::SystemTime::now();
        expand([&self.folder])
            .into_iter()
            .filter_map(|path| {
                let meta = std::fs::metadata(&path).ok()?;
                let modified = meta.modified().ok()?;
                (now.duration_since(modified).unwrap_or_default() >= settled).then(|| {
                    let secs = modified.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                    let key = format!("{}|{}|{secs}", path.file_name().unwrap_or_default().to_string_lossy(), meta.len());
                    (path, key)
                })
            })
            .collect()
    }

    fn save(&self) {
        let state = WatchedState { folder: self.folder.to_string_lossy().into_owned(), done: self.done.iter().cloned().collect(), failed: self.failed.clone() };
        if let Ok(json) = serde_json::to_string(&state) {
            let _ = std::fs::write(&self.state, json);
        }
    }
}

/// The whole file as 16 kHz mono samples (-1..1). Hours of audio take 230 MB per hour; [`convert`] streams instead.
pub fn decode(path: &Path) -> Result<Vec<f32>> {
    let mut all = Vec::new();
    pump(path, None, &mut |chunk| {
        all.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(all)
}

/// Writes the file as a 16 kHz mono 16-bit WAV, decoding as it goes so memory stays small for files of any length.
/// Returns the length in seconds. On failure the half-written WAV is removed.
pub fn convert(path: &Path, wav: &Path) -> Result<f64> {
    convert_channel(path, None, wav)
}

/// [`convert`] for one channel alone (0 is the left one), or for all of them mixed.
pub fn convert_channel(path: &Path, channel: Option<usize>, wav: &Path) -> Result<f64> {
    let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut writer = hound::WavWriter::create(wav, spec).with_context(|| format!("{} {}", t("Cannot write:", "Lässt sich nicht schreiben:"), wav.display()))?;
    let result = pump(path, channel, &mut |chunk| {
        chunk.iter().try_for_each(|&s| writer.write_sample(to_i16(s)))?;
        Ok(())
    });
    match result.and_then(|n| Ok(writer.finalize().map(|_| n)?)) {
        Ok(samples) => Ok(samples as f64 / RATE as f64),
        Err(e) => {
            let _ = std::fs::remove_file(wav);
            Err(e)
        }
    }
}

/// Whether the file keeps two sides of a talk apart, one left and one right, as call recorders and interviews with two
/// clip-on microphones do. Decodes a stereo file, a mono one is only opened.
pub fn two_sides(path: &Path) -> Result<bool> {
    let mut source = open(path)?;
    let (mut samples, mut levels) = (Vec::new(), Vec::new());
    let (mut left, mut right, mut frames) = (0.0f32, 0.0f32, 0);
    let mut look = LOOK;
    while let Some((rate, channels)) = source.next(&mut samples)? {
        if channels != 2 {
            return Ok(false);
        }
        for frame in samples.chunks_exact(2) {
            left += frame[0] * frame[0];
            right += frame[1] * frame[1];
            frames += 1;
            if frames >= rate / 10 {
                levels.push(((left / frames as f32).sqrt(), (right / frames as f32).sqrt()));
                (left, right, frames) = (0.0, 0.0, 0);
            }
        }
        // Most stereo files hold the same sound twice: known after a few minutes, without reading hours to the end.
        if levels.len() >= look {
            if clear_sides(&levels).0 < 0.4 {
                return Ok(false);
            }
            look *= 4;
        }
    }
    let (clear, quieter_side) = clear_sides(&levels);
    Ok(clear >= 0.7 && quieter_side >= 0.05)
}

/// Tenths of a second after which `two_sides` looks for the first time: three minutes.
const LOOK: usize = 1800;

/// Of the moments in which something can be heard: in how many one side is clearly the louder one (10 dB), and how many
/// of all belong to the side that has fewer. Two microphones in one room, or music, reach a fifth.
fn clear_sides(levels: &[(f32, f32)]) -> (f32, f32) {
    let mut loudest: Vec<f32> = levels.iter().map(|(l, r)| l.max(*r)).collect();
    loudest.sort_unstable_by(f32::total_cmp);
    let audible = (loudest.get(loudest.len() * 95 / 100).copied().unwrap_or(0.0) * 0.1).max(0.002);
    let heard: Vec<&(f32, f32)> = levels.iter().filter(|(l, r)| l.max(*r) > audible).collect();
    let share = |n: usize| n as f32 / heard.len().max(1) as f32;
    let left = share(heard.iter().filter(|(l, r)| *l > 3.16 * r).count());
    let right = share(heard.iter().filter(|(l, r)| *r > 3.16 * l).count());
    (left + right, left.min(right))
}

/// Length in seconds, from the file's header when it has one (fast), otherwise by decoding it.
/// Fails with the same clear message as [`decode`] when the file cannot be read.
pub fn duration(path: &Path) -> Result<f64> {
    let header = open(path).map_err(|e| unreadable(path, e))?.duration().filter(|&s| s > 0.0);
    match header {
        Some(seconds) => Ok(seconds),
        None => Ok(pump(path, None, &mut |_| Ok(()))? as f64 / RATE as f64),
    }
}

/// Length in seconds when the file's header tells it; never decodes, so it is quick enough for a window. (An AMR file has
/// no length in its header.)
pub fn stated_duration(path: &Path) -> Option<f64> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("amr")) {
        return None;
    }
    open(path).ok()?.duration().filter(|&s| s > 0.0)
}

/// What the note says when the file holds clearly less sound (`seconds`) than its header promises: half a download, or a
/// recorder whose battery died.
pub fn cut_short(path: &Path, seconds: f64) -> Option<String> {
    let whole = stated_duration(path).filter(|_| !length_is_a_guess(path))?;
    let clock = |s: f64| crate::i18n::clock(s.round() as u64);
    (whole - seconds > (whole * 0.02).max(10.0)).then(|| {
        t("This file is incomplete: it should be {whole} long but stops after {there}.", "Diese Datei ist unvollständig: Sie sollte {whole} lang sein, hört aber nach {there} auf.")
            .replace("{whole}", &clock(whole))
            .replace("{there}", &clock(seconds))
    })
}

/// An MP3 that does not say how many frames it has: its length is reckoned from its size and the rate of its first
/// frames, which says nothing about a file with a changing rate.
fn length_is_a_guess(path: &Path) -> bool {
    let look = || -> std::io::Result<bool> {
        let mut file = File::open(path)?;
        let mut head = [0u8; 10];
        file.read_exact(&mut head)?;
        // The tag with title and cover comes first. Its size is written in groups of seven bits.
        let tag = if head.starts_with(b"ID3") { head[6..].iter().fold(0u64, |n, b| n << 7 | u64::from(b & 0x7F)) + 10 } else { 0 };
        file.seek(SeekFrom::Start(tag))?;
        let mut first = Vec::new();
        file.take(4096).read_to_end(&mut first)?;
        Ok(![&b"Xing"[..], b"Info", b"VBRI"].iter().any(|mark| first.windows(4).any(|w| w == *mark)))
    };
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3")) && look().unwrap_or(false)
}

fn to_i16(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

/// The message people see, with the technical cause kept behind it (`{:#}` shows both, with a colon between them). The log gets only the
/// extension: file names can carry names of people.
fn unreadable(path: &Path, cause: anyhow::Error) -> anyhow::Error {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    log::warn!("could not decode a .{ext} file: {cause:#}");
    let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    if cause.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        return anyhow!(t(&format!("“{file}” is no longer there. Was it moved or deleted?"), &format!("„{file}“ ist nicht mehr da. Wurde die Datei verschoben oder gelöscht?")).to_owned());
    }
    if format!("{cause:#}") == EMPTY {
        return anyhow!(t(&format!("“{file}” is empty."), &format!("„{file}“ ist leer.")).to_owned());
    }
    if format!("{cause:#}").contains("no audio track") {
        return anyhow!(t(&format!("“{file}” has no sound."), &format!("„{file}“ hat keinen Ton.")).to_owned());
    }
    #[cfg(windows)]
    if matches!(ext.as_str(), "wma" | "wmv" | "asf" | "avi") && media_foundation::missing() {
        return anyhow!(
            t(
                &format!("“{file}” needs the “Media Feature Pack”, which this edition of Windows (N) comes without. You can add it for free in the Windows settings under “Optional features”."),
                &format!("„{file}“ braucht das „Media Feature Pack“, das dieser Windows-Ausgabe (N) fehlt. Du kannst es in den Windows-Einstellungen unter „Optionale Features“ kostenlos hinzufügen."),
            )
            .to_owned()
        );
    }
    let message = t(
        &format!(
            "“{file}” could not be read. Noforgetti takes audio and video files with sound (MP3, M4A, WAV, FLAC, OGG, Opus, WebM, MP4, MOV…), as long as they are not damaged or copy-protected"
        ),
        &format!(
            "„{file}“ ließ sich nicht lesen. Noforgetti nimmt Audio- und Videodateien mit Ton (MP3, M4A, WAV, FLAC, OGG, Opus, WebM, MP4, MOV…), solange sie nicht beschädigt oder kopiergeschützt sind"
        ),
    )
    .to_owned();
    cause.context(message)
}

/// Decodes, takes one channel or mixes all, and resamples, handing 16 kHz pieces to `sink`; returns the number of samples.
fn pump(path: &Path, channel: Option<usize>, sink: &mut dyn FnMut(&[f32]) -> Result<()>) -> Result<u64> {
    let fail = |e| unreadable(path, e);
    let mut source = open(path).map_err(fail)?;
    let (mut samples, mut mono, mut out) = (Vec::new(), Vec::new(), Vec::new());
    let mut resampler: Option<(u32, Resampler)> = None;
    let mut total = 0u64;
    loop {
        out.clear();
        let next = source.next(&mut samples).map_err(fail)?;
        let rate = next.map(|(rate, _)| rate);
        // The rate can change inside a file (joined MP3s): flush the old resampler and start a new one.
        if let Some((current, r)) = resampler.as_mut()
            && Some(*current) != rate
        {
            r.finish(&mut out);
            resampler = None;
        }
        if let Some((rate, channels)) = next {
            downmix(&samples, channels, channel, &mut mono);
            let (_, r) = match resampler.as_mut() {
                Some(r) => r,
                None => resampler.insert((rate, Resampler::new(rate).map_err(fail)?)),
            };
            r.push(&mono, &mut out);
        }
        total += out.len() as u64;
        sink(&out)?;
        if rate.is_none() {
            break;
        }
    }
    if total == 0 {
        return Err(fail(anyhow!("no audio in the file")));
    }
    Ok(total)
}

/// One file being decoded, in pieces at the file's own rate.
trait Source {
    /// Fills `samples` with the next piece, channel after channel for each moment, and returns its sample rate and number of
    /// channels; `None` at the end.
    fn next(&mut self, samples: &mut Vec<f32>) -> Result<Option<(u32, usize)>>;
    /// Length in seconds as the header states it.
    fn duration(&self) -> Option<f64>;
}

const EMPTY: &str = "empty file";

fn open(path: &Path) -> Result<Box<dyn Source>> {
    let mut head = [0u8; 16];
    let n = File::open(path)?.read(&mut head)?;
    if n == 0 {
        bail!(EMPTY);
    }
    if head.starts_with(b"#!AMR\n") {
        return Ok(Box::new(Amr::open(path)?));
    }
    let symphonia_error = match Symphonia::open(path) {
        Ok(source) => return Ok(Box::new(source)),
        Err(e) => e,
    };
    #[cfg(windows)]
    if let Ok(source) = media_foundation::open(path) {
        return Ok(Box::new(source));
    }
    #[cfg(target_os = "macos")]
    if let Ok(source) = audio_toolbox::open(path) {
        return Ok(Box::new(source));
    }
    Err(symphonia_error)
}

/// Takes one channel, or averages all into one (5.1 included).
fn downmix(interleaved: &[f32], channels: usize, wanted: Option<usize>, mono: &mut Vec<f32>) {
    mono.clear();
    let channels = channels.max(1);
    if let Some(wanted) = wanted {
        mono.extend(interleaved.chunks_exact(channels).map(|frame| frame[wanted.min(channels - 1)]));
        return;
    }
    mono.extend(interleaved.chunks_exact(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32));
}

/// Symphonia's own decoders plus the pure-Rust Opus one, which symphonia does not ship yet.
static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
    let mut codecs = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    // Fallback tier: an Opus decoder in symphonia itself would take over without a code change.
    codecs.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
    codecs
});

struct Symphonia {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    duration: Option<f64>,
}

impl Symphonia {
    fn open(path: &Path) -> Result<Self> {
        let mss = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let format =
            symphonia::default::get_probe().probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())?;
        let track = format.default_track(TrackType::Audio).ok_or_else(|| anyhow!("no audio track"))?;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(|| anyhow!("no audio track"))?;
        let decoder = CODECS.make_audio_decoder(params, &AudioDecoderOptions::default())?;
        let by_time = track.time_base.zip(track.duration).and_then(|(base, d)| base.calc_duration(d));
        let duration = by_time
            .map(|t| t.as_secs_f64())
            .or_else(|| Some(track.num_frames? as f64 / params.sample_rate? as f64));
        let track = track.id;
        Ok(Self { format, decoder, track, duration })
    }
}

impl Source for Symphonia {
    fn next(&mut self, samples: &mut Vec<f32>) -> Result<Option<(u32, usize)>> {
        let mut damaged = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                // A cut-off file ends early: keep what is there.
                Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
                // Known limit: a chained Ogg stream (files joined end to end) stops at the first link; reopen the
                // decoder here if such files turn up.
                Err(SymphoniaError::ResetRequired) => return Ok(None),
                Err(e) => return Err(e.into()),
            };
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(audio) if audio.frames() > 0 => {
                    let (rate, channels) = (audio.spec().rate(), audio.spec().channels().count());
                    audio.copy_to_vec_interleaved(samples);
                    return Ok(Some((rate, channels)));
                }
                Ok(_) => {}
                // One bad packet in a long recording is skipped; a file of nothing but bad packets is garbage.
                Err(SymphoniaError::DecodeError(e)) => {
                    damaged += 1;
                    if damaged > 100 {
                        bail!("damaged audio: {e}");
                    }
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    fn duration(&self) -> Option<f64> {
        self.duration
    }
}

/// AMR-NB (`.amr` voice memos from phones and call recorders): 8 kHz speech.
// Known limit: decoded whole on open (an hour is 115 MB of samples); stream it if hour-long AMR files turn up.
struct Amr(Option<Vec<f32>>);

impl Amr {
    fn open(path: &Path) -> Result<Self> {
        use amr_nb::{Decoder, L_FRAME, MAX_SERIAL_SIZE, Mode, RxFrameType, rfc4867};
        let bytes = std::fs::read(path)?;
        let mut decoder = Decoder::new();
        let (mut pcm, mut samples) = ([0i16; L_FRAME], Vec::new());
        for frame in rfc4867::read_storage(&bytes)? {
            match frame {
                Ok(f) => decoder.decode(f.frame_type, f.mode, &f.bits, &mut pcm),
                // A frame of another codec: conceal it like a lost one so the timing stays right.
                Err(rfc4867::Error::UnsupportedFrameType(_)) => {
                    decoder.decode(RxFrameType::NoData, Mode::MR475, &[0; MAX_SERIAL_SIZE], &mut pcm)
                }
                // Cut off: the recording ends here.
                Err(_) => break,
            }
            samples.extend(pcm.iter().map(|&s| s as f32 / 32768.0));
        }
        Ok(Self(Some(samples)))
    }
}

impl Source for Amr {
    fn next(&mut self, samples: &mut Vec<f32>) -> Result<Option<(u32, usize)>> {
        Ok(self.0.take().map(|all| {
            *samples = all;
            (8_000, 1)
        }))
    }

    fn duration(&self) -> Option<f64> {
        self.0.as_ref().map(|s| s.len() as f64 / 8_000.0)
    }
}

/// macOS' own decoders, for what symphonia cannot read: sound with more than two channels from a camera or a film, AC-3.
#[cfg(target_os = "macos")]
mod audio_toolbox {
    use super::Source;
    use anyhow::{Result, ensure};
    use objc2_foundation::{NSString, NSURL};
    use std::ffi::c_void;
    use std::path::Path;

    /// `AudioStreamBasicDescription`.
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Format {
        rate: f64,
        id: u32,
        flags: u32,
        bytes_per_packet: u32,
        frames_per_packet: u32,
        bytes_per_frame: u32,
        channels: u32,
        bits: u32,
        reserved: u32,
    }

    /// `AudioBufferList` with one buffer.
    #[repr(C)]
    struct Buffers {
        count: u32,
        first: Buffer,
    }

    #[repr(C)]
    struct Buffer {
        channels: u32,
        bytes: u32,
        data: *mut c_void,
    }

    const fn code(name: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*name)
    }

    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn ExtAudioFileOpenURL(url: *const c_void, file: *mut *mut c_void) -> i32;
        fn ExtAudioFileGetProperty(file: *mut c_void, property: u32, size: *mut u32, value: *mut c_void) -> i32;
        fn ExtAudioFileSetProperty(file: *mut c_void, property: u32, size: u32, value: *const c_void) -> i32;
        fn ExtAudioFileRead(file: *mut c_void, frames: *mut u32, buffers: *mut Buffers) -> i32;
        fn ExtAudioFileDispose(file: *mut c_void) -> i32;
    }

    pub struct Reader {
        file: *mut c_void,
        format: Format,
        frames: i64,
    }

    pub fn open(path: &Path) -> Result<Reader> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        // SAFETY: an NSURL is a CFURL to the system; every buffer is as large as the size given with it.
        unsafe {
            let mut file = std::ptr::null_mut();
            ensure!(ExtAudioFileOpenURL((&raw const *url).cast(), &mut file) == 0 && !file.is_null(), "macOS does not read it either");
            let mut reader = Reader { file, format: Format::default(), frames: 0 }; // closes it from here on
            let mut size = size_of::<Format>() as u32;
            ensure!(ExtAudioFileGetProperty(file, code(b"ffmt"), &mut size, (&raw mut reader.format).cast()) == 0, "no format");
            let mut size = size_of::<i64>() as u32;
            let _ = ExtAudioFileGetProperty(file, code(b"#frm"), &mut size, (&raw mut reader.frames).cast());
            let (rate, channels) = (reader.format.rate, reader.format.channels);
            ensure!(rate > 0.0 && (1..=32).contains(&channels), "no sound");
            // Plain numbers from -1 to 1, channel after channel.
            const FLOAT_PACKED: u32 = 1 | 8;
            reader.format = Format { rate, id: code(b"lpcm"), flags: FLOAT_PACKED, bytes_per_packet: 4 * channels, frames_per_packet: 1, bytes_per_frame: 4 * channels, channels, bits: 32, reserved: 0 };
            ensure!(ExtAudioFileSetProperty(file, code(b"cfmt"), size_of::<Format>() as u32, (&raw const reader.format).cast()) == 0, "no decoder");
            Ok(reader)
        }
    }

    impl Source for Reader {
        fn next(&mut self, samples: &mut Vec<f32>) -> Result<Option<(u32, usize)>> {
            const FRAMES: u32 = 8192;
            let channels = self.format.channels;
            samples.clear();
            samples.resize((FRAMES * channels) as usize, 0.0);
            let mut frames = FRAMES;
            let mut buffers = Buffers { count: 1, first: Buffer { channels, bytes: FRAMES * channels * 4, data: samples.as_mut_ptr().cast() } };
            // SAFETY: the buffer is as large as it says, and lives as long as the call.
            ensure!(unsafe { ExtAudioFileRead(self.file, &mut frames, &mut buffers) } == 0, "damaged");
            samples.truncate((frames * channels) as usize);
            Ok((frames > 0).then_some((self.format.rate as u32, channels as usize)))
        }

        fn duration(&self) -> Option<f64> {
            (self.frames > 0).then(|| self.frames as f64 / self.format.rate)
        }
    }

    impl Drop for Reader {
        fn drop(&mut self) {
            // SAFETY: opened once, closed once.
            unsafe { ExtAudioFileDispose(self.file) };
        }
    }
}

/// Windows' own decoders, for what symphonia cannot read.
#[cfg(windows)]
mod media_foundation {
    use super::Source;
    use anyhow::{Context, Result, bail};
    use std::path::Path;
    use std::sync::OnceLock;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    use windows::core::{HRESULT, HSTRING, PCWSTR, s, w};

    const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

    type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
    type CreateMediaType = unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT;
    type CreateReader = unsafe extern "system" fn(PCWSTR, *mut std::ffi::c_void, *mut Option<IMFSourceReader>) -> HRESULT;

    /// Looked up when first needed, not linked: Windows N comes without Media Foundation, and a program that links it does not
    /// even start there. Started once and left running; the process ends it anyway.
    fn functions() -> Option<(CreateMediaType, CreateReader)> {
        static FOUND: OnceLock<Option<(CreateMediaType, CreateReader)>> = OnceLock::new();
        *FOUND.get_or_init(|| unsafe {
            let platform = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let reader = LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let startup: Startup = std::mem::transmute(GetProcAddress(platform, s!("MFStartup"))?);
            startup(MF_VERSION, MFSTARTUP_NOSOCKET).is_ok().then_some(())?;
            Some((
                std::mem::transmute::<_, CreateMediaType>(GetProcAddress(platform, s!("MFCreateMediaType"))?),
                std::mem::transmute::<_, CreateReader>(GetProcAddress(reader, s!("MFCreateSourceReaderFromURL"))?),
            ))
        })
    }

    /// Whether this is a Windows N without the Media Feature Pack.
    pub fn missing() -> bool {
        functions().is_none()
    }

    pub struct MediaFoundation {
        reader: IMFSourceReader,
        rate: u32,
        channels: usize,
        duration: Option<f64>,
    }

    pub fn open(path: &Path) -> Result<MediaFoundation> {
        unsafe {
            // Media Foundation needs COM on this thread; if it is already set up (in any mode) that is fine too.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Some((create_media_type, create_reader)) = functions() else { bail!("Windows has no Media Foundation") };
            let (url, mut reader) = (HSTRING::from(path), None);
            create_reader(PCWSTR(url.as_ptr()), std::ptr::null_mut(), &mut reader).ok()?;
            let reader = reader.context("no reader")?;
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            reader.SetStreamSelection(AUDIO, true)?;
            // Ask for float PCM at the file's own rate and channels; mixing down and resampling stay ours.
            let mut wanted = None;
            create_media_type(&mut wanted).ok()?;
            let wanted = wanted.context("no media type")?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            wanted.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            reader.SetCurrentMediaType(AUDIO, None, &wanted)?;
            let actual = reader.GetCurrentMediaType(AUDIO)?;
            let rate = actual.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
            let channels = actual.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? as usize;
            // In 100 ns units, as a VT_UI8 that owns no memory.
            let duration = reader
                .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
                .ok()
                .map(|v| v.Anonymous.Anonymous.Anonymous.uhVal as f64 / 1e7);
            Ok(MediaFoundation { reader, rate, channels, duration })
        }
    }

    impl Source for MediaFoundation {
        fn next(&mut self, samples: &mut Vec<f32>) -> Result<Option<(u32, usize)>> {
            loop {
                let (mut flags, mut sample) = (0u32, None);
                unsafe { self.reader.ReadSample(AUDIO, 0, None, Some(&mut flags), None, Some(&mut sample))? };
                if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                    bail!("Media Foundation could not read on");
                }
                if let Some(sample) = sample {
                    unsafe {
                        let buffer = sample.ConvertToContiguousBuffer()?;
                        let (mut data, mut len) = (std::ptr::null_mut(), 0u32);
                        buffer.Lock(&mut data, None, Some(&mut len))?;
                        let bytes = std::slice::from_raw_parts(data, len as usize);
                        samples.clear();
                        samples.extend(bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
                        buffer.Unlock()?;
                    }
                    if !samples.is_empty() {
                        return Ok(Some((self.rate, self.channels)));
                    }
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(None);
                }
            }
        }

        fn duration(&self) -> Option<f64> {
            self.duration
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watched_folder_gives_only_new_settled_audio_once() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, state) = (dir.path().join("in"), dir.path().join("watched.json"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("old.m4a"), b"old").unwrap();
        let mut w = Watched::open(&folder, &state);
        assert!(w.take_new(std::time::Duration::ZERO).is_empty(), "what was there when the folder was chosen is not new");

        std::fs::write(folder.join("new.mp3"), b"new").unwrap();
        std::fs::write(folder.join("notes.txt"), b"not audio").unwrap();
        assert!(w.take_new(std::time::Duration::from_secs(60)).is_empty(), "a file still being written waits");
        assert_eq!(w.take_new(std::time::Duration::ZERO), vec![folder.join("new.mp3")]);
        assert!(w.take_new(std::time::Duration::ZERO).is_empty(), "once only");

        // The app ended before the job did: the next start takes the file up again.
        let mut restarted = Watched::open(&folder, &state);
        assert_eq!(restarted.take_new(std::time::Duration::ZERO), vec![folder.join("new.mp3")]);
        restarted.finished(&folder.join("new.mp3"));

        // The done list survives a restart; a recording saved again under the same name counts again.
        let mut again = Watched::open(&folder, &state);
        assert!(again.take_new(std::time::Duration::ZERO).is_empty());
        std::fs::write(folder.join("new.mp3"), b"a longer recording").unwrap();
        assert_eq!(again.take_new(std::time::Duration::ZERO), vec![folder.join("new.mp3")]);
    }

    #[test]
    fn a_watched_file_waits_for_its_folder_and_gets_three_chances() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, away, state) = (dir.path().join("in"), dir.path().join("away"), dir.path().join("watched.json"));
        std::fs::create_dir_all(&folder).unwrap();
        let mut w = Watched::open(&folder, &state);
        let file = folder.join("new.mp3");
        std::fs::write(&file, b"new").unwrap();
        let new = |w: &mut Watched| w.take_new(std::time::Duration::ZERO).len();
        assert_eq!(new(&mut w), 1);
        // The network drive goes while the file waits its turn, and comes back.
        std::fs::rename(&folder, &away).unwrap();
        assert!(!w.failed(&file) && new(&mut w) == 0);
        std::fs::rename(&away, &folder).unwrap();
        assert_eq!(new(&mut w), 1);
        // It is there and still fails: not again before the next start, and not at every start for ever.
        for start in 1..=3 {
            assert!(w.failed(&file) && new(&mut w) == 0);
            w = Watched::open(&folder, &state);
            assert_eq!(new(&mut w), usize::from(start < 3), "start {start}");
        }
    }

    #[test]
    fn a_file_that_is_gone_or_empty_is_not_called_damaged() {
        let _english = crate::i18n::test_language(false);
        let (file, wav) = (temp("gone.mp3"), temp("gone-out.wav"));
        let _ = std::fs::remove_file(&file);
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(convert(&file, &wav).unwrap_err().to_string(), format!("“{name}” is no longer there. Was it moved or deleted?"));
        std::fs::write(&file, b"").unwrap();
        assert_eq!(convert(&file, &wav).unwrap_err().to_string(), format!("“{name}” is empty."));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn half_a_file_says_that_it_is_incomplete() {
        let _english = crate::i18n::test_language(false);
        let (file, wav) = (temp("whole.wav"), temp("whole-out.wav"));
        tone_wav(&file, 16_000, 1, 16, false, 60.0);
        let seconds = convert(&file, &wav).unwrap();
        assert_eq!(cut_short(&file, seconds), None);

        let bytes = std::fs::read(&file).unwrap();
        std::fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
        let seconds = convert(&file, &wav).unwrap();
        assert_eq!(cut_short(&file, seconds).unwrap(), "This file is incomplete: it should be 1:00 long but stops after 0:30.");
        let _ = (std::fs::remove_file(&file), std::fs::remove_file(&wav));
    }

    #[test]
    fn an_mp3_that_does_not_say_its_length_is_known() {
        let file = temp("rate.mp3");
        // A tag of 300 bytes in front, as files with a title have it.
        let with = |mark: &[u8]| [&b"ID3\x04\0\0\0\0\x02\x2C"[..], &[0; 300], &[0xFF, 0xFB, 0x90, 0x64], &[0; 32], mark, &[0; 400]].concat();
        for (mark, guess) in [(&b"Xing"[..], false), (b"Info", false), (b"VBRI", false), (b"\0\0\0\0", true)] {
            std::fs::write(&file, with(mark)).unwrap();
            assert_eq!(length_is_a_guess(&file), guess, "{mark:?}");
        }
        std::fs::remove_file(&file).unwrap();
        assert!(!length_is_a_guess(Path::new("no.wav")));
    }

    #[test]
    fn a_video_without_sound_is_not_called_damaged() {
        let say = |cause: &str| unreadable(Path::new("C:/x/Demo.mp4"), anyhow!(cause.to_string())).to_string();
        assert!(["“Demo.mp4” has no sound.", "„Demo.mp4“ hat keinen Ton."].contains(&say("no audio track").as_str()));
        assert!(say("unsupported codec").contains("MP3"));
    }

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("nf-audio-{}-{name}", std::process::id()))
    }

    /// A 440 Hz tone as a WAV of any layout, written by hound (24-bit, float and 5.1 included).
    fn tone_wav(path: &Path, rate: u32, channels: u16, bits: u16, float: bool, seconds: f32) {
        let format = if float { hound::SampleFormat::Float } else { hound::SampleFormat::Int };
        let spec = hound::WavSpec { channels, sample_rate: rate, bits_per_sample: bits, sample_format: format };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..(rate as f32 * seconds) as usize {
            let v = (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
            for _ in 0..channels {
                if float {
                    w.write_sample(v).unwrap();
                } else {
                    w.write_sample((v * ((1i64 << (bits - 1)) - 1) as f32) as i32).unwrap();
                }
            }
        }
        w.finalize().unwrap();
    }

    #[test]
    fn wav_layouts_decode_to_sixteen_khz_mono() {
        for (rate, channels, bits, float) in [(48_000, 2, 24, false), (44_100, 6, 32, true), (8_000, 1, 16, false), (16_000, 1, 8, false)] {
            let path = temp(&format!("{rate}-{channels}-{bits}.wav"));
            tone_wav(&path, rate, channels, bits, float, 1.5);
            let samples = decode(&path).unwrap();
            assert_eq!(samples.len(), 24_000, "{rate} Hz, {channels} ch, {bits} bit");
            let peak = samples[2_000..22_000].iter().fold(0f32, |m, s| m.max(s.abs()));
            assert!((peak - 0.5).abs() < 0.03, "{rate} Hz, {channels} ch, {bits} bit: peak {peak}");
            assert!((duration(&path).unwrap() - 1.5).abs() < 0.001);
            std::fs::remove_file(&path).unwrap();
        }
    }

    /// Two people taking turns, five seconds each: `far` is how loud each is on the other's side.
    fn talk_wav(path: &Path, seconds: usize, far: f32) {
        let spec = hound::WavSpec { channels: 2, sample_rate: 8_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..seconds * 8_000 {
            let v = (i as f32 * 300.0 * std::f32::consts::TAU / 8_000.0).sin() * 0.3;
            let (left, right) = if i / 40_000 % 2 == 0 { (v, v * far) } else { (v * far, v) };
            w.write_sample(to_i16(left)).unwrap();
            w.write_sample(to_i16(right)).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn two_sides_of_a_talk_are_known_from_ordinary_stereo() {
        let (path, side) = (temp("sides.wav"), temp("side.wav"));
        // Each on a side of their own; a room heard by two microphones; the same sound twice, longer than the first look.
        for (seconds, far, apart) in [(60, 0.05, true), (60, 0.6, false), (200, 1.0, false)] {
            talk_wav(&path, seconds, far);
            assert_eq!(two_sides(&path).unwrap(), apart, "{far} on the other side");
        }
        // One side that says nothing is no talk between two.
        talk_wav(&path, 5, 0.05);
        assert!(!two_sides(&path).unwrap());
        tone_wav(&path, 16_000, 1, 16, false, 1.0);
        assert!(!two_sides(&path).unwrap());

        talk_wav(&path, 10, 0.0);
        convert_channel(&path, Some(1), &side).unwrap();
        let samples = decode(&side).unwrap();
        let peak = |from: usize| samples[from..from + 32_000].iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!(peak(8_000) < 0.001 && peak(100_000) > 0.25, "the right side speaks second");
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&side).unwrap();
    }

    #[test]
    fn writes_a_sixteen_bit_mono_wav() {
        let (src, out) = (temp("src.wav"), temp("out.wav"));
        tone_wav(&src, 48_000, 2, 16, false, 2.0);
        let seconds = convert(&src, &out).unwrap();
        assert!((seconds - 2.0).abs() < 0.001, "{seconds}");
        let mut r = hound::WavReader::open(&out).unwrap();
        assert_eq!(r.spec(), hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int });
        let samples: Vec<i16> = r.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(samples.len(), 32_000);
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!((peak as i32 - 16_384).abs() < 600, "{peak}");
        assert_eq!((to_i16(1.5), to_i16(-2.0), to_i16(0.0)), (i16::MAX, -i16::MAX, 0));
        std::fs::remove_file(&src).unwrap();
        std::fs::remove_file(&out).unwrap();
    }

    #[test]
    fn garbage_fails_fast_with_a_clear_message() {
        let (garbage, out) = (temp("Call with Bob.mp3"), temp("garbage-out.wav"));
        let mut x = 7u32;
        let bytes: Vec<u8> = (0..200_000).map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        }).collect();
        std::fs::write(&garbage, bytes).unwrap();
        let started = std::time::Instant::now();
        let error = convert(&garbage, &out).unwrap_err();
        // A moment on any computer; a busy one that loads Windows' decoders for the first time took five seconds.
        assert!(started.elapsed().as_secs() < 30, "took {:?}", started.elapsed());
        // The file is named for the person (in either language, the i18n tests switch it meanwhile).
        assert!(error.to_string().contains("Call with Bob.mp3"), "{error}");
        assert!(format!("{error:#}").len() > error.to_string().len(), "the cause is lost: {error:#}");
        assert!(!out.exists(), "left a half-written WAV behind");
        std::fs::write(&garbage, b"").unwrap();
        assert!(duration(&garbage).is_err());
        std::fs::remove_file(&garbage).unwrap();
    }

    #[test]
    fn folders_expand_to_their_audio_files_in_name_order() {
        let dir = temp("folder");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["b.MP3", "a.opus", "notes.txt", "sub/c.wav"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let loose = PathBuf::from("elsewhere/readme.txt");
        assert_eq!(expand([dir.clone(), loose.clone()]), vec![dir.join("a.opus"), dir.join("b.MP3"), loose]);
        assert!(is_supported(Path::new("x.WebM")) && !is_supported(Path::new("x.txt")) && !is_supported(Path::new("mp3")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
