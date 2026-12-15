using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text;
using System.Text.Json;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.Summaries;

/// <summary>
/// Summarises through OpenAI's Responses API, paid from the user's ChatGPT plan ("Sign in with
/// ChatGPT"). Like Claude, this sends the transcript to the provider.
/// </summary>
internal static class ChatGptSummarizer
{
    // Headers must arrive within this; the stream itself may take longer (see SummarizeAsync).
    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromMinutes(2) };

    internal sealed record Model(string Slug, string Name);

    public static async Task<(string Text, string Model)> SummarizeAsync(SummaryConfig config, string instructions, string transcript, CancellationToken token)
    {
        var model = await ResolveModelAsync(config, token).ConfigureAwait(false);

        // A long meeting can take minutes to summarise; give up after 15 so nothing hangs forever.
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(token);
        limit.CancelAfter(TimeSpan.FromMinutes(15));

        for (var attempt = 0; ; attempt++)
        {
            var access = await ChatGptAccount.GetAccessTokenAsync(token).ConfigureAwait(false);
            using var request = new HttpRequestMessage(HttpMethod.Post, ChatGptAccount.Resource + "/responses")
            {
                // Plan usage requires store=false and stream=true; system messages go into "instructions".
                Content = JsonContent.Create(new
                {
                    model,
                    instructions,
                    input = new[] { new { role = "user", content = transcript } },
                    store = false,
                    stream = true,
                }),
            };
            request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", access);

            HttpResponseMessage response;
            try
            {
                response = await Http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, limit.Token).ConfigureAwait(false);
            }
            catch (Exception ex) when (ex is HttpRequestException || (ex is TaskCanceledException && !token.IsCancellationRequested))
            {
                throw Problem($"ChatGPT could not be reached ({ex.Message}).", $"ChatGPT ist nicht erreichbar ({ex.Message}).");
            }

            using (response)
            {
                if (!response.IsSuccessStatusCode)
                {
                    var body = await response.Content.ReadAsStringAsync(token).ConfigureAwait(false);
                    var (code, message) = ReadError(body);
                    // Short outages are worth two more tries; everything else is reported at once.
                    if (attempt < 2 && (int)response.StatusCode == 503)
                    {
                        Log.Warn($"ChatGPT unavailable ({code ?? message}), retrying.");
                        await Task.Delay(TimeSpan.FromSeconds(attempt == 0 ? 5 : 20), token).ConfigureAwait(false);
                        continue;
                    }

                    throw Failure((int)response.StatusCode, code, message);
                }

                try
                {
                    await using var stream = await response.Content.ReadAsStreamAsync(limit.Token).ConfigureAwait(false);
                    var text = await ReadStreamAsync(stream, limit.Token).ConfigureAwait(false);
                    Log.Info($"ChatGPT ({model}) answered with {text.Length} characters.");
                    return (text, model);
                }
                catch (OperationCanceledException) when (!token.IsCancellationRequested)
                {
                    throw Problem("ChatGPT took longer than 15 minutes. The note was not changed.", "ChatGPT hat länger als 15 Minuten gebraucht. Die Notiz wurde nicht verändert.");
                }
                catch (Exception ex) when (ex is IOException or HttpRequestException or JsonException)
                {
                    throw Problem($"The connection to ChatGPT broke off ({ex.Message}).", $"Die Verbindung zu ChatGPT ist abgebrochen ({ex.Message}).");
                }
            }
        }
    }

    /// <summary>Signed in, and the chosen model is available. Returns null when all is well.</summary>
    public static async Task<string?> TestAsync(SummaryConfig config, CancellationToken token)
    {
        try
        {
            var models = await ListModelsAsync(token).ConfigureAwait(false);
            if (models.Count == 0) return L.T("ChatGPT offers no model for your plan.", "ChatGPT bietet für dein Abo kein Modell an.");
            if (config.ChatGptModel.Length > 0 && models.All(m => m.Slug != config.ChatGptModel))
            {
                return L.T($"The model {config.ChatGptModel} is not available any more. Pick another one.",
                           $"Das Modell {config.ChatGptModel} ist nicht mehr verfügbar. Wähle ein anderes.");
            }

            return null;
        }
        catch (InvalidOperationException ex)
        {
            return ex.Message;
        }
    }

    /// <summary>The models the signed-in plan offers, in OpenAI's order.</summary>
    public static async Task<IReadOnlyList<Model>> ListModelsAsync(CancellationToken token)
    {
        var access = await ChatGptAccount.GetAccessTokenAsync(token).ConfigureAwait(false);
        using var request = new HttpRequestMessage(HttpMethod.Get, ChatGptAccount.Resource + "/models");
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", access);

        try
        {
            using var response = await Http.SendAsync(request, token).ConfigureAwait(false);
            var body = await response.Content.ReadAsStringAsync(token).ConfigureAwait(false);
            if (!response.IsSuccessStatusCode)
            {
                var (code, message) = ReadError(body);
                throw Failure((int)response.StatusCode, code, message);
            }

            return ParseModels(body);
        }
        catch (Exception ex) when (ex is HttpRequestException || (ex is TaskCanceledException && !token.IsCancellationRequested))
        {
            throw Problem($"ChatGPT could not be reached ({ex.Message}).", $"ChatGPT ist nicht erreichbar ({ex.Message}).");
        }
    }

    private static async Task<string> ResolveModelAsync(SummaryConfig config, CancellationToken token)
    {
        if (config.ChatGptModel.Length > 0) return config.ChatGptModel;

        // Nothing picked yet: take the first model OpenAI lists for this plan.
        var models = await ListModelsAsync(token).ConfigureAwait(false);
        return models.FirstOrDefault()?.Slug
            ?? throw Problem("ChatGPT offers no model for your plan.", "ChatGPT bietet für dein Abo kein Modell an.");
    }

    /// <summary>{"models":[{"slug","display_name","visibility"}]}; only "list" models are meant to be shown.</summary>
    internal static IReadOnlyList<Model> ParseModels(string json)
    {
        using var document = JsonDocument.Parse(json);
        if (!document.RootElement.TryGetProperty("models", out var models) || models.ValueKind != JsonValueKind.Array) return [];

        return [.. models.EnumerateArray()
            .Where(m => !m.TryGetProperty("visibility", out var v) || v.GetString() == "list")
            .Where(m => m.TryGetProperty("slug", out var s) && s.ValueKind == JsonValueKind.String)
            .Select(m => new Model(
                m.GetProperty("slug").GetString()!,
                m.TryGetProperty("display_name", out var d) && d.ValueKind == JsonValueKind.String ? d.GetString()! : m.GetProperty("slug").GetString()!))];
    }

    /// <summary>
    /// Reads the server-sent events of a streamed response. Only response.completed counts as
    /// success; a stream that just stops is an error, so a half summary never reaches the note.
    /// </summary>
    internal static async Task<string> ReadStreamAsync(Stream stream, CancellationToken token)
    {
        using var reader = new StreamReader(stream, Encoding.UTF8);
        var text = new StringBuilder();
        var refusal = new StringBuilder();

        while (await reader.ReadLineAsync(token).ConfigureAwait(false) is { } line)
        {
            if (!line.StartsWith("data:", StringComparison.Ordinal)) continue;
            var data = line[5..].Trim();
            if (data.Length == 0 || data == "[DONE]") continue;

            using var json = JsonDocument.Parse(data);
            var root = json.RootElement;
            switch (root.TryGetProperty("type", out var type) ? type.GetString() : null)
            {
                case "response.output_text.delta":
                    text.Append(Field(root, "delta"));
                    break;
                case "response.refusal.delta":
                    refusal.Append(Field(root, "delta"));
                    break;
                case "response.completed":
                    if (refusal.Length > 0 && text.Length == 0)
                    {
                        throw Problem($"ChatGPT declined to summarise this meeting: {refusal}", $"ChatGPT hat die Zusammenfassung abgelehnt: {refusal}");
                    }

                    return text.Length > 0
                        ? text.ToString()
                        : throw Problem("ChatGPT returned an empty summary. The note was not changed.", "ChatGPT hat eine leere Zusammenfassung geliefert. Die Notiz wurde nicht verändert.");
                case "response.failed":
                    var error = root.TryGetProperty("response", out var failedResponse) && failedResponse.TryGetProperty("error", out var e) && e.ValueKind == JsonValueKind.Object ? e : default;
                    throw Failure(0, Field(error, "code"), Field(error, "message"));
                case "response.incomplete":
                    var reason = root.TryGetProperty("response", out var incomplete) && incomplete.TryGetProperty("incomplete_details", out var details) ? Field(details, "reason") : null;
                    throw Problem($"ChatGPT stopped early ({reason ?? "unknown reason"}). The note was not changed.",
                                  $"ChatGPT hat vorzeitig aufgehört ({reason ?? "unbekannter Grund"}). Die Notiz wurde nicht verändert.");
                case "error":
                    var inner = root.TryGetProperty("error", out var err) && err.ValueKind == JsonValueKind.Object ? err : root;
                    throw Failure(0, Field(inner, "code"), Field(inner, "message"));
            }
        }

        throw Problem("The answer from ChatGPT was cut off. The note was not changed.", "Die Antwort von ChatGPT brach ab. Die Notiz wurde nicht verändert.");
    }

    /// <summary>Error bodies come as {"error":{"code","message"}} or, before the stream opens, {"detail":"..."}.</summary>
    internal static (string? Code, string? Message) ReadError(string body)
    {
        try
        {
            using var json = JsonDocument.Parse(body);
            var root = json.RootElement;
            if (root.TryGetProperty("error", out var error) && error.ValueKind == JsonValueKind.Object) return (Field(error, "code"), Field(error, "message"));
            if (root.TryGetProperty("detail", out var detail)) return (null, detail.ValueKind == JsonValueKind.String ? detail.GetString() : detail.ToString());
        }
        catch (JsonException)
        {
            // Not JSON (e.g. a proxy's HTML page): show a short piece of it.
        }

        return (null, body.Length > 200 ? body[..200] : body);
    }

    internal static InvalidOperationException Failure(int status, string? code, string? message) => code switch
    {
        "subscription_sharing_usage_limit_exceeded" => Problem(
            $"ChatGPT usage limit reached. Review your plan or Noforgetti's limit at {ChatGptAccount.UsageUrl}.",
            $"ChatGPT-Nutzungslimit erreicht. Prüfe dein Abo oder das Limit für Noforgetti unter {ChatGptAccount.UsageUrl}."),
        "subscription_sharing_user_not_eligible" => Problem(
            "Your ChatGPT plan cannot be used in other apps. It needs Go, Plus, Pro or Business; with Business your admin must allow it.",
            "Dein ChatGPT-Abo lässt sich in anderen Apps nicht nutzen. Nötig ist Go, Plus, Pro oder Business; bei Business muss dein Admin es freigeben."),
        "subscription_sharing_usage_unavailable" or "subscription_sharing_user_unavailable" => Problem(
            "ChatGPT plan usage is unavailable right now. Try again later.",
            "Die Nutzung über das ChatGPT-Abo ist gerade nicht verfügbar. Bitte später noch einmal versuchen."),
        "subscription_sharing_invalid_user" or "chatpass_v2_scope_not_authorized" or "chatpass_v2_invalid_authorization_context" => Problem(
            "ChatGPT did not accept the sign-in. Sign out and in again on the Summary page.",
            "ChatGPT hat die Anmeldung nicht angenommen. Melde dich auf der Seite Zusammenfassung ab und wieder an."),
        "model_not_found" => Problem(
            "This ChatGPT model is not available for your plan. Pick another one on the Summary page.",
            "Dieses ChatGPT-Modell ist für dein Abo nicht verfügbar. Wähle auf der Seite Zusammenfassung ein anderes."),
        "context_length_exceeded" => Problem(
            "This meeting is too long for the chosen ChatGPT model.",
            "Dieses Meeting ist zu lang für das gewählte ChatGPT-Modell."),
        _ when status == 401 => Problem(
            "ChatGPT did not accept the sign-in. Sign out and in again on the Summary page.",
            "ChatGPT hat die Anmeldung nicht angenommen. Melde dich auf der Seite Zusammenfassung ab und wieder an."),
        _ when status == 403 => Problem(
            $"ChatGPT refused the request ({message ?? code}). Plan usage may not be available in your region or account.",
            $"ChatGPT hat die Anfrage abgelehnt ({message ?? code}). Die Abo-Nutzung ist für deine Region oder dein Konto eventuell nicht verfügbar."),
        _ => Problem(
            $"ChatGPT reported an error: {message ?? code ?? $"HTTP {status}"}",
            $"ChatGPT meldet einen Fehler: {message ?? code ?? $"HTTP {status}"}"),
    };

    private static string? Field(JsonElement element, string name) =>
        element.ValueKind == JsonValueKind.Object && element.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;

    private static InvalidOperationException Problem(string english, string german) => new(L.T(english, german));
}
