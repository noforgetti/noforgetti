using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.Summaries;

/// <summary>A summary provider reached with an API key over the OpenAI-compatible chat API.</summary>
/// <param name="Endpoint">Base address ending before /chat/completions; empty for "Custom" (the user enters it).</param>
/// <param name="DefaultModel">Used until the user picks one; null when the provider has no stable alias.</param>
internal sealed record ApiProvider(string Id, string Name, string Endpoint, string KeyUrl, string KeyHint, string? DefaultModel);

/// <summary>
/// Summarises through any provider that speaks the OpenAI chat-completions API: OpenRouter,
/// OpenAI, Google Gemini, Mistral, Groq, DeepSeek, xAI, or an own server such as LM Studio.
/// Claude has its own summarizer (official SDK); everything here is plain HTTP.
/// </summary>
internal static partial class ApiSummarizer
{
    public static readonly IReadOnlyList<ApiProvider> Providers =
    [
        new("OpenRouter", "OpenRouter", "https://openrouter.ai/api/v1", "https://openrouter.ai/settings/keys", "sk-or-…", "openrouter/auto"),
        new("OpenAI", "OpenAI", "https://api.openai.com/v1", "https://platform.openai.com/api-keys", "sk-…", null),
        new("Gemini", "Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "https://aistudio.google.com/apikey", "AIza…", null),
        new("Mistral", "Mistral", "https://api.mistral.ai/v1", "https://console.mistral.ai/api-keys", "", "mistral-large-latest"),
        new("Groq", "Groq", "https://api.groq.com/openai/v1", "https://console.groq.com/keys", "gsk_…", null),
        new("DeepSeek", "DeepSeek", "https://api.deepseek.com/v1", "https://platform.deepseek.com/api_keys", "sk-…", "deepseek-chat"),
        new("xAI", "xAI (Grok)", "https://api.x.ai/v1", "https://console.x.ai", "xai-…", null),
        new("Custom", L.T("Own server (OpenAI-compatible)", "Eigener Server (OpenAI-kompatibel)"), "", "", "", null),
    ];

    // Summaries of long meetings can take minutes on slow models.
    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromMinutes(10) };

    public static ApiProvider? Find(string id) => Providers.FirstOrDefault(p => p.Id.Equals(id, StringComparison.OrdinalIgnoreCase));

    public static string ModelFor(SummaryConfig config, ApiProvider provider) =>
        config.ApiModels.TryGetValue(provider.Id, out var model) && model.Length > 0 ? model : provider.DefaultModel ?? "";

    public static async Task<(string Text, string Model)> SummarizeAsync(SummaryConfig config, ApiProvider provider, string instructions, string transcript, CancellationToken token)
    {
        var model = ModelFor(config, provider);
        if (model.Length == 0) throw new InvalidOperationException(L.T($"Choose a {provider.Name} model in the settings first.", $"Wähle zuerst in den Einstellungen ein Modell von {provider.Name}."));

        // Only model and messages: temperature or max_tokens are rejected by some reasoning models.
        var body = new { model, messages = new object[] { new { role = "system", content = instructions }, new { role = "user", content = transcript } } };
        using var json = await SendAsync(config, provider, HttpMethod.Post, "/chat/completions", JsonContent.Create(body), token).ConfigureAwait(false);

        var root = json.RootElement;
        var choice = root.TryGetProperty("choices", out var choices) && choices.GetArrayLength() > 0 ? choices[0] : default;
        var text = choice.ValueKind == JsonValueKind.Object && choice.TryGetProperty("message", out var message)
                   && message.TryGetProperty("content", out var content) && content.ValueKind == JsonValueKind.String
            ? content.GetString() ?? ""
            : "";
        var answeredBy = root.TryGetProperty("model", out var m) && m.ValueKind == JsonValueKind.String ? m.GetString()! : model;
        var finish = choice.ValueKind == JsonValueKind.Object && choice.TryGetProperty("finish_reason", out var f) ? f.ToString() : "";

        Log.Info($"{provider.Name} answered with {answeredBy}: finish {finish}, {text.Length} characters");
        if (finish == "content_filter")
        {
            throw new InvalidOperationException(L.T($"{provider.Name} declined to summarise this meeting. The note was not changed.",
                                                    $"{provider.Name} hat die Zusammenfassung abgelehnt. Die Notiz wurde nicht verändert."));
        }

        if (finish == "length") text += "\n\n_(…)_";
        return (text, answeredBy);
    }

    /// <summary>Checks the key (and that the model exists) without sending a transcript or spending tokens.</summary>
    public static async Task<string?> TestAsync(SummaryConfig config, ApiProvider provider, CancellationToken token)
    {
        try
        {
            // OpenRouter lists its models without a key, so the key is checked on its own.
            if (provider.Id == "OpenRouter") (await SendAsync(config, provider, HttpMethod.Get, "/key", null, token).ConfigureAwait(false)).Dispose();

            var model = ModelFor(config, provider);
            if (model.Length == 0) return L.T("The key works. Now choose a model.", "Der Schlüssel funktioniert. Wähle jetzt ein Modell.");

            var models = await ListModelsAsync(config, provider, token).ConfigureAwait(false);
            return models.Count == 0 || models.Contains(model) || model == "openrouter/auto"
                ? null
                : L.T($"{provider.Name} does not offer the model \"{model}\".", $"{provider.Name} bietet das Modell „{model}“ nicht an.");
        }
        catch (InvalidOperationException ex)
        {
            return ex.Message;
        }
    }

    /// <summary>The chat models the key may use, sorted; tools such as embeddings or speech are left out.</summary>
    public static async Task<IReadOnlyList<string>> ListModelsAsync(SummaryConfig config, ApiProvider provider, CancellationToken token)
    {
        using var json = await SendAsync(config, provider, HttpMethod.Get, "/models", null, token).ConfigureAwait(false);
        if (!json.RootElement.TryGetProperty("data", out var data) || data.ValueKind != JsonValueKind.Array) return [];

        return [.. data.EnumerateArray()
            .Select(item => item.TryGetProperty("id", out var id) ? id.GetString() ?? "" : "")
            .Select(id => id.StartsWith("models/", StringComparison.Ordinal) ? id["models/".Length..] : id) // Gemini
            .Where(id => id.Length > 0 && !NotForChat().IsMatch(id))
            .Distinct()
            .Order(StringComparer.OrdinalIgnoreCase)];
    }

    [GeneratedRegex(@"embed|tts|whisper|transcri|dall-e|imagen|image|moderation|audio|realtime|search|davinci|babbage|aqa|veo|sora|guard", RegexOptions.IgnoreCase)]
    private static partial Regex NotForChat();

    private static async Task<JsonDocument> SendAsync(SummaryConfig config, ApiProvider provider, HttpMethod method, string path, HttpContent? content, CancellationToken token)
    {
        var endpoint = (provider.Id == "Custom" ? config.CustomEndpoint : provider.Endpoint).Trim().TrimEnd('/');
        if (!Uri.TryCreate(endpoint + path, UriKind.Absolute, out var uri) || uri.Scheme is not ("http" or "https"))
        {
            throw new InvalidOperationException(L.T("Enter the server's address first, e.g. http://localhost:1234/v1 for LM Studio.",
                                                    "Trage zuerst die Adresse des Servers ein, z. B. http://localhost:1234/v1 für LM Studio."));
        }

        using var request = new HttpRequestMessage(method, uri) { Content = content };
        var key = Key(config, provider);
        if (key.Length > 0) request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", key);
        else if (provider.Id != "Custom") throw new InvalidOperationException(L.T($"Enter your {provider.Name} API key first.", $"Trage zuerst deinen API-Schlüssel von {provider.Name} ein."));

        if (provider.Id == "OpenRouter")
        {
            // Attribution: OpenRouter shows the app's name to the user instead of an anonymous client.
            request.Headers.Add("HTTP-Referer", Project.Website);
            request.Headers.Add("X-OpenRouter-Title", "Noforgetti");
        }

        HttpResponseMessage response;
        try
        {
            response = await Http.SendAsync(request, token).ConfigureAwait(false);
        }
        catch (HttpRequestException ex)
        {
            throw Fail(provider, ex.Message, L.T($"Could not reach {provider.Name}. Check the internet connection.", $"{provider.Name} ist nicht erreichbar. Bitte die Internetverbindung prüfen."));
        }
        catch (TaskCanceledException) when (!token.IsCancellationRequested)
        {
            throw Fail(provider, "timeout", L.T($"{provider.Name} did not answer in time. Please try again.", $"{provider.Name} hat nicht rechtzeitig geantwortet. Bitte erneut versuchen."));
        }

        using (response)
        {
            var text = await response.Content.ReadAsStringAsync(token).ConfigureAwait(false);
            if (response.IsSuccessStatusCode)
            {
                try
                {
                    return JsonDocument.Parse(text);
                }
                catch (JsonException)
                {
                    throw Fail(provider, "no JSON", L.T($"{provider.Name} sent an answer Noforgetti does not understand. Is the address right?",
                                                        $"{provider.Name} hat eine Antwort geschickt, mit der Noforgetti nichts anfangen kann. Stimmt die Adresse?"));
                }
            }

            var detail = ErrorMessage(text);
            throw Fail(provider, $"HTTP {(int)response.StatusCode}", response.StatusCode switch
            {
                HttpStatusCode.Unauthorized => L.T($"{provider.Name} rejected the API key. Check it in the settings.", $"{provider.Name} hat den API-Schlüssel abgelehnt. Bitte in den Einstellungen prüfen."),
                HttpStatusCode.PaymentRequired => L.T($"The {provider.Name} account has no credit left.", $"Das Konto bei {provider.Name} hat kein Guthaben mehr."),
                HttpStatusCode.Forbidden => L.T($"{provider.Name} refused the request: {detail}", $"{provider.Name} hat die Anfrage verweigert: {detail}"),
                HttpStatusCode.NotFound => L.T($"{provider.Name} does not know this model or address: {detail}", $"{provider.Name} kennt dieses Modell oder diese Adresse nicht: {detail}"),
                HttpStatusCode.TooManyRequests => L.T($"{provider.Name}'s rate limit was reached. Please try again in a few minutes.", $"Das Anfragelimit von {provider.Name} ist erreicht. Bitte in ein paar Minuten erneut versuchen."),
                >= HttpStatusCode.InternalServerError => L.T($"{provider.Name} is not available right now. Please try again later.", $"{provider.Name} ist gerade nicht erreichbar. Bitte später erneut versuchen."),
                _ => L.T($"{provider.Name} rejected the request: {detail}", $"{provider.Name} hat die Anfrage abgelehnt: {detail}"),
            });
        }
    }

    private static string Key(SummaryConfig config, ApiProvider provider)
    {
        if (!config.ApiKeysProtected.TryGetValue(provider.Id, out var stored) || stored.Length == 0) return "";

        return SecretStore.Unprotect(stored) ?? throw new InvalidOperationException(L.T(
            $"The saved {provider.Name} API key could not be decrypted (it only works for the user who saved it). Please enter it again.",
            $"Der gespeicherte API-Schlüssel von {provider.Name} ließ sich nicht entschlüsseln (er gilt nur für den Benutzer, der ihn gespeichert hat). Bitte gib ihn erneut ein."));
    }

    /// <summary>The provider's own error text ({"error":{"message":…}}, also inside an array for Gemini), shortened.</summary>
    private static string ErrorMessage(string body)
    {
        try
        {
            using var json = JsonDocument.Parse(body);
            var root = json.RootElement.ValueKind == JsonValueKind.Array && json.RootElement.GetArrayLength() > 0 ? json.RootElement[0] : json.RootElement;
            if (root.ValueKind == JsonValueKind.Object && root.TryGetProperty("error", out var error))
            {
                var message = error.ValueKind == JsonValueKind.Object && error.TryGetProperty("message", out var m) ? m.ToString() : error.ToString();
                return Shorten(message);
            }
        }
        catch (JsonException)
        {
            // not JSON; fall through
        }

        return Shorten(body);
    }

    private static string Shorten(string text)
    {
        text = text.ReplaceLineEndings(" ").Trim();
        return text.Length <= 200 ? text : text[..200] + "…";
    }

    /// <summary>Logs without the key or the transcript; the user gets the localised message.</summary>
    private static InvalidOperationException Fail(ApiProvider provider, string reason, string message)
    {
        Log.Warn($"{provider.Name} request failed: {reason}");
        return new InvalidOperationException(message);
    }
}
