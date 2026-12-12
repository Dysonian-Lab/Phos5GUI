use serde::{Deserialize, Serialize};

/// Factory production info reported by the PM5 device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FactoryInfo {
    /// MCU chip unique ID (12 bytes, hex).
    pub serial_number: String,
    pub production_id: u32,
    /// Production time (UTC, YYYY-MM-DD HH:MM), empty if unset.
    pub production_date: String,
    pub hardware_version: u32,
}

/// Antenna tuning and telemetry status reported by the PM5 device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AntennaStatus {
    pub lf_frequency_hz: u32,
    pub lf_voltage_mv: u16,
    pub hf_voltage_mv: u16,
    pub tuning_active: bool,
}

/// Decode the CMD_EEPROM_FACTORY_INFO_READ reply: the 256-byte factory EEPROM,
/// laid out as `proxmark5_factory_info_v1_t` (include/pm3_cmd.h, packed, LE):
/// `u8 factory_info_version`, `u8 signature[64]`, then
/// `u64 unix_timestamp`, `u8 chip_unique_id[12]`, `u32 production_id`,
/// `u32 hardware_version`, `u8 aes_key[16]`, reserved. The AES key is never
/// exposed.
///
/// Returns `None` if the payload is too short or the EEPROM is blank
/// (version byte 0x00 or 0xFF).
pub fn parse_factory_info(raw: &[u8]) -> Option<FactoryInfo> {
    const INFO: usize = 1 + 64;
    if raw.len() < INFO + 8 + 12 + 4 + 4 {
        return None;
    }
    if raw[0] == 0x00 || raw[0] == 0xFF {
        return None;
    }
    let ts = u64::from_le_bytes(raw[INFO..INFO + 8].try_into().ok()?);
    let uid = &raw[INFO + 8..INFO + 20];
    let production_id = u32::from_le_bytes(raw[INFO + 20..INFO + 24].try_into().ok()?);
    let hardware_version = u32::from_le_bytes(raw[INFO + 24..INFO + 28].try_into().ok()?);
    let production_date = i64::try_from(ts)
        .ok()
        .filter(|&t| t > 0)
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default();
    Some(FactoryInfo {
        serial_number: uid.iter().map(|b| format!("{b:02X}")).collect(),
        production_id,
        production_date,
        hardware_version,
    })
}

#[cfg(test)]
mod tests {
    use super::{parse_factory_info, FactoryInfo};

    #[test]
    fn test_parse_factory_info_valid_payload() {
        let mut raw = vec![0u8; 256];
        raw[0] = 1;
        raw[65..73].copy_from_slice(&1_768_435_200u64.to_le_bytes()); // 2026-01-15 00:00 UTC
        raw[73..85].copy_from_slice(&[0xAB; 12]);
        raw[85..89].copy_from_slice(&42u32.to_le_bytes());
        raw[89..93].copy_from_slice(&3u32.to_le_bytes());
        assert_eq!(
            parse_factory_info(&raw),
            Some(FactoryInfo {
                serial_number: "AB".repeat(12),
                production_id: 42,
                production_date: "2026-01-15 00:00".into(),
                hardware_version: 3,
            })
        );
    }

    #[test]
    fn test_parse_factory_info_blank_or_short() {
        assert!(parse_factory_info(&[0xFF; 256]).is_none());
        assert!(parse_factory_info(&[0x00; 256]).is_none());
        assert!(parse_factory_info(&[0x01; 50]).is_none());
    }
}
