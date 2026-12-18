use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sale {
    pub id: i64,
    pub sale_number: String,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub total_amount: i64,
    pub paid_amount: i64,
    pub remaining_amount: i64,
    pub payment_status: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub voided_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItem {
    pub id: i64,
    pub sale_id: i64,
    pub product_id: Option<i64>,
    pub product_name: String,
    pub quantity: i64,
    pub unit_price: i64,
    pub purchase_unit_cost: i64,
    pub subtotal: i64,
    pub product_type_snapshot: String,
    pub origin_snapshot: Option<String>,
    pub sale_unit: String,
    pub sale_unit_quantity: i64,
    pub base_quantity: i64,
    pub conversion_factor: i64,
    pub configured_unit_price: i64,
    pub override_reason: Option<String>,
    pub cost_milli_dzd: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialSaleInput {
    pub customer_id: Option<i64>,
    pub items: Vec<SpecialSaleItemInput>,
    pub initial_payment: i64,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialSaleItemInput {
    pub product_id: i64,
    pub quantity: i64,
    pub sale_unit: Option<String>,
    pub bundle_id: Option<i64>,
    pub price_override: Option<i64>,
    pub override_reason: Option<String>,
    pub override_pin: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalePayment {
    pub id: i64,
    pub customer_id: Option<i64>,
    pub amount: i64,
    pub payment_method: String,
    pub payment_date: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub allocated_amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleDetail {
    pub sale: Sale,
    pub items: Vec<SaleItem>,
    pub payments: Vec<SalePayment>,
    pub cancellation: Option<SaleCancellation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleCancellation {
    pub id: i64,
    pub reason: String,
    pub cancelled_at: String,
    pub refunded_amount: i64,
    pub cancelled_debt: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleCancellationInput {
    pub reason: String,
    pub cash_refunded_amount: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleInput {
    pub customer_id: Option<i64>,
    pub items: Vec<SaleItemInput>,
    pub initial_payment: i64,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItemInput {
    pub product_id: i64,
    pub quantity: i64,
    #[serde(default)]
    pub unit_price: Option<i64>,
}
