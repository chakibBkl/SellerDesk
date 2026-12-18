use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Supplier {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierInput {
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierListItem {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub archived_at: Option<String>,
    pub total_purchases: i64,
    pub total_payments: i64,
    pub amount_due: i64,
    pub available_credit: i64,
    pub remaining_purchase_balance: i64,
    pub purchase_count: i64,
    pub payment_count: i64,
    pub payment_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierFinancialSummary {
    pub total_purchases: i64,
    pub total_payments: i64,
    pub total_allocated: i64,
    pub unallocated_amount: i64,
    pub net_balance: i64,
    pub amount_due: i64,
    pub available_credit: i64,
    pub remaining_purchase_balance: i64,
    pub payment_status: String,
    pub purchase_count: i64,
    pub payment_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierPayment {
    pub id: i64,
    pub amount: i64,
    pub payment_method: String,
    pub payment_date: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub allocated_amount: i64,
    pub unallocated_amount: i64,
    pub allocations: Vec<SupplierPaymentAllocationDetail>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierPaymentAllocationDetail {
    pub id: i64,
    pub purchase_id: i64,
    pub purchase_number: String,
    pub amount: i64,
    pub reversed_amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutstandingPurchase {
    pub id: i64,
    pub purchase_number: String,
    pub total_amount: i64,
    pub paid_amount: i64,
    pub remaining_amount: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierPaymentInput {
    pub supplier_id: i64,
    pub amount: i64,
    pub payment_method: String,
    pub notes: Option<String>,
    #[serde(default)]
    pub allocations: Vec<SupplierPaymentAllocationInput>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierPaymentAllocationInput {
    pub purchase_id: i64,
    pub amount: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplySupplierCreditInput {
    pub supplier_id: i64,
    #[serde(default)]
    pub allocations: Vec<SupplierPaymentAllocationInput>,
}
