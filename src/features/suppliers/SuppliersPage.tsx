import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import { apiErrorMessage, archiveSupplier, createSupplier, listSuppliersWithSummary, reactivateSupplier } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { RecordStatus, SupplierInput, SupplierListItem } from "../../types/api";
import { ErrorNotice, PageHeading, SearchAndStatus, StatusBadge } from "../shared";
import { SupplierForm } from "./SupplierForm";

export default function SuppliersPage() {
  const { t, language } = useLanguage();
  const [rows, setRows] = useState<SupplierListItem[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<RecordStatus>("active");
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const money = (n: number) => `${new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ").format(n)} ${t("currencyUnit")}`;
  const refresh = useCallback(async () => {
    setLoading(true);
    try { setRows(await listSuppliersWithSummary(search, status)); setError(""); }
    catch (cause) { setError(`${t("loadFailed")}: ${apiErrorMessage(cause)}`); }
    finally { setLoading(false); }
  }, [search, status, t]);
  useEffect(() => { void refresh(); }, [refresh]);
  async function save(input: SupplierInput) { await createSupplier(input); setEditing(false); await refresh(); }
  async function toggle(row: SupplierListItem) {
    const active = row.archivedAt === null;
    if (active && !window.confirm(t("supplierArchiveConfirm"))) return;
    try { active ? await archiveSupplier(row.id) : await reactivateSupplier(row.id); await refresh(); }
    catch { setError(t("unexpectedError")); }
  }
  return <section>
    <PageHeading title={t("plannedSuppliers")} description={t("supplierManagementDescription")} action={
      <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800" onClick={() => setEditing(true)} type="button">{t("addSupplier")}</button>
    } />
    <SearchAndStatus onSearch={setSearch} onStatus={setStatus} placeholder={t("searchSuppliers")} search={search} status={status} />
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
      {loading ? <p className="p-6 text-sm text-slate-500">{t("loading")}</p> : rows.length === 0 ? <p className="p-6 text-sm text-slate-500">{t("noSuppliers")}</p> :
        <div className="overflow-x-auto"><table className="w-full min-w-[800px] text-start text-sm">
          <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500"><tr>
            <th className="px-4 py-3 text-start">{t("supplier")}</th><th className="px-4 py-3 text-start">{t("phone")}</th>
            <th className="px-4 py-3 text-end">{t("totalPurchases")}</th><th className="px-4 py-3 text-end">{t("remainingPayable")}</th>
            <th className="px-4 py-3 text-end">{t("availableCredit")}</th><th className="px-4 py-3 text-start">{t("status")}</th><th className="px-4 py-3 text-end">{t("actions")}</th>
          </tr></thead><tbody className="divide-y divide-slate-100">{rows.map(row => <tr className="hover:bg-slate-50" key={row.id}>
            <td className="px-4 py-3"><Link className="font-medium text-blue-800 hover:underline" to={`/suppliers/${row.id}`}>{row.name}</Link></td>
            <td className="px-4 py-3">{row.phone || t("emptyValue")}</td><td className="px-4 py-3 text-end tabular-nums">{money(row.totalPurchases)}</td>
            <td className="px-4 py-3 text-end tabular-nums">{money(row.remainingPurchaseBalance)}</td><td className="px-4 py-3 text-end tabular-nums">{money(row.availableCredit)}</td>
            <td className="px-4 py-3"><StatusBadge active={!row.archivedAt} /></td><td className="px-4 py-3 text-end">
              <button className="text-sm font-medium text-blue-800 hover:underline" onClick={() => void toggle(row)} type="button">{row.archivedAt ? t("reactivate") : t("archive")}</button>
            </td>
          </tr>)}</tbody></table></div>}
    </div>
    {editing && <SupplierForm onCancel={() => setEditing(false)} onSave={save} supplier={null} />}
  </section>;
}
