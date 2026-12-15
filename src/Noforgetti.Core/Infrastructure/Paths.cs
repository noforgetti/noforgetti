namespace Noforgetti.Infrastructure;

/// <summary>Well-known filesystem locations used by the app.</summary>
internal static class Paths
{
    /// <summary>%APPDATA%\Noforgetti, or NOFORGETTI_DATA_DIR (the test suite sets it so it never touches real data).</summary>
    public static string AppDataDir { get; } =
        Environment.GetEnvironmentVariable("NOFORGETTI_DATA_DIR") is { Length: > 0 } custom
            ? custom
            : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Noforgetti");

    public static string ConfigFile => Path.Combine(AppDataDir, "config.json");
    public static string LogDir => Path.Combine(AppDataDir, "logs");
    public static string ModelDir => Path.Combine(AppDataDir, "models");
    public static string DefaultRecordingsDir => Path.Combine(AppDataDir, "recordings");

    public static void EnsureCreated()
    {
        Directory.CreateDirectory(AppDataDir);
        Directory.CreateDirectory(LogDir);
        Directory.CreateDirectory(ModelDir);
    }
}
