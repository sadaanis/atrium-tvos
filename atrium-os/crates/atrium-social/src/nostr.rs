//! Nostr decentralized identity, NIP-17 metadata-private E2EE offline DMs (NIP-44 + NIP-59
//! gift wrap), friend lists, and "Playing [Game]" presence events across 3–5 public relays.

use std::collections::HashSet;

use atrium_ipc::AtriumError;
use nostr_sdk::prelude::{
    Event, EventBuilder, Keys, Kind, PublicKey, Tag, Timestamp, nip17, nip59,
};

/// Default curated set of 4 public Nostr relays (3–5 relays per Spec §7.4).
pub const DEFAULT_RELAYS: &[&str] = &[
    "wss://relay.damus.io",
    "wss://nos.lol",
    "wss://relay.nostr.band",
    "wss://nostr.wine",
];

/// On-device Nostr identity and mutual-friends list manager.
#[derive(Debug, Clone)]
pub struct AtriumNostrIdentity {
    keys: Keys,
    relays: Vec<String>,
    friends: HashSet<PublicKey>,
}

impl AtriumNostrIdentity {
    /// Generates a brand-new on-device `secp256k1` Nostr identity.
    #[must_use]
    pub fn generate() -> Self {
        Self {
            keys: Keys::generate(),
            relays: DEFAULT_RELAYS.iter().map(|r| (*r).to_string()).collect(),
            friends: HashSet::new(),
        }
    }

    /// Restores an identity from a hex or `nsec` secret key string.
    pub fn from_secret(secret: &str) -> Result<Self, AtriumError> {
        let keys = Keys::parse(secret)
            .map_err(|e| AtriumError::System(format!("invalid Nostr secret key: {e}")))?;
        Ok(Self {
            keys,
            relays: DEFAULT_RELAYS.iter().map(|r| (*r).to_string()).collect(),
            friends: HashSet::new(),
        })
    }

    #[must_use]
    pub fn public_key(&self) -> PublicKey {
        self.keys.public_key()
    }

    #[must_use]
    pub fn relays(&self) -> &[String] {
        &self.relays
    }

    pub fn add_friend(&mut self, pubkey: PublicKey) {
        self.friends.insert(pubkey);
    }

    #[must_use]
    pub fn is_friend(&self, pubkey: &PublicKey) -> bool {
        self.friends.contains(pubkey)
    }

    /// Builds a NIP-17 metadata-private gift-wrapped DM (`kind: 1059` wrapping `kind: 14`).
    pub async fn seal_nip17_dm(
        &self,
        recipient: &PublicKey,
        message: &str,
    ) -> Result<Event, AtriumError> {
        let rumor =
            EventBuilder::private_msg_rumor(*recipient, message).build(self.keys.public_key());
        EventBuilder::gift_wrap(&self.keys, recipient, rumor, Vec::<Tag>::new())
            .await
            .map_err(|e| AtriumError::System(format!("NIP-17 gift wrap failed: {e}")))
    }

    /// Unwraps and decrypts an incoming NIP-17 gift-wrapped DM, returning `(sender, body)`.
    pub async fn unwrap_nip17_dm(
        &self,
        gift_wrap: &Event,
    ) -> Result<(PublicKey, String), AtriumError> {
        let unwrapped = nip59::extract_rumor(&self.keys, gift_wrap)
            .await
            .map_err(|e| AtriumError::System(format!("NIP-17 unwrap failed: {e}")))?;
        Ok((unwrapped.sender, unwrapped.rumor.content))
    }

    /// Builds a signed NIP-38 user status event advertising `"Playing [Game]"`.
    pub fn build_playing_presence(
        &self,
        game_title: &str,
        expires_at_unix: u64,
    ) -> Result<Event, AtriumError> {
        let status = format!("Playing {game_title}");
        let d_tag = Tag::identifier("general");
        let exp_tag = Tag::expiration(Timestamp::from(expires_at_unix));
        EventBuilder::new(Kind::Custom(30315), status)
            .tags([d_tag, exp_tag])
            .sign_with_keys(&self.keys)
            .map_err(|e| AtriumError::System(format!("presence sign failed: {e}")))
    }

    /// Helper confirming `nip17` module linkage for metadata-private messaging.
    #[must_use]
    pub const fn supports_nip17() -> bool {
        let _ = nip17::extract_owned_relay_list;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn nip17_gift_wrap_round_trip_and_presence_event() {
        let mut alice = AtriumNostrIdentity::generate();
        let bob = AtriumNostrIdentity::generate();
        alice.add_friend(bob.public_key());
        assert!(alice.is_friend(&bob.public_key()));
        assert!(AtriumNostrIdentity::supports_nip17());

        let wrapped = alice
            .seal_nip17_dm(&bob.public_key(), "Ready for co-op?")
            .await;
        assert!(wrapped.is_ok());
        if let Ok(event) = wrapped {
            assert_eq!(event.kind, Kind::GiftWrap);
            let decrypted = bob.unwrap_nip17_dm(&event).await;
            assert!(decrypted.is_ok());
            if let Ok((sender, body)) = decrypted {
                assert_eq!(sender, alice.public_key());
                assert_eq!(body, "Ready for co-op?");
            }
        }

        let presence = alice.build_playing_presence("Elden Ring", 1_900_000_000);
        assert!(presence.is_ok());
        if let Ok(ev) = presence {
            assert_eq!(ev.content, "Playing Elden Ring");
            assert_eq!(ev.kind, Kind::Custom(30315));
        }
    }
}
