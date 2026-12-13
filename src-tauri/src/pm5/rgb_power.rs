use serde::{Deserialize, Serialize};

/// RGB LED state shown by the RGB panel. The firmware has no command to read
/// it back (only CMD_PM5_RGB_SET), so nothing decodes it from the device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RgbStatus {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub mode: u8,
    pub brightness: u8,
}

/// Power rail state shown by the Power panel. The firmware has no command
/// for it, so the panel reports "not available" and nothing is decoded.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PowerStatus {
    pub v33_enabled: bool,
    pub v50_enabled: bool,
    pub v33_voltage_mv: u16,
    pub v50_voltage_mv: u16,
}
