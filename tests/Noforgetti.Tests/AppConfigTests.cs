using System.Text.Json;
using Noforgetti.Configuration;

namespace Noforgetti.Tests;

public class AppConfigTests
{
    [Fact]
    public void Defaults_favour_privacy_and_the_bundled_engine()
    {
        var config = new AppConfig();

        Assert.Equal("Parakeet", config.Transcription.Engine);
        Assert.Same(Noforgetti.Transcription.SpeechModel.Parakeet, config.Transcription.Sherpa);
        Assert.False(config.Recording.KeepAudioFiles);
        Assert.Equal(30, config.Recording.DeleteAudioAfterDays);
        Assert.Equal(30, config.Recording.MinimumMeetingSeconds);
    }

    [Fact]
    public void Round_trips_through_json_without_the_computed_properties()
    {
        var config = new AppConfig();
        config.Vault.Root = @"D:\Vault";
        config.Transcription.Engine = "Whisper";
        config.Transcription.Model = "SmallEn";
        config.Notes.Tags = ["meeting", "custom"];
        config.Recording.KeepAudioFiles = true;

        var json = JsonSerializer.Serialize(config, ConfigStore.Options);

        Assert.DoesNotContain("sherpa", json, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain(nameof(TranscriptionConfig.ModelLabel), json);

        var restored = JsonSerializer.Deserialize<AppConfig>(json, ConfigStore.Options)!;
        Assert.Equal(json, JsonSerializer.Serialize(restored, ConfigStore.Options));
        Assert.Equal("Whisper SmallEn", restored.Transcription.ModelLabel);
    }

    [Fact]
    public void Reads_a_hand_edited_partial_config_and_keeps_defaults_for_the_rest()
    {
        const string json = """
            {
              // Users edit this file by hand.
              "transcription": { "engine": "whisper", },
              "recording": { "deleteAudioAfterDays": 0 },
            }
            """;

        var config = JsonSerializer.Deserialize<AppConfig>(json, ConfigStore.Options)!;

        Assert.Null(config.Transcription.Sherpa);
        Assert.Equal(0, config.Recording.DeleteAudioAfterDays);
        Assert.Equal(30, config.Recording.MinimumMeetingSeconds);
        Assert.True(config.Vault.AppendToExistingNote);
    }
}
