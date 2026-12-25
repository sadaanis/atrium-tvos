//! Software LAN TV Control (`TvControlBackend` trait) & DDC/CI monitor control.

pub mod backend;
pub mod discovery;
pub mod drivers;

pub use backend::{DiscoveredTv, TvControlBackend, TvProtocol, build_wol_magic_packet};
