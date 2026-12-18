use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PosCustomer {
    pub id: i64,
    pub name: String,
    pub amount_due: i64,
    pub available_credit: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerInput {
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerFinancialSummary {
    pub total_purchases: i64,
    pub total_payments: i64,
    pub total_allocated: i64,
    pub unallocated_amount: i64,
    pub net_balance: i64,
    pub amount_due: i64,
    pub available_credit: i64,
    pub remaining_debt: i64,
    pub payment_status: String,
    pub purchase_count: i64,
    pub payment_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerListItem {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub archived_at: Option<String>,
    pub total_purchases: i64,
    pub total_payments: i64,
    pub total_allocated: i64,
    pub unallocated_amount: i64,
    pub amount_due: i64,
    pub available_credit: i64,
    pub payment_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerPayment {
    pub id: i64,
    pub amount: i64,
    pub payment_method: String,
    pub payment_date: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub allocated_amount: i64,
    pub unallocated_amount: i64,
    pub allocations: Vec<PaymentAllocationDetail>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentAllocationDetail {
    pub id: i64,
    pub sale_id: i64,
    pub sale_number: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutstandingSale {
    pub id: i64,
    pub sale_number: String,
    pub total_amount: i64,
    pub paid_amount: i64,
    pub remaining_amount: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationInput {
    pub sale_id: i64,
    pub amount: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordPaymentInput {
    pub customer_id: i64,
    pub amount: i64,
    pub notes: Option<String>,
    pub allocations: Vec<AllocationInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyCreditInput {
    pub customer_id: i64,
    pub allocations: Vec<AllocationInput>,
}
