use serde::{Deserialize, Serialize};

use crate::pm5::bwm::BWM_BATTERY_INFO_LEN;

/// CEP (Flipper Zero port) status as shown in the UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CepStatus {
    /// CEP handshake complete and SPI transport live.
    pub connected: bool,
    /// Firmware version string reported alongside the CEP state.
    pub fw_version: String,
}

/// Decode the CMD_CEP_STATUS reply, a packed `cep_status_t`:
/// `u8 cep_active`, `bwm_battery_info_t battery` (19 bytes),
/// `char fw_version[24]` (NUL-terminated, may be truncated).
pub fn parse_cep_status(raw_bytes: &[u8]) -> Option<CepStatus> {
    let fw_start = 1 + BWM_BATTERY_INFO_LEN;
    if raw_bytes.len() < fw_start {
        return None;
    }
    let connected = raw_bytes[0] != 0;
    let fw = &raw_bytes[fw_start..raw_bytes.len().min(fw_start + 24)];
    let end = fw.iter().position(|&b| b == 0).unwrap_or(fw.len());
    let fw_version = String::from_utf8_lossy(&fw[..end]).trim().to_string();
    Some(CepStatus {
        connected,
        fw_version,
    })
}

#[cfg(test)]
mod tests {
    use super::{parse_cep_status, CepStatus};

    #[test]
    fn test_parse_cep_status_valid_payload() {
        let mut raw = vec![0u8; 1 + 19 + 24];
        raw[0] = 1;
        raw[20..26].copy_from_slice(b"v4.123");
        assert_eq!(
            parse_cep_status(&raw),
            Some(CepStatus {
                connected: true,
                fw_version: "v4.123".into(),
            })
        );
    }

    #[test]
    fn test_parse_cep_status_short_payload_returns_none() {
        assert!(parse_cep_status(&[]).is_none());
        assert!(parse_cep_status(&[0u8; 19]).is_none());
    }
}
