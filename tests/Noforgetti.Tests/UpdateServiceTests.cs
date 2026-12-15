using System.Security.Cryptography;
using System.Text.Json;
using Noforgetti.Infrastructure;

namespace Noforgetti.Tests;

public class UpdateServiceTests
{
    private const string ExeUrl = "https://github.com/noforgetti/noforgetti/releases/download/v1.2.0/Noforgetti.exe";
    private static readonly string Sha = new string('a', 32) + new string('0', 32);
    private static readonly string Signature = Convert.ToBase64String(new byte[64]);

    /// <summary>A valid latest.json, as release.yml writes it, with fields replaced or (null) removed.</summary>
    private static string Manifest(params (string Field, string? Value)[] changes)
    {
        var manifest = new Dictionary<string, object?>
        {
            ["version"] = "1.2.0",
            ["notes"] = "### Added\n- Signed updates",
            ["pub_date"] = "2026-12-14T10:00:00Z",
            ["url"] = ExeUrl,
            ["sha256"] = Sha.ToUpperInvariant(),
            ["signature"] = Signature,
        };

        foreach (var (field, value) in changes)
        {
            if (value is null) manifest.Remove(field);
            else manifest[field] = value;
        }

        return JsonSerializer.Serialize(manifest);
    }

    [Fact]
    public void Parses_the_release_manifest()
    {
        var update = UpdateService.ParseManifest(Manifest());

        Assert.Equal(new UpdateInfo(new Version(1, 2, 0), ExeUrl, Sha, Signature, "### Added\n- Signed updates"), update);
    }

    [Fact]
    public void Accepts_a_v_prefixed_version_and_missing_notes()
    {
        var update = UpdateService.ParseManifest(Manifest(("version", "v1.2.0"), ("notes", null)));

        Assert.NotNull(update);
        Assert.Equal(new Version(1, 2, 0), update.Version);
        Assert.Equal("", update.Notes);
    }

    [Theory]
    [InlineData("version", null)]
    [InlineData("version", "nightly")]
    [InlineData("url", null)]
    [InlineData("signature", null)]
    [InlineData("signature", " ")]
    [InlineData("sha256", null)]
    [InlineData("sha256", "abc123")]
    // Only this project's own release assets are ever downloaded.
    [InlineData("url", "https://evil.example.com/Noforgetti.exe")]
    [InlineData("url", "https://github.com/someone-else/Noforgetti/releases/download/v1.2.0/Noforgetti.exe")]
    [InlineData("url", "https://github.com/noforgetti/noforgetti-fork/releases/download/v1.2.0/Noforgetti.exe")]
    [InlineData("url", "http://github.com/noforgetti/noforgetti/releases/download/v1.2.0/Noforgetti.exe")]
    public void Rejects_an_incomplete_or_foreign_manifest(string field, string? value)
    {
        Assert.Null(UpdateService.ParseManifest(Manifest((field, value))));
    }

    [Theory]
    [InlineData("")]
    [InlineData("{")]
    [InlineData("[]")]
    [InlineData("\"latest\"")]
    [InlineData("<html>Not Found</html>")]
    public void Rejects_a_manifest_that_is_not_a_json_object(string json)
    {
        Assert.Null(UpdateService.ParseManifest(json));
    }

    [Theory]
    [InlineData("not base64!")]
    [InlineData("AAAA")]
    [InlineData("")]
    public void Rejects_a_malformed_signature(string signature)
    {
        using var data = new MemoryStream("Noforgetti.exe"u8.ToArray());

        Assert.False(UpdateService.VerifySignature(data, signature));
    }

    [Fact]
    public void Rejects_a_well_formed_signature_that_was_not_made_with_the_release_key()
    {
        var bytes = new byte[4096];
        Random.Shared.NextBytes(bytes);

        // Signed with a throwaway key: right format and length, wrong signer.
        using var impostor = ECDsa.Create(ECCurve.NamedCurves.nistP256);
        var signature = Convert.ToBase64String(impostor.SignData(bytes, HashAlgorithmName.SHA256));

        Assert.False(UpdateService.VerifySignature(new MemoryStream(bytes), signature));
    }

    [Fact]
    public void The_published_public_key_is_a_P256_public_key_matching_the_one_in_the_app()
    {
        var pem = File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "noforgetti-update.pub.pem"));
        using var key = ECDsa.Create();
        key.ImportFromPem(pem);

        Assert.Equal("1.2.840.10045.3.1.7", key.ExportParameters(false).Curve.Oid.Value); // nistP256
        Assert.Throws<CryptographicException>(() => key.ExportParameters(true));      // no private half
        Assert.Equal(UpdateService.PublicKey, Convert.ToBase64String(key.ExportSubjectPublicKeyInfo()));
    }

    [Fact]
    public void Normalizes_versions_to_three_parts()
    {
        Assert.Equal(new Version(1, 2, 0), UpdateService.Normalize(new Version(1, 2)));
        Assert.Equal(new Version(1, 2, 0), UpdateService.Normalize(new Version(1, 2, 0, 0)));
        Assert.True(UpdateService.Normalize(new Version(1, 2, 0, 0)) > UpdateService.Normalize(new Version(1, 1)));
    }

    [Fact]
    public void Each_architecture_gets_its_own_build_and_older_manifests_still_work()
    {
        const string Arm = "https://github.com/noforgetti/noforgetti/releases/download/v1.2.0/Noforgetti-1.2.0-arm64.exe";
        var json = JsonSerializer.Serialize(new Dictionary<string, object>
        {
            ["version"] = "1.2.0",
            ["url"] = ExeUrl,
            ["sha256"] = Sha,
            ["signature"] = Signature,
            ["platforms"] = new Dictionary<string, object>
            {
                ["win-x64"] = new { url = ExeUrl, sha256 = Sha, signature = Signature },
                ["win-arm64"] = new { url = Arm, sha256 = new string('b', 64), signature = Signature },
            },
        });

        Assert.Equal(Arm, UpdateService.ParseManifest(json, "win-arm64")!.ExeUrl);
        Assert.Equal(new string('b', 64), UpdateService.ParseManifest(json, "win-arm64")!.Sha256);
        Assert.Equal(ExeUrl, UpdateService.ParseManifest(json, "win-x64")!.ExeUrl);
        // A platform the manifest does not list falls back to the x64 build at the top level.
        Assert.Equal(ExeUrl, UpdateService.ParseManifest(json, "win-x86")!.ExeUrl);
        // Manifests without "platforms" (0.9 and older) keep working.
        Assert.Equal(ExeUrl, UpdateService.ParseManifest(Manifest(), "win-arm64")!.ExeUrl);
    }

    [Fact]
    public void A_platform_entry_from_elsewhere_is_refused()
    {
        var json = JsonSerializer.Serialize(new Dictionary<string, object>
        {
            ["version"] = "1.2.0", ["url"] = ExeUrl, ["sha256"] = Sha, ["signature"] = Signature,
            ["platforms"] = new Dictionary<string, object> { ["win-arm64"] = new { url = "https://evil.example/Noforgetti.exe", sha256 = Sha, signature = Signature } },
        });

        Assert.Null(UpdateService.ParseManifest(json, "win-arm64"));
    }
}