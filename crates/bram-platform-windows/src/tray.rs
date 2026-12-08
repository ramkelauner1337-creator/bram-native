//! Native Windows System Tray controller and frameless window helpers.
//!
//! Uses pure Win32 (`Shell_NotifyIconW`, `TrackPopupMenu`, `EnumWindows`, `ShowWindow`)
//! via `windows-sys` on a dedicated lightweight message-pump thread so it integrates
//! cleanly with Slint/`winit` without extra dependencies or event-loop conflicts.

use std::sync::Arc;

/// Commands emitted by user interaction with the Windows system tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Restore,
    Quit,
}

/// Handle to the running native Windows system tray icon.
///
/// Dropping `SystemTray` removes the tray icon and cleanly stops the background
/// Win32 message thread.
pub struct SystemTray {
    #[cfg(windows)]
    hwnd: isize,
    #[cfg(windows)]
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl Drop for SystemTray {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            // SAFETY: Posting WM_CLOSE to our own hidden tray message window cleanly
            // removes the tray icon and terminates its message loop.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    self.hwnd as windows_sys::Win32::Foundation::HWND,
                    windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                    0,
                    0,
                );
            }
            self.hwnd = 0;
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Starts the native Windows system tray icon with tooltip `"Bram — MONOLITH"`.
///
/// - Left-click (or double-click) invokes `on_cmd(TrayCommand::Restore)`.
/// - Right-click opens a native context menu with `"Открыть Bram"` and `"Выйти из Bram"`.
pub fn start_system_tray(
    on_cmd: impl Fn(TrayCommand) + Send + Sync + 'static,
) -> Result<SystemTray, String> {
    #[cfg(windows)]
    {
        win32_tray::start_system_tray_impl(Arc::new(on_cmd))
    }
    #[cfg(not(windows))]
    {
        let _ = on_cmd;
        Ok(SystemTray {})
    }
}

/// Restores and focuses the main Bram window matching `title_substr`.
pub fn restore_main_window_by_title(title_substr: &str) {
    #[cfg(windows)]
    win32_window::restore_main_window_by_title_impl(title_substr);
    #[cfg(not(windows))]
    let _ = title_substr;
}

/// Hides the main Bram window matching `title_substr` to the system tray (`SW_HIDE`).
pub fn hide_main_window_by_title(title_substr: &str) {
    #[cfg(windows)]
    win32_window::hide_main_window_by_title_impl(title_substr);
    #[cfg(not(windows))]
    let _ = title_substr;
}

/// Minimizes the main Bram window matching `title_substr` (`SW_MINIMIZE`).
pub fn minimize_main_window_by_title(title_substr: &str) {
    #[cfg(windows)]
    win32_window::minimize_main_window_by_title_impl(title_substr);
    #[cfg(not(windows))]
    let _ = title_substr;
}

/// Toggles maximize/restore state of the main Bram window matching `title_substr`.
pub fn toggle_maximize_main_window_by_title(title_substr: &str) {
    #[cfg(windows)]
    win32_window::toggle_maximize_main_window_by_title_impl(title_substr);
    #[cfg(not(windows))]
    let _ = title_substr;
}

/// Initiates a native Windows title-bar drag (`WM_NCLBUTTONDOWN` + `HTCAPTION`)
/// for the frameless main window matching `title_substr`.
pub fn begin_window_drag_by_title(title_substr: &str) {
    #[cfg(windows)]
    win32_window::begin_window_drag_by_title_impl(title_substr);
    #[cfg(not(windows))]
    let _ = title_substr;
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
mod win32_window {
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        HTCAPTION, IsZoomed, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SendMessageW,
        SetForegroundWindow, ShowWindow, WM_NCLBUTTONDOWN,
    };
    use windows_sys::core::BOOL;

    use super::to_wide_null;

    struct SearchCtx<'a> {
        needle: &'a str,
        current_pid: u32,
        same_process_match: HWND,
        fallback_match: HWND,
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam as *mut SearchCtx<'_>) };
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if copied <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..copied as usize]);
        if !title.contains(ctx.needle) {
            return 1;
        }

        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == ctx.current_pid {
            ctx.same_process_match = hwnd;
            return 0; // Found exact process match; stop enumerating.
        }
        if ctx.fallback_match.is_null() {
            ctx.fallback_match = hwnd;
        }
        1
    }

    fn find_window_by_title(title_substr: &str) -> Option<HWND> {
        if title_substr.is_empty() {
            return None;
        }

        let current_pid = unsafe { GetCurrentProcessId() };

        // Fast path: exact window title match via FindWindowW.
        let wide = to_wide_null(title_substr);
        let exact = unsafe { FindWindowW(null_mut(), wide.as_ptr()) };
        if !exact.is_null() {
            let mut pid: u32 = 0;
            unsafe { GetWindowThreadProcessId(exact, &mut pid) };
            if pid == current_pid {
                return Some(exact);
            }
        }

        // General path: substring search across all top-level windows (including hidden ones).
        let mut ctx = SearchCtx {
            needle: title_substr,
            current_pid,
            same_process_match: null_mut(),
            fallback_match: exact,
        };
        unsafe {
            EnumWindows(
                Some(enum_windows_proc),
                (&mut ctx as *mut SearchCtx<'_>) as LPARAM,
            );
        }

        if !ctx.same_process_match.is_null() {
            Some(ctx.same_process_match)
        } else if !ctx.fallback_match.is_null() {
            Some(ctx.fallback_match)
        } else {
            None
        }
    }

    pub fn restore_main_window_by_title_impl(title_substr: &str) {
        if let Some(hwnd) = find_window_by_title(title_substr) {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn hide_main_window_by_title_impl(title_substr: &str) {
        if let Some(hwnd) = find_window_by_title(title_substr) {
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    pub fn minimize_main_window_by_title_impl(title_substr: &str) {
        if let Some(hwnd) = find_window_by_title(title_substr) {
            unsafe {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
    }

    pub fn toggle_maximize_main_window_by_title_impl(title_substr: &str) {
        if let Some(hwnd) = find_window_by_title(title_substr) {
            unsafe {
                if IsZoomed(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_MAXIMIZE);
                }
            }
        }
    }

    pub fn begin_window_drag_by_title_impl(title_substr: &str) {
        if let Some(hwnd) = find_window_by_title(title_substr) {
            unsafe {
                ReleaseCapture();
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
            }
        }
    }
}

#[cfg(windows)]
mod win32_tray {
    use std::mem::size_of;
    use std::ptr::{null, null_mut};
    use std::sync::Arc;
    use std::sync::mpsc;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW,
        GetWindowLongPtrW, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW,
        LoadImageW, MF_STRING, MSG, PostQuitMessage, RegisterClassW, SetForegroundWindow,
        SetWindowLongPtrW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, TrackPopupMenu,
        TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK,
        WM_LBUTTONUP, WM_RBUTTONUP, WM_USER, WNDCLASSW,
    };

    use super::{SystemTray, TrayCommand, to_wide_null};

    const WM_TRAY_ICON: u32 = WM_USER + 0x42;
    const TRAY_UID: u32 = 1;
    const MENU_ID_RESTORE: usize = 1001;
    const MENU_ID_QUIT: usize = 1002;

    struct TrayState {
        on_cmd: Arc<dyn Fn(TrayCommand) + Send + Sync + 'static>,
        hicon: HICON,
        owns_icon: bool,
    }

    fn load_tray_icon(hinstance: *mut core::ffi::c_void) -> (HICON, bool) {
        // Resource ID 1 is the primary application icon embedded by `winresource`.
        let embedded = unsafe {
            LoadImageW(
                hinstance,
                #[allow(clippy::manual_dangling_ptr)]
                (1usize as *const u16),
                IMAGE_ICON,
                16,
                16,
                LR_DEFAULTCOLOR,
            )
        };
        if !embedded.is_null() {
            return (embedded as HICON, true);
        }
        let fallback = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
        (fallback, false)
    }

    fn make_nid(hwnd: HWND, hicon: HICON) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_ICON;
        nid.hIcon = hicon;

        let tip = "Bram — MONOLITH";
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = src;
        }
        nid
    }

    unsafe fn show_context_menu(hwnd: HWND) {
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return;
        }
        let open_label = to_wide_null("Открыть Bram");
        let quit_label = to_wide_null("Выйти из Bram");
        unsafe {
            AppendMenuW(menu, MF_STRING, MENU_ID_RESTORE, open_label.as_ptr());
            AppendMenuW(menu, MF_STRING, MENU_ID_QUIT, quit_label.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAY_ICON => {
                let event = (lparam as u32) & 0xFFFF;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        let ptr =
                            unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const TrayState;
                        if !ptr.is_null() {
                            let state = unsafe { &*ptr };
                            (state.on_cmd)(TrayCommand::Restore);
                        }
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        unsafe { show_context_menu(hwnd) };
                    }
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                let cmd_id = wparam & 0xFFFF;
                let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const TrayState;
                if !ptr.is_null() {
                    let state = unsafe { &*ptr };
                    match cmd_id {
                        MENU_ID_RESTORE => (state.on_cmd)(TrayCommand::Restore),
                        MENU_ID_QUIT => (state.on_cmd)(TrayCommand::Quit),
                        _ => {}
                    }
                }
                0
            }
            WM_CLOSE => {
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                let ptr = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut TrayState;
                let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = TRAY_UID;
                unsafe {
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                }
                if !ptr.is_null() {
                    let state = unsafe { Box::from_raw(ptr) };
                    if state.owns_icon && !state.hicon.is_null() {
                        unsafe { DestroyIcon(state.hicon) };
                    }
                }
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn start_system_tray_impl(
        on_cmd: Arc<dyn Fn(TrayCommand) + Send + Sync + 'static>,
    ) -> Result<SystemTray, String> {
        let (tx, rx) = mpsc::channel::<Result<isize, String>>();

        let thread = std::thread::Builder::new()
            .name("bram-win32-tray".to_string())
            .spawn(move || {
                let hinstance = unsafe { GetModuleHandleW(null()) };
                let class_name = to_wide_null("BramMonolithTrayHostClass");
                let window_title = to_wide_null("BramTrayHost");

                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(tray_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinstance,
                    hIcon: null_mut(),
                    hCursor: null_mut(),
                    hbrBackground: null_mut(),
                    lpszMenuName: null(),
                    lpszClassName: class_name.as_ptr(),
                };
                // Ignore "already registered" error if tray is restarted in the same process.
                unsafe { RegisterClassW(&wc) };

                let hwnd = unsafe {
                    CreateWindowExW(
                        0,
                        class_name.as_ptr(),
                        window_title.as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        null_mut(),
                        null_mut(),
                        hinstance,
                        null(),
                    )
                };

                if hwnd.is_null() {
                    let _ = tx.send(Err(
                        "CreateWindowExW failed for system tray host".to_string()
                    ));
                    return;
                }

                let (hicon, owns_icon) = load_tray_icon(hinstance);
                let state = Box::new(TrayState {
                    on_cmd,
                    hicon,
                    owns_icon,
                });
                let state_ptr = Box::into_raw(state);
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
                }

                let nid = make_nid(hwnd, hicon);
                let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
                if added == 0 {
                    unsafe {
                        let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut TrayState;
                        if !ptr.is_null() {
                            let s = Box::from_raw(ptr);
                            if s.owns_icon && !s.hicon.is_null() {
                                DestroyIcon(s.hicon);
                            }
                        }
                        DestroyWindow(hwnd);
                    }
                    let _ = tx.send(Err("Shell_NotifyIconW(NIM_ADD) failed".to_string()));
                    return;
                }

                let _ = tx.send(Ok(hwnd as isize));

                let mut msg: MSG = unsafe { std::mem::zeroed() };
                while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            })
            .map_err(|e| format!("failed to spawn tray thread: {e}"))?;

        match rx.recv() {
            Ok(Ok(hwnd)) => Ok(SystemTray {
                hwnd,
                thread: Some(thread),
            }),
            Ok(Err(err)) => {
                let _ = thread.join();
                Err(err)
            }
            Err(err) => {
                let _ = thread.join();
                Err(format!("tray thread exited before initializing: {err}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_helpers_handle_empty_and_missing_titles_safely() {
        restore_main_window_by_title("");
        hide_main_window_by_title("__bram_nonexistent_window_title_xyz__");
        minimize_main_window_by_title("__bram_nonexistent_window_title_xyz__");
        toggle_maximize_main_window_by_title("__bram_nonexistent_window_title_xyz__");
        begin_window_drag_by_title("__bram_nonexistent_window_title_xyz__");
    }
}
