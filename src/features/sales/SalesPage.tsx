import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import { listSales, type SaleStatusFilter } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Sale } from "../../types/api";
import { ErrorNotice, PageHeading, PaymentStatusBadge } from "../shared";

export default function SalesPage() {
  const { t, language } = useLanguage();
  const [sales, setSales] = useState<Sale[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<SaleStatusFilter>("all");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      setSales(await listSales(search, status));
      setError("");
    } catch {
      setError(t("loadFailed"));
    } finally {
      setLoading(false);
    }
  }, [search, status, t]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;

  return (
    <section>
      <PageHeading
        title={t("sales")}
        description={t("manageSales")}
        action={
          <Link
            className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800"
            to="/sales/new"
          >
            {t("newSale")}
          </Link>
        }
      />
      <div className="mb-4 flex flex-wrap gap-3">
        <label className="min-w-56 flex-1">
          <span className="sr-only">{t("search")}</span>
          <input
            className="w-full rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm outline-none focus:border-blue-600 focus:ring-2 focus:ring-blue-100"
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("searchSales")}
            type="search"
            value={search}
          />
        </label>
        <select
          aria-label={t("paymentStatus")}
          className="rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm"
          onChange={(event) => setStatus(event.target.value as SaleStatusFilter)}
          value={status}
        >
          <option value="all">{t("allRecords")}</option>
          <option value="unpaid">{t("unpaidSales")}</option>
          <option value="partially_paid">{t("partiallyPaidSales")}</option>
          <option value="fully_paid">{t("paidSales")}</option>
          <option value="cancelled">{t("cancelled")}</option>
        </select>
      </div>
      {error && (
        <div className="mb-4">
          <ErrorNotice>{error}</ErrorNotice>
        </div>
      )}
      {!error && (
        <div className="overflow-hidden rounded-xl border border-slate-200 bg-slate-100">
          {loading ? (
            <p aria-live="polite" className="p-6 text-sm text-slate-500">
              {t("loading")}
            </p>
          ) : sales.length === 0 ? (
            <p className="p-6 text-sm text-slate-500">{t("noSales")}</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full min-w-[900px] text-start text-sm">
                <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="px-4 py-3 text-start">{t("saleNumber")}</th>
                    <th className="px-4 py-3 text-start">{t("saleDate")}</th>
                    <th className="px-4 py-3 text-start">{t("customer")}</th>
                    <th className="px-4 py-3 text-end">{t("totalAmount")}</th>
                    <th className="px-4 py-3 text-end">{t("paidAmount")}</th>
                    <th className="px-4 py-3 text-end">{t("remainingAmount")}</th>
                    <th className="px-4 py-3 text-start">{t("paymentStatus")}</th>
                    <th className="px-4 py-3 text-end">{t("actions")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {sales.map((sale) => (
                    <tr className="hover:bg-slate-50" key={sale.id}>
                      <td className="px-4 py-3">
                        <Link
                          className="font-medium text-blue-800 hover:underline"
                          to={`/sales/${sale.id}`}
                        >
                          {sale.saleNumber}
                        </Link>
                      </td>
                      <td className="px-4 py-3 text-slate-600">
                        {new Date(sale.createdAt).toLocaleString(locale)}
                      </td>
                      <td className="px-4 py-3">
                        {sale.customerName || t("walkInCustomer")}
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {money(sale.totalAmount)}
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {money(sale.paidAmount)}
                      </td>
                      <td className="px-4 py-3 text-end tabular-nums">
                        {money(sale.remainingAmount)}
                      </td>
                      <td className="px-4 py-3">
                        <PaymentStatusBadge status={sale.paymentStatus} />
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
      )}
    </section>
  );
}
