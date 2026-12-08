use std::collections::VecDeque;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use bram_core::CoreError;
use cpal::SampleFormat;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Cap queued remote PCM samples (~1 second at 48 kHz stereo) so memory stays bounded.
const MAX_PLAYBACK_SAMPLES: usize = 96_000;

/// Lightweight pure-Rust Windows WASAPI bidirectional audio engine (0% CPU when dropped).
pub struct AudioEngine {
    muted: Arc<AtomicBool>,
    deafened: Arc<AtomicBool>,
    mic_level: Arc<AtomicU32>,
    playback_buffer: Arc<Mutex<VecDeque<f32>>>,
    _input_stream: Option<cpal::Stream>,
    _output_stream: Option<cpal::Stream>,
    input_device_name: String,
    output_device_name: String,
}

// `cpal::Stream` is kept alive only for ownership and dropped on disconnect.
unsafe impl Send for AudioEngine {}
unsafe impl Sync for AudioEngine {}

impl AudioEngine {
    pub fn start(muted: Arc<AtomicBool>, deafened: Arc<AtomicBool>) -> Result<Self, CoreError> {
        let host = cpal::default_host();
        let mic_level = Arc::new(AtomicU32::new(0.0_f32.to_bits()));
        let playback_buffer = Arc::new(Mutex::new(VecDeque::<f32>::with_capacity(4_096)));

        let (input_device_name, input_stream) = if let Some(in_dev) = host.default_input_device() {
            let name = in_dev.name().unwrap_or_else(|_| "Default Mic".into());
            let stream = build_input_stream(
                &in_dev,
                Arc::clone(&muted),
                Arc::clone(&deafened),
                Arc::clone(&mic_level),
            );
            (name, stream)
        } else {
            ("No Microphone".into(), None)
        };

        let (output_device_name, output_stream) =
            if let Some(out_dev) = host.default_output_device() {
                let name = out_dev.name().unwrap_or_else(|_| "Default Output".into());
                let stream = build_output_stream(
                    &out_dev,
                    Arc::clone(&deafened),
                    Arc::clone(&playback_buffer),
                );
                (name, stream)
            } else {
                ("No Output".into(), None)
            };

        Ok(Self {
            muted,
            deafened,
            mic_level,
            playback_buffer,
            _input_stream: input_stream,
            _output_stream: output_stream,
            input_device_name,
            output_device_name,
        })
    }

    /// Enqueues decoded remote PCM samples (`f32` in `[-1.0, 1.0]`) for WASAPI speaker playback.
    pub fn push_remote_pcm(&self, samples: &[f32]) {
        if samples.is_empty() || self.deafened.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(mut buf) = self.playback_buffer.lock() {
            let overflow = buf
                .len()
                .saturating_add(samples.len())
                .saturating_sub(MAX_PLAYBACK_SAMPLES);
            if overflow > 0 {
                let drain_count = overflow.min(buf.len());
                buf.drain(..drain_count);
            }
            buf.extend(samples.iter().copied());
        }
    }

    /// Returns the latest normalized microphone peak level (`0.0..=1.0`).
    pub fn mic_level(&self) -> f32 {
        f32::from_bits(self.mic_level.load(Ordering::Relaxed))
    }

    pub fn set_muted(&self, m: bool) {
        self.muted.store(m, Ordering::Relaxed);
        if m {
            self.mic_level.store(0.0_f32.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn set_deafened(&self, d: bool) {
        self.deafened.store(d, Ordering::Relaxed);
        if d {
            self.mic_level.store(0.0_f32.to_bits(), Ordering::Relaxed);
            if let Ok(mut buf) = self.playback_buffer.lock() {
                buf.clear();
            }
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "WASAPI: {} → {}",
            self.input_device_name, self.output_device_name
        )
    }
}

fn build_input_stream(
    device: &cpal::Device,
    muted: Arc<AtomicBool>,
    deafened: Arc<AtomicBool>,
    mic_level: Arc<AtomicU32>,
) -> Option<cpal::Stream> {
    let supported = device.default_input_config().ok()?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();

    let stream = match sample_format {
        SampleFormat::F32 => device
            .build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    if muted.load(Ordering::Relaxed) || deafened.load(Ordering::Relaxed) {
                        mic_level.store(0.0_f32.to_bits(), Ordering::Relaxed);
                        return;
                    }
                    let peak = data
                        .iter()
                        .fold(0.0_f32, |acc, &s| acc.max(s.abs()))
                        .clamp(0.0, 1.0);
                    mic_level.store(peak.to_bits(), Ordering::Relaxed);
                },
                |_err| {},
                None,
            )
            .ok()?,
        SampleFormat::I16 => device
            .build_input_stream(
                &config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    if muted.load(Ordering::Relaxed) || deafened.load(Ordering::Relaxed) {
                        mic_level.store(0.0_f32.to_bits(), Ordering::Relaxed);
                        return;
                    }
                    let peak = data
                        .iter()
                        .fold(0.0_f32, |acc, &s| {
                            acc.max((s as f32 / i16::MAX as f32).abs())
                        })
                        .clamp(0.0, 1.0);
                    mic_level.store(peak.to_bits(), Ordering::Relaxed);
                },
                |_err| {},
                None,
            )
            .ok()?,
        SampleFormat::U16 => device
            .build_input_stream(
                &config,
                move |data: &[u16], _: &cpal::InputCallbackInfo| {
                    if muted.load(Ordering::Relaxed) || deafened.load(Ordering::Relaxed) {
                        mic_level.store(0.0_f32.to_bits(), Ordering::Relaxed);
                        return;
                    }
                    let peak = data
                        .iter()
                        .fold(0.0_f32, |acc, &s| {
                            let norm = (s as f32 / u16::MAX as f32) * 2.0 - 1.0;
                            acc.max(norm.abs())
                        })
                        .clamp(0.0, 1.0);
                    mic_level.store(peak.to_bits(), Ordering::Relaxed);
                },
                |_err| {},
                None,
            )
            .ok()?,
        _ => return None,
    };

    stream.play().ok()?;
    Some(stream)
}

fn build_output_stream(
    device: &cpal::Device,
    deafened: Arc<AtomicBool>,
    playback_buffer: Arc<Mutex<VecDeque<f32>>>,
) -> Option<cpal::Stream> {
    let supported = device.default_output_config().ok()?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();

    let stream = match sample_format {
        SampleFormat::F32 => device
            .build_output_stream(
                &config,
                move |output: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    if deafened.load(Ordering::Relaxed) {
                        output.fill(0.0);
                        if let Ok(mut buf) = playback_buffer.try_lock() {
                            buf.clear();
                        }
                        return;
                    }
                    if let Ok(mut buf) = playback_buffer.try_lock() {
                        for slot in output.iter_mut() {
                            *slot = buf.pop_front().unwrap_or(0.0);
                        }
                    } else {
                        output.fill(0.0);
                    }
                },
                |_err| {},
                None,
            )
            .ok()?,
        SampleFormat::I16 => device
            .build_output_stream(
                &config,
                move |output: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    if deafened.load(Ordering::Relaxed) {
                        output.fill(0);
                        if let Ok(mut buf) = playback_buffer.try_lock() {
                            buf.clear();
                        }
                        return;
                    }
                    if let Ok(mut buf) = playback_buffer.try_lock() {
                        for slot in output.iter_mut() {
                            let s = buf.pop_front().unwrap_or(0.0).clamp(-1.0, 1.0);
                            *slot = (s * i16::MAX as f32) as i16;
                        }
                    } else {
                        output.fill(0);
                    }
                },
                |_err| {},
                None,
            )
            .ok()?,
        SampleFormat::U16 => device
            .build_output_stream(
                &config,
                move |output: &mut [u16], _: &cpal::OutputCallbackInfo| {
                    if deafened.load(Ordering::Relaxed) {
                        output.fill(u16::MAX / 2);
                        if let Ok(mut buf) = playback_buffer.try_lock() {
                            buf.clear();
                        }
                        return;
                    }
                    if let Ok(mut buf) = playback_buffer.try_lock() {
                        for slot in output.iter_mut() {
                            let s = buf.pop_front().unwrap_or(0.0).clamp(-1.0, 1.0);
                            *slot = (((s + 1.0) * 0.5) * u16::MAX as f32) as u16;
                        }
                    } else {
                        output.fill(u16::MAX / 2);
                    }
                },
                |_err| {},
                None,
            )
            .ok()?,
        _ => return None,
    };

    stream.play().ok()?;
    Some(stream)
}
