# Bram Native — Performance Measurements (Windows 11 x64)

**Host:** Windows 11 x64 (`10.0.26200.8524`), `rustc 1.100.0`, MSVC 14.44  
**Build:** `cargo build --release --bin bram-native` (LTO thin, symbols stripped, zero WebView2/Electron/Node.js)

## 1. Measured Native Release Metrics (`bram-native.exe`)
| Metric | Value |
|---|---|
| Release Executable Size | **10.09 MB** |
| Startup to `MainWindowHandle` | **375 ms** |
| Working Set RAM (2s idle) | **165.27 MB** |
| Private Memory (2s idle) | **205.30 MB** |
| External Runtime Dependencies | None (no Electron, no WebView2, no Node.js) |

## 2. Electron Reference Side-by-Side Comparison
- Direct live head-to-head active-call/active-chat comparison against Electron Bram 0.1.3 under identical populated accounts is marked `NOT RUN` (requires live Supabase/LiveKit session and interactive GUI run).
