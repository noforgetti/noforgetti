namespace Noforgetti.Transcription;

/// <summary>A 16 kHz mono WAV plus a coarse loudness envelope used to reject silence.</summary>
internal sealed record ConvertedAudio(string Path, TimeSpan Duration, float[] Envelope, double WindowSeconds)
{
    /// <summary>Loudest window (RMS, 0..1) inside the given time range.</summary>
    public float PeakRms(TimeSpan start, TimeSpan end)
    {
        if (Envelope.Length == 0) return 1f;

        var from = Math.Clamp((int)(start.TotalSeconds / WindowSeconds), 0, Envelope.Length - 1);
        var to = Math.Clamp((int)Math.Ceiling(end.TotalSeconds / WindowSeconds), from + 1, Envelope.Length);

        var peak = 0f;
        for (var i = from; i < to; i++) peak = Math.Max(peak, Envelope[i]);
        return peak;
    }
}
