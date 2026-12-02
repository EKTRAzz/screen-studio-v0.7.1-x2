//! Contracts only: concrete GPU/audio/encoder/muxer adapters arrive later.
use crate::{Result, StudioError};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureKind {
    WindowsGraphicsCapture,
    DxgiDuplication,
    GameCapture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncoderKind {
    Auto,
    MediaFoundation,
    Nvenc,
    Amf,
    QuickSync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Mp4,
    Mkv,
    Mov,
}

impl Container {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Mov => "mov",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTarget {
    Display { id: u64 },
    Window { id: u64 },
    Game { process_id: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Sdr8,
    Hdr10,
}

#[derive(Debug, Clone)]
pub struct RecordingConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub codec: Codec,
    pub encoder: EncoderKind,
    pub container: Container,
    pub color: ColorMode,
    pub target: CaptureTarget,
    pub output: PathBuf,
}

impl RecordingConfig {
    /// Checks structural constraints only; adapters must validate capabilities.
    pub fn validate(&self) -> Result<()> {
        if self.width == 0 || self.height == 0 || !self.width.is_multiple_of(2) || !self.height.is_multiple_of(2) {
            return Err(StudioError::InvalidConfig("dimensions must be positive and even"));
        }
        if !(1..=240).contains(&self.fps) || self.bitrate_kbps == 0 || self.bitrate_kbps.checked_mul(1_000).is_none() {
            return Err(StudioError::InvalidConfig("invalid FPS or bitrate"));
        }
        if self.color == ColorMode::Hdr10 && self.codec == Codec::H264 {
            return Err(StudioError::InvalidConfig("HDR10 requires HEVC or AV1 in this application"));
        }
        let raw_output = self.output.as_os_str().as_encoded_bytes();
        if self.output.file_name().is_none() || raw_output.ends_with(b"/") || raw_output.ends_with(b"\\") {
            return Err(StudioError::InvalidConfig("output path must name a file"));
        }
        let extension = self.output.extension().and_then(|value| value.to_str());
        if !extension.is_some_and(|value| value.eq_ignore_ascii_case(self.container.extension())) {
            return Err(StudioError::InvalidConfig("output extension must match container"));
        }
        Ok(())
    }
}

/// Time in nanoseconds relative to a shared monotonic session clock, not wall time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MediaTime(pub u64);

/// A native GPU surface is owned by the backend; no mandatory CPU readback.
pub struct VideoFrame<S> {
    pub surface: S,
    pub timestamp: MediaTime,
    pub width: u32,
    pub height: u32,
}

pub struct AudioBlock {
    pub timestamp: MediaTime,
    pub sample_rate: u32,
    pub channels: u16,
    pub interleaved: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSource {
    Desktop,
    Microphone,
    Process(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamId {
    Video,
    Audio(u16),
}

pub struct EncodedPacket {
    pub stream: StreamId,
    pub pts: MediaTime,
    pub dts: Option<MediaTime>,
    pub duration_ns: Option<u64>,
    pub keyframe: bool,
    pub data: Vec<u8>,
}

/// Implementations are owned by their worker thread. `None` means no frame yet.
pub trait VideoCapture {
    type Surface;
    fn start(&mut self, config: &RecordingConfig) -> Result<()>;
    fn next_frame(&mut self) -> Result<Option<VideoFrame<Self::Surface>>>;
    fn stop(&mut self) -> Result<()>;
}

pub trait AudioCapture {
    fn start(&mut self, source: AudioSource) -> Result<()>;
    fn next_block(&mut self) -> Result<Option<AudioBlock>>;
    fn stop(&mut self) -> Result<()>;
}

pub trait VideoEncoder<S> {
    fn start(&mut self, config: &RecordingConfig) -> Result<()>;
    fn encode(&mut self, frame: VideoFrame<S>) -> Result<Vec<EncodedPacket>>;
    fn drain(&mut self) -> Result<Vec<EncodedPacket>>;
}

/// Implementations must refuse unsafe overwrites and finalize successfully
/// before the application reports a saved recording.
pub trait MediaOutput {
    fn open(&mut self, config: &RecordingConfig) -> Result<()>;
    fn write(&mut self, packet: EncodedPacket) -> Result<()>;
    fn finalize(&mut self) -> Result<()>;
    fn abort(&mut self) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_config() -> RecordingConfig {
        RecordingConfig {
            width: 1920,
            height: 1080,
            fps: 60,
            bitrate_kbps: 15_000,
            codec: Codec::H264,
            encoder: EncoderKind::Auto,
            container: Container::Mp4,
            color: ColorMode::Sdr8,
            target: CaptureTarget::Display { id: 0 },
            output: PathBuf::from("captures/clip.MP4"),
        }
    }

    #[test]
    fn rejects_bitrate_bps_u32_overflow() {
        let mut cfg = valid_config();
        cfg.bitrate_kbps = u32::MAX / 1_000;
        assert!(cfg.validate().is_ok());
        cfg.bitrate_kbps += 1;
        assert_eq!(cfg.validate(), Err(StudioError::InvalidConfig("invalid FPS or bitrate")));
    }

    #[test]
    fn rejects_directory_like_and_empty_output_paths() {
        for bad in ["", ".", "..", "dir.mp4/", "dir.mp4\\", "dir/sub.mp4/", ".mp4"] {
            let mut cfg = valid_config();
            cfg.output = PathBuf::from(bad);
            assert!(cfg.validate().is_err(), "expected {bad:?} to be rejected");
        }
    }
}
