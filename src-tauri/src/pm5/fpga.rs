use serde::{Deserialize, Serialize};

/// FPGA state shown by the FPGA panel. The firmware has no status command
/// for it (`hw version` reports the FPGA usercode), so nothing is decoded.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FpgaStatus {
    pub bitstream_loaded: bool,
    pub fpga_version: String,
    pub clock_speed_hz: u32,
    pub pwm_low_count: u16,
}
