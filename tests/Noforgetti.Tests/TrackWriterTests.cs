using System.Runtime.InteropServices;
using Noforgetti.Recording;
using NAudio.Wave;

namespace Noforgetti.Tests;

public class TrackWriterTests
{
    [Fact]
    public void Float_stereo_becomes_16_bit_mono_averaged_and_clamped()
    {
        float[] stereo = [0.5f, 0.5f, 1f, -1f, 2f, 2f, -0.25f, -0.75f];
        var output = new byte[stereo.Length];

        var bytes = TrackWriter.DownmixFloat(MemoryMarshal.AsBytes(stereo.AsSpan()), 2, output);
        var mono = MemoryMarshal.Cast<byte, short>(output.AsSpan(0, bytes)).ToArray();

        Assert.Equal(8, bytes);
        Assert.Equal([16384, 0, short.MaxValue, -16384], mono);
    }

    [Fact]
    public void Pcm16_with_more_channels_is_averaged()
    {
        short[] surround = [600, 0, 0, 0, 0, 0, -300, -300, 0, 0, 0, 0];
        var output = new byte[surround.Length * 2];

        var bytes = TrackWriter.DownmixPcm16(MemoryMarshal.AsBytes(surround.AsSpan()), 6, output);

        Assert.Equal([100, -100], MemoryMarshal.Cast<byte, short>(output.AsSpan(0, bytes)).ToArray());
    }

    [Fact]
    public void Wasapi_float_is_written_as_16_bit_mono_and_lasts_far_longer()
    {
        var path = Path.Combine(Path.GetTempPath(), $"noforgetti-track-{Guid.NewGuid():N}.wav");
        try
        {
            using (var writer = new TrackWriter(path, WaveFormat.CreateIeeeFloatWaveFormat(48000, 2)))
            {
                Assert.Equal(16, writer.Format.BitsPerSample);
                Assert.Equal(1, writer.Format.Channels);
                Assert.True(writer.SafeLength > TimeSpan.FromHours(10));

                var second = new float[48000 * 2];
                writer.Write(MemoryMarshal.AsBytes(second.AsSpan()).ToArray(), second.Length * 4);
            }

            using var reader = new WaveFileReader(path);
            Assert.Equal(TimeSpan.FromSeconds(1), reader.TotalTime);
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Fact]
    public void Unknown_formats_are_kept_and_report_a_shorter_safe_length()
    {
        var path = Path.Combine(Path.GetTempPath(), $"noforgetti-track-{Guid.NewGuid():N}.wav");
        try
        {
            using var writer = new TrackWriter(path, new WaveFormat(96000, 24, 2));
            Assert.Equal(24, writer.Format.BitsPerSample);
            Assert.True(writer.SafeLength < TimeSpan.FromHours(4));
        }
        finally
        {
            File.Delete(path);
        }
    }
}
