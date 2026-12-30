//! The speech models Noforgetti offers, and the small helper models for finding speech and telling speakers apart. Every file is pinned: a URL at a fixed commit plus SHA-256 and size,
//! so a changed upload never reaches anyone unnoticed. Fetching is `download`'s job (`mend` for the one file that
//! needs a repair afterwards); this only says *what*.
//!
//! Only models whose licence allows business use are offered, and everyone sees the same list. Each licence was
//! checked:
//! - SenseVoice is left out: its FunASR licence calls the model "for reference and learning purposes only",
//!   Alibaba may change it at will, and it ends on "disparagement". Too shaky for something people rely on at work.
//! - Cohere Transcribe 2 is in: Apache-2.0, published without a gate (checked 24.12.2026).
//! - Omnilingual is in: Meta publishes code and models under Apache-2.0.

use crate::hardware::{Graphics, Machine};
use crate::policy::placed_by_admin;
use crate::{i18n, llama, paths};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// One file to fetch: where it goes under the models folder, where it comes from, and what it must be.
#[derive(Debug)]
pub struct ModelFile {
    /// Relative to `paths::models_dir()`, with `/`.
    pub path: &'static str,
    pub url: &'static str,
    /// Of the file as the app uses it, so after `mend` where that applies.
    pub sha256: &'static str,
    pub size: u64,
}

impl ModelFile {
    /// Where the file is, or where a download puts it.
    pub fn local(&self) -> PathBuf {
        locate(self.path, self.size)
    }

    pub fn present(&self) -> bool {
        self.present_in(&paths::models_dir()) || for_everyone(self.path, self.size)
    }

    /// There with the right size. A half-copied folder from another computer does not count.
    pub fn present_in(&self, models: &Path) -> bool {
        std::fs::metadata(models.join(self.path)).is_ok_and(|m| m.len() == self.size)
    }

    /// The file name without its folder, which the engines look files up by.
    pub fn name(&self) -> &'static str {
        self.path.rsplit('/').next().unwrap_or(self.path)
    }
}

/// A file in the models folder of everyone on this computer turned out damaged, and only an administrator can delete it:
/// this user gets models of their own.
static COMPUTERS_DAMAGED: AtomicBool = AtomicBool::new(false);

/// Whether the IT put this file on the computer for everyone. Any user may put files there, and a model from somebody
/// else could do harm: it has to come from an administrator.
fn for_everyone(path: &str, size: u64) -> bool {
    let file = paths::computer_models_dir().join(path);
    !COMPUTERS_DAMAGED.load(Ordering::Relaxed) && std::fs::metadata(&file).is_ok_and(|m| m.len() == size) && placed_by_admin(&file)
}

/// Where a file of the models folder is: the user's own, else the one for everyone on this computer. With neither the
/// user's own place, where a download goes.
pub fn locate(path: &str, size: u64) -> PathBuf {
    let own = paths::models_dir().join(path);
    if !std::fs::metadata(&own).is_ok_and(|m| m.len() == size) && for_everyone(path, size) { paths::computer_models_dir().join(path) } else { own }
}

/// Unpacks what some models run with into the program's folder, if it was downloaded (`llama::runtime_dir`).
pub fn place_runtime(program: &Path) -> anyhow::Result<()> {
    if llama::installed() { llama::unpack_into(program) } else { Ok(()) }
}

/// How a model runs: Cohere with llama.cpp (`cohere`), all others with sherpa-onnx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Transducer,
    Canary,
    Cohere,
    Omnilingual,
    Whisper,
}

/// How a model treats the language setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Languages {
    /// Hears the language itself and ignores the setting (Parakeet, Omnilingual).
    Detects,
    /// Must be told one of its languages; it never switches (Canary).
    Fixed,
    /// Detects it, but a set language is more reliable (Whisper, Cohere).
    Either,
}

#[derive(Debug)]
pub struct SpeechModel {
    /// Stored in `transcription.model`.
    pub id: &'static str,
    pub name: &'static str,
    pub engine: Engine,
    /// One sentence in everyday words for the model list: English, German.
    about: [&'static str; 2],
    /// 1 to 5, shown as five bars.
    pub accuracy: u8,
    speed: u8,
    /// Memory the computer should have to run it.
    pub ram_gb: u8,
    pub languages_mode: Languages,
    /// Language codes it knows; empty means practically all (Omnilingual 1,600, Whisper 99).
    pub languages: &'static [&'static str],
    pub licence: &'static str,
    /// Checked by a test: the list never offers a model a paying company may not use.
    pub business_use: bool,
    /// Who the licences page has to name.
    pub credit: &'static str,
    /// Folder under the models folder; `files` live in it.
    pub dir: &'static str,
    pub files: &'static [ModelFile],
}

/// A model that nobody picks but speaker separation needs.
#[derive(Debug)]
pub struct Helper {
    pub name: &'static str,
    pub licence: &'static str,
    pub credit: &'static str,
    pub file: ModelFile,
}

impl SpeechModel {
    pub fn about(&self) -> &'static str {
        i18n::t(self.about[0], self.about[1])
    }

    /// How fast it is on this system, 1 to 5. On a Mac the processor is left behind by the graphics part.
    pub fn tempo(&self) -> u8 {
        if cfg!(target_os = "macos") && self.id == "parakeet" { 3 } else { self.speed }
    }

    /// Download size in bytes.
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Whether it runs on this system.
    pub fn available(&self) -> bool {
        self.engine != Engine::Cohere || llama::supported()
    }

    pub fn installed(&self) -> bool {
        self.installed_in(&self.folder())
    }

    /// The models folder this model is used from. Its files stay together: the engines look for them side by side.
    pub fn folder(&self) -> PathBuf {
        if self.for_everyone() { paths::computer_models_dir() } else { paths::models_dir() }
    }

    /// The user has none of their own and uses the one the IT put on this computer.
    pub fn for_everyone(&self) -> bool {
        !self.installed_in(&paths::models_dir()) && self.files.iter().all(|f| for_everyone(f.path, f.size))
    }

    pub fn installed_in(&self, models: &Path) -> bool {
        self.files.iter().all(|f| f.present_in(models))
    }

    /// The language the model gets: `None` lets it detect the language. A model that needs a fixed language
    /// and does not know the configured one (or "auto") uses the app language, else its first one.
    pub fn language_for(&self, configured: &str) -> Option<String> {
        let configured = configured.trim().to_ascii_lowercase();
        match self.languages_mode {
            Languages::Detects => None,
            // The system's code for some languages is another one than the model's; a code it does not know at all
            // would end the program.
            Languages::Either => {
                let code = match configured.as_str() {
                    "nb" => "no",
                    "fil" => "tl",
                    "jv" => "jw",
                    "iw" => "he",
                    "in" => "id",
                    other => other,
                };
                if !self.languages.is_empty() {
                    return self.languages.iter().find(|l| **l == code).map(|l| l.to_string());
                }
                WHISPER_LANGUAGES.split(' ').find(|l| *l == code).map(String::from)
            }
            Languages::Fixed if self.languages.contains(&configured.as_str()) => Some(configured),
            Languages::Fixed => {
                let app = if i18n::german() { "de" } else { "en" };
                Some(if self.languages.contains(&app) { app } else { self.languages[0] }.to_string())
            }
        }
    }

    /// Whether it can write either a clean text or every "um" too.
    pub fn takes_verbatim(&self) -> bool {
        self.engine == Engine::Cohere
    }

    /// Only transducers can be steered towards the word list; the others get their spelling fixed afterwards.
    pub fn takes_vocabulary(&self) -> bool {
        self.engine == Engine::Transducer
    }
}

const WHISPER_LANGUAGES: &str = "en zh de es ru ko fr ja pt tr pl ca nl ar sv it id hi fi vi he uk el ms cs ro da hu ta no th ur hr bg lt la mi ml cy sk te fa lv bn sr az sl kn et mk br eu is hy ne mn bs kk sq sw gl mr pa si km sn yo so af oc ka be tg sd gu am yi lo uz fo ht ps tk nn mt sa lb my bo tl mg as tt haw ln ha ba jw su";

const PARAKEET_LANGUAGES: &[&str] = &[
    "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hr", "hu", "it", "lt", "lv", "mt", "nl", "pl", "pt", "ro",
    "ru", "sk", "sl", "sv", "uk",
];

/// The list in the settings, in this order; the first is the default.
pub static SPEECH: &[SpeechModel] = &[
    SpeechModel {
        id: "parakeet",
        name: "Parakeet",
        engine: Engine::Transducer,
        about: [
            "Fast on any computer, never invents text and recognises 25 European languages by itself.",
            "Schnell auf jedem Rechner, erfindet keinen Text und erkennt 25 europäische Sprachen von selbst.",
        ],
        accuracy: 4,
        speed: 5,
        ram_gb: 8,
        languages_mode: Languages::Detects,
        languages: PARAKEET_LANGUAGES,
        licence: "CC-BY-4.0",
        business_use: true,
        credit: "Parakeet TDT 0.6B v3 by NVIDIA, refined by Moondream (parakeet-ultra), converted to ONNX (int8) by sherpa-onnx, mended by Noforgetti",
        dir: "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8",
        files: &[
            ModelFile {
                path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/encoder.int8.onnx",
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/encoder.int8.onnx",
                sha256: "61edf8908fbe5ef19a25e0b2bee725722c60931115bf2c6a34617655f2dcf745",
                size: 653_312_951,
            },
            ModelFile {
                path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/decoder.int8.onnx",
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/decoder.int8.onnx",
                sha256: "1fab98fe6c12aded87d2da66272cc9e148d0a0044ce3850a12fe56302ec4a922",
                size: 11_845_274,
            },
            ModelFile {
                path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/joiner.int8.onnx",
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/joiner.int8.onnx",
                sha256: "8a71aaccfdba3d451775507a889afd2257d2e754463fd81095a8c8f290f924c2",
                size: 6_355_277,
            },
            ModelFile {
                path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/tokens.txt",
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/tokens.txt",
                sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
                size: 93_939,
            },
        ],
    },
    SpeechModel {
        id: "cohere",
        name: "Cohere Transcribe 2",
        engine: Engine::Cohere,
        about: [
            "The most faithful wording, also with several people, accents and noise. Uses the graphics chip and needs 16 GB of memory.",
            "Die genaueste Wortwahl, auch bei Durcheinander, Akzent und Lärm. Nutzt den Grafikchip und braucht 16 GB Arbeitsspeicher.",
        ],
        accuracy: 5,
        speed: 4,
        ram_gb: 16,
        languages_mode: Languages::Either,
        languages: &["de", "en", "fr", "es", "it", "nl", "pl", "pt", "el", "zh", "ja", "ko", "vi", "ar"],
        licence: "Apache-2.0",
        business_use: true,
        credit: "Cohere Transcribe 2 by Cohere Labs, converted to GGUF by ggml-org",
        dir: "cohere-transcribe-2.0",
        files: &[
            ModelFile {
                path: "cohere-transcribe-2.0/cohere-transcribe-2.0-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/cohere-transcribe-2.0-Q8_0.gguf",
                sha256: "5f116bff673ecc27741874ee67d1a21e81afac19ea6bdf0444a49d91dbf1077b",
                size: 160_930_880,
            },
            ModelFile {
                path: "cohere-transcribe-2.0/mmproj-cohere-transcribe-2.0-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/mmproj-cohere-transcribe-2.0-Q8_0.gguf",
                sha256: "0e454afa0be67a1bd0b9bd9ee04ddd3edaec613a0ba709d0ef9b067000b94a7a",
                size: 2_105_130_240,
            },
        ],
    },
    SpeechModel {
        id: "cohere-nano",
        name: "Cohere Transcribe 2 Nano",
        engine: Engine::Cohere,
        about: [
            "The small version of Cohere Transcribe 2: nearly as accurate, much faster, and 8 GB of memory are enough.",
            "Die kleine Ausgabe von Cohere Transcribe 2: fast so genau, viel schneller, und 8 GB Arbeitsspeicher reichen.",
        ],
        accuracy: 4,
        speed: 5,
        ram_gb: 8,
        languages_mode: Languages::Either,
        languages: &["de", "en", "fr", "es", "it", "nl", "pl", "pt", "el", "zh", "ja", "ko", "vi", "ar"],
        licence: "Apache-2.0",
        business_use: true,
        credit: "Cohere Transcribe 2 Nano by Cohere Labs, converted to GGUF by ggml-org",
        dir: "cohere-transcribe-2.0-nano",
        files: &[
            ModelFile {
                path: "cohere-transcribe-2.0-nano/cohere-transcribe-2.0-nano-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/cohere-transcribe-2.0-nano-Q8_0.gguf",
                sha256: "f74c2d3aad7fd4d21a35d4f073c52f773174f23f08e45714310defbc5ca711b7",
                size: 89_564_544,
            },
            ModelFile {
                path: "cohere-transcribe-2.0-nano/mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
                sha256: "8d63b09ac86cea21f190e35a3e7dabd0a1357499590fa9c7984c6e72c51ef90c",
                size: 383_457_888,
            },
        ],
    },
    SpeechModel {
        id: "canary",
        name: "Canary",
        engine: Engine::Canary,
        about: [
            "For German, English, Spanish or French; smooths over unclear passages instead of leaving gaps.",
            "Für Deutsch, Englisch, Spanisch oder Französisch; glättet undeutliche Stellen, statt Lücken zu lassen.",
        ],
        accuracy: 4,
        speed: 2,
        ram_gb: 8,
        languages_mode: Languages::Fixed,
        languages: &["de", "en", "es", "fr"],
        licence: "CC-BY-4.0",
        business_use: true,
        credit: "Canary 1B v2 by NVIDIA, converted to ONNX (int8) by fussraider",
        dir: "canary-1b-v2-sherpa-onnx-int8",
        files: &[
            ModelFile {
                path: "canary-1b-v2-sherpa-onnx-int8/encoder.int8.onnx",
                url: "https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/encoder.int8.onnx",
                sha256: "0653fdb7fa13a39f5b63016b91c5319cfdf02736f627aebb57b51aec7c63968e",
                size: 857_603_131,
            },
            ModelFile {
                path: "canary-1b-v2-sherpa-onnx-int8/decoder.int8.onnx",
                url: "https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/decoder.int8.onnx",
                sha256: "e77ad881ee06c0e9f63e9fce0173c446b1e9fae2c7e6ac932d78e8547ad9b6a0",
                size: 557_033_012,
            },
            ModelFile {
                path: "canary-1b-v2-sherpa-onnx-int8/tokens.txt",
                url: "https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/tokens.txt",
                sha256: "2c9efe6104fd29522ea27ce0e3aef5d37c690af4e5a4232e643e23ca403ffea3",
                size: 208_022,
            },
        ],
    },
    SpeechModel {
        id: "omnilingual",
        name: "Omnilingual",
        engine: Engine::Omnilingual,
        about: [
            "For languages the others miss, such as Arabic, Hindi or Turkish, but writes lower case without punctuation.",
            "Für Sprachen, die die anderen nicht können, etwa Arabisch, Hindi oder Türkisch, schreibt aber klein und ohne Satzzeichen.",
        ],
        accuracy: 3,
        speed: 3,
        ram_gb: 8,
        languages_mode: Languages::Detects,
        languages: &[],
        licence: "Apache-2.0",
        business_use: true,
        credit: "Omnilingual ASR 1B CTC v2, Copyright Meta Platforms, converted to ONNX (int8) by sherpa-onnx",
        // A per-file mirror by the author of the release archive: identical files (both hashes match), no unpacking.
        dir: "sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05",
        files: &[
            ModelFile {
                path: "sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/model.int8.onnx",
                url: "https://huggingface.co/csukuangfj2/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/resolve/5243e02858d1428b8fbeeb5f7f1cc6fccf4d9433/model.int8.onnx",
                sha256: "8af72da192fc2c8567c328d4f8059bdf47f182a0369077893c295ef39740c637",
                size: 1_032_239_439,
            },
            ModelFile {
                path: "sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/tokens.txt",
                url: "https://huggingface.co/csukuangfj2/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/resolve/5243e02858d1428b8fbeeb5f7f1cc6fccf4d9433/tokens.txt",
                sha256: "7d99997ef207ff14c2cfe825f2aa037528ea250113cc3c6392bfe49326884ba6",
                size: 90_630,
            },
        ],
    },
    SpeechModel {
        id: "whisper",
        name: "Whisper",
        engine: Engine::Whisper,
        about: [
            "Knows 99 languages with punctuation, but is slow and can invent text on a bad line.",
            "Kennt 99 Sprachen mit Satzzeichen, ist aber langsam und erfindet bei schlechter Verbindung manchmal Text.",
        ],
        accuracy: 3,
        // sherpa-onnx here runs on the processor only.
        speed: 2,
        ram_gb: 8,
        languages_mode: Languages::Either,
        languages: &[],
        licence: "MIT",
        business_use: true,
        credit: "Whisper large-v3-turbo by OpenAI, converted to ONNX (int8) by sherpa-onnx",
        dir: "sherpa-onnx-whisper-turbo",
        files: &[
            ModelFile {
                path: "sherpa-onnx-whisper-turbo/turbo-encoder.int8.onnx",
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-encoder.int8.onnx",
                sha256: "b02dcdf54f348741e93fe732b67d933c8dcb6735655f710640143081db38878b",
                size: 674_716_297,
            },
            ModelFile {
                path: "sherpa-onnx-whisper-turbo/turbo-decoder.int8.onnx",
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-decoder.int8.onnx",
                sha256: "20accd02388482eb3a46bd615631adfdc85e1eb2c7db9ea3f02a40ffe6b81547",
                size: 361_080_764,
            },
            ModelFile {
                path: "sherpa-onnx-whisper-turbo/turbo-tokens.txt",
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-tokens.txt",
                sha256: "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126",
                size: 816_730,
            },
        ],
    },
];

/// Silero VAD 6.3 by the Silero Team (MIT), for 16 kHz: finds the speech in a track, every model decodes only that.
static VAD: &[u8] = include_bytes!("../models/silero-vad.onnx");

/// Where the voice detector lies. It is part of the app, but sherpa-onnx reads only files.
pub fn vad_in(models: &Path) -> std::io::Result<PathBuf> {
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let file = models.join("silero_vad.onnx");
    if std::fs::read(&file).is_ok_and(|there| there == VAD) {
        return Ok(file);
    }
    std::fs::create_dir_all(models)?;
    let part = crate::download::part_path(&file);
    std::fs::write(&part, VAD)?;
    std::fs::rename(&part, &file)?;
    Ok(file)
}

/// Hears who speaks when, up to eight voices at once (`diarize`).
pub static VOICES: Helper = Helper {
    name: "Nemotron 3 Diarization",
    licence: "OpenMDW-1.1",
    credit: "Nemotron 3 Diarization by NVIDIA Corporation, converted to ONNX by sherpa-onnx",
    // Published only as an archive; the hash is that of the file inside.
    file: ModelFile {
        path: "speakers/nemotron-3-diarization.int8.onnx",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/sherpa-onnx-nemotron-3-diarization-int8-2026-12-21.tar.bz2",
        sha256: "f8080df07a3d4f9410cca87d2af09f07d0d71eb293665a7913ae13a262af3040",
        size: 104_148_546,
    },
};

/// WeSpeaker turns a stretch of speech into a voiceprint, to group turns and to recognise saved voices.
pub static EMBEDDING: Helper = Helper {
    name: "WeSpeaker ResNet34-LM",
    licence: "CC-BY-4.0",
    credit: "WeSpeaker ResNet34-LM by wenet-e2e, trained on VoxCeleb, converted to ONNX by sherpa-onnx",
    file: ModelFile {
        path: "speakers/wespeaker_en_voxceleb_resnet34_LM.onnx",
        url: "https://huggingface.co/csukuangfj/speaker-embedding-models/resolve/7829dca2f727a909e19d85983779c16db91a8f98/wespeaker_en_voxceleb_resnet34_LM.onnx",
        sha256: "ce2c5db3fb2c438f1d58de35577c951bc27ea0d41ef74968de4a480a1a59e39b",
        size: 26_530_589,
    },
};

pub fn get(id: &str) -> Option<&'static SpeechModel> {
    offered().find(|m| m.id.eq_ignore_ascii_case(id))
}

/// The models to choose from on this system.
pub fn offered() -> impl Iterator<Item = &'static SpeechModel> {
    SPEECH.iter().filter(|m| m.available())
}

/// The configured model; an unknown id (hand-edited file, a model that was dropped) falls back to the default.
pub fn selected(id: &str) -> &'static SpeechModel {
    get(id).unwrap_or_else(|| {
        log::warn!("unknown speech model '{id}', using {}", SPEECH[0].id);
        &SPEECH[0]
    })
}

/// After a model failed to load: its files (and the helpers) whose content does not match their hash are removed,
/// so the next try downloads them again instead of failing the same way for ever. A file of the right size can
/// still be damaged (a disk error, an antivirus quarantine that left a stub). Returns how many went.
pub fn remove_damaged(model: &'static SpeechModel) -> usize {
    let models = paths::models_dir();
    model.files.iter().chain([&VOICES.file, &EMBEDDING.file])
        .filter(|f| f.present_in(&models))
        .filter(|f| crate::download::sha256(&models.join(f.path)).is_ok_and(|hash| !hash.eq_ignore_ascii_case(f.sha256)))
        .filter(|f| {
            log::warn!("model file {} is damaged; it is downloaded again", f.name());
            std::fs::remove_file(models.join(f.path)).is_ok()
        })
        .count()
        + usize::from(computers_damaged(model))
}

/// Whether one of the files for everyone is damaged. They are not used any more then.
fn computers_damaged(model: &SpeechModel) -> bool {
    let damaged = model.files.iter().chain([&VOICES.file, &EMBEDDING.file])
        .filter(|f| !f.present_in(&paths::models_dir()) && for_everyone(f.path, f.size))
        .any(|f| crate::download::sha256(&f.local()).is_ok_and(|hash| !hash.eq_ignore_ascii_case(f.sha256)));
    if damaged {
        log::warn!("a model in {} is damaged; this user gets their own", paths::computer_models_dir().display());
        COMPUTERS_DAMAGED.store(true, Ordering::Relaxed);
    }
    damaged
}

/// The best model for a computer and the languages its user speaks, with the language setting that goes with it.
///
/// Cohere makes the fewest mistakes. The large one needs a good graphics chip and 16 GB of memory, or it takes longer than
/// the call; the small one is still ahead of Parakeet and needs little. Parakeet knows sixteen more languages of Europe, and
/// is what every computer can run. For everything else there is Whisper. A model that turned out to be slow on this very
/// computer (`pace`) is passed over.
pub fn recommended(languages: &[String], pc: &Machine) -> (&'static SpeechModel, String) {
    recommended_among(languages, pc, &|_| true).unwrap_or((&SPEECH[0], "auto".into()))
}

/// The same where only some models can be had, on a stick for example. None when there is none at all.
pub fn recommended_among(languages: &[String], pc: &Machine, there: &dyn Fn(&SpeechModel) -> bool) -> Option<(&'static SpeechModel, String)> {
    let get = |id: &str| get(id).filter(|m| there(m));
    let any = || offered().find(|m| there(m)).map(|m| (m, "auto".to_string()));
    let best = best(languages, pc, &get);
    if there(best.0) { Some(best) } else { any() }
}

fn best(languages: &[String], pc: &Machine, get: &dyn Fn(&str) -> Option<&'static SpeechModel>) -> (&'static SpeechModel, String) {
    let auto = "auto".to_string();
    let Some(first) = languages.first() else { return (&SPEECH[0], auto) };
    let parakeet_knows = |language: &String| PARAKEET_LANGUAGES.contains(&language.as_str());
    // Whoever also speaks one of the languages only Parakeet knows keeps Parakeet.
    let knows = |m: &&SpeechModel| m.languages.contains(&first.as_str()) && languages.iter().all(|l| m.languages.contains(&l.as_str()) || !parakeet_knows(l));
    let fits = |id| get(id).filter(knows).filter(|m| u64::from(m.ram_gb) <= pc.ram_gb);
    let large = fits("cohere").filter(|_| pc.graphics == Graphics::Strong);
    if let Some(model) = large.or_else(|| fits("cohere-nano")).or_else(|| fits("cohere").filter(|_| !parakeet_knows(first))) {
        return (model, if parakeet_knows(first) { auto } else { first.clone() });
    }
    if parakeet_knows(first) { (&SPEECH[0], auto) } else { (get("whisper").unwrap_or(&SPEECH[0]), first.clone()) }
}

/// `recommended` for this computer, and where the IT has put models on it for everyone, the best of those: nobody has to
/// wait for a download.
pub fn recommended_here(app_language: &str) -> (&'static SpeechModel, String) {
    let there = |m: &SpeechModel| m.for_everyone();
    (offered().any(there)).then(|| best_here(app_language, &there)).flatten().unwrap_or_else(|| best_for_download(app_language))
}

/// `recommended` for this computer, whatever is on it. `app_language` is the one set for the app, if any: its user speaks it,
/// too.
pub fn best_for_download(app_language: &str) -> (&'static SpeechModel, String) {
    best_here(app_language, &|_| true).unwrap_or((&SPEECH[0], "auto".into()))
}

fn best_here(app_language: &str, there: &dyn Fn(&SpeechModel) -> bool) -> Option<(&'static SpeechModel, String)> {
    let mut languages = i18n::system_languages();
    if matches!(app_language, "de" | "en") {
        languages.retain(|l| l != app_language);
        languages.insert(0, app_language.into());
    }
    recommended_among(&languages, crate::hardware::machine(), &|m| there(m) && !crate::pace::slow(m.id))
}

/// What is still missing for transcribing with `model`, for the downloader: the model and what runs it, and,
/// when speakers are told apart, the two speaker models.
pub fn missing(model: &'static SpeechModel, separate_speakers: bool) -> Vec<&'static ModelFile> {
    let models = model.folder();
    let speakers = [&VOICES.file, &EMBEDDING.file];
    model.files.iter().filter(|f| !f.present_in(&models))
        .chain(speakers.into_iter().filter(|f| separate_speakers && !f.present()))
        .chain(llama::missing().filter(|_| model.engine == Engine::Cohere))
        .collect()
}

/// Speech models on disk other than the selected one: "1,3 GB, davon 670 MB ungenutzt". Only catalogue
/// folders count, so nothing else in the models folder (the summary model, a user's own files) is ever deleted.
pub fn unused(selected_id: &str) -> Vec<&'static SpeechModel> {
    let models = paths::models_dir();
    SPEECH.iter().filter(|m| m.id != selected(selected_id).id && models.join(m.dir).exists()).collect()
}

/// Bytes a model takes on disk now, also when only partly downloaded.
pub fn size_on_disk(model: &SpeechModel) -> u64 {
    fn walk(path: &Path) -> u64 {
        match std::fs::read_dir(path) {
            Ok(entries) => entries.flatten().map(|e| walk(&e.path())).sum(),
            Err(_) => std::fs::metadata(path).map_or(0, |m| m.len()),
        }
    }
    walk(&paths::models_dir().join(model.dir))
}

/// Removes a model's folder. The caller asks first; a model still loaded by a running transcription fails
/// on Windows (files in use) and stays.
pub fn delete(model: &SpeechModel) -> std::io::Result<()> {
    std::fs::remove_dir_all(paths::models_dir().join(model.dir))?;
    llama::remove_if_unused();
    log::info!("deleted speech model {}", model.id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all_files() -> impl Iterator<Item = &'static ModelFile> {
        SPEECH.iter().flat_map(|m| m.files).chain([&VOICES.file, &EMBEDDING.file])
    }

    fn pc(ram_gb: u64, graphics: Graphics) -> Machine {
        Machine { cpu: String::new(), threads: 8, ram_gb, arm64: false, graphics }
    }

    #[test]
    fn of_the_models_that_are_there_the_best_for_this_computer_is_taken() {
        let of = |languages: &[&str], ids: &[&str]| {
            let languages: Vec<String> = languages.iter().map(|l| l.to_string()).collect();
            recommended_among(&languages, &pc(32, Graphics::Strong), &|m| ids.contains(&m.id)).map(|(m, _)| m.id)
        };
        assert_eq!(of(&["de"], &["parakeet"]), Some("parakeet"));
        assert_eq!(of(&["ja"], &["parakeet", "whisper"]), Some("whisper"));
        assert_eq!(of(&["de"], &["whisper"]), Some("whisper"), "better than none");
        assert_eq!(of(&["de"], &[]), None);
        if llama::supported() {
            assert_eq!(of(&["de"], &["parakeet", "cohere-nano"]), Some("cohere-nano"));
            assert_eq!(of(&["de"], &["parakeet", "cohere-nano", "cohere"]), Some("cohere"));
        }
    }

    #[test]
    fn the_recommendation_follows_language_and_computer() {
        if !llama::supported() {
            return;
        }
        let pick = |language: &str, ram, graphics| {
            let (model, set) = recommended(&[language.to_string(), "en".into()], &pc(ram, graphics));
            (model.id, set)
        };
        assert_eq!(pick("de", 16, Graphics::Strong), ("cohere", "auto".into()));
        assert_eq!(pick("en", 64, Graphics::Strong), ("cohere", "auto".into()));
        assert_eq!(pick("de", 8, Graphics::Strong), ("cohere-nano", "auto".into()), "the large one needs the memory");
        assert_eq!(pick("de", 64, Graphics::Modest), ("cohere-nano", "auto".into()), "and the chip");
        assert_eq!(pick("de", 32, Graphics::None), ("cohere-nano", "auto".into()));
        assert_eq!(pick("de", 4, Graphics::None), ("parakeet", "auto".into()));
        assert_eq!(pick("ru", 64, Graphics::Strong), ("parakeet", "auto".into()));
        assert_eq!(recommended(&["de".into(), "uk".into()], &pc(64, Graphics::Strong)).0.id, "parakeet", "two languages, and only Parakeet knows both");
        assert_eq!(pick("ja", 32, Graphics::Strong), ("cohere", "ja".into()));
        assert_eq!(pick("ja", 8, Graphics::None), ("cohere-nano", "ja".into()));
        assert_eq!(pick("tr", 32, Graphics::Strong), ("whisper", "tr".into()));
        assert_eq!(recommended(&[], &pc(0, Graphics::None)).0.id, "parakeet");
    }

    #[test]
    fn catalogue_is_consistent() {
        let ids: HashSet<_> = SPEECH.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), SPEECH.len(), "ids are unique");
        assert_eq!(SPEECH[0].id, crate::config::Transcription::default().model, "the default setting is the first model");
        for m in SPEECH {
            assert!(m.business_use, "{} must allow business use to be offered", m.id);
            assert!((1..=5).contains(&m.accuracy) && (1..=5).contains(&m.speed), "{}", m.id);
            assert!(!m.about[0].is_empty() && !m.about[1].is_empty() && !m.about[1].contains("Meeting"), "{}", m.id);
            assert!(m.languages_mode != Languages::Fixed || !m.languages.is_empty(), "{} needs languages to pick from", m.id);
            assert!(m.files.iter().all(|f| f.path.starts_with(&format!("{}/", m.dir))), "{} files sit in its folder", m.id);
        }
        let paths: HashSet<_> = all_files().map(|f| f.path).collect();
        assert_eq!(paths.len(), all_files().count(), "no two files share a path");
    }

    #[test]
    fn the_voice_detector_is_written_once_and_mended() {
        let dir = std::env::temp_dir().join(format!("nf-vad-{}", std::process::id()));
        let file = vad_in(&dir).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), VAD);
        std::fs::write(&file, b"half").unwrap();
        assert_eq!(std::fs::metadata(vad_in(&dir).unwrap()).unwrap().len(), VAD.len() as u64);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_file_is_pinned_and_hashed() {
        for f in all_files() {
            assert!(f.sha256.len() == 64 && f.sha256.bytes().all(|b| b.is_ascii_hexdigit()), "{}", f.path);
            assert!(f.size > 0, "{}", f.path);
            assert!(f.url.starts_with("https://"), "{}", f.path);
            if f.url.starts_with("https://huggingface.co/") {
                let rev = f.url.split("/resolve/").nth(1).and_then(|r| r.split('/').next()).unwrap_or("");
                assert!(rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit()), "{} is pinned to a commit", f.path);
            }
        }
    }

    #[test]
    fn each_model_gets_a_language_it_knows() {
        let canary = get("canary").unwrap();
        assert_eq!(canary.language_for("fr").as_deref(), Some("fr"));
        // Not one of its languages, or "auto": the app language (other tests switch it, so either).
        assert!(matches!(canary.language_for("auto").as_deref(), Some("en" | "de")));
        assert!(matches!(canary.language_for("ja").as_deref(), Some("en" | "de")));
        assert_eq!(get("parakeet").unwrap().language_for("de"), None);
        assert_eq!(get("whisper").unwrap().language_for("auto"), None);
        assert_eq!(get("whisper").unwrap().language_for("DE").as_deref(), Some("de"));
        assert_eq!(get("whisper").unwrap().language_for("nb").as_deref(), Some("no"));
        assert_eq!(get("whisper").unwrap().language_for("xx"), None, "a code it does not know is left to detection");
        assert_eq!(selected("sensevoice").id, "parakeet");
        let cohere = SPEECH.iter().find(|m| m.id == "cohere").unwrap();
        assert_eq!((cohere.language_for("ja").as_deref(), cohere.language_for("auto"), cohere.language_for("tr")), (Some("ja"), None, None));
    }
}
