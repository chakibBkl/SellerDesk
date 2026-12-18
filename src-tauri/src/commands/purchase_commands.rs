use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{Purchase, PurchaseCancellationInput, PurchaseDetail, PurchaseInput},
    services::PurchaseService,
};

#[tauri::command]
pub fn list_purchases(
    state: State<'_, AppState>,
    search: String,
    status: String,
    supplier_id: Option<i64>,
) -> Result<Vec<Purchase>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PurchaseService::list(&database, search, status, supplier_id)
}

#[tauri::command]
pub fn get_purchase(state: State<'_, AppState>, id: i64) -> Result<PurchaseDetail, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PurchaseService::get(&database, id)
}

#[tauri::command]
pub fn create_purchase(
    state: State<'_, AppState>,
    input: PurchaseInput,
) -> Result<PurchaseDetail, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PurchaseService::create(&mut database, input)
}

#[tauri::command]
pub fn create_special_purchase(
    state: State<'_, AppState>,
    input: crate::models::SpecialPurchaseInput,
) -> Result<PurchaseDetail, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PurchaseService::create_special(&mut database, input)
}

#[tauri::command]
pub fn cancel_purchase(
    state: State<'_, AppState>,
    id: i64,
    input: PurchaseCancellationInput,
) -> Result<PurchaseDetail, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PurchaseService::cancel(&mut database, id, input)
}
