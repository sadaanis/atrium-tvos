//! Serial command framing for the ESP32 Atrium Bridge IR receiver/blaster NVS wizard.

/// Encodes an IR learning / replay / NVS persistence serial line command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrBridgeCommand {
    Learn(String),
    Send(String),
    SaveNvs,
}

impl IrBridgeCommand {
    #[must_use]
    pub fn to_wire_line(&self) -> String {
        match self {
            Self::Learn(btn) => format!("LEARN {}\n", btn.trim().to_ascii_uppercase()),
            Self::Send(btn) => format!("SEND {}\n", btn.trim().to_ascii_uppercase()),
            Self::SaveNvs => "SAVE_NVS\n".to_string(),
        }
    }

    #[must_use]
    pub fn parse_wire_line(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        if trimmed == "SAVE_NVS" {
            return Some(Self::SaveNvs);
        }
        if let Some(btn) = trimmed.strip_prefix("LEARN ") {
            return Some(Self::Learn(btn.trim().to_ascii_uppercase()));
        }
        if let Some(btn) = trimmed.strip_prefix("SEND ") {
            return Some(Self::Send(btn.trim().to_ascii_uppercase()));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_ir_nvs_wire_commands() {
        for cmd in [
            IrBridgeCommand::Learn("TV_POWER".into()),
            IrBridgeCommand::Send("HDMI_1".into()),
            IrBridgeCommand::SaveNvs,
        ] {
            let line = cmd.to_wire_line();
            assert_eq!(IrBridgeCommand::parse_wire_line(&line), Some(cmd));
        }
    }
}
