//! Strongly typed error definitions shared across Atrium TVOS IPC boundaries.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum AtriumError {
    #[error("forbidden OS login provider '{0}': Steam and Epic are never OS login providers")]
    ForbiddenLoginProvider(String),

    #[error("invalid sharpness value {0}: must be in 0..=100")]
    InvalidSharpness(u8),

    #[error("invalid username '{0}': must be lowercase ASCII [a-z][a-z0-9_-]{{0,31}}")]
    InvalidUsername(String),

    #[error("invalid controller PIN token '{0}'")]
    InvalidPinToken(String),

    #[error("controller PIN must contain exactly 4 buttons, got {0}")]
    InvalidPinLength(usize),

    #[error("unauthorized caller (uid {uid}): {reason}")]
    Unauthorized { uid: u32, reason: String },

    #[error("feature '{0}' is unavailable on this hardware: {1}")]
    UnsupportedHardware(String, String),

    #[error("anti-cheat blocked operation: {0}")]
    AntiCheatBlocked(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("system operation failed: {0}")]
    System(String),
}
