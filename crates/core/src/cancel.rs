//! Works out what the speakers put into the microphone, from what they were given to play. A filter learns the way from
//! there to the microphone, the room included, and follows it when somebody moves the laptop or the two devices' clocks
//! drift apart: a partitioned Kalman filter in the frequency domain (Enzner and Vary 2006, Kuech and others 2014).

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::ops::Range;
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
/// How much of a block's echo may come a block earlier next time, when somebody moves closer: a block that heard nothing
/// so far would hardly learn otherwise.
const CLOSER: f32 = 0.1;

/// Echo that was gone for a while (muted, the sound turned off) may come back with this share of its former strength.
const AGAIN: f32 = 0.3;

pub struct Filter {
    forward: Arc<dyn RealToComplex<f32>>,
    back: Arc<dyn ComplexToReal<f32>>,
    /// The spectra of the last `PARTS` blocks played, a ring that begins at `newest`.
    played: Vec<[Complex<f32>; BINS]>,
    newest: usize,
    /// The way to the microphone, per block of delay, and how unsure each number still is.
    way: Vec<[Complex<f32>; BINS]>,
    doubt: Vec<[f32; BINS]>,
    /// How strong each of them was in the last half minute. An echo that is gone for a moment, because somebody turned
    /// the sound down, is learned again as fast.
    most: Vec<[f32; BINS]>,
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
            most: vec![[0.0; BINS]; PARTS],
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
        // Muted, the microphone hears nothing, and that says nothing about the way.
        if mic.iter().all(|s| *s == 0.0) {
            return [0.0; BLOCK];
        }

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
        for part in 0..PARTS {
            for bin in 0..BINS {
                self.most[part][bin] = (STEADY * STEADY * self.most[part][bin]).max(self.way[part][bin].norm_sqr());
                let later = self.most.get(part + 1).map_or(0.0, |most| most[bin]);
                let may_change = self.way[part][bin].norm_sqr().max(AGAIN * self.most[part][bin]).max(CLOSER * later);
                self.doubt[part][bin] = STEADY * STEADY * self.doubt[part][bin] + (1.0 - STEADY * STEADY) * may_change;
                self.way[part][bin] *= STEADY;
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

/// Where the speakers' echo comes in this part of the microphone's track: how many samples after `played`, at the part's
/// beginning, and how much later with every sample, because the clocks of the two devices differ (0.0001 is a tenth of a
/// second in a quarter of an hour). `at` is where the part begins in `played`. Looks for the echo every second and draws
/// the line through most of what it finds; `None` where that is no line. Hears it under my own voice too.
pub fn find(mic: &[f32], played: &[f32], at: usize, delays: Range<isize>) -> Option<(f64, f64)> {
    const LOOK: usize = 16_384;
    let reach = delays.len();
    let size = (2 * LOOK + reach).next_power_of_two();
    let mut planner = RealFftPlanner::<f32>::new();
    let (forward, back) = (planner.plan_fft_forward(size), planner.plan_fft_inverse(size));
    let spectrum = |mut part: Vec<f32>| {
        part.resize(size, 0.0);
        let mut out = forward.make_output_vec();
        forward.process(&mut part, &mut out).expect("the lengths fit");
        out
    };
    let mut places: Vec<(f64, f64)> = Vec::new();
    for (i, mic) in mic.chunks_exact(LOOK).enumerate() {
        // Begins as much earlier as the echo may come later: the first place in the result is the longest delay.
        let first = (at + i * LOOK) as isize - delays.end;
        let before = (first..first + (LOOK + reach) as isize).map(|i| usize::try_from(i).ok().and_then(|i| played.get(i)).copied().unwrap_or(0.0)).collect();
        // Every pitch from 100 Hz to 4 kHz counts the same, or the loudest vowel would blur the moment.
        let mut both: Vec<Complex<f32>> = spectrum(before).iter().zip(&spectrum(mic.to_vec())).map(|(p, m)| p * m.conj()).map(|c| c / (c.norm() + 1e-12)).collect();
        both[..size / 160].fill(Complex::default());
        both[size / 4..].fill(Complex::default());
        let mut time = back.make_output_vec();
        back.process(&mut both, &mut time).expect("the lengths fit");
        let near = &time[..reach];
        let (place, peak) = near.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
        if *peak > 6.0 * (near.iter().map(|s| s * s).sum::<f32>() / reach as f32).sqrt() {
            places.push(((i * LOOK) as f64, (delays.end - place as isize) as f64));
        }
    }
    let middle = |mut x: Vec<f64>| {
        x.sort_by(f64::total_cmp);
        x.get(x.len() / 2).copied()
    };
    // Five seconds apart at least, or a single sample more or less would tilt the line.
    let pairs = places.iter().flat_map(|a| places.iter().map(move |b| (a, b))).filter(|(a, b)| b.0 - a.0 > 80_000.0);
    let slope = middle(pairs.map(|(a, b)| (b.1 - a.1) / (b.0 - a.0)).collect()).unwrap_or(0.0);
    let start = middle(places.iter().map(|(t, at)| at - slope * t).collect())?;
    let fitting = places.iter().filter(|(t, at)| (at - slope * t - start).abs() < 3.0).count();
    (fitting >= 6 && 2 * fitting > places.len()).then_some((start, slope))
}

/// A track between two of its samples: a cubic through the four around. Silence outside.
pub fn between(track: &[f32], at: f64) -> f32 {
    let whole = at.floor();
    let x = (at - whole) as f32;
    let get = |i: isize| usize::try_from(whole as isize + i).ok().and_then(|i| track.get(i)).copied().unwrap_or(0.0);
    let (a, b, c, d) = (get(-1), get(0), get(1), get(2));
    b + 0.5 * x * (c - a + x * (2.0 * a - 5.0 * b + 4.0 * c - d + x * (3.0 * (b - c) + d - a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(samples: usize, mut x: u32) -> Vec<f32> {
        (0..samples).map(|_| { x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (x >> 16) as f32 / 327_680.0 - 0.1 }).collect()
    }

    /// The share of the echo left between two moments, in seconds.
    fn left(mic: &[f32], echo: &[f32], from: usize, to: usize) -> f32 {
        let part = from * 16_000..to * 16_000;
        part.clone().map(|i| (mic[i] - echo[i]).powi(2)).sum::<f32>() / part.map(|i| mic[i] * mic[i]).sum::<f32>()
    }

    #[test]
    fn follows_the_laptop_moving_closer() {
        // The echo first comes just after a block begins, then just before: in a block that was silent until now.
        let played = noise(6 * 16_000, 7);
        let mic: Vec<f32> = (0..played.len()).map(|i| i.checked_sub(if i < 3 * 16_000 { 516 } else { 508 }).map_or(0.0, |i| played[i] / 3.0)).collect();
        let echo = Filter::new().run(&mic, &played);
        assert!(left(&mic, &echo, 2, 3) < 0.001 && left(&mic, &echo, 5, 6) < 0.01, "{} {}", left(&mic, &echo, 2, 3), left(&mic, &echo, 5, 6));
    }

    #[test]
    fn knows_the_echo_again_after_it_was_gone() {
        // Muted in the call from 2 to 4 s, and the sound turned off from 5 to 7 s, in a room never quite silent.
        let (played, room) = (noise(9 * 16_000, 7), noise(9 * 16_000, 11));
        let mic: Vec<f32> = (0..played.len())
            .map(|i| match i / 16_000 {
                2 | 3 => 0.0,
                5 | 6 => room[i] / 300.0,
                _ => i.checked_sub(500).map_or(0.0, |i| played[i] / 3.0) + room[i] / 300.0,
            })
            .collect();
        let echo = Filter::new().run(&mic, &played);
        assert!(left(&mic, &echo, 4, 5) < 0.05 && left(&mic, &echo, 8, 9) < 0.01, "{} {}", left(&mic, &echo, 4, 5), left(&mic, &echo, 8, 9));
    }

    #[test]
    fn finds_the_echo_under_my_voice_and_how_far_the_clocks_are_apart() {
        let (played, mine) = (noise(20 * 16_000, 7), noise(20 * 16_000, 11));
        for apart in [0.0, 0.0003, -0.0001] {
            let mic: Vec<f32> = (0..played.len()).map(|i| between(&played, i as f64 * (1.0 - apart) - 900.0) / 3.0 + mine[i]).collect();
            // The part begins 3 s into the call.
            let (place, slope) = find(&mic[48_000..], &played, 48_000, -1_600..9_600).unwrap();
            assert!((place - 900.0 - 48_000.0 * apart).abs() < 5.0 && (slope - apart).abs() < 0.000_02, "{apart}: {place} {slope}");
        }
        // With a headset there is no echo to find.
        assert_eq!(find(&mine, &played, 0, -1_600..9_600), None);
    }
}
