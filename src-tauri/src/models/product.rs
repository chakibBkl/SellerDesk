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
    pub product_type: String,
    pub origin: Option<String>,
    pub stock_unit: String,
    pub packs_per_carton: Option<i64>,
    pub cigarettes_per_pack: Option<i64>,
    pub tobacco_pack_price: Option<i64>,
    pub tobacco_cigarette_price: Option<i64>,
    pub nuts_purchase_price_per_kg: Option<i64>,
    pub nuts_selling_price_per_kg: Option<i64>,
    pub inventory_cost_milli_dzd: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PosProduct {
    pub id: i64,
    pub name: String,
    pub price: i64,
    pub stock_quantity: i64,
    pub image_path: Option<String>,
    pub product_type: String,
    pub origin: Option<String>,
    pub tobacco_pack_price: Option<i64>,
    pub tobacco_cigarette_price: Option<i64>,
    pub cigarettes_per_pack: Option<i64>,
    pub nuts_selling_price_per_kg: Option<i64>,
    pub tobacco_bundles: Vec<TobaccoBundle>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductClassificationInput {
    pub product_type: String,
    pub origin: Option<String>,
    pub packs_per_carton: Option<i64>,
    pub cigarettes_per_pack: Option<i64>,
    pub pack_price: Option<i64>,
    pub cigarette_price: Option<i64>,
    pub nuts_purchase_price_per_kg: Option<i64>,
    pub nuts_selling_price_per_kg: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TobaccoBundle {
    pub id: i64,
    pub product_id: i64,
    pub cigarette_quantity: i64,
    pub selling_price: i64,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TobaccoBundleInput {
    pub cigarette_quantity: i64,
    pub selling_price: i64,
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
