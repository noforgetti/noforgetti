using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Noforgetti.Summaries;

namespace Noforgetti.Tests;

/// <summary>Talks to a tiny local stand-in for an OpenAI-compatible provider ("own server").</summary>
public sealed class ApiSummarizerTests : IDisposable
{
    private readonly HttpListener _server = new();
    private readonly string _endpoint;
    private readonly List<(string Path, string? Auth, string Body)> _requests = [];
    private Func<string, (int Status, string Body)> _answer = _ => (200, "{}");

    public ApiSummarizerTests()
    {
        var port = FreePort();
        _endpoint = $"http://localhost:{port}/v1";
        _server.Prefixes.Add($"http://localhost:{port}/");
        _server.Start();
        _ = ServeAsync();
    }

    public void Dispose() => _server.Close();

    private async Task ServeAsync()
    {
        while (_server.IsListening)
        {
            HttpListenerContext context;
            try
            {
                context = await _server.GetContextAsync();
            }
            catch (Exception) when (!_server.IsListening)
            {
                return;
            }

            using var reader = new StreamReader(context.Request.InputStream);
            var path = context.Request.Url!.AbsolutePath;
            var body = await reader.ReadToEndAsync();
            lock (_requests) _requests.Add((path, context.Request.Headers["Authorization"], body));
            var (status, answer) = _answer(path);
            context.Response.StatusCode = status;
            var bytes = Encoding.UTF8.GetBytes(answer);
            await context.Response.OutputStream.WriteAsync(bytes);
            context.Response.Close();
        }
    }

    private static int FreePort()
    {
        var probe = new TcpListener(IPAddress.Loopback, 0);
        probe.Start();
        var port = ((IPEndPoint)probe.LocalEndpoint).Port;
        probe.Stop();
        return port;
    }

    private SummaryConfig Config(string? key = "sk-test", string model = "local-model")
    {
        var config = new SummaryConfig { Provider = "Custom", CustomEndpoint = _endpoint + "/" };
        config.ApiModels["Custom"] = model;
        if (key is not null) config.ApiKeysProtected["Custom"] = SecretStore.Protect(key);
        return config;
    }

    private static ApiProvider Custom => ApiSummarizer.Find("custom")!;

    [Fact]
    public async Task Summary_is_requested_with_key_model_and_both_messages()
    {
        _answer = _ => (200, """{"model":"local-model-q4","choices":[{"message":{"role":"assistant","content":"### Kurzfassung\nAlles klar."},"finish_reason":"stop"}]}""");

        var (text, model) = await ApiSummarizer.SummarizeAsync(Config(), Custom, "Fasse zusammen.", "**[00:00:01] Ich:** Hallo.", CancellationToken.None);

        Assert.Equal("### Kurzfassung\nAlles klar.", text);
        Assert.Equal("local-model-q4", model);
        var request = Assert.Single(_requests);
        Assert.Equal("/v1/chat/completions", request.Path);
        Assert.Equal("Bearer sk-test", request.Auth);
        using var body = JsonDocument.Parse(request.Body);
        Assert.Equal("local-model", body.RootElement.GetProperty("model").GetString());
        var messages = body.RootElement.GetProperty("messages");
        Assert.Equal("system", messages[0].GetProperty("role").GetString());
        Assert.Equal("**[00:00:01] Ich:** Hallo.", messages[1].GetProperty("content").GetString());
        Assert.False(body.RootElement.TryGetProperty("temperature", out _));
    }

    [Fact]
    public async Task An_own_server_needs_no_key_and_a_cut_off_answer_is_marked()
    {
        _answer = _ => (200, """{"choices":[{"message":{"content":"Teil"},"finish_reason":"length"}]}""");

        var (text, model) = await ApiSummarizer.SummarizeAsync(Config(key: null), Custom, "x", "y", CancellationToken.None);

        Assert.Null(Assert.Single(_requests).Auth);
        Assert.Equal("Teil\n\n_(…)_", text);
        Assert.Equal("local-model", model);
    }

    [Fact]
    public async Task Model_list_keeps_chat_models_only_sorted_and_without_the_gemini_prefix()
    {
        _answer = _ => (200, """{"data":[{"id":"zeta-chat"},{"id":"text-embedding-3-large"},{"id":"models/gemini-pro"},{"id":"whisper-1"},{"id":"Alpha"},{"id":"zeta-chat"}]}""");

        var models = await ApiSummarizer.ListModelsAsync(Config(), Custom, CancellationToken.None);

        Assert.Equal(["Alpha", "gemini-pro", "zeta-chat"], models);
    }

    [Fact]
    public async Task Test_reports_an_unknown_model_and_a_rejected_key()
    {
        _answer = _ => (200, """{"data":[{"id":"other-model"}]}""");
        var unknown = await ApiSummarizer.TestAsync(Config(), Custom, CancellationToken.None);
        Assert.Contains("local-model", unknown);

        _answer = _ => (401, """{"error":{"message":"Incorrect API key provided: sk-te****"}}""");
        var rejected = await ApiSummarizer.TestAsync(Config(), Custom, CancellationToken.None);
        Assert.NotNull(rejected);
        Assert.DoesNotContain("sk-test", rejected);

        _answer = _ => (200, """{"data":[{"id":"local-model"}]}""");
        Assert.Null(await ApiSummarizer.TestAsync(Config(), Custom, CancellationToken.None));
    }

    [Fact]
    public async Task Provider_errors_become_short_messages()
    {
        _answer = _ => (400, """[{"error":{"code":400,"message":"Model is not supported for this request."}}]""");

        var error = await Assert.ThrowsAsync<InvalidOperationException>(() =>
            ApiSummarizer.SummarizeAsync(Config(), Custom, "x", "y", CancellationToken.None));

        Assert.Contains("Model is not supported for this request.", error.Message);
    }

    [Fact]
    public async Task Missing_address_or_key_is_explained_before_anything_is_sent()
    {
        var noAddress = Config();
        noAddress.CustomEndpoint = "";
        await Assert.ThrowsAsync<InvalidOperationException>(() => ApiSummarizer.SummarizeAsync(noAddress, Custom, "x", "y", CancellationToken.None));

        var openRouter = new SummaryConfig { Provider = "OpenRouter" };
        Assert.Equal("openrouter/auto", ApiSummarizer.ModelFor(openRouter, ApiSummarizer.Find("OpenRouter")!));
        await Assert.ThrowsAsync<InvalidOperationException>(() =>
            ApiSummarizer.SummarizeAsync(openRouter, ApiSummarizer.Find("OpenRouter")!, "x", "y", CancellationToken.None));

        Assert.Empty(_requests);
    }
}
