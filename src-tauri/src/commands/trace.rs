use std::sync::Mutex;
use tauri::{AppHandle, State};

use crate::error::AppError;
use crate::pm3::command_builder;
use crate::pm3::connection;
use crate::state::{WizardMachine, WizardState};

/// Run `trace clear` — clear the client-side trace buffer.
#[tauri::command]
pub async fn trace_clear(
    app: AppHandle,
    machine: State<'_, Mutex<WizardMachine>>,
) -> Result<String, AppError> {
    let port = get_port(&machine)?;
    connection::run_command(&app, &port, command_builder::build_trace_clear()).await
}

/// Run `trace list -t -u` — list the client-side trace buffer.
#[tauri::command]
pub async fn trace_list(
    app: AppHandle,
    machine: State<'_, Mutex<WizardMachine>>,
) -> Result<String, AppError> {
    let port = get_port(&machine)?;
    connection::run_command(&app, &port, command_builder::build_trace_list()).await
}

fn get_port(machine: &State<'_, Mutex<WizardMachine>>) -> Result<String, AppError> {
    let m = machine
        .lock()
        .map_err(|e| AppError::CommandFailed(format!("State lock poisoned: {}", e)))?;

    if let WizardState::DeviceConnected { port, .. } = &m.current {
        return Ok(port.clone());
    }

    if let Some(port) = &m.port {
        return Ok(port.clone());
    }

    Err(AppError::InvalidTransition(
        "No device connected".to_string(),
    ))
}
