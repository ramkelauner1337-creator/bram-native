# Bram Native — Stage 4: Native UI Framework Benchmark

**Date:** 2026-12-07  
**Platform:** Windows 11 x64 (`10.0.26200.8524`), `rustc 1.100.0`, MSVC 14.44, `--release`  
**Test Screen:** Identical 4-pane Bram layout (ServerRail 8 servers, ChannelSidebar 10 channels + bottom UserPanel with Mute/Deaf state, scrollable ChatView with 200 messages, MemberList with 24 online members).

## 1. Practical Benchmark Results (Measured)

| Metric | `iced 0.14.0` (`wgpu` + `tokio`) | `eframe 0.38.0` (`egui`) |
|---|---|---|
| Release Binary Size | **10.59 MB** | 13.99 MB |
| Incremental Release Build | 2.47 s | **1.01 s** |
| Startup to MainWindowHandle | 431 ms | **335 ms** |
| Working Set RAM (after 3s idle) | 217.98 MB | **208.23 MB** |
| Private Memory (after 3s idle) | **236.84 MB** | 409.33 MB |
| Total CPU Time (startup + 3s idle) | **500.0 ms** | 593.8 ms |
| Exited Unexpectedly | `false` | `false` |

## 2. Qualitative & Architectural Comparison

| Criterion | `iced 0.14.0` | `eframe 0.38.0` | `slint 1.19.1` | `gpui 0.2.2` |
|---|---|---|---|---|
| 100% Native Rust (No WebView) | Yes | Yes | Yes | Yes |
| License | **MIT** | MIT / Apache-2.0 | GPLv3 / Commercial | Apache-2.0 |
| Async `tokio` Integration | **First-class (`Task` / `Subscription`)** | Manual channel bridging | Manual | Custom async executor |
| Complex Desktop Styling (gradients, radii, glass, flexbox) | **Strong** | Limited (immediate-mode) | Strong (`.slint` DSL) | Strong |
| Custom Video/Screen Texture Rendering | **Yes (`wgpu` Shader / Image)** | Yes | Limited | Yes |
| API Stability & Ecosystem Maturity | **High (0.14)** | High (0.38, breaking panel APIs) | High | Early (`0.2.2`, Zed-coupled) |

## 3. Architectural Decision

**Selected Framework:** **`iced 0.14.0`**

Rationale:
1. Smaller release binary (`10.59 MB`), significantly lower private memory (`236.84 MB` vs `409.33 MB`), and lower CPU time (`500 ms` vs `593.8 ms`).
2. Clean Elm/MVU architecture matches Bram's unidirectional state requirement (`bram-core` state -> `bram-ui` view -> typed `Message`/`Intent`).
3. Built-in `tokio` runtime integration fits Supabase REST/Realtime, LiveKit, and P2P async workflows without blocking the UI thread.
4. Permissive MIT license and native `wgpu` rendering pipeline suitable for custom Bram styling and future native video/screen-share frame presentation.
