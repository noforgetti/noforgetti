using System.Buffers.Binary;

namespace Noforgetti.Transcription;

/// <summary>
/// Reads the WAV files Noforgetti writes itself (16-bit PCM or 32-bit float), so the core needs
/// no audio library on any platform. Other formats are the platform's job (IAudioPlatform).
/// </summary>
internal static class PcmWav
{
    internal sealed record Format(int SampleRate, int Channels, int BitsPerSample, bool IsFloat, long DataOffset, long DataLength)
    {
        public int BlockAlign => Channels * BitsPerSample / 8;

        public TimeSpan Duration => TimeSpan.FromSeconds(DataLength / (double)(SampleRate * BlockAlign));
    }

    /// <summary>Length of a WAV. Throws <see cref="InvalidDataException"/> for a file that is not a readable WAV.</summary>
    public static TimeSpan ReadDuration(string path)
    {
        using var stream = File.OpenRead(path);
        return ReadFormat(stream).Duration;
    }

    public static Format ReadFormat(Stream stream)
    {
        Span<byte> header = stackalloc byte[12];
        stream.ReadExactly(header);
        if (!header[..4].SequenceEqual("RIFF"u8) || !header[8..12].SequenceEqual("WAVE"u8))
        {
            throw new InvalidDataException("Not a WAV file.");
        }

        int sampleRate = 0, channels = 0, bits = 0;
        var isFloat = false;
        Span<byte> chunk = stackalloc byte[8];
        while (stream.Read(chunk) == 8)
        {
            var id = chunk[..4];
            var size = BinaryPrimitives.ReadUInt32LittleEndian(chunk[4..]);
            if (id.SequenceEqual("fmt "u8))
            {
                var fmt = new byte[size];
                stream.ReadExactly(fmt);
                var tag = BinaryPrimitives.ReadUInt16LittleEndian(fmt);
                channels = BinaryPrimitives.ReadUInt16LittleEndian(fmt.AsSpan(2));
                sampleRate = BinaryPrimitives.ReadInt32LittleEndian(fmt.AsSpan(4));
                bits = BinaryPrimitives.ReadUInt16LittleEndian(fmt.AsSpan(14));
                // WAVE_FORMAT_EXTENSIBLE keeps the real format tag in the first two bytes of the sub-format GUID.
                if (tag == 0xFFFE && size >= 26) tag = BinaryPrimitives.ReadUInt16LittleEndian(fmt.AsSpan(24));
                isFloat = tag == 3;
                if (tag is not (1 or 3)) throw new InvalidDataException($"Unsupported WAV encoding {tag}.");
            }
            else if (id.SequenceEqual("data"u8))
            {
                if (sampleRate == 0) throw new InvalidDataException("WAV data before its format.");
                var offset = stream.Position;
                // A crashed recording may carry a stale length; never claim more than the file holds.
                var length = Math.Min(size, stream.Length - offset);
                return new Format(sampleRate, channels, bits, isFloat, offset, length);
            }
            else
            {
                stream.Seek(size + (size & 1), SeekOrigin.Current);
            }
        }

        throw new InvalidDataException("WAV without audio data.");
    }

    /// <summary>
    /// Streams a mono 16-bit or float WAV as float samples in blocks of <paramref name="blockSize"/>;
    /// the last block is padded with silence. This is what the converter writes for transcription.
    /// </summary>
    public static IEnumerable<float[]> ReadMonoBlocks(string path, int blockSize)
    {
        using var stream = File.OpenRead(path);
        var format = ReadFormat(stream);
        if (format.Channels != 1 || !(format.BitsPerSample == 16 || (format.IsFloat && format.BitsPerSample == 32)))
        {
            throw new InvalidDataException("Expected a mono 16-bit or float WAV.");
        }

        stream.Position = format.DataOffset;
        var bytesPerSample = format.BitsPerSample / 8;
        var raw = new byte[blockSize * bytesPerSample];
        var remaining = format.DataLength;

        while (remaining > 0)
        {
            var wanted = (int)Math.Min(raw.Length, remaining);
            var read = stream.ReadAtLeast(raw.AsSpan(0, wanted), wanted, throwOnEndOfStream: false);
            if (read == 0) yield break;
            remaining -= read;

            var block = new float[blockSize];
            var samples = read / bytesPerSample;
            for (var i = 0; i < samples; i++)
            {
                block[i] = bytesPerSample == 2
                    ? BinaryPrimitives.ReadInt16LittleEndian(raw.AsSpan(i * 2)) / 32768f
                    : BinaryPrimitives.ReadSingleLittleEndian(raw.AsSpan(i * 4));
            }

            yield return block;
        }
    }
}
