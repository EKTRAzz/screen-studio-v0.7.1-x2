//! Hardware discovery is not encoder capability verification.
use crate::{media::EncoderKind, Result, StudioError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vendor { Nvidia, Amd, Intel, Other }
impl Vendor {
    pub fn from_pci(id: u32) -> Self {
        match id { 0x10de => Self::Nvidia, 0x1002 => Self::Amd, 0x8086 => Self::Intel, _ => Self::Other }
    }
    pub fn candidate(self) -> Option<EncoderKind> {
        match self { Self::Nvidia => Some(EncoderKind::Nvenc), Self::Amd => Some(EncoderKind::Amf), Self::Intel => Some(EncoderKind::QuickSync), Self::Other => None }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapturePreference { Auto, Wgc, Dxgi }
impl CapturePreference {
    pub fn from_index(index: i32) -> Result<Self> {
        match index { 0 => Ok(Self::Auto), 1 => Ok(Self::Wgc), 2 => Ok(Self::Dxgi), _ => Err(StudioError::InvalidConfig("unknown capture option")) }
    }
    /// Auto chooses DXGI only when WGC is unavailable. Explicit selection never silently changes.
    pub fn resolve(self, wgc_supported: bool) -> Result<Self> {
        match (self, wgc_supported) {
            (Self::Auto, true) => Ok(Self::Wgc), (Self::Auto, false) => Ok(Self::Dxgi),
            (Self::Wgc, false) => Err(StudioError::BackendUnavailable("Windows Graphics Capture")),
            (other, _) => Ok(other),
        }
    }
}
/// A direct SDK must be registered only after its actual session and requested codec are verified.
pub fn choose_encoder(request: EncoderKind, verified: &[EncoderKind]) -> Result<EncoderKind> {
    if request != EncoderKind::Auto {
        return if verified.contains(&request) { Ok(request) } else { Err(StudioError::BackendUnavailable("requested encoder")) };
    }
    // Caller supplies verified adapters in preference order (e.g. capture-GPU first).
    verified.iter().copied().find(|e| matches!(e, EncoderKind::Nvenc | EncoderKind::Amf | EncoderKind::QuickSync))
        .or_else(|| verified.iter().copied().find(|e| *e == EncoderKind::MediaFoundation))
        .ok_or(StudioError::BackendUnavailable("no verified encoder"))
}
/// Pack top-down BGRA rows, including padded GPU mappings, into bottom-up BGRA for the raw Windows encoder.
pub fn pack_bottom_up_bgra(raw: &[u8], width: u32, height: u32, stride: usize, out: &mut Vec<u8>) -> Result<()> {
    let row = (width as usize).checked_mul(4).ok_or(StudioError::InvalidConfig("row overflow"))?;
    let h = height as usize;
    if row == 0 || h == 0 || stride < row { return Err(StudioError::InvalidConfig("invalid pixel geometry")); }
    let required = (h-1).checked_mul(stride).and_then(|n| n.checked_add(row)).ok_or(StudioError::InvalidConfig("frame overflow"))?;
    if raw.len() < required { return Err(StudioError::InvalidConfig("short pixel buffer")); }
    let size = row.checked_mul(h).ok_or(StudioError::InvalidConfig("frame overflow"))?;
    out.clear(); out.try_reserve(size).map_err(|e| StudioError::Backend(e.to_string()))?;
    for y in (0..h).rev() { let i = y*stride; out.extend_from_slice(&raw[i..i+row]); }
    Ok(())
}
