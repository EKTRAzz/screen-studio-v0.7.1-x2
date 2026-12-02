# Verification fix pass v0.7.1

## Changes and limits
The previous 32-bit RIFF size ceiling blocked an eight-hour 48 kHz stereo PCM16 stem (5,529,600,000 bytes). A reserved JUNK chunk becomes ds64 when finalizing large RF64 recordings. Existing short recordings use RIFF with an 80-byte header. No live header recovery or FAT32 support is implied.

Queue trimming bounds accumulated latency rather than doing drift-corrected resampling. It can cause audible discontinuities; test real hardware with a visual clap and repeated markers. Windows Capture 2.0.1 derives audio timestamps from sample counts, ignoring supplied timestamps. The 48 kHz stereo PCM16 encoder format is now explicit. The first-frame queue reset discards preroll. Native A/V synchronization is not verified.

CI shares one generated lockfile across both operating systems and packaging. The source archive intentionally lacks Cargo.lock because dependency resolution is blocked locally. After a successful Windows check, commit Cargo.lock and record rustc version. PowerShell transcript: build-errors.txt. The toolchain is still stable (not pinned); pin the exact verified version after a passing build.

## Acceptance gates
1. Run scripts/verify.ps1 from Windows x64 with Rust MSVC and C++ build tools installed. All checks/tests/build must pass.
2. Test WGC and DXGI, system audio, mic, combined recording and PID source separately.
3. Inspect audio queue counters; test visible/audible synchronization at beginning, middle and end. Do not equate zero dropped frames with precise A/V sync.
4. Record eight hours to NTFS with stems enabled and sufficient disk space. Verify finalized MP4, WAV/RF64 duration and playback. Test normal short WAV in the target editor.
5. Verify tray/hotkeys, recovery, installation and performance. Native MKV, vendor SDKs, HDR, AV1, game hooking and wgpu remain outstanding.

Reference for encoder configuration/timestamps: https://docs.rs/crate/windows-capture/2.0.1/source/src/encoder.rs
