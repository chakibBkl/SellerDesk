use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{Product, ProductCreateInput, ProductInput},
    services::ProductService,
};

#[tauri::command]
pub fn list_products(
    state: State<'_, AppState>,
    search: String,
    status: String,
) -> Result<Vec<Product>, AppError> {
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::list(&database, search, status)
}

#[tauri::command]
pub fn get_product(state: State<'_, AppState>, id: i64) -> Result<Product, AppError> {
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::get(&database, id)
}

#[tauri::command]
pub fn create_product(
    state: State<'_, AppState>,
    input: ProductCreateInput,
) -> Result<Product, AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::create(&mut database, input)
}

#[tauri::command]
pub fn update_product(
    state: State<'_, AppState>,
    id: i64,
    input: ProductInput,
) -> Result<Product, AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::update(&mut database, id, input)
}

#[tauri::command]
pub fn archive_product(state: State<'_, AppState>, id: i64) -> Result<Product, AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::set_active(&mut database, id, false)
}

#[tauri::command]
pub fn reactivate_product(state: State<'_, AppState>, id: i64) -> Result<Product, AppError> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::set_active(&mut database, id, true)
}
