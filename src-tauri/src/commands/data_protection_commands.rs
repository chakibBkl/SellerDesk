use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::State;

use crate::{AppState, error::AppError, services::DataProtectionService};

#[tauri::command]
pub fn create_application_backup(
    state: State<'_, AppState>,
    destination: String,
) -> Result<String, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    let path = DataProtectionService::backup(
        &database,
        &state.data_dir,
        &timestamped_destination(Path::new(&destination)),
    )?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn restore_application_backup(
    state: State<'_, AppState>,
    source: String,
) -> Result<String, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    let path = DataProtectionService::restore(&mut database, &state.data_dir, Path::new(&source))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn reset_application(
    state: State<'_, AppState>,
    backup_destination: String,
    confirmation: String,
) -> Result<String, AppError> {
    state.require_management()?;
    if confirmation != "RESET" {
        return Err(AppError::validation("Type RESET exactly to confirm."));
    }
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    let path = DataProtectionService::reset(
        &mut database,
        &state.data_dir,
        &timestamped_destination(Path::new(&backup_destination)),
    )?;
    Ok(path.to_string_lossy().into_owned())
}

fn timestamped_destination(parent: &Path) -> PathBuf {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    parent.join(format!("SellerDesk-backup-{millis}"))
}
