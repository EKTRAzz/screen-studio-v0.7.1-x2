//! Advanced recording policy and bounded encoded-packet retention.
//! The replay queue is an engine building block, not a live replay implementation.
use crate::{media::{Codec, ColorMode, Container, EncodedPacket, StreamId}, Result, StudioError};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoOptions { pub codec: Codec, pub fps: u32, pub bitrate_bps: u32 }
impl VideoOptions {
    pub fn from_ui(codec: i32, fps: i32, mbps: i32) -> Result<Self> {
        let codec = match codec { 0 => Codec::H264, 1 => Codec::Hevc, _ => return Err(StudioError::InvalidConfig("unsupported codec selection")) };
        let fps = match fps { 0 => 30, 1 => 60, 2 => 120, _ => return Err(StudioError::InvalidConfig("unsupported FPS selection")) };
        if !(1..=200).contains(&mbps) { return Err(StudioError::InvalidConfig("bitrate must be 1–200 Mbps")); }
        Ok(Self { codec, fps, bitrate_bps: mbps as u32 * 1_000_000 })
    }
}
pub fn validate_native(codec: Codec, color: ColorMode, container: Container, lossless: bool) -> Result<()> {
    if color != ColorMode::Sdr8 { return Err(StudioError::BackendUnavailable("10-bit HDR pipeline")); }
    if codec == Codec::Av1 { return Err(StudioError::BackendUnavailable("AV1 encoder")); }
    if lossless { return Err(StudioError::BackendUnavailable("lossless encoder")); }
    if container != Container::Mp4 { return Err(StudioError::BackendUnavailable("native non-MP4 muxer")); }
    Ok(())
}

/// Accept packets in nondecreasing decode time (DTS, or PTS if no DTS).
/// Retain only complete GOP starts. If a GOP exceeds the budget, discard only
/// that GOP and wait for another video keyframe without dropping prior valid GOPs.
/// A consumer must also retain codec initialization data and rewrite timestamps
/// when creating a replay file.
pub struct ReplayBuffer {
    packets: VecDeque<EncodedPacket>,
    max_bytes: usize,
    max_ns: u64,
    bytes: usize,
    last_time: Option<u64>,
    awaiting_keyframe: bool,
    gop_count: usize,
    trailing_gop_bytes: usize,
    boundary_audio: VecDeque<EncodedPacket>,
    boundary_bytes: usize,
    boundary_time: Option<u64>,
}
fn time(p: &EncodedPacket) -> u64 { p.dts.unwrap_or(p.pts).0 }
fn key(p: &EncodedPacket) -> bool { p.stream == StreamId::Video && p.keyframe }
fn packet_size(p: &EncodedPacket) -> usize {
    p.data.capacity().saturating_add(std::mem::size_of::<EncodedPacket>())
}
impl ReplayBuffer {
    pub fn new(max_bytes: usize, max_ns: u64) -> Result<Self> {
        if max_bytes == 0 || max_ns == 0 { return Err(StudioError::InvalidConfig("positive replay limits required")); }
        Ok(Self {
            packets: VecDeque::new(),
            max_bytes,
            max_ns,
            bytes: 0,
            last_time: None,
            awaiting_keyframe: true,
            gop_count: 0,
            trailing_gop_bytes: 0,
            boundary_audio: VecDeque::new(),
            boundary_bytes: 0,
            boundary_time: None,
        })
    }
    pub fn bytes(&self) -> usize { self.bytes }
    pub fn packets(&self) -> impl Iterator<Item=&EncodedPacket> { self.packets.iter() }
    pub fn clear(&mut self) {
        self.packets.clear();
        self.bytes = 0;
        self.last_time = None;
        self.awaiting_keyframe = true;
        self.gop_count = 0;
        self.trailing_gop_bytes = 0;
        self.clear_boundary_audio();
    }

    fn clear_boundary_audio(&mut self) {
        self.boundary_audio.clear();
        self.boundary_bytes = 0;
        self.boundary_time = None;
    }

    fn push_boundary_audio(&mut self, t: u64, packet: EncodedPacket, size: usize) {
        if self.boundary_bytes.checked_add(size).is_some_and(|total| total <= self.max_bytes) {
            self.boundary_time = Some(t);
            self.boundary_bytes += size;
            self.boundary_audio.push_back(packet);
        }
    }

    fn evict_oldest_gop(&mut self) {
        let Some(first) = self.packets.pop_front() else {
            self.bytes = 0;
            self.gop_count = 0;
            self.trailing_gop_bytes = 0;
            self.awaiting_keyframe = true;
            return;
        };
        self.bytes = self.bytes.saturating_sub(packet_size(&first));
        let Some(next_t) = self.packets.iter().find(|p| key(p)).map(time) else {
            self.packets.clear();
            self.bytes = 0;
            self.gop_count = 0;
            self.trailing_gop_bytes = 0;
            self.awaiting_keyframe = true;
            return;
        };
        let mut kept_audio = Vec::new();
        while self.packets.front().is_some_and(|p| !key(p)) {
            let p = self.packets.pop_front().unwrap();
            // Retain audio packets whose decode time already reached the next keyframe boundary.
            if p.stream != StreamId::Video && time(&p) >= next_t {
                kept_audio.push(p);
            } else {
                self.bytes = self.bytes.saturating_sub(packet_size(&p));
            }
        }
        if !kept_audio.is_empty() {
            if let Some(next_key) = self.packets.pop_front() {
                for audio in kept_audio.into_iter().rev() {
                    self.packets.push_front(audio);
                }
                self.packets.push_front(next_key);
            }
        }
        self.gop_count = self.gop_count.saturating_sub(1);
        if self.gop_count <= 1 {
            self.trailing_gop_bytes = self.bytes;
        }
    }

    fn evict_expired(&mut self, t: u64) {
        while self.packets.front().is_some_and(|p| t.saturating_sub(time(p)) > self.max_ns) {
            self.evict_oldest_gop();
        }
    }

    fn evict_for_budget(&mut self, t: u64, incoming_size: usize) {
        while self.bytes.checked_add(incoming_size).is_none_or(|total| total > self.max_bytes)
            || self.packets.front().is_some_and(|p| t.saturating_sub(time(p)) > self.max_ns)
        {
            if self.packets.is_empty() {
                break;
            }
            self.evict_oldest_gop();
        }
    }

    fn discard_trailing_gop(&mut self) {
        while let Some(p) = self.packets.pop_back() {
            self.bytes = self.bytes.saturating_sub(packet_size(&p));
            if key(&p) {
                self.gop_count = self.gop_count.saturating_sub(1);
                break;
            }
        }
        self.trailing_gop_bytes = 0;
        self.awaiting_keyframe = true;
    }

    fn push_gop_start(&mut self, packet: EncodedPacket, size: usize) {
        self.awaiting_keyframe = false;
        self.gop_count += 1;
        self.trailing_gop_bytes = size;
        self.bytes += size;
        self.packets.push_back(packet);
    }

    fn flush_boundary_audio(&mut self, t: u64) {
        if self.boundary_time != Some(t) {
            self.clear_boundary_audio();
            return;
        }
        while let Some(audio) = self.boundary_audio.pop_front() {
            let size = packet_size(&audio);
            self.boundary_bytes = self.boundary_bytes.saturating_sub(size);
            if self.trailing_gop_bytes.checked_add(size).is_some_and(|b| b <= self.max_bytes) {
                self.evict_for_budget(t, size);
                if self.awaiting_keyframe {
                    break;
                }
                self.bytes += size;
                self.trailing_gop_bytes += size;
                self.packets.push_back(audio);
            }
        }
        self.clear_boundary_audio();
    }

    pub fn push(&mut self, packet: EncodedPacket) -> Result<()> {
        let t = time(&packet);
        if self.last_time.is_some_and(|prev| t < prev) { return Err(StudioError::InvalidConfig("replay decode times must be ordered")); }
        self.last_time = Some(t);
        if self.boundary_time.is_some_and(|bt| bt < t) {
            self.clear_boundary_audio();
        }

        // Account for payload capacity and basic packet allocation overhead.
        let size = packet_size(&packet);
        let is_key = key(&packet);

        if self.awaiting_keyframe {
            if !is_key {
                if packet.stream != StreamId::Video {
                    self.push_boundary_audio(t, packet, size);
                }
                self.evict_expired(t);
                return Ok(());
            }
            if size > self.max_bytes {
                self.clear_boundary_audio();
                self.evict_expired(t);
                return Ok(());
            }
            self.evict_for_budget(t, size);
            self.push_gop_start(packet, size);
            self.flush_boundary_audio(t);
            return Ok(());
        }

        if is_key {
            if size > self.max_bytes {
                self.awaiting_keyframe = true;
                self.trailing_gop_bytes = 0;
                self.evict_expired(t);
                return Ok(());
            }
            self.evict_for_budget(t, size);
            self.push_gop_start(packet, size);
            return Ok(());
        }

        if self.trailing_gop_bytes.checked_add(size).is_none_or(|b| b > self.max_bytes) {
            self.discard_trailing_gop();
            self.evict_expired(t);
            return Ok(());
        }

        self.evict_for_budget(t, size);
        if self.awaiting_keyframe {
            if packet.stream != StreamId::Video {
                self.push_boundary_audio(t, packet, size);
            }
            return Ok(());
        }
        self.bytes += size;
        self.trailing_gop_bytes += size;
        self.packets.push_back(packet);
        Ok(())
    }
}
