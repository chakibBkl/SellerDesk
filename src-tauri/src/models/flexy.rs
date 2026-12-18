use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexySummary {
    pub wallet_configured: bool,
    pub opening_balance_dzd: i64,
    pub current_balance_dzd: i64,
    pub replenished_dzd: i64,
    pub recharge_face_value_dzd: i64,
    pub cash_collected_dzd: i64,
    pub total_margin_dzd: i64,
    pub cash_refunded_dzd: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexyManualTransaction {
    pub id: i64,
    pub amount_dzd: i64,
    pub profit_dzd: i64,
    pub total_collected_dzd: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexyManualTransactionInput {
    pub amount_dzd: i64,
    pub profit_dzd: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexySettings {
    pub default_margin_mode: String,
    pub fixed_margin_dzd: i64,
    pub percentage_margin_basis_points: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexyRecharge {
    pub id: i64,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub face_value_dzd: i64,
    pub margin_mode: String,
    pub margin_configured_value: i64,
    pub margin_dzd: i64,
    pub cash_collected_dzd: i64,
    pub created_at: String,
    pub notes: Option<String>,
    pub cancelled_at: Option<String>,
    pub cancellation_reason: Option<String>,
    pub cash_refunded_dzd: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexyReplenishment {
    pub id: i64,
    pub amount_dzd: i64,
    pub payment_date: String,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureFlexyWalletInput {
    pub opening_balance_dzd: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexySettingsInput {
    pub default_margin_mode: String,
    pub fixed_margin_dzd: i64,
    pub percentage_margin_basis_points: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexyReplenishmentInput {
    pub amount_dzd: i64,
    pub payment_date: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexyRechargeInput {
    pub customer_id: Option<i64>,
    pub face_value_dzd: i64,
    pub margin_mode: Option<String>,
    pub margin_configured_value: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexyCancellationInput {
    pub reason: String,
    pub cash_refunded_dzd: i64,
}
