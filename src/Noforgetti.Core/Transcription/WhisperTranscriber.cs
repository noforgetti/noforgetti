using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Whisper.net;
using Whisper.net.Ggml;

namespace Noforgetti.Transcription;

/// <summary>Runs Whisper locally (via whisper.cpp) over a converted WAV track.</summary>
internal sealed partial class WhisperTranscriber(TranscriptionConfig config) : ITranscriber
{
    private WhisperFactory? _factory;
    private string? _loadedModelPath;
    private readonly SemaphoreSlim _gate = new(1, 1);

    /// <summary>Whisper emits these on silence; they are always noise, never speech.</summary>
    private static readonly string[] Hallucinations =
    [
        "[blank_audio]", "[silence]", "(silence)", "[music]", "(music)", "[ silence ]",
        "[inaudible]", "you", "thank you.", "thanks for watching!", ".", "...",
    ];

    public Task PrepareAsync(IProgress<string>? progress, CancellationToken token) => EnsureModelAsync(progress, token);

    /// <summary>Where a built-in model name is stored (a .bin path is used as given).</summary>
    internal static string ModelPath(string model) =>
        model.EndsWith(".bin", StringComparison.OrdinalIgnoreCase) ? model : Path.Combine(Paths.ModelDir, $"ggml-{ParseModel(model)}.bin");

    private async Task<string> EnsureModelAsync(IProgress<string>? progress, CancellationToken token)
    {
        // A path to a ggml .bin lets people use their own, e.g. language fine-tuned, model.
        if (config.Model.EndsWith(".bin", StringComparison.OrdinalIgnoreCase))
        {
            return File.Exists(config.Model)
                ? config.Model
                : throw new FileNotFoundException(L.T($"Whisper model not found: {config.Model}", $"Whisper-Modell nicht gefunden: {config.Model}"));
        }

        var type = ParseModel(config.Model);
        var path = ModelPath(config.Model);

        if (File.Exists(path) && new FileInfo(path).Length > 1_000_000) return path;

        // Shared with other pipelines: a settings change must not restart the download.
        await ModelDownloads.RunAsync(path, async (report, cancel) =>
        {
            if (File.Exists(path) && new FileInfo(path).Length > 1_000_000) return;

            Directory.CreateDirectory(Paths.ModelDir);
            report.Report(L.T("Downloading speech model…", "Lade Sprachmodell…"));
            Log.Info($"Downloading Whisper model '{type}' to {path}");

            var temp = path + ".part";
            await using (var source = await WhisperGgmlDownloader.Default
                .GetGgmlModelAsync(type, QuantizationType.NoQuantization, cancel).ConfigureAwait(false))
            await using (var destination = File.Create(temp))
            {
                await ModelDownloads.CopyAsync(source, destination, 0, ExpectedBytes(type), report, cancel).ConfigureAwait(false);
            }

            File.Move(temp, path, overwrite: true);
            Log.Info($"Model ready: {path}");
        }, progress, token).ConfigureAwait(false);

        return path;
    }

    // The downloader does not tell the size; these are the two variants the app offers
    // (ggml files on Hugging Face). Others show megabytes instead of a percentage.
    private static long ExpectedBytes(GgmlType type) => type switch
    {
        GgmlType.LargeV3Turbo => 1_624_555_275,
        GgmlType.Small => 487_601_967,
        _ => 0,
    };

    public async Task<List<TranscriptSegment>> TranscribeAsync(
        ConvertedAudio audio,
        string speaker,
        IProgress<string>? progress,
        CancellationToken token)
    {
        var segments = new List<TranscriptSegment>();
        var modelPath = await EnsureModelAsync(progress, token).ConfigureAwait(false);

        await _gate.WaitAsync(token).ConfigureAwait(false);
        try
        {
            if (_factory is null || _loadedModelPath != modelPath)
            {
                _factory?.Dispose();
                _factory = WhisperFactory.FromPath(modelPath);
                _loadedModelPath = modelPath;
            }

            var builder = _factory.CreateBuilder()
                .WithThreads(ResolveThreadCount())
                .WithNoSpeechThreshold(0.6f)
                .WithProbabilities();

            builder = string.Equals(config.Language, "auto", StringComparison.OrdinalIgnoreCase)
                ? builder.WithLanguageDetection()
                : builder.WithLanguage(config.Language);

            await using var processor = builder.Build();
            await using var stream = File.OpenRead(audio.Path);

            await foreach (var segment in processor.ProcessAsync(stream, token).ConfigureAwait(false))
            {
                var text = Clean(segment.Text);
                if (text is null) continue;
                if (segment.Probability > 0 && segment.Probability < config.MinimumProbability) continue;
                if (audio.PeakRms(segment.Start, segment.End) < config.SilenceRmsThreshold) continue;

                segments.Add(new TranscriptSegment(speaker, segment.Start, segment.End, text));
            }
        }
        finally
        {
            _gate.Release();
        }

        Log.Info($"Transcribed '{speaker}' track: {segments.Count} segments from {audio.Duration:hh\\:mm\\:ss}.");
        return segments;
    }

    private int ResolveThreadCount() =>
        config.Threads > 0 ? config.Threads : Math.Max(1, Environment.ProcessorCount / 2);

    private static string? Clean(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return null;

        var text = BracketedNoise().Replace(raw, " ");
        text = Whitespace().Replace(text, " ").Trim();

        if (text.Length == 0) return null;
        if (Hallucinations.Contains(text, StringComparer.OrdinalIgnoreCase)) return null;

        return text;
    }

    [GeneratedRegex(@"[\[\(](?:BLANK_AUDIO|SILENCE|MUSIC|INAUDIBLE|APPLAUSE|LAUGHTER|NOISE)[\]\)]", RegexOptions.IgnoreCase)]
    private static partial Regex BracketedNoise();

    [GeneratedRegex(@"\s+")]
    private static partial Regex Whitespace();

    private static GgmlType ParseModel(string name) =>
        Enum.TryParse<GgmlType>(name, ignoreCase: true, out var parsed) ? parsed : GgmlType.SmallEn;

    public void Dispose()
    {
        _factory?.Dispose();
        _factory = null;
        _gate.Dispose();
    }
}
