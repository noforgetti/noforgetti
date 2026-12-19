//! Streaming resampler to the 16 kHz the speech models read, for files of any rate (8 kHz phone audio up to 192 kHz).

use crate::recorder::RATE;
use anyhow::Result;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler as _};

/// Input frames per FFT step: small enough to stream, big enough to be fast.
const CHUNK: usize = 1024;

/// Takes mono audio of one rate in pieces of any size and gives 16 kHz.
///
/// After [`finish`](Self::finish) the output holds exactly `input * 16000 / rate` samples (rounded): the filter's
/// start-up delay is cut off the front and its tail flushed, but nothing is ever made up past the end of the input.
/// (The first version's resampler once read one sample past the end of its input; this one cannot by construction.)
pub struct Resampler {
    /// None when the input is 16 kHz already: then it is passed through untouched.
    fft: Option<Fft<f32>>,
    in_rate: u64,
    /// Input that does not fill a whole chunk yet.
    pending: Vec<f32>,
    scratch: Vec<f32>,
    /// Output samples still to drop: the filter's delay.
    delay: usize,
    fed: u64,
    emitted: u64,
}

impl Resampler {
    pub fn new(in_rate: u32) -> Result<Self> {
        let fft = match in_rate {
            RATE => None,
            rate => Some(Fft::new(rate as usize, RATE as usize, CHUNK, 1, FixedSync::Input)?),
        };
        Ok(Self {
            delay: fft.as_ref().map_or(0, |f| f.output_delay()),
            scratch: vec![0.0; fft.as_ref().map_or(0, |f| f.output_frames_max())],
            fft,
            in_rate: in_rate as u64,
            pending: Vec::new(),
            fed: 0,
            emitted: 0,
        })
    }

    /// Resamples `input` and appends what is ready to `out`.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.fed += input.len() as u64;
        if self.fft.is_none() {
            out.extend_from_slice(input);
            self.emitted += input.len() as u64;
            return;
        }
        self.pending.extend_from_slice(input);
        let mut used = 0;
        while self.pending.len() - used >= CHUNK {
            self.step(used, None, out);
            used += CHUNK;
        }
        self.pending.drain(..used);
    }

    /// Flushes the rest; call once after the last [`push`](Self::push).
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        if self.fft.is_none() {
            return;
        }
        let target = (self.fed * RATE as u64 + self.in_rate / 2) / self.in_rate;
        // The last partial chunk, then silence until the delayed end of the input has come out.
        self.step(0, Some(self.pending.len()), out);
        self.pending.clear();
        while self.emitted < target {
            self.step(0, Some(0), out);
        }
        // The silence pumped in last must not lengthen the audio.
        let over = (self.emitted - target) as usize;
        out.truncate(out.len().saturating_sub(over));
        self.emitted = target;
    }

    fn step(&mut self, from: usize, partial: Option<usize>, out: &mut Vec<f32>) {
        let fft = self.fft.as_mut().expect("only called when resampling");
        let len = partial.unwrap_or(CHUNK);
        let input = InterleavedSlice::new(&self.pending[from..from + len], 1, len).expect("mono slice");
        let frames = self.scratch.len();
        let mut output = InterleavedSlice::new_mut(&mut self.scratch, 1, frames).expect("mono slice");
        let indexing = Indexing { partial_len: partial, ..Default::default() };
        // Sizes are checked above and the buffers are mono, so rubato has no reason to fail here.
        let (_, produced) = fft.process_into_buffer(&input, &mut output, Some(&indexing)).expect("resample");
        let skip = self.delay.min(produced);
        self.delay -= skip;
        out.extend_from_slice(&self.scratch[skip..produced]);
        self.emitted += (produced - skip) as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rate: u32, input: &[f32], chunk: usize) -> Vec<f32> {
        let mut r = Resampler::new(rate).unwrap();
        let mut out = Vec::new();
        for piece in input.chunks(chunk) {
            r.push(piece, &mut out);
        }
        r.finish(&mut out);
        out
    }

    fn sine(rate: u32, hz: f32, seconds: f32) -> Vec<f32> {
        (0..(rate as f32 * seconds) as usize).map(|i| (i as f32 * hz * std::f32::consts::TAU / rate as f32).sin() * 0.5).collect()
    }

    #[test]
    fn output_length_is_exact_for_every_rate_and_piece_size() {
        for rate in [8_000u32, 11_025, 16_000, 22_050, 44_100, 48_000, 96_000] {
            for chunk in [1usize, 3, 160, 1000, 1024, 4801] {
                for len in [0usize, 1, 7, rate as usize / 3, rate as usize + 13] {
                    let out = run(rate, &vec![0.25; len], chunk);
                    let expected = (len as u64 * 16_000 + rate as u64 / 2) / rate as u64;
                    assert_eq!(out.len() as u64, expected, "rate {rate} chunk {chunk} len {len}");
                }
            }
        }
    }

    #[test]
    fn sixteen_khz_passes_through_untouched() {
        let input = sine(16_000, 440.0, 0.5);
        assert_eq!(run(16_000, &input, 333), input);
    }

    #[test]
    fn keeps_pitch_level_and_timing() {
        for rate in [8_000u32, 44_100, 48_000] {
            let out = run(rate, &sine(rate, 440.0, 2.0), 517);
            // Look away from the edges, where the filter rings.
            let middle = &out[1_600..out.len() - 1_600];
            let crossings = middle.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32;
            let hz = crossings * 16_000.0 / middle.len() as f32;
            assert!((hz - 440.0).abs() < 3.0, "rate {rate}: {hz} Hz");
            let peak = middle.iter().fold(0f32, |m, s| m.max(s.abs()));
            assert!((peak - 0.5).abs() < 0.02, "rate {rate}: peak {peak}");
            // No delay left in front: the first upward zero crossing of the sine is still at the start.
            let first = out.iter().position(|&s| s > 0.1).unwrap();
            assert!(first < 16, "rate {rate}: starts late by {first} samples");
        }
    }

    #[test]
    fn removes_what_sixteen_khz_cannot_hold() {
        // 7 kHz fits under the 8 kHz limit, 11 kHz would fold back to 5 kHz as noise.
        let out = run(48_000, &sine(48_000, 11_000.0, 1.0), 1024);
        let middle = &out[1_600..out.len() - 1_600];
        let rms = (middle.iter().map(|s| s * s).sum::<f32>() / middle.len() as f32).sqrt();
        assert!(rms < 0.01, "aliasing: rms {rms}");
    }
}
