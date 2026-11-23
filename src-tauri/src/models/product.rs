use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub price: i64,
    pub purchase_price: i64,
    pub stock_quantity: i64,
    pub min_stock_threshold: i64,
    pub image_path: Option<String>,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductInput {
    pub name: String,
    pub description: Option<String>,
    pub price: i64,
    pub purchase_price: i64,
    pub min_stock_threshold: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductCreateInput {
    pub name: String,
    pub description: Option<String>,
    pub price: i64,
    pub purchase_price: i64,
    pub initial_stock: i64,
    pub min_stock_threshold: i64,
}
