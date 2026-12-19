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

#[cfg(test)]
mod tests {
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
