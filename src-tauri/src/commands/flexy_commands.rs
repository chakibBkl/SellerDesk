use crate::{
    AppState,
    error::AppError,
    models::{
        ConfigureFlexyWalletInput, FlexyCancellationInput, FlexyManualTransaction,
        FlexyManualTransactionInput, FlexyRecharge, FlexyRechargeInput, FlexyReplenishment,
        FlexyReplenishmentInput, FlexySettingsInput, FlexySummary,
    },
    services::FlexyService,
};
use tauri::State;

#[tauri::command]
pub fn create_flexy_manual_transaction(
    state: State<'_, AppState>,
    input: FlexyManualTransactionInput,
) -> Result<FlexyManualTransaction, AppError> {
    state.require_management()?;
    let mut db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::create_manual_transaction(&mut db, input)
}

#[tauri::command]
pub fn list_flexy_manual_transactions(
    state: State<'_, AppState>,
    start: String,
    end: String,
) -> Result<Vec<FlexyManualTransaction>, AppError> {
    state.require_management()?;
    let db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::list_manual_transactions(&db, &start, &end)
}

#[tauri::command]
pub fn get_flexy_summary(state: State<'_, AppState>) -> Result<FlexySummary, AppError> {
    state.require_management()?;
    let db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::summary(&db)
}
#[tauri::command]
pub fn get_flexy_settings(
    state: State<'_, AppState>,
) -> Result<crate::models::FlexySettings, AppError> {
    state.require_management()?;
    let db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::settings(&db)
}
#[tauri::command]
pub fn configure_flexy_wallet(
    state: State<'_, AppState>,
    input: ConfigureFlexyWalletInput,
) -> Result<(), AppError> {
    state.require_management()?;
    let mut db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::configure_wallet(&mut db, input)
}
#[tauri::command]
pub fn update_flexy_settings(
    state: State<'_, AppState>,
    input: FlexySettingsInput,
) -> Result<(), AppError> {
    state.require_management()?;
    let mut db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::update_settings(&mut db, input)
}
#[tauri::command]
pub fn add_flexy_replenishment(
    state: State<'_, AppState>,
    input: FlexyReplenishmentInput,
) -> Result<FlexyReplenishment, AppError> {
    state.require_management()?;
    let mut db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::add_replenishment(&mut db, input)
}
#[tauri::command]
pub fn create_flexy_recharge(
    state: State<'_, AppState>,
    input: FlexyRechargeInput,
) -> Result<FlexyRecharge, AppError> {
    state.require_management()?;
    let mut db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::create_recharge(&mut db, input)
}
#[tauri::command]
pub fn cancel_flexy_recharge(
    state: State<'_, AppState>,
    id: i64,
    input: FlexyCancellationInput,
) -> Result<FlexyRecharge, AppError> {
    state.require_management()?;
    let mut db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::cancel_recharge(&mut db, id, input)
}
#[tauri::command]
pub fn list_flexy_recharges(state: State<'_, AppState>) -> Result<Vec<FlexyRecharge>, AppError> {
    state.require_management()?;
    let db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::list_recharges(&db)
}
#[tauri::command]
pub fn list_flexy_replenishments(
    state: State<'_, AppState>,
) -> Result<Vec<FlexyReplenishment>, AppError> {
    state.require_management()?;
    let db = state
        .database
        .lock()
        .map_err(|_| AppError::database("Database unavailable."))?;
    FlexyService::list_replenishments(&db)
}
