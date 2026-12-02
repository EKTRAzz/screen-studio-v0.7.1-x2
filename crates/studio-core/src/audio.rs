//! Dependency-free stereo audio DSP; processing is stateful across blocks.
use std::io::{self, Seek, SeekFrom, Write};
use crate::{Result, StudioError};

pub const RATE: u32 = 48_000;
pub fn db_gain(db: f32) -> f32 { 10.0_f32.powf(db / 20.0) }
pub fn peak_db(peak: f32) -> f32 { 20.0 * peak.max(1e-6).log10() }
fn finite(v: f32) -> f32 { if v.is_finite() { v } else { 0.0 } }
fn coeff(ms: f32) -> f32 { (-1.0 / (ms * 0.001 * RATE as f32)).exp() }

#[derive(Clone, Copy, Debug)]
pub struct EqBand { pub hz: f32, pub q: f32, pub gain_db: f32 }
#[derive(Clone, Copy, Debug, Default)]
pub struct Effects {
    pub gain_db: f32,
    pub gate: bool,
    pub eq: Option<EqBand>,
    pub compressor: bool,
    pub limiter: bool,
}
#[derive(Clone, Copy, Debug, Default)]
struct Biquad { b: [f32; 3], a: [f32; 2], z: [[f32; 2]; 2] }
impl Biquad {
    fn new(e: EqBand) -> Result<Self> {
        if !(20.0..=20_000.0).contains(&e.hz) || !(0.2..=10.0).contains(&e.q) || !(-18.0..=18.0).contains(&e.gain_db) {
            return Err(StudioError::InvalidConfig("EQ frequency, Q or gain out of range"));
        }
        let a = 10.0_f32.powf(e.gain_db / 40.0);
        let w = std::f32::consts::TAU * e.hz / RATE as f32;
        let alpha = w.sin() / (2.0 * e.q); let c = -2.0 * w.cos(); let d = 1.0 + alpha / a;
        Ok(Self { b: [(1.0+alpha*a)/d,c/d,(1.0-alpha*a)/d], a: [c/d,(1.0-alpha/a)/d], z: [[0.0;2];2] })
    }
    fn tick(&mut self, i: usize, x: f32) -> f32 {
        let y = self.b[0]*x + self.z[i][0];
        self.z[i][0] = self.b[1]*x - self.a[0]*y + self.z[i][1];
        self.z[i][1] = self.b[2]*x - self.a[1]*y;
        if !y.is_finite() { self.z[i] = [0.0;2]; 0.0 } else { y }
    }
}
pub struct Processor {
    cfg: Effects, eq: Option<Biquad>, gain: f32, gate_gain: f32, envelope: f32,
    gate_threshold: f32, limit: f32, attack: f32, release: f32, gate_attack: f32, gate_release: f32,
}
impl Processor {
    pub fn new(cfg: Effects) -> Result<Self> {
        if !(-60.0..=24.0).contains(&cfg.gain_db) { return Err(StudioError::InvalidConfig("audio gain out of range")); }
        Ok(Self { cfg, eq: cfg.eq.map(Biquad::new).transpose()?, gain: db_gain(cfg.gain_db), gate_gain: 1.0, envelope: 0.0,
            gate_threshold: db_gain(-45.0), limit: db_gain(-1.0), attack: coeff(8.0), release: coeff(120.0), gate_attack: coeff(5.0), gate_release: coeff(80.0) })
    }
    pub fn tick(&mut self, mut frame: [f32;2]) -> [f32;2] {
        frame = frame.map(finite);
        if self.cfg.gate {
            let target = if frame[0].abs().max(frame[1].abs()) >= self.gate_threshold { 1.0 } else { 0.0 };
            let c = if target > self.gate_gain { self.gate_attack } else { self.gate_release };
            self.gate_gain = target + c * (self.gate_gain-target);
            frame = frame.map(|x| x*self.gate_gain);
        }
        if let Some(eq) = &mut self.eq { for (i,x) in frame.iter_mut().enumerate() { *x = eq.tick(i,*x); } }
        frame = frame.map(|x| x*self.gain);
        if self.cfg.compressor {
            let peak = frame[0].abs().max(frame[1].abs());
            let c = if peak > self.envelope { self.attack } else { self.release };
            self.envelope = peak + c * (self.envelope-peak);
            let reduction_db = (peak_db(self.envelope) + 18.0).max(0.0) * -0.75; // -18 dB, 4:1
            let g = db_gain(reduction_db); frame = frame.map(|x| x*g);
        }
        if self.cfg.limiter { frame = limit_stereo(frame, self.limit); }
        frame.map(finite)
    }
}
/// Linked sample-peak limiter, not a look-ahead or true-peak limiter.
pub fn limit_stereo(frame: [f32;2], ceiling: f32) -> [f32;2] {
    if !ceiling.is_finite() || ceiling <= 0.0 {
        return [0.0; 2];
    }
    let frame = frame.map(finite);
    let peak = frame[0].abs().max(frame[1].abs());
    if peak > ceiling { frame.map(|v| v * (ceiling / peak)) } else { frame }
}
pub fn append_pcm16(bytes: &mut Vec<u8>, frame: [f32;2]) {
    for x in frame { bytes.extend_from_slice(&((finite(x).clamp(-1.0,1.0)*32767.0).round() as i16).to_le_bytes()); }
}

/// WAV with a reserved ds64 slot. Finalization promotes large files to RF64.
/// The 80-byte header leaves the PCM payload at a constant offset.
const WAV_HEADER: u64 = 80;
fn wav_header(size: u64) -> io::Result<[u8; WAV_HEADER as usize]> {
    if !size.is_multiple_of(4) { return Err(io::Error::new(io::ErrorKind::InvalidData, "Unaligned stereo PCM")); }
    let riff = size.checked_add(WAV_HEADER - 8).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "RF64 size overflow"))?;
    let large = riff >= u32::MAX as u64;
    let mut h = [0u8; WAV_HEADER as usize];
    h[0..4].copy_from_slice(if large { b"RF64" } else { b"RIFF" });
    h[4..8].copy_from_slice(&(if large { u32::MAX } else { riff as u32 }).to_le_bytes());
    h[8..12].copy_from_slice(b"WAVE");
    h[12..16].copy_from_slice(if large { b"ds64" } else { b"JUNK" });
    h[16..20].copy_from_slice(&28u32.to_le_bytes());
    if large {
        h[20..28].copy_from_slice(&riff.to_le_bytes());
        h[28..36].copy_from_slice(&size.to_le_bytes());
        h[36..44].copy_from_slice(&(size / 4).to_le_bytes());
    }
    h[48..52].copy_from_slice(b"fmt ");
    h[52..56].copy_from_slice(&16u32.to_le_bytes());
    h[56..58].copy_from_slice(&1u16.to_le_bytes());
    h[58..60].copy_from_slice(&2u16.to_le_bytes());
    h[60..64].copy_from_slice(&RATE.to_le_bytes());
    h[64..68].copy_from_slice(&(RATE * 4).to_le_bytes());
    h[68..70].copy_from_slice(&4u16.to_le_bytes());
    h[70..72].copy_from_slice(&16u16.to_le_bytes());
    h[72..76].copy_from_slice(b"data");
    h[76..80].copy_from_slice(&(if large { u32::MAX } else { size as u32 }).to_le_bytes());
    Ok(h)
}
pub struct WavWriter<W: Write + Seek> { writer: W, size: u64 }
impl<W: Write + Seek> WavWriter<W> {
    pub fn new(mut writer: W) -> io::Result<Self> {
        writer.write_all(&wav_header(0)?)?;
        Ok(Self { writer, size: 0 })
    }
    pub fn write_pcm(&mut self, bytes: &[u8]) -> io::Result<()> {
        let next = self.size.checked_add(bytes.len() as u64).filter(|n| *n <= u64::MAX - WAV_HEADER && bytes.len().is_multiple_of(4)).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData,"RF64 size or invalid stereo frame size"))?;
        self.writer.write_all(bytes)?; self.size = next; Ok(())
    }
    pub fn finish(mut self) -> io::Result<W> {
        self.writer.seek(SeekFrom::Start(0))?;
        self.writer.write_all(&wav_header(self.size)?)?;
        self.writer.seek(SeekFrom::End(0))?; self.writer.flush()?; Ok(self.writer)
    }
}

/// Bounded-latency queue draining, not a sample-clock resampler.
/// Returns (stale frames discarded, missing frames replaced by silence).
pub fn drain_audio(queue: &mut std::collections::VecDeque<[f32;2]>, output: &mut [[f32;2]], max_backlog: usize) -> (usize, usize) {
    let stale = queue.len().saturating_sub(output.len().saturating_add(max_backlog));
    queue.drain(..stale);
    let mut missing = 0;
    for frame in output {
        *frame = queue.pop_front().unwrap_or_else(|| { missing += 1; [0.0;2] });
    }
    (stale, missing)
}

#[cfg(test)]
mod container_tests {
    use super::*;
    #[test] fn rf64_eight_hours_header() {
        let size = 8u64 * 3600 * RATE as u64 * 4;
        let h = wav_header(size).unwrap();
        assert_eq!(&h[..4], b"RF64");
        assert_eq!(&h[4..8], &u32::MAX.to_le_bytes());
        assert_eq!(&h[12..16], b"ds64");
        assert_eq!(&h[20..28], &(size+72).to_le_bytes());
        assert_eq!(&h[28..36], &size.to_le_bytes());
        assert_eq!(&h[36..44], &(size/4).to_le_bytes());
        assert_eq!(&h[76..80], &u32::MAX.to_le_bytes());
    }
    #[test] fn riff_boundary() {
        let size = (u32::MAX as u64 - 72) & !3;
        assert_eq!(&wav_header(size).unwrap()[..4], b"RIFF");
        assert_eq!(&wav_header(size+4).unwrap()[..4], b"RF64");
        assert!(wav_header(3).is_err());
    }
}
