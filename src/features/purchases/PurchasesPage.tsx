import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { apiErrorMessage, listPurchases } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Purchase } from "../../types/api";
import { ErrorNotice, PageHeading, PaymentStatusBadge } from "../shared";

export default function PurchasesPage() {
  const { t, language } = useLanguage();
  const [rows, setRows] = useState<Purchase[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState("all");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const money = (n: number) => `${new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ").format(n)} ${t("currencyUnit")}`;
  const refresh = useCallback(async () => {
    setLoading(true);
    try { setRows(await listPurchases(search, status)); setError(""); }
    catch (cause) { setError(`${t("loadFailed")}: ${apiErrorMessage(cause)}`); }
    finally { setLoading(false); }
  }, [search, status, t]);
  useEffect(() => { void refresh(); }, [refresh]);
  return <section>
    <PageHeading title={t("plannedPurchases")} description={t("purchaseHistory")} action={
      <Link className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800" to="/purchases/new">{t("createSupplierPurchase")}</Link>
    } />
    <div className="mb-4 flex flex-wrap gap-3">
      <input aria-label={t("search")} className="min-w-56 flex-1 rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" onChange={e => setSearch(e.target.value)} placeholder={t("searchPurchases")} type="search" value={search} />
      <select aria-label={t("purchasesFilter")} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" onChange={e => setStatus(e.target.value)} value={status}>
        <option value="all">{t("allPurchases")}</option><option value="unpaid">{t("unpaid")}</option><option value="partially_paid">{t("partiallyPaid")}</option><option value="fully_paid">{t("fullyPaid")}</option><option value="cancelled">{t("cancelledPurchases")}</option>
      </select>
    </div>
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
      {loading ? <p className="p-6 text-sm text-slate-500">{t("loading")}</p> : rows.length === 0 ? <p className="p-6 text-sm text-slate-500">{t("noPurchasesFound")}</p> :
        <div className="overflow-x-auto"><table className="w-full min-w-[760px] text-start text-sm">
          <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500"><tr>
            <th className="px-4 py-3 text-start">{t("purchaseNumber")}</th><th className="px-4 py-3 text-start">{t("supplier")}</th>
            <th className="px-4 py-3 text-start">{t("date")}</th><th className="px-4 py-3 text-end">{t("totalAmount")}</th>
            <th className="px-4 py-3 text-end">{t("remainingAmount")}</th><th className="px-4 py-3 text-start">{t("paymentStatus")}</th>
          </tr></thead><tbody className="divide-y divide-slate-100">{rows.map(row => <tr className="hover:bg-slate-50" key={row.id}>
            <td className="px-4 py-3"><Link className="font-medium text-blue-800 hover:underline" to={`/purchases/${row.id}`}>{row.purchaseNumber}</Link></td>
            <td className="px-4 py-3"><Link className="text-blue-800 hover:underline" to={`/suppliers/${row.supplierId}`}>{row.supplierName}</Link></td>
            <td className="px-4 py-3">{new Date(row.createdAt).toLocaleString(language === "ar" ? "ar-DZ" : "fr-DZ")}</td><td className="px-4 py-3 text-end tabular-nums">{money(row.totalAmount)}</td>
            <td className="px-4 py-3 text-end tabular-nums">{money(row.remainingAmount)}</td><td className="px-4 py-3"><PaymentStatusBadge status={row.paymentStatus === "cancelled" ? "cancelled" : row.paymentStatus} /></td>
          </tr>)}</tbody></table></div>}
    </div>
  </section>;
}
