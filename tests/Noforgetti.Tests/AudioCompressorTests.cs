using Noforgetti.Recording;
using NAudio.MediaFoundation;
using NAudio.Wave;

namespace Noforgetti.Tests;

public sealed class AudioCompressorTests : IDisposable
{
    private readonly string _dir = Directory.CreateTempSubdirectory("noforgetti-audio-").FullName;

    public void Dispose() => Directory.Delete(_dir, recursive: true);

    [AacEncoderFact]
    public void Compresses_a_wav_to_a_mono_m4a_of_the_same_length_and_deletes_the_wav()
    {
        var wav = Path.Combine(_dir, "2026-03-04_093015_Weekly sync_system.wav");
        WriteSine(wav, seconds: 3);

        var kept = AudioCompressor.Compress(wav);

        Assert.Equal(Path.ChangeExtension(wav, ".m4a"), kept);
        Assert.True(File.Exists(kept));
        Assert.False(File.Exists(wav));

        using var decoded = new MediaFoundationReader(kept);
        Assert.InRange(decoded.TotalTime.TotalSeconds, 2.9, 3.1);
        Assert.Equal(1, decoded.WaveFormat.Channels);
    }

    [Fact]
    public void Keeps_an_unreadable_wav_under_a_name_startup_recovery_skips()
    {
        var wav = Path.Combine(_dir, "2026-03-04_093015_Weekly sync" + MeetingRecorder.SystemSuffix);
        var garbage = new byte[4096];
        Random.Shared.NextBytes(garbage);
        File.WriteAllBytes(wav, garbage);

        var kept = AudioCompressor.Compress(wav);

        Assert.NotNull(kept);
        Assert.EndsWith(".kept.wav", kept);
        Assert.False(kept.EndsWith(MeetingRecorder.SystemSuffix, StringComparison.OrdinalIgnoreCase));
        Assert.Equal(garbage, File.ReadAllBytes(kept)); // the audio itself is never lost
        Assert.False(File.Exists(wav));
        Assert.Empty(Directory.GetFiles(_dir, "*.m4a"));
    }

    private static void WriteSine(string path, int seconds)
    {
        // What WASAPI loopback hands the recorder: 48 kHz stereo IEEE float.
        var format = WaveFormat.CreateIeeeFloatWaveFormat(48000, 2);
        using var writer = new WaveFileWriter(path, format);

        for (var i = 0; i < format.SampleRate * seconds; i++)
        {
            var sample = 0.5f * MathF.Sin(2 * MathF.PI * 440 * i / format.SampleRate);
            writer.WriteSample(sample);
            writer.WriteSample(sample);
        }
    }
}

/// <summary>Skips rather than fails where Windows has no AAC encoder (e.g. N editions without the Media Feature Pack).</summary>
public sealed class AacEncoderFactAttribute : FactAttribute
{
    private static readonly bool Available = Probe();

    public AacEncoderFactAttribute()
    {
        if (!Available) Skip = "Media Foundation AAC encoder is not available on this machine.";
    }

    private static bool Probe()
    {
        try
        {
            MediaFoundationApi.Startup();
            return MediaFoundationEncoder.SelectMediaType(
                AudioSubtypes.MFAudioFormat_AAC, new WaveFormat(48000, 16, 1), 96_000) is not null;
        }
        catch
        {
            return false;
        }
    }
}
