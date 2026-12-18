use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{Sale, SaleCancellationInput, SaleDetail, SaleInput},
    services::SaleService,
};

#[tauri::command]
pub fn create_sale(state: State<'_, AppState>, input: SaleInput) -> Result<SaleDetail, AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SaleService::create(&mut database, input)
}

#[tauri::command]
pub fn create_special_sale(
    state: State<'_, AppState>,
    input: crate::models::SpecialSaleInput,
) -> Result<SaleDetail, AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SaleService::create_special(&mut database, input)
}

#[tauri::command]
pub fn cancel_sale(
    state: State<'_, AppState>,
    id: i64,
    input: SaleCancellationInput,
) -> Result<SaleDetail, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SaleService::cancel(&mut database, id, input)
}

#[tauri::command]
pub fn list_sales(
    state: State<'_, AppState>,
    search: String,
    status: String,
) -> Result<Vec<Sale>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SaleService::list(&database, search, status)
}

#[tauri::command]
pub fn get_sale(state: State<'_, AppState>, id: i64) -> Result<SaleDetail, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SaleService::get(&database, id)
}
