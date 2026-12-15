using Noforgetti.Transcription;

namespace Noforgetti.Tests;

public class SpeechModelTests
{
    [Fact]
    public void Engine_names_map_to_the_catalog_and_whisper_to_null()
    {
        Assert.Same(SpeechModel.Parakeet, SpeechModel.For("parakeet"));
        Assert.Same(SpeechModel.Cohere, SpeechModel.For("Cohere"));
        Assert.Same(SpeechModel.Canary, SpeechModel.For("CANARY"));
        Assert.Null(SpeechModel.For("Whisper"));
    }

    [Fact]
    public void Locked_models_keep_a_supported_language_and_fall_back_otherwise()
    {
        Assert.Equal("fr", SpeechModel.Canary.LanguageFor("fr"));
        Assert.Equal("pt", SpeechModel.Cohere.LanguageFor("PT"));

        // "auto" and unsupported languages fall back to the app language (de or en here).
        Assert.Contains(SpeechModel.Canary.LanguageFor("auto"), new[] { "de", "en" });
        Assert.Contains(SpeechModel.Canary.LanguageFor("it"), new[] { "de", "en" });

        Assert.Equal("auto", SpeechModel.Parakeet.LanguageFor("de"));
    }

    [Fact]
    public void Downloads_are_pinned_to_a_commit_over_https()
    {
        // Archive models have no per-file mirror; their files are checked by hash instead (see below).
        foreach (var model in SpeechModel.All.Where(m => m.Archive is null))
        {
            Assert.StartsWith("https://huggingface.co/", model.BaseUrl);
            Assert.Matches("/resolve/[0-9a-f]{40}/$", model.BaseUrl);
        }
    }
    [Fact]
    public void SenseVoice_detects_among_its_own_languages_and_never_guesses_a_european_one()
    {
        Assert.Equal("ja", SpeechModel.SenseVoice.LanguageFor("ja"));
        Assert.Equal("auto", SpeechModel.SenseVoice.LanguageFor("de"));
        Assert.Equal("auto", SpeechModel.SenseVoice.LanguageFor("auto"));
        Assert.False(SpeechModel.SenseVoice.DetectsLanguage);
    }

    [Fact]
    public void Omnilingual_comes_as_a_checked_archive()
    {
        var model = SpeechModel.Omnilingual;
        Assert.True(model.DetectsLanguage);
        Assert.StartsWith("https://github.com/k2-fsa/sherpa-onnx/releases/download/", model.Archive);
        Assert.Equal(model.Files.Length, model.Sha256!.Length);
        Assert.All(model.Sha256, hash => Assert.Matches("^[0-9a-f]{64}$", hash));
        Assert.Same(model, SpeechModel.For("omnilingual"));
    }
}