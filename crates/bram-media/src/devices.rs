use cpal::traits::{DeviceTrait, HostTrait};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioDeviceList {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

/// Enumerates available audio input (microphone) and output (speaker/headset) devices
/// using the default platform CPAL host (WASAPI on Windows).
pub fn list_audio_devices() -> AudioDeviceList {
    let host = cpal::default_host();

    let mut inputs = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                let trimmed = name.trim();
                if !trimmed.is_empty() && !inputs.iter().any(|existing| existing == trimmed) {
                    inputs.push(trimmed.to_string());
                }
            }
        }
    }

    let mut outputs = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                let trimmed = name.trim();
                if !trimmed.is_empty() && !outputs.iter().any(|existing| existing == trimmed) {
                    outputs.push(trimmed.to_string());
                }
            }
        }
    }

    AudioDeviceList { inputs, outputs }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenQualityPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_bps: u32,
}

/// Screen-share quality presets matching Bram's desktop specification.
pub const SCREEN_PRESETS: &[ScreenQualityPreset] = &[
    ScreenQualityPreset {
        id: "720p",
        label: "720p · 30 FPS (для игр)",
        width: 1280,
        height: 720,
        fps: 30,
        bitrate_bps: 2_000_000,
    },
    ScreenQualityPreset {
        id: "1080p",
        label: "1080p · 15 FPS",
        width: 1920,
        height: 1080,
        fps: 15,
        bitrate_bps: 2_500_000,
    },
    ScreenQualityPreset {
        id: "1080p30",
        label: "1080p · 30 FPS",
        width: 1920,
        height: 1080,
        fps: 30,
        bitrate_bps: 5_000_000,
    },
    ScreenQualityPreset {
        id: "1080p60",
        label: "1080p · 60 FPS",
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_bps: 8_000_000,
    },
    ScreenQualityPreset {
        id: "1440p60",
        label: "1440p · 60 FPS",
        width: 2560,
        height: 1440,
        fps: 60,
        bitrate_bps: 12_000_000,
    },
];

/// Formats elapsed call duration in seconds as `MM:SS` or `H:MM:SS`.
pub fn format_call_timer(elapsed_secs: u64) -> String {
    let hours = elapsed_secs / 3600;
    let minutes = (elapsed_secs % 3600) / 60;
    let seconds = elapsed_secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Enumerates visible top-level window titles, excluding Bram's own window (`"Bram"`).
#[cfg(windows)]
pub fn list_open_windows() -> Vec<String> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return 1;
            }
            let mut buf = vec![0u16; (len as usize) + 1];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if copied <= 0 {
                return 1;
            }
            let title = String::from_utf16_lossy(&buf[..copied as usize]);
            let trimmed = title.trim();
            if trimmed.is_empty() || trimmed == "Bram" {
                return 1;
            }
            let list = &mut *(lparam as *mut Vec<String>);
            if !list.iter().any(|existing| existing == trimmed) {
                list.push(trimmed.to_string());
            }
        }
        1
    }

    let mut windows: Vec<String> = Vec::new();
    let ptr = (&mut windows as *mut Vec<String>) as LPARAM;
    unsafe {
        EnumWindows(Some(enum_cb), ptr);
    }
    windows
}

#[cfg(not(windows))]
pub fn list_open_windows() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_presets_match_spec() {
        assert_eq!(SCREEN_PRESETS.len(), 5);
        assert_eq!(SCREEN_PRESETS[0].id, "720p");
        assert_eq!(SCREEN_PRESETS[0].width, 1280);
        assert_eq!(SCREEN_PRESETS[0].height, 720);
        assert_eq!(SCREEN_PRESETS[0].fps, 30);
        assert_eq!(SCREEN_PRESETS[0].bitrate_bps, 2_000_000);

        assert_eq!(SCREEN_PRESETS[1].id, "1080p");
        assert_eq!(SCREEN_PRESETS[1].fps, 15);
        assert_eq!(SCREEN_PRESETS[2].id, "1080p30");
        assert_eq!(SCREEN_PRESETS[3].id, "1080p60");
        assert_eq!(SCREEN_PRESETS[4].id, "1440p60");
        assert_eq!(SCREEN_PRESETS[4].bitrate_bps, 12_000_000);
    }

    #[test]
    fn call_timer_formatting() {
        assert_eq!(format_call_timer(0), "00:00");
        assert_eq!(format_call_timer(65), "01:05");
        assert_eq!(format_call_timer(3661), "1:01:01");
    }

    #[test]
    fn device_and_window_enumeration_do_not_panic() {
        let _devices = list_audio_devices();
        let windows = list_open_windows();
        assert!(!windows.iter().any(|w| w == "Bram"));
    }
}
