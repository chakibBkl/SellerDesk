mod commands;
mod database;
mod error;
mod models;
mod repositories;
mod services;

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use tauri::Manager;

use database::Database;
use error::AppError;

pub struct AppState {
    database: Mutex<Database>,
    data_dir: PathBuf,
    management_session: Mutex<Option<ManagementSession>>,
}

struct ManagementSession {
    last_activity: Instant,
}

impl AppState {
    fn new(database: Database, data_dir: PathBuf) -> Self {
        Self {
            database: Mutex::new(database),
            data_dir,
            management_session: Mutex::new(None),
        }
    }

    pub(crate) fn require_management(&self) -> Result<(), AppError> {
        let mut session = self
            .management_session
            .lock()
            .map_err(|_| AppError::invalid_state("Management authorization is unavailable."))?;
        match session.as_mut() {
            Some(active) if active.last_activity.elapsed() < Duration::from_secs(15 * 60) => {
                active.last_activity = Instant::now();
                Ok(())
            }
            _ => {
                *session = None;
                Err(AppError::validation(
                    "Unlock the management area with the shared PIN.",
                ))
            }
        }
    }

    fn unlock_management(&self) -> Result<(), AppError> {
        let mut session = self
            .management_session
            .lock()
            .map_err(|_| AppError::invalid_state("Management authorization is unavailable."))?;
        *session = Some(ManagementSession {
            last_activity: Instant::now(),
        });
        Ok(())
    }

    pub(crate) fn lock_management(&self) -> Result<(), AppError> {
        let mut session = self
            .management_session
            .lock()
            .map_err(|_| AppError::invalid_state("Management authorization is unavailable."))?;
        *session = None;
        Ok(())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let database_path = data_dir.join("sellerdesk.sqlite3");
            let database = Database::open(&database_path).map_err(|error| {
                eprintln!("Database initialization failed: {error}");
                Box::<dyn std::error::Error>::from(error)
            })?;
            app.manage(AppState::new(database, data_dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::management_commands::get_management_security_status,
            commands::management_commands::configure_management_pin,
            commands::management_commands::unlock_management,
            commands::management_commands::lock_management_area,
            commands::management_commands::touch_management_session,
            commands::management_commands::change_management_pin,
            commands::flexy_commands::get_flexy_summary,
            commands::flexy_commands::create_flexy_manual_transaction,
            commands::flexy_commands::list_flexy_manual_transactions,
            commands::flexy_commands::get_flexy_settings,
            commands::flexy_commands::configure_flexy_wallet,
            commands::flexy_commands::update_flexy_settings,
            commands::flexy_commands::add_flexy_replenishment,
            commands::flexy_commands::create_flexy_recharge,
            commands::flexy_commands::cancel_flexy_recharge,
            commands::flexy_commands::list_flexy_recharges,
            commands::flexy_commands::list_flexy_replenishments,
            commands::database_commands::get_database_health,
            commands::data_protection_commands::create_application_backup,
            commands::data_protection_commands::restore_application_backup,
            commands::data_protection_commands::reset_application,
            commands::product_commands::list_products,
            commands::product_commands::list_pos_products,
            commands::product_commands::get_product,
            commands::product_commands::create_product,
            commands::product_commands::update_product,
            commands::product_commands::archive_product,
            commands::product_commands::reactivate_product,
            commands::product_commands::set_product_classification,
            commands::product_commands::list_tobacco_bundles,
            commands::product_commands::save_tobacco_bundle,
            commands::product_commands::set_tobacco_bundle_active,
            commands::stock_commands::increase_stock,
            commands::stock_commands::decrease_stock,
            commands::stock_commands::list_stock_movements,
            commands::stock_commands::list_stock_alerts,
            commands::stock_commands::reconcile_stock,
            commands::stock_commands::save_product_photo,
            commands::stock_commands::remove_product_photo,
            commands::stock_commands::get_product_photo,
            commands::stock_commands::get_pos_product_photo,
            commands::sale_commands::create_sale,
            commands::sale_commands::create_special_sale,
            commands::sale_commands::cancel_sale,
            commands::sale_commands::list_sales,
            commands::sale_commands::get_sale,
            commands::customer_commands::list_customers,
            commands::customer_commands::list_pos_customers,
            commands::customer_commands::get_customer,
            commands::customer_commands::create_customer,
            commands::customer_commands::update_customer,
            commands::customer_commands::archive_customer,
            commands::customer_commands::reactivate_customer,
            commands::supplier_commands::list_suppliers,
            commands::supplier_commands::list_suppliers_with_summary,
            commands::supplier_commands::get_supplier,
            commands::supplier_commands::get_supplier_financial_summary,
            commands::supplier_commands::create_supplier,
            commands::supplier_commands::update_supplier,
            commands::supplier_commands::archive_supplier,
            commands::supplier_commands::reactivate_supplier,
            commands::supplier_commands::list_supplier_payments,
            commands::supplier_commands::list_supplier_outstanding_purchases,
            commands::supplier_commands::record_supplier_payment,
            commands::supplier_commands::apply_supplier_credit,
            commands::purchase_commands::list_purchases,
            commands::purchase_commands::get_purchase,
            commands::purchase_commands::create_purchase,
            commands::purchase_commands::create_special_purchase,
            commands::purchase_commands::cancel_purchase,
            commands::payment_commands::list_customers_with_summary,
            commands::payment_commands::get_customer_financial_summary,
            commands::payment_commands::list_customer_payments,
            commands::payment_commands::list_customer_outstanding_sales,
            commands::payment_commands::get_payment_detail,
            commands::payment_commands::record_customer_payment,
            commands::payment_commands::record_customer_debt_payment,
            commands::payment_commands::apply_customer_credit,
            commands::report_commands::get_dashboard_overview,
            commands::report_commands::get_dashboard_data,
            commands::report_commands::get_dashboard_trends,
            commands::report_commands::get_dashboard_trends_monthly,
            commands::report_commands::get_top_selling_products,
            commands::report_commands::get_inventory_alerts,
            commands::report_commands::get_sales_report,
            commands::report_commands::get_profit_report,
            commands::report_commands::get_inventory_report,
            commands::report_commands::get_customer_financial_report,
            commands::report_commands::get_payments_report,
            commands::report_commands::get_recent_sales,
            commands::report_commands::get_recent_payments
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
