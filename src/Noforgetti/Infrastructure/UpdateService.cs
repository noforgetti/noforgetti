using System.Net;
using System.Runtime.Versioning;
using System.Security.Cryptography;
using System.Text.Json;

namespace Noforgetti.Infrastructure;

/// <summary>A published release that is newer than the running version.</summary>
internal sealed record UpdateInfo(Version Version, string ExeUrl, string Sha256, string Signature, string Notes);

/// <summary>
/// Finds, downloads and verifies updates. Each release publishes a small latest.json manifest
/// (the approach of Tauri's updater, as used by the Handy app). An update is only installed when
/// its SHA-256 matches the manifest and its ECDSA signature verifies against the public key
/// compiled into this app, so a tampered download or a forged manifest is never run.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class UpdateService : IDisposable
{
    private const string ManifestUrl = "https://github.com/noforgetti/noforgetti/releases/latest/download/latest.json";
    private const string ReleaseDownloadPrefix = "https://github.com/noforgetti/noforgetti/releases/download/";

    /// <summary>Public half of the release signing key; the same key as docs/signing/noforgetti-update.pub.pem.</summary>
    internal const string PublicKey =
        "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE7evHR4DW2PhNt79hEtUMYNk7qmVcdgJRZyTuL6Y1taNxTRnVVrDw2WoVLz8WXZp7gICl3XweogmNU/XcNIskqQ==";

    private static readonly TimeSpan FirstCheckDelay = TimeSpan.FromSeconds(30);
    private static readonly TimeSpan CheckInterval = TimeSpan.FromHours(24);

    private readonly HttpClient _http = new();
    private readonly SynchronizationContext _ui = SynchronizationContext.Current ?? new SynchronizationContext();
    private System.Threading.Timer? _timer;

    public UpdateService()
    {
        _http.DefaultRequestHeaders.UserAgent.ParseAdd($"Noforgetti/{Current}");
    }

    public static Version Current { get; } = Normalize(typeof(UpdateService).Assembly.GetName().Version ?? new Version(0, 0, 0));

    public UpdateInfo? Available { get; private set; }

    public DateTime? LastChecked { get; private set; }

    /// <summary>Raised on the UI thread the first time a given newer version is found.</summary>
    public event Action<UpdateInfo>? UpdateAvailable;

    public void SetAutomatic(bool enabled)
    {
        _timer?.Dispose();
        _timer = enabled ? new System.Threading.Timer(_ => _ = CheckQuietlyAsync(), null, FirstCheckDelay, CheckInterval) : null;
    }

    private async Task CheckQuietlyAsync()
    {
        try
        {
            await CheckNowAsync(CancellationToken.None).ConfigureAwait(false);
        }
        catch (Exception ex)
        {
            // Offline or behind a proxy: nothing to do until the next check.
            Log.Warn($"Update check failed: {ex.Message}");
        }
    }

    /// <summary>Returns the newer release, or null when this version is the latest.</summary>
    public async Task<UpdateInfo?> CheckNowAsync(CancellationToken token)
    {
        using var response = await _http.GetAsync(ManifestUrl, token).ConfigureAwait(false);
        LastChecked = DateTime.Now;

        // No release has been published yet.
        if (response.StatusCode == HttpStatusCode.NotFound) return null;
        response.EnsureSuccessStatusCode();

        var update = ParseManifest(await response.Content.ReadAsStringAsync(token).ConfigureAwait(false));
        if (update is null || update.Version <= Current)
        {
            Log.Info($"Update check: {Current} is the latest version.");
            return null;
        }

        var isNew = Available?.Version != update.Version;
        Available = update;

        if (isNew)
        {
            Log.Info($"Update check: {update.Version} is available.");
            _ui.Post(_ => UpdateAvailable?.Invoke(update), null);
        }

        return update;
    }

    /// <summary>Downloads the new exe, verifies hash and signature, and returns its path.</summary>
    public async Task<string> DownloadAsync(UpdateInfo update, IProgress<int>? progress, CancellationToken token)
    {
        var directory = Path.Combine(Path.GetTempPath(), $"Noforgetti-update-{update.Version}");
        Directory.CreateDirectory(directory);
        var exe = Path.Combine(directory, "Noforgetti.exe");
        var temp = exe + ".part";

        using (var response = await _http.GetAsync(update.ExeUrl, HttpCompletionOption.ResponseHeadersRead, token).ConfigureAwait(false))
        {
            response.EnsureSuccessStatusCode();
            var total = response.Content.Headers.ContentLength ?? 0;

            await using var source = await response.Content.ReadAsStreamAsync(token).ConfigureAwait(false);
            await using var destination = File.Create(temp);

            var buffer = new byte[1 << 16];
            long done = 0;
            var lastPercent = -1;
            int read;
            while ((read = await source.ReadAsync(buffer, token).ConfigureAwait(false)) > 0)
            {
                await destination.WriteAsync(buffer.AsMemory(0, read), token).ConfigureAwait(false);
                done += read;
                if (total <= 0) continue;

                var percent = (int)(done * 100 / total);
                if (percent == lastPercent) continue;
                lastPercent = percent;
                progress?.Report(percent);
            }
        }

        bool genuine;
        await using (var file = File.OpenRead(temp))
        {
            var hash = Convert.ToHexStringLower(await SHA256.HashDataAsync(file, token).ConfigureAwait(false));
            file.Position = 0;
            genuine = hash == update.Sha256 && VerifySignature(file, update.Signature);
        }

        if (!genuine)
        {
            File.Delete(temp);
            Log.Warn($"Update {update.Version} failed verification and was discarded.");
            throw new InvalidDataException(L.T(
                "The downloaded update could not be verified as genuine and was discarded.",
                "Das geladene Update ließ sich nicht als echt bestätigen und wurde verworfen."));
        }

        File.Move(temp, exe, overwrite: true);
        Log.Info($"Update {update.Version} downloaded; hash and signature verified.");
        return exe;
    }

    /// <summary>Removes installers left in %TEMP% by earlier updates.</summary>
    public static void CleanUpOldDownloads()
    {
        try
        {
            foreach (var directory in Directory.EnumerateDirectories(Path.GetTempPath(), "Noforgetti-update-*"))
            {
                try
                {
                    Directory.Delete(directory, recursive: true);
                }
                catch
                {
                    // Still in use by a finishing installer; the next start tries again.
                }
            }
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not clean up old update downloads: {ex.Message}");
        }
    }

    /// <summary>
    /// The build this PC should run: "win-arm64" on Windows on ARM (also when this copy is the x64
    /// build running emulated, so the next update brings the native one), otherwise "win-x64".
    /// </summary>
    public static string Platform { get; } =
        System.Runtime.InteropServices.RuntimeInformation.OSArchitecture == System.Runtime.InteropServices.Architecture.Arm64 ? "win-arm64" : "win-x64";

    /// <summary>
    /// Reads latest.json: the download for <paramref name="platform"/> from "platforms" (like the
    /// Tauri updater format), or the top-level fields, which describe the x64 build. Null when
    /// anything needed is missing or the URL is not one of our releases.
    /// </summary>
    internal static UpdateInfo? ParseManifest(string json, string? platform = null)
    {
        try
        {
            using var document = JsonDocument.Parse(json);
            var root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object) return null;

            static string? From(JsonElement element, string name) =>
                element.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;
            string? Get(string name) => From(root, name);

            if (!Version.TryParse(Get("version")?.TrimStart('v', 'V'), out var version)) return null;

            var download = root;
            if (root.TryGetProperty("platforms", out var platforms) && platforms.ValueKind == JsonValueKind.Object
                && platforms.TryGetProperty(platform ?? Platform, out var entry) && entry.ValueKind == JsonValueKind.Object)
            {
                download = entry;
            }

            var url = From(download, "url");
            var sha256 = From(download, "sha256")?.ToLowerInvariant();
            var signature = From(download, "signature");
            if (url is null || sha256 is not { Length: 64 } || string.IsNullOrWhiteSpace(signature)) return null;

            // Only ever download from this project's own release assets.
            if (!url.StartsWith(ReleaseDownloadPrefix, StringComparison.Ordinal)) return null;

            return new UpdateInfo(Normalize(version), url, sha256, signature.Trim(), Get("notes") ?? "");
        }
        catch (JsonException)
        {
            return null;
        }
    }

    /// <summary>Checks an ECDSA P-256 / SHA-256 signature (IEEE P1363, base64) against <see cref="PublicKey"/>.</summary>
    internal static bool VerifySignature(Stream data, string signatureBase64)
    {
        try
        {
            using var key = ECDsa.Create();
            key.ImportSubjectPublicKeyInfo(Convert.FromBase64String(PublicKey), out _);
            return key.VerifyData(data, Convert.FromBase64String(signatureBase64.Trim()), HashAlgorithmName.SHA256);
        }
        catch (FormatException)
        {
            return false;
        }
    }

    /// <summary>"1.2" and "1.2.0.0" both become 1.2.0, so versions compare as people expect.</summary>
    internal static Version Normalize(Version version) => new(version.Major, version.Minor, Math.Max(0, version.Build));

    public void Dispose()
    {
        _timer?.Dispose();
        _http.Dispose();
    }
}
