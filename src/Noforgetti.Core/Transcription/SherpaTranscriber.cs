using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using SherpaOnnx;

namespace Noforgetti.Transcription;

/// <summary>
/// Runs a sherpa-onnx model (Parakeet, Cohere Transcribe or Canary) over the speech regions Silero
/// VAD finds. These decoders stay tied to the audio, so bad audio yields gaps or mishearings rather
/// than Whisper's invented sentences and loops.
/// </summary>
internal sealed class SherpaTranscriber(TranscriptionConfig config, SpeechModel model) : ITranscriber
{
    private const int SampleRate = 16000;
    private const int VadWindow = 512;

    private const string VadUrl = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx";
    private static string VadPath => Path.Combine(Paths.ModelDir, "silero_vad.onnx");

    private readonly SemaphoreSlim _gate = new(1, 1);
    private OfflineRecognizer? _recognizer;

    public async Task<List<TranscriptSegment>> TranscribeAsync(
        ConvertedAudio audio,
        string speaker,
        IProgress<string>? progress,
        CancellationToken token)
    {
        await PrepareAsync(progress, token).ConfigureAwait(false);

        var segments = new List<TranscriptSegment>();
        await _gate.WaitAsync(token).ConfigureAwait(false);
        try
        {
            _recognizer ??= new OfflineRecognizer(CreateRecognizerConfig());

            using var vad = new VoiceActivityDetector(CreateVadConfig(), 60);
            foreach (var window in PcmWav.ReadMonoBlocks(audio.Path, VadWindow))
            {
                token.ThrowIfCancellationRequested();
                vad.AcceptWaveform(window);
                Drain(vad, audio, speaker, segments);
            }

            vad.Flush();
            Drain(vad, audio, speaker, segments);
        }
        finally
        {
            _gate.Release();
        }

        Log.Info($"Transcribed '{speaker}' track with {model.Name}: {segments.Count} segments from {audio.Duration:hh\\:mm\\:ss}.");
        return segments;
    }

    private void Drain(VoiceActivityDetector vad, ConvertedAudio audio, string speaker, List<TranscriptSegment> segments)
    {
        while (!vad.IsEmpty())
        {
            var speech = vad.Front();
            var samples = speech.Samples;
            var start = TimeSpan.FromSeconds((double)speech.Start / SampleRate);
            var end = start + TimeSpan.FromSeconds((double)samples.Length / SampleRate);
            vad.Pop();

            if (model.Family == ModelFamily.Cohere)
            {
                // Cohere makes up stock phrases for sub-second noise; this also drops a
                // lone short "ja". Revisit with Cohere Transcribe 2 in a newer sherpa-onnx.
                if (end - start < TimeSpan.FromSeconds(0.8)) continue;

                // sherpa-onnx caps Cohere at 6 tokens per second of audio, which cuts fast speech
                // mid-word. Trailing silence raises the cap without adding text.
                samples = Pad(samples, before: 0.2, after: 2.0);
            }

            using var stream = _recognizer!.CreateStream();
            stream.AcceptWaveform(SampleRate, samples);
            _recognizer.Decode(stream);

            var text = stream.Result.Text.Trim();
            if (text.Length == 0) continue;
            if (audio.PeakRms(start, end) < config.SilenceRmsThreshold) continue;

            segments.Add(new TranscriptSegment(speaker, start, end, text));
        }
    }

    private static float[] Pad(float[] samples, double before, double after)
    {
        var lead = (int)(before * SampleRate);
        var padded = new float[lead + samples.Length + (int)(after * SampleRate)];
        samples.CopyTo(padded, lead);
        return padded;
    }

    private OfflineRecognizerConfig CreateRecognizerConfig()
    {
        string ModelFile(string name) => Path.Combine(model.Dir, name);
        var language = model.LanguageFor(config.Language);

        var c = new OfflineRecognizerConfig();
        var m = c.ModelConfig;
        switch (model.Family)
        {
            case ModelFamily.Transducer:
                m.Transducer.Encoder = ModelFile("encoder.int8.onnx");
                m.Transducer.Decoder = ModelFile("decoder.int8.onnx");
                m.Transducer.Joiner = ModelFile("joiner.int8.onnx");
                m.ModelType = "nemo_transducer";
                break;
            case ModelFamily.Canary:
                m.Canary.Encoder = ModelFile("encoder.int8.onnx");
                m.Canary.Decoder = ModelFile("decoder.int8.onnx");
                m.Canary.SrcLang = language;
                m.Canary.TgtLang = language;
                m.Canary.UsePnc = 1;
                break;
            case ModelFamily.Cohere:
                m.CohereTranscribe.Encoder = ModelFile("encoder.int8.onnx");
                m.CohereTranscribe.Decoder = ModelFile("decoder.int8.onnx");
                m.CohereTranscribe.Language = language;
                m.CohereTranscribe.UsePunct = 1;
                m.CohereTranscribe.UseItn = 1;
                break;
            case ModelFamily.SenseVoice:
                m.SenseVoice.Model = ModelFile("model.int8.onnx");
                m.SenseVoice.Language = language; // "auto" detects among zh, yue, ja, ko and en
                m.SenseVoice.UseInverseTextNormalization = 1; // digits and punctuation
                break;
            case ModelFamily.Omnilingual:
                m.Omnilingual.Model = ModelFile("model.int8.onnx");
                break;
        }

        m.Tokens = ModelFile("tokens.txt");
        // Half the logical processors: on hybrid CPUs that is the performance cores, and more
        // threads measured 2x slower.
        m.NumThreads = config.Threads > 0 ? config.Threads : Math.Max(1, Environment.ProcessorCount / 2);
        c.ModelConfig = m; // OfflineModelConfig is a struct: write the copy back.
        c.DecodingMethod = "greedy_search";

        Log.Info($"Loading {model.Name}" + (model.DetectsLanguage ? "." : $" for language '{language}'."));
        return c;
    }

    private static VadModelConfig CreateVadConfig()
    {
        var c = new VadModelConfig();
        c.SileroVad.Model = VadPath;
        // Fixed VAD tuning; move to config if far-end VoIP speech gets clipped.
        c.SileroVad.Threshold = 0.4f;
        c.SileroVad.MinSilenceDuration = 0.5f;
        c.SileroVad.MinSpeechDuration = 0.25f;
        // Short regions keep timestamps fine-grained for the echo filter; the note merges them back.
        c.SileroVad.MaxSpeechDuration = 15f;
        c.SileroVad.WindowSize = VadWindow;
        c.SampleRate = SampleRate;
        c.NumThreads = 1;
        return c;
    }

    /// <summary>Downloads what is missing of the model, or joins a download already running.</summary>
    public Task PrepareAsync(IProgress<string>? progress, CancellationToken token) =>
        Missing().Count == 0 ? Task.CompletedTask : ModelDownloads.RunAsync(model.Dir, DownloadMissingAsync, progress, token);

    private List<(string Url, string Path)> Missing() => model.Files
        .Select(file => (Url: model.BaseUrl + file, Path: Path.Combine(model.Dir, file)))
        .Append((Url: VadUrl, Path: VadPath))
        .Where(d => !File.Exists(d.Path))
        .ToList();

    private async Task DownloadMissingAsync(IProgress<string> progress, CancellationToken token)
    {
        var missing = Missing();
        if (missing.Count == 0) return;

        Directory.CreateDirectory(model.Dir);
        progress.Report(L.T("Downloading speech model…", "Lade Sprachmodell…"));

        using var http = new HttpClient { Timeout = Timeout.InfiniteTimeSpan };

        // An archive model brings its files in one download; the voice detector still comes on its own.
        var archive = model.Archive is not null && missing.Any(d => d.Path != VadPath);
        var single = missing.Where(d => !archive || d.Path == VadPath).ToList();

        // Sizes first, so the progress covers the whole model instead of restarting for each file.
        long total = archive ? await SizeAsync(http, model.Archive!, token).ConfigureAwait(false) : 0;
        foreach (var (url, _) in single) total += await SizeAsync(http, url, token).ConfigureAwait(false);

        long before = 0;
        if (archive) before += await DownloadArchiveAsync(http, total, progress, token).ConfigureAwait(false);
        foreach (var (url, path) in single)
        {
            Log.Info($"Downloading {url}");
            before += await DownloadAsync(http, url, path, before, total, progress, token).ConfigureAwait(false);
        }

        Log.Info($"{model.Name} ready: {model.Dir}");
    }

    /// <summary>Downloads the model's .tar.bz2, unpacks its files into the model folder and checks their hashes.</summary>
    private async Task<long> DownloadArchiveAsync(HttpClient http, long total, IProgress<string> progress, CancellationToken token)
    {
        var archive = Path.Combine(model.Dir, "download.tar.bz2");
        var unpack = Path.Combine(model.Dir, "unpack");
        Log.Info($"Downloading {model.Archive}");
        var copied = await DownloadAsync(http, model.Archive!, archive, 0, total, progress, token).ConfigureAwait(false);

        progress.Report(L.T("Downloading speech model… 99 % · unpacking", "Lade Sprachmodell… 99 % · entpacke"));
        if (Directory.Exists(unpack)) Directory.Delete(unpack, recursive: true);
        Directory.CreateDirectory(unpack);
        try
        {
            await UntarAsync(archive, unpack, token).ConfigureAwait(false);
            for (var i = 0; i < model.Files.Length; i++)
            {
                var file = model.Files[i];
                var found = Directory.EnumerateFiles(unpack, file, SearchOption.AllDirectories).FirstOrDefault()
                    ?? throw new InvalidDataException($"{file} is missing from {model.Archive}");
                if (model.Sha256 is { } hashes && !HashMatches(found, hashes[i]))
                {
                    throw new InvalidDataException(L.T($"The download of {model.Name} is not the expected file. Nothing was installed.",
                                                       $"Der Download von {model.Name} ist nicht die erwartete Datei. Es wurde nichts installiert."));
                }

                File.Move(found, Path.Combine(model.Dir, file), overwrite: true);
            }
        }
        finally
        {
            if (Directory.Exists(unpack)) Directory.Delete(unpack, recursive: true);
            File.Delete(archive);
        }

        return copied;
    }

    private static bool HashMatches(string path, string expected)
    {
        using var stream = File.OpenRead(path);
        return Convert.ToHexStringLower(System.Security.Cryptography.SHA256.HashData(stream)) == expected;
    }

    /// <summary>Windows 10 (1803+) and 11, macOS and Linux all ship a tar that reads .tar.bz2.</summary>
    private static async Task UntarAsync(string archive, string target, CancellationToken token)
    {
        var tar = OperatingSystem.IsWindows() ? Path.Combine(Environment.SystemDirectory, "tar.exe") : "tar";
        var start = new System.Diagnostics.ProcessStartInfo(tar) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardError = true };
        foreach (var argument in new[] { "-xjf", archive, "-C", target }) start.ArgumentList.Add(argument);

        using var process = System.Diagnostics.Process.Start(start) ?? throw new InvalidOperationException("tar could not be started.");
        var error = await process.StandardError.ReadToEndAsync(token).ConfigureAwait(false);
        await process.WaitForExitAsync(token).ConfigureAwait(false);
        if (process.ExitCode != 0) throw new InvalidDataException($"tar exited with {process.ExitCode}: {error.Trim()}");
    }

    private static async Task<long> SizeAsync(HttpClient http, string url, CancellationToken token)
    {
        using var request = new HttpRequestMessage(HttpMethod.Head, url);
        using var response = await http.SendAsync(request, token).ConfigureAwait(false);
        return response.IsSuccessStatusCode ? response.Content.Headers.ContentLength ?? 0 : 0;
    }

    private static async Task<long> DownloadAsync(HttpClient http, string url, string path, long before, long total, IProgress<string> progress, CancellationToken token)
    {
        using var response = await http.GetAsync(url, HttpCompletionOption.ResponseHeadersRead, token).ConfigureAwait(false);
        response.EnsureSuccessStatusCode();

        var temp = path + ".part";
        long copied;
        await using (var source = await response.Content.ReadAsStreamAsync(token).ConfigureAwait(false))
        await using (var destination = File.Create(temp))
        {
            copied = await ModelDownloads.CopyAsync(source, destination, before, total, progress, token).ConfigureAwait(false);
        }

        // Only a complete download gets the final name, so an interrupted one is retried.
        File.Move(temp, path, overwrite: true);
        return copied;
    }

    public void Dispose()
    {
        _recognizer?.Dispose();
        _recognizer = null;
        _gate.Dispose();
    }
}
