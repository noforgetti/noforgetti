using Noforgetti.Infrastructure;
using Noforgetti.Transcription;
using NAudio.MediaFoundation;
using NAudio.Wave;
using NAudio.Wave.SampleProviders;

namespace Noforgetti.Recording;

/// <summary>Shrinks a kept WAV track to AAC, verifies the result, and only then deletes the WAV.</summary>
internal static class AudioCompressor
{
    // Speech only: mono at the Windows AAC encoder's lowest rate (96 kbit/s) is ~45 MB per hour,
    // versus ~1.4 GB for the 48 kHz float stereo WAV that WASAPI hands us.
    private const int BitRate = 96_000;

    /// <summary>Returns the file to keep: the .m4a on success, otherwise the untouched WAV.</summary>
    public static string? Compress(string? wavPath)
    {
        if (wavPath is null) return null;

        var m4aPath = Path.ChangeExtension(wavPath, ".m4a");

        try
        {
            MediaFoundationApi.Startup();

            TimeSpan expected;
            using (var reader = new AudioFileReader(wavPath))
            {
                expected = reader.TotalTime;

                ISampleProvider provider = reader;
                if (provider.WaveFormat.Channels > 1) provider = new MonoDownmixSampleProvider(provider);

                // The Windows AAC encoder only accepts 44.1 or 48 kHz input.
                if (provider.WaveFormat.SampleRate is not (44100 or 48000))
                {
                    provider = new WdlResamplingSampleProvider(provider, 48000);
                }

                MediaFoundationEncoder.EncodeToAac(provider.ToWaveProvider16(), m4aPath, BitRate);
            }

            using (var check = new MediaFoundationReader(m4aPath))
            {
                if (Math.Abs((check.TotalTime - expected).TotalSeconds) > 1)
                {
                    throw new InvalidDataException($"M4A length {check.TotalTime} does not match WAV length {expected}");
                }
            }
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not compress '{Path.GetFileName(wavPath)}', keeping the WAV: {ex.Message}");
            TryDelete(m4aPath);
            return MarkKept(wavPath);
        }

        TryDelete(wavPath);
        Log.Info($"Compressed '{Path.GetFileName(wavPath)}' to {new FileInfo(m4aPath).Length / 1024} KB.");
        return m4aPath;
    }

    /// <summary>Renames a processed WAV so startup recovery does not transcribe it a second time.</summary>
    private static string MarkKept(string wavPath)
    {
        var kept = Path.ChangeExtension(wavPath, ".kept.wav");
        try
        {
            File.Move(wavPath, kept, overwrite: true);
            return kept;
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not rename '{Path.GetFileName(wavPath)}': {ex.Message}");
            return wavPath;
        }
    }

    private static void TryDelete(string path)
    {
        try
        {
            if (File.Exists(path)) File.Delete(path);
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not delete '{path}': {ex.Message}");
        }
    }
}
