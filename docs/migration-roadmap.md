# Bram Native — Migration Roadmap

| Stage | Name | Acceptance Criteria |
|---|---|---|
| Stage 0 | Environment & Git Safety | Independent Git repo in `E:\analogdiscord\bram-native`; reference repos untouched |
| Stage 1 | Electron 0.1.3 Audit | Complete `feature-inventory.md`, `ui-reference.md`, `backend-inventory.md` |
| Stage 2 | `bramrust` Reuse Audit | Complete `rust-reuse-audit.md` classifying all 11 Rust modules |
| Stage 3 | Target Native Architecture | Complete `native-architecture.md`, `migration-roadmap.md`, `project-status.md` |
| Stage 4 | Native UI Framework Benchmark | Practical comparative benchmark (Iced vs egui vs GPUI vs Slint), measured RAM/CPU/startup/render, winner selected |
| Stage 5 | Native Bram Foundation | Compiling Cargo workspace, `bram-core`, `bram-storage` (DPAPI), minimal running Native UI app, `cargo fmt/clippy/test` green |
| Stage 6 | Native UI Implementation | Visual parity with Bram 0.1.3 theme & layout (`ServerRail`, `ChannelSidebar`, `HomeSidebar`, `ChatView`, `MemberList`, `UserPanel`, `Overview`, `Friends`, `Voice`, `Settings`, `Auth`) |
| Stage 7 | Supabase Native Integration | Auth, MFA, REST/RPC, Realtime WS, Storage attachments with integration tests |
| Stage 8 | Auth, Session & Secure Storage | DPAPI session persistence, P2P migration envelope import/rollback/journal |
| Stage 9 | P2P & Crypto | Ed25519, ML-DSA-65, AES-256-GCM Vault, TOFU, replay protection & security tests |
| Stage 10 | LiveKit, Audio & Video | LiveKit Rust SDK room/audio/video, device selection, mute/deafen, reconnect |
| Stage 11 | Native Screen Capture | Windows Graphics Capture / DXGI / D3D11 / NVENC (with fallback), 1080p60 benchmarks |
| Stage 12 | Remaining Features Parity | PTT, Game Activity, Tray, Invites, Admin, Diagnostics, Updater |
| Stage 13–18 | Perf, Full Test Suite, Migration, Installer, Acceptance | Electron vs Native benchmarks, release build, installer, full acceptance |
