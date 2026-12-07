use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

/// Probes whether the NVIDIA NVENC runtime DLL (`nvEncodeAPI64.dll`) is loadable on this host.
pub fn probe_nvenc_available() -> bool {
    let wide: Vec<u16> = OsStr::new("nvEncodeAPI64.dll")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is a valid null-terminated UTF-16 string.
    let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
    if handle.is_null() {
        return false;
    }
    // SAFETY: `handle` is a valid HMODULE returned by `LoadLibraryW`.
    unsafe {
        FreeLibrary(handle);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvenc_probe_executes_without_panicking() {
        let _available = probe_nvenc_available();
    }
}
