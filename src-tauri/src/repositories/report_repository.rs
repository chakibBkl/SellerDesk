use rusqlite::{Connection, params};

use crate::{
    error::AppError,
    models::{
        CustomerBalanceRow, InventoryProductRow, PaymentRow, ProductSalesRow, RecentSale, Sale,
        TrendPoint,
    },
};

use super::date_range::local_day_range;

const PROFIT_SUBQUERY: &str = "(SELECT COALESCE(SUM(CASE WHEN (si.subtotal*1000-COALESCE(si.cost_milli_dzd,si.purchase_unit_cost*si.quantity*1000)) >= 0 THEN (si.subtotal*1000-COALESCE(si.cost_milli_dzd,si.purchase_unit_cost*si.quantity*1000)+500)/1000 ELSE (si.subtotal*1000-COALESCE(si.cost_milli_dzd,si.purchase_unit_cost*si.quantity*1000)-500)/1000 END), 0) FROM sale_items si WHERE si.sale_id = s.id)";
const QUANTITY_SUBQUERY: &str =
    "(SELECT COALESCE(SUM(si.quantity), 0) FROM sale_items si WHERE si.sale_id = s.id)";
const TODAY_START: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', date('now','localtime') || ' 00:00:00', 'utc')";
const TODAY_END: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', date('now','localtime','+1 day') || ' 00:00:00', 'utc')";

const PAID_SUBQUERY: &str = "COALESCE((SELECT SUM(pa.amount-COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0)";

const CUSTOMER_BALANCE_CTE: &str = "
    WITH customer_balances AS (
        SELECT c.id, c.name, c.phone,
            COALESCE((SELECT SUM(s.total_amount) FROM sales s WHERE s.customer_id = c.id AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)), 0) AS total_purchases,
            COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.customer_id = c.id), 0)-COALESCE((SELECT SUM(r.amount) FROM cash_refunds r WHERE r.customer_id=c.id),0) AS total_payments,
            COALESCE((SELECT SUM(pa.amount-COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa JOIN payments p2 ON pa.payment_id = p2.id WHERE p2.customer_id = c.id AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=pa.sale_id)), 0) AS total_allocated
        FROM customers c
    )
";

pub struct DailyAggregate {
    pub date: String,
    pub revenue: i64,
    pub gross_profit: i64,
    pub sales_count: i64,
    pub quantity: i64,
}

pub struct ReportRepository;

fn round_milli(value: i64) -> Result<i64, AppError> {
    let rounded = if value >= 0 {
        value.checked_add(500)
    } else {
        value.checked_sub(500)
    }
    .ok_or_else(|| AppError::invalid_state("Rounded inventory amount exceeds supported range."))?
        / 1000;
    Ok(rounded)
}

impl ReportRepository {
    pub fn today_overview(connection: &Connection) -> Result<(i64, i64, i64), AppError> {
        let row = connection.query_row(
            &format!(
                "SELECT COALESCE(SUM(s.total_amount), 0),
                        COALESCE(SUM({PROFIT_SUBQUERY}), 0),
                        COUNT(*)
                 FROM sales s
                 WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)
                   AND s.created_at >= {TODAY_START}
                   AND s.created_at < {TODAY_END}"
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(row)
    }

    pub fn active_product_count(connection: &Connection) -> Result<i64, AppError> {
        let count = connection.query_row(
            "SELECT COUNT(*) FROM products WHERE is_active = 1",
            [],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    pub fn stock_alert_counts(connection: &Connection) -> Result<(i64, i64), AppError> {
        connection.query_row(
            "SELECT COALESCE(SUM(CASE WHEN stock_quantity = 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN stock_quantity > 0 AND stock_quantity <= min_stock_threshold THEN 1 ELSE 0 END), 0)
             FROM products WHERE is_active = 1",
            [],
            |row| Ok((row.get(1)?, row.get(0)?)),
        ).map_err(Into::into)
    }

    pub fn inventory_products(
        connection: &Connection,
    ) -> Result<(i64, Vec<InventoryProductRow>), AppError> {
        let mut statement = connection.prepare(
            "SELECT id, name, stock_quantity, purchase_price, min_stock_threshold, product_type, inventory_cost_milli_dzd
             FROM products WHERE is_active = 1 ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(InventoryProductRow {
                product_id: row.get(0)?,
                name: row.get(1)?,
                stock_quantity: row.get(2)?,
                purchase_price: row.get(3)?,
                inventory_value: 0,
                min_stock_threshold: row.get(4)?,
            })
        })?;
        let mut products = rows.collect::<Result<Vec<_>, _>>()?;
        let mut total_value_milli = 0_i64;
        for product in &mut products {
            let (product_type, cached_cost): (String, i64) = connection.query_row(
                "SELECT product_type,inventory_cost_milli_dzd FROM products WHERE id=?1",
                [product.product_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let value_milli = if product_type == "standard" {
                product
                    .stock_quantity
                    .checked_mul(product.purchase_price)
                    .and_then(|v| v.checked_mul(1000))
                    .ok_or_else(|| {
                        AppError::invalid_state("Inventory valuation exceeds the supported range.")
                    })?
            } else {
                cached_cost
            };
            product.inventory_value = round_milli(value_milli)?;
            total_value_milli = total_value_milli.checked_add(value_milli).ok_or_else(|| {
                AppError::invalid_state("Inventory valuation exceeds the supported range.")
            })?;
        }
        Ok((round_milli(total_value_milli)?, products))
    }

    pub fn total_stock_quantity(connection: &Connection) -> Result<i64, AppError> {
        let total = connection.query_row(
            "SELECT COALESCE(SUM(stock_quantity), 0) FROM products WHERE is_active = 1",
            [],
            |row| row.get(0),
        )?;
        Ok(total)
    }

    pub fn product_sales(
        connection: &Connection,
        start: &str,
        end: &str,
        limit: Option<i64>,
    ) -> Result<Vec<ProductSalesRow>, AppError> {
        Self::product_sales_ranked(connection, start, end, limit, "quantity")
    }

    pub fn product_sales_ranked(
        connection: &Connection,
        start: &str,
        end: &str,
        limit: Option<i64>,
        ranking: &str,
    ) -> Result<Vec<ProductSalesRow>, AppError> {
        let range = local_day_range("s.created_at");
        let order = match ranking {
            "quantity" => "quantity_sold DESC, revenue DESC, gross_profit DESC",
            "revenue" => "revenue DESC, quantity_sold DESC, gross_profit DESC",
            "gross_profit" => "gross_profit DESC, revenue DESC, quantity_sold DESC",
            _ => return Err(AppError::validation("Product ranking type is invalid.")),
        };
        let limit_clause = if limit.is_some() { " LIMIT ?3" } else { "" };
        let sql = format!(
            "SELECT si.product_id,
                    COALESCE(MAX(p.name), MAX(si.product_name)) AS product_name,
                    SUM(si.quantity) AS quantity_sold,
                    SUM(si.subtotal) AS revenue,
                    SUM((si.unit_price - si.purchase_unit_cost) * si.quantity) AS gross_profit
             FROM sale_items si
             JOIN sales s ON s.id = si.sale_id
             LEFT JOIN products p ON p.id = si.product_id
             WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) AND {range}
             GROUP BY si.product_id
             ORDER BY {order}{limit_clause}"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = match limit {
            Some(value) => statement.query_map(params![start, end, value], map_product_sales)?,
            None => statement.query_map(params![start, end], map_product_sales)?,
        };
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn sales_report(
        connection: &Connection,
        start: &str,
        end: &str,
    ) -> Result<
        (
            i64,
            i64,
            i64,
            i64,
            Vec<crate::models::SalesDayRow>,
            Vec<ProductSalesRow>,
            Vec<Sale>,
        ),
        AppError,
    > {
        let range = local_day_range("s.created_at");
        let totals = connection.query_row(
            &format!(
                "SELECT COUNT(*), COALESCE(SUM(total_amount), 0)
                      FROM sales s WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) AND {range}"
            ),
            params![start, end],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )?;
        let quantity_range = local_day_range("s.created_at");
        let total_quantity = connection.query_row(
            &format!(
                "SELECT COALESCE(SUM(si.quantity), 0) FROM sale_items si
                      JOIN sales s ON s.id = si.sale_id
                      WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) AND {quantity_range}"
            ),
            params![start, end],
            |row| row.get(0),
        )?;
        let daily = Self::daily_series(connection, start, end)?
            .into_iter()
            .map(|day| crate::models::SalesDayRow {
                date: day.date,
                sales_count: day.sales_count,
                quantity: day.quantity,
                revenue: day.revenue,
            })
            .collect();
        let by_product = Self::product_sales(connection, start, end, None)?;
        let sales = Self::sales_in_range(connection, start, end)?;
        let average_sale_value = if totals.0 > 0 { totals.1 / totals.0 } else { 0 };
        Ok((
            totals.0,
            totals.1,
            total_quantity,
            average_sale_value,
            daily,
            by_product,
            sales,
        ))
    }

    pub fn daily_series(
        connection: &Connection,
        start: &str,
        end: &str,
    ) -> Result<Vec<DailyAggregate>, AppError> {
        let range = local_day_range("s.created_at");
        let sql = format!(
            "WITH RECURSIVE days(d) AS (
                 SELECT date(?1)
                 UNION ALL
                 SELECT date(d, '+1 day') FROM days WHERE d < date(?2)
             ),
             agg AS (
                 SELECT date(s.created_at, 'localtime') AS d,
                        SUM(s.total_amount) AS revenue,
                        SUM({PROFIT_SUBQUERY}) AS gross_profit,
                        COUNT(*) AS sales_count,
                        SUM({QUANTITY_SUBQUERY}) AS quantity
                 FROM sales s
                 WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) AND {range}
                 GROUP BY d
             )
             SELECT days.d, COALESCE(agg.revenue, 0), COALESCE(agg.gross_profit, 0),
                    COALESCE(agg.sales_count, 0), COALESCE(agg.quantity, 0)
             FROM days LEFT JOIN agg ON agg.d = days.d
             ORDER BY days.d"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params![start, end], |row| {
            Ok(DailyAggregate {
                date: row.get(0)?,
                revenue: row.get(1)?,
                gross_profit: row.get(2)?,
                sales_count: row.get(3)?,
                quantity: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn monthly_series(connection: &Connection) -> Result<Vec<TrendPoint>, AppError> {
        let sql = format!(
            "WITH RECURSIVE months(m) AS (
                 SELECT date('now','localtime','start of month','-11 months')
                 UNION ALL
                 SELECT date(m, '+1 month') FROM months
                 WHERE m < date('now','localtime','start of month')
             ),
             agg AS (
                 SELECT strftime('%Y-%m', s.created_at, 'localtime') AS m,
                        SUM(s.total_amount) AS revenue,
                        SUM({PROFIT_SUBQUERY}) AS gross_profit
                 FROM sales s
                 WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)
                   AND s.created_at >= strftime('%Y-%m-%dT%H:%M:%fZ', date('now','localtime','start of month','-11 months') || ' 00:00:00', 'utc')
                   AND s.created_at <  strftime('%Y-%m-%dT%H:%M:%fZ', date('now','localtime','start of month','+1 month') || ' 00:00:00', 'utc')
                 GROUP BY m
             )
             SELECT strftime('%Y-%m', months.m) AS period,
                    COALESCE(agg.revenue, 0), COALESCE(agg.gross_profit, 0)
             FROM months LEFT JOIN agg ON agg.m = strftime('%Y-%m', months.m)
             ORDER BY period"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map([], |row| {
            Ok(TrendPoint {
                period: row.get(0)?,
                revenue: row.get(1)?,
                gross_profit: row.get(2)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn recent_sales(connection: &Connection, limit: i64) -> Result<Vec<RecentSale>, AppError> {
        let sql = format!(
            "SELECT s.id, s.sale_number, c.name AS customer_name, s.total_amount,
                    CASE
                        WHEN {PAID_SUBQUERY} = 0 THEN 'unpaid'
                        WHEN {PAID_SUBQUERY} < s.total_amount THEN 'partially_paid'
                        ELSE 'fully_paid'
                    END AS payment_status,
                    s.created_at
             FROM sales s
             LEFT JOIN customers c ON c.id = s.customer_id
             WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)
             ORDER BY s.created_at DESC, s.id DESC
             LIMIT ?1"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map([limit], |row| {
            Ok(RecentSale {
                id: row.get(0)?,
                sale_number: row.get(1)?,
                customer_name: row.get(2)?,
                total_amount: row.get(3)?,
                payment_status: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn sales_in_range(
        connection: &Connection,
        start: &str,
        end: &str,
    ) -> Result<Vec<Sale>, AppError> {
        let range = local_day_range("s.created_at");
        let sql = format!(
            "SELECT s.id, s.sale_number, s.customer_id, c.name AS customer_name, c.phone AS customer_phone,
                    s.total_amount,
                    {PAID_SUBQUERY} AS paid_amount,
                    s.total_amount - {PAID_SUBQUERY} AS remaining_amount,
                    CASE
                        WHEN {PAID_SUBQUERY} = 0 THEN 'unpaid'
                        WHEN {PAID_SUBQUERY} < s.total_amount THEN 'partially_paid'
                        ELSE 'fully_paid'
                    END AS payment_status,
                    s.notes, s.created_at, s.voided_at
             FROM sales s
             LEFT JOIN customers c ON c.id = s.customer_id
             WHERE s.voided_at IS NULL AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) AND {range}
             ORDER BY s.created_at DESC, s.id DESC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params![start, end], |row| {
            Ok(Sale {
                id: row.get(0)?,
                sale_number: row.get(1)?,
                customer_id: row.get(2)?,
                customer_name: row.get(3)?,
                customer_phone: row.get(4)?,
                total_amount: row.get(5)?,
                paid_amount: row.get(6)?,
                remaining_amount: row.get(7)?,
                payment_status: row.get(8)?,
                notes: row.get(9)?,
                created_at: row.get(10)?,
                voided_at: row.get(11)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn payments_in_range(
        connection: &Connection,
        start: &str,
        end: &str,
        named_only: bool,
    ) -> Result<Vec<PaymentRow>, AppError> {
        let range = local_day_range("p.payment_date");
        let named_clause = if named_only {
            " AND p.customer_id IS NOT NULL"
        } else {
            ""
        };
        let sql = format!(
            "SELECT p.id, p.customer_id, c.name AS customer_name, p.amount,
                    COALESCE((SELECT SUM(pa.amount) FROM payment_allocations pa WHERE pa.payment_id = p.id), 0) AS allocated_amount,
                    p.payment_date,
                    (SELECT group_concat(s.sale_number || ': ' || pa.amount, ', ')
                     FROM payment_allocations pa JOIN sales s ON s.id = pa.sale_id WHERE pa.payment_id = p.id)
             FROM payments p
             LEFT JOIN customers c ON c.id = p.customer_id
             WHERE {range}{named_clause}
             ORDER BY p.payment_date DESC, p.id DESC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params![start, end], |row| {
            let amount: i64 = row.get(3)?;
            let allocated_amount: i64 = row.get(4)?;
            Ok(PaymentRow {
                id: row.get(0)?,
                customer_id: row.get(1)?,
                customer_name: row.get(2)?,
                amount,
                allocated_amount,
                unallocated_amount: amount - allocated_amount,
                payment_date: row.get(5)?,
                allocation_summary: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn recent_payments(
        connection: &Connection,
        limit: i64,
    ) -> Result<Vec<PaymentRow>, AppError> {
        let mut statement = connection.prepare(
            "SELECT p.id, p.customer_id, c.name AS customer_name, p.amount,
                    COALESCE((SELECT SUM(pa.amount) FROM payment_allocations pa WHERE pa.payment_id = p.id), 0) AS allocated_amount,
                    p.payment_date,
                    (SELECT group_concat(s.sale_number || ': ' || pa.amount, ', ')
                     FROM payment_allocations pa JOIN sales s ON s.id = pa.sale_id WHERE pa.payment_id = p.id)
             FROM payments p
             LEFT JOIN customers c ON c.id = p.customer_id
             ORDER BY p.payment_date DESC, p.id DESC
             LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            let amount: i64 = row.get(3)?;
            let allocated_amount: i64 = row.get(4)?;
            Ok(PaymentRow {
                id: row.get(0)?,
                customer_id: row.get(1)?,
                customer_name: row.get(2)?,
                amount,
                allocated_amount,
                unallocated_amount: amount - allocated_amount,
                payment_date: row.get(5)?,
                allocation_summary: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn payment_totals(
        connection: &Connection,
        start: &str,
        end: &str,
    ) -> Result<(i64, i64, i64), AppError> {
        let range = local_day_range("p.payment_date");
        let row = connection.query_row(
            &format!(
                "SELECT COUNT(*), COALESCE(SUM(p.amount), 0),
                        COALESCE(SUM((SELECT COALESCE(SUM(pa.amount), 0) FROM payment_allocations pa WHERE pa.payment_id = p.id)), 0)
                 FROM payments p
                 WHERE {range}"
            ),
            params![start, end],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(row)
    }

    pub fn stock_totals_in_range(
        connection: &Connection,
        start: &str,
        end: &str,
    ) -> Result<(i64, i64), AppError> {
        let range = local_day_range("created_at");
        let row = connection.query_row(
            &format!(
                "SELECT
                    COALESCE(SUM(CASE WHEN movement_type IN ('initial_stock','manual_increase') THEN quantity_change ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN movement_type IN ('manual_decrease','sale') THEN quantity_change ELSE 0 END), 0)
                 FROM stock_movements
                 WHERE {range}"
            ),
            params![start, end],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(row)
    }

    pub fn customer_balances_totals(connection: &Connection) -> Result<(i64, i64), AppError> {
        let row = connection.query_row(
            &format!(
                "{CUSTOMER_BALANCE_CTE}
                 SELECT 
                     COALESCE(SUM(MAX(total_purchases - total_allocated, 0)), 0),
                     COALESCE(SUM(CASE WHEN total_purchases - total_payments < 0 THEN MAX(total_payments - total_allocated, 0) ELSE 0 END), 0)
                 FROM customer_balances"
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(row)
    }

    pub fn customers_with_debt(
        connection: &Connection,
    ) -> Result<Vec<CustomerBalanceRow>, AppError> {
        let mut statement = connection.prepare(
            &format!(
                "{CUSTOMER_BALANCE_CTE}
                 SELECT id, name, phone,
                         MAX(total_purchases - total_allocated, 0) AS remaining_debt,
                         total_purchases,
                         CASE WHEN total_purchases - total_payments < 0 THEN MAX(total_payments - total_allocated, 0) ELSE 0 END AS available_credit
                 FROM customer_balances
                 WHERE MAX(total_purchases - total_allocated, 0) > 0
                 ORDER BY remaining_debt DESC, name COLLATE NOCASE, id"
            ),
        )?;
        let rows = statement.query_map([], |row| {
            Ok(CustomerBalanceRow {
                id: row.get(0)?,
                name: row.get(1)?,
                phone: row.get(2)?,
                remaining_debt: row.get(3)?,
                total_purchases: row.get(4)?,
                available_credit: row.get(5)?,
                payment_status: if row.get::<_, i64>(3)? > 0 {
                    "partially_paid".to_owned()
                } else {
                    "unpaid".to_owned()
                },
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn customers_with_credit(
        connection: &Connection,
    ) -> Result<Vec<CustomerBalanceRow>, AppError> {
        let mut statement = connection.prepare(
            &format!(
                "{CUSTOMER_BALANCE_CTE}
                 SELECT id, name, phone,
                         MAX(total_purchases - total_allocated, 0) AS remaining_debt,
                         total_purchases,
                         CASE WHEN total_purchases - total_payments < 0 THEN MAX(total_payments - total_allocated, 0) ELSE 0 END AS available_credit
                 FROM customer_balances
                 WHERE total_purchases - total_payments < 0 AND MAX(total_payments - total_allocated, 0) > 0
                 ORDER BY available_credit DESC, name COLLATE NOCASE, id"
            ),
        )?;
        let rows = statement.query_map([], |row| {
            Ok(CustomerBalanceRow {
                id: row.get(0)?,
                name: row.get(1)?,
                phone: row.get(2)?,
                remaining_debt: row.get(3)?,
                total_purchases: row.get(4)?,
                available_credit: row.get(5)?,
                payment_status: "fully_paid".to_owned(),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn all_customer_balances(
        connection: &Connection,
    ) -> Result<Vec<CustomerBalanceRow>, AppError> {
        let mut statement = connection.prepare(&format!(
            "{CUSTOMER_BALANCE_CTE}
             SELECT id, name, phone, MAX(total_purchases - total_allocated, 0), total_purchases,
                    CASE WHEN total_purchases - total_payments < 0 THEN MAX(total_payments - total_allocated, 0) ELSE 0 END,
                    CASE WHEN total_purchases = 0 THEN 'no_purchases'
                         WHEN total_allocated = 0 THEN 'unpaid'
                         WHEN total_allocated < total_purchases THEN 'partially_paid'
                         ELSE 'fully_paid' END
             FROM customer_balances ORDER BY name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map([], |row| {
            Ok(CustomerBalanceRow {
                id: row.get(0)?,
                name: row.get(1)?,
                phone: row.get(2)?,
                remaining_debt: row.get(3)?,
                total_purchases: row.get(4)?,
                available_credit: row.get(5)?,
                payment_status: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}

fn map_product_sales(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProductSalesRow> {
    Ok(ProductSalesRow {
        product_id: row.get(0)?,
        product_name: row.get(1)?,
        quantity_sold: row.get(2)?,
        revenue: row.get(3)?,
        gross_profit: row.get(4)?,
    })
}
