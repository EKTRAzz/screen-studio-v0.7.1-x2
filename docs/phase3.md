# Phase 3 — hardware groundwork and DXGI path

## Implemented source (not compiled)
- DXGI adapter enumeration with PCI vendor/device ID, dedicated memory and software flag. Vendor IDs map to candidate SDK families only. They do not establish driver, codec, hardware or encoder-session availability.
- Auto / WGC / DXGI capture selector. Auto prefers WGC, falling back to DXGI only if the Windows WGC support query returns false. Query errors and runtime capture errors are surfaced rather than bypassed. No mid-recording failover; explicitly selecting DXGI is available when WGC fails. The DXGI path captures the primary display, not a specific window or game.
- DXGI BGRA capture is mapped to CPU memory, row padding removed and rows reversed for the raw encoder API. Preview converts BGRA to RGBA. Unchanged frames can reuse the last packed frame; actual frame rate depends on timing. Rotated or incompatible geometry is rejected, and access loss stops the session. Cursor handling, HDR/color fidelity, pacing and static desktop timing need runtime tests. The WGC path keeps its Direct3D surface input with corrected BGRA preview colors.
- A platform-independent encoder selection policy accepts a list of verified providers; the application still uses Windows-managed media transcoding (not direct SDKs and not proof of hardware encoding). No vendor provider is registered by the application. Direct SDK selection is not exposed in the UI.
- Six additional core tests and a PowerShell process CPU/RAM sampler; no actual benchmark results.

## Windows validation gates
1. Run cargo check and cargo test; fix Phase 2/3 build errors before testing functionality. Commit the resolved Cargo.lock only after successful resolution.
2. Run --diagnostics and compare adapter details with Task Manager. Do not infer working hardware encoders from vendor IDs.
3. Record 10 seconds using each capture choice. Verify image orientation/colors, cursor, audio, stop/save, and static desktop behavior; test with sound disabled and enabled. Check output in a real media player and inspect timestamps.
4. Test lost display access, monitor rotation, odd dimensions and unavailable WGC. Verify errors and partial-file preservation. No automatic restart or bypass on consent failure.
5. Compare OBS and Screen Studio on identical output settings and workload. Sample process CPU/RAM via scripts/benchmark.ps1; use Task Manager GPU engines or GPU profiling for encoding load, frame loss, transfer cost and GPU memory. Test A/V drift and long recordings. Do not compare unmatched codecs/quality.

## Phase 3 remaining work
Direct NVENC (Video Codec SDK), AMF and Intel oneVPL/Quick Sync adapters need SDK ABI bindings, real session/codec capability queries, GPU adapter affinity, texture conversion, owned frame lifetimes, packet timing, output/mux integration, flush/drain and error recovery. A Windows-managed transcoder cannot be treated as a direct vendor adapter. Implement one adapter at a time, with a measured GPU-resident path and actual vendor hardware. DXGI zero-copy encoding and automatic recovery remain pending. The WGC preview still uses CPU readback at 5 Hz. The vendor policy is groundwork, not runtime selection of direct encoders.

## API references checked
- https://docs.rs/windows-capture/2.0.1/windows_capture/dxgi_duplication_api/struct.DxgiDuplicationApi.html
- https://docs.rs/windows-capture/2.0.1/windows_capture/encoder/struct.VideoEncoder.html
- https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Graphics/Dxgi/struct.IDXGIFactory1.html
- https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api
