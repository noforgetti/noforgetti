//! A plain text log in the data folder (`logs/noforgetti.log`), the one place to look when something goes
//! wrong. Never logs transcript text, names from calls or keys. Rotates at 5 MB, keeping one old file.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

struct FileLog(Mutex<Option<File>>);

const MAX: u64 = 5_000_000;

pub fn init() {
    let dir = crate::paths::logs_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("noforgetti.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&path, dir.join("noforgetti.old.log"));
    }
    let file = OpenOptions::new().create(true).append(true).open(&path).ok();
    if log::set_boxed_logger(Box::new(FileLog(Mutex::new(file)))).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

pub fn file() -> std::path::PathBuf {
    crate::paths::logs_dir().join("noforgetti.log")
}

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        // Libraries log a lot at info; keep theirs to warnings.
        m.level() <= log::Level::Warn || m.target().starts_with("noforgetti")
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
        let line = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {:5} {}\n",
            now.year(), now.month() as u8, now.day(), now.hour(), now.minute(), now.second(), r.level(), r.args()
        );
        if let Ok(mut f) = self.0.lock() {
            if let Some(file) = f.as_mut() {
                let _ = file.write_all(line.as_bytes());
            }
        }
        if cfg!(debug_assertions) {
            eprint!("{line}");
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.0.lock() {
            if let Some(file) = f.as_mut() {
                let _ = file.flush();
            }
        }
    }
}
