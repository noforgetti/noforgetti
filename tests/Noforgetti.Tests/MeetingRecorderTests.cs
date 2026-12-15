using System.Runtime.InteropServices;
using Noforgetti.Recording;

namespace Noforgetti.Tests;

public class MeetingRecorderTests
{
    [Fact]
    public void Peak_of_32_bit_float_samples_is_the_largest_absolute_value()
    {
        var bytes = MemoryMarshal.AsBytes<float>([0.1f, -0.75f, 0.5f]).ToArray();

        Assert.Equal(0.75f, MeetingRecorder.Peak(bytes, bytes.Length, 32));
    }

    [Fact]
    public void Peak_of_16_bit_samples_is_normalised_to_0_to_1()
    {
        var bytes = MemoryMarshal.AsBytes<short>([1000, -16384, 200]).ToArray();

        Assert.Equal(0.5f, MeetingRecorder.Peak(bytes, bytes.Length, 16));
    }

    [Fact]
    public void Peak_only_reads_the_recorded_bytes_not_the_whole_buffer()
    {
        // WASAPI reuses its buffer, so stale samples beyond BytesRecorded must be ignored.
        var bytes = MemoryMarshal.AsBytes<float>([0.01f, 0.9f]).ToArray();

        Assert.Equal(0.01f, MeetingRecorder.Peak(bytes, sizeof(float), 32));
    }

    [Fact]
    public void Peak_of_silence_is_zero()
    {
        Assert.Equal(0f, MeetingRecorder.Peak(new byte[64], 64, 32));
        Assert.Equal(0f, MeetingRecorder.Peak(new byte[64], 64, 16));
    }

    [Theory]
    [InlineData(8)]
    [InlineData(24)]
    public void Peak_of_an_unknown_bit_depth_assumes_signal(int bits)
    {
        Assert.Equal(1f, MeetingRecorder.Peak(new byte[64], 64, bits));
    }
}
