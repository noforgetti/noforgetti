using System.Diagnostics;
using System.Globalization;
using Noforgetti.Infrastructure;

namespace Noforgetti.Transcription;

/// <summary>
/// One speech-model download at a time, independent of the pipeline that asked for it. Changing
/// any setting rebuilds the pipeline, and that must not restart a download of several gigabytes:
/// the new pipeline joins the running download. Asking for another model cancels it.
/// </summary>
internal static class ModelDownloads
{
    private static readonly Lock Gate = new();
    private static string? _key;
    private static Task? _running;
    private static CancellationTokenSource? _cancel;
    private static IProgress<string>? _listener;

    /// <summary>
    /// Runs <paramref name="download"/> for <paramref name="key"/> (a model folder or file), or joins
    /// it when it is already running. <paramref name="token"/> only stops this caller's waiting.
    /// </summary>
    public static Task RunAsync(string key, Func<IProgress<string>, CancellationToken, Task> download, IProgress<string>? progress, CancellationToken token)
    {
        lock (Gate)
        {
            _listener = progress; // the newest pipeline shows the progress
            if (_key == key && _running is { IsCompleted: false })
            {
                // Joining: show where the download stands now, not only at its next step.
                if (Forwarder.Instance.Last is { } last) progress?.Report(last);
            }
            else
            {
                Forwarder.Instance.Last = null;
                _cancel?.Cancel();
                _cancel = new CancellationTokenSource();
                var cancel = _cancel.Token;
                _key = key;
                _running = Task.Run(() => download(Forwarder.Instance, cancel), cancel);
            }

            return _running.WaitAsync(token);
        }
    }

    /// <summary>Stops the running download, e.g. when the user picked a model by mistake.</summary>
    public static void Cancel()
    {
        lock (Gate)
        {
            _cancel?.Cancel();
            _key = null;
            Forwarder.Instance.Last = null;
        }
    }

    /// <summary>
    /// Copies one file of a download and reports "Downloading speech model… 45 % · 3,9 MB/s" whenever
    /// the percentage changes (about once a second when the size is unknown). <paramref name="before"/>
    /// and <paramref name="total"/> cover the whole model, so the bar does not restart per file.
    /// </summary>
    /// <returns>The bytes copied.</returns>
    public static async Task<long> CopyAsync(Stream source, Stream destination, long before, long total, IProgress<string> progress, CancellationToken token)
    {
        var buffer = new byte[1 << 16];
        long done = 0, doneAtLastRate = 0;
        var lastPercent = -1;
        var rateClock = Stopwatch.StartNew();
        var reportClock = Stopwatch.StartNew();
        var rate = 0.0; // bytes per second, smoothed so the readout does not jump
        int read;

        while ((read = await source.ReadAsync(buffer, token).ConfigureAwait(false)) > 0)
        {
            await destination.WriteAsync(buffer.AsMemory(0, read), token).ConfigureAwait(false);
            done += read;

            var percent = total > 0 ? (int)Math.Min(99, (before + done) * 100 / total) : -1;
            if (total > 0 ? percent == lastPercent : reportClock.ElapsedMilliseconds < 1000) continue;
            lastPercent = percent;
            reportClock.Restart();

            var seconds = rateClock.Elapsed.TotalSeconds;
            if (seconds > 0.2)
            {
                var now = (done - doneAtLastRate) / seconds;
                rate = rate == 0 ? now : rate * 0.7 + now * 0.3;
                doneAtLastRate = done;
                rateClock.Restart();
            }

            var amount = total > 0 ? $"{percent} %" : $"{(before + done) / 1_000_000} MB";
            var speed = rate > 0 ? $" · {FormatRate(rate)}" : "";
            progress.Report(L.T($"Downloading speech model… {amount}{speed}", $"Lade Sprachmodell… {amount}{speed}"));
        }

        return done;
    }

    internal static string FormatRate(double bytesPerSecond)
    {
        var culture = L.German ? CultureInfo.GetCultureInfo("de-DE") : CultureInfo.InvariantCulture;
        return bytesPerSecond >= 1_000_000
            ? (bytesPerSecond / 1_000_000).ToString("0.0", culture) + " MB/s"
            : (bytesPerSecond / 1_000).ToString("0", culture) + " KB/s";
    }

    private sealed class Forwarder : IProgress<string>
    {
        public static readonly Forwarder Instance = new();

        public volatile string? Last;

        public void Report(string value)
        {
            Last = value;
            Volatile.Read(ref _listener)?.Report(value);
        }
    }
}
