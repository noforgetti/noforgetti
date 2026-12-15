using System.Runtime.Versioning;
using System.Security.Cryptography;
using Noforgetti.Infrastructure;

namespace Noforgetti.Platform;

/// <summary>DPAPI, bound to the current Windows user.</summary>
[SupportedOSPlatform("windows")]
internal sealed class WindowsSecretProtector : ISecretProtector
{
    // Keeps other programs running as the same user from decrypting our blobs by accident.
    private static readonly byte[] Entropy = "Noforgetti.SecretStore.v1"u8.ToArray();

    public byte[] Protect(byte[] data) => ProtectedData.Protect(data, Entropy, DataProtectionScope.CurrentUser);

    public byte[] Unprotect(byte[] data) => ProtectedData.Unprotect(data, Entropy, DataProtectionScope.CurrentUser);
}
