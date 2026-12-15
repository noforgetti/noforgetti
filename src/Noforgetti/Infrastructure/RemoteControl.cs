using System.Runtime.Versioning;

namespace Noforgetti.Infrastructure;

/// <summary>
/// Lets a second Noforgetti.exe start or stop recording in the running instance, for hotkeys,
/// Stream Deck buttons, scripts, or calls the detector cannot see (Teams in a browser, Zoom).
/// Each command is a named event, so no port is opened and only the same user can signal it.
/// </summary>
[SupportedOSPlatform("windows")]
internal static class RemoteControl
{
    public const string Start = "start-recording";
    public const string Stop = "stop-recording";
    public const string Toggle = "toggle-recording";

    public static readonly string[] Commands = [Start, Stop, Toggle];

    private static string EventName(string command) => $@"Local\Noforgetti.{command}";

    /// <summary>Signals the running instance. False when Noforgetti is not running.</summary>
    public static bool Send(string command)
    {
        if (!EventWaitHandle.TryOpenExisting(EventName(command), out var signal)) return false;

        using (signal) signal.Set();
        return true;
    }

    /// <summary>Calls <paramref name="handler"/> on the captured UI context for every command received.</summary>
    public static IDisposable Listen(Action<string> handler)
    {
        var ui = SynchronizationContext.Current ?? new SynchronizationContext();
        var registrations = new List<(EventWaitHandle Handle, RegisteredWaitHandle Wait)>();

        foreach (var command in Commands)
        {
            var handle = new EventWaitHandle(false, EventResetMode.AutoReset, EventName(command));
            var wait = ThreadPool.RegisterWaitForSingleObject(
                handle, (_, _) => ui.Post(_ => handler(command), null), null, Timeout.Infinite, executeOnlyOnce: false);
            registrations.Add((handle, wait));
        }

        return new Registrations(registrations);
    }

    private sealed class Registrations(List<(EventWaitHandle Handle, RegisteredWaitHandle Wait)> items) : IDisposable
    {
        public void Dispose()
        {
            foreach (var (handle, wait) in items)
            {
                wait.Unregister(null);
                handle.Dispose();
            }
        }
    }
}
