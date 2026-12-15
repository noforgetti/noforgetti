using Noforgetti.Configuration;

namespace Noforgetti.Transcription;

/// <summary>Turns one converted 16 kHz mono track into timed transcript segments.</summary>
internal interface ITranscriber : IDisposable
{
    /// <summary>Downloads the model if it is not on disk yet.</summary>
    Task PrepareAsync(IProgress<string>? progress, CancellationToken token);

    Task<List<TranscriptSegment>> TranscribeAsync(
        ConvertedAudio audio,
        string speaker,
        IProgress<string>? progress,
        CancellationToken token);

    static ITranscriber Create(TranscriptionConfig config) =>
        config.Sherpa is { } model ? new SherpaTranscriber(config, model) : new WhisperTranscriber(config);
}
