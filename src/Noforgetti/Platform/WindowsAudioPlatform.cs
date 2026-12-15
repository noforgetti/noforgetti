using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Detection;
using Noforgetti.Recording;
using Noforgetti.Transcription;
using NAudio.Wave;

namespace Noforgetti.Platform;

/// <summary>Audio on Windows: WASAPI capture and Media Foundation decoding/encoding through NAudio.</summary>
[SupportedOSPlatform("windows")]
internal sealed class WindowsAudioPlatform : IAudioPlatform
{
    public static WindowsAudioPlatform Instance { get; } = new();

    public IMeetingRecorder CreateRecorder(RecordingConfig config) => new MeetingRecorder(config);

    public ConvertedAudio? ConvertForTranscription(string inputPath, string outputPath) => AudioConverter.Convert(inputPath, outputPath);

    public string? Compress(string? wavPath) => AudioCompressor.Compress(wavPath);

    public TimeSpan ReadDuration(string audioPath)
    {
        using var reader = new AudioFileReader(audioPath);
        return reader.TotalTime;
    }

    public string GuessMeetingTitle(DetectionConfig config) =>
        MeetingTitleResolver.Resolve(config.ActiveProcessPattern(), config.IgnoredWindowTitlePattern);
}
