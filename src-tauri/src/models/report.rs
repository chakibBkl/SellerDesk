use serde::Serialize;

use super::{Sale, StockAlert, StockMovement};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardOverview {
    pub today_revenue: i64,
    pub today_gross_profit: i64,
    pub today_sales_count: i64,
    pub outstanding_debt: i64,
    pub available_credit: i64,
    pub active_product_count: i64,
    pub low_stock_count: i64,
    pub out_of_stock_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub period: String,
    pub revenue: i64,
    pub gross_profit: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductSalesRow {
    pub product_id: Option<i64>,
    pub product_name: String,
    pub quantity_sold: i64,
    pub revenue: i64,
    pub gross_profit: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentSale {
    pub id: i64,
    pub sale_number: String,
    pub customer_name: Option<String>,
    pub total_amount: i64,
    pub payment_status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRow {
    pub id: i64,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub amount: i64,
    pub allocated_amount: i64,
    pub unallocated_amount: i64,
    pub payment_date: String,
    pub allocation_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardData {
    pub overview: DashboardOverview,
    pub recent_sales: Vec<RecentSale>,
    pub recent_payments: Vec<PaymentRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesDayRow {
    pub date: String,
    pub sales_count: i64,
    pub quantity: i64,
    pub revenue: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReport {
    pub sales_count: i64,
    pub total_revenue: i64,
    pub total_quantity: i64,
    pub average_sale_value: i64,
    pub by_day: Vec<SalesDayRow>,
    pub by_product: Vec<ProductSalesRow>,
    pub sales: Vec<Sale>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfitDayRow {
    pub date: String,
    pub revenue: i64,
    pub gross_profit: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfitReport {
    pub total_revenue: i64,
    pub total_cost: i64,
    pub total_gross_profit: i64,
    pub margin_bps: i64,
    pub by_day: Vec<ProfitDayRow>,
    pub by_product: Vec<ProductSalesRow>,
    pub local_gross_profit: i64,
    pub imported_gross_profit: i64,
    pub tobacco_gross_profit: i64,
    pub nuts_gross_profit: i64,
    pub flexy_gross_profit: i64,
    pub total_business_gross_profit: i64,
    pub purchases_total: i64,
    pub cash_received: i64,
    pub cash_paid: i64,
    pub net_recorded_cash_flow: i64,
    pub customer_receivables: i64,
    pub supplier_payables: i64,
    pub inventory_value: i64,
    pub flexy_prepaid_balance: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryReport {
    pub active_product_count: i64,
    pub total_stock_quantity: i64,
    pub total_stock_value: i64,
    pub products: Vec<InventoryProductRow>,
    pub stock_increases: i64,
    pub stock_decreases: i64,
    pub low_stock: Vec<StockAlert>,
    pub out_of_stock: Vec<StockAlert>,
    pub movements: Vec<StockMovement>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryProductRow {
    pub product_id: i64,
    pub name: String,
    pub stock_quantity: i64,
    pub purchase_price: i64,
    pub inventory_value: i64,
    pub min_stock_threshold: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerBalanceRow {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub remaining_debt: i64,
    pub total_purchases: i64,
    pub available_credit: i64,
    pub payment_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerFinancialReport {
    pub total_outstanding_debt: i64,
    pub total_available_credit: i64,
    pub customers_with_debt: Vec<CustomerBalanceRow>,
    pub customers_with_credit: Vec<CustomerBalanceRow>,
    pub customers: Vec<CustomerBalanceRow>,
    pub payment_activity: Vec<PaymentRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentsReport {
    pub total_received: i64,
    pub payment_count: i64,
    pub total_allocated: i64,
    pub total_unallocated: i64,
    pub payments: Vec<PaymentRow>,
}
