//! Opening audio devices by name and keeping them open: when the headset is unplugged or the default
//! device changes in the middle of a call, the recording goes on on the new device.

use super::track::Source;
use super::{Side, system};
use anyhow::{Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Which device a slot wants. Names match by "contains", ignoring case, like the first version did.
#[derive(Clone, Debug)]
pub enum Want {
    /// A microphone; empty = the default (Windows: the communications default, as the first version took).
    Mic(String),
    /// A playback device, recorded as loopback; empty = the default.
    Output(String),
    /// Windows: the communications playback device, only if it is not the default one.
    CommsOutput,
}

pub struct Slot {
    pub side: Side,
    want: Want,
    source: Arc<Source>,
    open: Option<(cpal::Stream, String)>,
    errored: Arc<AtomicBool>,
    /// Discontinuities the device reported: logged once at the end instead of each time.
    glitches: Arc<AtomicU32>,
    ever_opened: bool,
    retry_at: f64,
}

/// What `refresh` found.
pub struct Switched {
    pub side: Side,
    pub name: String,
}

impl Slot {
    pub fn new(side: Side, want: Want, source: Arc<Source>) -> Self {
        Self { side, want, source, open: None, errored: Default::default(), glitches: Default::default(), ever_opened: false, retry_at: 0.0 }
    }

    pub fn glitches(&self) -> u32 {
        self.glitches.load(Ordering::Relaxed)
    }

    /// Seconds of silence the recording added for this device after it first delivered sound.
    pub fn filled_seconds(&self) -> f64 {
        self.source.filled_seconds()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Looks at the devices again (call about once a second, with wall-clock seconds): opens the wanted
    /// device, or moves to another one when the old is gone, broke, or is no longer the default.
    pub fn refresh(&mut self, host: &cpal::Host, now: f64) -> Option<Switched> {
        if self.errored.swap(false, Ordering::Relaxed) && self.open.take().is_some() {
            // Give the system a moment to promote the new default device.
            self.retry_at = now + 2.0;
        }
        if now < self.retry_at {
            return None;
        }
        let desired = resolve(host, &self.want);
        match (&self.open, desired) {
            (Some((_, current)), Some((_, name))) if *current == name => None,
            (_, Some((device, name))) => {
                self.open = None;
                match self.open_device(&device) {
                    Ok(stream) => {
                        log::info!("audio device opened ({:?})", self.side);
                        self.open = Some((stream, name.clone()));
                        let switched = self.ever_opened.then(|| Switched { side: self.side, name });
                        self.ever_opened = true;
                        switched
                    }
                    Err(e) => {
                        log::warn!("could not open audio device ({:?}): {e:#}", self.side);
                        self.retry_at = now + 2.0;
                        None
                    }
                }
            }
            // The optional communications device is the same as the default now: record it once only.
            (Some(_), None) if matches!(self.want, Want::CommsOutput) => {
                self.open = None;
                None
            }
            // Nothing wanted is there (no default device at all): keep what runs until it fails.
            _ => None,
        }
    }

    fn open_device(&self, device: &cpal::Device) -> Result<cpal::Stream> {
        let output = !matches!(self.want, Want::Mic(_));
        // An input stream on an output device is WASAPI loopback: everything the PC plays.
        let cfg = if output { device.default_output_config()? } else { device.default_input_config()? };
        self.source.set_rate(cfg.sample_rate());
        let channels = cfg.channels() as usize;
        let (source, errored, glitches) = (self.source.clone(), self.errored.clone(), self.glitches.clone());
        let on_error = move |e: cpal::Error| {
            if breaks_stream(e.kind()) {
                log::warn!("audio stream error: {e}");
                errored.store(true, Ordering::Relaxed);
            } else if e.kind() == cpal::ErrorKind::Xrun {
                glitches.fetch_add(1, Ordering::Relaxed);
            }
        };
        let mut mono = Vec::new();
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                cfg.into(),
                move |data: &[f32], _: &_| feed(&source, data, channels, &mut mono, |s| s),
                on_error,
                None,
            )?,
            cpal::SampleFormat::I16 => device.build_input_stream(
                cfg.into(),
                move |data: &[i16], _: &_| feed(&source, data, channels, &mut mono, |s| s as f32 / 32768.0),
                on_error,
                None,
            )?,
            cpal::SampleFormat::I32 => device.build_input_stream(
                cfg.into(),
                move |data: &[i32], _: &_| feed(&source, data, channels, &mut mono, |s| s as f32 / 2_147_483_648.0),
                on_error,
                None,
            )?,
            f => return Err(anyhow!("unsupported sample format {f:?}")),
        };
        stream.play()?;
        Ok(stream)
    }
}

/// Whether a stream error means the stream is gone and the device must be opened again. A rerouted stream,
/// a glitch (WASAPI flags a discontinuity on many headsets, during a Teams call several times a second) or
/// refused real-time priority all leave the stream running: reopening for those lost two of every three
/// seconds of a call (Dec 2026).
fn breaks_stream(kind: cpal::ErrorKind) -> bool {
    !matches!(kind, cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied)
}

fn feed<T: Copy>(source: &Source, data: &[T], channels: usize, mono: &mut Vec<f32>, f: impl Fn(T) -> f32) {
    downmix(data, channels, mono, f);
    source.push(mono);
}

pub fn downmix<T: Copy>(data: &[T], channels: usize, out: &mut Vec<f32>, f: impl Fn(T) -> f32) {
    out.clear();
    out.extend(data.chunks(channels.max(1)).map(|frame| frame.iter().map(|&s| f(s)).sum::<f32>() / channels.max(1) as f32));
}

fn name_of(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|d| d.name().to_owned())
}

fn find(devices: impl Iterator<Item = cpal::Device>, name: &str, exact: bool) -> Option<(cpal::Device, String)> {
    let lower = name.to_lowercase();
    devices.filter_map(|d| name_of(&d).map(|n| (d, n))).find(|(_, n)| if exact { n == name } else { n.to_lowercase().contains(&lower) })
}

fn resolve(host: &cpal::Host, want: &Want) -> Option<(cpal::Device, String)> {
    let by_default = |d: Option<cpal::Device>| d.and_then(|d| name_of(&d).map(|n| (d, n)));
    match want {
        Want::Mic(name) | Want::Output(name) => {
            let input = matches!(want, Want::Mic(_));
            let all = || -> Box<dyn Iterator<Item = cpal::Device>> {
                match if input { host.input_devices() } else { host.output_devices() } {
                    Ok(it) => Box::new(it),
                    Err(_) => Box::new(std::iter::empty()),
                }
            };
            if !name.trim().is_empty() {
                // An unplugged named device falls back to the default, as before: a call beats a preference.
                if let Some(found) = find(all(), name.trim(), false) {
                    return Some(found);
                }
            } else if input && let Some(comms) = system::default_name(true, true) {
                if let Some(found) = find(all(), &comms, true) {
                    return Some(found);
                }
            }
            by_default(if input { host.default_input_device() } else { host.default_output_device() })
        }
        Want::CommsOutput => {
            let comms = system::default_name(false, true)?;
            let default = host.default_output_device().and_then(|d| name_of(&d));
            if default.as_deref() == Some(comms.as_str()) {
                return None;
            }
            find(host.output_devices().ok()?, &comms, true)
        }
    }
}

/// The names of the devices to choose from in the settings.
pub fn list(side: Side) -> Vec<String> {
    let host = cpal::default_host();
    let devices = match side {
        Side::Mic => host.input_devices(),
        Side::System => host.output_devices(),
    };
    let mut names: Vec<String> = devices.into_iter().flatten().filter_map(|d| name_of(&d)).collect();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::ErrorKind::*;

    #[test]
    fn glitches_keep_the_stream_and_a_lost_device_reopens_it() {
        for kind in [Xrun, DeviceChanged, RealtimeDenied] {
            assert!(!breaks_stream(kind), "{kind:?}");
        }
        for kind in [DeviceNotAvailable, StreamInvalidated, BackendError, Other] {
            assert!(breaks_stream(kind), "{kind:?}");
        }
    }
}
