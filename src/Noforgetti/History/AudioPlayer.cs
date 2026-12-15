using System.Runtime.Versioning;
using NAudio.Wave;
using NAudio.Wave.SampleProviders;

namespace Noforgetti.History;

/// <summary>
/// Plays a meeting: each recording's two tracks (you and the others) are mixed, and the
/// recordings of one note play one after the other on a single timeline.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class AudioPlayer : IDisposable
{
    private const int SampleRate = 48000;

    private readonly SynchronizationContext _ui = SynchronizationContext.Current ?? new SynchronizationContext();
    private IReadOnlyList<MeetingSegment> _segments = [];
    private TimeSpan[] _offsets = [];
    private int _segment;
    private WaveOutEvent? _output;
    private List<WaveStream> _readers = [];
    private bool _stopping;

    public string? CurrentKey { get; private set; }

    public bool IsPlaying => _output?.PlaybackState == PlaybackState.Playing;

    public TimeSpan Duration { get; private set; }

    public TimeSpan Position =>
        _readers.Count == 0 ? TimeSpan.Zero : _offsets[_segment] + _readers.Max(r => r.CurrentTime);

    /// <summary>Raised on the UI thread when the last recording has played to the end.</summary>
    public event Action? Finished;

    public void Play(string key, IReadOnlyList<MeetingSegment> segments)
    {
        if (CurrentKey == key && _output is not null)
        {
            _output.Play();
            return;
        }

        Stop();
        _segmentIndex = [.. segments.Select((segment, index) => (segment, index)).Where(s => s.segment.AudioFiles.Count > 0).Select(s => s.index)];
        _segments = [.. segments.Where(s => s.AudioFiles.Count > 0)];
        if (_segments.Count == 0) throw new FileNotFoundException("No audio for this meeting.");

        _offsets = new TimeSpan[_segments.Count];
        var total = TimeSpan.Zero;
        for (var i = 0; i < _segments.Count; i++)
        {
            _offsets[i] = total;
            total += LengthOf(_segments[i]);
        }

        Duration = total;
        CurrentKey = key;
        OpenSegment(0, TimeSpan.Zero);
        _output!.Play();
    }

    public void Pause() => _output?.Pause();

    // Index in the list passed to Play for each playable segment (segments without audio are skipped).
    private int[] _segmentIndex = [];

    /// <summary>Jumps to a time within one recording segment, as transcript times count from the segment start.</summary>
    public void Seek(int segment, TimeSpan offset)
    {
        var playable = Array.IndexOf(_segmentIndex, segment);
        if (playable >= 0) Seek(_offsets[playable] + offset);
    }

    public void Seek(TimeSpan position)
    {
        if (CurrentKey is null) return;

        position = TimeSpan.FromTicks(Math.Clamp(position.Ticks, 0, Duration.Ticks));
        var index = Array.FindLastIndex(_offsets, offset => offset <= position);
        var playing = IsPlaying;

        if (index != _segment || _output is null)
        {
            OpenSegment(Math.Max(0, index), position - _offsets[Math.Max(0, index)]);
        }
        else
        {
            foreach (var reader in _readers) reader.CurrentTime = position - _offsets[index];
        }

        if (playing) _output!.Play();
    }

    public void Stop()
    {
        CloseOutput();
        CurrentKey = null;
        Duration = TimeSpan.Zero;
    }

    private void OpenSegment(int index, TimeSpan offset)
    {
        CloseOutput();
        _segment = index;

        _readers = [.. _segments[index].AudioFiles.Where(File.Exists).Select(file => (WaveStream)new MediaFoundationReader(file))];
        foreach (var reader in _readers) reader.CurrentTime = offset;

        var mixer = new MixingSampleProvider(_readers.Select(r => Normalize(r.ToSampleProvider()))) { ReadFully = false };
        _output = new WaveOutEvent { DesiredLatency = 200 };
        _output.PlaybackStopped += OnPlaybackStopped;
        _output.Init(mixer);
    }

    private void OnPlaybackStopped(object? sender, StoppedEventArgs e)
    {
        if (_stopping || sender != _output) return;

        _ui.Post(_ =>
        {
            if (sender != _output) return;

            if (_segment + 1 < _segments.Count)
            {
                OpenSegment(_segment + 1, TimeSpan.Zero);
                _output!.Play();
                return;
            }

            Stop();
            Finished?.Invoke();
        }, null);
    }

    /// <summary>Same rate and channel count for every track, so they can be mixed.</summary>
    private static ISampleProvider Normalize(ISampleProvider provider)
    {
        if (provider.WaveFormat.Channels > 2) provider = new Transcription.MonoDownmixSampleProvider(provider);
        if (provider.WaveFormat.SampleRate != SampleRate) provider = new WdlResamplingSampleProvider(provider, SampleRate);
        if (provider.WaveFormat.Channels == 1) provider = new MonoToStereoSampleProvider(provider);
        return provider;
    }

    private static TimeSpan LengthOf(MeetingSegment segment)
    {
        var longest = TimeSpan.Zero;
        foreach (var file in segment.AudioFiles.Where(File.Exists))
        {
            using var reader = new MediaFoundationReader(file);
            if (reader.TotalTime > longest) longest = reader.TotalTime;
        }

        return longest;
    }

    private void CloseOutput()
    {
        _stopping = true;
        try
        {
            _output?.Stop();
            _output?.Dispose();
            foreach (var reader in _readers) reader.Dispose();
        }
        finally
        {
            _output = null;
            _readers = [];
            _stopping = false;
        }
    }

    public void Dispose() => Stop();
}
