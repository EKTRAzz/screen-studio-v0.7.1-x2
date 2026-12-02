# Screen Studio v0.7.1 — verification fixes (experimental source)

Native Rust Windows 11 screen recorder, no OBS/libobs. FFmpeg is optional only for post-recording stream-copy conversion; the recording engine does not use it. This extends the Phase 6 workspace; its core interfaces and lifecycle tests are preserved. The MVP adapter currently uses its own UI state and does not yet implement all core traits.

## Build on Windows x64
Install Rust stable with the MSVC toolchain and Visual Studio Build Tools (Desktop development with C++, Windows SDK). Use a normal interactive Windows desktop. In PowerShell from this directory:

```powershell
rustup update stable
cargo check --workspace --all-targets
cargo test --workspace
cargo run --release -p screen-studio
```

Or run `powershell -ExecutionPolicy Bypass -File .\scripts\verify.ps1` to check and test without launching. No administrator privileges should be needed. The first build fetches dependencies from crates.io. Cargo.lock is not included because dependencies could not be resolved in this environment; commit it after a successful local build.

## v0.7.1 verification fixes
- Companion audio writes normal RIFF WAV for short sessions and upgrades to RF64 at finalization when sizes exceed the RIFF limit. RF64 requires compatible players/editors and a large-file filesystem such as NTFS. This does not make interrupted audio files crash-proof.
- Audio queue trimming caps stale backlog at 120 ms beyond the current processing batch, and final logs report overflow, stale and missing frames per source. This is not robust clock-drift correction; audible discontinuities remain possible. Encoder input format explicitly matches 48 kHz stereo PCM16.
- CI resolves one Cargo.lock and distributes it to all test/package jobs; builds use --locked. Commit the resolved lockfile after a successful build. No lockfile is fabricated here.
- Windows verification script now logs toolchain versions, locked checks, tests and release build in build-errors.txt. Four new Rust tests written, not executed here.
- No Windows runtime validation, direct vendor encoders or true Liquid Glass renderer in this patch. See docs/fix-v0.7.1.md.

## Phase 7 changes
- Read-only partial recording discovery, optional full decode verification and explicit recovery of readable partial MP4 files using trusted FFmpeg/ffprobe. Originals retained; unreadable interrupted files cannot be repaired by this path.
- Explicit flush of finalized MP4 before no-overwrite publication.
- Windows portable package script (check, test, release build, diagnostics, SHA-256), CI artifact job gated on successful build/tests and optional Inno Setup recipe. No compiled binary or signed installer included.
- See `docs/phase7.md` for commands, limitations and native release acceptance gates. Two additional recovery unit tests written; not run here. No Windows or Rust toolchain available in authoring environment.

## Phase 6 changes
- Adaptive preview load shedding based on time spent submitting video frames and pumping audio, not measured GPU utilization. Auto, High (up to 10 FPS / 960 px), Balanced (5 FPS / 640 px), Eco (2 FPS / 320 px), and Off. Manual settings can change during recording without changing codec, resolution, target FPS or bitrate.
- Eco/Off simplify the Slint gradient background; true blur/refraction and wgpu integration remain pending. A standalone draft WGSL shader is included for later integration, not loaded by the app.
- Optional global shortcuts: Ctrl+Shift+F9 starts, Ctrl+Shift+F10 stops and saves. Registration errors are logged and availability is displayed. Added optional tray controls (show/hide/start/stop/exit); hiding to tray disables preview without stopping capture. Exit is disabled while a session is active. Ordinary Windows minimize is not detected yet.
- Six new governor tests written; see `docs/phase6.md` for acceptance checks. Windows builds, runtime tests, actual GPU monitoring and UI animation benchmarks remain pending.

## Phase 5 changes
- Native Windows-managed H.264 or HEVC selection (HEVC capability must be tested on the device). Choose target 30, 60 or 120 FPS and 1–200 Mbps. Actual capture rate is display/backend dependent. No silent codec downgrade.
- Optional automatic MP4-to-MKV or MP4-to-MOV remux after successful finalization, using a separately installed FFmpeg executable. Default is MP4 only. Original MP4 is retained on both success and failure; remux is stream-copy, not transcoding. This is not crash-safe native MKV recording.
- Manual remux: `cargo run -p screen-studio -- --remux input.mp4 output.mkv`. Existing output is never overwritten; a compatible filesystem supporting hard links is required. Use a trusted FFmpeg from PATH or set `SCREEN_STUDIO_FFMPEG` to its full path.
- Bounded encoded-packet replay buffer with keyframe eviction, seven new tests written; not connected to the current encoder, no live replay export yet.
- AV1, HDR10, lossless, native MKV/MOV muxers and dedicated game capture remain unimplemented. See `docs/phase5.md`.

## Phase 4 changes
- Optional PID-based WASAPI process-tree capture (disable system audio to prevent duplicate capture).
- Native stereo gain, gate, peaking EQ, compressor, sample-peak limiter, and optional RNNoise microphone denoising. Post-DSP peak readouts.
- Optional per-source processed WAV companion files, not embedded multitrack MP4. Controls are set before recording. The existing clock is approximate, not precision-synchronized.
- Ten new core unit tests written; no Rust compiler or Windows runtime was available to run them. See `docs/phase4.md` for implementation constraints and acceptance gates.

## Phase 3 changes (retained)
- GPU adapter detection in Professional mode and `--diagnostics`, without claiming hardware encoder support from GPU identity.
- Auto / WGC / DXGI capture options. Auto falls back only when WGC is reported unsupported; explicit DXGI can be tried after other WGC errors. DXGI currently uses CPU readback and raw BGRA encoding, not zero-copy.
- Vendor-aware encoder selection contracts and six added unit tests; the recording application continues to use Windows-managed encoding. Direct NVENC, AMF and Quick Sync are **not implemented**.
- Benchmark helper: while recording, run `powershell -File .\scripts\benchmark.ps1 -RecorderPid (Get-Process screen-studio).Id -Seconds 30` in another PowerShell window (one recorder process only). This collects CPU and memory samples, not encoder throughput or GPU utilization.
- Run `cargo run -p screen-studio -- --diagnostics` for adapter details. See `docs/phase3.md` for test gates and limitations.

## What the code attempts
- Slint desktop UI, adaptive Minimal/Professional layouts, gradient glass-inspired panels (not true backdrop blur or wgpu refraction yet).
- Primary monitor WGC via windows-capture 2.0.1, native resolution, H.264 or HEVC (default H.264 target 60 FPS/15 Mbps), MP4 via Windows media transcoding; hardware selection is handled by Windows, not guaranteed.
- CPAL 0.16 WASAPI default output loopback and optional microphone; mixed AAC stereo track, fixed 48 kHz input request. Unsupported device formats fail rather than silently removing audio. Only the first two channels are used; mono duplicates to stereo. Audio timing is an approximate elapsed-time clock; no robust clock drift correction yet.
- During recording, adaptive preview with CPU readback/downsampling; it is not zero-copy. Capturing the monitor containing the app may create a recursive preview.
- Start/stop runs off the UI thread. A temporary .partial.mp4 is published only after encoder finalization via a hard link (NTFS recommended; other filesystems may fail). The partial file is retained on failure; it may be unplayable after a crash. No crash-recovery guarantee.

## Manual acceptance test (not yet run)
1. Start with both audio checkboxes off. Move a window for 10 seconds, stop, open saved MP4 and verify playback and resolution.
2. Repeat with system audio only, microphone only, then both; verify audibility and compare a visible clap to audio. Check long duration drift.
3. Switch Minimal/Professional during recording. Confirm UI remains responsive; test stop and close behavior.
4. Test denied capture/audio permission, unplugged audio device, invalid output folder and no frames. Verify errors and no false saved state.
5. Record at least 30 minutes and compare dropped frames, CPU/GPU, memory, A/V sync against OBS under the same settings.

## Deferred
WGSL/wgpu true glass rendering, window/game source picker, automatic runtime fallback, GPU-resident DXGI encoding, direct vendor encoders, game hooking, multiple simultaneous app sources, embedded multitrack audio, full parametric EQ UI, audio playback monitoring, robust audio clock synchronization, native MKV/MOV, AV1, HDR, lossless, live replay, native remux, full recovery, GPU-based performance telemetry, minimized-window detection and event-driven UI scheduling. Actual Windows build and runtime validation are blockers. No performance claims are measured.

## Dependencies / reference
- https://docs.rs/windows-capture/2.0.1/windows_capture/ (capture and encoder API)
- https://docs.rs/cpal/0.16.0/cpal/ (audio API)
- https://docs.rs/slint/1.12.1/slint/ (UI API)

Review dependency licenses (including Slint licensing) before distribution.
