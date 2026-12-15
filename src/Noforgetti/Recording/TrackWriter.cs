using System.Runtime.InteropServices;
using NAudio.Wave;

namespace Noforgetti.Recording;

/// <summary>
/// Writes one capture track as 16-bit mono at the device's sample rate. WASAPI delivers 32-bit
/// float stereo (~1.4 GB per hour); this is a quarter of that (~0.35 GB per hour and track), so a
/// 2-hour call needs ~1.4 GB for both tracks and a WAV stays below the 4 GB RIFF limit (~11 h at 48 kHz). Speech loses
/// nothing: transcription downmixes to mono anyway.
/// </summary>
internal sealed class TrackWriter : IDisposable
{
    // RIFF sizes are 32-bit; stay well clear of 4 GiB so a header update can never overflow.
    public const long MaxBytes = 3_800_000_000;

    private enum Input { Float32, Pcm16, AsIs }

    private readonly WaveFileWriter _writer;
    private readonly Input _input;
    private readonly int _channels;
    private byte[] _scratch = [];

    public TrackWriter(string path, WaveFormat source)
    {
        _channels = Math.Max(1, source.Channels);
        _input = IsFloat(source) && source.BitsPerSample == 32 ? Input.Float32
            : IsPcm(source) && source.BitsPerSample == 16 ? Input.Pcm16
            : Input.AsIs; // Rare 24/32-bit integer devices are written unchanged; the pipeline splits long ones.
        Format = _input == Input.AsIs ? source : new WaveFormat(source.SampleRate, 16, 1);
        _writer = new WaveFileWriter(path, Format);
    }

    public WaveFormat Format { get; }

    /// <summary>How long this track can record before its file gets too big.</summary>
    public TimeSpan SafeLength => TimeSpan.FromSeconds(MaxBytes / (double)Math.Max(1, Format.AverageBytesPerSecond));

    public void Write(byte[] buffer, int bytes)
    {
        lock (_writer)
        {
            if (_input == Input.AsIs)
            {
                _writer.Write(buffer, 0, bytes);
                return;
            }

            var frames = bytes / (_channels * (_input == Input.Float32 ? 4 : 2));
            if (_scratch.Length < frames * 2) _scratch = new byte[frames * 2];
            var written = _input == Input.Float32
                ? DownmixFloat(buffer.AsSpan(0, bytes), _channels, _scratch)
                : DownmixPcm16(buffer.AsSpan(0, bytes), _channels, _scratch);
            _writer.Write(_scratch, 0, written);
        }
    }

    /// <summary>Rewrites the RIFF/data lengths, so the file is valid up to here after a crash.</summary>
    public void Flush()
    {
        lock (_writer) _writer.Flush();
    }

    public void Dispose()
    {
        lock (_writer)
        {
            _writer.Flush();
            _writer.Dispose();
        }
    }

    /// <summary>Averages the channels of 32-bit float frames into 16-bit mono. Returns the bytes written.</summary>
    internal static int DownmixFloat(ReadOnlySpan<byte> input, int channels, Span<byte> output)
    {
        var samples = MemoryMarshal.Cast<byte, float>(input);
        var target = MemoryMarshal.Cast<byte, short>(output);
        var frames = samples.Length / channels;
        for (var frame = 0; frame < frames; frame++)
        {
            var sum = 0f;
            for (var channel = 0; channel < channels; channel++) sum += samples[frame * channels + channel];
            target[frame] = ToShort(sum / channels);
        }

        return frames * 2;
    }

    internal static int DownmixPcm16(ReadOnlySpan<byte> input, int channels, Span<byte> output)
    {
        var samples = MemoryMarshal.Cast<byte, short>(input);
        var target = MemoryMarshal.Cast<byte, short>(output);
        var frames = samples.Length / channels;
        for (var frame = 0; frame < frames; frame++)
        {
            var sum = 0;
            for (var channel = 0; channel < channels; channel++) sum += samples[frame * channels + channel];
            target[frame] = (short)(sum / channels);
        }

        return frames * 2;
    }

    private static short ToShort(float value) => (short)Math.Round(Math.Clamp(value, -1f, 1f) * short.MaxValue);

    private static bool IsFloat(WaveFormat format) =>
        format.Encoding == WaveFormatEncoding.IeeeFloat
        || (format is WaveFormatExtensible extensible && extensible.SubFormat == NAudio.Dmo.AudioMediaSubtypes.MEDIASUBTYPE_IEEE_FLOAT);

    private static bool IsPcm(WaveFormat format) =>
        format.Encoding == WaveFormatEncoding.Pcm
        || (format is WaveFormatExtensible extensible && extensible.SubFormat == NAudio.Dmo.AudioMediaSubtypes.MEDIASUBTYPE_PCM);
}
