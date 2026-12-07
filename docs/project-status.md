# Bram Native — Project Status

**Repository:** `E:\analogdiscord\bram-native`  
**Target Platform:** Windows 11 x64 (`x86_64-pc-windows-msvc`)  
**Selected UI Framework:** `iced 0.14.0` (MIT, native `wgpu` + `tokio`, zero WebView2)

| Stage | Status | Notes |
|---|---|---|
| Stage 0 — Environment & Git Safety | `COMPLETE` | Independent repo initialized in `E:\analogdiscord\bram-native` (`63774e8`) |
| Stage 1 — Electron 0.1.3 Audit | `COMPLETE` | 49 UI files, 15 stores, 42 lib modules, 14 SQL tables, 49 RPCs, 4 Edge Functions inventoried (`63774e8`) |
| Stage 2 — `bramrust` Reuse Audit | `COMPLETE` | 11 Rust modules audited; pure-Rust modules selected for adaptation (`63774e8`) |
| Stage 3 — Target Native Architecture | `COMPLETE` | Architecture & roadmap documented (`63774e8`) |
| Stage 4 — Native UI Framework Benchmark | `COMPLETE` | Measured `iced 0.14.0` vs `eframe 0.38.0` on Windows 11 x64; `iced 0.14.0` selected |
| Stage 5 — Native Bram Foundation | `COMPLETE` | Workspace (`bram-core`, `bram-storage`, `bram-ui`, `bram-app`), DPAPI + UI tests green, `9.82 MB` release binary launches in `342 ms` |
| Stage 6 — Native UI Implementation | `NOT STARTED` | Next: full component system & visual parity with Bram 0.1.3 |
| Stage 7 — Supabase Native Integration | `NOT STARTED` | Auth, MFA, REST/RPC, Realtime WS, Storage |
| Stage 8–18 | `NOT STARTED` | P2P/Crypto, LiveKit Audio/Video, WGC/NVENC Screen Capture, Perf, Installer, Acceptance |
