using Noforgetti.Transcription;

namespace Noforgetti.Tests;

// ModelDownloads is process-wide, so these tests must not run in parallel with each other.
[Collection(nameof(ModelDownloadsTests))]
public sealed class ModelDownloadsTests
{
    private sealed class Sink : IProgress<string>
    {
        public readonly List<string> Messages = [];

        public void Report(string value)
        {
            lock (Messages) Messages.Add(value);
        }
    }

    [Fact]
    public async Task A_second_caller_joins_the_running_download_and_sees_where_it_stands()
    {
        var started = 0;
        var release = new TaskCompletionSource();
        Func<IProgress<string>, CancellationToken, Task> download = async (report, token) =>
        {
            Interlocked.Increment(ref started);
            report.Report("45 %");
            await release.Task.WaitAsync(token);
        };

        var first = ModelDownloads.RunAsync("model-a", download, null, CancellationToken.None);
        await Task.Delay(100);
        var sink = new Sink();
        var second = ModelDownloads.RunAsync("model-a", download, sink, CancellationToken.None);

        Assert.Equal(1, started);
        Assert.Contains("45 %", sink.Messages);
        release.SetResult();
        await Task.WhenAll(first, second);
    }

    [Fact]
    public async Task A_caller_that_stops_waiting_does_not_stop_the_download()
    {
        var release = new TaskCompletionSource();
        var finished = false;
        using var pipeline = new CancellationTokenSource();
        var waiting = ModelDownloads.RunAsync("model-b", async (_, token) =>
        {
            await release.Task.WaitAsync(token);
            finished = true;
        }, null, pipeline.Token);

        pipeline.Cancel(); // a settings change disposes the pipeline
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => waiting);

        var rejoined = ModelDownloads.RunAsync("model-b", (_, _) => Task.CompletedTask, null, CancellationToken.None);
        release.SetResult();
        await rejoined;
        Assert.True(finished);
    }

    [Fact]
    public async Task Picking_another_model_cancels_the_running_download()
    {
        var first = ModelDownloads.RunAsync("model-c", (_, token) => Task.Delay(Timeout.Infinite, token), null, CancellationToken.None);
        var second = ModelDownloads.RunAsync("model-d", (_, _) => Task.CompletedTask, null, CancellationToken.None);

        await second;
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => first);
    }

    [Fact]
    public async Task Progress_covers_the_whole_model_and_names_the_rate()
    {
        var sink = new Sink();
        var data = new byte[3_000_000];
        await using var source = new MemoryStream(data);
        await using var target = new MemoryStream();

        var copied = await ModelDownloads.CopyAsync(source, target, before: 3_000_000, total: 6_000_000, sink, CancellationToken.None);

        Assert.Equal(3_000_000, copied);
        Assert.Equal(data.Length, target.Length);
        Assert.StartsWith(Noforgetti.Infrastructure.L.T("Downloading speech model… 51 %", "Lade Sprachmodell… 51 %"), sink.Messages[0]);
        Assert.DoesNotContain(sink.Messages, m => m.Contains("100 %"));
    }
}
