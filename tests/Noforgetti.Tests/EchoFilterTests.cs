using Noforgetti.Configuration;
using Noforgetti.Transcription;

namespace Noforgetti.Tests;

public class EchoFilterTests
{
    // Labels come from L.T(...), so build segments from the config rather than hard-coding English.
    private readonly TranscriptionConfig _config = new();

    private TranscriptSegment Me(double start, double end, string text) =>
        new(_config.SelfSpeakerLabel, TimeSpan.FromSeconds(start), TimeSpan.FromSeconds(end), text);

    private TranscriptSegment Them(double start, double end, string text) =>
        new(_config.OthersSpeakerLabel, TimeSpan.FromSeconds(start), TimeSpan.FromSeconds(end), text);

    [Fact]
    public void Drops_a_microphone_line_that_repeats_overlapping_participant_speech()
    {
        var participants = Them(10, 14, "We should ship the release on Friday.");
        var echo = Me(10.4, 14.3, "we should ship the release on friday");

        var result = EchoFilter.Apply([participants, echo], _config);

        Assert.Equal(participants, Assert.Single(result));
    }

    [Fact]
    public void Keeps_genuine_microphone_speech()
    {
        var segments = new[]
        {
            Them(10, 14, "We should ship the release on Friday."),
            Me(15, 18, "I disagree, QA has not signed off yet."),
        };

        Assert.Equal(segments, EchoFilter.Apply(segments, _config));
    }

    [Fact]
    public void Keeps_the_same_words_when_they_were_said_at_a_different_time()
    {
        // Repeating what someone said a minute ago is not echo.
        var segments = new[]
        {
            Them(10, 14, "We should ship the release on Friday."),
            Me(70, 74, "We should ship the release on Friday."),
        };

        Assert.Equal(segments, EchoFilter.Apply(segments, _config));
    }

    [Fact]
    public void Does_nothing_when_disabled()
    {
        _config.SuppressMicrophoneEcho = false;
        var segments = new[]
        {
            Them(10, 14, "We should ship the release on Friday."),
            Me(10.4, 14.3, "we should ship the release on friday"),
        };

        Assert.Equal(segments, EchoFilter.Apply(segments, _config));
    }
}
