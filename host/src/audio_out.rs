//! Sends the sound chip's output to the default audio device (cpal).
//!
//! The chip renders 48 kHz stereo once per console frame. The device pulls at
//! its own rate and pace, so a queue sits between them. The device side
//! resamples with linear interpolation and nudges its playback rate by up to
//! 0.5% to keep the queue near a target fill. That absorbs clock drift without
//! audible pitch changes, and without dropping or repeating samples while the
//! console runs at full speed.

use crate::audio::RATE;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Queue fill the rate control aims for, in 48 kHz frames (~45 ms).
const TARGET: usize = RATE as usize * 45 / 1000;
/// Beyond this the oldest audio is dropped (e.g. after a stall).
const MAX: usize = RATE as usize * 150 / 1000;

struct Queue {
    /// Interleaved L/R at 48 kHz.
    buf: VecDeque<f32>,
    /// Fractional read position between the first two frames.
    frac: f64,
    /// Smoothed fill, for the rate control.
    fill: f64,
    /// Last output, faded out on underrun to avoid clicks.
    last: (f32, f32),
    started: bool,
}

pub struct AudioOut {
    queue: Arc<Mutex<Queue>>,
    _stream: cpal::Stream,
    pub device_rate: u32,
}

impl AudioOut {
    pub fn new() -> Result<AudioOut, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("no audio output device")?;
        let supported = device.default_output_config().map_err(|e| format!("audio: {e}"))?;
        let config = supported.config();
        let queue = Arc::new(Mutex::new(Queue {
            buf: VecDeque::with_capacity(MAX * 2 + 4096),
            frac: 0.0,
            fill: TARGET as f64,
            last: (0.0, 0.0),
            started: false,
        }));
        use cpal::SampleFormat as F;
        let stream = match supported.sample_format() {
            F::F32 => build::<f32>(&device, &config, queue.clone()),
            F::I16 => build::<i16>(&device, &config, queue.clone()),
            F::U16 => build::<u16>(&device, &config, queue.clone()),
            F::I32 => build::<i32>(&device, &config, queue.clone()),
            F::U8 => build::<u8>(&device, &config, queue.clone()),
            f => return Err(format!("audio: unsupported sample format {f:?}")),
        }?;
        stream.play().map_err(|e| format!("audio: {e}"))?;
        Ok(AudioOut { queue, _stream: stream, device_rate: config.sample_rate })
    }

    /// Queue interleaved stereo samples at 48 kHz.
    pub fn push(&self, samples: &[f32]) {
        let mut q = self.queue.lock().unwrap();
        q.buf.extend(samples);
        let frames = q.buf.len() / 2;
        if frames > MAX {
            let drop = (frames - TARGET) * 2;
            q.buf.drain(..drop);
        }
        if !q.started && q.buf.len() / 2 >= TARGET / 2 {
            q.started = true;
        }
    }

    /// Milliseconds of audio waiting to be played.
    pub fn queued_ms(&self) -> f32 {
        let q = self.queue.lock().unwrap();
        (q.buf.len() / 2) as f32 * 1000.0 / RATE as f32
    }

    /// Drop queued audio (e.g. after loading a state).
    pub fn clear(&self) {
        let mut q = self.queue.lock().unwrap();
        q.buf.clear();
        q.frac = 0.0;
        q.started = false;
    }
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, queue: Arc<Mutex<Queue>>) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let base_step = RATE as f64 / config.sample_rate as f64;
    let mut stereo = Vec::new();
    device
        .build_output_stream::<T, _, _>(
            *config,
            move |out: &mut [T], _| {
                let frames = out.len() / channels.max(1);
                stereo.resize(frames * 2, 0.0f32);
                {
                    let mut q = queue.lock().unwrap();
                    pull(&mut q, base_step, &mut stereo);
                }
                for (f, frame) in out.chunks_mut(channels.max(1)).enumerate() {
                    let (l, r) = (stereo[f * 2], stereo[f * 2 + 1]);
                    for (c, s) in frame.iter_mut().enumerate() {
                        let v = match (channels, c) {
                            (1, _) => (l + r) * 0.5,
                            (_, 0) => l,
                            (_, 1) => r,
                            _ => 0.0,
                        };
                        *s = T::from_sample(v);
                    }
                }
            },
            |e| eprintln!("lumen: audio stream error: {e}"),
            None,
        )
        .map_err(|e| format!("audio: {e}"))
}

/// Fill `out` (interleaved stereo at the device rate) from the queue.
fn pull(q: &mut Queue, base_step: f64, out: &mut [f32]) {
    let frames = q.buf.len() / 2;
    q.fill += (frames as f64 - q.fill) * 0.05;
    // Play slightly faster when the queue is fuller than the target, and
    // slower when it runs low.
    let err = ((q.fill - TARGET as f64) / TARGET as f64).clamp(-1.0, 1.0);
    let step = base_step * (1.0 + 0.005 * err);
    for o in out.chunks_mut(2) {
        if !q.started || q.buf.len() < 4 {
            // Underrun: fade the last value out and wait for the queue to refill.
            q.started = false;
            q.last.0 *= 0.995;
            q.last.1 *= 0.995;
            o[0] = q.last.0;
            o[1] = q.last.1;
            continue;
        }
        let t = q.frac as f32;
        let l = q.buf[0] + (q.buf[2] - q.buf[0]) * t;
        let r = q.buf[1] + (q.buf[3] - q.buf[1]) * t;
        o[0] = l;
        o[1] = r;
        q.last = (l, r);
        q.frac += step;
        while q.frac >= 1.0 && q.buf.len() >= 4 {
            q.frac -= 1.0;
            q.buf.pop_front();
            q.buf.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_tracks_the_queue() {
        let mut q = Queue { buf: VecDeque::new(), frac: 0.0, fill: TARGET as f64, last: (0.0, 0.0), started: true };
        // A 48 kHz ramp played at 44.1 kHz stays a ramp.
        for i in 0..TARGET * 2 {
            q.buf.extend([i as f32, -(i as f32)]);
        }
        let mut out = vec![0.0; 2 * 1000];
        pull(&mut q, RATE as f64 / 44100.0, &mut out);
        for w in out.chunks(2).collect::<Vec<_>>().windows(2) {
            let d = w[1][0] - w[0][0];
            assert!((1.0..1.2).contains(&d), "step {d}");
            assert_eq!(w[1][0], -w[1][1]);
        }
        // Running dry fades to silence rather than clicking.
        q.buf.clear();
        let mut tail = vec![0.0; 2 * 2000];
        pull(&mut q, 1.0, &mut tail);
        assert!(tail[tail.len() - 2].abs() < out[out.len() - 2].abs() * 1e-3);
    }
}
