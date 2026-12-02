use studio_core::{
    media::{CaptureTarget, Codec, ColorMode, Container, EncoderKind, RecordingConfig},
    session::{Controller, EngineEvent, SessionId, State},
    StudioError,
};

fn config() -> RecordingConfig {
    RecordingConfig {
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 12000,
        codec: Codec::H264,
        encoder: EncoderKind::Auto,
        container: Container::Mkv,
        color: ColorMode::Sdr8,
        target: CaptureTarget::Display { id: 1 },
        output: "recording.mkv".into(),
    }
}

#[test]
fn full_lifecycle_requires_backend_acknowledgements() {
    let mut c = Controller::default();
    let id = c.request_start(&config()).unwrap();
    assert_eq!(c.state(), &State::Starting(id));
    c.on_engine_event(EngineEvent::Started(id)).unwrap();
    assert_eq!(c.state(), &State::Recording(id));
    c.request_stop().unwrap();
    assert_eq!(c.state(), &State::Stopping(id));
    c.on_engine_event(EngineEvent::Finalized(id)).unwrap();
    assert_eq!(c.state(), &State::Idle);
}

#[test]
fn duplicate_start_rejected() {
    let mut c = Controller::default();
    c.request_start(&config()).unwrap();
    assert_eq!(c.request_start(&config()), Err(StudioError::InvalidTransition));
}

#[test]
fn stop_before_started_rejected() {
    let mut c = Controller::default();
    c.request_start(&config()).unwrap();
    assert_eq!(c.request_stop(), Err(StudioError::InvalidTransition));
}

#[test]
fn stale_events_do_not_change_state() {
    let mut c = Controller::default();
    let id = c.request_start(&config()).unwrap();
    assert_eq!(c.on_engine_event(EngineEvent::Started(SessionId(id.0 + 1))), Err(StudioError::StaleSession));
    assert_eq!(c.state(), &State::Starting(id));
}

#[test]
fn premature_finalization_rejected() {
    let mut c = Controller::default();
    let id = c.request_start(&config()).unwrap();
    c.on_engine_event(EngineEvent::Started(id)).unwrap();
    assert_eq!(c.on_engine_event(EngineEvent::Finalized(id)), Err(StudioError::InvalidTransition));
    assert_eq!(c.state(), &State::Recording(id));
}

#[test]
fn backend_failure_requires_cleanup_before_retry() {
    let mut c = Controller::default();
    let id = c.request_start(&config()).unwrap();
    c.on_engine_event(EngineEvent::Failed(id, "device lost".into())).unwrap();
    assert!(matches!(c.state(), State::Failed(_, _)));
    assert!(c.request_start(&config()).is_err());
    c.reset_after_cleanup().unwrap();
    assert_ne!(c.request_start(&config()).unwrap(), id);
}

#[test]
fn invalid_dimensions_leave_controller_idle() {
    let mut c = Controller::default();
    let mut cfg = config();
    cfg.width = 1919;
    assert!(c.request_start(&cfg).is_err());
    assert_eq!(c.state(), &State::Idle);
}

#[test]
fn incompatible_hdr_and_output_extension_rejected() {
    let mut cfg = config();
    cfg.color = ColorMode::Hdr10;
    assert!(cfg.validate().is_err());
    cfg.color = ColorMode::Sdr8;
    cfg.output = "recording.mp4".into();
    assert!(cfg.validate().is_err());
}
