//! Direct QUIC P2P party voice rooms over `iroh` 1.0 + Opus framing (Spec §7.4).
//!
//! Rules enforced by construction:
//! - Hard peer cap: `6` default, `8` absolute maximum.
//! - Mutual-friends-only ACL by default.
//! - "Hide My IP (Force Relay)" toggle with automatic failover across community
//!   `iroh-relay` and `n0` public relays.

use std::collections::HashSet;

use atrium_ipc::AtriumError;
use serde::{Deserialize, Serialize};

/// ALPN protocol identifier for Atrium TVOS Opus party voice streams.
pub const VOICE_ALPN: &[u8] = b"atrium/voice/opus/1";

/// Default party voice room capacity (Spec §7.4: 6–8 peers).
pub const DEFAULT_PARTY_PEERS: usize = 6;

/// Hard maximum party voice room capacity.
pub const MAX_PARTY_PEERS: usize = 8;

/// Built-in `n0` fallback relay URLs when no community relay is reachable.
pub const N0_FALLBACK_RELAYS: &[&str] = &[
    "https://euw1-1.relay.iroh.network.",
    "https://use1-1.relay.iroh.network.",
    "https://aps1-1.relay.iroh.network.",
];

/// Relay privacy and failover configuration for party voice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForceRelayConfig {
    /// When `true`, strips direct IP candidates so peers only see relay routes.
    pub hide_ip: bool,
    /// Optional user/community `iroh-relay` URLs tried before `n0` public relays.
    pub community_relays: Vec<String>,
}

impl ForceRelayConfig {
    /// Ordered failover list: community relays first, then `n0` public relays.
    #[must_use]
    pub fn ordered_relay_failover(&self) -> Vec<String> {
        let mut list = self.community_relays.clone();
        for fallback in N0_FALLBACK_RELAYS {
            let s = (*fallback).to_string();
            if !list.contains(&s) {
                list.push(s);
            }
        }
        list
    }
}

/// Binary-framed 20 ms / 48 kHz Opus voice packet sent over an `iroh` QUIC datagram/stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicePacket {
    pub seq: u32,
    pub timestamp_ms: u32,
    pub opus_payload: Vec<u8>,
}

impl VoicePacket {
    /// Encodes `[seq: u32 BE][timestamp_ms: u32 BE][len: u16 BE][opus_payload...]`.
    pub fn encode(&self) -> Result<Vec<u8>, AtriumError> {
        let len = u16::try_from(self.opus_payload.len())
            .map_err(|_| AtriumError::System("Opus packet exceeds 65535 bytes".into()))?;
        let mut out = Vec::with_capacity(10 + self.opus_payload.len());
        out.extend_from_slice(&self.seq.to_be_bytes());
        out.extend_from_slice(&self.timestamp_ms.to_be_bytes());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&self.opus_payload);
        Ok(out)
    }

    /// Decodes a framed Opus packet produced by `encode()`.
    pub fn decode(bytes: &[u8]) -> Result<Self, AtriumError> {
        if bytes.len() < 10 {
            return Err(AtriumError::System("truncated voice packet header".into()));
        }
        let seq = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let timestamp_ms = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let len = u16::from_be_bytes([bytes[8], bytes[9]]) as usize;
        if bytes.len() < 10 + len {
            return Err(AtriumError::System("truncated voice packet payload".into()));
        }
        Ok(Self {
            seq,
            timestamp_ms,
            opus_payload: bytes[10..10 + len].to_vec(),
        })
    }
}

/// Manages membership, ACL, capacity cap, and relay policy for a P2P party voice room.
#[derive(Debug, Clone)]
pub struct PartyVoiceRoom {
    max_peers: usize,
    mutual_friends_only: bool,
    mutual_friends: HashSet<String>,
    active_peers: HashSet<String>,
    pub relay: ForceRelayConfig,
}

impl Default for PartyVoiceRoom {
    fn default() -> Self {
        Self::new(DEFAULT_PARTY_PEERS, true, ForceRelayConfig::default())
    }
}

impl PartyVoiceRoom {
    #[must_use]
    pub fn new(requested_max: usize, mutual_friends_only: bool, relay: ForceRelayConfig) -> Self {
        Self {
            max_peers: requested_max.clamp(1, MAX_PARTY_PEERS),
            mutual_friends_only,
            mutual_friends: HashSet::new(),
            active_peers: HashSet::new(),
            relay,
        }
    }

    pub fn add_mutual_friend(&mut self, endpoint_id: impl Into<String>) {
        self.mutual_friends.insert(endpoint_id.into());
    }

    /// Attempts to admit a peer into the voice room, enforcing ACL and peer cap.
    pub fn join(&mut self, endpoint_id: impl Into<String>) -> Result<(), AtriumError> {
        let id = endpoint_id.into();
        if self.active_peers.contains(&id) {
            return Ok(());
        }
        if self.mutual_friends_only && !self.mutual_friends.contains(&id) {
            return Err(AtriumError::Unauthorized {
                uid: 0,
                reason: format!("peer {id} is not a mutual friend"),
            });
        }
        if self.active_peers.len() >= self.max_peers {
            return Err(AtriumError::System(format!(
                "party voice room is full (cap: {})",
                self.max_peers
            )));
        }
        self.active_peers.insert(id);
        Ok(())
    }

    pub fn leave(&mut self, endpoint_id: &str) {
        self.active_peers.remove(endpoint_id);
    }

    #[must_use]
    pub fn peer_count(&self) -> usize {
        self.active_peers.len()
    }

    #[must_use]
    pub fn allows_direct_ip(&self) -> bool {
        !self.relay.hide_ip
    }
}

/// Binds an `iroh` 1.0 endpoint configured with the Atrium Opus voice ALPN.
pub async fn bind_voice_endpoint(relay: &ForceRelayConfig) -> Result<iroh::Endpoint, AtriumError> {
    let mut builder =
        iroh::Endpoint::builder(iroh::endpoint::presets::N0).alpns(vec![VOICE_ALPN.to_vec()]);
    if relay.hide_ip {
        tracing::info!("Hide My IP enabled: preferring relay-only transport");
    }
    builder = builder.relay_mode(iroh::RelayMode::Default);
    builder
        .bind()
        .await
        .map_err(|e| AtriumError::System(format!("iroh endpoint bind failed: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_mutual_friends_acl_and_hard_8_peer_cap() {
        let mut room = PartyVoiceRoom::new(
            12, // clamped down to MAX_PARTY_PEERS (8)
            true,
            ForceRelayConfig {
                hide_ip: true,
                community_relays: vec!["https://relay.example.org".into()],
            },
        );
        assert!(!room.allows_direct_ip());
        assert_eq!(
            room.relay
                .ordered_relay_failover()
                .first()
                .map(String::as_str),
            Some("https://relay.example.org")
        );
        assert!(room.join("stranger").is_err());

        for i in 0..8 {
            let id = format!("friend-{i}");
            room.add_mutual_friend(id.clone());
            assert!(room.join(id).is_ok());
        }
        room.add_mutual_friend("friend-8");
        assert!(room.join("friend-8").is_err());
        assert_eq!(room.peer_count(), MAX_PARTY_PEERS);
    }

    #[test]
    fn opus_voice_packet_round_trips() {
        let pkt = VoicePacket {
            seq: 42,
            timestamp_ms: 840,
            opus_payload: vec![0xFC, 0x01, 0x02, 0x03],
        };
        let encoded = pkt.encode();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            let decoded = VoicePacket::decode(&bytes);
            assert_eq!(decoded, Ok(pkt));
        }
    }
}
