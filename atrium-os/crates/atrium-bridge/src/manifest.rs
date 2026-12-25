//! Static GitHub Releases firmware manifest parser, SHA-256 verifier, and `espflash` argv builder.

use atrium_ipc::AtriumError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareModule {
    pub id: String,
    pub name: String,
    pub chip: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareManifest {
    pub schema_version: u32,
    pub modules: Vec<FirmwareModule>,
}

pub fn parse_manifest(raw_json: &str) -> Result<FirmwareManifest, AtriumError> {
    serde_json::from_str(raw_json)
        .map_err(|e| AtriumError::System(format!("invalid bridge manifest JSON: {e}")))
}

/// Verifies downloaded firmware bytes against the expected lowercase hex SHA-256 digest.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), AtriumError> {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    if actual != expected_hex.trim().to_ascii_lowercase() {
        return Err(AtriumError::System(format!(
            "firmware SHA-256 mismatch: expected {expected_hex}, got {actual}"
        )));
    }
    Ok(())
}

/// Builds the non-interactive `espflash` command line for a verified `.bin` image.
#[must_use]
pub fn espflash_args(chip: &str, serial_port: &str, bin_path: &str) -> Vec<String> {
    vec![
        "espflash".into(),
        "flash".into(),
        "--chip".into(),
        chip.to_string(),
        "--port".into(),
        serial_port.to_string(),
        bin_path.to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest_verifies_sha256_and_builds_espflash_args() {
        let json = r#"{
            "schema_version": 1,
            "modules": [{
                "id": "cec-wol",
                "name": "HDMI-CEC + Wi-Fi WoL",
                "chip": "esp32s3",
                "version": "1.0.0",
                "url": "https://github.com/sadaanis/atrium-tvos/releases/download/esp32-bridge-v1.0/cec-wol.bin",
                "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
                "features": ["hdmi-cec", "wifi-wol"]
            }]
        }"#;
        let parsed = parse_manifest(json);
        assert!(parsed.is_ok());
        assert!(
            verify_sha256(
                b"",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            )
            .is_ok()
        );
        assert!(
            verify_sha256(
                b"tampered",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            )
            .is_err()
        );
        assert_eq!(
            espflash_args("esp32s3", "/dev/ttyACM0", "/tmp/fw.bin"),
            vec![
                "espflash",
                "flash",
                "--chip",
                "esp32s3",
                "--port",
                "/dev/ttyACM0",
                "/tmp/fw.bin"
            ]
        );
    }
}
