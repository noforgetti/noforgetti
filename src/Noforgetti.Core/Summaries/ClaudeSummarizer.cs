using Anthropic;
using Anthropic.Credentials;
using Anthropic.Exceptions;
using Anthropic.Models.Beta.Messages;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.Summaries;

/// <summary>
/// Summarises with Claude through the official Anthropic SDK. Like every cloud provider,
/// this sends the transcript to the provider, here Anthropic's API.
/// </summary>
internal static class ClaudeSummarizer
{
    public static async Task<(string Text, string Model)> SummarizeAsync(SummaryConfig config, string instructions, string transcript, CancellationToken token)
    {
        using var client = CreateClient(config, out var savedKey);

        var response = await Run(config, savedKey, token, () => client.Beta.Messages.Create(new MessageCreateParams
        {
            Model = config.ClaudeModel,
            MaxTokens = 16000,
            Thinking = new BetaThinkingConfigAdaptive(),
            OutputConfig = new BetaOutputConfig { Effort = Effort.Medium },
            // If Claude declines, the API retries on the model's recommended fallback within the same call.
            Betas = ["server-side-fallback-2026-07-01"],
            Fallbacks = new Default(),
            System = instructions,
            Messages = [new BetaUserMessageParam { Content = transcript }],
        }, token)).ConfigureAwait(false);

        var model = response.Model.Raw();
        Log.Info($"Claude answered with {model}: stop {response.StopReason?.Raw()}, {response.Usage.InputTokens} input / {response.Usage.OutputTokens} output tokens");

        if (response.StopReason == "refusal")
        {
            var category = response.StopDetails?.Category?.Raw() ?? "unspecified";
            Log.Warn($"Claude declined to summarise (category {category})");
            throw new InvalidOperationException(L.T(
                $"Claude declined to summarise this meeting (reason: {category}). The note was not changed.",
                $"Claude hat die Zusammenfassung abgelehnt (Grund: {category}). Die Notiz wurde nicht verändert."));
        }

        // Thinking blocks come first and are empty by default; the answer is in the text blocks.
        var text = string.Join("\n", response.Content.Select(block => block.Value).OfType<BetaTextBlock>().Select(block => block.Text));
        if (response.StopReason == "max_tokens") text += "\n\n_(…)_";
        return (text, model);
    }

    public static async Task<string?> TestAsync(SummaryConfig config, CancellationToken token)
    {
        try
        {
            using var client = CreateClient(config, out var savedKey);
            // Checks credentials and the model name without spending tokens.
            await Run(config, savedKey, token, () => client.Models.Retrieve(config.ClaudeModel, cancellationToken: token)).ConfigureAwait(false);
            return null;
        }
        catch (InvalidOperationException ex)
        {
            return ex.Message;
        }
    }

    /// <summary>The saved key when there is one; otherwise the SDK finds ANTHROPIC_API_KEY or an "ant auth login" profile.</summary>
    private static AnthropicClient CreateClient(SummaryConfig config, out bool savedKey)
    {
        savedKey = !string.IsNullOrWhiteSpace(config.ClaudeApiKeyProtected);
        if (!savedKey) return new AnthropicClient();

        var key = SecretStore.Unprotect(config.ClaudeApiKeyProtected) ?? throw new InvalidOperationException(L.T(
            "The saved Claude API key could not be decrypted (it only works for the Windows user who saved it). Please enter it again.",
            "Der gespeicherte Claude-API-Schlüssel ließ sich nicht entschlüsseln (er gilt nur für den Windows-Benutzer, der ihn gespeichert hat). Bitte gib ihn erneut ein."));
        return new AnthropicClient { ApiKey = key };
    }

    /// <summary>Turns SDK errors into short localised messages. Never includes the key.</summary>
    private static async Task<T> Run<T>(SummaryConfig config, bool savedKey, CancellationToken token, Func<Task<T>> call)
    {
        try
        {
            return await call().ConfigureAwait(false);
        }
        catch (AnthropicUnauthorizedException ex)
        {
            throw Fail(ex, savedKey
                ? L.T("Claude rejected the saved API key. Check it in the settings.",
                      "Claude hat den gespeicherten API-Schlüssel abgelehnt. Bitte in den Einstellungen prüfen.")
                : L.T("No valid Claude credentials. Enter an API key in the settings, set ANTHROPIC_API_KEY, or sign in with \"ant auth login\".",
                      "Keine gültigen Claude-Zugangsdaten. Trage einen API-Schlüssel in den Einstellungen ein, setze ANTHROPIC_API_KEY oder melde dich mit „ant auth login“ an."));
        }
        catch (AnthropicForbiddenException ex)
        {
            throw Fail(ex, L.T($"This Claude account may not use {config.ClaudeModel}.", $"Dieses Claude-Konto darf {config.ClaudeModel} nicht verwenden."));
        }
        catch (AnthropicNotFoundException ex)
        {
            throw Fail(ex, L.T($"Claude does not know the model \"{config.ClaudeModel}\".", $"Claude kennt das Modell „{config.ClaudeModel}“ nicht."));
        }
        catch (AnthropicPaymentRequiredException ex)
        {
            throw Fail(ex, L.T("The Claude account has no credit left.", "Das Claude-Konto hat kein Guthaben mehr."));
        }
        catch (AnthropicRateLimitException ex)
        {
            throw Fail(ex, L.T("Claude's rate limit was reached. Please try again in a few minutes.", "Das Anfragelimit von Claude ist erreicht. Bitte in ein paar Minuten erneut versuchen."));
        }
        catch (Anthropic5xxException ex)
        {
            throw Fail(ex, L.T("Claude is not available right now. Please try again later.", "Claude ist gerade nicht erreichbar. Bitte später erneut versuchen."));
        }
        catch (AnthropicIOException ex)
        {
            throw Fail(ex, L.T("Could not reach the Claude API. Check the internet connection.", "Die Claude-API ist nicht erreichbar. Bitte die Internetverbindung prüfen."));
        }
        catch (TaskCanceledException ex) when (!token.IsCancellationRequested)
        {
            throw Fail(ex, L.T("Claude did not answer in time. Please try again.", "Claude hat nicht rechtzeitig geantwortet. Bitte erneut versuchen."));
        }
        catch (AnthropicApiException ex)
        {
            throw Fail(ex, L.T($"Claude rejected the request: {ex.Message}", $"Claude hat die Anfrage abgelehnt: {ex.Message}"));
        }
        catch (WorkloadIdentityException ex)
        {
            // Raised while reading an "ant auth login" profile, e.g. when its sign-in has expired.
            throw Fail(ex, L.T($"The Claude sign-in could not be used ({ex.Message}). Run \"ant auth login\" again or enter an API key in the settings.",
                               $"Die Claude-Anmeldung ist nicht nutzbar ({ex.Message}). Bitte „ant auth login“ erneut ausführen oder einen API-Schlüssel in den Einstellungen eintragen."));
        }
        catch (AnthropicException ex)
        {
            throw Fail(ex, L.T($"The Claude request failed: {ex.Message}", $"Die Anfrage an Claude ist fehlgeschlagen: {ex.Message}"));
        }
    }

    private static InvalidOperationException Fail(Exception ex, string message)
    {
        Log.Warn($"Claude request failed: {ex.GetType().Name}");
        return new InvalidOperationException(message, ex);
    }
}
