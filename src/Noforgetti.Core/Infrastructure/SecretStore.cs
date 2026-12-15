using System.Security.Cryptography;
using System.Text;

namespace Noforgetti.Infrastructure;

/// <summary>Encrypts bytes for the current OS user: DPAPI on Windows, the Keychain on macOS, libsecret on Linux.</summary>
internal interface ISecretProtector
{
    byte[] Protect(byte[] data);

    /// <summary>Throws (CryptographicException or similar) when the data was not protected for this user.</summary>
    byte[] Unprotect(byte[] data);
}

/// <summary>
/// Encrypts secrets (API keys, sign-in tokens) bound to the current OS user, so a copied config
/// file or backup does not leak them. The platform sets <see cref="Protector"/> at start.
/// </summary>
internal static class SecretStore
{
    public static ISecretProtector? Protector { get; set; }

    private static ISecretProtector Current =>
        Protector ?? throw new PlatformNotSupportedException("No secret store is configured for this platform.");

    public static string Protect(string plainText) =>
        plainText.Length == 0 ? "" : Convert.ToBase64String(Current.Protect(Encoding.UTF8.GetBytes(plainText)));

    /// <summary>Returns null when the value is empty, damaged or was encrypted by another user or PC.</summary>
    public static string? Unprotect(string protectedBase64)
    {
        if (string.IsNullOrWhiteSpace(protectedBase64)) return null;

        try
        {
            return Encoding.UTF8.GetString(Current.Unprotect(Convert.FromBase64String(protectedBase64)));
        }
        catch (Exception ex) when (ex is CryptographicException or FormatException or InvalidOperationException)
        {
            return null;
        }
    }
}
