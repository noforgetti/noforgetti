using Noforgetti.Infrastructure;

namespace Noforgetti.Transcription;

internal enum ModelFamily { Transducer, Canary, Cohere, SenseVoice, Omnilingual }

/// <summary>
/// A speech model that runs on sherpa-onnx. The list is short on purpose: these are the ones that
/// held up on real, choppy German and English Teams calls (benchmark of December 2026). Whisper is
/// handled separately by <see cref="WhisperTranscriber"/>.
/// </summary>
/// <param name="Engine">Value of <c>Transcription.Engine</c> in config.json.</param>
/// <param name="Languages">Languages the model can be locked to; empty = detects the language itself.</param>
/// <param name="DetectsAmong">Detects the language itself, but only among <paramref name="Languages"/>.</param>
/// <param name="Archive">A .tar.bz2 that holds <paramref name="Files"/>, for models without a per-file mirror.</param>
/// <param name="Sha256">Expected hashes of <paramref name="Files"/>, checked for archive downloads (a release
/// asset can be replaced; a commit-pinned URL cannot).</param>
internal sealed record SpeechModel(
    string Engine,
    string Name,
    ModelFamily Family,
    string Folder,
    string BaseUrl,
    string[] Files,
    int SizeMb,
    string[] Languages,
    bool DetectsAmong = false,
    string? Archive = null,
    string[]? Sha256 = null)
{
    // URLs are pinned to a commit so a changed upload can never reach users unnoticed.
    public static readonly SpeechModel Parakeet = new(
        "Parakeet", "Parakeet TDT 0.6B Ultra", ModelFamily.Transducer,
        "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8",
        "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/",
        ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"], 671, []);

    public static readonly SpeechModel Cohere = new(
        "Cohere", "Cohere Transcribe", ModelFamily.Cohere,
        "sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01",
        "https://huggingface.co/csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01/resolve/156a470cf08eefe706a0004f3c52d9ee567ca7a0/",
        ["encoder.int8.onnx", "encoder.int8.onnx.data", "decoder.int8.onnx", "tokens.txt"], 2888,
        ["de", "en", "fr", "es", "it", "nl", "pl", "pt", "el", "zh", "ja", "ko", "vi", "ar"]);

    public static readonly SpeechModel Canary = new(
        "Canary", "Canary 1B v2", ModelFamily.Canary,
        "canary-1b-v2-sherpa-onnx-int8",
        "https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/",
        ["encoder.int8.onnx", "decoder.int8.onnx", "tokens.txt"], 1415,
        ["de", "en", "es", "fr"]);

    // Chinese, Cantonese, Japanese, Korean (and English in between). Turns European languages into
    // nonsense, so it detects only among its own. FunASR Model License: name source and author.
    public static readonly SpeechModel SenseVoice = new(
        "SenseVoice", "SenseVoice Small", ModelFamily.SenseVoice,
        "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17",
        "https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/resolve/2365baeacb507f821a0c8120fcee3d484dba7a07/",
        ["model.int8.onnx", "tokens.txt"], 240,
        ["zh", "yue", "ja", "ko", "en"], DetectsAmong: true);

    // 1600+ languages for everything the others miss (Arabic, Hindi, Turkish, ...). CTC, so it cannot
    // invent sentences, but it writes lower case without punctuation. Only published as an archive.
    public static readonly SpeechModel Omnilingual = new(
        "Omnilingual", "Omnilingual ASR 1B", ModelFamily.Omnilingual,
        "sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05",
        "", ["model.int8.onnx", "tokens.txt"], 1032, [],
        Archive: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05.tar.bz2",
        Sha256: ["8af72da192fc2c8567c328d4f8059bdf47f182a0369077893c295ef39740c637", "7d99997ef207ff14c2cfe825f2aa037528ea250113cc3c6392bfe49326884ba6"]);

    public static IReadOnlyList<SpeechModel> All { get; } = [Parakeet, Cohere, Canary, SenseVoice, Omnilingual];

    /// <summary>The sherpa-onnx model for an engine name, or null for Whisper (and anything unknown).</summary>
    public static SpeechModel? For(string engine) =>
        All.FirstOrDefault(model => model.Engine.Equals(engine, StringComparison.OrdinalIgnoreCase));

    public string Dir => Path.Combine(Paths.ModelDir, Folder);

    public bool IsInstalled => Files.All(file => File.Exists(Path.Combine(Dir, file)));

    public bool DetectsLanguage => Languages.Length == 0;

    /// <summary>
    /// The language the model is locked to. Models that cannot detect the language fall back to
    /// the app language (or their first language) when "auto" or an unsupported one is set.
    /// </summary>
    public string LanguageFor(string configured)
    {
        if (DetectsLanguage) return "auto";
        if (Languages.Contains(configured, StringComparer.OrdinalIgnoreCase)) return configured.ToLowerInvariant();
        if (DetectsAmong) return "auto";

        var app = L.German ? "de" : "en";
        return Languages.Contains(app) ? app : Languages[0];
    }
}
