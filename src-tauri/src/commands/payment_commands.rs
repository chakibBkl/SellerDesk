use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{
        ApplyCreditInput, CustomerListItem, CustomerPayment, OutstandingSale,
        PaymentAllocationDetail, RecordPaymentInput,
    },
    repositories::{PaymentRepository, SaleRepository},
    services::{CustomerService, PaymentService},
};

#[tauri::command]
pub fn list_customers_with_summary(
    state: State<'_, AppState>,
    search: String,
    status: String,
) -> Result<Vec<CustomerListItem>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::list_with_summary(&database, search, status)
}

#[tauri::command]
pub fn get_customer_financial_summary(
    state: State<'_, AppState>,
    id: i64,
) -> Result<crate::models::CustomerFinancialSummary, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    CustomerService::financial_summary(&database, id)
}

#[tauri::command]
pub fn list_customer_payments(
    state: State<'_, AppState>,
    customer_id: i64,
) -> Result<Vec<CustomerPayment>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PaymentRepository::list_by_customer(&database.connection, customer_id)
}

#[tauri::command]
pub fn list_customer_outstanding_sales(
    state: State<'_, AppState>,
    customer_id: i64,
) -> Result<Vec<OutstandingSale>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    SaleRepository::list_outstanding_for_customer(&database.connection, customer_id)
}

#[tauri::command]
pub fn get_payment_detail(
    state: State<'_, AppState>,
    payment_id: i64,
) -> Result<CustomerPayment, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PaymentService::get_payment_detail(&database, payment_id)
}

#[tauri::command]
pub fn record_customer_payment(
    state: State<'_, AppState>,
    input: RecordPaymentInput,
) -> Result<CustomerPayment, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PaymentService::record_payment(&mut database, input)
}

#[tauri::command]
pub fn record_customer_debt_payment(
    state: State<'_, AppState>,
    input: RecordPaymentInput,
) -> Result<CustomerPayment, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PaymentService::record_debt_payment(&mut database, input)
}

#[tauri::command]
pub fn apply_customer_credit(
    state: State<'_, AppState>,
    input: ApplyCreditInput,
) -> Result<Vec<PaymentAllocationDetail>, AppError> {
    state.require_management()?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    PaymentService::apply_credit(&mut database, input)
}
