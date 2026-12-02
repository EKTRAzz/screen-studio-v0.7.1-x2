//! UI-independent session state. Engine acknowledgements drive transitions.
use crate::{media::RecordingConfig, Result, StudioError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Idle,
    Starting(SessionId),
    Recording(SessionId),
    Stopping(SessionId),
    Failed(SessionId, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    Started(SessionId),
    Finalized(SessionId),
    Failed(SessionId, String),
}

#[derive(Debug, Clone)]
pub struct Controller {
    state: State,
    next_id: u64,
}

impl Default for Controller {
    fn default() -> Self {
        Self { state: State::Idle, next_id: 1 }
    }
}

impl Controller {
    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn request_start(&mut self, config: &RecordingConfig) -> Result<SessionId> {
        if !matches!(&self.state, State::Idle) {
            return Err(StudioError::InvalidTransition);
        }
        config.validate()?;
        let id = SessionId(self.next_id);
        self.next_id = self.next_id.checked_add(1).ok_or(StudioError::SessionIdsExhausted)?;
        self.state = State::Starting(id);
        Ok(id)
    }

    pub fn request_stop(&mut self) -> Result<SessionId> {
        match &self.state {
            State::Recording(id) => {
                let id = *id;
                self.state = State::Stopping(id);
                Ok(id)
            }
            _ => Err(StudioError::InvalidTransition),
        }
    }

    pub fn on_engine_event(&mut self, event: EngineEvent) -> Result<()> {
        let active = match &self.state {
            State::Starting(id) | State::Recording(id) | State::Stopping(id) => *id,
            _ => return Err(StudioError::StaleSession),
        };
        let event_id = match &event {
            EngineEvent::Started(id) | EngineEvent::Finalized(id) | EngineEvent::Failed(id, _) => *id,
        };
        if active != event_id {
            return Err(StudioError::StaleSession);
        }
        self.state = match (&self.state, event) {
            (State::Starting(_), EngineEvent::Started(id)) => State::Recording(id),
            (State::Stopping(_), EngineEvent::Finalized(_)) => State::Idle,
            (_, EngineEvent::Failed(id, message)) => State::Failed(id, message),
            _ => return Err(StudioError::InvalidTransition),
        };
        Ok(())
    }

    /// Caller must ensure failed backend resources have been cleaned up first.
    pub fn reset_after_cleanup(&mut self) -> Result<()> {
        if !matches!(&self.state, State::Failed(_, _)) {
            return Err(StudioError::InvalidTransition);
        }
        self.state = State::Idle;
        Ok(())
    }
}
