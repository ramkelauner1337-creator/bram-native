# Bram Native — LiveKit Native Integration Audit & Status

## 1. Current Implementation (`crates/bram-media`)
- Preserves Supabase Edge Function `livekit-token` contract (`LiveKitTokenResponse { url, token, room }`).
- Defines `LiveKitRoomState` (`Disconnected`, `Connecting`, `Connected`, `Reconnecting`) and UI controls in `bram-ui` (`VoiceView` & `UserPanel`).

## 2. Technical Audit of `livekit = "0.13.0"` on Windows 11 x64
- The official Rust SDK (`livekit 0.13.0`) depends on `libwebrtc` (`webrtc-sys`), which requires downloading prebuilt native WebRTC static libraries / CMake / Clang-CL toolchain for linking on `x86_64-pc-windows-msvc`.
- Live audio/video room streaming, microphone/speaker device switching, and WebRTC media track publish/subscribe are **NOT YET LINKED** in `bram-media` and are honestly marked `NOT IMPLEMENTED` in the Acceptance Report until `libwebrtc` native linking and live LiveKit server E2E tests are executed.
