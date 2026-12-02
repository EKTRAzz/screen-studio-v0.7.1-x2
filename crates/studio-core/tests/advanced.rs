use studio_core::{advanced::{ReplayBuffer, VideoOptions, validate_native}, media::{Codec, ColorMode, Container, EncodedPacket, MediaTime, StreamId}};
fn packet(t:u64, stream:StreamId, keyframe:bool) -> EncodedPacket { EncodedPacket { stream, pts:MediaTime(t), dts:None, duration_ns:None, keyframe, data:vec![1; 64] } }
#[test] fn video_choices() { let x=VideoOptions::from_ui(1,2,50).unwrap(); assert_eq!(x.codec,Codec::Hevc); assert_eq!(x.fps,120); assert_eq!(x.bitrate_bps,50_000_000); }
#[test] fn invalid_choices() { assert!(VideoOptions::from_ui(2,1,15).is_err()); assert!(VideoOptions::from_ui(0,3,15).is_err()); assert!(VideoOptions::from_ui(0,1,201).is_err()); }
#[test] fn native_refuses_unimplemented() { assert!(validate_native(Codec::H264,ColorMode::Sdr8,Container::Mp4,false).is_ok()); assert!(validate_native(Codec::Av1,ColorMode::Sdr8,Container::Mp4,false).is_err()); assert!(validate_native(Codec::Hevc,ColorMode::Hdr10,Container::Mp4,false).is_err()); assert!(validate_native(Codec::Hevc,ColorMode::Sdr8,Container::Mkv,false).is_err()); assert!(validate_native(Codec::H264,ColorMode::Sdr8,Container::Mp4,true).is_err()); }
#[test] fn starts_at_video_keyframe() { let mut r=ReplayBuffer::new(4096,100).unwrap(); r.push(packet(0,StreamId::Audio(0),true)).unwrap(); r.push(packet(1,StreamId::Video,false)).unwrap(); assert_eq!(r.packets().count(),0); r.push(packet(2,StreamId::Video,true)).unwrap(); r.push(packet(3,StreamId::Audio(0),false)).unwrap(); assert_eq!(r.packets().count(),2); }
#[test] fn time_eviction_keeps_gop() { let mut r=ReplayBuffer::new(4096,10).unwrap(); for (t,k) in [(0,true),(2,false),(8,true),(12,false)] { r.push(packet(t,StreamId::Video,k)).unwrap(); } assert_eq!(r.packets().next().unwrap().pts.0,8); }
#[test] fn oversized_gop_discards_until_key() { let budget=64+std::mem::size_of::<EncodedPacket>(); let mut r=ReplayBuffer::new(budget,100).unwrap(); r.push(packet(0,StreamId::Video,true)).unwrap(); r.push(packet(1,StreamId::Video,false)).unwrap(); assert_eq!(r.bytes(),0); r.push(packet(2,StreamId::Video,false)).unwrap(); assert_eq!(r.bytes(),0); r.push(packet(3,StreamId::Video,true)).unwrap(); assert!(r.bytes()<=budget); }
#[test] fn rejects_out_of_order_and_clear_resets() { let mut r=ReplayBuffer::new(4096,10).unwrap(); r.push(packet(5,StreamId::Video,true)).unwrap(); assert!(r.push(packet(4,StreamId::Video,true)).is_err()); r.clear(); r.push(packet(1,StreamId::Video,true)).unwrap(); assert_eq!(r.packets().count(),1); }

fn packet_with_size(t: u64, dts: Option<u64>, stream: StreamId, keyframe: bool, payload_len: usize) -> EncodedPacket {
    EncodedPacket {
        stream,
        pts: MediaTime(t),
        dts: dts.map(MediaTime),
        duration_ns: None,
        keyframe,
        data: vec![1; payload_len],
    }
}

#[test]
fn oversized_packet_preserves_prior_valid_gops() {
    let unit = 64 + std::mem::size_of::<EncodedPacket>();
    let mut r = ReplayBuffer::new(unit * 4, 100).unwrap();
    r.push(packet(0, StreamId::Video, true)).unwrap();
    r.push(packet(1, StreamId::Video, false)).unwrap();
    assert_eq!(r.bytes(), unit * 2);

    // Single oversized keyframe must not wipe GOP1, and trailing P-frames must wait for a valid keyframe.
    r.push(packet_with_size(2, None, StreamId::Video, true, unit * 5)).unwrap();
    r.push(packet(3, StreamId::Video, false)).unwrap();
    let kept: Vec<u64> = r.packets().map(|p| p.pts.0).collect();
    assert_eq!(kept, vec![0, 1]);
    assert_eq!(r.bytes(), unit * 2);

    // Next valid keyframe resumes buffering alongside GOP1.
    r.push(packet(4, StreamId::Video, true)).unwrap();
    let kept: Vec<u64> = r.packets().map(|p| p.pts.0).collect();
    assert_eq!(kept, vec![0, 1, 4]);
}

#[test]
fn oversized_multipacket_gop_preserves_prior_valid_gops() {
    let unit = 64 + std::mem::size_of::<EncodedPacket>();
    let mut r = ReplayBuffer::new(unit * 3, 100).unwrap();
    r.push(packet(0, StreamId::Video, true)).unwrap();
    // GOP2 fits on its first two packets, then overflows on the third packet (whose individual size <= max_bytes).
    r.push(packet(1, StreamId::Video, true)).unwrap();
    r.push(packet(2, StreamId::Video, false)).unwrap();
    r.push(packet_with_size(3, None, StreamId::Video, false, 64 + unit)).unwrap();
    r.push(packet(4, StreamId::Video, false)).unwrap();

    let kept: Vec<u64> = r.packets().map(|p| p.pts.0).collect();
    assert_eq!(kept, vec![0]);
    assert_eq!(r.bytes(), unit);

    r.push(packet(5, StreamId::Video, true)).unwrap();
    let kept: Vec<u64> = r.packets().map(|p| p.pts.0).collect();
    assert_eq!(kept, vec![0, 5]);
}

#[test]
fn dts_decode_ordering_allows_reordered_pts() {
    let mut r = ReplayBuffer::new(4096, 100).unwrap();
    r.push(packet_with_size(0, Some(0), StreamId::Video, true, 64)).unwrap();
    // B-frame pyramid: PTS=30 decoded at DTS=10, PTS=10 decoded at DTS=20, PTS=20 decoded at DTS=30.
    r.push(packet_with_size(30, Some(10), StreamId::Video, false, 64)).unwrap();
    r.push(packet_with_size(10, Some(20), StreamId::Video, false, 64)).unwrap();
    r.push(packet_with_size(20, Some(30), StreamId::Video, false, 64)).unwrap();
    let pts: Vec<u64> = r.packets().map(|p| p.pts.0).collect();
    assert_eq!(pts, vec![0, 30, 10, 20]);

    // Decreasing DTS is still rejected.
    assert!(r.push(packet_with_size(40, Some(25), StreamId::Video, false, 64)).is_err());
}

#[test]
fn byte_budget_evicts_oldest_gop_and_keeps_newer_gop() {
    let unit = 64 + std::mem::size_of::<EncodedPacket>();
    let mut r = ReplayBuffer::new(unit * 3, 1000).unwrap();
    r.push(packet(0, StreamId::Video, true)).unwrap();
    r.push(packet(1, StreamId::Video, false)).unwrap();
    r.push(packet(2, StreamId::Video, true)).unwrap();
    r.push(packet(3, StreamId::Video, false)).unwrap();

    let kept: Vec<u64> = r.packets().map(|p| p.pts.0).collect();
    assert_eq!(kept, vec![2, 3]);
    assert_eq!(r.bytes(), unit * 2);
}

#[test]
fn preserves_keyframe_boundary_audio_across_wait_and_eviction() {
    let mut r = ReplayBuffer::new(4096, 10).unwrap();
    // Audio arriving at the exact keyframe timestamp while awaiting first keyframe is retained with that keyframe.
    r.push(packet(0, StreamId::Audio(0), false)).unwrap();
    r.push(packet(2, StreamId::Audio(0), false)).unwrap();
    r.push(packet(2, StreamId::Video, true)).unwrap();
    r.push(packet(4, StreamId::Video, false)).unwrap();
    // Audio arriving at t=8 immediately before keyframe at t=8, then GOP1 evicted at t=13.
    r.push(packet(8, StreamId::Audio(0), false)).unwrap();
    r.push(packet(8, StreamId::Video, true)).unwrap();
    r.push(packet(13, StreamId::Video, false)).unwrap();

    let kept: Vec<(StreamId, u64)> = r.packets().map(|p| (p.stream, p.pts.0)).collect();
    assert_eq!(
        kept,
        vec![
            (StreamId::Video, 8),
            (StreamId::Audio(0), 8),
            (StreamId::Video, 13),
        ]
    );
}
