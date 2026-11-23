mod commands;
mod database;
mod error;
mod models;
mod repositories;
mod services;

use std::{path::PathBuf, sync::Mutex};

use tauri::Manager;

use database::Database;

pub struct AppState {
    database: Mutex<Database>,
    data_dir: PathBuf,
}

impl AppState {
    fn new(database: Database, data_dir: PathBuf) -> Self {
        Self {
            database: Mutex::new(database),
            data_dir,
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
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
            commands::database_commands::get_database_health,
            commands::product_commands::list_products,
            commands::product_commands::get_product,
            commands::product_commands::create_product,
            commands::product_commands::update_product,
            commands::product_commands::archive_product,
            commands::product_commands::reactivate_product,
            commands::stock_commands::increase_stock,
            commands::stock_commands::decrease_stock,
            commands::stock_commands::list_stock_movements,
            commands::stock_commands::list_stock_alerts,
            commands::stock_commands::reconcile_stock,
            commands::stock_commands::save_product_photo,
            commands::stock_commands::remove_product_photo,
            commands::stock_commands::get_product_photo,
            commands::sale_commands::create_sale,
            commands::sale_commands::list_sales,
            commands::sale_commands::get_sale,
            commands::customer_commands::list_customers,
            commands::customer_commands::get_customer,
            commands::customer_commands::create_customer,
            commands::customer_commands::update_customer,
            commands::customer_commands::archive_customer,
            commands::customer_commands::reactivate_customer,
            commands::payment_commands::list_customers_with_summary,
            commands::payment_commands::get_customer_financial_summary,
            commands::payment_commands::list_customer_payments,
            commands::payment_commands::list_customer_outstanding_sales,
            commands::payment_commands::get_payment_detail,
            commands::payment_commands::record_customer_payment,
            commands::payment_commands::apply_customer_credit
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
