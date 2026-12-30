//! How long the speech models really take on this computer. The choice of a model goes by the graphics chip and the memory
//! (`models::recommended`), and now and then such a guess is wrong: a driver that llama.cpp fails with, a chip that is
//! slower than its name. A model that keeps needing more than half an hour for an hour of call is not recommended any more.

use crate::paths;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Part of the call's length.
const SLOW: f32 = 0.5;

/// Shorter ones say little: loading the model takes most of the time.
const LONG_ENOUGH: f32 = 3.0 * 60.0;

/// So many of the last calls are remembered, and so many have to be slow: a busy computer is slow once.
const KEPT: usize = 5;
const NEEDED: usize = 2;

type Paces = BTreeMap<String, Vec<f32>>;

/// The model that has just turned out to be slow, for the app to say so.
static NEWS: Mutex<Option<String>> = Mutex::new(None);

/// What the file says; it is asked for with every picture of the settings.
static KNOWN: Mutex<Option<Paces>> = Mutex::new(None);

fn file() -> PathBuf {
    paths::data_dir().join("pace.json")
}

fn read(file: &Path) -> Paces {
    std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Remembers that `model` took `seconds` for a call of `length` seconds.
pub fn remember(model: &str, seconds: f32, length: f32) {
    if length >= LONG_ENOUGH {
        let before = slow(model);
        let paces = note_down(&file(), model, seconds / length);
        if !before && slow_in(&paces, model) {
            log::info!("{model} is slow on this computer: {:?} of the call's length", paces.get(model));
            *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = Some(model.to_string());
        }
        *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(paces);
    }
}

/// The model that has turned out to be slow since this was asked last.
pub fn news() -> Option<String> {
    NEWS.lock().unwrap_or_else(|e| e.into_inner()).take()
}

fn note_down(file: &Path, model: &str, pace: f32) -> Paces {
    let mut paces = read(file);
    let last = paces.entry(model.to_string()).or_default();
    last.push((pace * 100.0).round() / 100.0);
    last.drain(..last.len().saturating_sub(KEPT));
    if let Err(e) = serde_json::to_vec(&paces).map_err(anyhow::Error::from).and_then(|json| Ok(std::fs::write(file, json)?)) {
        log::warn!("the pace of {model} was not kept: {e:#}");
    }
    paces
}

/// Whether `model` has turned out to be too slow here. The quickest of the last calls counts: during the others the
/// computer may have been busy, or on battery.
pub fn slow(model: &str) -> bool {
    slow_in(KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| read(&file())), model)
}

fn slow_in(paces: &Paces, model: &str) -> bool {
    paces.get(model).is_some_and(|last| last.len() >= NEEDED && last.iter().all(|pace| *pace > SLOW))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_slow_when_it_never_was_quick() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pace.json");
        let slow = |model: &str| slow_in(&read(&file), model);
        assert!(!slow("cohere"), "never used");
        note_down(&file, "cohere", 1.4);
        assert!(!slow("cohere"), "once may be chance");
        note_down(&file, "cohere", 0.9);
        assert!(slow("cohere"));
        assert!(!slow("cohere-nano"));
        note_down(&file, "cohere", 0.2);
        assert!(!slow("cohere"), "it can do better");
        for _ in 0..KEPT {
            note_down(&file, "cohere", 0.8);
        }
        assert!(slow("cohere"), "a new driver, or an old one again: only the last ones count");
        std::fs::write(&file, "{ broken").unwrap();
        assert!(!slow("cohere"));
        note_down(&file, "cohere", 0.8);
        assert_eq!(read(&file)["cohere"], [0.8]);
    }
}
