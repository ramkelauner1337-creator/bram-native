# Bram Native — Native Screen Capture & Encoding Status

## 1. Current Implementation (`crates/bram-media`)
- Runtime NVIDIA NVENC probe (`nvenc::probe_nvenc_available()`) via Win32 `LoadLibraryW("nvEncodeAPI64.dll")` — verified by unit test `nvenc_probe_executes_without_panicking`.
- `CaptureConfig::default_1080p60()` targets `1920x1080 @ 60 FPS` and selects `EncoderBackend::NvencHardware` when NVENC is available or `EncoderBackend::SoftwareFallback` otherwise.

## 2. Remaining Work (Honest Status: `PARTIAL / NOT BENCHMARKED AT 1080p60`)
- Full Windows Graphics Capture (WGC) / DXGI Desktop Duplication D3D11 zero-copy texture pipeline and real NVENC H.264/HEVC frame encoding are not yet wired to a live LiveKit video track.
- 1080p60 capture/encode FPS and frame latency have not yet been measured and are NOT claimed as verified.
