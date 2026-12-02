//! Platform-independent recording contracts and session lifecycle.
#![forbid(unsafe_code)]

pub mod media;
pub mod audio;
pub mod advanced;
pub mod hardware;
pub mod session;

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioError {
    InvalidConfig(&'static str),
    InvalidTransition,
    StaleSession,
    SessionIdsExhausted,
    BackendUnavailable(&'static str),
    Backend(String),
}

impl fmt::Display for StudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(message) => write!(f, "invalid configuration: {message}"),
            Self::InvalidTransition => write!(f, "invalid recording state transition"),
            Self::StaleSession => write!(f, "event belongs to a different recording session"),
            Self::SessionIdsExhausted => write!(f, "recording session IDs exhausted"),
            Self::BackendUnavailable(name) => write!(f, "backend unavailable: {name}"),
            Self::Backend(message) => write!(f, "backend error: {message}"),
        }
    }
}

impl std::error::Error for StudioError {}
pub type Result<T> = std::result::Result<T, StudioError>;

pub mod performance;
