import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import {
  getCustomerFinancialReport,
  getInventoryReport,
  getPaymentsReport,
  getProfitReport,
  getSalesReport,
  type CustomerFinancialReport,
  type InventoryReport,
  type PaymentsReport,
  type ProfitReport,
  type SalesReport,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { TranslationKey } from "../../lib/translations";
import { ErrorNotice, PageHeading } from "../shared";
import { StatCard } from "../../components/common/StatCard";
import { SimpleBarChart } from "../../components/common/SimpleBarChart";

const FORMATTER_OPTS = {
  year: "numeric",
  month: "short",
  day: "numeric",
} as const;

const localDateInput = (date: Date) => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;

export default function ReportsPage() {
  const { t, language } = useLanguage();
  const [activeTab, setActiveTab] = useState<"sales" | "profit" | "inventory" | "customer" | "payments">(
    "sales"
  );
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  // Report data
  const [salesReport, setSalesReport] = useState<SalesReport | null>(null);
  const [profitReport, setProfitReport] = useState<ProfitReport | null>(null);
  const [inventoryReport, setInventoryReport] = useState<InventoryReport | null>(null);
  const [customerReport, setCustomerReport] = useState<CustomerFinancialReport | null>(null);
  const [paymentsReport, setPaymentsReport] = useState<PaymentsReport | null>(null);
  const [rangePreset,setRangePreset]=useState<"daily"|"weekly"|"monthly"|"custom">("monthly");

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;

  const tabLabels: Record<string, string> = {
    sales: t("salesReport"),
    profit: t("grossProfitReport"),
    inventory: t("inventoryReport"),
    customer: t("customerFinancialReport"),
    payments: t("paymentsReport"),
  };

  const defaultStart = () => {
    const d = new Date();
    d.setDate(1);
    return localDateInput(d);
  };
  const defaultEnd = () => localDateInput(new Date());

  function choosePreset(preset:"daily"|"weekly"|"monthly"|"custom"){
    setRangePreset(preset);
    if(preset==="custom")return;
    const end=new Date();const start=new Date(end);
    if(preset==="daily")start.setHours(0,0,0,0);
    if(preset==="weekly"){start.setDate(start.getDate()-start.getDay());start.setHours(0,0,0,0);}
    if(preset==="monthly")start.setDate(1);
    setStartDate(localDateInput(start));setEndDate(localDateInput(end));
  }

  useEffect(() => {
    setStartDate(defaultStart());
    setEndDate(defaultEnd());
  }, []);

  const localDate = (isoString: string) =>
    new Date(/^\d{4}-\d{2}-\d{2}$/.test(isoString) ? `${isoString}T00:00:00` : isoString).toLocaleDateString(locale, FORMATTER_OPTS);

  const runReport = useCallback(async () => {
    if (!startDate || !endDate) return;
    setLoading(true);
    setError("");
    try {
      switch (activeTab) {
        case "sales":
          setSalesReport(await getSalesReport(startDate, endDate));
          break;
        case "profit":
          setProfitReport(await getProfitReport(startDate, endDate));
          break;
        case "inventory":
          setInventoryReport(await getInventoryReport(startDate, endDate));
          break;
        case "customer":
          setCustomerReport(await getCustomerFinancialReport());
          break;
        case "payments":
          setPaymentsReport(await getPaymentsReport(startDate, endDate));
          break;
      }
    } catch {
      setError(t("loadFailed"));
    } finally {
      setLoading(false);
    }
  }, [activeTab, startDate, endDate, t]);

  useEffect(() => {
    void runReport();
  }, [runReport]);

  return (
    <section className="space-y-6">
      <PageHeading title={t("reports")} description={t("filterByDateRange")} />

      {error && <ErrorNotice>{error}</ErrorNotice>}

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <div className="mb-3 flex flex-wrap gap-2">{(["daily","weekly","monthly","custom"] as const).map(p=><button className={`rounded-md border px-3 py-1.5 text-xs ${rangePreset===p?"border-blue-700 bg-blue-50 text-blue-800":"border-slate-300 bg-white text-slate-700"}`} key={p} onClick={()=>choosePreset(p)} type="button">{t(p)}</button>)}</div>
        <div className="mb-4 flex flex-wrap gap-4">
          <div className="flex-1 min-w-[200px]">
            <label className="block text-xs font-medium text-slate-700 mb-1">
              {t("startDate")}
            </label>
            <input
              className="w-full rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm outline-none focus:border-blue-600 focus:ring-2 focus:ring-blue-100"
              type="date"
              value={startDate}
              onChange={(e) => setStartDate(e.target.value)}
            />
          </div>
          <div className="flex-1 min-w-[200px]">
            <label className="block text-xs font-medium text-slate-700 mb-1">
              {t("endDate")}
            </label>
            <input
              className="w-full rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm outline-none focus:border-blue-600 focus:ring-2 focus:ring-blue-100"
              type="date"
              value={endDate}
              onChange={(e) => setEndDate(e.target.value)}
            />
          </div>
          <button
            onClick={() => void runReport()}
            className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800 mt-[32px]"
            type="button"
          >
            {t("selectDateRange")}
          </button>
        </div>

        <div className="flex gap-2 overflow-x-auto pb-2">
          {(["sales", "profit", "inventory", "customer", "payments"] as const).map((tab) => (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={`whitespace-nowrap px-4 py-2 rounded-lg text-sm font-medium transition-colors ${
                activeTab === tab
                  ? "bg-blue-700 text-white"
                  : "bg-slate-100 border border-slate-200 text-slate-700 hover:bg-slate-50"
              }`}
            >
              {tabLabels[tab]}
            </button>
          ))}
        </div>
      </div>

      {loading && (
        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
          <p className="p-6 text-sm text-slate-500">{t("loadingReport")}</p>
        </div>
      )}

      {!loading && activeTab === "sales" && <SalesReportView report={salesReport} t={t} money={money} localDate={localDate} />}
      {!loading && activeTab === "profit" && <ProfitReportView report={profitReport} t={t} money={money} localDate={localDate} />}
      {!loading && activeTab === "inventory" && <InventoryReportView report={inventoryReport} t={t} money={money} localDate={localDate} />}
      {!loading && activeTab === "customer" && <CustomerReportView report={customerReport} t={t} money={money} localDate={localDate} />}
      {!loading && activeTab === "payments" && <PaymentsReportView report={paymentsReport} t={t} money={money} localDate={localDate} />}
    </section>
  );
}

interface ReportViewProps {
  t: (key: TranslationKey) => string;
  money: (value: number) => string;
  localDate: (isoString: string) => string;
}

function SalesReportView({
  report,
  t,
  money,
  localDate,
}: ReportViewProps & { report: SalesReport | null }) {
  if (!report) return <div className="p-6 text-sm text-slate-500">{t("noData")}</div>;

  return (
    <div className="space-y-6">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard title={t("numberOfSales")} value={report.salesCount.toString()} />
        <StatCard title={t("totalSalesRevenue")} value={money(report.totalRevenue)} />
        <StatCard title={t("totalQuantitiesSold")} value={report.totalQuantity.toString()} />
        <StatCard title={t("averageSaleValue")} value={money(report.averageSaleValue)} />
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("salesByDay")}</h2>
        {report.byDay.length === 0 ? (
          <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
        ) : (
          <SimpleBarChart
            data={report.byDay.map((d) => ({
              period: localDate(d.date),
              revenue: d.revenue,
              grossProfit: 0,
            }))}
            revenueLabel={t("totalRevenue")}
            grossProfitLabel={t("grossProfit")}
            ariaLabel={t("salesByDay")}
          />
        )}
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("salesByProduct")}</h2>
        {report.byProduct.length === 0 ? (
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
                {report.byProduct.map((p) => (
                  <tr className="hover:bg-slate-50" key={p.productId}>
                    <td className="px-4 py-3">{p.productName}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{p.quantitySold}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.revenue)}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.grossProfit)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("recentSales")}</h2>
        {report.sales.length === 0 ? (
          <p className="py-4 text-sm text-slate-500">{t("noSales")}</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-start text-sm">
              <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="px-4 py-3 text-start">{t("saleNumber")}</th>
                  <th className="px-4 py-3 text-start">{t("date")}</th>
                  <th className="px-4 py-3 text-start">{t("customer")}</th>
                  <th className="px-4 py-3 text-end">{t("totalAmount")}</th>
                  <th className="px-4 py-3 text-start">{t("paymentStatus")}</th>
                  <th className="px-4 py-3 text-end">{t("actions")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {report.sales.map((sale) => (
                  <tr className="hover:bg-slate-50" key={sale.id}>
                    <td className="px-4 py-3">
                      <Link
                        className="font-medium text-blue-800 hover:underline"
                        to={`/sales/${sale.id}`}
                      >
                        {sale.saleNumber}
                      </Link>
                    </td>
                    <td className="px-4 py-3 text-slate-600">{localDate(sale.createdAt)}</td>
                    <td className="px-4 py-3">
                      {sale.customerName || t("walkInCustomer")}
                    </td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(sale.totalAmount)}</td>
                    <td className="px-4 py-3">
                      <span
                        className={`inline-flex rounded-full px-2.5 py-1 text-xs font-medium ${
                          sale.paymentStatus === "fully_paid"
                            ? "bg-emerald-50 text-emerald-800"
                            : sale.paymentStatus === "partially_paid"
                              ? "bg-amber-50 text-amber-800"
                              : "bg-red-50 text-red-800"
                        }`}
                      >
                        {t(sale.paymentStatus === "fully_paid" ? "fullyPaid" : sale.paymentStatus === "partially_paid" ? "partiallyPaid" : "unpaid")}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-end">
                      <Link
                        className="text-sm font-medium text-blue-800 hover:underline"
                        to={`/sales/${sale.id}`}
                      >
                        {t("viewSale")}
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
  );
}

function ProfitReportView({
  report,
  t,
  money,
  localDate,
}: ReportViewProps & { report: ProfitReport | null }) {
  if (!report) return <div className="p-6 text-sm text-slate-500">{t("noData")}</div>;

  const margin = report.totalRevenue > 0 ? (report.marginBps / 100).toFixed(1) : "0.0";

  return (
    <div className="space-y-6">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard title={t("totalRevenue")} value={money(report.totalRevenue)} />
        <StatCard title={t("totalCostOfGoodsSold")} value={money(report.totalCost)} />
        <StatCard title={t("totalGrossProfit")} value={money(report.totalGrossProfit)} />
        <StatCard title={t("grossProfitMargin")} value={`${margin}%`} />
      </div>
      <section className="space-y-3"><h2 className="text-base font-semibold">{t("businessReconciliation")}</h2><p className="text-xs text-slate-600">{t("profitDimensionsOverlap")}</p>
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
          <StatCard title={t("localGrossProfit")} value={money(report.localGrossProfit)}/><StatCard title={t("importedGrossProfit")} value={money(report.importedGrossProfit)}/><StatCard title={t("tobaccoGrossProfit")} value={money(report.tobaccoGrossProfit)}/><StatCard title={t("nutsGrossProfit")} value={money(report.nutsGrossProfit)}/>
          <StatCard title={t("flexyGrossProfit")} value={money(report.flexyGrossProfit)}/><StatCard title={t("totalBusinessGrossProfit")} value={money(report.totalBusinessGrossProfit)}/><StatCard title={t("purchasesTotal")} value={money(report.purchasesTotal)}/><StatCard title={t("cashReceived")} value={money(report.cashReceived)}/>
          <StatCard title={t("cashPaid")} value={money(report.cashPaid)}/><StatCard title={t("netRecordedCashFlow")} value={money(report.netRecordedCashFlow)}/><StatCard title={t("customerReceivables")} value={money(report.customerReceivables)}/><StatCard title={t("supplierPayables")} value={money(report.supplierPayables)}/>
          <StatCard title={t("inventoryValuation")} value={money(report.inventoryValue)}/><StatCard title={t("currentFlexyBalance")} value={money(report.flexyPrepaidBalance)}/>
        </div>
      </section>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("grossProfitByProduct")}</h2>
        {report.byProduct.length === 0 ? (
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
                {report.byProduct.map((p) => (
                  <tr className="hover:bg-slate-50" key={p.productId}>
                    <td className="px-4 py-3">{p.productName}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{p.quantitySold}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.revenue)}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.grossProfit)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("grossProfitTrends")}</h2>
        {report.byDay.length === 0 ? (
          <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
        ) : (
          <SimpleBarChart
            data={report.byDay.map((d) => ({
              period: localDate(d.date),
              revenue: d.revenue,
              grossProfit: d.grossProfit,
            }))}
            revenueLabel={t("totalRevenue")}
            grossProfitLabel={t("grossProfit")}
            ariaLabel={t("grossProfitTrends")}
          />
        )}
      </div>
    </div>
  );
}

function InventoryReportView({
  report,
  t,
  money,
  localDate,
}: ReportViewProps & { report: InventoryReport | null }) {
  if (!report) return <div className="p-6 text-sm text-slate-500">{t("noData")}</div>;

  return (
    <div className="space-y-6">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard title={t("activeProductCount")} value={report.activeProductCount.toString()} />
        <StatCard title={t("totalCurrentStock")} value={report.totalStockQuantity.toString()} />
        <StatCard title={t("inventoryValuation")} value={money(report.totalStockValue)} />
        <StatCard title={t("stockIncreases")} value={report.stockIncreases.toString()} />
        <StatCard title={t("stockDecreases")} value={report.stockDecreases.toString()} />
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm lg:col-span-2">
          <h2 className="mb-4 text-base font-semibold text-slate-900">{t("currentStock")}</h2>
          {report.products.length === 0 ? <p className="py-4 text-sm text-slate-500">{t("noData")}</p> : (
            <div className="overflow-x-auto"><table className="w-full text-start text-sm">
              <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500"><tr>
                <th className="px-4 py-3 text-start">{t("name")}</th><th className="px-4 py-3 text-end">{t("currentStock")}</th><th className="px-4 py-3 text-end">{t("weightedAverageCost")}</th><th className="px-4 py-3 text-end">{t("inventoryValuation")}</th>
              </tr></thead><tbody className="divide-y divide-slate-100">{report.products.map((p) => <tr key={p.productId}>
                <td className="px-4 py-3"><Link className="text-blue-800 hover:underline" to={`/products/${p.productId}`}>{p.name}</Link></td><td className="px-4 py-3 text-end tabular-nums">{p.stockQuantity}</td><td className="px-4 py-3 text-end tabular-nums">{money(p.purchasePrice)}</td><td className="px-4 py-3 text-end tabular-nums">{money(p.inventoryValue)}</td>
              </tr>)}</tbody>
            </table></div>
          )}
        </div>
        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
          <h2 className="mb-4 text-base font-semibold text-slate-900">{t("lowStockProducts")}</h2>
          {report.lowStock.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-start text-sm">
                <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="px-4 py-3 text-start">{t("name")}</th>
                    <th className="px-4 py-3 text-end">{t("currentStock")}</th>
                    <th className="px-4 py-3 text-end">{t("minStockThreshold")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {report.lowStock.map((p) => (
                    <tr className="hover:bg-slate-50" key={p.productId}>
                      <td className="px-4 py-3"><Link className="text-blue-800 hover:underline" to={`/products/${p.productId}`}>{p.name}</Link></td>
                      <td className="px-4 py-3 text-end tabular-nums">{p.stockQuantity}</td>
                      <td className="px-4 py-3 text-end tabular-nums">{p.minStockThreshold}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
          <h2 className="mb-4 text-base font-semibold text-slate-900">{t("outOfStockProducts")}</h2>
          {report.outOfStock.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-start text-sm">
                <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="px-4 py-3 text-start">{t("name")}</th>
                    <th className="px-4 py-3 text-end">{t("currentStock")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {report.outOfStock.map((p) => (
                    <tr className="hover:bg-slate-50" key={p.productId}>
                      <td className="px-4 py-3"><Link className="text-blue-800 hover:underline" to={`/products/${p.productId}`}>{p.name}</Link></td>
                      <td className="px-4 py-3 text-end tabular-nums">{p.stockQuantity}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("inventoryMovements")}</h2>
        {report.movements.length === 0 ? (
          <p className="py-4 text-sm text-slate-500">{t("noStockMovements")}</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-start text-sm">
              <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="px-4 py-3 text-start">{t("date")}</th>
                  <th className="px-4 py-3 text-start">{t("movementType")}</th>
                  <th className="px-4 py-3 text-end">{t("movementQuantity")}</th>
                  <th className="px-4 py-3 text-start">{t("movementReason")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {report.movements.map((m) => (
                  <tr className="hover:bg-slate-50" key={m.id}>
                    <td className="px-4 py-3 text-slate-600">{localDate(m.createdAt)}</td>
                    <td className="px-4 py-3">{m.movementType}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{m.quantityChange}</td>
                    <td className="px-4 py-3">{m.reason}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}

function CustomerReportView({
  report,
  t,
  money,
  localDate,
}: ReportViewProps & { report: CustomerFinancialReport | null }) {
  if (!report) return <div className="p-6 text-sm text-slate-500">{t("noData")}</div>;

  return (
    <div className="space-y-6">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard title={t("outstandingDebt")} value={money(report.totalOutstandingDebt)} />
        <StatCard title={t("availableCredit")} value={money(report.totalAvailableCredit)} />
        <StatCard title={t("customersWithOutstandingBalances")} value={report.customersWithDebt.length.toString()} />
        <StatCard title={t("customersWithAvailableCredit")} value={report.customersWithCredit.length.toString()} />
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("customerPurchaseTotals")}</h2>
        {report.customers.length === 0 ? <p className="py-4 text-sm text-slate-500">{t("noData")}</p> : (
          <div className="overflow-x-auto"><table className="w-full text-start text-sm">
            <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500"><tr>
              <th className="px-4 py-3 text-start">{t("customer")}</th><th className="px-4 py-3 text-end">{t("totalPurchases")}</th><th className="px-4 py-3 text-end">{t("remainingDebt")}</th><th className="px-4 py-3 text-end">{t("availableCredit")}</th>
            </tr></thead><tbody className="divide-y divide-slate-100">{report.customers.map((customer) => <tr key={customer.id}>
              <td className="px-4 py-3"><Link className="text-blue-800 hover:underline" to={`/customers/${customer.id}`}>{customer.name}</Link></td><td className="px-4 py-3 text-end tabular-nums">{money(customer.totalPurchases)}</td><td className="px-4 py-3 text-end tabular-nums">{money(customer.remainingDebt)}</td><td className="px-4 py-3 text-end tabular-nums">{money(customer.availableCredit)}</td>
            </tr>)}</tbody>
          </table></div>
        )}
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
          <h2 className="mb-4 text-base font-semibold text-slate-900">{t("customersWithOutstandingBalances")}</h2>
          {report.customersWithDebt.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-start text-sm">
                <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="px-4 py-3 text-start">{t("name")}</th>
                    <th className="px-4 py-3 text-end">{t("totalPurchases")}</th>
                    <th className="px-4 py-3 text-end">{t("remainingDebt")}</th>
                    <th className="px-4 py-3 text-start">{t("paymentStatus")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {report.customersWithDebt.map((c) => (
                    <tr className="hover:bg-slate-50" key={c.id}>
                      <td className="px-4 py-3"><Link className="text-blue-800 hover:underline" to={`/customers/${c.id}`}>{c.name}</Link></td>
                      <td className="px-4 py-3 text-end tabular-nums">{money(c.totalPurchases)}</td>
                      <td className="px-4 py-3 text-end tabular-nums">{money(c.remainingDebt)}</td>
                      <td className="px-4 py-3">{t(c.paymentStatus === "partially_paid" ? "partiallyPaid" : "unpaid")}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
          <h2 className="mb-4 text-base font-semibold text-slate-900">{t("customersWithAvailableCredit")}</h2>
          {report.customersWithCredit.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">{t("noData")}</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-start text-sm">
                <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="px-4 py-3 text-start">{t("name")}</th>
                    <th className="px-4 py-3 text-end">{t("totalPurchases")}</th>
                    <th className="px-4 py-3 text-end">{t("availableCredit")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {report.customersWithCredit.map((c) => (
                    <tr className="hover:bg-slate-50" key={c.id}>
                      <td className="px-4 py-3"><Link className="text-blue-800 hover:underline" to={`/customers/${c.id}`}>{c.name}</Link></td>
                      <td className="px-4 py-3 text-end tabular-nums">{money(c.totalPurchases)}</td>
                      <td className="px-4 py-3 text-end tabular-nums">{money(c.availableCredit)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("customerPaymentActivity")}</h2>
        {report.paymentActivity.length === 0 ? (
          <p className="py-4 text-sm text-slate-500">{t("noPayments")}</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-start text-sm">
              <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="px-4 py-3 text-start">{t("customer")}</th>
                  <th className="px-4 py-3 text-end">{t("amount")}</th>
                  <th className="px-4 py-3 text-end">{t("allocatedAmount")}</th>
                  <th className="px-4 py-3 text-end">{t("unallocatedCustomerCredit")}</th>
                  <th className="px-4 py-3 text-start">{t("paymentAllocations")}</th>
                  <th className="px-4 py-3 text-start">{t("date")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {report.paymentActivity.map((p) => (
                  <tr className="hover:bg-slate-50" key={p.id}>
                    <td className="px-4 py-3">{p.customerId ? <Link className="text-blue-800 hover:underline" to={`/customers/${p.customerId}`}>{p.customerName || t("customer")}</Link> : t("walkInCustomer")}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.amount)}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.allocatedAmount)}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.unallocatedAmount)}</td>
                    <td className="px-4 py-3">{p.allocationSummary || t("emptyValue")}</td>
                    <td className="px-4 py-3 text-slate-600">{localDate(p.paymentDate)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}

function PaymentsReportView({
  report,
  t,
  money,
  localDate,
}: ReportViewProps & { report: PaymentsReport | null }) {
  if (!report) return <div className="p-6 text-sm text-slate-500">{t("noData")}</div>;

  return (
    <div className="space-y-6">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard title={t("totalCashPayments")} value={money(report.totalReceived)} />
        <StatCard title={t("numberOfPayments")} value={report.paymentCount.toString()} />
        <StatCard title={t("allocatedPaymentAmounts")} value={money(report.totalAllocated)} />
        <StatCard title={t("unallocatedCustomerCredit")} value={money(report.totalUnallocated)} />
      </div>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
        <h2 className="mb-4 text-base font-semibold text-slate-900">{t("paymentHistory")}</h2>
        {report.payments.length === 0 ? (
          <p className="py-4 text-sm text-slate-500">{t("noPayments")}</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-start text-sm">
              <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="px-4 py-3 text-start">{t("customer")}</th>
                  <th className="px-4 py-3 text-end">{t("amount")}</th>
                  <th className="px-4 py-3 text-end">{t("allocatedAmount")}</th>
                  <th className="px-4 py-3 text-end">{t("unallocatedCustomerCredit")}</th>
                  <th className="px-4 py-3 text-start">{t("paymentAllocations")}</th>
                  <th className="px-4 py-3 text-start">{t("date")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {report.payments.map((p) => (
                  <tr className="hover:bg-slate-50" key={p.id}>
                    <td className="px-4 py-3">{p.customerId ? <Link className="text-blue-800 hover:underline" to={`/customers/${p.customerId}`}>{p.customerName || t("customer")}</Link> : t("walkInCustomer")}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.amount)}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.allocatedAmount)}</td>
                    <td className="px-4 py-3 text-end tabular-nums">{money(p.unallocatedAmount)}</td>
                    <td className="px-4 py-3">{p.allocationSummary || t("emptyValue")}</td>
                    <td className="px-4 py-3 text-slate-600">{localDate(p.paymentDate)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
