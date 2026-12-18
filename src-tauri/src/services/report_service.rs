use crate::repositories::date_range::{local_day_range, validate_range};
use rusqlite::params;

use crate::{
    database::Database,
    error::AppError,
    models::{
        CustomerFinancialReport, DashboardData, DashboardOverview, InventoryReport, PaymentsReport,
        ProfitReport, SalesReport,
    },
    repositories::{
        CustomerRepository, ReportRepository, StockMovementRepository, SupplierRepository,
    },
};

pub struct ReportService;

fn round_milli(value: i64) -> Result<i64, AppError> {
    if value >= 0 {
        Ok(value
            .checked_add(500)
            .ok_or_else(|| AppError::invalid_state("Rounded value exceeds supported range."))?
            / 1000)
    } else {
        Ok(value
            .checked_sub(500)
            .ok_or_else(|| AppError::invalid_state("Rounded value exceeds supported range."))?
            / 1000)
    }
}

impl ReportService {
    pub fn dashboard_overview(database: &Database) -> Result<DashboardOverview, AppError> {
        let (today_revenue, today_gross_profit, today_sales_count) =
            ReportRepository::today_overview(&database.connection)?;
        let (outstanding_debt, available_credit) =
            ReportRepository::customer_balances_totals(&database.connection)?;
        let active_product_count = ReportRepository::active_product_count(&database.connection)?;
        let (low_stock_count, out_of_stock_count) =
            ReportRepository::stock_alert_counts(&database.connection)?;

        Ok(DashboardOverview {
            today_revenue,
            today_gross_profit,
            today_sales_count,
            outstanding_debt,
            available_credit,
            active_product_count,
            low_stock_count,
            out_of_stock_count,
        })
    }

    pub fn dashboard_data(database: &Database) -> Result<DashboardData, AppError> {
        let overview = Self::dashboard_overview(database)?;
        let recent_sales = ReportRepository::recent_sales(&database.connection, 10)?;
        let recent_payments = ReportRepository::recent_payments(&database.connection, 10)?;

        Ok(DashboardData {
            overview,
            recent_sales,
            recent_payments,
        })
    }

    pub fn dashboard_trends(
        database: &Database,
        start: &str,
        end: &str,
    ) -> Result<Vec<crate::models::TrendPoint>, AppError> {
        validate_range(start, end)?;
        let daily = ReportRepository::daily_series(&database.connection, start, end)?;
        Ok(daily
            .into_iter()
            .map(|d| crate::models::TrendPoint {
                period: d.date,
                revenue: d.revenue,
                gross_profit: d.gross_profit,
            })
            .collect())
    }

    pub fn dashboard_trends_monthly(
        database: &Database,
    ) -> Result<Vec<crate::models::TrendPoint>, AppError> {
        ReportRepository::monthly_series(&database.connection)
    }

    pub fn top_selling_products(
        database: &Database,
        start: &str,
        end: &str,
        limit: i64,
        ranking: &str,
    ) -> Result<Vec<crate::models::ProductSalesRow>, AppError> {
        validate_range(start, end)?;
        if !(1..=100).contains(&limit) {
            return Err(AppError::validation(
                "Product ranking limit must be between 1 and 100.",
            ));
        }
        ReportRepository::product_sales_ranked(
            &database.connection,
            start,
            end,
            Some(limit),
            ranking,
        )
    }

    pub fn inventory_alerts(
        database: &Database,
    ) -> Result<Vec<crate::models::StockAlert>, AppError> {
        StockMovementRepository::list_alerts(&database.connection)
    }

    pub fn sales_report(
        database: &Database,
        start: &str,
        end: &str,
    ) -> Result<SalesReport, AppError> {
        validate_range(start, end)?;
        let (
            sales_count,
            total_revenue,
            total_quantity,
            average_sale_value,
            by_day,
            by_product,
            sales,
        ) = ReportRepository::sales_report(&database.connection, start, end)?;
        Ok(SalesReport {
            sales_count,
            total_revenue,
            total_quantity,
            average_sale_value,
            by_day,
            by_product,
            sales,
        })
    }

    pub fn profit_report(
        database: &Database,
        start: &str,
        end: &str,
    ) -> Result<ProfitReport, AppError> {
        validate_range(start, end)?;
        let range = local_day_range("s.created_at");
        let (total_revenue, total_cost_milli) = database.connection.query_row(
            &format!("SELECT COALESCE(SUM(si.subtotal),0),COALESCE(SUM(COALESCE(si.cost_milli_dzd,si.purchase_unit_cost*si.quantity*1000)),0) FROM sales s JOIN sale_items si ON si.sale_id=s.id WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) AND {range}"),
            params![start,end], |r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?)),
        )?;
        let total_cost = round_milli(total_cost_milli)?;
        let total_gross_profit = round_milli(
            total_revenue
                .checked_mul(1000)
                .and_then(|v| v.checked_sub(total_cost_milli))
                .ok_or_else(|| AppError::invalid_state("Profit total exceeds supported range."))?,
        )?;
        let dimension = |predicate: &str| -> Result<i64, AppError> {
            let (revenue,cost):(i64,i64)=database.connection.query_row(&format!("SELECT COALESCE(SUM(si.subtotal),0),COALESCE(SUM(COALESCE(si.cost_milli_dzd,si.purchase_unit_cost*si.quantity*1000)),0) FROM sales s JOIN sale_items si ON si.sale_id=s.id WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) AND {range} AND {predicate}"),params![start,end],|r|Ok((r.get(0)?,r.get(1)?)))?;
            round_milli(
                revenue
                    .checked_mul(1000)
                    .and_then(|v| v.checked_sub(cost))
                    .ok_or_else(|| {
                        AppError::invalid_state("Profit total exceeds supported range.")
                    })?,
            )
        };
        let local_gross_profit = dimension("si.origin_snapshot='local'")?;
        let imported_gross_profit = dimension("si.origin_snapshot='imported'")?;
        let tobacco_gross_profit = dimension("si.product_type_snapshot='tobacco'")?;
        let nuts_gross_profit = dimension("si.product_type_snapshot='nuts'")?;
        let legacy_flexy_profit:i64=database.connection.query_row("SELECT COALESCE(SUM(r.margin_dzd),0)-COALESCE(SUM(v.reversed_margin_dzd),0) FROM flexy_recharges r LEFT JOIN flexy_recharge_reversals v ON v.recharge_id=r.id WHERE date(r.created_at,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let manual_flexy_profit:i64=database.connection.query_row("SELECT COALESCE(SUM(profit_dzd),0) FROM flexy_manual_transactions WHERE date(created_at,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let flexy_gross_profit = legacy_flexy_profit
            .checked_add(manual_flexy_profit)
            .ok_or_else(|| {
                AppError::invalid_state("Flexy profit total exceeds supported range.")
            })?;
        let purchases_total:i64=database.connection.query_row("SELECT COALESCE(SUM(p.total_amount),0) FROM purchases p WHERE NOT EXISTS(SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id=p.id) AND date(p.created_at,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let customer_cash:i64=database.connection.query_row("SELECT COALESCE(SUM(amount),0) FROM payments WHERE date(payment_date,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let legacy_flexy_cash:i64=database.connection.query_row("SELECT COALESCE(SUM(r.cash_collected_dzd),0)-COALESCE(SUM(v.cash_refunded_dzd),0) FROM flexy_recharges r LEFT JOIN flexy_recharge_reversals v ON v.recharge_id=r.id WHERE date(r.created_at,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let manual_flexy_cash:i64=database.connection.query_row("SELECT COALESCE(SUM(total_collected_dzd),0) FROM flexy_manual_transactions WHERE date(created_at,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let flexy_cash = legacy_flexy_cash
            .checked_add(manual_flexy_cash)
            .ok_or_else(|| {
                AppError::invalid_state("Flexy collection total exceeds supported range.")
            })?;
        let supplier_cash:i64=database.connection.query_row("SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE date(payment_date,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let flexy_paid:i64=database.connection.query_row("SELECT COALESCE(SUM(amount_dzd),0) FROM flexy_replenishments WHERE payment_date BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let sale_refunds:i64=database.connection.query_row("SELECT COALESCE(SUM(amount),0) FROM cash_refunds WHERE refund_method='cash' AND date(created_at,'localtime') BETWEEN ?1 AND ?2",params![start,end],|r|r.get(0))?;
        let customer_receivables =
            CustomerRepository::list_with_summary(&database.connection, "", "all")?
                .iter()
                .try_fold(0_i64, |sum, row| sum.checked_add(row.amount_due))
                .ok_or_else(|| {
                    AppError::invalid_state("Customer receivables exceed supported range.")
                })?;
        let supplier_payables =
            SupplierRepository::list_with_summary(&database.connection, "", "all")?
                .iter()
                .try_fold(0_i64, |sum, row| sum.checked_add(row.amount_due))
                .ok_or_else(|| {
                    AppError::invalid_state("Supplier payables exceed supported range.")
                })?;
        let (inventory_value, _) = ReportRepository::inventory_products(&database.connection)?;
        let flexy_prepaid_balance =
            crate::services::FlexyService::summary(database)?.current_balance_dzd;
        let cash_received = customer_cash.checked_add(flexy_cash).ok_or_else(|| {
            AppError::invalid_state("Cash received total exceeds supported range.")
        })?;
        let cash_paid = supplier_cash
            .checked_add(flexy_paid)
            .and_then(|value| value.checked_add(sale_refunds))
            .ok_or_else(|| AppError::invalid_state("Cash paid total exceeds supported range."))?;
        let total_business_gross_profit = total_gross_profit
            .checked_add(flexy_gross_profit)
            .ok_or_else(|| AppError::invalid_state("Gross profit exceeds supported range."))?;

        let margin_bps = if total_revenue > 0 {
            ((i128::from(total_gross_profit) * 10_000) / i128::from(total_revenue))
                .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
        } else {
            0
        };

        let daily = ReportRepository::daily_series(&database.connection, start, end)?;
        let by_day = daily
            .into_iter()
            .map(|d| crate::models::ProfitDayRow {
                date: d.date,
                revenue: d.revenue,
                gross_profit: d.gross_profit,
            })
            .collect();

        let by_product = ReportRepository::product_sales(&database.connection, start, end, None)?;

        Ok(ProfitReport {
            total_revenue,
            total_cost,
            total_gross_profit,
            margin_bps,
            by_day,
            by_product,
            local_gross_profit,
            imported_gross_profit,
            tobacco_gross_profit,
            nuts_gross_profit,
            flexy_gross_profit,
            total_business_gross_profit,
            purchases_total,
            cash_received,
            cash_paid,
            net_recorded_cash_flow: cash_received
                .checked_sub(cash_paid)
                .ok_or_else(|| AppError::invalid_state("Cash flow exceeds supported range."))?,
            customer_receivables,
            supplier_payables,
            inventory_value,
            flexy_prepaid_balance,
        })
    }

    pub fn inventory_report(
        database: &Database,
        start: &str,
        end: &str,
    ) -> Result<InventoryReport, AppError> {
        validate_range(start, end)?;
        let active_product_count = ReportRepository::active_product_count(&database.connection)?;
        let total_stock_quantity = ReportRepository::total_stock_quantity(&database.connection)?;
        let (total_stock_value, products) =
            ReportRepository::inventory_products(&database.connection)?;
        let (stock_increases, stock_decreases) =
            ReportRepository::stock_totals_in_range(&database.connection, start, end)?;

        let all_alerts = StockMovementRepository::list_alerts(&database.connection)?;
        let (low_stock_vec, out_of_stock_vec): (Vec<_>, Vec<_>) = all_alerts
            .into_iter()
            .partition(|a| a.status == "low_stock");

        let movements =
            StockMovementRepository::list_all_in_range(&database.connection, start, end)?;

        Ok(InventoryReport {
            active_product_count,
            total_stock_quantity,
            total_stock_value,
            products,
            stock_increases,
            stock_decreases,
            low_stock: low_stock_vec,
            out_of_stock: out_of_stock_vec,
            movements,
        })
    }

    pub fn customer_financial_report(
        database: &Database,
    ) -> Result<CustomerFinancialReport, AppError> {
        let (total_outstanding_debt, total_available_credit) =
            ReportRepository::customer_balances_totals(&database.connection)?;
        let customers_with_debt = ReportRepository::customers_with_debt(&database.connection)?;
        let customers_with_credit = ReportRepository::customers_with_credit(&database.connection)?;
        let customers = ReportRepository::all_customer_balances(&database.connection)?;
        let start = "1970-01-01";
        let end = "9999-12-31";
        let payment_activity =
            ReportRepository::payments_in_range(&database.connection, start, end, true)?;

        Ok(CustomerFinancialReport {
            total_outstanding_debt,
            total_available_credit,
            customers_with_debt,
            customers_with_credit,
            customers,
            payment_activity,
        })
    }

    pub fn payments_report(
        database: &Database,
        start: &str,
        end: &str,
    ) -> Result<PaymentsReport, AppError> {
        validate_range(start, end)?;
        let (payment_count, total_received, total_allocated) =
            ReportRepository::payment_totals(&database.connection, start, end)?;
        let payments =
            ReportRepository::payments_in_range(&database.connection, start, end, false)?;
        let total_unallocated = payments
            .iter()
            .try_fold(0_i64, |total, payment| {
                total.checked_add(payment.unallocated_amount)
            })
            .ok_or_else(|| {
                AppError::invalid_state("Unallocated payments exceed the supported range.")
            })?;

        Ok(PaymentsReport {
            total_received,
            payment_count,
            total_allocated,
            total_unallocated,
            payments,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        database::Database,
        models::{
            AllocationInput, ConfigureFlexyWalletInput, CustomerInput, FlexyManualTransactionInput,
            FlexyRechargeInput, FlexyReplenishmentInput, ProductClassificationInput,
            ProductCreateInput, PurchaseInput, PurchaseItemInput, RecordPaymentInput,
            SaleCancellationInput, SaleInput, SaleItemInput, SupplierInput, SupplierPaymentInput,
        },
        repositories::ReportRepository,
        services::{
            CustomerService, FlexyService, PaymentService, ProductService, PurchaseService,
            ReportService, SaleService, SupplierPaymentService, SupplierService,
        },
    };

    fn create_product(
        database: &mut Database,
        name: &str,
        price: i64,
        purchase_price: i64,
        stock: i64,
    ) -> crate::models::Product {
        ProductService::create(
            database,
            ProductCreateInput {
                name: name.into(),
                description: None,
                price,
                purchase_price,
                initial_stock: stock,
                min_stock_threshold: 0,
            },
        )
        .expect("product creates")
    }

    fn create_customer(database: &mut Database, name: &str) -> crate::models::Customer {
        CustomerService::create(
            database,
            CustomerInput {
                name: name.into(),
                phone: None,
                address: None,
                notes: None,
            },
        )
        .expect("customer creates")
    }

    fn item(product_id: i64, quantity: i64) -> SaleItemInput {
        SaleItemInput {
            product_id,
            quantity,
            unit_price: None,
        }
    }

    fn sale_input(
        customer_id: Option<i64>,
        items: Vec<SaleItemInput>,
        initial_payment: i64,
    ) -> SaleInput {
        SaleInput {
            customer_id,
            items,
            initial_payment,
            notes: None,
        }
    }

    #[test]
    fn dashboard_overview_returns_today_sales_and_debt() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Ahmed");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("sale creates");

        let overview = ReportService::dashboard_overview(&database).expect("overview");
        assert_eq!(overview.today_revenue, 2000);
        assert_eq!(overview.today_gross_profit, 800);
        assert_eq!(overview.today_sales_count, 1);
        assert_eq!(overview.outstanding_debt, 2000);
        assert_eq!(overview.available_credit, 0);
        assert_eq!(overview.active_product_count, 1);
    }

    #[test]
    fn dashboard_overview_empty_database() {
        let database = Database::in_memory().expect("database initializes");
        let overview = ReportService::dashboard_overview(&database).expect("overview");
        assert_eq!(overview.today_revenue, 0);
        assert_eq!(overview.today_gross_profit, 0);
        assert_eq!(overview.today_sales_count, 0);
        assert_eq!(overview.outstanding_debt, 0);
        assert_eq!(overview.available_credit, 0);
        assert_eq!(overview.active_product_count, 0);
    }

    #[test]
    fn historical_gross_profit_uses_snapshot_costs() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Snapshot", 100, 60, 10);

        let first_sale = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 2)], 0),
        )
        .expect("sale creates");
        assert_eq!(first_sale.items[0].purchase_unit_cost, 60);

        let supplier = SupplierService::create(
            &mut database,
            SupplierInput {
                name: "Snapshot supplier".into(),
                phone: None,
                address: None,
                notes: None,
            },
        )
        .expect("supplier creates");
        PurchaseService::create(
            &mut database,
            PurchaseInput {
                supplier_id: supplier.id,
                items: vec![PurchaseItemInput {
                    product_id: product.id,
                    quantity: 2,
                    unit_purchase_price: 10,
                }],
                initial_payment: 0,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("later purchase changes weighted-average cost");

        assert_eq!(
            ProductService::get(&database, product.id)
                .unwrap()
                .purchase_price,
            50
        );
        let persisted_first_sale =
            SaleService::get(&database, first_sale.sale.id).expect("historical sale reloads");
        assert_eq!(persisted_first_sale.items[0].purchase_unit_cost, 60);

        let second_sale = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 1)], 0),
        )
        .expect("sale after the purchase creates");
        assert_eq!(second_sale.items[0].purchase_unit_cost, 50);

        let report = ReportService::profit_report(&database, "2020-01-01", "2026-12-31")
            .expect("profit report");
        // The first sale keeps cost 60; the later sale snapshots the updated cost 50.
        assert_eq!(report.total_cost, 170);
        assert_eq!(report.total_gross_profit, 130);
        assert_eq!(report.total_revenue, 300);
    }

    #[test]
    fn sales_report_filters_by_date_range() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Customer");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale creates");

        let report = ReportService::sales_report(&database, "2020-01-01", "2026-12-31")
            .expect("sales report");
        assert_eq!(report.sales_count, 1);
        assert_eq!(report.total_revenue, 1000);
        assert_eq!(report.total_quantity, 1);
        assert_eq!(report.average_sale_value, 1000);

        let empty = ReportService::sales_report(&database, "2020-01-01", "2020-01-31")
            .expect("empty sales report");
        assert_eq!(empty.sales_count, 0);
        assert_eq!(empty.total_revenue, 0);
    }

    #[test]
    fn customer_balances_totals_excludes_walk_in_sales() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);

        // Walk-in sale (no customer) - should NOT count as customer debt
        SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 1)], 0),
        )
        .expect("walk-in sale");

        let (debt, credit) =
            ReportRepository::customer_balances_totals(&database.connection).expect("balances");
        assert_eq!(debt, 0);
        assert_eq!(credit, 0);
    }

    #[test]
    fn inventory_report_uses_existing_ledger() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 5);
        ProductService::set_active(&mut database, product.id, false).expect("archive");

        let report = ReportService::inventory_report(&database, "2020-01-01", "2026-12-31")
            .expect("inventory report");
        assert_eq!(report.active_product_count, 0); // archived product not active
        assert_eq!(report.total_stock_quantity, 0);
    }

    #[test]
    fn reports_aggregate_revenue_and_rank_products_by_requested_metric() {
        let mut database = Database::in_memory().expect("database initializes");
        let quantity_winner = create_product(&mut database, "Quantity winner", 1000, 900, 5);
        let profit_winner = create_product(&mut database, "Profit winner", 1500, 100, 5);
        SaleService::create(
            &mut database,
            sale_input(None, vec![item(quantity_winner.id, 2)], 0),
        )
        .expect("first sale");
        SaleService::create(
            &mut database,
            sale_input(None, vec![item(profit_winner.id, 1)], 0),
        )
        .expect("second sale");

        let report = ReportService::sales_report(&database, "2020-01-01", "2026-12-31")
            .expect("sales aggregation");
        assert_eq!(report.sales_count, 2);
        assert_eq!(report.total_revenue, 3500);
        assert_eq!(report.total_quantity, 3);
        assert_eq!(report.average_sale_value, 1750);
        let revenue = ReportService::top_selling_products(
            &database,
            "2020-01-01",
            "2026-12-31",
            10,
            "revenue",
        )
        .expect("revenue ranking");
        let profit = ReportService::top_selling_products(
            &database,
            "2020-01-01",
            "2026-12-31",
            10,
            "gross_profit",
        )
        .expect("profit ranking");
        assert_eq!(revenue[0].product_id, Some(quantity_winner.id));
        assert_eq!(profit[0].product_id, Some(profit_winner.id));
    }

    #[test]
    fn customer_debt_and_credit_follow_allocation_rules_and_payments_are_not_duplicated() {
        let mut database = Database::in_memory().expect("database initializes");
        let debtor = create_customer(&mut database, "Debtor");
        let credit_customer = create_customer(&mut database, "Credit holder");
        let product = create_product(&mut database, "Ledger item", 200, 100, 10);
        let first = SaleService::create(
            &mut database,
            sale_input(Some(debtor.id), vec![item(product.id, 1)], 0),
        )
        .unwrap();
        let second = SaleService::create(
            &mut database,
            sale_input(Some(debtor.id), vec![item(product.id, 1)], 0),
        )
        .unwrap();
        PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: debtor.id,
                amount: 300,
                notes: None,
                allocations: vec![
                    AllocationInput {
                        sale_id: first.sale.id,
                        amount: 200,
                    },
                    AllocationInput {
                        sale_id: second.sale.id,
                        amount: 100,
                    },
                ],
            },
        )
        .expect("allocated payment");
        PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: credit_customer.id,
                amount: 500,
                notes: None,
                allocations: vec![],
            },
        )
        .expect("unallocated credit");

        let financial =
            ReportService::customer_financial_report(&database).expect("financial report");
        assert_eq!(financial.total_outstanding_debt, 100);
        assert_eq!(financial.total_available_credit, 500);
        assert_eq!(
            financial
                .customers
                .iter()
                .find(|c| c.id == debtor.id)
                .unwrap()
                .total_purchases,
            400
        );
        assert_eq!(
            financial
                .customers
                .iter()
                .find(|c| c.id == credit_customer.id)
                .unwrap()
                .available_credit,
            500
        );

        let payments = ReportService::payments_report(&database, "2020-01-01", "2026-12-31")
            .expect("payment report");
        assert_eq!(payments.payment_count, 2);
        assert_eq!(payments.total_received, 800);
        assert_eq!(payments.total_allocated, 300);
        assert_eq!(payments.total_unallocated, 500);
        assert!(payments.payments.iter().any(|p| {
            p.allocation_summary
                .as_deref()
                .unwrap_or_default()
                .contains(&first.sale.sale_number)
        }));
    }

    #[test]
    fn inventory_alerts_and_valuation_exclude_archived_products() {
        let mut database = Database::in_memory().expect("database initializes");
        let empty = create_product(&mut database, "Empty", 1000, 600, 0);
        let low = create_product(&mut database, "Low", 1000, 600, 1);
        let normal = create_product(&mut database, "Normal", 1000, 600, 3);
        let archived = create_product(&mut database, "Archived", 1000, 600, 9);
        database
            .connection
            .execute(
                "UPDATE products SET min_stock_threshold = 2 WHERE id = ?1",
                [low.id],
            )
            .unwrap();
        ProductService::set_active(&mut database, archived.id, false).expect("archive product");

        let report = ReportService::inventory_report(&database, "2020-01-01", "2026-12-31")
            .expect("inventory report");
        assert_eq!(report.total_stock_quantity, 4);
        assert_eq!(report.total_stock_value, 2400);
        assert_eq!(report.out_of_stock.len(), 1);
        assert_eq!(report.out_of_stock[0].product_id, empty.id);
        assert_eq!(report.low_stock.len(), 1);
        assert_eq!(report.low_stock[0].product_id, low.id);
        assert!(report.products.iter().all(|p| p.product_id != archived.id));
        assert!(report.products.iter().any(|p| p.product_id == normal.id));
    }

    #[test]
    fn phase_three_report_dimensions_overlap_without_double_counting_and_reconcile_cash_balances() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Local widget", 100, 60, 10);
        ProductService::set_classification(
            &mut database,
            product.id,
            ProductClassificationInput {
                product_type: "standard".into(),
                origin: Some("local".into()),
                packs_per_carton: None,
                cigarettes_per_pack: None,
                pack_price: None,
                cigarette_price: None,
                nuts_purchase_price_per_kg: None,
                nuts_selling_price_per_kg: None,
            },
        )
        .expect("product origin set");
        let customer = create_customer(&mut database, "Reporting customer");
        let sale = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("sale");
        PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 50,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id: sale.sale.id,
                    amount: 50,
                }],
            },
        )
        .expect("customer cash receipt");

        let supplier = SupplierService::create(
            &mut database,
            SupplierInput {
                name: "Reporting supplier".into(),
                phone: None,
                address: None,
                notes: None,
            },
        )
        .expect("supplier");
        PurchaseService::create(
            &mut database,
            PurchaseInput {
                supplier_id: supplier.id,
                items: vec![PurchaseItemInput {
                    product_id: product.id,
                    quantity: 1,
                    unit_purchase_price: 80,
                }],
                initial_payment: 30,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("purchase and supplier cash payment");

        FlexyService::configure_wallet(
            &mut database,
            ConfigureFlexyWalletInput {
                opening_balance_dzd: 1_000,
            },
        )
        .expect("wallet");
        FlexyService::add_replenishment(
            &mut database,
            FlexyReplenishmentInput {
                amount_dzd: 100,
                payment_date: None,
                notes: None,
            },
        )
        .expect("Flexy cash paid");
        FlexyService::create_recharge(
            &mut database,
            FlexyRechargeInput {
                customer_id: None,
                face_value_dzd: 200,
                margin_mode: None,
                margin_configured_value: None,
                notes: None,
            },
        )
        .expect("Flexy recharge");
        FlexyService::create_manual_transaction(
            &mut database,
            FlexyManualTransactionInput {
                amount_dzd: 1_000,
                profit_dzd: 50,
            },
        )
        .expect("manual Flexy transaction");

        let report = ReportService::profit_report(&database, "2020-01-01", "2029-12-31")
            .expect("combined report");
        assert_eq!(
            (
                report.total_revenue,
                report.total_cost,
                report.total_gross_profit
            ),
            (200, 120, 80)
        );
        assert_eq!(
            (
                report.local_gross_profit,
                report.imported_gross_profit,
                report.tobacco_gross_profit,
                report.nuts_gross_profit
            ),
            (80, 0, 0, 0)
        );
        assert_eq!(
            (
                report.flexy_gross_profit,
                report.total_business_gross_profit
            ),
            (70, 150)
        );
        assert_eq!(
            (
                report.purchases_total,
                report.cash_received,
                report.cash_paid,
                report.net_recorded_cash_flow
            ),
            (80, 1320, 130, 1190)
        );
        assert_eq!(
            (report.customer_receivables, report.supplier_payables),
            (150, 50)
        );
        assert_eq!(
            (report.inventory_value, report.flexy_prepaid_balance),
            (558, 900)
        );

        SupplierPaymentService::record_payment(
            &mut database,
            SupplierPaymentInput {
                supplier_id: supplier.id,
                amount: 20,
                payment_method: "cash".into(),
                notes: None,
                allocations: vec![],
            },
        )
        .expect("later supplier payment");
        let after_payment = ReportService::profit_report(&database, "2020-01-01", "2029-12-31")
            .expect("report after payment");
        assert_eq!(after_payment.supplier_payables, 30);
        assert_eq!(after_payment.cash_paid, 150);
        assert_eq!(
            after_payment.total_business_gross_profit, 150,
            "cash movements do not change gross profit"
        );
    }

    #[test]
    fn sale_refunds_enter_cash_paid_once_by_actual_date_without_changing_active_profit() {
        let mut database = Database::in_memory().expect("database initializes");
        let customer = create_customer(&mut database, "Refund customer");
        let product = create_product(&mut database, "Refunded item", 100, 60, 10);
        let mut cancelled_sales = Vec::new();
        for (index, paid, refunded) in [(0, 100, 100), (1, 50, 20), (2, 30, 0)] {
            let sale = SaleService::create(
                &mut database,
                sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
            )
            .expect("sale");
            PaymentService::record_payment(
                &mut database,
                RecordPaymentInput {
                    customer_id: customer.id,
                    amount: paid,
                    notes: None,
                    allocations: vec![AllocationInput {
                        sale_id: sale.sale.id,
                        amount: paid,
                    }],
                },
            )
            .expect("payment");
            SaleService::cancel(
                &mut database,
                sale.sale.id,
                SaleCancellationInput {
                    reason: format!("Test cancellation {index}"),
                    cash_refunded_amount: refunded,
                },
            )
            .expect("cancellation");
            cancelled_sales.push(sale.sale.id);
        }

        let active_sale = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("active sale");
        PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 100,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id: active_sale.sale.id,
                    amount: 100,
                }],
            },
        )
        .expect("active sale payment");

        let supplier = SupplierService::create(
            &mut database,
            SupplierInput {
                name: "Refund supplier".into(),
                phone: None,
                address: None,
                notes: None,
            },
        )
        .expect("supplier");
        PurchaseService::create(
            &mut database,
            PurchaseInput {
                supplier_id: supplier.id,
                items: vec![PurchaseItemInput {
                    product_id: product.id,
                    quantity: 1,
                    unit_purchase_price: 60,
                }],
                initial_payment: 30,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("supplier payment");
        FlexyService::configure_wallet(
            &mut database,
            ConfigureFlexyWalletInput {
                opening_balance_dzd: 1000,
            },
        )
        .expect("wallet");
        FlexyService::add_replenishment(
            &mut database,
            FlexyReplenishmentInput {
                amount_dzd: 100,
                payment_date: None,
                notes: None,
            },
        )
        .expect("Flexy replenishment");
        FlexyService::create_recharge(
            &mut database,
            FlexyRechargeInput {
                customer_id: None,
                face_value_dzd: 200,
                margin_mode: None,
                margin_configured_value: None,
                notes: None,
            },
        )
        .expect("Flexy collection");

        let today: String = database
            .connection
            .query_row("SELECT date('now','localtime')", [], |row| row.get(0))
            .expect("local date");
        let report = ReportService::profit_report(&database, &today, &today).expect("today report");
        assert_eq!((report.total_revenue, report.total_gross_profit), (100, 40));
        assert_eq!(
            (
                report.cash_received,
                report.cash_paid,
                report.net_recorded_cash_flow
            ),
            (500, 250, 250)
        );
        let refund_entries: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM cash_refunds", [], |row| row.get(0))
            .expect("refund entries");
        assert_eq!(
            refund_entries,
            cancelled_sales.len() as i64,
            "each cancellation contributes its single immutable refund row once"
        );

        let before_refund_date =
            ReportService::profit_report(&database, "1900-01-01", "1900-01-01")
                .expect("outside-range report");
        assert_eq!(
            (
                before_refund_date.cash_paid,
                before_refund_date.cash_received
            ),
            (0, 0)
        );
        assert_eq!(
            (
                before_refund_date.total_revenue,
                before_refund_date.total_gross_profit
            ),
            (0, 0)
        );
    }
}
