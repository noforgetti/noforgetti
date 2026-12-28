//! The only WAV file the recorder writes: 16 kHz, mono, 16-bit.
//!
//! Written by hand instead of with `hound` for one reason: a crash must cost seconds, not the call. The
//! sizes in a WAV header normally appear only on close, so a killed app leaves a file players call empty.
//! Here the header is rewritten every few seconds, and `repair` can rebuild it from the file length alone
//! when even that did not happen.

use super::RATE;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const HEADER: u64 = 44;

fn header(data_len: u32) -> [u8; HEADER as usize] {
    let mut h = [0u8; HEADER as usize];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data_len).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
    h[24..28].copy_from_slice(&RATE.to_le_bytes());
    h[28..32].copy_from_slice(&(RATE * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_len.to_le_bytes());
    h
}

/// Others may read the file while it is written, but not write or delete it: a second Noforgetti that finds the
/// recording must not take it for one that was left behind.
fn open_own(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1).open(path) // FILE_SHARE_READ
    }
    #[cfg(not(windows))]
    {
        let file = options.open(path)?;
        // Held until the file is closed. A drive that knows no locks goes without. A program that is just being started
        // has everything of ours open for an instant: so not at the first refusal.
        for _ in 0..10 {
            if !matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
                return Ok(file);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err(io::Error::new(io::ErrorKind::ResourceBusy, "another program writes this recording"))
    }
}

pub struct WavWriter {
    file: File,
    /// Bytes of audio so far.
    data: u64,
    /// Samples a full disk refused: written as silence before the next ones, so what follows keeps its time.
    owed: u64,
}

impl WavWriter {
    pub fn create(path: &Path) -> io::Result<Self> {
        // Emptied only once it is ours.
        let mut file = open_own(OpenOptions::new().write(true).create(true).truncate(false), path)?;
        file.set_len(0)?;
        file.write_all(&header(0))?;
        Ok(Self { file, data: 0, owed: 0 })
    }

    /// Continues a file after `repair`, to append silence to the shorter of two recovered tracks.
    pub fn open_existing(path: &Path) -> io::Result<Self> {
        let mut file = open_own(OpenOptions::new().read(true).write(true), path)?;
        let data = file.metadata()?.len().saturating_sub(HEADER);
        file.seek(SeekFrom::End(0))?;
        Ok(Self { file, data, owed: 0 })
    }

    pub fn samples(&self) -> u64 {
        self.data / 2
    }

    /// Always at the end of the audio: a write or a header update that failed half-way leaves the file
    /// position anywhere, and the next block must neither overwrite the header nor leave a gap.
    pub fn append(&mut self, samples: &[i16]) -> io::Result<()> {
        let written = self.write_owed().and_then(|()| {
            let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
            self.file.seek(SeekFrom::Start(HEADER + self.data))?;
            self.file.write_all(&bytes)?;
            self.data += bytes.len() as u64;
            Ok(())
        });
        if written.is_err() {
            self.owed += samples.len() as u64;
        }
        written
    }

    fn write_owed(&mut self) -> io::Result<()> {
        const CHUNK: u64 = 1 << 16;
        while self.owed > 0 {
            let n = self.owed.min(CHUNK);
            self.file.seek(SeekFrom::Start(HEADER + self.data))?;
            self.file.write_all(&vec![0u8; n as usize * 2])?;
            self.data += n * 2;
            self.owed -= n;
        }
        Ok(())
    }

    /// Writes the sizes into the header and forces the data to disk: what is on disk now survives a crash.
    pub fn flush_header(&mut self) -> io::Result<()> {
        let len = self.data.min(u32::MAX as u64 - 36) as u32;
        self.file.seek(SeekFrom::Start(4))?;
        self.file.write_all(&(36 + len).to_le_bytes())?;
        self.file.seek(SeekFrom::Start(40))?;
        self.file.write_all(&len.to_le_bytes())?;
        self.file.seek(SeekFrom::Start(HEADER + self.data))?;
        self.file.sync_data()
    }

    pub fn finalize(mut self) -> io::Result<()> {
        self.flush_header()
    }
}

/// Makes a recording file whose header is stale (or missing) valid again, trusting the file length.
/// Returns the number of samples. An odd trailing byte (cut off mid-sample) is dropped; a file that is
/// not one of ours at all is an error and stays untouched.
pub fn repair(path: &Path) -> io::Result<u64> {
    let mut file = open_own(OpenOptions::new().read(true).write(true), path)?;
    let len = file.metadata()?.len();
    if len < HEADER {
        // Crashed before the first header was written; an empty track is better than none.
        drop(file);
        WavWriter::create(path)?.finalize()?;
        return Ok(0);
    }
    let mut head = [0u8; HEADER as usize];
    file.read_exact(&mut head)?;
    // Everything but the two sizes must be what `header` writes.
    let expected = header(0);
    // After a power cut the start of a file can be nothing but zeros while the sound behind it is there.
    let wiped = head.iter().all(|&b| b == 0);
    if !wiped && (head[0..4] != expected[0..4] || head[8..36] != expected[8..36] || head[36..40] != expected[36..40]) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a Noforgetti recording track"));
    }
    let data = (len - HEADER) & !1;
    if data + HEADER != len {
        file.set_len(data + HEADER)?;
    }
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&header(data.min(u32::MAX as u64 - 36) as u32))?;
    file.sync_data()?;
    Ok(data / 2)
}

/// Reads what a writer has appended so far, for the live view. It goes by the file length, not by the
/// header, which is only updated every few seconds.
pub struct Tail {
    file: File,
    read: u64,
}

impl Tail {
    pub fn open(path: &Path) -> io::Result<Self> {
        Ok(Self { file: File::open(path)?, read: 0 })
    }

    /// New samples since the last call, at most `most`, as floats in -1..1 at 16 kHz: the same numbers the finished file
    /// is read as.
    pub fn read_new(&mut self, most: usize) -> io::Result<Vec<f32>> {
        let len = self.file.metadata()?.len().saturating_sub(HEADER);
        let n = (((len - self.read.min(len)) & !1) as usize).min(most * 2);
        if n == 0 {
            return Ok(Vec::new());
        }
        let mut bytes = vec![0u8; n];
        self.file.seek(SeekFrom::Start(HEADER + self.read))?;
        self.file.read_exact(&mut bytes)?;
        self.read += n as u64;
        Ok(bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / i16::MAX as f32).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nf-wav-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("t.wav")
    }

    fn samples(path: &Path) -> Vec<i16> {
        hound::WavReader::open(path).unwrap().samples::<i16>().map(Result::unwrap).collect()
    }

    #[test]
    fn finished_file_reads_back() {
        let p = temp("ok");
        let mut w = WavWriter::create(&p).unwrap();
        w.append(&[1, -2, 3]).unwrap();
        w.finalize().unwrap();
        assert_eq!(samples(&p), vec![1, -2, 3]);
    }

    #[test]
    fn audio_a_full_disk_refused_comes_back_as_silence_in_place() {
        let p = temp("owed");
        let mut w = WavWriter::create(&p).unwrap();
        w.append(&[1, 2]).unwrap();
        // The disk refused two samples, and a header update left the position at the start of the file.
        w.owed = 2;
        w.file.seek(SeekFrom::Start(0)).unwrap();
        w.append(&[3]).unwrap();
        w.finalize().unwrap();
        assert_eq!(samples(&p), vec![1, 2, 0, 0, 3]);
    }

    #[test]
    fn stale_header_is_repaired_from_the_file_length() {
        // A crash: audio written, header still saying "empty", last sample cut in half.
        let p = temp("stale");
        let mut w = WavWriter::create(&p).unwrap();
        w.append(&(0..1000).collect::<Vec<i16>>()).unwrap();
        w.flush_header().unwrap();
        w.append(&(1000..2000).collect::<Vec<i16>>()).unwrap();
        drop(w); // no finalize
        let len = std::fs::metadata(&p).unwrap().len();
        OpenOptions::new().write(true).open(&p).unwrap().set_len(len - 1).unwrap();
        assert_eq!(hound::WavReader::open(&p).unwrap().duration(), 1000, "header is stale");

        assert_eq!(repair(&p).unwrap(), 1999);
        let all = samples(&p);
        assert_eq!(all.len(), 1999);
        assert_eq!(all[1998], 1998);
    }

    #[test]
    fn missing_or_foreign_files() {
        let p = temp("short");
        std::fs::write(&p, b"RIFF").unwrap();
        assert_eq!(repair(&p).unwrap(), 0);
        assert_eq!(samples(&p).len(), 0);
        std::fs::write(&p, vec![7u8; 100]).unwrap();
        assert!(repair(&p).is_err());
    }

    #[test]
    fn tail_follows_a_growing_file() {
        let p = temp("tail");
        let mut w = WavWriter::create(&p).unwrap();
        let mut t = Tail::open(&p).unwrap();
        assert!(t.read_new(100).unwrap().is_empty());
        w.append(&[16384, -16384]).unwrap();
        // In pieces when much has come in, and the same numbers as from the finished file.
        let half = 16384.0 / i16::MAX as f32;
        assert_eq!(t.read_new(1).unwrap(), vec![half]);
        assert_eq!(t.read_new(100).unwrap(), vec![-half]);
        w.append(&[0]).unwrap();
        assert_eq!(t.read_new(100).unwrap(), vec![0.0]);
        assert!(t.read_new(100).unwrap().is_empty());
    }
}
