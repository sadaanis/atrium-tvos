//! Core `TvControlBackend` trait, TV protocol types, and Wake-on-LAN magic packet builder.

use atrium_ipc::AtriumError;
use serde::{Deserialize, Serialize};

/// Supported software TV & monitor control protocols (zero ESP32 required).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TvProtocol {
    SamsungTizen,
    LgWebOs,
    RokuEcp,
    AndroidTvBravia,
    DdcCi,
}

/// Discovered TV or monitor target on the local network or DisplayPort/HDMI bus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredTv {
    pub name: String,
    pub protocol: TvProtocol,
    pub host: String,
    pub port: u16,
    pub mac_address: Option<String>,
}

/// Unified control surface for TVs and DDC/CI PC monitors.
pub trait TvControlBackend: Send + Sync {
    fn protocol(&self) -> TvProtocol;
    fn power_on(&self) -> Result<String, AtriumError>;
    fn power_off(&self) -> Result<String, AtriumError>;
    fn set_hdmi_input(&self, input_index: u8) -> Result<String, AtriumError>;
    fn volume_up(&self) -> Result<String, AtriumError>;
    fn volume_down(&self) -> Result<String, AtriumError>;
    fn mute(&self) -> Result<String, AtriumError>;
}

/// Parses a `AA:BB:CC:DD:EE:FF` or `AA-BB-CC-DD-EE-FF` MAC string into 6 bytes.
pub fn parse_mac(mac: &str) -> Result<[u8; 6], AtriumError> {
    let parts: Vec<&str> = mac.trim().split([':', '-']).collect();
    if parts.len() != 6 {
        return Err(AtriumError::System(format!("invalid MAC address '{mac}'")));
    }
    let mut out = [0u8; 6];
    for (dst, hex_byte) in out.iter_mut().zip(parts) {
        *dst = u8::from_str_radix(hex_byte, 16)
            .map_err(|_| AtriumError::System(format!("invalid MAC byte '{hex_byte}'")))?;
    }
    Ok(out)
}

/// Builds a standard 102-byte Wake-on-LAN magic packet (`6 x 0xFF` + `16 x MAC`).
pub fn build_wol_magic_packet(mac: &str) -> Result<[u8; 102], AtriumError> {
    let bytes = parse_mac(mac)?;
    let mut pkt = [0u8; 102];
    pkt[..6].fill(0xFF);
    for chunk in pkt[6..].as_chunks_mut::<6>().0 {
        chunk.copy_from_slice(&bytes);
    }
    Ok(pkt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_102_byte_wol_magic_packet() {
        let pkt = build_wol_magic_packet("AA:BB:CC:DD:EE:FF");
        assert!(pkt.is_ok());
        if let Ok(bytes) = pkt {
            assert_eq!(bytes.len(), 102);
            assert_eq!(&bytes[..6], &[0xFF; 6]);
            assert_eq!(&bytes[6..12], &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
            assert_eq!(&bytes[96..102], &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
        }
        assert!(build_wol_magic_packet("invalid").is_err());
    }
}
