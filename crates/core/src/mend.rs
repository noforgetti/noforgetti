//! Mends a model file after its download. The published int8 encoder of Parakeet Ultra rounds 29 convolutions so
//! coarsely that words go missing or come out wrong. The correct weights for them are 1.2 MB, so the app carries
//! those and puts them into the publisher's file, instead of offering a second copy of 650 MB somewhere.

use crate::download;
use crate::models::ModelFile;
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// What the publisher's file is, and what turns it into the `ModelFile` with the same path.
struct Mend {
    path: &'static str,
    sha256: &'static str,
    size: u64,
    /// Deflated: a count, then per step where to copy from (u64), how much (u64) and how many new bytes follow (u32),
    /// then all new bytes. Little endian.
    steps: &'static [u8],
}

static MENDS: &[Mend] = &[Mend {
    path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/encoder.int8.onnx",
    sha256: "b43072e1b721f18a3df03fcfeb763ff7c4debdf29843598a3aba2f703e2780a3",
    size: 652_282_345,
    steps: include_bytes!("../models/parakeet-ultra-encoder.mend"),
}];

/// Downloads a model file, and mends it if it needs that. The publisher's file already in its place (a models folder
/// filled by hand) is mended without a download.
pub fn fetch(file: &ModelFile, progress: impl FnMut(download::Progress), cancel: &std::sync::atomic::AtomicBool) -> Result<()> {
    fetch_into(&crate::paths::models_dir(), file, progress, cancel)
}

/// The same into another models folder.
pub fn fetch_into(models: &Path, file: &ModelFile, progress: impl FnMut(download::Progress), cancel: &std::sync::atomic::AtomicBool) -> Result<()> {
    let dest = models.join(file.path);
    let Some(mend) = MENDS.iter().find(|m| m.path == file.path) else {
        return download::download(file.url, &dest, Some(file.sha256), Some(file.size), progress, cancel);
    };
    let gate = download::gate(&dest);
    let _held = gate.lock().unwrap_or_else(|e| e.into_inner());
    if fs::metadata(&dest).is_ok_and(|m| m.len() == file.size) {
        return Ok(());
    }
    let published = download::with_suffix(&dest, ".published");
    if fs::metadata(&dest).is_ok_and(|m| m.len() == mend.size) {
        download::rename(&dest, &published)?;
    }
    download::download(file.url, &published, Some(mend.sha256), Some(mend.size), progress, cancel)?;
    let mended = apply(mend.steps, &published, &dest, file.sha256);
    let _ = fs::remove_file(&published); // a damaged one must not be used again
    mended
}

/// The size of the publisher's file, when `path` is one that gets mended.
pub(crate) fn published_size(path: &str) -> Option<u64> {
    MENDS.iter().find(|m| m.path == path).map(|m| m.size)
}

/// Makes the file at `dest` from the publisher's, which lies in `published` and stays there.
pub(crate) fn from_published(published: &Path, dest: &Path, path: &str, sha256: &str) -> Result<()> {
    let mend = MENDS.iter().find(|m| m.path == path).ok_or_else(|| anyhow::anyhow!("{path} is not mended"))?;
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir)?;
    }
    apply(mend.steps, published, dest, sha256)
}

fn apply(steps: &[u8], from: &Path, to: &Path, sha256: &str) -> Result<()> {
    let part = download::part_path(to);
    let done = put_together(steps, from, &part, sha256).and_then(|()| Ok(download::rename(&part, to)?));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

fn put_together(steps: &[u8], from: &Path, part: &Path, sha256: &str) -> Result<()> {
    let mut all = Vec::new();
    flate2::read::ZlibDecoder::new(steps).read_to_end(&mut all)?;
    let count = u32::from_le_bytes(all[..4].try_into()?) as usize;
    let (list, mut new) = all[4..].split_at(count * 20);
    let mut old = File::open(from)?;
    let mut out = Both(io::BufWriter::with_capacity(1 << 20, File::create(part)?), Sha256::new());
    for step in list.chunks_exact(20) {
        let number = |at: usize| u64::from_le_bytes(step[at..at + 8].try_into().unwrap());
        let (start, length, put) = (number(0), number(8), u32::from_le_bytes(step[16..].try_into()?) as usize);
        old.seek(SeekFrom::Start(start))?;
        ensure!(io::copy(&mut (&mut old).take(length), &mut out)? == length, "the file is too short");
        let (piece, rest) = new.split_at(put);
        out.write_all(piece)?;
        new = rest;
    }
    out.flush()?;
    let hash: String = out.1.finalize().iter().map(|b| format!("{b:02x}")).collect();
    ensure!(hash.eq_ignore_ascii_case(sha256), download::not_expected());
    Ok(())
}

/// Writes to a file and hashes what it writes.
struct Both(io::BufWriter<File>, Sha256);

impl Write for Both {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.0.write(bytes)?;
        self.1.update(&bytes[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn pieces_of_the_old_file_and_new_bytes_make_the_new_one() {
        let dir = std::env::temp_dir().join(format!("nf-mend-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (old, new) = (dir.join("old"), dir.join("new"));
        fs::write(&old, b"0123456789").unwrap();
        let mut plain = 2u32.to_le_bytes().to_vec();
        for (from, length, put) in [(0u64, 3u64, 2u32), (7, 3, 0)] {
            plain.extend([&from.to_le_bytes()[..], &length.to_le_bytes(), &put.to_le_bytes()].concat());
        }
        plain.extend(b"ab");
        let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        packed.write_all(&plain).unwrap();
        let steps = packed.finish().unwrap();
        apply(&steps, &old, &new, &hex(b"012ab789")).unwrap();
        assert_eq!(fs::read(&new).unwrap(), b"012ab789");
        fs::remove_file(&new).unwrap();
        assert!(apply(&steps, &old, &new, &hex(b"else")).is_err());
        assert!(!new.exists() && !download::part_path(&new).exists(), "a wrong result leaves nothing behind");
        fs::write(&old, b"0123").unwrap();
        assert!(apply(&steps, &old, &new, &hex(b"012ab789")).is_err());
        assert!(!download::part_path(&new).exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Needs the publisher's encoder: `NOFORGETTI_TEST_ENCODER=…/encoder.int8.onnx cargo test -p noforgetti-core live_
    /// -- --ignored`. The file is only read.
    #[test]
    #[ignore = "reads the real model file"]
    fn live_the_published_encoder_becomes_the_pinned_one() {
        let mend = &MENDS[0];
        let file = crate::models::SPEECH[0].files.iter().find(|f| f.path == mend.path).unwrap();
        let to = std::env::temp_dir().join(format!("nf-mended-{}.onnx", std::process::id()));
        apply(mend.steps, Path::new(&std::env::var("NOFORGETTI_TEST_ENCODER").unwrap()), &to, file.sha256).unwrap();
        assert_eq!(fs::metadata(&to).unwrap().len(), file.size);
        fs::remove_file(&to).unwrap();
    }
}
