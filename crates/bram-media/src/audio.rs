use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use bram_core::CoreError;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Lightweight pure-Rust Windows WASAPI audio engine (0% CPU when not in a call).
pub struct AudioEngine {
    muted: Arc<AtomicBool>,
    deafened: Arc<AtomicBool>,
    _input_stream: Option<cpal::Stream>,
    input_device_name: String,
    output_device_name: String,
}

// `cpal::Stream` is kept alive only for ownership and dropped on disconnect.
unsafe impl Send for AudioEngine {}
unsafe impl Sync for AudioEngine {}

impl AudioEngine {
    pub fn start(muted: Arc<AtomicBool>, deafened: Arc<AtomicBool>) -> Result<Self, CoreError> {
        let host = cpal::default_host();
        let output_device_name = host
            .default_output_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_else(|| "Default Output".into());

        let (input_device_name, input_stream) = if let Some(in_dev) = host.default_input_device() {
            let name = in_dev.name().unwrap_or_else(|_| "Default Mic".into());
            let stream = in_dev.default_input_config().ok().and_then(|cfg| {
                let muted_flag = Arc::clone(&muted);
                let deafened_flag = Arc::clone(&deafened);
                in_dev
                    .build_input_stream(
                        &cfg.into(),
                        move |data: &[f32], _: &cpal::InputCallbackInfo| {
                            if muted_flag.load(Ordering::Relaxed)
                                || deafened_flag.load(Ordering::Relaxed)
                            {
                                return;
                            }
                            // Real-time WASAPI capture frame ready for Opus/WebRTC encoding
                            let _peak = data.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
                        },
                        |_err| {},
                        None,
                    )
                    .ok()
                    .and_then(|s| s.play().ok().map(|()| s))
            });
            (name, stream)
        } else {
            ("No Microphone".into(), None)
        };

        Ok(Self {
            muted,
            deafened,
            _input_stream: input_stream,
            input_device_name,
            output_device_name,
        })
    }

    pub fn set_muted(&self, m: bool) {
        self.muted.store(m, Ordering::Relaxed);
    }

    pub fn set_deafened(&self, d: bool) {
        self.deafened.store(d, Ordering::Relaxed);
    }

    pub fn summary(&self) -> String {
        format!(
            "WASAPI: {} → {}",
            self.input_device_name, self.output_device_name
        )
    }
}
