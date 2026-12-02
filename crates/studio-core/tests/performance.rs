use studio_core::performance::{Governor, Mode, Profile};
use std::time::Duration;
#[test]
fn sustained_pressure_sheds_preview() {
    let mut g = Governor::default();
    for _ in 0..8 { g.observe(Duration::from_millis(16), 60); }
    assert_eq!(g.effective(Mode::Auto,false), Profile::Eco);
}
#[test]
fn recovery_is_deliberately_slower() {
    let mut g = Governor::default();
    for _ in 0..8 { g.observe(Duration::from_millis(16),60); }
    for _ in 0..119 { g.observe(Duration::from_millis(1),60); }
    assert_eq!(g.effective(Mode::Auto,false), Profile::Eco);
    g.observe(Duration::from_millis(1),60);
    assert_eq!(g.effective(Mode::Auto,false), Profile::Balanced);
}
#[test]
fn hidden_window_overrides_manual_profile() {
    let g = Governor::default();
    assert_eq!(g.effective(Mode::High,true), Profile::Off);
    assert_eq!(g.effective(Mode::High,false), Profile::High);
    assert_eq!(g.effective(Mode::Off,false).preview(), None);
}
#[test]
fn one_slow_frame_does_not_throttle() {
    let mut g = Governor::default();
    g.observe(Duration::from_secs(1),60);
    g.observe(Duration::from_millis(1),60);
    assert_eq!(g.effective(Mode::Auto,false), Profile::Balanced);
}
#[test]
fn lower_profiles_limit_width_and_refresh() {
    let (fast,w1)=Profile::High.preview().unwrap();
    let (slow,w2)=Profile::Eco.preview().unwrap();
    assert!(fast < slow && w1 > w2);
}
#[test]
fn invalid_mode_defaults_to_auto() { assert_eq!(Mode::from_index(-1),Mode::Auto); }
