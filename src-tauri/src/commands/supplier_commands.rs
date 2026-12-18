use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{
        ApplySupplierCreditInput, OutstandingPurchase, Supplier, SupplierFinancialSummary,
        SupplierInput, SupplierListItem, SupplierPayment, SupplierPaymentAllocationDetail,
        SupplierPaymentInput,
    },
    services::{SupplierPaymentService, SupplierService},
};

#[tauri::command]
pub fn list_suppliers(
    state: State<'_, AppState>,
    search: String,
    status: String,
) -> Result<Vec<Supplier>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::list(&database, search, status)
}

#[tauri::command]
pub fn list_suppliers_with_summary(
    state: State<'_, AppState>,
    search: String,
    status: String,
) -> Result<Vec<SupplierListItem>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::list_with_summary(&database, search, status)
}

#[tauri::command]
pub fn get_supplier(state: State<'_, AppState>, id: i64) -> Result<Supplier, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::get(&database, id)
}

#[tauri::command]
pub fn get_supplier_financial_summary(
    state: State<'_, AppState>,
    id: i64,
) -> Result<SupplierFinancialSummary, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::financial_summary(&database, id)
}

#[tauri::command]
pub fn create_supplier(
    state: State<'_, AppState>,
    input: SupplierInput,
) -> Result<Supplier, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::create(&mut database, input)
}

#[tauri::command]
pub fn update_supplier(
    state: State<'_, AppState>,
    id: i64,
    input: SupplierInput,
) -> Result<Supplier, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::update(&mut database, id, input)
}

#[tauri::command]
pub fn archive_supplier(state: State<'_, AppState>, id: i64) -> Result<Supplier, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::set_archived(&mut database, id, true)
}

#[tauri::command]
pub fn reactivate_supplier(state: State<'_, AppState>, id: i64) -> Result<Supplier, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierService::set_archived(&mut database, id, false)
}

#[tauri::command]
pub fn list_supplier_payments(
    state: State<'_, AppState>,
    supplier_id: i64,
) -> Result<Vec<SupplierPayment>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierPaymentService::list_for_supplier(&database, supplier_id)
}

#[tauri::command]
pub fn list_supplier_outstanding_purchases(
    state: State<'_, AppState>,
    supplier_id: i64,
) -> Result<Vec<OutstandingPurchase>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierPaymentService::outstanding_for_supplier(&database, supplier_id)
}

#[tauri::command]
pub fn record_supplier_payment(
    state: State<'_, AppState>,
    input: SupplierPaymentInput,
) -> Result<SupplierPayment, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierPaymentService::record_payment(&mut database, input)
}

#[tauri::command]
pub fn apply_supplier_credit(
    state: State<'_, AppState>,
    input: ApplySupplierCreditInput,
) -> Result<Vec<SupplierPaymentAllocationDetail>, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SupplierPaymentService::apply_credit(&mut database, input)
}
