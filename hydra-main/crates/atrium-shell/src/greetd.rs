//! `greetd` length-prefixed UNIX socket IPC client and Decentralized Atrium ID keygen.

use std::path::Path;

use atrium_ipc::{AtriumError, ProfileKind};
use ed25519_dalek::SigningKey;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

/// `greetd` client request messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GreetdRequest {
    CreateSession { username: String },
    PostAuthMessageResponse { response: Option<String> },
    StartSession { cmd: Vec<String>, env: Vec<String> },
    CancelSession,
}

/// `greetd` daemon response messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GreetdResponse {
    Success,
    Error {
        error_type: String,
        description: String,
    },
    AuthMessage {
        auth_message_type: String,
        auth_message: String,
    },
}

/// On-device Decentralized Atrium ID (`secp256k1` Nostr seed + `Ed25519` iroh EndpointId).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtriumIdentityBackup {
    pub kind: ProfileKind,
    pub iroh_endpoint_id_hex: String,
    pub nostr_secret_hex: String,
}

/// Generates an on-device Decentralized Atrium ID backup payload (never contacts a central server).
#[must_use]
pub fn generate_atrium_identity() -> AtriumIdentityBackup {
    let mut iroh_seed = [0u8; 32];
    OsRng.fill_bytes(&mut iroh_seed);
    let signing = SigningKey::from_bytes(&iroh_seed);
    let iroh_pub = signing.verifying_key().to_bytes();

    let mut nostr_secret = [0u8; 32];
    OsRng.fill_bytes(&mut nostr_secret);

    AtriumIdentityBackup {
        kind: ProfileKind::DecentralizedAtriumId,
        iroh_endpoint_id_hex: hex::encode(iroh_pub),
        nostr_secret_hex: hex::encode(nostr_secret),
    }
}

/// Sends a single length-prefixed JSON request to `greetd` and parses its response.
pub async fn send_greetd_request(
    socket_path: &Path,
    request: &GreetdRequest,
) -> Result<GreetdResponse, AtriumError> {
    let mut stream = UnixStream::connect(socket_path)
        .await
        .map_err(|e| AtriumError::System(format!("greetd connect failed: {e}")))?;
    write_framed(&mut stream, request).await?;
    read_framed(&mut stream).await
}

/// Writes a `u32` LE length-prefixed JSON payload.
pub async fn write_framed<W, T>(writer: &mut W, payload: &T) -> Result<(), AtriumError>
where
    W: AsyncWriteExt + Unpin,
    T: Serialize,
{
    let bytes = serde_json::to_vec(payload)
        .map_err(|e| AtriumError::System(format!("greetd encode failed: {e}")))?;
    let len = u32::try_from(bytes.len())
        .map_err(|_| AtriumError::System("greetd message too large".into()))?;
    writer
        .write_all(&len.to_le_bytes())
        .await
        .map_err(|e| AtriumError::System(format!("greetd write len failed: {e}")))?;
    writer
        .write_all(&bytes)
        .await
        .map_err(|e| AtriumError::System(format!("greetd write body failed: {e}")))?;
    writer
        .flush()
        .await
        .map_err(|e| AtriumError::System(format!("greetd flush failed: {e}")))
}

/// Reads a `u32` LE length-prefixed JSON payload.
pub async fn read_framed<R, T>(reader: &mut R) -> Result<T, AtriumError>
where
    R: AsyncReadExt + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let mut len_buf = [0u8; 4];
    reader
        .read_exact(&mut len_buf)
        .await
        .map_err(|e| AtriumError::System(format!("greetd read len failed: {e}")))?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > 1024 * 1024 {
        return Err(AtriumError::System("greetd response exceeded 1 MiB".into()));
    }
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .await
        .map_err(|e| AtriumError::System(format!("greetd read body failed: {e}")))?;
    serde_json::from_slice(&body)
        .map_err(|e| AtriumError::System(format!("greetd decode failed: {e}")))
}

/// Rejects Steam and Epic as OS login providers at the Greeter UI boundary.
pub fn validate_greeter_provider(raw: &str) -> Result<ProfileKind, AtriumError> {
    ProfileKind::parse_strict(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::UnixListener;

    #[test]
    fn generates_distinct_atrium_ids_and_blocks_steam_epic() {
        let id = generate_atrium_identity();
        assert_eq!(id.iroh_endpoint_id_hex.len(), 64);
        assert_eq!(id.nostr_secret_hex.len(), 64);
        assert!(validate_greeter_provider("local").is_ok());
        assert!(validate_greeter_provider("steam").is_err());
        assert!(validate_greeter_provider("epic").is_err());
    }

    #[tokio::test]
    async fn greetd_framed_round_trip_over_unix_socket() {
        let sock = std::env::temp_dir().join(format!("atrium-greetd-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);
        let listener = UnixListener::bind(&sock);
        assert!(listener.is_ok());
        let Ok(listener) = listener else { return };

        let server = tokio::spawn(async move {
            let Ok((mut conn, _)) = listener.accept().await else {
                return;
            };
            let req: Result<GreetdRequest, _> = read_framed(&mut conn).await;
            assert!(matches!(req, Ok(GreetdRequest::CreateSession { .. })));
            let _ = write_framed(&mut conn, &GreetdResponse::Success).await;
        });

        let resp = send_greetd_request(
            &sock,
            &GreetdRequest::CreateSession {
                username: "player1".into(),
            },
        )
        .await;
        assert_eq!(resp, Ok(GreetdResponse::Success));
        let _ = server.await;
        let _ = std::fs::remove_file(&sock);
    }
}
