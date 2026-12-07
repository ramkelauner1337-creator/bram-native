use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

#[derive(Debug, Clone)]
pub struct PttState {
    pub enabled: bool,
    pub virtual_key: i32,
    pub active: bool,
}

impl Default for PttState {
    fn default() -> Self {
        Self {
            enabled: false,
            virtual_key: 0x56, // 'V' key
            active: false,
        }
    }
}

impl PttState {
    pub fn poll(&mut self) -> bool {
        if !self.enabled {
            self.active = false;
            return false;
        }
        self.active = is_virtual_key_pressed(self.virtual_key);
        self.active
    }
}

pub fn is_virtual_key_pressed(vk: i32) -> bool {
    if !(1..=254).contains(&vk) {
        return false;
    }
    // SAFETY: `GetAsyncKeyState` is a standard Win32 user-mode key state query.
    let state = unsafe { GetAsyncKeyState(vk) };
    (state as u16 & 0x8000) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ptt_disabled_never_activates_and_invalid_vk_is_false() {
        let mut ptt = PttState::default();
        assert!(!ptt.poll());
        assert!(!is_virtual_key_pressed(0));
        assert!(!is_virtual_key_pressed(999));
    }
}
