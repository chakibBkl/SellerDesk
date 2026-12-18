use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{Customer, CustomerInput},
    services::CustomerService,
};

#[tauri::command]
pub fn list_customers(
    state: State<'_, AppState>,
    search: String,
    status: String,
) -> Result<Vec<Customer>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::list(&database, search, status)
}

#[tauri::command]
pub fn list_pos_customers(
    state: State<'_, AppState>,
) -> Result<Vec<crate::models::PosCustomer>, AppError> {
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::list_pos(&database)
}

#[tauri::command]
pub fn get_customer(state: State<'_, AppState>, id: i64) -> Result<Customer, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::get(&database, id)
}

#[tauri::command]
pub fn create_customer(
    state: State<'_, AppState>,
    input: CustomerInput,
) -> Result<Customer, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::create(&mut database, input)
}

#[tauri::command]
pub fn update_customer(
    state: State<'_, AppState>,
    id: i64,
    input: CustomerInput,
) -> Result<Customer, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::update(&mut database, id, input)
}

#[tauri::command]
pub fn archive_customer(state: State<'_, AppState>, id: i64) -> Result<Customer, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::set_archived(&mut database, id, true)
}

#[tauri::command]
pub fn reactivate_customer(state: State<'_, AppState>, id: i64) -> Result<Customer, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::set_archived(&mut database, id, false)
}
