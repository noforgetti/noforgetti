using System.Threading.Channels;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Noforgetti.Notes;
using Noforgetti.Platform;
using Noforgetti.Recording;
using Noforgetti.Transcription;

namespace Noforgetti.Pipeline;

/// <summary>
/// Owns the record → transcribe → write-note flow. Recording happens inline; transcription
/// runs on a single background worker so that back-to-back meetings queue rather than
/// competing for the CPU.
/// </summary>
internal sealed class MeetingPipeline : IDisposable
{
    private readonly AppConfig _config;
    private readonly IAudioPlatform _platform;
    private readonly IMeetingRecorder _recorder;
    private readonly ITranscriber _transcriber;
    private readonly NoteWriter _noteWriter;
    private readonly SynchronizationContext _syncContext;
    private readonly Channel<RecordingResult> _queue = Channel.CreateUnbounded<RecordingResult>();
    private readonly CancellationTokenSource _cts = new();
    private readonly Task _worker;
    private readonly Task _modelReady;

    private static readonly TimeSpan MicrophoneCheckDelay = TimeSpan.FromSeconds(60);
    private static readonly TimeSpan MinimumTimeBetweenResumes = TimeSpan.FromSeconds(30);

    private System.Threading.Timer? _maxDurationTimer;
    private System.Threading.Timer? _segmentTimer;
    private DateTimeOffset _meetingStartedAt = DateTimeOffset.Now;

    // Set while the same meeting continues in a new segment (file limit, device change).
    private bool _rotating;
    private System.Threading.Timer? _microphoneCheckTimer;
    private int _pendingJobs;
    private bool _resumePending;
    private DateTime _lastResumeUtc = DateTime.MinValue;

    public event Action<AppState, string>? StateChanged;
    public event Action<string>? NoteWritten;
    public event Action<string>? Failed;

    /// <summary>Something the user should know about while recording carries on.</summary>
    public event Action<string>? Warning;

    /// <summary>Raised when the pipeline stops recording on its own (safety cut-off).</summary>
    public event Action? AutoStopped;

    public bool IsRecording => _recorder.IsRecording;
    public string CurrentTitle { get; private set; } = "";

    public MeetingPipeline(AppConfig config, IAudioPlatform platform)
    {
        _config = config;
        _platform = platform;
        _syncContext = SynchronizationContext.Current ?? new SynchronizationContext();
        _recorder = platform.CreateRecorder(config.Recording);
        _recorder.CaptureFailed += () => Post(ResumeAfterCaptureFailure);
        _transcriber = ITranscriber.Create(config.Transcription);
        _noteWriter = new NoteWriter(config);
        _modelReady = PrepareModelAsync();
        _worker = Task.Run(() => ProcessQueueAsync(_cts.Token));
    }

    public string RecordingsDirectory => _recorder.OutputDirectory;

    public void StartRecording(string? title = null)
    {
        if (_recorder.IsRecording) return;

        var resolved = title ?? _platform.GuessMeetingTitle(_config.Detection);
        CurrentTitle = resolved;

        try
        {
            _recorder.Start(resolved);
            if (!_rotating) _meetingStartedAt = DateTimeOffset.Now;
            StartMaxDurationTimer();
            StartSegmentTimer();
            _microphoneCheckTimer = new System.Threading.Timer(
                _ => Post(CheckMicrophoneSignal), null, MicrophoneCheckDelay, Timeout.InfiniteTimeSpan);
            Report(AppState.Recording, L.T($"Recording “{resolved}”", $"Aufnahme läuft: „{resolved}“"));
        }
        catch (Exception ex)
        {
            Log.Error("Could not start recording", ex);
            Feedback.ErrorReports.Record(ex, "recording");
            Report(AppState.Error, L.T("Recording failed to start", "Aufnahme konnte nicht starten"));
            Post(() => Failed?.Invoke(L.T($"Recording failed to start: {ex.Message}", $"Aufnahme konnte nicht starten: {ex.Message}")));
        }
    }

    public void StopRecording()
    {
        // A stop from the call monitor or the user cancels a resume that is still waiting.
        _resumePending = false;
        StopTimers();
        if (!_recorder.IsRecording) return;

        RecordingResult? result = null;
        try
        {
            result = _recorder.Stop() is { } stopped ? stopped with { MeetingStartedAt = _meetingStartedAt } : null;
        }
        catch (Exception ex)
        {
            Log.Error("Could not stop recording cleanly", ex);
        }

        CurrentTitle = "";

        if (result is null || !result.HasAudio)
        {
            Log.Warn("Recording produced no usable audio; nothing to transcribe.");
            ReportIdle();
            return;
        }

        if (result.Duration.TotalSeconds < _config.Recording.MinimumMeetingSeconds)        {
            Log.Info($"Discarding {result.Duration.TotalSeconds:0}s recording (below minimum).");
            DeleteFiles(result.AudioFiles);
            ReportIdle();
            return;
        }

        Queue(result);
    }

    /// <summary>
    /// "Don't record this call": stops and deletes everything recorded so far, without a note.
    /// Earlier segments of the same call that are still waiting for transcription go too.
    /// </summary>
    public void DiscardRecording()
    {
        _resumePending = false;
        StopTimers();
        if (!_recorder.IsRecording) return;

        RecordingResult? result = null;
        try
        {
            result = _recorder.Stop();
        }
        catch (Exception ex)
        {
            Log.Error("Could not stop recording cleanly", ex);
        }

        if (result is not null) DeleteFiles(result.AudioFiles);
        _discardedMeetings[_meetingStartedAt] = true;
        CurrentTitle = "";
        Log.Info("Recording discarded at the user's request.");
        ReportIdle();
    }

    // Meetings the user discarded; queued segments of them are deleted instead of transcribed.
    // Written on the UI thread, read by the worker.
    private readonly System.Collections.Concurrent.ConcurrentDictionary<DateTimeOffset, bool> _discardedMeetings = new();

    /// <summary>
    /// A headset that drops out (battery, dongle, Bluetooth) kills the capture while Teams
    /// carries on with another device. Save the segment so far and record the rest on the new
    /// default device; the note gets a second section instead of losing the remainder.
    /// </summary>
    private async void ResumeAfterCaptureFailure()
    {
        if (!_recorder.IsRecording) return;

        var title = CurrentTitle;
        var canResume = DateTime.UtcNow - _lastResumeUtc > MinimumTimeBetweenResumes;

        StopRecording();

        if (!canResume)
        {
            Log.Warn("Audio device failed again right after resuming; giving up on this meeting.");
            Post(() => Failed?.Invoke(L.T("Audio device lost twice in a row; recording stopped.", "Audiogerät zweimal hintereinander verloren, Aufnahme beendet.")));
            return;
        }

        Log.Warn("Audio device lost; saved the segment so far, resuming on the current default device.");
        Post(() => Warning?.Invoke(L.T("Audio device lost. The recording so far is saved and recording continues on the current device.", "Audiogerät verloren. Das bisher Aufgenommene ist gesichert, die Aufnahme läuft auf dem aktuellen Gerät weiter.")));

        _lastResumeUtc = DateTime.UtcNow;
        _resumePending = true;

        // Give Windows a moment to promote the new default device.
        await Task.Delay(TimeSpan.FromSeconds(2));

        if (!_resumePending) return;
        _resumePending = false;

        // Same meeting, same note: keep the meeting start.
        _rotating = true;
        try
        {
            StartRecording(title);
        }
        finally
        {
            _rotating = false;
        }
    }

    private void CheckMicrophoneSignal()
    {
        if (!_recorder.IsRecording || _recorder.MicHasSignal) return;

        Log.Warn("Microphone has delivered only silence for the first minute.");
        Warning?.Invoke(L.T("Your microphone track is completely silent. Is the headset muted?", "Deine Mikrofonspur ist komplett stumm. Ist das Headset stummgeschaltet?"));
    }

    /// <summary>
    /// Queues recordings left behind when the app was killed, crashed or lost power before a
    /// note was written. Runs at startup only, so nothing in the folder is still being recorded.
    /// </summary>
    public void RecoverUnprocessedRecordings()
    {
        if (!Directory.Exists(RecordingsDirectory)) return;

        var groups = Directory.EnumerateFiles(RecordingsDirectory, "*.wav")
            .Where(path => path.EndsWith(RecordingFiles.SystemSuffix, StringComparison.OrdinalIgnoreCase)
                        || path.EndsWith(RecordingFiles.MicrophoneSuffix, StringComparison.OrdinalIgnoreCase))
            .GroupBy(path => Path.GetFileName(path)[..Path.GetFileName(path).LastIndexOf('_')]);

        foreach (var group in groups)
        {
            var duration = TimeSpan.Zero;
            string? Readable(string? path)
            {
                if (path is null) return null;
                try
                {
                    var length = PcmWav.ReadDuration(path);
                    // Files from before headers were flushed periodically report zero length.
                    if (length < TimeSpan.FromSeconds(1) && new FileInfo(path).Length > 1_000_000)
                    {
                        throw new InvalidDataException("the WAV header was never finalised");
                    }

                    if (length > duration) duration = length;
                    return path;
                }
                catch (Exception ex)
                {
                    Log.Warn($"Leaving '{Path.GetFileName(path)}' untouched, cannot recover it: {ex.Message}");
                    return null;
                }
            }

            var system = Readable(group.FirstOrDefault(p => p.EndsWith(RecordingFiles.SystemSuffix, StringComparison.OrdinalIgnoreCase)));
            var mic = Readable(group.FirstOrDefault(p => p.EndsWith(RecordingFiles.MicrophoneSuffix, StringComparison.OrdinalIgnoreCase)));
            if (system is null && mic is null) continue;

            var parsed = TryParseRecordingStem(group.Key, out var started, out var title);
            var startedAt = parsed ? new DateTimeOffset(started) : new DateTimeOffset(File.GetCreationTime(system ?? mic!));

            Log.Info($"Recovering unprocessed recording '{title}' ({duration:hh\\:mm\\:ss}).");
            Queue(new RecordingResult(title, startedAt, startedAt + duration, system, mic));
        }
    }

    /// <summary>
    /// Splits a recording file stem, "yyyy-MM-dd_HHmmss_&lt;title&gt;" as written by MeetingRecorder,
    /// into its local start time and title. Returns false, with the whole stem as the title, otherwise.
    /// </summary>
    internal static bool TryParseRecordingStem(string stem, out DateTime startedLocal, out string title)
    {
        var parsed = DateTime.TryParseExact(
            stem.Length > 18 ? stem[..17] : "", "yyyy-MM-dd_HHmmss",
            System.Globalization.CultureInfo.InvariantCulture,
            System.Globalization.DateTimeStyles.AssumeLocal,
            out startedLocal);
        title = parsed ? stem[18..] : stem;
        return parsed;
    }

    /// <summary>
    /// Downloads the speech model at startup rather than after the first meeting, so the first
    /// transcript is not delayed by a download of several hundred megabytes.
    /// </summary>
    private async Task PrepareModelAsync()
    {
        if (!_config.Transcription.Enabled) return;

        try
        {
            var progress = new Progress<string>(message =>
            {
                if (!_recorder.IsRecording) Report(AppState.Idle, message);
            });

            await _transcriber.PrepareAsync(progress, _cts.Token).ConfigureAwait(false);
            if (!_recorder.IsRecording && Volatile.Read(ref _pendingJobs) == 0) ReportIdle();
        }
        catch (OperationCanceledException)
        {
            // Shutting down.
        }
        catch (Exception ex)
        {
            // Transcription retries the download, so a flaky network at startup is not fatal.
            Log.Error("Speech model could not be downloaded", ex);
            Post(() => Failed?.Invoke(L.T(
                $"Speech model download failed ({ex.Message}). It is retried before the next transcription.",
                $"Sprachmodell konnte nicht geladen werden ({ex.Message}). Vor der nächsten Transkription wird es erneut versucht.")));
        }
    }

    /// <summary>Deletes kept audio older than Recording.DeleteAudioAfterDays. Unprocessed WAVs are never touched.</summary>
    public void PurgeExpiredAudio()
    {
        var days = _config.Recording.DeleteAudioAfterDays;
        if (days <= 0 || !Directory.Exists(RecordingsDirectory)) return;

        var cutoff = DateTime.Now.AddDays(-days);
        var expired = Directory.EnumerateFiles(RecordingsDirectory)
            .Where(path => path.EndsWith(".m4a", StringComparison.OrdinalIgnoreCase)
                        || path.EndsWith(".kept.wav", StringComparison.OrdinalIgnoreCase))
            .Where(path => File.GetLastWriteTime(path) < cutoff)
            .ToList();

        DeleteFiles(expired);
        if (expired.Count > 0) Log.Info($"Deleted {expired.Count} audio file(s) older than {days} days.");
    }

    private void Queue(RecordingResult recording)
    {
        Interlocked.Increment(ref _pendingJobs);
        _queue.Writer.TryWrite(recording);
        Report(AppState.Transcribing, L.T($"Queued “{recording.Title}” for transcription", $"„{recording.Title}“ wartet auf Transkription"));
    }

    /// <summary>Queues an existing audio file (any format the platform can decode) for transcription.</summary>
    public void EnqueueExisting(string audioPath, string? title = null)
    {
        if (!File.Exists(audioPath))
        {
            Post(() => Failed?.Invoke(L.T($"File not found: {audioPath}", $"Datei nicht gefunden: {audioPath}")));
            return;
        }

        TimeSpan duration;
        try
        {
            duration = _platform.ReadDuration(audioPath);
        }
        catch (Exception ex)
        {
            Log.Error($"Could not read '{audioPath}'", ex);
            Post(() => Failed?.Invoke(L.T($"Unsupported audio file: {ex.Message}", $"Audiodatei wird nicht unterstützt: {ex.Message}")));
            return;
        }

        var startedAt = new DateTimeOffset(File.GetLastWriteTime(audioPath)) - duration;
        var name = title ?? Path.GetFileNameWithoutExtension(audioPath);

        Queue(new RecordingResult(name, startedAt, startedAt + duration, audioPath, null)
        {
            IsManualImport = true,
        });
    }

    private async Task ProcessQueueAsync(CancellationToken token)
    {
        try
        {
            await foreach (var recording in _queue.Reader.ReadAllAsync(token).ConfigureAwait(false))
            {
                try
                {
                    if (!recording.IsManualImport && _discardedMeetings.ContainsKey(recording.MeetingStart))
                    {
                        Log.Info("Skipping a segment of a discarded meeting.");
                        DeleteFiles(recording.AudioFiles);
                        continue;
                    }

                    await ProcessAsync(recording, token).ConfigureAwait(false);
                }
                catch (OperationCanceledException)
                {
                    break;
                }
                catch (Exception ex)
                {
                    Log.Error($"Failed to process '{recording.Title}'", ex);
                    Feedback.ErrorReports.Record(ex, "transcription");
                    Post(() => Failed?.Invoke(L.T($"Transcription failed: {ex.Message}", $"Transkription fehlgeschlagen: {ex.Message}")));
                }
                finally
                {
                    if (Interlocked.Decrement(ref _pendingJobs) <= 0 && !_recorder.IsRecording) ReportIdle();
                }
            }
        }
        catch (OperationCanceledException)
        {
            // Normal shutdown.
        }
    }

    private async Task ProcessAsync(RecordingResult recording, CancellationToken token)
    {
        await _modelReady.ConfigureAwait(false);
        Report(AppState.Transcribing, L.T($"Transcribing “{recording.Title}”", $"Transkribiere „{recording.Title}“"));
        var segments = new List<TranscriptSegment>();
        var tempFiles = new List<string>();

        if (_config.Transcription.Enabled)
        {
            var progress = new Progress<string>(message => Report(AppState.Transcribing, message));

            foreach (var (source, speaker) in EnumerateTracks(recording))
            {
                token.ThrowIfCancellationRequested();

                var tempPath = Path.Combine(Path.GetTempPath(), $"ms-{Guid.NewGuid():N}.wav");
                tempFiles.Add(tempPath);

                var converted = _platform.ConvertForTranscription(source, tempPath);
                if (converted is null) continue;

                Report(AppState.Transcribing, L.T($"Transcribing {speaker} track ({converted.Duration:hh\\:mm\\:ss})…", $"Transkribiere Spur „{speaker}“ ({converted.Duration:hh\\:mm\\:ss})…"));
                segments.AddRange(await _transcriber
                    .TranscribeAsync(converted, speaker, progress, token)
                    .ConfigureAwait(false));
            }
        }

        DeleteFiles(tempFiles);

        var transcript = EchoFilter.Apply(segments, _config.Transcription);

        // Compress before writing the note so its frontmatter points at the files that remain.
        if (_config.Recording.KeepAudioFiles && !recording.IsManualImport)
        {
            Report(AppState.Transcribing, L.T("Compressing audio…", "Komprimiere Audio…"));
            recording = recording with
            {
                SystemAudioPath = _platform.Compress(recording.SystemAudioPath),
                MicrophonePath = _platform.Compress(recording.MicrophonePath),
            };
        }

        var path = _noteWriter.Write(recording, transcript);

        if (!_config.Recording.KeepAudioFiles && !recording.IsManualImport) DeleteFiles(recording.AudioFiles);
        PurgeExpiredAudio();

        Post(() => NoteWritten?.Invoke(path));
        AfterNoteHook.Run(_config.Notes.AfterNoteCommand, path, recording.Title, recording.StartedAt);
    }

    private IEnumerable<(string Path, string Speaker)> EnumerateTracks(RecordingResult recording)
    {
        if (recording.MicrophonePath is not null)
        {
            yield return (recording.MicrophonePath, _config.Transcription.SelfSpeakerLabel);
        }

        if (recording.SystemAudioPath is not null)
        {
            yield return (recording.SystemAudioPath, _config.Transcription.OthersSpeakerLabel);
        }
    }

    /// <summary>
    /// A WAV file cannot grow past 4 GB. Long before that, save what we have as one segment and
    /// carry on in a new file; the note then gets a second section, like after a device change.
    /// </summary>
    private void StartSegmentTimer()
    {
        _segmentTimer?.Dispose();
        var length = _recorder.SafeLength;
        if (length >= TimeSpan.FromHours(24)) return;
        _segmentTimer = new System.Threading.Timer(_ => Post(RotateSegment), null, length, Timeout.InfiniteTimeSpan);
    }

    private void RotateSegment()
    {
        if (!_recorder.IsRecording) return;

        var title = CurrentTitle;
        Log.Info("Recording file is getting large; continuing the meeting in a new segment.");
        _rotating = true;
        try
        {
            StopRecording();
            StartRecording(title);
        }
        finally
        {
            _rotating = false;
        }
    }

    private void StartMaxDurationTimer()
    {
        _maxDurationTimer?.Dispose();
        var hours = TimeSpan.FromHours(Math.Clamp(_config.Recording.MaxMeetingHours, 0.1, 24));
        // Counted from the meeting start, so splitting into segments does not extend the limit.
        var limit = hours - (DateTimeOffset.Now - _meetingStartedAt);
        if (limit < TimeSpan.FromSeconds(1)) limit = TimeSpan.FromSeconds(1);

        _maxDurationTimer = new System.Threading.Timer(_ =>
        {
            Log.Warn($"Maximum recording length ({hours.TotalHours:0.#}h) reached; stopping.");
            Post(() =>
            {
                StopRecording();
                AutoStopped?.Invoke();
            });
        }, null, limit, Timeout.InfiniteTimeSpan);
    }

    private void StopTimers()
    {
        _segmentTimer?.Dispose();
        _segmentTimer = null;
        _maxDurationTimer?.Dispose();
        _maxDurationTimer = null;
        _microphoneCheckTimer?.Dispose();
        _microphoneCheckTimer = null;
    }

    private static void DeleteFiles(IEnumerable<string> files)
    {
        foreach (var file in files)
        {
            try
            {
                if (File.Exists(file)) File.Delete(file);
            }
            catch (Exception ex)
            {
                Log.Warn($"Could not delete '{file}': {ex.Message}");
            }
        }
    }

    private void ReportIdle() => Report(AppState.Idle, L.T("Watching for Teams calls", "Wartet auf Teams-Anrufe"));

    private void Report(AppState state, string status) => Post(() => StateChanged?.Invoke(state, status));

    private void Post(Action action) => _syncContext.Post(_ => action(), null);

    public void Dispose()
    {
        _resumePending = false;
        StopTimers();

        // Give an in-flight meeting a chance to be saved rather than losing it.
        if (_recorder.IsRecording) StopRecording();

        _queue.Writer.TryComplete();

        try
        {
            _worker.Wait(TimeSpan.FromMinutes(2));
        }
        catch
        {
            // Shutdown is best-effort.
        }

        _cts.Cancel();
        _cts.Dispose();
        _recorder.Dispose();
        _transcriber.Dispose();
    }
}
