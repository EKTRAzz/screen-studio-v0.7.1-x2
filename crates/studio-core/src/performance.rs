//! Preview-only load shedding. Never modifies recording configuration.
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Auto, High, Balanced, Eco, Off }
impl Mode {
    pub fn from_index(index: i32) -> Self {
        match index { 1 => Self::High, 2 => Self::Balanced, 3 => Self::Eco, 4 => Self::Off, _ => Self::Auto }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile { High, Balanced, Eco, Off }
impl Profile {
    pub fn preview(self) -> Option<(Duration, u32)> {
        match self {
            Self::High => Some((Duration::from_millis(100), 960)),
            Self::Balanced => Some((Duration::from_millis(200), 640)),
            Self::Eco => Some((Duration::from_millis(500), 320)),
            Self::Off => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self { Self::High => "High · up to 10 FPS", Self::Balanced => "Balanced · up to 5 FPS", Self::Eco => "Eco · up to 2 FPS", Self::Off => "Preview off" }
    }
}
#[derive(Debug)]
pub struct Governor { profile: Profile, hot: u16, cool: u16 }
impl Default for Governor {
    fn default() -> Self { Self { profile: Profile::Balanced, hot: 0, cool: 0 } }
}
impl Governor {
    /// Sheds preview work after repeated expensive frame callbacks. This is a
    /// workload proxy, not GPU utilization or a guarantee of encoder throughput.
    pub fn observe(&mut self, work: Duration, fps: u32) {
        let budget = 1.0 / f64::from(fps.max(1));
        let load = work.as_secs_f64() / budget;
        if load >= 0.8 { self.hot = self.hot.saturating_add(1); self.cool = 0; }
        else if load <= 0.35 { self.cool = self.cool.saturating_add(1); self.hot = 0; }
        else { self.hot = 0; self.cool = 0; }
        if self.hot >= 8 {
            self.profile = match self.profile { Profile::High => Profile::Balanced, _ => Profile::Eco };
            self.hot = 0;
        } else if self.cool >= 120 {
            self.profile = match self.profile { Profile::Eco => Profile::Balanced, _ => Profile::High };
            self.cool = 0;
        }
    }
    pub fn effective(&self, mode: Mode, hidden: bool) -> Profile {
        if hidden { return Profile::Off; }
        match mode { Mode::Auto => self.profile, Mode::High => Profile::High, Mode::Balanced => Profile::Balanced, Mode::Eco => Profile::Eco, Mode::Off => Profile::Off }
    }
}
