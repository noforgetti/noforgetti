using Noforgetti.Infrastructure;

namespace Noforgetti.Transcription;

/// <summary>Speech models on disk: which ones the chosen engine does not need, and freeing that space.</summary>
internal static class ModelStorage
{
    /// <summary>Everything in the model folder except the selected engine's model and the shared VAD.</summary>
    public static List<string> Unused(string engine, string whisperModel)
    {
        if (!Directory.Exists(Paths.ModelDir)) return [];

        var keep = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            Path.Combine(Paths.ModelDir, "silero_vad.onnx"),
            SpeechModel.For(engine)?.Dir ?? WhisperTranscriber.ModelPath(whisperModel),
        };

        return [.. Directory.EnumerateFileSystemEntries(Paths.ModelDir).Where(path => !keep.Contains(path))];
    }

    public static long SizeOf(string path) => Directory.Exists(path)
        ? new DirectoryInfo(path).EnumerateFiles("*", SearchOption.AllDirectories).Sum(file => file.Length)
        : File.Exists(path) ? new FileInfo(path).Length : 0;

    /// <summary>Deletes what is unused; files still loaded by a running transcription are skipped. Returns how many went.</summary>
    public static int DeleteUnused(string engine, string whisperModel)
    {
        var deleted = 0;
        foreach (var path in Unused(engine, whisperModel))
        {
            try
            {
                if (Directory.Exists(path)) Directory.Delete(path, recursive: true);
                else File.Delete(path);
                deleted++;
                Log.Info($"Deleted unused model: {path}");
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                Log.Warn($"Could not delete {path}: {ex.Message}");
            }
        }

        return deleted;
    }

    /// <summary>"670 MB" or "2,9 GB" in the current culture.</summary>
    public static string FormatSize(long bytes)
    {
        var megabytes = bytes / 1_000_000;
        return megabytes >= 1000 ? $"{megabytes / 1000.0:0.0} GB" : $"{Math.Max(megabytes, bytes > 0 ? 1 : 0)} MB";
    }
}
