# Bram Native — Target Architecture

## 1. Architectural Principles
- **100% Native Rust on Windows 11 x64:** Zero Electron, zero Tauri, zero WebView2, zero Node.js, zero HTML/CSS/JS UI.
- **Unidirectional State Ownership:** Application state lives in `bram-core` / `bram-app` state machine; UI renders pure state projections and dispatches typed intents/messages.
- **Non-blocking UI Thread:** All network (Supabase REST/Realtime/Storage), LiveKit media, screen capture, DPAPI I/O, and cryptographic operations run on async/worker threads (`tokio` / dedicated media threads), never blocking the UI render loop.
- **Local Database Policy:** No SQLite by default. Primary source of truth is Supabase PostgreSQL. Sensitive local state (Auth session, P2P Identity, Vault key, TOFU, Migration Journal) uses versioned, integrity-checked, atomically written Windows DPAPI files (`bram-storage`).
- **Typed Errors & Redacted Logging:** Every crate returns structured `CoreError`; all logs redact tokens, passwords, keys, and user paths.

## 2. Cargo Workspace Crates (Clean Boundaries)
We start with real, non-empty architectural crates and add media/capture/p2p crates as each stage is implemented:

1. `crates/bram-core` — Domain models, typed `CoreError`, redacted `logging`, `lifecycle` manager, application state contracts.
2. `crates/bram-storage` — Windows DPAPI secure store (adapted from verified `bramrust/secure_store.rs`), atomic writes, corruption protection, Auth/P2P key isolation, local app settings persistence.
3. `crates/bram-supabase` — Native Rust Supabase client: Auth (email/password, MFA, Steam callback, token refresh), PostgREST/RPC, Realtime WebSocket (Phoenix protocol), Storage (resumable uploads & signed URLs).
4. `crates/bram-p2p` — P2P E2EE (Ed25519 + ML-DSA-65 Identity, AES-256-GCM Vault, TOFU store, Electron → Native loopback migration transport & journal).
5. `crates/bram-media` — LiveKit Rust SDK integration (voice/video rooms, audio devices, mute/deafen, reconnect) and Windows native screen capture (Windows Graphics Capture / DXGI / D3D11 / NVENC with software fallback).
6. `crates/bram-platform-windows` — Windows native integrations (power/sleep events, global PTT hotkey hook, system tray, notifications, safe file/URL/reparse-point policy, game activity process scanner).
7. `crates/bram-ui` — Native Rust UI theme tokens (exact Bram dark/rust palette from `ui-reference.md`), reusable components, screens (`Auth`, `Overview`, `Chat`, `Friends`, `Voice`, `Settings`, `Modals`).
8. `crates/bram-app` — Desktop executable entry point wiring `bram-ui`, `bram-core`, `bram-storage`, `bram-supabase`, `bram-p2p`, `bram-media`, and `bram-platform-windows`.

## 3. Data Flow
```text
[bram-ui (Native Rust Framework)]
   │  dispatches typed Intent
   ▼
[bram-app Runtime / State Controller] ──► [tokio async runtime]
   ├──► bram-supabase (Auth / REST / RPC / Realtime / Storage)
   ├──► bram-storage  (Windows DPAPI / atomic files)
   ├──► bram-p2p      (Ed25519 / ML-DSA-65 / AES-256-GCM / TOFU / Migration)
   ├──► bram-media    (LiveKit / Audio / Video / WGC+DXGI Screen Capture)
   └──► bram-platform-windows (Tray / PTT / Power / File Policy)
```
