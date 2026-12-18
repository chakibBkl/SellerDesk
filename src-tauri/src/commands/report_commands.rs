use tauri::State;

use crate::{
    AppState,
    error::AppError,
    models::{
        CustomerFinancialReport, DashboardData, DashboardOverview, InventoryReport, PaymentsReport,
        ProfitReport, SalesReport, TrendPoint,
    },
    services::ReportService,
};

#[tauri::command]
pub fn get_dashboard_overview(state: State<'_, AppState>) -> Result<DashboardOverview, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::dashboard_overview(&database)
}

#[tauri::command]
pub fn get_dashboard_data(state: State<'_, AppState>) -> Result<DashboardData, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::dashboard_data(&database)
}

#[tauri::command]
pub fn get_dashboard_trends(
    state: State<'_, AppState>,
    start: String,
    end: String,
) -> Result<Vec<TrendPoint>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::dashboard_trends(&database, &start, &end)
}

#[tauri::command]
pub fn get_dashboard_trends_monthly(
    state: State<'_, AppState>,
) -> Result<Vec<TrendPoint>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::dashboard_trends_monthly(&database)
}

#[tauri::command]
pub fn get_top_selling_products(
    state: State<'_, AppState>,
    start: String,
    end: String,
    limit: i64,
    ranking: String,
) -> Result<Vec<crate::models::ProductSalesRow>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::top_selling_products(&database, &start, &end, limit, &ranking)
}

#[tauri::command]
pub fn get_inventory_alerts(
    state: State<'_, AppState>,
) -> Result<Vec<crate::models::StockAlert>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::inventory_alerts(&database)
}

#[tauri::command]
pub fn get_sales_report(
    state: State<'_, AppState>,
    start: String,
    end: String,
) -> Result<SalesReport, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::sales_report(&database, &start, &end)
}

#[tauri::command]
pub fn get_profit_report(
    state: State<'_, AppState>,
    start: String,
    end: String,
) -> Result<ProfitReport, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::profit_report(&database, &start, &end)
}

#[tauri::command]
pub fn get_inventory_report(
    state: State<'_, AppState>,
    start: String,
    end: String,
) -> Result<InventoryReport, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::inventory_report(&database, &start, &end)
}

#[tauri::command]
pub fn get_customer_financial_report(
    state: State<'_, AppState>,
) -> Result<CustomerFinancialReport, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::customer_financial_report(&database)
}

#[tauri::command]
pub fn get_payments_report(
    state: State<'_, AppState>,
    start: String,
    end: String,
) -> Result<PaymentsReport, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    ReportService::payments_report(&database, &start, &end)
}

#[tauri::command]
pub fn get_recent_sales(
    state: State<'_, AppState>,
    limit: i64,
) -> Result<Vec<crate::models::RecentSale>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    crate::repositories::ReportRepository::recent_sales(&database.connection, limit)
}

#[tauri::command]
pub fn get_recent_payments(
    state: State<'_, AppState>,
    limit: i64,
) -> Result<Vec<crate::models::PaymentRow>, AppError> {
    state.require_management()?;
    let database = state
        .database
        .lock()
        .map_err(|_| AppError::database("The database connection is unavailable."))?;
    crate::repositories::ReportRepository::recent_payments(&database.connection, limit)
}
