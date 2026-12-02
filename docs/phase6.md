# Phase 6: adaptive preview and Windows shell controls

## Scope and trade-offs

The governor measures encode submission and audio pumping duration against the configured frame interval. After eight consecutive samples >= 80% of the interval it reduces preview quality one step; after 120 consecutive samples <= 35% it restores one step. It is not GPU utilization, actual GPU completion time, dropped-frame detection, or full callback latency. DXGI's mandatory readback for encoding remains. Auto starts at Balanced. High/Balanced/Eco/Off override Auto; tray-hidden takes precedence. The UI consumes a bounded single-slot preview queue and polls at 100 ms. Preview FPS are upper limits. Recording quality is not modified by the governor. On static WGC desktops changes may take until the next frame to be reflected by the capture thread.

`global-hotkey` 0.7.0 and `tray-icon` 0.21.2 are optional at runtime if shell initialization fails; they are Windows build dependencies. Both are created on the Slint Win32 UI thread. Availability is shown in the UI. Start and stop have different shortcuts to avoid accidental toggle repeats. Tray hide is explicit and ordinary Windows minimization is not handled. Exit is gated while active, and closing the visible window during recording still requires stop/save first. The shell event queue uses the existing 100 ms timer; fully event-driven idle scheduling and Explorer restart recovery are deferred.

`shaders/glass.wgsl` is an uncompiled, unintegrated reference shader for app-owned textures only. It is not Apple's framework, real OS backdrop blur, or an active wgpu renderer. A future milestone needs GPU texture interop, shader validation, resize handling, color management and a reduced-motion UI policy. No 60–144 Hz animation claim is made. A flat Slint background in Eco mode is the only current glass quality adaptation.

## Windows acceptance gates (not executed)

1. Run cargo check/test and then launch in an interactive Windows session. Confirm both shortcut registrations and tray state are displayed. Test conflicting shortcuts and confirm ordinary UI still works.
2. Start via Ctrl+Shift+F9, stop via Ctrl+Shift+F10; repeat with the tray menu. Verify actual playable files. Try rapid repeats and stop during startup; no concurrent sessions or overwritten files.
3. Record while cycling all five performance modes. Verify preview rate/size and that recording resolution, configured codec, FPS and bitrate do not change. Confirm audio remains present and assess actual A/V synchronization.
4. Hide to tray during a recording; confirm preview production stops, recording continues, exit is disabled, and Show restores preview. Stop/save while hidden; verify output. Exit only after finalization.
5. Test sustained high workload and cooldown. Compare actual GPU usage, missed deadlines, CPU, RAM and frame drops against Phase 5 and OBS using equivalent recording settings. Do not infer GPU load from the governor.
6. Test UI scale 100%, 150%, and 200%, small displays, system shutdown, Explorer restart, device removal and long recording sessions. Document failures before release.

## Validation performed here

Manifest parsing, source integration inspection, archive integrity only. Rust/Cargo and a Windows runtime are unavailable; no Rust or WGSL compilation, automated Rust tests, actual recording, shell interaction or performance measurement is claimed. Six new Rust tests are included. Previously deferred Phase 3–5 features remain deferred.
