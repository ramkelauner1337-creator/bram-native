use serde::{Deserialize, Serialize};

use crate::probe_nvenc_available;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncoderBackend {
    NvencHardware,
    SoftwareFallback,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureConfig {
    pub width: u32,
    pub height: u32,
    pub target_fps: u32,
    pub backend: EncoderBackend,
}

impl CaptureConfig {
    pub fn default_1080p60() -> Self {
        let backend = if probe_nvenc_available() {
            EncoderBackend::NvencHardware
        } else {
            EncoderBackend::SoftwareFallback
        };
        Self {
            width: 1920,
            height: 1080,
            target_fps: 60,
            backend,
        }
    }
}
