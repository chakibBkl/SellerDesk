use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{Product, StockAlert, StockMovement, StockReconciliation},
    services::{ProductPhoto, ProductPhotoService, StockService},
};

#[tauri::command]
pub fn increase_stock(
    state: State<'_, AppState>,
    product_id: i64,
    quantity: i64,
    reason: String,
) -> Result<StockMovement, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    StockService::increase(&mut database, product_id, quantity, reason)
}

#[tauri::command]
pub fn decrease_stock(
    state: State<'_, AppState>,
    product_id: i64,
    quantity: i64,
    reason: String,
) -> Result<StockMovement, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    StockService::decrease(&mut database, product_id, quantity, reason)
}

#[tauri::command]
pub fn list_stock_movements(
    state: State<'_, AppState>,
    product_id: i64,
) -> Result<Vec<StockMovement>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    StockService::list_movements(&database, product_id)
}

#[tauri::command]
pub fn list_stock_alerts(state: State<'_, AppState>) -> Result<Vec<StockAlert>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    StockService::list_alerts(&database)
}

#[tauri::command]
pub fn reconcile_stock(
    state: State<'_, AppState>,
    product_id: i64,
) -> Result<StockReconciliation, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    StockService::reconcile(&database, product_id)
}

#[tauri::command]
pub fn save_product_photo(
    state: State<'_, AppState>,
    product_id: i64,
    file_name: String,
    data: Vec<u8>,
) -> Result<Product, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductPhotoService::save(&mut database, &state.data_dir, product_id, &file_name, data)
}

#[tauri::command]
pub fn remove_product_photo(
    state: State<'_, AppState>,
    product_id: i64,
) -> Result<Product, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductPhotoService::remove(&mut database, &state.data_dir, product_id)
}

#[tauri::command]
pub fn get_product_photo(
    state: State<'_, AppState>,
    product_id: i64,
) -> Result<Option<ProductPhoto>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductPhotoService::load(&database, &state.data_dir, product_id)
}

#[tauri::command]
pub fn get_pos_product_photo(
    state: State<'_, AppState>,
    product_id: i64,
) -> Result<Option<ProductPhoto>, AppError> {
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductPhotoService::load_for_pos(&database, &state.data_dir, product_id)
}
