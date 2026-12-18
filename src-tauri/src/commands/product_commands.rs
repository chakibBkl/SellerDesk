use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{Product, ProductCreateInput, ProductInput},
    services::ProductService,
};

#[tauri::command]
pub fn list_pos_products(
    state: State<'_, AppState>,
) -> Result<Vec<crate::models::PosProduct>, AppError> {
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    crate::repositories::ProductRepository::list_pos(&database.connection)
}

#[tauri::command]
pub fn list_products(
    state: State<'_, AppState>,
    search: String,
    status: String,
) -> Result<Vec<Product>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::list(&database, search, status)
}

#[tauri::command]
pub fn get_product(state: State<'_, AppState>, id: i64) -> Result<Product, AppError> {
    state.require_management()?;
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
    state.require_management()?;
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
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::update(&mut database, id, input)
}

#[tauri::command]
pub fn archive_product(state: State<'_, AppState>, id: i64) -> Result<Product, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::set_active(&mut database, id, false)
}

#[tauri::command]
pub fn reactivate_product(state: State<'_, AppState>, id: i64) -> Result<Product, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::set_active(&mut database, id, true)
}

#[tauri::command]
pub fn set_product_classification(
    state: State<'_, AppState>,
    id: i64,
    input: crate::models::ProductClassificationInput,
) -> Result<Product, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::set_classification(&mut database, id, input)
}

#[tauri::command]
pub fn list_tobacco_bundles(
    state: State<'_, AppState>,
    product_id: i64,
) -> Result<Vec<crate::models::TobaccoBundle>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::list_tobacco_bundles(&database, product_id)
}

#[tauri::command]
pub fn save_tobacco_bundle(
    state: State<'_, AppState>,
    product_id: i64,
    input: crate::models::TobaccoBundleInput,
) -> Result<Vec<crate::models::TobaccoBundle>, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::save_tobacco_bundle(&mut database, product_id, input)
}

#[tauri::command]
pub fn set_tobacco_bundle_active(
    state: State<'_, AppState>,
    bundle_id: i64,
    active: bool,
) -> Result<(), AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ProductService::set_tobacco_bundle_active(&mut database, bundle_id, active)
}
