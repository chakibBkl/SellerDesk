use tauri::State;

use crate::{AppState, error::AppError, models::DatabaseHealth, services::DatabaseHealthService};

#[tauri::command]
pub fn get_database_health(state: State<'_, AppState>) -> Result<DatabaseHealth, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    DatabaseHealthService::read(&database)
}
