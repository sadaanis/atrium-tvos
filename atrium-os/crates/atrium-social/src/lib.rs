//! V1 Decentralized Social Stack (`nostr-sdk` NIP-17 + `iroh` 1.0 Opus P2P Party Voice).
//!
//! Explicitly deferred to V2 (out of V1 scope per Spec §7.4):
//! - Centralized Atrium Portal
//! - Device-to-device `iroh-blobs` save sync
//! - Self-hostable `atrium-syncd` container

pub mod nostr;
pub mod voice;
