using Noforgetti.Infrastructure;

namespace Noforgetti.Tests;

public class LegacyMigrationTests : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), $"noforgetti-migration-{Guid.NewGuid():N}");

    public void Dispose()
    {
        if (Directory.Exists(_root)) Directory.Delete(_root, recursive: true);
    }

    [Fact]
    public void Moves_settings_and_models_and_never_overwrites_what_Noforgetti_already_has()
    {
        var legacy = Path.Combine(_root, "MeetingScribe");
        var current = Path.Combine(_root, "Noforgetti");
        Write(legacy, "config.json", "old settings");
        Write(legacy, @"models\ggml-LargeV3Turbo.bin", "model");
        Write(legacy, @"logs\meetingscribe-2026-12-01.log", "old log");
        Write(legacy, @"logs\shared.log", "legacy copy");
        Write(legacy, @"recordings\2026-12-14_101718_Weekly_system.wav", "unprocessed");
        Write(current, @"logs\shared.log", "kept");   // created by Noforgetti before the move

        var moved = LegacyMigration.MoveInto(legacy, current);

        Assert.Equal("old settings", File.ReadAllText(Path.Combine(current, "config.json")));
        Assert.True(File.Exists(Path.Combine(current, @"models\ggml-LargeV3Turbo.bin")));
        Assert.True(File.Exists(Path.Combine(current, @"logs\meetingscribe-2026-12-01.log")));
        Assert.True(File.Exists(Path.Combine(current, @"recordings\2026-12-14_101718_Weekly_system.wav")));
        Assert.Equal("kept", File.ReadAllText(Path.Combine(current, @"logs\shared.log")));

        Assert.Equal(4, moved);   // config.json, models\, the old log, recordings\

        // Only the conflicting file stays behind in the old folder.
        Assert.Equal([Path.Combine(legacy, @"logs\shared.log")], Directory.GetFiles(legacy, "*", SearchOption.AllDirectories));
    }

    private static void Write(string root, string relative, string content)
    {
        var path = Path.Combine(root, relative);
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, content);
    }
}
