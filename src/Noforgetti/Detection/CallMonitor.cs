using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.Detection;

/// <summary>
/// Polls the detection probes on a background loop and raises debounced call start/stop events.
/// Events are marshalled back to the thread that constructed the monitor.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class CallMonitor : IDisposable
{
    private readonly DetectionConfig _config;
    private readonly AudioSessionProbe? _audioProbe;
    private readonly MicrophoneConsentProbe? _registryProbe;
    private readonly AudioSessionProbe? _browserAudioProbe;
    private readonly MicrophoneConsentProbe? _browserRegistryProbe;
    private readonly SynchronizationContext _syncContext;
    private readonly CancellationTokenSource _cts = new();

    private Task? _loop;
    private int _hits;
    private int _misses;

    public event Action? CallStarted;
    public event Action? CallEnded;

    public bool IsInCall { get; private set; }

    /// <summary>What the current call runs in, for the meeting title. Set before <see cref="CallStarted"/>.</summary>
    public CallSource Source { get; private set; } = new(null, false);
    public bool IsPaused { get; set; }

    public CallMonitor(DetectionConfig config)
    {
        _config = config;
        _syncContext = SynchronizationContext.Current ?? new SynchronizationContext();

        var apps = config.ActiveProcessPattern();
        if (apps != MeetingApps.Nothing)
        {
            if (config.UseAudioSessions) _audioProbe = new AudioSessionProbe(apps);
            if (config.UseMicrophoneConsentRegistry) _registryProbe = new MicrophoneConsentProbe(apps);
        }

        if (config.DetectBrowserMeetings && config.ActiveBrowserTitlePattern() != MeetingApps.Nothing)
        {
            if (config.UseAudioSessions) _browserAudioProbe = new AudioSessionProbe(config.BrowserProcessPattern);
            if (config.UseMicrophoneConsentRegistry) _browserRegistryProbe = new MicrophoneConsentProbe(config.BrowserProcessPattern);
        }

        if (_audioProbe is null && _registryProbe is null && _browserAudioProbe is null && _browserRegistryProbe is null)
        {
            Log.Warn("All detection probes or meeting apps are switched off; automatic recording will never trigger.");
        }
    }

    public void Start()
    {
        _loop ??= Task.Run(() => RunAsync(_cts.Token));
    }

    private async Task RunAsync(CancellationToken token)
    {
        var interval = TimeSpan.FromSeconds(Math.Clamp(_config.PollSeconds, 1, 60));
        using var timer = new PeriodicTimer(interval);
        Log.Info($"Call monitor started (poll every {interval.TotalSeconds:0}s).");

        var pollCount = 0;

        while (await timer.WaitForNextTickAsync(token).ConfigureAwait(false))
        {
            if (IsPaused) continue;

            try
            {
                // Recycled PIDs are rare, but clearing periodically keeps the cache honest.
                if (++pollCount % 150 == 0)
                {
                    _audioProbe?.ResetCache();
                    _browserAudioProbe?.ResetCache();
                }

                var detected = Probe();
                Evaluate(detected);
            }
            catch (Exception ex)
            {
                Log.Error("Detection poll failed", ex);
            }
        }
    }

    private bool Probe()
    {
        if (_audioProbe is not null && _audioProbe.IsCallActive())
        {
            Source = new CallSource(_audioProbe.LastMatch, false);
            return true;
        }

        if (_registryProbe is not null && _registryProbe.IsCallActive())
        {
            Source = new CallSource(_registryProbe.LastMatch, false);
            return true;
        }

        var browserUsesMic = (_browserAudioProbe?.IsCallActive() ?? false) || (_browserRegistryProbe?.IsCallActive() ?? false);
        if (!browserUsesMic) return false;

        // A browser also uses the microphone for dictation or a voice message, so a call only starts
        // when a window looks like a meeting. Once running, the meeting tab may no longer be the
        // visible one, so the microphone alone keeps the call going.
        if (IsInCall && Source.IsBrowser) return true;
        if (!MeetingTitleResolver.BrowserShowsMeeting(_config)) return false;

        Source = new CallSource(_browserAudioProbe?.LastMatch ?? _browserRegistryProbe?.LastMatch, true);
        return true;
    }

    private void Evaluate(bool detected)
    {
        if (detected)
        {
            _misses = 0;
            _hits++;

            if (!IsInCall && _hits >= Math.Max(1, _config.StartAfterConsecutiveHits))
            {
                IsInCall = true;
                Log.Info("Call detected.");
                Post(CallStarted);
            }
        }
        else
        {
            _hits = 0;
            _misses++;

            if (IsInCall && _misses >= Math.Max(1, _config.StopAfterConsecutiveMisses))
            {
                IsInCall = false;
                Log.Info("Call ended.");
                Post(CallEnded);
            }
        }
    }

    /// <summary>Lets the pipeline keep the monitor's view of the world consistent after a manual start/stop.</summary>
    public void OverrideState(bool inCall)
    {
        IsInCall = inCall;
        _hits = 0;
        _misses = 0;
    }

    private void Post(Action? handler)
    {
        if (handler is null) return;
        _syncContext.Post(_ => handler(), null);
    }

    public void Dispose()
    {
        _cts.Cancel();
        try
        {
            _loop?.Wait(TimeSpan.FromSeconds(3));
        }
        catch
        {
            // Cancellation during shutdown is expected.
        }

        _cts.Dispose();
        _audioProbe?.Dispose();
        _browserAudioProbe?.Dispose();
    }
}

/// <summary>The app a call runs in: a process name (null when unknown, e.g. the packaged Teams) and whether it is a browser.</summary>
internal sealed record CallSource(string? ProcessName, bool IsBrowser);
