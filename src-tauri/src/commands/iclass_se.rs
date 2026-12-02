use std::sync::Mutex;
use tauri::{AppHandle, State};

use crate::error::AppError;
use crate::pm3::connection;
use crate::state::WizardMachine;

// Use the IclassSeInfo defined in lib.rs
use crate::IclassSeInfo;

/// Run `hf iclass info` and return a tidy structure.
/// The command will timeout via the underlying PM3_COMMAND_TIMEOUT if no card is present.
#[tauri::command]
pub async fn iclass_se_info(
    app: AppHandle,
    machine: State<'_, Mutex<WizardMachine>>,
) -> Result<IclassSeInfo, AppError> {
    // Use the shared get_port helper so the Advanced tab works after a scan
    // without forcing the user to click Back first.
    let port = get_port(&machine)?;

    // Execute the PM3 command - relies on built-in timeout to prevent hanging
    let raw = connection::run_command_quick(&app, &port, "hf iclass info").await?;

    // Parse the output – adjust to match actual PM3 output.
    let info = parse_iclass_se_output(&raw)?;

    Ok(info)
}

/// Run `hf iclass chk` — dictionary check of iCLASS AA1/AA2 keys.
#[tauri::command]
pub async fn iclass_chk(
    app: AppHandle,
    machine: State<'_, Mutex<WizardMachine>>,
) -> Result<String, AppError> {
    let port = get_port(&machine)?;
    connection::run_command(&app, &port, "hf iclass chk").await
}

/// Run `hf iclass dump --ki 0` — dump iCLASS memory using the standard AA1 key.
#[tauri::command]
pub async fn iclass_dump(
    app: AppHandle,
    machine: State<'_, Mutex<WizardMachine>>,
) -> Result<String, AppError> {
    let port = get_port(&machine)?;
    connection::run_command(&app, &port, "hf iclass dump --ki 0").await
}

/// Run `hf iclass rdbl --blk 7 -k AEA684A6DAB23278` — read Wiegand block 7.
#[tauri::command]
pub async fn iclass_rdbl7(
    app: AppHandle,
    machine: State<'_, Mutex<WizardMachine>>,
) -> Result<String, AppError> {
    let port = get_port(&machine)?;
    connection::run_command(&app, &port, "hf iclass rdbl --blk 7 -k AEA684A6DAB23278").await
}

// ---------------------------------------------------------------------------
// Helper: simple parser for hf iclass info (adjust to match actual PM3 output)
// ---------------------------------------------------------------------------
fn parse_iclass_se_output(output: &str) -> Result<IclassSeInfo, AppError> {
    let cleaned = crate::pm3::output_parser::strip_ansi(output);
    let mut uid = String::new();
    let mut config = String::new();
    let mut card_type = String::new();
    let mut credential = String::new();

    // iCLASS is ISO 15693-based: the identifier is the CSN (8 bytes), not a
    // 14443 UID, and there is no ATQA. Pull the CSN, config, card type and
    // credential lines emitted by `hf iclass info`.
    let csn_re = regex::Regex::new(r"(?i)CSN:\s*([0-9A-Fa-f]{2}(?:\s+[0-9A-Fa-f]{2}){7})").unwrap();
    let config_re =
        regex::Regex::new(r"(?i)Config:\s*([0-9A-Fa-f]{2}(?:\s+[0-9A-Fa-f]{2}){7})").unwrap();
    let card_type_re = regex::Regex::new(r"(?i)Card type\.+\s*(.+)").unwrap();
    let credential_re = regex::Regex::new(r"(?i)Credential\.+\s*(.+)").unwrap();

    for line in cleaned.lines() {
        let line = line.trim();
        if uid.is_empty() {
            if let Some(c) = csn_re.captures(line) {
                uid = c[1].to_uppercase();
            }
        }
        if config.is_empty() {
            if let Some(c) = config_re.captures(line) {
                config = c[1].to_uppercase();
            }
        }
        if card_type.is_empty() {
            if let Some(c) = card_type_re.captures(line) {
                card_type = c[1].trim().to_string();
            }
        }
        if credential.is_empty() {
            if let Some(c) = credential_re.captures(line) {
                credential = c[1].trim().to_string();
            }
        }
    }

    Ok(IclassSeInfo {
        uid,
        atqa: String::new(),
        config,
        card_type,
        credential,
        raw: cleaned,
    })
}

fn get_port(machine: &State<'_, Mutex<WizardMachine>>) -> Result<String, AppError> {
    let m = machine
        .lock()
        .map_err(|e| AppError::CommandFailed(format!("State lock poisoned: {}", e)))?;

    if let crate::state::WizardState::DeviceConnected { port, .. } = &m.current {
        return Ok(port.clone());
    }

    if let Some(port) = &m.port {
        return Ok(port.clone());
    }

    Err(AppError::InvalidTransition(
        "No device connected".to_string(),
    ))
}
