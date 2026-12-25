//! Protocol command builders and Roku ECP live HTTP client across all 5 TV/monitor backends.

use atrium_ipc::AtriumError;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::backend::{TvControlBackend, TvProtocol, build_wol_magic_packet};

/// Samsung Tizen (`wss://<ip>:8002` + WoL).
#[derive(Debug, Clone)]
pub struct SamsungTizenBackend {
    pub host: String,
    pub mac: Option<String>,
    pub client_name: String,
}

impl SamsungTizenBackend {
    #[must_use]
    pub fn websocket_url(&self) -> String {
        let encoded = STANDARD.encode(self.client_name.as_bytes());
        format!(
            "wss://{}:8002/api/v2/channels/samsung.remote.control?name={encoded}",
            self.host
        )
    }

    #[must_use]
    pub fn key_payload(key: &str) -> String {
        serde_json::json!({
            "method": "ms.remote.control",
            "params": {
                "Cmd": "Click",
                "DataOfCmd": key,
                "Option": "false",
                "TypeOfRemote": "SendRemoteKey"
            }
        })
        .to_string()
    }
}

impl TvControlBackend for SamsungTizenBackend {
    fn protocol(&self) -> TvProtocol {
        TvProtocol::SamsungTizen
    }
    fn power_on(&self) -> Result<String, AtriumError> {
        let mac = self
            .mac
            .as_deref()
            .ok_or_else(|| AtriumError::System("Samsung power_on requires MAC for WoL".into()))?;
        let _ = build_wol_magic_packet(mac)?;
        Ok(format!("wol:{mac}"))
    }
    fn power_off(&self) -> Result<String, AtriumError> {
        Ok(Self::key_payload("KEY_POWER"))
    }
    fn set_hdmi_input(&self, idx: u8) -> Result<String, AtriumError> {
        Ok(Self::key_payload(&format!("KEY_HDMI{idx}")))
    }
    fn volume_up(&self) -> Result<String, AtriumError> {
        Ok(Self::key_payload("KEY_VOLUP"))
    }
    fn volume_down(&self) -> Result<String, AtriumError> {
        Ok(Self::key_payload("KEY_VOLDOWN"))
    }
    fn mute(&self) -> Result<String, AtriumError> {
        Ok(Self::key_payload("KEY_MUTE"))
    }
}

/// LG webOS SSAP (`ws://<ip>:3000` / `wss://<ip>:3001` + WoL).
#[derive(Debug, Clone)]
pub struct LgWebOsBackend {
    pub host: String,
    pub use_tls: bool,
    pub mac: Option<String>,
}

impl LgWebOsBackend {
    #[must_use]
    pub fn endpoint_url(&self) -> String {
        if self.use_tls {
            format!("wss://{}:3001", self.host)
        } else {
            format!("ws://{}:3000", self.host)
        }
    }

    #[must_use]
    pub fn ssap_request(uri: &str, payload: serde_json::Value) -> String {
        serde_json::json!({
            "type": "request",
            "uri": uri,
            "payload": payload,
        })
        .to_string()
    }
}

impl TvControlBackend for LgWebOsBackend {
    fn protocol(&self) -> TvProtocol {
        TvProtocol::LgWebOs
    }
    fn power_on(&self) -> Result<String, AtriumError> {
        let mac = self
            .mac
            .as_deref()
            .ok_or_else(|| AtriumError::System("LG webOS power_on requires MAC for WoL".into()))?;
        let _ = build_wol_magic_packet(mac)?;
        Ok(format!("wol:{mac}"))
    }
    fn power_off(&self) -> Result<String, AtriumError> {
        Ok(Self::ssap_request(
            "ssap://system/turnOff",
            serde_json::json!({}),
        ))
    }
    fn set_hdmi_input(&self, idx: u8) -> Result<String, AtriumError> {
        Ok(Self::ssap_request(
            "ssap://tv/switchInput",
            serde_json::json!({ "inputId": format!("HDMI_{idx}") }),
        ))
    }
    fn volume_up(&self) -> Result<String, AtriumError> {
        Ok(Self::ssap_request(
            "ssap://audio/volumeUp",
            serde_json::json!({}),
        ))
    }
    fn volume_down(&self) -> Result<String, AtriumError> {
        Ok(Self::ssap_request(
            "ssap://audio/volumeDown",
            serde_json::json!({}),
        ))
    }
    fn mute(&self) -> Result<String, AtriumError> {
        Ok(Self::ssap_request(
            "ssap://audio/setMute",
            serde_json::json!({ "mute": true }),
        ))
    }
}

/// Roku ECP HTTP REST backend (port `8060`).
#[derive(Debug, Clone)]
pub struct RokuEcpBackend {
    pub host: String,
    pub port: u16,
}

impl RokuEcpBackend {
    #[must_use]
    pub fn keypress_path(key: &str) -> String {
        format!("/keypress/{key}")
    }

    /// Sends a real HTTP/1.1 `POST /keypress/<key>` request (verified against a mock TCP server).
    pub async fn send_keypress(&self, key: &str) -> Result<u16, AtriumError> {
        let addr = format!("{}:{}", self.host, self.port);
        let mut stream = TcpStream::connect(&addr)
            .await
            .map_err(|e| AtriumError::System(format!("Roku ECP connect failed: {e}")))?;
        let path = Self::keypress_path(key);
        let req = format!(
            "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .await
            .map_err(|e| AtriumError::System(format!("Roku ECP write failed: {e}")))?;
        let mut resp = Vec::new();
        stream
            .read_to_end(&mut resp)
            .await
            .map_err(|e| AtriumError::System(format!("Roku ECP read failed: {e}")))?;
        let text = String::from_utf8_lossy(&resp);
        let code = text
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|c| c.parse::<u16>().ok())
            .unwrap_or(0);
        Ok(code)
    }
}

impl TvControlBackend for RokuEcpBackend {
    fn protocol(&self) -> TvProtocol {
        TvProtocol::RokuEcp
    }
    fn power_on(&self) -> Result<String, AtriumError> {
        Ok(Self::keypress_path("PowerOn"))
    }
    fn power_off(&self) -> Result<String, AtriumError> {
        Ok(Self::keypress_path("PowerOff"))
    }
    fn set_hdmi_input(&self, idx: u8) -> Result<String, AtriumError> {
        Ok(Self::keypress_path(&format!("InputHDMI{idx}")))
    }
    fn volume_up(&self) -> Result<String, AtriumError> {
        Ok(Self::keypress_path("VolumeUp"))
    }
    fn volume_down(&self) -> Result<String, AtriumError> {
        Ok(Self::keypress_path("VolumeDown"))
    }
    fn mute(&self) -> Result<String, AtriumError> {
        Ok(Self::keypress_path("VolumeMute"))
    }
}

/// Android TV / Sony Bravia JSON-RPC backend.
#[derive(Debug, Clone)]
pub struct BraviaBackend {
    pub host: String,
    pub psk: String,
}

impl BraviaBackend {
    #[must_use]
    pub fn set_power_json(active: bool) -> String {
        serde_json::json!({
            "method": "setPowerStatus",
            "id": 1,
            "params": [{ "status": active }],
            "version": "1.0"
        })
        .to_string()
    }
}

impl TvControlBackend for BraviaBackend {
    fn protocol(&self) -> TvProtocol {
        TvProtocol::AndroidTvBravia
    }
    fn power_on(&self) -> Result<String, AtriumError> {
        Ok(Self::set_power_json(true))
    }
    fn power_off(&self) -> Result<String, AtriumError> {
        Ok(Self::set_power_json(false))
    }
    fn set_hdmi_input(&self, idx: u8) -> Result<String, AtriumError> {
        Ok(serde_json::json!({
            "method": "setPlayContent",
            "id": 2,
            "params": [{ "uri": format!("extInput:hdmi?port={idx}") }],
            "version": "1.0"
        })
        .to_string())
    }
    fn volume_up(&self) -> Result<String, AtriumError> {
        Ok(serde_json::json!({
            "method": "setAudioVolume",
            "id": 3,
            "params": [{ "volume": "+1", "target": "speaker" }],
            "version": "1.0"
        })
        .to_string())
    }
    fn volume_down(&self) -> Result<String, AtriumError> {
        Ok(serde_json::json!({
            "method": "setAudioVolume",
            "id": 4,
            "params": [{ "volume": "-1", "target": "speaker" }],
            "version": "1.0"
        })
        .to_string())
    }
    fn mute(&self) -> Result<String, AtriumError> {
        Ok(serde_json::json!({
            "method": "setAudioMute",
            "id": 5,
            "params": [{ "status": true }],
            "version": "1.0"
        })
        .to_string())
    }
}

/// PC monitor control via `ddcutil` DDC/CI VCP codes.
#[derive(Debug, Clone)]
pub struct DdcCiBackend {
    pub display_num: u8,
}

impl DdcCiBackend {
    #[must_use]
    pub fn setvcp_cmd(&self, vcp_code: &str, value: &str) -> String {
        format!(
            "ddcutil --display {} setvcp {vcp_code} {value}",
            self.display_num
        )
    }
}

impl TvControlBackend for DdcCiBackend {
    fn protocol(&self) -> TvProtocol {
        TvProtocol::DdcCi
    }
    fn power_on(&self) -> Result<String, AtriumError> {
        Ok(self.setvcp_cmd("0xD6", "0x01"))
    }
    fn power_off(&self) -> Result<String, AtriumError> {
        Ok(self.setvcp_cmd("0xD6", "0x04"))
    }
    fn set_hdmi_input(&self, idx: u8) -> Result<String, AtriumError> {
        let code = if idx == 2 { "0x12" } else { "0x11" };
        Ok(self.setvcp_cmd("0x60", code))
    }
    fn volume_up(&self) -> Result<String, AtriumError> {
        Ok(self.setvcp_cmd("0x62", "+"))
    }
    fn volume_down(&self) -> Result<String, AtriumError> {
        Ok(self.setvcp_cmd("0x62", "-"))
    }
    fn mute(&self) -> Result<String, AtriumError> {
        Ok(self.setvcp_cmd("0x8D", "0x01"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn samsung_lg_bravia_and_ddcci_builders() {
        let sam = SamsungTizenBackend {
            host: "192.168.1.10".into(),
            mac: Some("AA:BB:CC:DD:EE:FF".into()),
            client_name: "Atrium".into(),
        };
        assert!(sam.websocket_url().contains(":8002"));
        assert!(sam.power_on().is_ok());

        let lg = LgWebOsBackend {
            host: "192.168.1.11".into(),
            use_tls: true,
            mac: Some("11:22:33:44:55:66".into()),
        };
        assert!(lg.endpoint_url().starts_with("wss://"));
        assert!(lg.set_hdmi_input(2).is_ok_and(|s| s.contains("HDMI_2")));

        let bravia = BraviaBackend {
            host: "192.168.1.12".into(),
            psk: "secret".into(),
        };
        assert!(bravia.set_hdmi_input(3).is_ok_and(|s| s.contains("port=3")));

        let ddc = DdcCiBackend { display_num: 1 };
        assert_eq!(
            ddc.power_off(),
            Ok("ddcutil --display 1 setvcp 0xD6 0x04".into())
        );
    }

    #[tokio::test]
    async fn roku_ecp_posts_against_local_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await;
        assert!(listener.is_ok());
        let Ok(listener) = listener else { return };
        let Ok(addr) = listener.local_addr() else {
            return;
        };

        let server = tokio::spawn(async move {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let mut buf = [0u8; 512];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("POST /keypress/InputHDMI1 HTTP/1.1"));
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await;
        });

        let roku = RokuEcpBackend {
            host: "127.0.0.1".into(),
            port: addr.port(),
        };
        let status = roku.send_keypress("InputHDMI1").await;
        assert_eq!(status, Ok(200));
        let _ = server.await;
    }
}
