use serde::{Deserialize, Serialize};

use super::supplier::SupplierPayment;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Purchase {
    pub id: i64,
    pub purchase_number: String,
    pub supplier_id: i64,
    pub supplier_name: String,
    pub total_amount: i64,
    pub paid_amount: i64,
    pub remaining_amount: i64,
    pub payment_status: String,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseItem {
    pub id: i64,
    pub purchase_id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub quantity: i64,
    pub unit_purchase_price: i64,
    pub subtotal: i64,
    pub purchase_unit: String,
    pub base_quantity: i64,
    pub conversion_factor: i64,
    pub cost_milli_dzd: Option<i64>,
    pub rounding_adjustment_milli_dzd: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialPurchaseInput {
    pub supplier_id: i64,
    pub items: Vec<SpecialPurchaseItemInput>,
    pub initial_payment: i64,
    pub payment_method: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialPurchaseItemInput {
    pub product_id: i64,
    pub quantity: String,
    pub purchase_unit: Option<String>,
    pub unit_purchase_price: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseCancellation {
    pub id: i64,
    pub reason: String,
    pub cancelled_at: String,
    pub paid_amount: i64,
    pub cancelled_debt: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseDetail {
    pub purchase: Purchase,
    pub items: Vec<PurchaseItem>,
    pub payments: Vec<SupplierPayment>,
    pub cancellation: Option<PurchaseCancellation>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseInput {
    pub supplier_id: i64,
    pub items: Vec<PurchaseItemInput>,
    pub initial_payment: i64,
    pub payment_method: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseItemInput {
    pub product_id: i64,
    pub quantity: i64,
    pub unit_purchase_price: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseCancellationInput {
    pub reason: String,
}
