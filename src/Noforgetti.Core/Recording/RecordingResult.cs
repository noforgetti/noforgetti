namespace Noforgetti.Recording;

/// <summary>The audio captured for one meeting.</summary>
internal sealed record RecordingResult(
    string Title,
    DateTimeOffset StartedAt,
    DateTimeOffset EndedAt,
    string? SystemAudioPath,
    string? MicrophonePath)
{
    /// <summary>
    /// When the meeting began. A call that is split (headset change, very long call) is recorded
    /// in several segments; they share this, so they end up in the same note.
    /// </summary>
    public DateTimeOffset MeetingStartedAt { get; init; }

    public DateTimeOffset MeetingStart => MeetingStartedAt == default ? StartedAt : MeetingStartedAt;

    /// <summary>Set for files the user imported by hand: never delete them, never length-filter them.</summary>
    public bool IsManualImport { get; init; }

    public TimeSpan Duration => EndedAt - StartedAt;

    public bool HasAudio => SystemAudioPath is not null || MicrophonePath is not null;

    public IEnumerable<string> AudioFiles
    {
        get
        {
            if (SystemAudioPath is not null) yield return SystemAudioPath;
            if (MicrophonePath is not null) yield return MicrophonePath;
        }
    }
}
