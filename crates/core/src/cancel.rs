//! Works out what the speakers put into the microphone, from what they were given to play. A filter learns the way from
//! there to the microphone, the room included, and follows it when somebody moves the laptop or the two devices' clocks
//! drift apart: a partitioned Kalman filter in the frequency domain (Enzner and Vary 2006, Kuech and others 2014).

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// Samples it takes at a time: 16 ms at 16 kHz.
const BLOCK: usize = 256;
/// Blocks of played sound it looks back on, a quarter of a second: the delay that is left and the room's reverberation.
const PARTS: usize = 16;
const BINS: usize = BLOCK + 1;
/// Times it corrects itself with the same block.
const ROUNDS: usize = 2;
/// How much of what it knows still holds a block later. Lower follows faster and forgets more.
const STEADY: f32 = 0.9995;

pub struct Filter {
    forward: Arc<dyn RealToComplex<f32>>,
    back: Arc<dyn ComplexToReal<f32>>,
    /// The spectra of the last `PARTS` blocks played, a ring that begins at `newest`.
    played: Vec<[Complex<f32>; BINS]>,
    newest: usize,
    /// The way to the microphone, per block of delay, and how unsure each number still is.
    way: Vec<[Complex<f32>; BINS]>,
    doubt: Vec<[f32; BINS]>,
    /// Everything in the microphone that the speakers do not explain: my voice and the room.
    rest: [f32; BINS],
    before: [f32; BLOCK],
}

impl Filter {
    pub fn new() -> Self {
        let mut planner = RealFftPlanner::new();
        let none = [Complex::default(); BINS];
        Self {
            forward: planner.plan_fft_forward(2 * BLOCK),
            back: planner.plan_fft_inverse(2 * BLOCK),
            played: vec![none; PARTS],
            newest: 0,
            way: vec![none; PARTS],
            doubt: vec![[1.0; BINS]; PARTS],
            rest: [0.0; BINS],
            before: [0.0; BLOCK],
        }
    }

    /// What of `mic` came from the speakers while they were given `played`, both of the same length. The next call goes
    /// on where this one ends.
    pub fn run(&mut self, mic: &[f32], played: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(mic.len() + BLOCK);
        for (mic, played) in mic.chunks(BLOCK).zip(played.chunks(BLOCK)) {
            let whole = |part: &[f32]| std::array::from_fn(|i| part.get(i).copied().unwrap_or(0.0));
            out.extend(self.block(&whole(mic), &whole(played)));
        }
        out.truncate(mic.len());
        out
    }

    fn block(&mut self, mic: &[f32; BLOCK], played: &[f32; BLOCK]) -> [f32; BLOCK] {
        self.newest = (self.newest + PARTS - 1) % PARTS;
        let mut time = [0.0; 2 * BLOCK];
        time[..BLOCK].copy_from_slice(&self.before);
        time[BLOCK..].copy_from_slice(played);
        self.before = *played;
        self.played[self.newest] = self.spectrum(&mut time);

        for round in 0..ROUNDS {
            let echo = self.echo();
            let mut time = [0.0; 2 * BLOCK];
            for i in 0..BLOCK {
                time[BLOCK + i] = mic[i] - echo[i];
            }
            let wrong = self.spectrum(&mut time);
            if round == 0 {
                for (rest, wrong) in self.rest.iter_mut().zip(&wrong) {
                    *rest = 0.8 * *rest + 0.2 * wrong.norm_sqr();
                }
            }
            let mut expected = self.rest;
            for part in 0..PARTS {
                let played = &self.played[(self.newest + part) % PARTS];
                for bin in 0..BINS {
                    expected[bin] += 0.5 * played[bin].norm_sqr() * self.doubt[part][bin];
                }
            }
            for part in 0..PARTS {
                let played = &self.played[(self.newest + part) % PARTS];
                let mut better = [Complex::default(); BINS];
                for bin in 0..BINS {
                    let step = self.doubt[part][bin] / (expected[bin] + 1e-8);
                    better[bin] = played[bin].conj() * wrong[bin] * step;
                    let left = 1.0 - 0.5 * step * played[bin].norm_sqr();
                    self.doubt[part][bin] = (left * self.doubt[part][bin]).max(1e-9);
                }
                // A part answers for its own block of delay only.
                let mut time = self.sound(&mut better);
                time[BLOCK..].fill(0.0);
                let better = self.spectrum(&mut time);
                self.way[part].iter_mut().zip(&better).for_each(|(way, better)| *way += better);
            }
        }
        let echo = self.echo();
        for (way, doubt) in self.way.iter_mut().zip(&mut self.doubt) {
            for (way, doubt) in way.iter_mut().zip(doubt) {
                *doubt = STEADY * STEADY * *doubt + (1.0 - STEADY * STEADY) * way.norm_sqr();
                *way *= STEADY;
            }
        }
        echo
    }

    /// The last block as the filter expects it in the microphone.
    fn echo(&self) -> [f32; BLOCK] {
        let mut sum = [Complex::default(); BINS];
        for part in 0..PARTS {
            let played = &self.played[(self.newest + part) % PARTS];
            for bin in 0..BINS {
                sum[bin] += self.way[part][bin] * played[bin];
            }
        }
        let time = self.sound(&mut sum);
        std::array::from_fn(|i| time[BLOCK + i])
    }

    fn spectrum(&self, time: &mut [f32; 2 * BLOCK]) -> [Complex<f32>; BINS] {
        let mut out = [Complex::default(); BINS];
        self.forward.process_with_scratch(time, &mut out, &mut [Complex::default(); 2 * BLOCK]).expect("the lengths fit");
        out
    }

    fn sound(&self, spectrum: &mut [Complex<f32>; BINS]) -> [f32; 2 * BLOCK] {
        (spectrum[0].im, spectrum[BLOCK].im) = (0.0, 0.0);
        let mut out = [0.0; 2 * BLOCK];
        self.back.process_with_scratch(spectrum, &mut out, &mut [Complex::default(); 2 * BLOCK]).expect("the lengths fit");
        out.map(|s| s / (2 * BLOCK) as f32)
    }
}
