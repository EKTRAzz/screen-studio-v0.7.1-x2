use studio_core::audio::*;
use std::io::Cursor;
#[test] fn bypass() { let mut p=Processor::new(Effects::default()).unwrap(); assert_eq!(p.tick([0.3,-0.4]),[0.3,-0.4]); }
#[test] fn gain() { let mut p=Processor::new(Effects{gain_db:6.0,..Default::default()}).unwrap(); assert!((p.tick([0.25,0.25])[0]-0.4988).abs()<0.001); }
#[test] fn invalid_config() { assert!(Processor::new(Effects{gain_db:f32::NAN,..Default::default()}).is_err()); assert!(Processor::new(Effects{eq:Some(EqBand{hz:30000.0,q:1.0,gain_db:2.0}),..Default::default()}).is_err()); }
#[test] fn finite() { let mut p=Processor::new(Effects::default()).unwrap(); assert_eq!(p.tick([f32::NAN,f32::INFINITY]),[0.0,0.0]); }
#[test] fn gate_quiet() { let mut p=Processor::new(Effects{gate:true,..Default::default()}).unwrap(); for _ in 0..RATE {p.tick([0.001;2]);} assert!(p.tick([0.001;2])[0]<0.00001); }
#[test] fn compressor_reduces() { let mut p=Processor::new(Effects{compressor:true,..Default::default()}).unwrap(); for _ in 0..RATE { p.tick([0.8;2]); } assert!(p.tick([0.8;2])[0]<0.3); }
#[test] fn eq_boosts_center() { let mut p=Processor::new(Effects{eq:Some(EqBand{hz:1000.0,q:1.0,gain_db:6.0}),..Default::default()}).unwrap(); let mut peak=0.0_f32; for i in 0..RATE { let x=0.1*(std::f32::consts::TAU*i as f32/48.0).sin(); let y=p.tick([x,x])[0]; if i>RATE/2 {peak=peak.max(y.abs());} } assert!((peak-0.1995).abs()<0.005); }
#[test] fn linked_limit() { let y=limit_stereo([2.0,-1.0],0.9); assert!((y[0]-0.9).abs()<1e-6 && (y[1]+0.45).abs()<1e-6); }
#[test] fn wav_header() { let mut w=WavWriter::new(Cursor::new(Vec::new())).unwrap(); w.write_pcm(&[0;8]).unwrap(); let b=w.finish().unwrap().into_inner(); assert_eq!(b.len(),88); assert_eq!(&b[0..4],b"RIFF"); assert_eq!(&b[4..8],&80u32.to_le_bytes()); assert_eq!(&b[60..64],&48000u32.to_le_bytes()); assert_eq!(&b[76..80],&8u32.to_le_bytes()); }
#[test] fn rejects_unaligned_wav() { let mut w=WavWriter::new(Cursor::new(Vec::new())).unwrap(); assert!(w.write_pcm(&[0;3]).is_err()); }

#[test] fn queue_drops_stale_not_recent() {
    let mut q = (0..10).map(|v| [v as f32;2]).collect();
    let mut out = [[0.0;2];3];
    assert_eq!(drain_audio(&mut q,&mut out,2),(5,0));
    assert_eq!(out,[[5.0;2],[6.0;2],[7.0;2]]);
    assert_eq!(q.len(),2);
}
#[test] fn queue_reports_silence() {
    let mut q = std::collections::VecDeque::from([[1.0;2]]);
    let mut out = [[9.0;2];3];
    assert_eq!(drain_audio(&mut q,&mut out,2),(0,2));
    assert_eq!(out,[[1.0;2],[0.0;2],[0.0;2]]);
}

#[test]
fn limit_stereo_guards_invalid_ceilings() {
    assert_eq!(limit_stereo([0.5, -0.25], -1.0), [0.0, 0.0]);
    assert_eq!(limit_stereo([0.5, -0.25], 0.0), [0.0, 0.0]);
    assert_eq!(limit_stereo([0.0, 0.0], 0.0), [0.0, 0.0]);
    assert_eq!(limit_stereo([0.5, -0.25], f32::NAN), [0.0, 0.0]);
    assert_eq!(limit_stereo([0.5, -0.25], f32::INFINITY), [0.0, 0.0]);
}

struct SparseWav {
    header: [u8; 80],
    first_pcm: [u8; 4],
    pos: u64,
    len: u64,
    flushed: bool,
}

impl Default for SparseWav {
    fn default() -> Self {
        Self {
            header: [0u8; 80],
            first_pcm: [0u8; 4],
            pos: 0,
            len: 0,
            flushed: false,
        }
    }
}

impl std::io::Write for SparseWav {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        for (i, &b) in buf.iter().enumerate() {
            let offset = self.pos + i as u64;
            if offset < 80 {
                self.header[offset as usize] = b;
            } else if (80..84).contains(&offset) {
                self.first_pcm[(offset - 80) as usize] = b;
            } else {
                break;
            }
        }
        self.pos += buf.len() as u64;
        self.len = self.len.max(self.pos);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.flushed = true;
        Ok(())
    }
}

impl std::io::Seek for SparseWav {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        let next = match pos {
            std::io::SeekFrom::Start(n) => Some(n),
            std::io::SeekFrom::End(n) => self.len.checked_add_signed(n),
            std::io::SeekFrom::Current(n) => self.pos.checked_add_signed(n),
        }
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "seek overflow"))?;
        self.pos = next;
        Ok(self.pos)
    }
}

#[test]
fn wav_writer_finish_promotes_large_stream_to_rf64() {
    let mut writer = WavWriter::new(SparseWav::default()).unwrap();
    let chunk = vec![0u8; 1 << 20]; // 1 MiB
    let mut first = vec![0x11, 0x22, 0x33, 0x44];
    first.resize(1 << 20, 0);
    writer.write_pcm(&first).unwrap();
    for _ in 1..4095 {
        writer.write_pcm(&chunk).unwrap();
    }
    // 4095 MiB + 1_048_500 bytes = 4_294_967_220 bytes (largest 4-byte-aligned RIFF payload)
    writer.write_pcm(&chunk[..1_048_500]).unwrap();
    // Crossing into RF64 by writing 4 more bytes (4_294_967_224 total)
    writer.write_pcm(&[0x55, 0x66, 0x77, 0x88]).unwrap();

    let out = writer.finish().unwrap();
    let expected_size = 4_294_967_224u64;
    assert!(out.flushed);
    assert_eq!(out.len, 80 + expected_size);
    assert_eq!(out.pos, 80 + expected_size);
    assert_eq!(out.first_pcm, [0x11, 0x22, 0x33, 0x44]);
    assert_eq!(&out.header[0..4], b"RF64");
    assert_eq!(&out.header[4..8], &u32::MAX.to_le_bytes());
    assert_eq!(&out.header[8..12], b"WAVE");
    assert_eq!(&out.header[12..16], b"ds64");
    assert_eq!(&out.header[16..20], &28u32.to_le_bytes());
    assert_eq!(&out.header[20..28], &(expected_size + 72).to_le_bytes());
    assert_eq!(&out.header[28..36], &expected_size.to_le_bytes());
    assert_eq!(&out.header[36..44], &(expected_size / 4).to_le_bytes());
    assert_eq!(&out.header[44..48], &0u32.to_le_bytes());
    assert_eq!(&out.header[72..76], b"data");
    assert_eq!(&out.header[76..80], &u32::MAX.to_le_bytes());
}
