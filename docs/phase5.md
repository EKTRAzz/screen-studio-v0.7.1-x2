# Phase 5: advanced recording (partial)

The Windows recording adapter uses windows-capture 2.0.1 VideoSettingsBuilder::sub_type, frame_rate and bitrate. H.264 and HEVC are exposed by that API, not AV1. There is no assumed HEVC capability or hardware guarantee. Capture remains BGRA8 SDR; no tone mapping or HDR metadata pipeline is implemented. DXGI pacing uses the selected target FPS; WGC delivers frames according to capture events. The encoder target alone cannot guarantee constant frame rate or actual 120 FPS.

The optional remux tool spawns FFmpeg without a shell using `-map 0:v:0 -map 0:a? -c copy`. It copies the first video and all embedded audio tracks, not WAV stems, subtitles or data streams. It creates a unique temporary directory in the destination parent, syncs the output and publishes via a non-overwriting hard link. It retains the MP4 even after success. It is a post-processing convenience, not recording directly into MKV or MOV. A crash during original MP4 capture may still destroy playback. Default recording does not require FFmpeg. This is an explicit optional deviation from the previous no-FFmpeg packaging plan; a native remuxer remains a future milestone.

The replay buffer tracks decode timestamps and byte budget including packet payload capacity and basic packet overhead. It drops older GOPs, rejects out-of-order timestamps and discards undecodable leading packets. Its budget excludes allocator/container overhead and codec configuration. It assumes independently decodable keyframes; future integration must retain codec headers, handle open GOPs, align audio and rebase PTS/DTS. The Windows encoder writes directly to a file and does not expose packets; no UI replay action is provided. Dedicated game hooking remains deferred; no anti-cheat bypass is planned.

## Acceptance gates (not run on Windows)
1. Cargo check/test on Windows; verify both WGC and DXGI recording at 30/60 FPS. Test 120 FPS only on supported displays and hardware.
2. Verify H.264 and HEVC MP4 codec, playback, actual bitrate and duration using a trusted media inspector. Unsupported HEVC must fail explicitly rather than silently falling back.
3. Optional remux: test both H.264 and HEVC with and without audio. Verify original file hash, matching streams and playable output. Verify existing destination, missing tool and failed remux leave original intact.
4. Before implementing live replay: expose encoded packets from a new encoder adapter, test packet ordering and independent keyframes, mux with rebased timestamps, verify actual buffered duration and memory.
5. Before advertising HDR: implement 10-bit capture and conversion, color primaries/transfer/matrix metadata, HDR-capable encoder and display tests. Lossless must be verified with decoded pixel comparison.

References:
- https://docs.rs/windows-capture/2.0.1/windows_capture/encoder/struct.VideoSettingsBuilder.html
- https://docs.rs/windows-capture/2.0.1/windows_capture/encoder/enum.VideoSettingsSubType.html
