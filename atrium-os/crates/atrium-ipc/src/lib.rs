//! Shared typed IPC definitions, validation rules, and D-Bus constants for Atrium TVOS.

pub mod dbus;
pub mod error;
pub mod types;

pub use error::AtriumError;
pub use types::*;
