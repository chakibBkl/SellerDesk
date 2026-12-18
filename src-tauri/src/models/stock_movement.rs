use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMovement {
    pub id: i64,
    pub product_id: i64,
    pub movement_type: String,
    pub quantity_change: i64,
    pub unit_cost: Option<i64>,
    pub reference_id: Option<i64>,
    pub reference_type: Option<String>,
    pub reason: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub inventory_cost_change_milli_dzd: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockAlert {
    pub product_id: i64,
    pub name: String,
    pub stock_quantity: i64,
    pub min_stock_threshold: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockReconciliation {
    pub product_id: i64,
    pub expected_quantity: i64,
    pub cached_quantity: i64,
    pub matches: bool,
}
