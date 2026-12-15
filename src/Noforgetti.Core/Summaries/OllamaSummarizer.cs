using System.Net;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.Summaries;

/// <summary>Chats with a local Ollama server (POST /api/chat). Nothing leaves the PC.</summary>
internal static class OllamaSummarizer
{
    // A long meeting on a CPU-only PC can take many minutes per part.
    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromMinutes(30) };

    /// <summary>Characters per part: about 3 characters per token for German, with room left for the instructions and the answer.</summary>
    public static int ChunkLength(int contextTokens) => (int)(contextTokens * 3 * 0.6);

    internal static string BuildChatRequest(string model, int contextTokens, string system, string user) =>
        new JsonObject
        {
            ["model"] = model,
            ["stream"] = false,
            ["options"] = new JsonObject { ["num_ctx"] = contextTokens, ["temperature"] = 0.2 },
            ["messages"] = new JsonArray(
                new JsonObject { ["role"] = "system", ["content"] = system },
                new JsonObject { ["role"] = "user", ["content"] = user }),
        }.ToJsonString();

    public static async Task<string> ChatAsync(SummaryConfig config, string system, string user, CancellationToken token)
    {
        var endpoint = Endpoint(config);
        using var content = new StringContent(BuildChatRequest(config.OllamaModel, config.OllamaContextTokens, system, user), Encoding.UTF8, "application/json");

        try
        {
            using var response = await Http.PostAsync($"{endpoint}/api/chat", content, token).ConfigureAwait(false);
            var body = await response.Content.ReadAsStringAsync(token).ConfigureAwait(false);
            var error = ErrorOf(body);

            if (response.StatusCode == HttpStatusCode.NotFound && error is not null) throw ModelMissing(config.OllamaModel);
            if (!response.IsSuccessStatusCode || error is not null)
            {
                throw new InvalidOperationException(L.T(
                    $"Ollama reported an error ({(int)response.StatusCode}): {error ?? response.ReasonPhrase}",
                    $"Ollama meldet einen Fehler ({(int)response.StatusCode}): {error ?? response.ReasonPhrase}"));
            }

            return JsonNode.Parse(body)?["message"]?["content"]?.GetValue<string>() ?? "";
        }
        catch (HttpRequestException ex) when (ex.StatusCode is null)
        {
            throw NotRunning(endpoint, ex);
        }
        catch (TaskCanceledException ex) when (!token.IsCancellationRequested)
        {
            throw new InvalidOperationException(L.T(
                $"Ollama did not answer within {Http.Timeout.TotalMinutes:0} minutes. Try a smaller model or a smaller context.",
                $"Ollama hat nicht innerhalb von {Http.Timeout.TotalMinutes:0} Minuten geantwortet. Versuche ein kleineres Modell oder einen kleineren Kontext."), ex);
        }
        catch (JsonException ex)
        {
            throw NoOllama(endpoint, ex);
        }
    }

    public static async Task<string?> TestAsync(SummaryConfig config, CancellationToken token)
    {
        string endpoint;
        try
        {
            endpoint = Endpoint(config);
        }
        catch (InvalidOperationException ex)
        {
            return ex.Message;
        }

        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
        timeout.CancelAfter(TimeSpan.FromSeconds(10));

        try
        {
            var body = await Http.GetStringAsync($"{endpoint}/api/tags", timeout.Token).ConfigureAwait(false);
            var installed = JsonNode.Parse(body)?["models"]?.AsArray().Select(m => m?["name"]?.GetValue<string>()).ToList() ?? [];

            // "ollama pull qwen2.5" installs "qwen2.5:latest".
            var wanted = config.OllamaModel.Contains(':') ? config.OllamaModel : config.OllamaModel + ":latest";
            return installed.Contains(wanted, StringComparer.OrdinalIgnoreCase) ? null : ModelMissing(config.OllamaModel).Message;
        }
        catch (HttpRequestException ex) when (ex.StatusCode is null)
        {
            return NotRunning(endpoint, ex).Message;
        }
        catch (OperationCanceledException) when (!token.IsCancellationRequested)
        {
            return L.T($"Ollama at {endpoint} did not answer within 10 seconds.", $"Ollama unter {endpoint} hat nicht innerhalb von 10 Sekunden geantwortet.");
        }
        catch (Exception ex) when (ex is HttpRequestException or JsonException or InvalidOperationException)
        {
            return NoOllama(endpoint, ex).Message;
        }
    }

    private static string Endpoint(SummaryConfig config)
    {
        var endpoint = config.OllamaEndpoint.Trim().TrimEnd('/');
        if (Uri.TryCreate(endpoint, UriKind.Absolute, out var uri) && uri.Scheme is "http" or "https") return endpoint;

        throw new InvalidOperationException(L.T(
            $"\"{config.OllamaEndpoint}\" is not a valid Ollama address (e.g. http://localhost:11434).",
            $"„{config.OllamaEndpoint}“ ist keine gültige Ollama-Adresse (z. B. http://localhost:11434)."));
    }

    private static string? ErrorOf(string body)
    {
        try
        {
            return JsonNode.Parse(body)?["error"]?.GetValue<string>();
        }
        catch (Exception ex) when (ex is JsonException or InvalidOperationException)
        {
            return null;
        }
    }

    private static InvalidOperationException ModelMissing(string model) => new(L.T(
        $"The Ollama model \"{model}\" is not installed. Run: ollama pull {model}",
        $"Das Ollama-Modell „{model}“ ist nicht installiert. Ausführen: ollama pull {model}"));

    private static InvalidOperationException NotRunning(string endpoint, Exception inner) => new(L.T(
        $"Ollama is not running at {endpoint}. Start Ollama (https://ollama.com) or check the address.",
        $"Ollama läuft nicht unter {endpoint}. Starte Ollama (https://ollama.com) oder prüfe die Adresse."), inner);

    private static InvalidOperationException NoOllama(string endpoint, Exception inner) => new(L.T(
        $"The server at {endpoint} does not look like Ollama.",
        $"Der Server unter {endpoint} scheint kein Ollama zu sein."), inner);
}
