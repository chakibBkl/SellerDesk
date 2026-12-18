import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import {
  getDashboardData,
  getDashboardTrends,
  getDashboardTrendsMonthly,
  getInventoryAlerts,
  getTopSellingProducts,
  getProfitReport,
  type DashboardData,
  type ProductSalesRow,
  type TrendPoint,
  type ProfitReport,
} from "../../lib/api";
import type { StockAlert } from "../../types/api";
import { useLanguage } from "../../lib/i18n";
import { ErrorNotice, PageHeading, StockBadge } from "../shared";
import { SimpleBarChart } from "../../components/common/SimpleBarChart";
import { StatCard } from "../../components/common/StatCard";

type ProductRanking = "quantity" | "revenue" | "gross_profit";

function dashboardDates(range: "7d" | "30d" | "12m") {
  const end = new Date();
  const start = new Date(end);
  if (range === "7d") start.setDate(start.getDate() - 6);
  else if (range === "30d") start.setDate(start.getDate() - 29);
  else { start.setMonth(start.getMonth() - 11); start.setDate(1); }
  const format = (date: Date) => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
  return [format(start), format(end)] as const;
}

export default function DashboardPage() {
  const { t, language } = useLanguage();
  const [data, setData] = useState<DashboardData | null>(null);
  const [trends, setTrends] = useState<TrendPoint[]>([]);
  const [monthlyTrends, setMonthlyTrends] = useState<TrendPoint[]>([]);
  const [topProducts, setTopProducts] = useState<ProductSalesRow[]>([]);
  const [alerts, setAlerts] = useState<StockAlert[]>([]);
  const [profitSummary,setProfitSummary]=useState<ProfitReport|null>(null);
  const [productRanking, setProductRanking] = useState<ProductRanking>("quantity");
  const [range, setRange] = useState<"7d" | "30d" | "12m">("30d");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;

  const rangeLabels: Record<string, string> = {
    "7d": t("last7Days"),
    "30d": t("last30Days"),
    "12m": t("last12Months"),
  };

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const [dashboard, monthly, alertsData] = await Promise.all([
        getDashboardData(),
        getDashboardTrendsMonthly(),
        getInventoryAlerts(),
      ]);
      setData(dashboard);
      setMonthlyTrends(monthly);
      setAlerts(alertsData);
      setError("");
    } catch {
      setError(t("loadFailed"));
    } finally {
      setLoading(false);
    }
  }, [t]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    let active = true;
    const [start, end] = dashboardDates(range);
    const jobs: Promise<unknown>[] = [
      getProfitReport(start,end).then((summary)=>{if(active)setProfitSummary(summary);}),
      getTopSellingProducts(start, end, 10, productRanking).then((rows) => {
        if (active) setTopProducts(rows);
      }),
    ];
    if (range !== "12m") jobs.push(getDashboardTrends(start, end).then((rows) => {
      if (active) setTrends(rows);
    }));
    Promise.all(jobs).catch(() => { if (active) setError(t("loadFailed")); });
    return () => { active = false; };
  }, [range, productRanking, t]);

  const trendData = range === "12m" ? monthlyTrends : trends;

  const localDateTime = (isoString: string) =>
    new Date(isoString).toLocaleString(locale, {
      year: "numeric",
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });

  if (error) {
    return (
      <section>
        <PageHeading title={t("dashboard")} description={t("todaysOverview")} />
        <ErrorNotice>{error}</ErrorNotice>
      </section>
    );
  }

  if (!data) {
    return (
      <section>
        <PageHeading title={t("dashboard")} description={t("todaysOverview")} />
        <p className="p-6 text-sm text-slate-500">{loading ? t("loading") : t("noData")}</p>
      </section>
    );
  }

  const { overview, recentSales, recentPayments } = data;

  return (
    <section className="space-y-6">
      <PageHeading title={t("dashboard")} description={t("todaysOverview")} />

      {/* Overview cards */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
        <StatCard
          title={t("todaysSales")}
          value={money(overview.todayRevenue)}
        />
        <StatCard title={t("todaysGrossProfit")} value={money(overview.todayGrossProfit)} />
        <StatCard
          title={t("salesCount")}
          value={overview.todaySalesCount.toString()}
        />
        <StatCard
          title={t("outstandingDebt")}
          value={money(overview.outstandingDebt)}
        />
        <StatCard
          title={t("availableCredit")}
          value={money(overview.availableCredit)}
        />
        <StatCard
          title={t("activeProducts")}
          value={overview.activeProductCount.toString()}
        />
        <StatCard title={t("lowStockProducts")} value={overview.lowStockCount.toString()} />
        <StatCard title={t("outOfStockProducts")} value={overview.outOfStockCount.toString()} />
      </div>

      {profitSummary&&<section className="space-y-3"><h2 className="text-base font-semibold">{t("businessReconciliation")}</h2><p className="text-xs text-slate-600">{t("profitDimensionsOverlap")}</p><div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard title={t("totalBusinessGrossProfit")} value={money(profitSummary.totalBusinessGrossProfit)}/><StatCard title={t("localGrossProfit")} value={money(profitSummary.localGrossProfit)}/><StatCard title={t("importedGrossProfit")} value={money(profitSummary.importedGrossProfit)}/><StatCard title={t("tobaccoGrossProfit")} value={money(profitSummary.tobaccoGrossProfit)}/><StatCard title={t("nutsGrossProfit")} value={money(profitSummary.nutsGrossProfit)}/><StatCard title={t("flexyGrossProfit")} value={money(profitSummary.flexyGrossProfit)}/><StatCard title={t("purchasesTotal")} value={money(profitSummary.purchasesTotal)}/><StatCard title={t("cashReceived")} value={money(profitSummary.cashReceived)}/><StatCard title={t("cashPaid")} value={money(profitSummary.cashPaid)}/><StatCard title={t("netRecordedCashFlow")} value={money(profitSummary.netRecordedCashFlow)}/><StatCard title={t("customerReceivables")} value={money(profitSummary.customerReceivables)}/><StatCard title={t("supplierPayables")} value={money(profitSummary.supplierPayables)}/><StatCard title={t("inventoryValuation")} value={money(profitSummary.inventoryValue)}/><StatCard title={t("currentFlexyBalance")} value={money(profitSummary.flexyPrepaidBalance)}/>
      </div></section>}

      {/* Trends chart */}
      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <h2 className="text-base font-semibold text-slate-900">
            {t("salesAndProfitTrends")}
          </h2>
          <div className="flex gap-1">
            {(["7d", "30d", "12m"] as const).map((key) => (
              <button
                key={key}
                onClick={() => setRange(key)}
                className={`px-3 py-1 text-xs rounded-md border ${
                  range === key
                    ? "border-blue-600 bg-blue-50 text-blue-700"
                    : "border-slate-200 bg-slate-100 text-slate-600 hover:bg-slate-50"
                }`}
              >
                {rangeLabels[key]}
              </button>
            ))}
          </div>
        </div>
        {trendData.length === 0 ? (
          <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
        ) : (
          <SimpleBarChart
            data={trendData.map((point) => ({
              ...point,
              period: new Date(`${point.period.length === 7 ? `${point.period}-01` : point.period}T00:00:00`).toLocaleDateString(locale, point.period.length === 7 ? { month: "short", year: "2-digit" } : { month: "numeric", day: "numeric" }),
            }))}
            revenueLabel={t("totalRevenue")}
            grossProfitLabel={t("grossProfit")}
            ariaLabel={t("salesAndProfitTrends")}
          />
        )}
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        {/* Top-selling products */}
        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
          <div className="mb-4 flex items-start justify-between gap-3">
            <div>
              <h2 className="text-base font-semibold text-slate-900">{t("topSellingProducts")}</h2>
              <div className="mt-2 flex flex-wrap gap-1">
                {(["quantity", "revenue", "gross_profit"] as const).map((ranking) => (
                  <button key={ranking} type="button" onClick={() => setProductRanking(ranking)} className={`rounded border px-2 py-1 text-xs ${productRanking === ranking ? "border-blue-700 bg-blue-50 text-blue-800" : "border-slate-200 text-slate-600"}`}>
                    {t(ranking === "quantity" ? "rankByQuantity" : ranking === "revenue" ? "rankByRevenue" : "rankByGrossProfit")}
                  </button>
                ))}
              </div>
            </div>
            <Link
              className="text-sm font-medium text-blue-700 hover:underline"
              to="/products"
            >
              {t("openProduct")}
            </Link>
          </div>
          {topProducts.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-start text-sm">
                <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="px-4 py-3 text-start">{t("name")}</th>
                    <th className="px-4 py-3 text-end">{t("quantitySold")}</th>
                    <th className="px-4 py-3 text-end">{t("revenueGenerated")}</th>
                    <th className="px-4 py-3 text-end">{t("grossProfit")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {topProducts.map((product) => (
                    <tr className="hover:bg-slate-50" key={product.productId}>
                      <td className="px-4 py-3">
                        <Link
                          className="font-medium text-blue-800 hover:underline"
                          to={`/products/${product.productId}`}
                        >
                          {product.productName}
                        </Link>
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {product.quantitySold}
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {money(product.revenue)}
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {money(product.grossProfit)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        {/* Inventory alerts */}
        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
          <div className="mb-4 flex items-start justify-between gap-3">
            <h2 className="text-base font-semibold text-slate-900">{t("inventoryAlerts")}</h2>
            <Link
              className="text-sm font-medium text-blue-700 hover:underline"
              to="/products"
            >
              {t("openInventory")}
            </Link>
          </div>
          {alerts.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">{t("noStockMovements")}</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-start text-sm">
                <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="px-4 py-3 text-start">{t("name")}</th>
                    <th className="px-4 py-3 text-end">{t("currentStock")}</th>
                    <th className="px-4 py-3 text-end">{t("minStockThreshold")}</th>
                    <th className="px-4 py-3 text-start">{t("stockStatus")}</th>
                    <th className="px-4 py-3 text-end">{t("actions")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {alerts.map((alert) => (
                    <tr className="hover:bg-slate-50" key={alert.productId}>
                      <td className="px-4 py-3">
                        <Link
                          className="font-medium text-blue-800 hover:underline"
                          to={`/products/${alert.productId}`}
                        >
                          {alert.name}
                        </Link>
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {alert.stockQuantity}
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {alert.minStockThreshold}
                      </td>
                      <td className="px-4 py-3">
                        <StockBadge
                          stockQuantity={alert.stockQuantity}
                          minStockThreshold={alert.minStockThreshold}
                        />
                      </td>
                      <td className="px-4 py-3 text-end">
                        <Link
                          className="text-sm font-medium text-blue-800 hover:underline"
                          to={`/products/${alert.productId}`}
                        >
                          {t("openProduct")}
                        </Link>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>

      {/* Recent activity */}
      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("recentActivity")}</h2>
        <div className="grid gap-6 lg:grid-cols-2">
          <div>
            <h3 className="mb-3 text-sm font-semibold text-slate-700">{t("recentSales")}</h3>
            {recentSales.length === 0 ? (
              <p className="py-2 text-sm text-slate-500">{t("noSales")}</p>
            ) : (
              <div className="space-y-2">
                {recentSales.map((sale) => (
                  <div
                    key={sale.id}
                    className="flex items-start justify-between gap-3 px-3 py-2 rounded-lg hover:bg-slate-50"
                  >
                    <div className="min-w-0 flex-1">
                      <Link
                        className="font-medium text-blue-800 hover:underline"
                        to={`/sales/${sale.id}`}
                      >
                        {sale.saleNumber}
                      </Link>
                      <p className="mt-0.5 text-xs text-slate-500">
                        {sale.customerName || t("walkInCustomer")}
                      </p>
                      <p className="mt-0.5 text-xs text-slate-500">
                        {localDateTime(sale.createdAt)}
                      </p>
                    </div>
                    <div className="text-right">
                      <p className="text-sm font-medium text-slate-900 tabular-nums">
                        {money(sale.totalAmount)}
                      </p>
                      <span
                        className={`inline-flex mt-1 rounded-full px-2 py-0.5 text-xs font-medium ${
                          sale.paymentStatus === "fully_paid"
                            ? "bg-emerald-50 text-emerald-800"
                            : sale.paymentStatus === "partially_paid"
                              ? "bg-amber-50 text-amber-800"
                              : "bg-red-50 text-red-800"
                        }`}
                      >
                          {t(sale.paymentStatus === "fully_paid" ? "fullyPaid" : sale.paymentStatus === "partially_paid" ? "partiallyPaid" : "unpaid")}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
          <div>
            <h3 className="mb-3 text-sm font-semibold text-slate-700">{t("recentPayments")}</h3>
            {recentPayments.length === 0 ? (
              <p className="py-2 text-sm text-slate-500">{t("noPayments")}</p>
            ) : (
              <div className="space-y-2">
                {recentPayments.map((payment) => (
                  <div
                    key={payment.id}
                    className="flex items-start justify-between gap-3 px-3 py-2 rounded-lg hover:bg-slate-50"
                  >
                    <div className="min-w-0 flex-1">
                      <p className="font-medium text-slate-900">
                        {payment.customerId ? <Link className="font-medium text-blue-800 hover:underline" to={`/customers/${payment.customerId}`}>{payment.customerName || t("customer")}</Link> : t("walkInCustomer")}
                      </p>
                      <p className="mt-0.5 text-xs text-slate-500">
                        {localDateTime(payment.paymentDate)}
                      </p>
                    </div>
                    <div className="text-right">
                      <p className="text-sm font-medium text-slate-900 tabular-nums">
                        {money(payment.amount)}
                      </p>
                      <p className="mt-0.5 text-xs text-slate-500 text-slate-500">
                        {t("allocatedAmount")}: {money(payment.allocatedAmount)}
                      </p>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
