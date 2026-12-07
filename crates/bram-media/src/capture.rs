use serde::{Deserialize, Serialize};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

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

    pub fn primary_display_resolution() -> (u32, u32) {
        // SAFETY: `GetSystemMetrics` is a standard Win32 query.
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1) as u32;
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1) as u32;
        (w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_display_resolution_is_positive() {
        let (w, h) = CaptureConfig::primary_display_resolution();
        assert!(w > 0 && h > 0);
    }
}
