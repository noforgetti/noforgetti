using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using NAudio.CoreAudioApi;
using NAudio.Wave;

namespace Noforgetti.Recording;

/// <summary>
/// Records the meeting as two independent WAV tracks: system output (everyone else) and
/// the microphone (you). Keeping them separate gives speaker attribution without a
/// diarization model.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class MeetingRecorder : Noforgetti.Platform.IMeetingRecorder
{
    public const string SystemSuffix = RecordingFiles.SystemSuffix;
    public const string MicrophoneSuffix = RecordingFiles.MicrophoneSuffix;

    // WAV lengths live in the header, which is normally only written on close. Rewriting it
    // periodically means a crash or power loss costs at most this much audio, not the meeting.
    private static readonly TimeSpan HeaderFlushInterval = TimeSpan.FromSeconds(5);

    // A muted headset delivers (near-)digital silence; an open microphone picks up room noise,
    // breathing or typing above -60 dBFS within a minute.
    private const float SilencePeak = 0.001f;

    private readonly RecordingConfig _config;
    private System.Threading.Timer? _flushTimer;
    private int _captureFailed;
    private volatile bool _micHasSignal;

    private WasapiLoopbackCapture? _systemCapture;
    private WasapiCapture? _micCapture;
    private TrackWriter? _systemWriter;
    private TrackWriter? _micWriter;

    // Playing silence keeps the render endpoint active so loopback capture keeps
    // delivering buffers even when nobody is speaking; without it the system track
    // drifts out of alignment with the microphone track.
    private WasapiOut? _silenceKeepAlive;

    private string? _systemPath;
    private string? _micPath;
    private DateTimeOffset _startedAt;
    private string _title = "Teams Meeting";

    public bool IsRecording { get; private set; }
    public DateTimeOffset StartedAt => _startedAt;

    /// <summary>How long this recording can run before a track file gets too big; the pipeline starts a new segment then.</summary>
    public TimeSpan SafeLength =>
        new[] { _systemWriter?.SafeLength, _micWriter?.SafeLength }.OfType<TimeSpan>().DefaultIfEmpty(TimeSpan.MaxValue).Min();

    /// <summary>False while the microphone has delivered nothing but digital silence (e.g. a hardware-muted headset).</summary>
    public bool MicHasSignal => _micCapture is null || _micHasSignal;

    /// <summary>Raised once per recording, on a capture thread, when a device stops delivering audio.</summary>
    public event Action? CaptureFailed;

    public MeetingRecorder(RecordingConfig config) => _config = config;

    public string OutputDirectory =>
        string.IsNullOrWhiteSpace(_config.OutputDirectory)
            ? Paths.DefaultRecordingsDir
            : _config.OutputDirectory;

    public void Start(string title)
    {
        if (IsRecording) return;

        _title = title;
        _startedAt = DateTimeOffset.Now;
        _captureFailed = 0;
        _micHasSignal = false;
        Directory.CreateDirectory(OutputDirectory);

        var stem = $"{_startedAt:yyyy-MM-dd_HHmmss}_{FileNames.Sanitize(title)}";

        try
        {
            if (_config.RecordSystemAudio) StartSystemCapture(stem);
            if (_config.RecordMicrophone) StartMicrophoneCapture(stem);
        }
        catch (Exception ex)
        {
            Log.Error("Failed to start recording", ex);
            SafeTeardown();
            throw;
        }

        if (_systemCapture is null && _micCapture is null)
        {
            throw new InvalidOperationException(L.T("No audio device could be opened for recording.", "Kein Audiogerät ließ sich für die Aufnahme öffnen."));
        }

        IsRecording = true;
        _flushTimer = new System.Threading.Timer(_ => FlushHeaders(), null, HeaderFlushInterval, HeaderFlushInterval);
        Log.Info($"Recording started: '{title}' (system: {_systemCapture is not null}, mic: {_micCapture is not null}).");
    }

    private void StartSystemCapture(string stem)
    {
        var device = DeviceLocator.FindRender(_config.SystemAudioDeviceName);
        if (device is null)
        {
            Log.Warn("No playback device found; system audio will not be recorded.");
            return;
        }

        _systemCapture = new WasapiLoopbackCapture(device);
        _systemPath = Path.Combine(OutputDirectory, stem + SystemSuffix);
        _systemWriter = new TrackWriter(_systemPath, _systemCapture.WaveFormat);

        _systemCapture.DataAvailable += (_, e) => WriteSafely(_systemWriter, e);
        _systemCapture.RecordingStopped += (_, e) => OnCaptureStopped("system", e);

        StartSilenceKeepAlive(device, _systemCapture.WaveFormat);
        _systemCapture.StartRecording();
    }

    private void StartMicrophoneCapture(string stem)
    {
        var device = DeviceLocator.FindCapture(_config.MicrophoneDeviceName);
        if (device is null)
        {
            Log.Warn("No microphone found; only system audio will be recorded.");
            return;
        }

        _micCapture = new WasapiCapture(device);
        _micPath = Path.Combine(OutputDirectory, stem + MicrophoneSuffix);
        _micWriter = new TrackWriter(_micPath, _micCapture.WaveFormat);

        var bits = _micCapture.WaveFormat.BitsPerSample;
        _micCapture.DataAvailable += (_, e) =>
        {
            if (!_micHasSignal && Peak(e.Buffer, e.BytesRecorded, bits) > SilencePeak) _micHasSignal = true;
            WriteSafely(_micWriter, e);
        };
        _micCapture.RecordingStopped += (_, e) => OnCaptureStopped("microphone", e);
        _micCapture.StartRecording();
    }

    private void StartSilenceKeepAlive(MMDevice device, WaveFormat format)
    {
        try
        {
            _silenceKeepAlive = new WasapiOut(device, AudioClientShareMode.Shared, false, 200);
            _silenceKeepAlive.Init(new SilenceProvider(format));
            _silenceKeepAlive.Play();
        }
        catch (Exception ex)
        {
            // Not fatal: the tracks may drift slightly during long silences.
            Log.Warn($"Could not start loopback keep-alive: {ex.Message}");
            _silenceKeepAlive?.Dispose();
            _silenceKeepAlive = null;
        }
    }

    private static void WriteSafely(TrackWriter? writer, WaveInEventArgs e)
    {
        if (writer is null) return;

        try
        {
            writer.Write(e.Buffer, e.BytesRecorded);
        }
        catch (Exception ex)
        {
            Log.Error("Failed writing audio buffer", ex);
        }
    }

    private void OnCaptureStopped(string track, StoppedEventArgs e)
    {
        if (e.Exception is null) return;

        Log.Error($"{track} capture stopped unexpectedly", e.Exception);
        // Both tracks usually die together when a headset drops out; report it once.
        if (Interlocked.Exchange(ref _captureFailed, 1) == 0) CaptureFailed?.Invoke();
    }

    /// <summary>Peak absolute sample (0..1). Shared-mode WASAPI delivers 32-bit float or 16-bit PCM.</summary>
    internal static float Peak(byte[] buffer, int bytes, int bitsPerSample)
    {
        var peak = 0f;
        if (bitsPerSample == 32)
        {
            foreach (var sample in MemoryMarshal.Cast<byte, float>(buffer.AsSpan(0, bytes))) peak = Math.Max(peak, Math.Abs(sample));
        }
        else if (bitsPerSample == 16)
        {
            foreach (var sample in MemoryMarshal.Cast<byte, short>(buffer.AsSpan(0, bytes))) peak = Math.Max(peak, Math.Abs(sample / 32768f));
        }
        else
        {
            return 1f; // Unknown format: assume signal rather than warn wrongly.
        }

        return peak;
    }

    private void FlushHeaders()
    {
        foreach (var writer in new[] { _systemWriter, _micWriter })
        {
            if (writer is null) continue;

            try
            {
                writer.Flush();
            }
            catch (ObjectDisposedException)
            {
                // Recording stopped between the timer firing and the flush.
            }
            catch (Exception ex)
            {
                Log.Warn($"Could not update WAV header: {ex.Message}");
            }
        }
    }

    public RecordingResult? Stop()
    {
        if (!IsRecording) return null;

        IsRecording = false;
        var endedAt = DateTimeOffset.Now;
        _flushTimer?.Dispose();
        _flushTimer = null;

        try
        {
            _systemCapture?.StopRecording();
            _micCapture?.StopRecording();
            // WASAPI raises DataAvailable on a pool thread; give in-flight buffers a moment to land.
            Thread.Sleep(300);
        }
        catch (Exception ex)
        {
            Log.Error("Error stopping capture", ex);
        }

        FlushAndClose();
        SafeTeardown();

        var result = new RecordingResult(_title, _startedAt, endedAt, NullIfEmpty(_systemPath), NullIfEmpty(_micPath));
        _systemPath = null;
        _micPath = null;

        Log.Info($"Recording stopped after {result.Duration:hh\\:mm\\:ss}.");
        return result;
    }

    private void FlushAndClose()
    {
        foreach (var writer in new[] { _systemWriter, _micWriter })
        {
            if (writer is null) continue;

            try
            {
                writer.Dispose();
            }
            catch (Exception ex)
            {
                Log.Error("Error closing WAV writer", ex);
            }
        }

        _systemWriter = null;
        _micWriter = null;
    }

    private void SafeTeardown()
    {
        try { _silenceKeepAlive?.Stop(); } catch { /* best effort */ }

        _silenceKeepAlive?.Dispose();
        _systemCapture?.Dispose();
        _micCapture?.Dispose();

        _silenceKeepAlive = null;
        _systemCapture = null;
        _micCapture = null;
    }

    private static string? NullIfEmpty(string? path) =>
        path is not null && File.Exists(path) && new FileInfo(path).Length > 1024 ? path : null;

    public void Dispose()
    {
        if (IsRecording) Stop();
        FlushAndClose();
        SafeTeardown();
    }
}
