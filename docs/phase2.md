# Phase 2 architecture

Slint UI -> capture supervisor thread -> WGC capture callback -> Windows video encoder -> temporary MP4 -> finalized file.
Audio: CPAL WASAPI callbacks -> bounded stereo queues -> capture callback mixes and submits PCM to encoder. Preview: bounded channel to UI timer, throttled readback. No virtual audio driver or OBS. The supervisor uses a 50 ms stop/error poll and the UI uses a 100 ms update timer; event-only operation remains a future optimization.

Status: source implementation only. Build/test must run on Windows. Existing Phase 1 tests are retained, but no new Windows integration tests have been executed. Core controller integration, accurate timestamps, resampling/drift correction, telemetry for underruns and queue drops, robust cleanup and benchmarking remain outstanding.
