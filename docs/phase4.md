# Phase 4 — Professional audio (experimental)

## Implementation and scope
- One optional application/process tree, selected by PID from Task Manager > Details; disable System audio when using it. The `wasapi` crate invokes native process loopback activation on its own COM worker, with a startup handshake. It is an include-tree source; multiple simultaneous apps and an application-name picker are not implemented. PID reuse, process exit and device changes need runtime testing.
- System or application audio plus microphone, each with gain. Mic has optional mono RNNoise (pure Rust `nnnoiseless`), gate, one adjustable-gain peaking EQ band (2.5 kHz, Q 0.9), compressor (-18 dB, 4:1, 8/120 ms attack/release) and linked sample-peak limiter (-1 dBFS). No true-peak or lookahead limiter. The limiter is also applied to the final mix if enabled. UI settings are locked during recording. Meter values are post-source-DSP sample peaks. No live audio playback monitoring yet.
- Optional per-source 48 kHz stereo 16-bit PCM WAV files next to MP4, using the same block clock as the mix. These are processed companion files, not embedded MP4 tracks. WAV files are finalized on stop (originally RIFF with a ~6-hour limit per stem; updated in v0.7.1 to promote large stems to RF64 on finalization, see [fix-v0.7.1.md](fix-v0.7.1.md)). Publication uses hard links as in Phase 3. A failed recording may retain .partial files, not necessarily playable; no atomic multi-file transaction.
- Fixed 480-frame increments accommodate RNNoise, which folds microphone channels to mono and duplicates output. Neural denoising has algorithmic delay and fade-in; no compensation yet. Existing coarse capture clock and silent-padding strategy remain; stems have equal sample counts but precise A/V or cross-device alignment is not established. Independent device timestamps/drift correction remain necessary. Writes and allocations occur in the capture worker; disk stalls and real-time performance need profiling.

## Windows acceptance gates (not yet run)
1. `cargo check --workspace --all-targets` and `cargo test --workspace` on Windows x64; resolve any dependency/API/Slint errors before runtime.
2. Record 10 seconds with desktop only, mic only, both, and no audio. Verify MP4 and optional WAV files in a media player. Compare WAV sample lengths. Verify no stale capture thread after stop.
3. Open a known app playing audio, find its PID, turn off system audio, enter PID. Play another app concurrently. Verify only target process-tree audio (plus optional mic) is captured. Test invalid PID and conflict with system checkbox, app exits, restart and audio device loss.
4. Record with each mic effect separately. Compare known sine or speech reference, noise-only input, peak levels, clipping, stereo behavior and denoise artifacts. Verify sliders reflect chosen settings and are locked during recording.
5. Record 30+ minutes. Check A/V drift, drop counts, CPU usage, latency, output failures, file finalization and compare against OBS. Do not release without Windows verification.

## References
- https://docs.rs/wasapi/0.28.0/wasapi/struct.AudioClient.html
- https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ns-audioclientactivationparams-audioclient_process_loopback_params
- https://docs.rs/nnnoiseless/0.5.2/nnnoiseless/
- https://docs.rs/windows-capture/2.0.1/windows_capture/encoder/struct.VideoEncoder.html
