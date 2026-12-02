# Architecture and next milestones

## Phase 1 foundation

`screen-studio` is the entry point and future UI/controller integration. `studio-core` owns portable state and media contracts; `platform-windows` isolates Windows bindings. Keep platform handles out of UI code. Extend the workspace with concrete crates as they become real rather than generate empty packages.

State lifecycle: Idle -> Starting -> Recording -> Stopping -> Idle. Failures move active sessions to Failed; reset is permitted only after the caller cleans up. Session IDs prevent stale acknowledgements changing a newer recording. No recording is reported as saved until the backend finalizes the file.

## Phase 2 MVP

Implement WGC display/window selection and D3D11 textures, a common monotonic clock, WASAPI microphone and loopback capture, Media Foundation H.264/AAC output, a real preview, start/stop and visible errors. Choose a supported Slint rendering backend and prototype wgpu interoperability before assuming zero-copy. Initial MP4 is acceptable if finalized cleanly; add MKV/recovery and remux as tested features. Never overwrite user recordings silently.

Use bounded queues and event-driven workers. Establish explicit policies for dropped video frames and audio discontinuities. Do not block the UI. Preserve the recording settings when reducing preview/render effects. Measure resource usage instead of claiming targets as results.

MVP acceptance: record a real desktop at 1080p60 where supported, capture microphone and system audio without duplicates, play back the finalized file, verify timestamps and A/V synchronization, and safely handle device loss or failed output. Switch UI modes without interrupting the recorder as the adaptive UI matures.

## Later phases

DXGI fallback; NVENC, AMF and Intel oneVPL/Quick Sync; per-app audio, separate tracks and DSP; dedicated game capture only when allowed, never bypass anti-cheat; HEVC/AV1, HDR10, lossless, replay buffer, MOV/MKV, remux; adaptive performance, crash recovery, automated benchmarks and installer. Query hardware capability before exposing options. Validate codec/container pairings, HDR metadata, timestamp reorder and audio drift in adapters. Dedicated capture and direct SDK integrations are development targets, not guarantees.
