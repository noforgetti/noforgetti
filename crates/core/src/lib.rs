//! Platform-neutral heart of Noforgetti: recording, transcription, notes.
//!
//! Everything here builds and is tested on Windows and macOS (Linux later). Code that only one
//! system has sits behind `cfg(target_os)` in its own module, so the Windows laptop and the
//! MacBook can work on their parts at the same time without touching each other's files.

pub mod ahead;
pub mod arch;
pub mod audio_file;
pub mod calendar;
#[cfg(target_os = "macos")]
pub mod calendar_mac;
pub mod callnames;
pub mod carry;
mod cancel;
mod cohere;
pub mod config;
#[cfg(target_os = "macos")]
mod coreaudio;
pub mod detect;
pub mod diarize;
pub mod download;
pub mod echo;
pub mod export;
pub mod feedback;
pub mod foreign;
pub mod hardware;
pub mod history;
pub mod http;
pub mod i18n;
pub mod keep;
pub mod license;
mod llama;
pub mod logging;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod mcp;
pub mod mend;
pub mod models;
pub mod names;
pub mod note;
pub mod pace;
pub mod paths;
pub mod pipeline;
pub mod policy;
pub mod project;
pub mod recorder;
pub mod resample;
pub mod retention;
pub mod speakers;
pub mod spoken;
pub mod summary;
pub mod transcribe;
pub mod transcript;
pub mod update;
pub mod vocabulary;
pub mod yogurt;

pub use paths::{data_dir, models_dir};
