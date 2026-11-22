mod commands;
mod database;
mod error;
mod models;
mod repositories;
mod services;

use std::sync::Mutex;

use tauri::Manager;

use database::Database;

pub struct AppState {
    database: Mutex<Database>,
}

impl AppState {
    fn new(database: Database) -> Self {
        Self {
            database: Mutex::new(database),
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
            app.manage(AppState::new(database));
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
            commands::customer_commands::list_customers,
            commands::customer_commands::get_customer,
            commands::customer_commands::create_customer,
            commands::customer_commands::update_customer,
            commands::customer_commands::archive_customer,
            commands::customer_commands::reactivate_customer
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
