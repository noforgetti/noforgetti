//! Where Noforgetti keeps things. Every location can be moved by an environment variable, so tests and
//! end-to-end runs use a temp folder and never touch real data.

use std::path::PathBuf;

/// App data: settings, logs, models, recordings in progress. `NOFORGETTI_DATA_DIR` moves it.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NOFORGETTI_DATA_DIR").filter(|d| !d.is_empty()) {
        return dir.into();
    }
    #[cfg(windows)]
    return PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Noforgetti");
    #[cfg(target_os = "macos")]
    return home().join("Library/Application Support/Noforgetti");
    #[cfg(all(unix, not(target_os = "macos")))]
    return std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("noforgetti");
}

#[cfg(unix)]
fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Speech and language models. `NOFORGETTI_MODELS_DIR` points elsewhere, e.g. at a shared download on a
/// test machine whose data folder is a fresh temp folder.
pub fn models_dir() -> PathBuf {
    std::env::var_os("NOFORGETTI_MODELS_DIR").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| data_dir().join("models"))
}

/// Models for everyone on this computer, put there by the IT (`--install --all-users --with-models`, or copied).
pub fn computer_models_dir() -> PathBuf {
    machine_dir().join("models")
}

pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

/// Recordings while they run and until they are transcribed (crash recovery looks here).
pub fn recordings_dir() -> PathBuf {
    data_dir().join("recordings")
}

/// The default notes folder: Documents\Noforgetti (macOS ~/Documents/Noforgetti). Under a test data
/// folder it lives inside it, so an end-to-end run never writes into the real documents.
pub fn default_notes_dir() -> PathBuf {
    if std::env::var_os("NOFORGETTI_DATA_DIR").is_some_and(|d| !d.is_empty()) {
        return data_dir().join("notes");
    }
    dirs::document_dir().unwrap_or_else(|| data_dir()).join("Noforgetti")
}

/// A program that belongs to Windows, by its full path: by its name alone, one of the same name beside this app would run.
#[cfg(windows)]
pub fn system32(program: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join(program)
}

/// Settings an organisation places for every user (Windows: ProgramData, macOS: /Library). Read only.
pub fn machine_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NOFORGETTI_MACHINE_DIR").filter(|d| !d.is_empty()) {
        return dir.into();
    }
    #[cfg(windows)]
    return PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into())).join("Noforgetti");
    #[cfg(target_os = "macos")]
    return PathBuf::from("/Library/Application Support/Noforgetti");
    #[cfg(all(unix, not(target_os = "macos")))]
    return PathBuf::from("/etc/noforgetti");
}

/// A small text file as Windows tools write it: UTF-8 with or without a byte order mark, or UTF-16 with one
/// (what Windows PowerShell 5 makes of `Out-File` and `>`). Settings, IT rules and licence files are read so,
/// because an admin who deploys them with a script should not find them silently ignored.
pub fn read_text(path: &std::path::Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    let utf16 = |rest: &[u8], le: bool| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16(&units).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    };
    match bytes.as_slice() {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
        _ => String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
    }
}

/// A text file from anywhere, as [`read_text`] reads it or else in the old Windows encoding for Western Europe: subtitle
/// tools still write it, and without it every "ü" would be lost.
pub fn read_any_text(path: &std::path::Path) -> std::io::Result<String> {
    /// 0x80 to 0x9F, where Windows-1252 differs from Latin-1.
    const OWN: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    read_text(path).or_else(|e| match e.kind() {
        std::io::ErrorKind::InvalidData => Ok(std::fs::read(path)?.iter().map(|&b| if (0x80..0xA0).contains(&b) { OWN.chars().nth(usize::from(b) - 0x80).unwrap_or('?') } else { char::from(b) }).collect()),
        _ => Err(e),
    })
}

/// Whether a file can be made in `dir`: tried, because rights on Windows and network folders cannot be read off.
pub fn writable(dir: &std::path::Path) -> bool {
    let probe = dir.join(format!(".noforgetti-{}.tmp", std::process::id()));
    let ok = std::fs::write(&probe, b"x").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_is_writable_only_when_a_file_fits_in() {
        let dir = tempfile::tempdir().unwrap();
        assert!(super::writable(dir.path()));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "nothing stays behind");
        assert!(!super::writable(&dir.path().join("missing")));
    }

    #[test]
    fn text_in_the_old_windows_encoding_is_read_too() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.srt");
        for (bytes, text) in [(&b"Gr\xFC\xDFe \x80 5 \x84gut\x93 \x9F"[..], "Grüße € 5 „gut“ Ÿ"), ("Grüße".as_bytes(), "Grüße"), (b"\xFF\xFEa\0\xFC\0", "aü")] {
            std::fs::write(&file, bytes).unwrap();
            assert_eq!(super::read_any_text(&file).unwrap(), text);
        }
        assert!(super::read_any_text(&dir.path().join("missing.srt")).is_err());
    }

    #[test]
    fn text_files_from_windows_tools_are_read() {
        let dir = std::env::temp_dir().join(format!("nf-read-text-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("policy.json");
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("{\"a\":\"ü\"}".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for bytes in [b"{\"a\":\"\xC3\xBC\"}".to_vec(), b"\xEF\xBB\xBF{\"a\":\"\xC3\xBC\"}".to_vec(), utf16] {
            std::fs::write(&file, bytes).unwrap();
            assert_eq!(super::read_text(&file).unwrap(), "{\"a\":\"ü\"}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_dir_follows_the_override() {
        // Only this test sets it; the others in this crate do not read it.
        unsafe { std::env::set_var("NOFORGETTI_DATA_DIR", "/tmp/nf-test") };
        assert_eq!(super::data_dir(), std::path::PathBuf::from("/tmp/nf-test"));
        assert_eq!(super::models_dir(), std::path::PathBuf::from("/tmp/nf-test").join("models"));
        assert_eq!(super::default_notes_dir(), std::path::PathBuf::from("/tmp/nf-test").join("notes"));
        unsafe { std::env::remove_var("NOFORGETTI_DATA_DIR") };
    }
}
