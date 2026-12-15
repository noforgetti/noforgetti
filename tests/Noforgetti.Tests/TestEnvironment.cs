using System.Runtime.CompilerServices;

namespace Noforgetti.Tests;

internal static class TestEnvironment
{
    /// <summary>Runs before any test: logs, config and models go to a temp folder, never the user's real AppData.</summary>
    [ModuleInitializer]
    internal static void Isolate()
    {
        Environment.SetEnvironmentVariable("NOFORGETTI_DATA_DIR", Path.Combine(Path.GetTempPath(), $"noforgetti-tests-{Environment.ProcessId}"));
        Noforgetti.Infrastructure.SecretStore.Protector = new Noforgetti.Platform.WindowsSecretProtector();
    }
}
