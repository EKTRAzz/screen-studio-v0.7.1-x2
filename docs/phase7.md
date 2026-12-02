# Phase 7 — Release hardening (experimental)

## Build gates
On an interactive Windows 11 x64 machine with Rust stable MSVC and Visual Studio C++ Build Tools / Windows SDK installed:

```powershell
rustup target add x86_64-pc-windows-msvc
.\scripts\package.ps1
```

The script checks, tests and builds the workspace, runs the diagnostics CLI, creates a portable ZIP and writes an executable SHA-256 hash. It does not certify the recording engine. Commit Cargo.lock after successful dependency resolution, and repeat builds with `--locked`. No lockfile could be generated in the authoring environment. The optional Inno Setup 6 recipe (`installer/screen-studio.iss`) expects the default `dist` output. Compile it with Inno Setup after a successful portable build. Neither an EXE nor installer is included in the source ZIP. Signing and licensing review are required before public distribution.

## Partial file recovery
Stop all recorder processes before inspecting partials. Do not manipulate a file still being recorded. Existing recordings and WAV stems are never automatically deleted or modified. Recovery requires trusted FFmpeg and ffprobe in PATH (or full executable paths in `SCREEN_STUDIO_FFMPEG` and `SCREEN_STUDIO_FFPROBE`).

```powershell
cargo run -p screen-studio -- --scan-partials "$env:USERPROFILE\Videos\Screen Studio"
cargo run -p screen-studio -- --verify-recording 'D:\Recordings\screen-example.partial.mp4'
cargo run -p screen-studio -- --recover-partial 'D:\Recordings\screen-example.partial.mp4' 'D:\Recordings\recovered.mkv'
cargo run -p screen-studio -- --verify-recording 'D:\Recordings\recovered.mkv'
```

Scan is shallow and read-only. Verification checks that a video stream exists and attempts full decoding of the first video and all audio streams. It cannot establish audio/video sync or prove that the recording is complete. Recovery accepts only readable partial MP4s, remuxes into a new file and preserves the source. It cannot repair missing MP4 moov metadata or guarantee recovery after crash/power loss. Native crash-resilient MKV/fMP4 is still pending. Publication uses hard links and requires a compatible filesystem, e.g. NTFS. A successful finalization now explicitly flushes video data before publication.

## Native acceptance gates — all unverified
- [ ] Windows CI green; Cargo.lock checked in; package can be launched on clean Windows 11 x64.
- [ ] Capture 10 minutes with WGC and DXGI independently at 1080p60, with microphone and system audio, and verify output playback and duration.
- [ ] Record a moving timecode plus periodic audible click; measure A/V drift at start, midpoint and end. Target absolute drift <=20 ms, not yet demonstrated.
- [ ] Record for 2 hours; verify full decoding, audio continuity, memory growth, disk use, and frame cadence.
- [ ] Stop during initialization, disconnect microphone, change display mode, fill a test volume, and terminate a recorder on a disposable test recording. Verify error reporting and that existing files stay unchanged.
- [ ] Test hotkey conflict, tray hide/show and stopping while hidden.
- [ ] Compare against OBS on the same machine with matching codec, resolution, frame rate, rate control and content. Use scripts/benchmark.ps1 to log CPU/RAM, independently measure GPU 3D/encode and dropped frames; repeat at least three times. No performance claims until measured.
- [ ] Test NVIDIA, AMD and Intel devices; distinguish Windows-managed software/hardware encoding and direct vendor SDKs (not implemented).
- [ ] Test HEVC availability and optional remux with supported codecs; verify portable package and optional installer uninstall without deleting recordings.
- [ ] Validate dependencies and redistribution licenses, code-sign release, and confirm crash/recovery expectations.

## Remaining features
Direct vendor encoders, true zero-copy DXGI, dedicated game hooking, AV1, HDR10, lossless, direct MKV/MOV, embedded multitrack audio, monitoring, live replay, wgpu/Slint glass integration and actual GPU telemetry remain unfinished. Do not label this version production-ready. Prior source has not been compiled or tested on Windows.
