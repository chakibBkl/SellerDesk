import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import { archiveCustomer, createCustomer, listCustomers, reactivateCustomer } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Customer, RecordStatus } from "../../types/api";
import { ErrorNotice, PageHeading, SearchAndStatus, StatusBadge } from "../shared";
import { CustomerForm } from "./CustomerForm";

export default function CustomersPage() {
  const { t } = useLanguage();
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<RecordStatus>("active");
  const [formOpen, setFormOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  const refresh = useCallback(async () => {
    setLoading(true);
    try { setCustomers(await listCustomers(search, status)); setError(""); }
    catch { setError(t("loadFailed")); }
    finally { setLoading(false); }
  }, [search, status, t]);
  useEffect(() => { void refresh(); }, [refresh]);

  async function save(input: Parameters<typeof createCustomer>[0]) {
    await createCustomer(input);
    setFormOpen(false);
    await refresh();
  }

  async function setArchived(customer: Customer, archived: boolean) {
    if (archived && !window.confirm(t("archiveCustomerConfirm"))) return;
    try {
      if (archived) await archiveCustomer(customer.id);
      else await reactivateCustomer(customer.id);
      await refresh();
    } catch { setError(t("unexpectedError")); }
  }

  return <section>
    <PageHeading title={t("customers")} description={t("manageCustomers")} action={<button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800" onClick={() => setFormOpen(true)} type="button">{t("addCustomer")}</button>} />
    <SearchAndStatus onSearch={setSearch} onStatus={setStatus} placeholder={t("searchCustomers")} search={search} status={status} />
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    {!error && <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
      {loading ? <p aria-live="polite" className="p-6 text-sm text-slate-500">{t("loading")}</p> : customers.length === 0 ? <p className="p-6 text-sm text-slate-500">{t("noCustomers")}</p> : <div className="overflow-x-auto"><table className="w-full min-w-[700px] text-start text-sm">
        <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500"><tr><th className="px-4 py-3 text-start">{t("name")}</th><th className="px-4 py-3 text-start">{t("phone")}</th><th className="px-4 py-3 text-start">{t("address")}</th><th className="px-4 py-3 text-start">{t("status")}</th><th className="px-4 py-3 text-end">{t("edit")}</th></tr></thead>
        <tbody className="divide-y divide-slate-100">{customers.map((customer) => { const active = customer.archivedAt === null; return <tr className="hover:bg-slate-50" key={customer.id}>
          <td className="px-4 py-3"><Link className="font-medium text-blue-800 hover:underline" to={`/customers/${customer.id}`}>{customer.name}</Link></td><td className="px-4 py-3">{customer.phone || t("emptyValue")}</td><td className="max-w-xs truncate px-4 py-3">{customer.address || t("emptyValue")}</td><td className="px-4 py-3"><StatusBadge active={active} /></td><td className="px-4 py-3 text-end"><button className="text-sm font-medium text-blue-800 hover:underline" onClick={() => void setArchived(customer, active)} type="button">{active ? t("archive") : t("reactivate")}</button></td>
        </tr>; })}</tbody>
      </table></div>}
    </div>}
    {formOpen && <CustomerForm customer={null} onCancel={() => setFormOpen(false)} onSave={save} />}
  </section>;
}
