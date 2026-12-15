using System.IO.Compression;
using System.Net;
using System.Net.Sockets;
using System.Text;
using Noforgetti.Configuration;
using Noforgetti.Feedback;

namespace Noforgetti.Tests;

public class FeedbackServiceTests
{
    [Fact]
    public void FactsNameVersionSystemAndArchitecture()
    {
        var facts = FeedbackService.Facts(new AppConfig(), "1.2.3");

        Assert.Equal("1.2.3", facts.Single(f => f.Key == "version").Value);
        Assert.StartsWith("Windows", facts.Single(f => f.Key == "os").Value);
        Assert.Matches("x64|ARM64|x86", facts.Single(f => f.Key == "arch").Value);
        Assert.DoesNotContain(facts, f => f.Value.Contains(Environment.MachineName, StringComparison.OrdinalIgnoreCase));
        Assert.DoesNotContain(facts, f => f.Value.Contains(Environment.UserName, StringComparison.OrdinalIgnoreCase));
    }

    [Fact]
    public void BugFormIsFilledInAndEscaped()
    {
        var url = FeedbackService.BugFormUrl("Summary & notes: broken?", FeedbackService.Facts(new AppConfig(), "1.2.3"));

        Assert.StartsWith("https://github.com/noforgetti/noforgetti/issues/new?template=bug_report.yml", url);
        Assert.Contains("&version=1.2.3", url);
        Assert.Contains(Uri.EscapeDataString("Summary & notes: broken?"), url);
        Assert.DoesNotContain(" ", url);
    }

    [Fact]
    public void NewIdeaOpensTheIdeasCategoryWithTheTitle()
    {
        Assert.Equal("https://github.com/noforgetti/noforgetti/discussions/new?category=ideas&title=Record%20Slack%20huddles",
            FeedbackService.NewIdeaUrl("  Record Slack huddles "));
        Assert.EndsWith("category=ideas", FeedbackService.NewIdeaUrl(""));
    }

    /// <summary>
    /// What actually leaves the PC: a fake Sentry receives the report. It must carry the message, the
    /// kind and the facts shown in the window, and must not carry the user's or the computer's name.
    /// </summary>
    [Fact]
    public async Task SendsOnlyTheMessageAndTheShownFacts()
    {
        using var server = new FakeSentry();
        Environment.SetEnvironmentVariable("NOFORGETTI_FEEDBACK_DSN", $"http://publickey@127.0.0.1:{server.Port}/1");
        try
        {
            var facts = FeedbackService.Facts(new AppConfig(), "1.2.3");
            var error = await FeedbackService.SendAsync("problem", "The summary button does nothing.", "anna@example.com", facts, includeLog: false);

            Assert.Null(error);
            var body = await server.Envelope.Task.WaitAsync(TimeSpan.FromSeconds(20));
            Assert.Contains("The summary button does nothing.", body);
            Assert.Contains("anna@example.com", body);
            Assert.Contains("\"kind\":\"problem\"", body);
            Assert.Contains("1.2.3", body);
            Assert.DoesNotContain(Environment.MachineName, body, StringComparison.OrdinalIgnoreCase);
            Assert.DoesNotContain(Environment.UserName, body, StringComparison.OrdinalIgnoreCase);

            // Nothing the window does not mention: no installation ID, time zone, boot time or statistics.
            Assert.Contains("\"id\":\"anonymous\"", body);
            Assert.Contains("\"ip_address\":\"127.0.0.1\"", body);
            foreach (var extra in new[] { "timezone", "boot_time", "Memory Info", "ThreadPool", "Current Culture", "modules" }) Assert.DoesNotContain(extra, body);
        }
        finally
        {
            Environment.SetEnvironmentVariable("NOFORGETTI_FEEDBACK_DSN", null);
        }
    }

    [Fact]
    public async Task ReportsWhenTheServiceCannotBeReached()
    {
        var port = FreePort();
        Environment.SetEnvironmentVariable("NOFORGETTI_FEEDBACK_DSN", $"http://publickey@127.0.0.1:{port}/1");
        try
        {
            var error = await FeedbackService.SendAsync("problem", "Hello", null, FeedbackService.Facts(new AppConfig(), "1.2.3"), includeLog: false);
            Assert.NotNull(error);
        }
        finally
        {
            Environment.SetEnvironmentVariable("NOFORGETTI_FEEDBACK_DSN", null);
        }
    }

    [Fact]
    public void ScrubRemovesNamesTitlesAndPersonalPaths()
    {
        var profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        var text = $"Recording started: 'Anna Beispiel - Müller GmbH' (system: True). Could not open {profile}\\Documents\\Noforgetti\\2026-12\\2026-12-14 1645 Budget.md for mail anna@example.com on {Environment.MachineName} as {Environment.UserName}";

        var clean = ErrorReports.Scrub(text);

        Assert.DoesNotContain("Anna Beispiel", clean);
        Assert.DoesNotContain("Budget", clean);
        Assert.DoesNotContain("anna@example.com", clean);
        Assert.DoesNotContain(profile, clean, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain(Environment.MachineName, clean, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain(Environment.UserName, clean, StringComparison.OrdinalIgnoreCase);
        Assert.Contains("Recording started: '…'", clean);
        Assert.Contains("%USERPROFILE%\\…\\….md", clean);
    }

    [Fact]
    public void StackKeepsMethodsAndSourceFiles()
    {
        var stack = "System.IO.IOException: The process cannot access the file.\n   at Noforgetti.Pipeline.MeetingPipeline.ProcessAsync() in D:\\a\\noforgetti\\noforgetti\\src\\Noforgetti.Core\\Pipeline\\MeetingPipeline.cs:line 390";

        var clean = ErrorReports.ScrubStack(stack);

        Assert.Contains("Noforgetti.Pipeline.MeetingPipeline.ProcessAsync()", clean);
        Assert.Contains("MeetingPipeline.cs:line 390", clean);
    }

    [Fact]
    public void CrashesAreKeptForTheNextStartAndOthersOfferedOncePerSession()
    {
        var offered = new List<ErrorReport>();
        void Collect(ErrorReport r) => offered.Add(r);
        ErrorReports.Offered += Collect;
        try
        {
            ErrorReports.Record(new InvalidOperationException("boom"), "test-crash", fatal: true);
            Assert.Empty(offered);
            Assert.True(ErrorReports.Pending is { Fatal: true, Where: "test-crash" });

            ErrorReports.Record(new InvalidOperationException("one"), "test-offer");
            ErrorReports.Record(new InvalidOperationException("two"), "test-offer");
            Assert.Single(offered);
            Assert.Equal("one", offered[0].Message);
        }
        finally
        {
            ErrorReports.Offered -= Collect;
            ErrorReports.Discard();
        }
    }

    [Fact]
    public async Task ErrorReportCarriesTheStackButNoPersonalData()
    {
        using var server = new FakeSentry();
        Environment.SetEnvironmentVariable("NOFORGETTI_FEEDBACK_DSN", $"http://publickey@127.0.0.1:{server.Port}/1");
        try
        {
            Exception thrown;
            try { throw new InvalidOperationException($"Could not write '{Environment.UserName} weekly'"); }
            catch (InvalidOperationException ex) { thrown = ex; }
            ErrorReports.Record(thrown, "test-send");
            var report = ErrorReports.Pending!;

            var error = await ErrorReports.SendAsync(report, new AppConfig());

            Assert.Null(error);
            var body = await server.Envelope.Task.WaitAsync(TimeSpan.FromSeconds(20));
            Assert.Contains("System.InvalidOperationException", body);
            Assert.Contains("ErrorReportCarriesTheStackButNoPersonalData", body);
            Assert.Contains("\"where\":\"test-send\"", body);
            Assert.Contains("\"id\":\"anonymous\"", body);
            Assert.Contains("\"ip_address\":\"127.0.0.1\"", body);
            Assert.DoesNotContain(Environment.MachineName, body, StringComparison.OrdinalIgnoreCase);
            Assert.DoesNotContain(Environment.UserName, body, StringComparison.OrdinalIgnoreCase);
            foreach (var extra in new[] { "timezone", "boot_time", "Memory Info", "modules" }) Assert.DoesNotContain(extra, body);
            Assert.Null(ErrorReports.Pending); // sent reports are not offered again
        }
        finally
        {
            Environment.SetEnvironmentVariable("NOFORGETTI_FEEDBACK_DSN", null);
            ErrorReports.Discard();
        }
    }

    private static int FreePort()
    {
        var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        var port = ((IPEndPoint)listener.LocalEndpoint).Port;
        listener.Stop();
        return port;
    }

    /// <summary>Answers every request with 200 and keeps the first envelope it receives (gzip or plain).</summary>
    private sealed class FakeSentry : IDisposable
    {
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly CancellationTokenSource _stop = new();

        public FakeSentry()
        {
            _listener.Start();
            _ = Task.Run(AcceptAsync);
        }

        public int Port => ((IPEndPoint)_listener.LocalEndpoint).Port;

        public TaskCompletionSource<string> Envelope { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);

        private async Task AcceptAsync()
        {
            while (!_stop.IsCancellationRequested)
            {
                TcpClient client;
                try { client = await _listener.AcceptTcpClientAsync(_stop.Token); }
                catch (OperationCanceledException) { return; }
                _ = Task.Run(() => HandleAsync(client));
            }
        }

        private async Task HandleAsync(TcpClient client)
        {
            using (client)
            {
                var stream = client.GetStream();
                var head = new StringBuilder();
                var buffer = new byte[1];
                while (!head.ToString().EndsWith("\r\n\r\n", StringComparison.Ordinal) && await stream.ReadAsync(buffer) == 1) head.Append((char)buffer[0]);

                var headers = head.ToString();
                var length = 0;
                var gzip = false;
                var chunked = false;
                foreach (var line in headers.Split("\r\n"))
                {
                    if (line.StartsWith("Content-Length:", StringComparison.OrdinalIgnoreCase)) length = int.Parse(line[15..].Trim());
                    if (line.StartsWith("Content-Encoding:", StringComparison.OrdinalIgnoreCase) && line.Contains("gzip", StringComparison.OrdinalIgnoreCase)) gzip = true;
                    if (line.StartsWith("Transfer-Encoding:", StringComparison.OrdinalIgnoreCase) && line.Contains("chunked", StringComparison.OrdinalIgnoreCase)) chunked = true;
                }

                var body = chunked ? await ReadChunkedAsync(stream) : await ReadExactAsync(stream, length);
                if (headers.StartsWith("POST", StringComparison.Ordinal) && body.Length > 0)
                {
                    if (gzip)
                    {
                        using var unzip = new GZipStream(new MemoryStream(body), CompressionMode.Decompress);
                        using var plain = new MemoryStream();
                        await unzip.CopyToAsync(plain);
                        body = plain.ToArray();
                    }

                    Envelope.TrySetResult(Encoding.UTF8.GetString(body));
                }

                var reply = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
                await stream.WriteAsync(reply);
            }
        }

        private static async Task<byte[]> ReadExactAsync(NetworkStream stream, int length)
        {
            var data = new byte[length];
            var read = 0;
            while (read < length)
            {
                var n = await stream.ReadAsync(data.AsMemory(read));
                if (n == 0) break;
                read += n;
            }

            return data;
        }

        private static async Task<byte[]> ReadChunkedAsync(NetworkStream stream)
        {
            var result = new MemoryStream();
            while (true)
            {
                var sizeLine = new StringBuilder();
                var b = new byte[1];
                while (!sizeLine.ToString().EndsWith("\r\n", StringComparison.Ordinal) && await stream.ReadAsync(b) == 1) sizeLine.Append((char)b[0]);
                var size = Convert.ToInt32(sizeLine.ToString().Trim(), 16);
                if (size == 0) return result.ToArray();
                result.Write(await ReadExactAsync(stream, size));
                await ReadExactAsync(stream, 2); // the CRLF after each chunk
            }
        }

        public void Dispose()
        {
            _stop.Cancel();
            _listener.Stop();
        }
    }
}
