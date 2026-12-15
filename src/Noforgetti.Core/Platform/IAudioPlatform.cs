using Noforgetti.Configuration;
using Noforgetti.Recording;
using Noforgetti.Transcription;

namespace Noforgetti.Platform;

/// <summary>
/// What the core needs from the operating system for audio. Windows implements it with
/// WASAPI and Media Foundation (NAudio); macOS and Linux get their own implementations
/// (Core Audio taps / AVFoundation, PipeWire / GStreamer) without touching the core.
/// </summary>
internal interface IAudioPlatform
{
    /// <summary>A recorder for the two tracks: what the user hears (system output) and the microphone.</summary>
    IMeetingRecorder CreateRecorder(RecordingConfig config);

    /// <summary>Decodes any supported audio file into 16 kHz mono 16-bit PCM WAV for transcription; null when it fails.</summary>
    ConvertedAudio? ConvertForTranscription(string inputPath, string outputPath);

    /// <summary>
    /// Compresses a finished WAV into the format that is kept (M4A today), checks the result and
    /// deletes the WAV. Returns the path that is kept: the compressed file, or the WAV when
    /// compression failed. Null in, null out.
    /// </summary>
    string? Compress(string? wavPath);

    /// <summary>Length of any audio file the user imports. Throws when the format is not supported.</summary>
    TimeSpan ReadDuration(string audioPath);

    /// <summary>Best guess for the title of the meeting in progress, for a recording started by hand.</summary>
    string GuessMeetingTitle(DetectionConfig config);
}

/// <summary>Records one meeting as two WAV tracks; see <see cref="RecordingFiles"/> for the file names.</summary>
internal interface IMeetingRecorder : IDisposable
{
    bool IsRecording { get; }

    /// <summary>How long this recording can run before a track file gets too big; the pipeline starts a new segment then.</summary>
    TimeSpan SafeLength { get; }

    /// <summary>False while the microphone has delivered nothing but digital silence (e.g. a hardware-muted headset).</summary>
    bool MicHasSignal { get; }

    string OutputDirectory { get; }

    /// <summary>Raised once per recording, on any thread, when a device stops delivering audio.</summary>
    event Action? CaptureFailed;

    void Start(string title);

    RecordingResult? Stop();
}
