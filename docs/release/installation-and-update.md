# Bram Native — Installation & Update Architecture

## 1. Target Packaging (Windows 11 x64)
- Standalone native executable `target/release/bram-native.exe` (`10.09 MB`, zero Node.js, zero Electron, zero WebView2).
- Per-user install location: `%LOCALAPPDATA%\Programs\BramNative\` (parallel installation alongside Electron Bram without modifying or removing Electron data).
- Isolated user data root: `%LOCALAPPDATA%\BramNative\`.

## 2. Installer Status
- Installer packaging (WiX MSI / NSIS) and Authenticode signing are marked `NOT IMPLEMENTED` pending completion of live Supabase/LiveKit/Screen Capture stages.
