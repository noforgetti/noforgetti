using Noforgetti.Recording;
using Noforgetti.Transcription;
using NAudio.Wave;

namespace Noforgetti.Tests;

public class PcmWavTests
{
    [Fact]
    public void Reads_length_and_samples_of_a_16_bit_mono_file_like_NAudio_writes_it()
    {
        var path = Path.Combine(Path.GetTempPath(), $"noforgetti-wav-{Guid.NewGuid():N}.wav");
        try
        {
            using (var writer = new WaveFileWriter(path, new WaveFormat(16000, 16, 1)))
            {
                var samples = Enumerable.Range(0, 16000 + 100).Select(i => (short)(i % 2 == 0 ? 16384 : -16384)).ToArray();
                var bytes = new byte[samples.Length * 2];
                Buffer.BlockCopy(samples, 0, bytes, 0, bytes.Length);
                writer.Write(bytes, 0, bytes.Length);
            }

            Assert.Equal(16100 / 16000.0, PcmWav.ReadDuration(path).TotalSeconds, 3);

            var blocks = PcmWav.ReadMonoBlocks(path, 512).ToList();
            Assert.Equal((int)Math.Ceiling(16100 / 512.0), blocks.Count);
            Assert.Equal(0.5f, blocks[0][0], 3);
            Assert.Equal(-0.5f, blocks[0][1], 3);
            Assert.All(blocks, block => Assert.Equal(512, block.Length));
            Assert.Equal(0f, blocks[^1][^1]); // the last block is padded with silence
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Fact]
    public void Reads_the_length_of_a_float_recording_track()
    {
        var path = Path.Combine(Path.GetTempPath(), $"noforgetti-wav-{Guid.NewGuid():N}.wav");
        try
        {
            using (var writer = new WaveFileWriter(path, WaveFormat.CreateIeeeFloatWaveFormat(48000, 2)))
            {
                writer.Write(new byte[48000 * 2 * 4 * 2], 0, 48000 * 2 * 4 * 2);
            }

            Assert.Equal(2.0, PcmWav.ReadDuration(path).TotalSeconds, 3);
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Fact]
    public void Rejects_files_that_are_not_WAV()
    {
        var path = Path.Combine(Path.GetTempPath(), $"noforgetti-wav-{Guid.NewGuid():N}.wav");
        try
        {
            File.WriteAllText(path, "not audio at all");
            Assert.Throws<InvalidDataException>(() => PcmWav.ReadDuration(path));
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Fact]
    public void File_name_suffixes_are_shared_by_core_and_recorder()
    {
        Assert.Equal(RecordingFiles.SystemSuffix, MeetingRecorder.SystemSuffix);
        Assert.Equal(RecordingFiles.MicrophoneSuffix, MeetingRecorder.MicrophoneSuffix);
    }
}
