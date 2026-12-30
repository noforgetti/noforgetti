//! Brings the models to a computer without internet: packs them into a folder, for a USB stick say, and takes them from
//! one. Every file is known by its size and SHA-256, so it does not matter who carried it or where it lay. The files count
//! as well just as a browser saved them from the publishers' pages: under their own names, all in one folder.
//!
//! The packed folder holds the program and beside it `models`, laid out like the models folder of the app. A program that
//! finds such a folder beside itself was meant for a computer that stays offline.

use crate::download::{self, Progress};
use crate::i18n::t;
use crate::models::{self, ModelFile, SpeechModel};
use crate::summary::local;
use crate::{llama, mend, paths};
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// The folder with the models beside the program.
pub const FOLDER: &str = "models";

/// One file some model needs.
#[derive(Clone, Debug, PartialEq)]
struct Item {
    /// Below the models folder, with `/`.
    path: String,
    url: &'static str,
    sha256: &'static str,
    size: u64,
}

impl From<&ModelFile> for Item {
    fn from(f: &ModelFile) -> Self {
        Self { path: f.path.into(), url: f.url, sha256: f.sha256, size: f.size }
    }
}

impl From<&local::Model> for Item {
    fn from(m: &local::Model) -> Self {
        Self { path: format!("llm/{}", m.file), url: m.url, sha256: m.sha256, size: m.bytes }
    }
}

/// How a file lies in the folder somebody chose.
#[derive(Clone, Debug, PartialEq)]
enum Form {
    /// As the app uses it.
    Ready,
    /// As its publisher has it, to be mended (`mend`).
    Published,
    /// In the archive its publisher packs it in.
    Archive,
}

impl Item {
    fn in_folder(&self, models: &Path) -> bool {
        has_size(&models.join(&self.path), self.size)
    }

    fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// The name a browser saves it under.
    fn name_online(&self) -> &str {
        self.url.rsplit('/').next().unwrap_or(self.url)
    }

    /// Where it lies in one of `places`, and how.
    fn find(&self, places: &[PathBuf]) -> Option<(PathBuf, Form)> {
        let spot = |names: &[&str], size: Option<u64>| {
            let all = places.iter().flat_map(|place| names.iter().map(|name| place.join(name)));
            all.into_iter().find(|p| size.map_or_else(|| p.is_file(), |size| has_size(p, size)))
        };
        let packed = self.url.ends_with(".tar.bz2") && !self.path.ends_with(".tar.bz2");
        spot(&[&self.path, self.name(), if packed { self.name() } else { self.name_online() }], Some(self.size)).map(|p| (p, Form::Ready))
            .or_else(|| spot(&[&self.path, self.name_online()], Some(mend::published_size(&self.path)?)).map(|p| (p, Form::Published)))
            .or_else(|| spot(&[self.name_online()], None).filter(|_| packed).map(|p| (p, Form::Archive)))
    }
}

fn has_size(file: &Path, size: u64) -> bool {
    std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.len() == size)
}

/// The files of a model as links, for a computer that may go online when this one may not.
pub fn links(load: &Load) -> Vec<&'static str> {
    load.sources().iter().map(|(item, _)| item.url).collect()
}

/// Everything this computer can use.
fn catalogue() -> Vec<Item> {
    let speech = models::offered().flat_map(|m| m.files).chain([&models::VOICES.file, &models::EMBEDDING.file]).chain(llama::runtime());
    speech.map(Item::from).chain(local::MODELS.iter().filter(|_| local::supported()).map(Item::from)).collect()
}

// ---- Taking models from a folder -----------------------------------------------------------------------------------

/// The models that lie in a folder somebody chose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    files: Vec<(Item, PathBuf, Form)>,
}

/// Looks for models in `folder`: in it, in the folders in it, and in their `models`, so that the stick itself may be
/// chosen, too, and each model may lie in a folder of its own.
pub fn look(folder: &Path) -> Found {
    let below = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    let mut places = vec![folder.to_path_buf(), folder.join(FOLDER)];
    for dir in below(folder) {
        places.push(dir.join(FOLDER));
        places.push(dir);
    }
    places.extend(below(&folder.join(FOLDER)));
    Found { files: catalogue().into_iter().filter_map(|item| item.find(&places).map(|(path, form)| (item, path, form))).collect() }
}

/// The folder with models beside the program, when it was packed for a computer without internet.
pub fn beside(program: &Path) -> Option<PathBuf> {
    let folder = program.parent()?.join(FOLDER);
    (folder.is_dir() && look(&folder).speech(Path::new("")).next().is_some()).then_some(folder)
}

impl Found {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Bytes still to be copied into `models`.
    pub fn size(&self, models: &Path) -> u64 {
        self.files.iter().filter(|(item, ..)| !item.in_folder(models)).map(|(item, ..)| item.size).sum()
    }

    fn has(&self, item: &Item, models: &Path) -> bool {
        item.in_folder(models) || self.files.iter().any(|(found, ..)| found == item)
    }

    /// The speech models that are whole with what lies in `models` already, what runs them included.
    pub fn speech<'a>(&'a self, models: &'a Path) -> impl Iterator<Item = &'static SpeechModel> + 'a {
        let runs = llama::missing().is_none_or(|zip| self.has(&zip.into(), models));
        models::offered().filter(move |m| m.files.iter().all(|f| self.has(&f.into(), models)) && (runs || m.engine != models::Engine::Cohere))
    }

    /// Copies them into `models`, each one proven right on the way. What is there already stays.
    pub fn bring(&self, models: &Path, mut progress: impl FnMut(Progress), cancel: &AtomicBool) -> Result<()> {
        let total = self.size(models);
        let mut before = 0;
        for (item, from, form) in self.files.iter().filter(|(item, ..)| !item.in_folder(models)) {
            log::info!("taking the model file {} from a folder ({form:?})", item.path);
            let dest = models.join(&item.path);
            let mut report = |done: u64, speed: f64| progress(Progress { done: before + done, total: Some(total), speed });
            report(0, 0.0);
            match form {
                Form::Ready => download::copy(from, &dest, item.sha256, item.size, |p| report(p.done, p.speed), cancel)?,
                Form::Published => {
                    download::check_room(models, item.size)?;
                    mend::from_published(from, &dest, &item.path, item.sha256)?;
                }
                Form::Archive => {
                    download::check_room(models, item.size)?;
                    std::fs::create_dir_all(dest.parent().unwrap_or(models))?;
                    download::take_out(from, &dest, Some(item.sha256))?;
                }
            }
            before += item.size;
        }
        Ok(())
    }
}

/// The speech model to use where nothing can be downloaded: `wanted` if it is there, else the first one that is.
pub fn usable(wanted: &str) -> Option<&'static SpeechModel> {
    Some(models::selected(wanted)).filter(|m| m.installed()).or_else(|| models::offered().find(|m| m.installed()))
}

// ---- Packing ---------------------------------------------------------------------------------------------------------

/// What goes into a folder for another computer of the same kind.
pub struct Load {
    pub speech: Vec<&'static SpeechModel>,
    /// The built-in model for summaries.
    pub summaries: Option<&'static local::Model>,
}

enum Source {
    File(&'static ModelFile),
    Llm(&'static local::Model),
}

impl Load {
    fn sources(&self) -> Vec<(Item, Source)> {
        let runs = self.summaries.is_some() || self.speech.iter().any(|m| m.engine == models::Engine::Cohere);
        let runtimes = llama::to_carry().into_iter().filter(|_| runs);
        let files = self.speech.iter().flat_map(|m| m.files).chain([&models::VOICES.file, &models::EMBEDDING.file]).chain(runtimes);
        files.map(|f| (Item::from(f), Source::File(f))).chain(self.summaries.map(|m| (Item::from(m), Source::Llm(m)))).collect()
    }

    /// Bytes of all models together.
    pub fn size(&self) -> u64 {
        self.sources().iter().map(|(item, _)| item.size).sum()
    }

    /// What of it has to be downloaded, because it is not on this computer.
    pub fn missing(&self) -> u64 {
        self.sources().iter().filter(|(item, _)| !here(item).is_file()).map(|(item, _)| item.size).sum()
    }

    /// Puts the models into `models`: copies those on this computer and downloads the others.
    pub fn pack(&self, models: &Path, mut progress: impl FnMut(Progress), cancel: &AtomicBool) -> Result<()> {
        let sources: Vec<_> = self.sources().into_iter().filter(|(item, _)| !item.in_folder(models)).collect();
        let total: u64 = sources.iter().map(|(item, _)| item.size).sum();
        download::check_room(models, total)?;
        let mut before = 0;
        for (item, source) in sources {
            let mut report = |p: Progress| progress(Progress { done: before + p.done.min(item.size), total: Some(total), speed: p.speed });
            let (here, dest) = (here(&item), models.join(&item.path));
            let copied = here.is_file().then(|| download::copy(&here, &dest, item.sha256, item.size, &mut report, cancel));
            if let Some(Err(e)) = &copied {
                log::warn!("{} not copied: {e:#}", item.path);
                if item.size > FAT32 && refused(e) {
                    return Err(too_large(&item));
                }
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    anyhow::bail!(t("Cancelled.", "Abgebrochen."));
                }
            }
            // One that turns out damaged here is downloaded instead.
            if !matches!(copied, Some(Ok(()))) {
                match source {
                    Source::File(f) => mend::fetch_into(models, f, &mut report, cancel),
                    Source::Llm(m) => download::download(m.url, &dest, Some(m.sha256), Some(m.bytes), &mut report, cancel),
                }
                .map_err(|e| if item.size > FAT32 && refused(&e) { too_large(&item) } else { e })?;
            }
            before += item.size;
        }
        Ok(())
    }
}

/// The largest file a stick in the old format takes. There was room for it, so a refusal comes from that.
const FAT32: u64 = u32::MAX as u64;

fn refused(e: &anyhow::Error) -> bool {
    use std::io::ErrorKind::{FileTooLarge, StorageFull, WriteZero};
    e.chain().filter_map(|e| e.downcast_ref::<std::io::Error>()).any(|e| matches!(e.kind(), FileTooLarge | StorageFull | WriteZero))
}

fn too_large(item: &Item) -> anyhow::Error {
    anyhow::anyhow!(t(
        "This stick takes no file larger than 4 GB, and the model for summaries has {}. Format the stick as exFAT, or pack without summaries.",
        "Dieser Stick nimmt keine Datei über 4 GB an, und das Modell für Zusammenfassungen hat {}. Formatier den Stick als exFAT oder pack ohne Zusammenfassungen.",
    ).replace("{}", &crate::i18n::size(item.size)))
}

fn here(item: &Item) -> PathBuf {
    models::locate(&item.path, item.size)
}

// ---- A folder to take them from later --------------------------------------------------------------------------------

fn note() -> PathBuf {
    paths::data_dir().join("models-from.txt")
}

/// The installer leaves word where the models lie: the installed program no longer stands beside them.
pub fn remember(folder: &Path) {
    let write = || std::fs::create_dir_all(paths::data_dir()).and_then(|()| std::fs::write(note(), folder.to_string_lossy().as_bytes()));
    if let Err(e) = write() {
        log::warn!("where the models lie was not kept: {e}");
    }
}

/// The folder the installer named, as long as it is there: a stick may be gone.
pub fn remembered() -> Option<PathBuf> {
    std::fs::read_to_string(note()).ok().map(|text| PathBuf::from(text.trim())).filter(|folder| folder.is_dir())
}

pub fn forget() {
    let _ = std::fs::remove_file(note());
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn item(path: &str, text: &str) -> Item {
        let hash: String = Sha256::digest(text).iter().map(|b| format!("{b:02x}")).collect();
        Item { path: path.into(), url: "https://a.example/x", sha256: hash.leak(), size: text.len() as u64 }
    }

    #[test]
    fn a_folder_is_taken_over_whole_and_a_damaged_file_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let (stick, models) = (dir.path().join("stick"), dir.path().join("models"));
        std::fs::create_dir_all(stick.join("a")).unwrap();
        std::fs::write(stick.join("a/one.onnx"), "one").unwrap();
        std::fs::write(stick.join("two.onnx"), "two").unwrap();
        let found = Found { files: vec![(item("a/one.onnx", "one"), stick.join("a/one.onnx"), Form::Ready), (item("two.onnx", "two"), stick.join("two.onnx"), Form::Ready)] };
        assert_eq!(found.size(&models), 6);
        let (go, mut last) = (AtomicBool::new(false), 0);
        found.bring(&models, |p| last = p.done, &go).unwrap();
        assert_eq!((std::fs::read_to_string(models.join("a/one.onnx")).unwrap().as_str(), found.size(&models), last), ("one", 0, 6));

        let wrong = Found { files: vec![(item("three.onnx", "three"), stick.join("two.onnx"), Form::Ready)] };
        assert!(wrong.bring(&models, |_| {}, &go).is_err());
        assert_eq!(std::fs::read_dir(&models).unwrap().count(), 2, "nothing half or wrong stays behind");
    }

    #[test]
    fn the_stick_itself_may_be_chosen_and_foreign_files_do_not_count() {
        let dir = tempfile::tempdir().unwrap();
        // Of the right size, which is all `look` goes by; the content counts when it is copied.
        let sized = |path: PathBuf, size: u64| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::File::create(path).unwrap().set_len(size).unwrap();
        };
        let speech = models::selected("parakeet");
        assert!(look(dir.path()).is_empty() && look(&dir.path().join("gone")).is_empty());
        let pack = dir.path().join("Noforgetti offline");
        speech.files.iter().for_each(|f| sized(pack.join(FOLDER).join(f.path), f.size));
        sized(pack.join(FOLDER).join("other.gguf"), 5);
        for folder in [dir.path().to_path_buf(), pack.clone(), pack.join(FOLDER)] {
            let found = look(&folder);
            assert_eq!((found.files.len(), found.speech(Path::new("")).map(|m| m.id).collect::<Vec<_>>()), (speech.files.len(), vec!["parakeet"]), "{}", folder.display());
        }
        assert_eq!(beside(&pack.join("Noforgetti.exe")), Some(pack.join(FOLDER)));
        assert_eq!(beside(&dir.path().join("Noforgetti.exe")), None);
        // The model for summaries, downloaded by hand and laid there as it came.
        let llm = &local::MODELS[0];
        sized(dir.path().join(llm.file), llm.bytes);
        assert_eq!(look(dir.path()).files.iter().any(|(item, ..)| item.path.ends_with(llm.file)), local::supported());
    }

    #[test]
    fn a_model_without_what_runs_it_is_not_there() {
        let (Some(zip), Some(nano)) = (llama::missing(), models::get("cohere-nano")) else { return };
        let dir = tempfile::tempdir().unwrap();
        let sized = |f: &ModelFile| {
            let path = dir.path().join(f.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::File::create(path).unwrap().set_len(f.size).unwrap();
        };
        nano.files.iter().for_each(sized);
        assert_eq!(look(dir.path()).speech(Path::new("")).count(), 0);
        sized(zip);
        assert_eq!(look(dir.path()).speech(Path::new("")).map(|m| m.id).collect::<Vec<_>>(), ["cohere-nano"]);
    }

    #[test]
    fn files_as_a_browser_saved_them_are_known() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Parakeet");
        std::fs::create_dir_all(&folder).unwrap();
        let speech = models::selected("parakeet");
        // Each under the name in its link and in the size its publisher gives it.
        for item in speech.files.iter().chain([&models::VOICES.file]).map(Item::from) {
            let size = mend::published_size(&item.path).unwrap_or(item.size);
            std::fs::File::create(folder.join(item.name_online())).unwrap().set_len(size).unwrap();
        }
        let found = look(dir.path());
        assert_eq!(found.speech(Path::new("")).map(|m| m.id).collect::<Vec<_>>(), ["parakeet"]);
        let form = |end: &str| found.files.iter().find(|(item, ..)| item.path.ends_with(end)).map(|(.., form)| form.clone());
        assert_eq!((form("encoder.int8.onnx"), form("tokens.txt"), form("diarization.int8.onnx")), (Some(Form::Published), Some(Form::Ready), Some(Form::Archive)));
        let load = Load { speech: vec![speech], summaries: None };
        assert_eq!(links(&load).len(), speech.files.len() + 2);
    }

    #[test]
    fn the_guide_links_every_file() {
        let runtimes = llama::runtimes().map(|f| f.url);
        let speech = models::SPEECH.iter().flat_map(|m| m.files).chain([&models::VOICES.file, &models::EMBEDDING.file]).map(|f| f.url);
        let all: Vec<&str> = speech.chain(runtimes).chain(local::MODELS.iter().map(|m| m.url)).collect();
        for guide in [include_str!("../../../site/pages/help-offline.en.md"), include_str!("../../../site/pages/help-offline.de.md")] {
            for url in &all {
                assert!(guide.contains(&format!("({url})")), "the guide does not link {url}");
            }
            assert_eq!(guide.matches("/resolve/").count() + guide.matches("/releases/download/").count(), all.len(), "it links a file that is no longer used");
        }
    }

    /// The real files as their publishers have them, saved under the names in their links (800 MB):
    /// `cargo test -p noforgetti-core live_files_from_the_publishers -- --ignored`
    #[test]
    #[ignore]
    fn live_files_from_the_publishers_are_taken() {
        let dir = tempfile::tempdir().unwrap();
        let (downloads, models, go) = (dir.path().join("Downloads"), dir.path().join("models"), AtomicBool::new(false));
        let load = Load { speech: vec![models::selected("parakeet")], summaries: None };
        for link in links(&load) {
            download::download(link, &downloads.join(link.rsplit('/').next().unwrap()), None, None, |_| {}, &go).unwrap();
        }
        let found = look(&downloads);
        assert_eq!(found.files.len(), links(&load).len());
        found.bring(&models, |_| {}, &go).unwrap();
        for (item, _) in load.sources() {
            assert_eq!(download::sha256(&models.join(&item.path)).unwrap(), item.sha256, "{}", item.path);
        }
    }

    #[test]
    fn a_pack_holds_what_its_models_need() {
        let paths = |load: Load| load.sources().into_iter().map(|(item, _)| item.path).collect::<Vec<_>>();
        let plain = paths(Load { speech: vec![models::selected("parakeet")], summaries: None });
        assert!(plain.iter().any(|p| p.starts_with("speakers/")) && !plain.iter().any(|p| p.starts_with("llm/")), "{plain:?}");
        if local::supported() {
            let whole = paths(Load { speech: vec![models::selected("parakeet")], summaries: Some(&local::MODELS[0]) });
            assert_eq!(whole.iter().filter(|p| p.starts_with("llm/")).count(), 1 + llama::to_carry().len(), "the model and what runs it: {whole:?}");
        }
    }
}
