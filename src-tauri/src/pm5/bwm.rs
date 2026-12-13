use serde::{Deserialize, Serialize};

/// BWM battery telemetry as shown in the UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BwmBatteryStatus {
    pub voltage_mv: u16,
    pub battery_percent: u8,
    pub is_charging: bool,
}

/// Size of `bwm_battery_info_t` in the firmware's include/pm3_cmd.h.
pub const BWM_BATTERY_INFO_LEN: usize = 19;

/// Decode the CMD_PM5_BWM_GET_BATTERY reply, a packed `bwm_battery_info_t`
/// (little-endian):
///
/// | offset | field            |
/// |--------|------------------|
/// | 0      | bool bwm_present |
/// | 1      | bool gauge_ok    |
/// | 2      | u16 soc_pct      |
/// | 4      | u16 voltage_mv   |
/// | 6      | i16 current_ma   |
/// | 8      | u16 remaining_mah|
/// | 10     | u16 full_charge_mah |
/// | 12     | u16 design_cap_mah |
/// | 14     | i16 temp_c10     |
/// | 16     | u8 charger_fault |
/// | 17     | u8 charge_status (0 none, 1 pre-charge, 2 charging, 3 done) |
/// | 18     | u8 health_pct    |
///
/// Returns `None` if the payload is too short, no BWM is fitted, or the fuel
/// gauge could not be read (the firmware zeroes all fields then).
pub fn parse_battery_status(raw_bytes: &[u8]) -> Option<BwmBatteryStatus> {
    parse_battery_info(raw_bytes)
}

pub(crate) fn parse_battery_info(raw: &[u8]) -> Option<BwmBatteryStatus> {
    if raw.len() < BWM_BATTERY_INFO_LEN {
        return None;
    }
    let bwm_present = raw[0] != 0;
    let gauge_ok = raw[1] != 0;
    if !bwm_present || !gauge_ok {
        return None;
    }
    let soc_pct = u16::from_le_bytes([raw[2], raw[3]]);
    let voltage_mv = u16::from_le_bytes([raw[4], raw[5]]);
    let charge_status = raw[17];
    Some(BwmBatteryStatus {
        voltage_mv,
        battery_percent: soc_pct.min(100) as u8,
        is_charging: matches!(charge_status, 1 | 2),
    })
}

#[cfg(test)]
mod tests {
    use super::{parse_battery_status, BwmBatteryStatus, BWM_BATTERY_INFO_LEN};

    fn info(soc: u16, mv: u16, charge_status: u8) -> Vec<u8> {
        let mut raw = vec![0u8; BWM_BATTERY_INFO_LEN];
        raw[0] = 1;
        raw[1] = 1;
        raw[2..4].copy_from_slice(&soc.to_le_bytes());
        raw[4..6].copy_from_slice(&mv.to_le_bytes());
        raw[17] = charge_status;
        raw
    }

    #[test]
    fn test_parse_battery_status_valid_frame() {
        let status = parse_battery_status(&info(87, 4123, 2)).expect("valid battery status");
        assert_eq!(
            status,
            BwmBatteryStatus {
                voltage_mv: 4123,
                battery_percent: 87,
                is_charging: true,
            }
        );
    }

    #[test]
    fn test_parse_battery_status_done_is_not_charging_and_clamps_percent() {
        let status = parse_battery_status(&info(200, 4200, 3)).expect("valid battery status");
        assert_eq!(status.battery_percent, 100);
        assert!(!status.is_charging);
    }

    #[test]
    fn test_parse_battery_status_no_bwm_or_gauge() {
        let mut raw = info(50, 3900, 0);
        raw[0] = 0;
        assert!(parse_battery_status(&raw).is_none());
        let mut raw = info(50, 3900, 0);
        raw[1] = 0;
        assert!(parse_battery_status(&raw).is_none());
    }

    #[test]
    fn test_parse_battery_status_too_short() {
        assert!(parse_battery_status(&[0x01, 0x01, 0x03]).is_none());
    }
}
