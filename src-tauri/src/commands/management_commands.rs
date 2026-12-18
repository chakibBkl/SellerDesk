use tauri::State;

use crate::{
    AppState,
    error::AppError,
    services::{ManagementSecurityService, ManagementSecurityStatus},
};

#[tauri::command]
pub fn get_management_security_status(
    state: State<'_, AppState>,
) -> Result<ManagementSecurityStatus, AppError> {
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ManagementSecurityService::status(&database)
}

#[tauri::command]
pub fn configure_management_pin(state: State<'_, AppState>, pin: String) -> Result<(), AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ManagementSecurityService::configure_initial_pin(&mut database, &pin)?;
    state.unlock_management()
}

#[tauri::command]
pub fn unlock_management(state: State<'_, AppState>, pin: String) -> Result<(), AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ManagementSecurityService::verify_pin(&mut database, &pin)?;
    drop(database);
    state.unlock_management()
}

#[tauri::command]
pub fn lock_management_area(state: State<'_, AppState>) -> Result<(), AppError> {
    state.lock_management()
}

#[tauri::command]
pub fn touch_management_session(state: State<'_, AppState>) -> Result<(), AppError> {
    state.require_management()
}

#[tauri::command]
pub fn change_management_pin(
    state: State<'_, AppState>,
    current_pin: String,
    new_pin: String,
) -> Result<(), AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ManagementSecurityService::change_pin(&mut database, &current_pin, &new_pin)?;
    drop(database);
    state.lock_management()
}
