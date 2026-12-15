using System.Collections.Specialized;
using System.ComponentModel;
using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Web;
using Noforgetti.Infrastructure;

namespace Noforgetti.Summaries;

/// <summary>
/// "Sign in with ChatGPT" for open-source apps that run locally: the user signs in in the
/// browser and summaries are then paid from their ChatGPT plan instead of an API key.
/// Written from OpenAI's public SIWC documentation (developers.openai.com/siwc); no devkit code.
/// </summary>
internal static class ChatGptAccount
{
    public const string Resource = "https://api.openai.com/v1";
    public const string UsageUrl = "https://chatgpt.com/settings/usage";

    private const string AuthorizeUrl = "https://auth.openai.com/api/accounts/authorize";
    private const string TokenUrl = "https://auth.openai.com/api/accounts/oauth/token";
    private const string DiscoveryUrl = "https://auth.openai.com/.well-known/openid-configuration";
    private const string Scopes = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
    private const string CallbackPath = "/auth/callback";

    // The documented example port; any free port works because every sign-in registers afresh.
    private const int PreferredPort = 1455;

    private static readonly SemaphoreSlim Gate = new(1, 1);
    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromSeconds(60) };
    private static readonly JsonSerializerOptions Json = new() { DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull };

    private static string FilePath => Path.Combine(Paths.AppDataDir, "chatgpt.json");

    /// <summary>
    /// What is kept on disk. Tokens and the account email are DPAPI-encrypted for the current
    /// Windows user. Email outside the tokens is only read, from files of the first preview build.
    /// </summary>
    private sealed record Stored(string HostId, string? ClientId = null, string? Email = null, string? Tokens = null, bool WelcomeShown = false);

    private sealed record TokenSet(string Access, string Refresh, DateTimeOffset ExpiresAt, string? Email = null);

    /// <summary>The signed-in account's email ("ChatGPT" when it has none), or null when not signed in.</summary>
    public static string? SignedInAs
    {
        get
        {
            var stored = Load();
            // Tokens copied from another PC or Windows user cannot be decrypted: that is "signed out".
            return Unprotect(stored.Tokens) is { } tokens ? tokens.Email ?? stored.Email ?? "ChatGPT" : null;
        }
    }

    /// <summary>True exactly once, after the first sign-in: OpenAI asks apps to explain plan usage then.</summary>
    public static bool TakeWelcome()
    {
        var stored = Load();
        if (stored.Tokens is null || stored.WelcomeShown) return false;
        Save(stored with { WelcomeShown = true });
        return true;
    }

    /// <summary>Opens the browser, waits up to five minutes for the user, and stores the tokens.</summary>
    public static async Task<string> SignInAsync(CancellationToken token)
    {
        // OpenAI wants the host ID persisted before the first sign-in; nobody else gets a file.
        var hostId = Load(persist: true).HostId;
        var verifier = RandomString(48);
        var state = RandomString(24);
        var nonce = RandomString(24);

        using var listener = StartListener();
        var redirectUri = $"http://127.0.0.1:{((IPEndPoint)listener.LocalEndpoint).Port}{CallbackPath}";

        // Every sign-in registers a new client (dynamic_agent_client). Reusing the old
        // client ID would save a registration but risks pairing it with a different account if the
        // user picks another one in the browser, which OpenAI forbids.
        var url = AuthorizeUrl + "?" + string.Join("&", new (string Key, string Value)[]
        {
            ("client_id", "dynamic_agent_client"),
            ("agent_name_hint", "Noforgetti"),
            ("ext_agent_host_id", hostId),
            ("response_type", "code"),
            ("redirect_uri", redirectUri),
            ("scope", Scopes),
            ("resource", Resource),
            ("state", state),
            ("nonce", nonce),
            ("code_challenge_method", "S256"),
            ("code_challenge", Challenge(verifier)),
        }.Select(p => $"{p.Key}={Uri.EscapeDataString(p.Value)}"));

        try
        {
            Process.Start(new ProcessStartInfo(url) { UseShellExecute = true });
        }
        catch (Win32Exception ex)
        {
            throw Problem($"No web browser could be opened ({ex.Message}).", $"Es ließ sich kein Webbrowser öffnen ({ex.Message}).");
        }

        Log.Info("ChatGPT sign-in started in the browser.");

        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
        timeout.CancelAfter(TimeSpan.FromMinutes(5));
        NameValueCollection callback;
        try
        {
            callback = await WaitForCallbackAsync(listener, state, timeout.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (!token.IsCancellationRequested)
        {
            throw Problem("Sign-in timed out after 5 minutes.", "Die Anmeldung wurde nach 5 Minuten abgebrochen.");
        }

        if (callback["error"] is { } error)
        {
            throw error == "access_denied"
                ? Problem("Sign-in was cancelled in the browser.", "Die Anmeldung wurde im Browser abgebrochen.")
                : Problem($"Sign-in failed ({error}).", $"Die Anmeldung ist fehlgeschlagen ({error}).");
        }

        // The callback of a new registration carries the client ID issued for Noforgetti on this PC.
        if (callback["client_id"] is not { Length: > 0 } clientId || callback["code"] is not { Length: > 0 } code)
        {
            throw Problem("ChatGPT did not complete the sign-in. Please try again.", "ChatGPT hat die Anmeldung nicht abgeschlossen. Bitte noch einmal versuchen.");
        }

        var (tokens, idToken) = await RequestTokensAsync(clientId, null, token,
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirectUri)).ConfigureAwait(false);

        var claims = await CheckIdTokenAsync(idToken, clientId, nonce, token).ConfigureAwait(false);
        var email = claims.TryGetProperty("email", out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;

        await Gate.WaitAsync(token).ConfigureAwait(false);
        try
        {
            // WelcomeShown stays: the plan explanation is needed once per PC, not per sign-in.
            Save(Load(persist: true) with { ClientId = clientId, Email = null, Tokens = Protect(tokens with { Email = email }) });
        }
        finally
        {
            Gate.Release();
        }

        Log.Info("Signed in with ChatGPT.");
        return email ?? "ChatGPT";
    }

    /// <summary>A valid access token, refreshed when it is about to expire.</summary>
    public static async Task<string> GetAccessTokenAsync(CancellationToken token)
    {
        // One refresh at a time: refresh tokens rotate, and a reused one is rejected.
        await Gate.WaitAsync(token).ConfigureAwait(false);
        try
        {
            var stored = Load();
            if (Unprotect(stored.Tokens) is not { } tokens || stored.ClientId is null)
            {
                throw Problem("Sign in with ChatGPT first (Noforgetti window, Summary page).",
                              "Melde dich zuerst mit ChatGPT an (Noforgetti-Fenster, Seite Zusammenfassung).");
            }

            if (tokens.ExpiresAt > DateTimeOffset.UtcNow.AddMinutes(2)) return tokens.Access;

            try
            {
                var (fresh, _) = await RequestTokensAsync(stored.ClientId, tokens.Refresh, token,
                    ("grant_type", "refresh_token"),
                    ("refresh_token", tokens.Refresh)).ConfigureAwait(false);
                Save(stored with { Tokens = Protect(fresh with { Email = tokens.Email ?? stored.Email }), Email = null });
                return fresh.Access;
            }
            catch (GrantRejected ex)
            {
                // Revoked, expired, disconnected in ChatGPT or the client is gone: only a new sign-in helps.
                // Temporary failures throw something else and keep the tokens for the next attempt.
                Log.Warn($"ChatGPT refresh rejected: {ex.Error}");
                Save(stored with { ClientId = null, Tokens = null });
                throw Problem("The ChatGPT sign-in has expired. Sign in again on the Summary page.",
                              "Die ChatGPT-Anmeldung ist abgelaufen. Melde dich auf der Seite Zusammenfassung neu an.");
            }
        }
        finally
        {
            Gate.Release();
        }
    }

    /// <summary>
    /// Revokes the grant at OpenAI and forgets it here, even when OpenAI cannot be reached.
    /// Returns false when OpenAI did not confirm the revocation.
    /// </summary>
    public static async Task<bool> SignOutAsync(CancellationToken token)
    {
        await Gate.WaitAsync(token).ConfigureAwait(false);
        try
        {
            var stored = Load();
            var tokens = Unprotect(stored.Tokens);
            var confirmed = tokens is null || stored.ClientId is null
                || await RevokeAsync(stored.ClientId, tokens.Refresh, token).ConfigureAwait(false);

            // Keep the host ID: OpenAI wants the same one for every sign-in on this PC.
            Save(new Stored(stored.HostId, WelcomeShown: stored.WelcomeShown));
            Log.Info(confirmed ? "Signed out of ChatGPT." : "Signed out of ChatGPT here; OpenAI did not confirm the revocation.");
            return confirmed;
        }
        finally
        {
            Gate.Release();
        }
    }

    // ---- OAuth plumbing ------------------------------------------------------------------------

    private static TcpListener StartListener()
    {
        foreach (var port in new[] { PreferredPort, 0 })
        {
            var listener = new TcpListener(IPAddress.Loopback, port);
            try
            {
                listener.Start();
                return listener;
            }
            catch (SocketException)
            {
                // Port taken, e.g. by another app's sign-in: fall back to any free port.
                listener.Dispose();
            }
        }

        throw Problem("No local port is free for the sign-in.", "Für die Anmeldung ist kein lokaler Port frei.");
    }

    /// <summary>
    /// Serves 127.0.0.1 until the browser brings back this attempt's redirect. Connections are
    /// handled side by side: browsers open idle pre-connections, and an older sign-in tab may
    /// call in with a stale state, which must not end this attempt.
    /// </summary>
    private static async Task<NameValueCollection> WaitForCallbackAsync(TcpListener listener, string state, CancellationToken token)
    {
        var result = new TaskCompletionSource<NameValueCollection>(TaskCreationOptions.RunContinuationsAsynchronously);
        await using var cancel = token.Register(() => result.TrySetCanceled(token));

        _ = Task.Run(async () =>
        {
            while (!result.Task.IsCompleted)
            {
                TcpClient client;
                try
                {
                    client = await listener.AcceptTcpClientAsync(token).ConfigureAwait(false);
                }
                catch (Exception)
                {
                    return; // Cancelled, or the listener was closed because we are done.
                }

                _ = ServeAsync(client);
            }
        }, CancellationToken.None);

        return await result.Task.ConfigureAwait(false);

        async Task ServeAsync(TcpClient client)
        {
            using (client)
            using (var read = CancellationTokenSource.CreateLinkedTokenSource(token))
            {
                read.CancelAfter(TimeSpan.FromSeconds(30));
                try
                {
                    var stream = client.GetStream();
                    using var reader = new StreamReader(stream, Encoding.ASCII, leaveOpen: true);
                    var requestLine = await reader.ReadLineAsync(read.Token).ConfigureAwait(false) ?? "";
                    while (!string.IsNullOrEmpty(await reader.ReadLineAsync(read.Token).ConfigureAwait(false))) { }

                    var parameters = ParseCallback(requestLine);
                    var ours = parameters?["state"] == state;
                    var message = parameters is null ? null
                        : !ours ? L.T("This sign-in tab is out of date. Use the newest one.", "Dieser Anmelde-Tab ist veraltet. Nutze den neuesten.")
                        : parameters["error"] is null ? L.T("Noforgetti is connected to ChatGPT. You can close this tab.", "Noforgetti ist mit ChatGPT verbunden. Du kannst diesen Tab schließen.")
                        : L.T("Sign-in was not completed. You can close this tab.", "Die Anmeldung wurde nicht abgeschlossen. Du kannst diesen Tab schließen.");

                    var html = Encoding.UTF8.GetBytes(
                        $"<!DOCTYPE html><meta charset=\"utf-8\"><title>Noforgetti</title><body style=\"font:16px 'Segoe UI',sans-serif;margin:48px;color:#1a1a1a\"><p>{WebUtility.HtmlEncode(message ?? "")}</p>");
                    var header = $"HTTP/1.1 {(message is null ? "404 Not Found" : "200 OK")}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {html.Length}\r\nConnection: close\r\n\r\n";
                    await stream.WriteAsync(Encoding.ASCII.GetBytes(header), read.Token).ConfigureAwait(false);
                    await stream.WriteAsync(html, read.Token).ConfigureAwait(false);

                    if (ours) result.TrySetResult(parameters!);
                }
                catch (Exception ex) when (ex is IOException or OperationCanceledException or SocketException)
                {
                    // An idle pre-connection or a closed tab; the real redirect comes on another connection.
                }
            }
        }
    }

    /// <summary>The query of "GET /auth/callback?... HTTP/1.1", or null for any other request (e.g. /favicon.ico).</summary>
    internal static NameValueCollection? ParseCallback(string requestLine)
    {
        var target = requestLine.Split(' ').ElementAtOrDefault(1) ?? "";
        return target.StartsWith(CallbackPath + "?", StringComparison.Ordinal)
            ? HttpUtility.ParseQueryString(target[(CallbackPath.Length + 1)..])
            : null;
    }

    /// <summary>The token endpoint said the grant or client is unusable (as opposed to a temporary failure).</summary>
    private sealed class GrantRejected(string error) : Exception(error)
    {
        public string Error { get; } = error;
    }

    private static async Task<(TokenSet Tokens, string? IdToken)> RequestTokensAsync(
        string clientId, string? previousRefresh, CancellationToken token, params (string Key, string Value)[] fields)
    {
        var form = fields.Append(("client_id", clientId)).Append(("resource", Resource))
            .Select(f => new KeyValuePair<string, string>(f.Item1, f.Item2));

        HttpResponseMessage response;
        try
        {
            response = await Http.PostAsync(TokenUrl, new FormUrlEncodedContent(form), token).ConfigureAwait(false);
        }
        catch (Exception ex) when (ex is HttpRequestException || (ex is TaskCanceledException && !token.IsCancellationRequested))
        {
            throw Problem($"OpenAI could not be reached ({ex.Message}).", $"OpenAI ist nicht erreichbar ({ex.Message}).");
        }

        using (response)
        {
            using var json = ParseOrEmpty(await response.Content.ReadAsStringAsync(token).ConfigureAwait(false));
            var root = json.RootElement;
            var status = (int)response.StatusCode;

            if (!response.IsSuccessStatusCode)
            {
                var error = root.ValueKind == JsonValueKind.Object && root.TryGetProperty("error", out var e) && e.ValueKind == JsonValueKind.String
                    ? e.GetString()!
                    : $"HTTP {status}";
                // 4xx: the code, grant or client is unusable. 429 and 5xx are temporary.
                if (status is >= 400 and < 500 && status != 429) throw new GrantRejected(error);
                throw Problem($"OpenAI sign-in is unavailable right now ({error}). Try again later.",
                              $"Die Anmeldung bei OpenAI ist gerade nicht verfügbar ({error}). Bitte später noch einmal versuchen.");
            }

            string? Text(string name) => root.TryGetProperty(name, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;
            var access = Text("access_token");
            // A refresh normally rotates the refresh token; keep the old one if none came back.
            var refresh = Text("refresh_token") ?? previousRefresh;
            if (access is null || refresh is null)
            {
                throw Problem("OpenAI sent an incomplete sign-in. Please sign in again.", "OpenAI hat eine unvollständige Anmeldung gesendet. Bitte neu anmelden.");
            }

            var lifetime = root.TryGetProperty("expires_in", out var ttl) && ttl.TryGetInt32(out var seconds) ? seconds : 3600;
            return (new TokenSet(access, refresh, DateTimeOffset.UtcNow.AddSeconds(lifetime)), Text("id_token"));
        }
    }

    /// <summary>
    /// Checks issuer, audience, expiry and the nonce of this attempt.
    /// No JWKS signature check; the token came straight from OpenAI's token endpoint over
    /// TLS, which OpenID Connect Core 3.1.3.7 accepts in place of the signature. Add it if ID tokens
    /// ever arrive through another channel.
    /// </summary>
    private static async Task<JsonElement> CheckIdTokenAsync(string? idToken, string clientId, string nonce, CancellationToken token)
    {
        var failed = Problem("The ChatGPT sign-in could not be verified. Please try again.", "Die ChatGPT-Anmeldung ließ sich nicht prüfen. Bitte noch einmal versuchen.");
        try
        {
            var claims = DecodeJwt(idToken ?? throw failed);
            var issuer = (await DiscoverAsync(token).ConfigureAwait(false)).GetProperty("issuer").GetString();

            var audience = !claims.TryGetProperty("aud", out var aud) ? []
                : aud.ValueKind == JsonValueKind.Array ? aud.EnumerateArray().Select(a => a.GetString()).ToArray()
                : [aud.GetString()];
            var valid = claims.TryGetProperty("nonce", out var n) && n.GetString() == nonce
                && claims.TryGetProperty("iss", out var iss) && iss.GetString() == issuer
                && audience.Contains(clientId)
                && claims.TryGetProperty("exp", out var exp) && DateTimeOffset.FromUnixTimeSeconds(exp.GetInt64()) > DateTimeOffset.UtcNow.AddMinutes(-5);

            if (!valid) Log.Warn("ChatGPT ID token rejected (nonce, issuer, audience or expiry).");
            return valid ? claims : throw failed;
        }
        catch (Exception ex) when (ex != failed && (ex is FormatException or JsonException or KeyNotFoundException or InvalidOperationException or HttpRequestException
                                                    || (ex is TaskCanceledException && !token.IsCancellationRequested)))
        {
            Log.Warn($"ChatGPT ID token could not be checked: {ex.Message}");
            throw failed;
        }
    }

    private static async Task<bool> RevokeAsync(string clientId, string refreshToken, CancellationToken token)
    {
        for (var attempt = 0; attempt < 3; attempt++)
        {
            try
            {
                var endpoint = (await DiscoverAsync(token).ConfigureAwait(false)).GetProperty("revocation_endpoint").GetString()!;
                using var response = await Http.PostAsync(endpoint, new FormUrlEncodedContent(
                [
                    new("token", refreshToken),
                    new("token_type_hint", "refresh_token"),
                    new("client_id", clientId),
                ]), token).ConfigureAwait(false);

                // 200 also for a token that was already invalid.
                if (response.IsSuccessStatusCode) return true;
                if ((int)response.StatusCode < 500) return false;
            }
            catch (Exception ex) when (ex is HttpRequestException or KeyNotFoundException or JsonException || (ex is TaskCanceledException && !token.IsCancellationRequested))
            {
                // Offline or OpenAI hiccup: retry below.
            }

            if (attempt < 2) await Task.Delay(TimeSpan.FromSeconds(2 << attempt), token).ConfigureAwait(false);
        }

        return false;
    }

    private static async Task<JsonElement> DiscoverAsync(CancellationToken token)
    {
        using var json = JsonDocument.Parse(await Http.GetStringAsync(DiscoveryUrl, token).ConfigureAwait(false));
        return json.RootElement.Clone();
    }

    // ---- Helpers -------------------------------------------------------------------------------

    internal static string Challenge(string verifier) => Base64Url(SHA256.HashData(Encoding.ASCII.GetBytes(verifier)));

    internal static JsonElement DecodeJwt(string jwt)
    {
        var payload = jwt.Split('.').ElementAtOrDefault(1) ?? throw new FormatException("Not a JWT.");
        payload = payload.Replace('-', '+').Replace('_', '/');
        payload = payload.PadRight(payload.Length + (4 - payload.Length % 4) % 4, '=');
        using var json = JsonDocument.Parse(Convert.FromBase64String(payload));
        return json.RootElement.Clone();
    }

    private static string RandomString(int bytes) => Base64Url(RandomNumberGenerator.GetBytes(bytes));

    private static string Base64Url(byte[] data) => Convert.ToBase64String(data).TrimEnd('=').Replace('+', '-').Replace('/', '_');

    private static JsonDocument ParseOrEmpty(string text)
    {
        try
        {
            return JsonDocument.Parse(text);
        }
        catch (JsonException)
        {
            return JsonDocument.Parse("{}");
        }
    }

    private static InvalidOperationException Problem(string english, string german) => new(L.T(english, german));

    private static string Protect(TokenSet tokens) => SecretStore.Protect(JsonSerializer.Serialize(tokens, Json));

    private static TokenSet? Unprotect(string? protectedTokens)
    {
        if (protectedTokens is null || SecretStore.Unprotect(protectedTokens) is not { } plain) return null;
        try
        {
            return JsonSerializer.Deserialize<TokenSet>(plain, Json);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    /// <param name="persist">Write a new file (with a fresh host ID) when there is none yet.</param>
    private static Stored Load(bool persist = false)
    {
        try
        {
            if (File.Exists(FilePath) && JsonSerializer.Deserialize<Stored>(File.ReadAllText(FilePath), Json) is { HostId.Length: > 0 } stored)
            {
                return stored;
            }
        }
        catch (Exception ex) when (ex is IOException or JsonException or UnauthorizedAccessException)
        {
            Log.Warn($"Could not read the ChatGPT sign-in, starting fresh: {ex.Message}");
        }

        // An opaque host ID identifies this PC to OpenAI without revealing anything about the user.
        var fresh = new Stored($"urn:uuid:{Guid.NewGuid()}");
        if (persist) Save(fresh);
        return fresh;
    }

    /// <summary>Atomic write, so a crash never leaves a half-written file with lost tokens.</summary>
    private static void Save(Stored stored)
    {
        Directory.CreateDirectory(Paths.AppDataDir);
        var temp = FilePath + ".tmp";
        File.WriteAllText(temp, JsonSerializer.Serialize(stored, Json));
        File.Move(temp, FilePath, overwrite: true);
    }
}
