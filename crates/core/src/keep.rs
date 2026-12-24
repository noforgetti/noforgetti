//! Kept audio: "Audio behalten" leaves the two tracks of a call on disk for listening again. Raw WAV is about
//! 115 MB per hour and track, so once the note is written each track is packed as FLAC: lossless (the player and
//! "Erneut transkribieren" hear exactly what was recorded), about half the size for speech, pure Rust on every system.
//!
//! Safe by order: the FLAC is written beside the WAV, its length is checked, the note is pointed at it, and only
//! then the WAV goes. A failure or a crash at any point leaves a note whose audio exists.

use crate::{audio_file, note};
use anyhow::{Context as _, Result, bail};
use flacenc::component::{BitRepr, Stream};
use flacenc::error::{SourceError, Verify as _};
use flacenc::source::{Context, Fill, FrameBuf, Source};
use std::fs::File;
use std::io::{BufReader, BufWriter, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

/// Streams a 16-bit WAV into the encoder block by block, so an hour of audio is never held twice in memory.
struct Wav {
    reader: hound::WavReader<BufReader<File>>,
    spec: hound::WavSpec,
}

impl Source for Wav {
    fn channels(&self) -> usize {
        self.spec.channels as usize
    }
    fn bits_per_sample(&self) -> usize {
        16
    }
    fn sample_rate(&self) -> usize {
        self.spec.sample_rate as usize
    }
    fn read_samples<F: Fill>(&mut self, block_size: usize, dest: &mut F) -> Result<usize, SourceError> {
        let want = block_size * self.channels();
        let block: Vec<i32> = self.reader.samples::<i16>().take(want).map(|s| s.map(i32::from)).collect::<Result<_, _>>().map_err(SourceError::from_io_error)?;
        if block.is_empty() {
            return Ok(0);
        }
        dest.fill_interleaved(&block)?;
        Ok(block.len() / self.channels())
    }
}

/// `x.wav` -> `x.flac` next to it (the WAV stays; the caller deletes it once nothing points at it any more).
pub fn compress(wav: &Path) -> Result<PathBuf> {
    let flac = wav.with_extension("flac");
    let part = wav.with_file_name(format!("{}.part.flac", wav.file_stem().unwrap_or_default().to_string_lossy()));
    let packed = pack(wav, &part).and_then(|seconds| {
        // The same check as for any file we did not write ourselves: the length the header claims.
        let got = audio_file::duration(&part)?;
        if (got - seconds).abs() > 1.0 {
            bail!("FLAC is {got:.1} s long, the WAV {seconds:.1} s");
        }
        std::fs::rename(&part, &flac).with_context(|| format!("replace {}", flac.display()))
    });
    if packed.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    packed.map(|()| flac)
}

/// Encodes `wav` into `out`; returns the length in seconds. Each block goes to the disk as soon as it is packed: the
/// library's own way keeps every block until the end, 2 GB for a meeting of five and a half hours.
fn pack(wav: &Path, out: &Path) -> Result<f64> {
    let reader = hound::WavReader::open(wav).with_context(|| format!("open {}", wav.display()))?;
    let spec = reader.spec();
    if spec.bits_per_sample != 16 || spec.sample_format != hound::SampleFormat::Int || !(1..=2).contains(&spec.channels) {
        bail!("only 16-bit PCM is packed");
    }
    let seconds = reader.duration() as f64 / spec.sample_rate as f64;
    let config = flacenc::config::Encoder::default().into_verified().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let (size, channels) = (config.block_size, spec.channels as usize);
    let mut source = Wav { reader, spec };
    // A stream without blocks is the head of the file. It is written twice: now to keep its place, and at the end with
    // what is only known then (length, checksum).
    let mut stream = Stream::new(spec.sample_rate as usize, channels, 16).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    stream.stream_info_mut().set_block_sizes(size, size).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut block = (FrameBuf::with_size(channels, size).map_err(|e| anyhow::anyhow!("{e:?}"))?, Context::new(16, channels));
    let mut file = BufWriter::new(File::create(out).with_context(|| format!("create {}", out.display()))?);
    file.write_all(&bytes(&stream)?)?;
    while source.read_samples(size, &mut block).map_err(|e| anyhow::anyhow!("{e}"))? > 0 {
        let number = block.1.current_frame_number().context("no block")?;
        let frame = flacenc::encode_fixed_size_frame(&config, &block.0, number, stream.stream_info()).map_err(|e| anyhow::anyhow!("{e}"))?;
        stream.stream_info_mut().update_frame_info(&frame);
        file.write_all(&bytes(&frame)?)?;
    }
    let info = stream.stream_info_mut();
    // The encoder counts the short last block in, and then players that follow the format's rules read nothing at all.
    info.set_block_sizes(size, size).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    info.set_md5_digest(&block.1.md5_digest());
    info.set_total_samples(block.1.total_samples());
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&bytes(&stream)?)?;
    file.flush().with_context(|| format!("write {}", out.display()))?;
    Ok(seconds)
}

fn bytes(part: &impl BitRepr) -> Result<Vec<u8>> {
    let mut sink = flacenc::bitsink::ByteSink::new();
    part.write(&mut sink).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok(sink.as_slice().to_vec())
}

/// After a call's note is written: packs `mic.wav` and `system.wav` in `dir`, points the note at the FLAC
/// files and deletes the WAVs. A track that cannot be packed stays a WAV; the note says where each one is.
pub fn compress_call(dir: &Path, note_path: &Path) {
    for name in ["mic", "system"] {
        let wav = dir.join(format!("{name}.wav"));
        if !wav.is_file() {
            continue;
        }
        let flac = match compress(&wav) {
            Ok(flac) => flac,
            Err(e) => {
                log::warn!("kept audio stays WAV ({name}): {e:#}");
                continue;
            }
        };
        let (old, new) = (note::yaml(&note::short_path(&wav)), note::yaml(&note::short_path(&flac)));
        let whole = note::yaml(&wav.to_string_lossy());
        // The WAV goes only once the note points at the FLAC: a note that does not list this track (a later part of
        // the call) keeps the file it can reach.
        let pointed = note::update(note_path, |text| text.replace(&old, &new).replace(&whole, &new)).map(|_| note::read(note_path).is_ok_and(|t| t.contains(&new)));
        match pointed {
            Ok(true) => {
                let _ = std::fs::remove_file(&wav);
            }
            Ok(false) => {
                log::warn!("the note does not list this track ({name}); it stays WAV");
                let _ = std::fs::remove_file(&flac);
            }
            Err(e) => {
                log::warn!("the note could not be pointed at the packed audio: {e:#}");
                let _ = std::fs::remove_file(&flac);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of "speech": a sweep with some noise, so the encoder has something to do.
    fn write_wav(path: &Path, seconds: f64) -> Vec<i16> {
        let spec = hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        let samples: Vec<i16> = (0..(seconds * 16_000.0) as usize).map(|i| ((i as f64 * 0.05).sin() * 8000.0 + ((i * 7919) % 200) as f64) as i16).collect();
        samples.iter().for_each(|&s| w.write_sample(s).unwrap());
        w.finalize().unwrap();
        samples
    }

    #[test]
    fn a_track_comes_back_sample_for_sample_from_the_flac() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("mic.wav");
        let samples = write_wav(&wav, 5.3);
        let flac = compress(&wav).unwrap();
        assert!(std::fs::metadata(&flac).unwrap().len() < std::fs::metadata(&wav).unwrap().len() * 3 / 4, "smaller than the WAV");
        assert!(!dir.path().join("mic.part.flac").exists());
        // Smallest and largest block in the header are the same, or a decoder that goes by the format gives up.
        let head = std::fs::read(&flac).unwrap();
        assert_eq!(head[8..10], head[10..12]);
        // The app's own decoder (what the player uses) reads it back unchanged.
        let back = audio_file::decode(&flac).unwrap();
        assert_eq!(back.len(), samples.len());
        for (a, b) in back.iter().zip(&samples) {
            assert!((a * 32767.0 - *b as f32).abs() <= 1.0);
        }
    }

    /// Block by block onto the disk, the file is the one the library builds in memory, byte for byte.
    #[test]
    fn writing_block_by_block_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (wav, out) = (dir.path().join("mic.wav"), dir.path().join("mic.flac"));
        write_wav(&wav, 3.1);
        pack(&wav, &out).unwrap();
        let reader = hound::WavReader::open(&wav).unwrap();
        let spec = reader.spec();
        let config = flacenc::config::Encoder::default().into_verified().unwrap();
        let mut whole = flacenc::encode_with_fixed_block_size(&config, Wav { reader, spec }, config.block_size).unwrap();
        whole.stream_info_mut().set_block_sizes(config.block_size, config.block_size).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), bytes(&whole).unwrap());
    }

    #[test]
    fn the_note_points_at_the_flac_and_the_wav_goes() {
        let dir = tempfile::tempdir().unwrap();
        let call = dir.path().join("100");
        std::fs::create_dir_all(&call).unwrap();
        let (mic, system) = (call.join("mic.wav"), call.join("system.wav"));
        write_wav(&mic, 1.0);
        write_wav(&system, 1.0);
        let note_path = dir.path().join("note.md");
        std::fs::write(&note_path, format!("---\naudio:\n  - {}\n  - {}\n---\n# T\n", note::yaml(&mic.to_string_lossy()), note::yaml(&system.to_string_lossy()))).unwrap();
        compress_call(&call, &note_path);
        let text = std::fs::read_to_string(&note_path).unwrap();
        assert!(text.contains("mic.flac") && text.contains("system.flac") && !text.contains(".wav"), "{text}");
        assert!(call.join("mic.flac").is_file() && call.join("system.flac").is_file());
        assert!(!mic.exists() && !system.exists());
    }

    #[test]
    fn a_broken_wav_stays_and_leaves_no_half_file() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("mic.wav");
        std::fs::write(&wav, b"not a wav").unwrap();
        assert!(compress(&wav).is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
