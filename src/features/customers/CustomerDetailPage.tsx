import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";

import { archiveCustomer, getCustomer, reactivateCustomer, updateCustomer } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Customer } from "../../types/api";
import { ErrorNotice, Field, PageHeading, StatusBadge } from "../shared";
import { CustomerForm } from "./CustomerForm";

export default function CustomerDetailPage() {
  const { id } = useParams();
  const { t, language } = useLanguage();
  const [customer, setCustomer] = useState<Customer | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [editing, setEditing] = useState(false);

  async function refresh() {
    if (!id || !/^\d+$/.test(id)) { setError(t("loadFailed")); setLoading(false); return; }
    try { setCustomer(await getCustomer(Number(id))); setError(""); }
    catch { setError(t("loadFailed")); }
    finally { setLoading(false); }
  }
  useEffect(() => { void refresh(); }, [id]);

  async function save(input: Parameters<typeof updateCustomer>[1]) {
    if (!customer) return;
    setCustomer(await updateCustomer(customer.id, input));
    setEditing(false);
  }
  async function toggleArchive() {
    if (!customer) return;
    const active = customer.archivedAt === null;
    if (active && !window.confirm(t("archiveCustomerConfirm"))) return;
    try { setCustomer(active ? await archiveCustomer(customer.id) : await reactivateCustomer(customer.id)); }
    catch { setError(t("unexpectedError")); }
  }

  if (loading) return <p aria-live="polite" className="text-sm text-slate-500">{t("loading")}</p>;
  if (!customer) return <section><div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/customers">{t("backToList")}</Link></div><ErrorNotice>{error || t("loadFailed")}</ErrorNotice></section>;
  const active = customer.archivedAt === null;
  return <section>
    <div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/customers">{t("backToList")}</Link></div>
    <PageHeading title={customer.name} description={t("customerDetails")} action={<div className="flex gap-2"><button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => setEditing(true)} type="button">{t("edit")}</button><button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => void toggleArchive()} type="button">{active ? t("archive") : t("reactivate")}</button></div>} />
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    <dl className="grid gap-5 rounded-xl border border-slate-200 bg-white p-6 sm:grid-cols-2">
      <Field label={t("name")} value={customer.name} /><Field label={t("status")} value={<StatusBadge active={active} />} />
      <Field label={t("phone")} value={customer.phone} /><Field label={t("address")} value={customer.address} />
      <Field label={t("notes")} value={customer.notes} /><Field label={t("createdAt")} value={new Date(customer.createdAt).toLocaleString(language === "ar" ? "ar-DZ" : "fr-DZ")} />
      <Field label={t("updatedAt")} value={new Date(customer.updatedAt).toLocaleString(language === "ar" ? "ar-DZ" : "fr-DZ")} />
    </dl>
    {editing && <CustomerForm customer={customer} onCancel={() => setEditing(false)} onSave={save} />}
  </section>;
}
