# Bram Native — Project Status

**Repository:** `E:\analogdiscord\bram-native`  
**Target Platform:** Windows 11 x64 (`x86_64-pc-windows-msvc`)  
**Selected UI Framework:** `iced 0.14.0` (MIT, native `wgpu` + `tokio`, zero WebView2)

| Stage | Status | Notes |
|---|---|---|
| Stage 0 — Environment & Git Safety | `COMPLETE` | Independent repo initialized in `E:\analogdiscord\bram-native` (`63774e8`) |
| Stage 1 — Electron 0.1.3 Audit | `COMPLETE` | Full inventory of 49 UI files, 15 stores, 42 lib modules, 14 SQL tables, 49 RPCs, 4 Edge Functions |
| Stage 2 — `bramrust` Reuse Audit | `COMPLETE` | 11 Rust modules audited; pure-Rust modules adapted with zero Tauri deps |
| Stage 3 — Target Native Architecture | `COMPLETE` | Architecture & roadmap documented |
| Stage 4 — Native UI Framework Benchmark | `COMPLETE` | Measured `iced 0.14.0` vs `eframe 0.38.0` on Windows 11 x64; `iced 0.14.0` selected |
| Stage 5 — Native Bram Foundation | `COMPLETE` | Workspace, `bram-core`, `bram-storage` (DPAPI), `bram-ui`, `bram-app` |
| Stage 6 — Native UI Implementation | `PARTIALLY COMPLETE` | Reusable components + all primary screens & 7 Settings tabs; visual regression screenshots & full modal parity pending |
| Stage 7 — Supabase Native Integration | `PARTIALLY COMPLETE` | `bram-supabase` Auth/REST/RPC/Realtime/Storage + loopback HTTP test passing; live WS loop & UI async wiring pending |
| Stage 8 — Auth, Session & Secure Storage | `COMPLETE` | DPAPI `SecureStore`, atomic writes, reparse-point checks, Auth/P2P isolation, `MigrationJournal` |
| Stage 9 — P2P & Crypto | `COMPLETE` | Pure-Rust Ed25519 + ML-DSA-65 (`fips204`), AES-256-GCM Vault, TOFU MITM/revocation, security tests passing |
| Stage 10 — LiveKit, Audio & Video | `PARTIALLY COMPLETE` | Contracts & UI state ready; `libwebrtc` native linking & live audio/video streams pending |
| Stage 11 — Native Screen Capture | `PARTIALLY COMPLETE` | Win32 `nvEncodeAPI64.dll` probe & 1080p60 config ready; WGC/DXGI zero-copy pipeline pending |
| Stage 12 — Platform & Remaining Features | `PARTIALLY COMPLETE` | `bram-platform-windows` (Win32 process scanner, URL/deep-link policy); Tray/PTT hook/Updater/Admin pending |
| Stages 13–18 — Perf, Release, Installer, Acceptance | `PARTIALLY COMPLETE` | `10.09 MB` release binary launches in `375 ms` (`165.27 MB` WS); 19/19 workspace tests pass; installer & live GUI E2E pending |
