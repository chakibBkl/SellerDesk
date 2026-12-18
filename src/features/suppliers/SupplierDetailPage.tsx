import { useCallback, useEffect, useState, type FormEvent } from "react";
import { Link, useParams } from "react-router-dom";
import {
  apiErrorMessage, applySupplierCredit, archiveSupplier, getSupplier, getSupplierFinancialSummary, listPurchases,
  listSupplierOutstandingPurchases, listSupplierPayments, recordSupplierPayment, reactivateSupplier, updateSupplier,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { OutstandingPurchase, Purchase, Supplier, SupplierFinancialSummary, SupplierPayment } from "../../types/api";
import { ErrorNotice, Field, PageHeading, StatusBadge } from "../shared";
import { SupplierForm } from "./SupplierForm";

export default function SupplierDetailPage() {
  const { id } = useParams();
  const supplierId = Number(id);
  const { t, language } = useLanguage();
  const [supplier, setSupplier] = useState<Supplier | null>(null);
  const [summary, setSummary] = useState<SupplierFinancialSummary | null>(null);
  const [purchases, setPurchases] = useState<Purchase[]>([]);
  const [payments, setPayments] = useState<SupplierPayment[]>([]);
  const [outstanding, setOutstanding] = useState<OutstandingPurchase[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [editing, setEditing] = useState(false);
  const [dialog, setDialog] = useState<"payment" | "credit" | null>(null);
  const [amount, setAmount] = useState(0);
  const [method, setMethod] = useState("cash");
  const [notes, setNotes] = useState("");
  const [saving, setSaving] = useState(false);
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const money = (n: number) => `${new Intl.NumberFormat(locale).format(n)} ${t("currencyUnit")}`;
  const refresh = useCallback(async () => {
    if (!Number.isSafeInteger(supplierId) || supplierId <= 0) { setError(t("loadFailed")); setLoading(false); return; }
    try {
      const [s, sum, p, pay, o] = await Promise.all([
        getSupplier(supplierId), getSupplierFinancialSummary(supplierId), listPurchases("", "all", supplierId),
        listSupplierPayments(supplierId), listSupplierOutstandingPurchases(supplierId),
      ]);
      setSupplier(s); setSummary(sum); setPurchases(p); setPayments(pay); setOutstanding(o); setError("");
    } catch (cause) { setError(`${t("loadFailed")}: ${apiErrorMessage(cause)}`); }
    finally { setLoading(false); }
  }, [supplierId, t]);
  useEffect(() => { void refresh(); }, [refresh]);
  async function toggleArchive() {
    if (!supplier) return;
    try {
      const archived = supplier.archivedAt === null;
      if (archived && !window.confirm(t("supplierArchiveConfirm"))) return;
      const updated = archived
        ? await archiveSupplier(supplier.id)
        : await reactivateSupplier(supplier.id);
      setSupplier(updated); await refresh();
    } catch { setError(t("unexpectedError")); }
  }
  async function save(input: Parameters<typeof updateSupplier>[1]) {
    if (!supplier) return;
    setSupplier(await updateSupplier(supplier.id, input)); setEditing(false);
  }
  async function submitPayment(event: FormEvent<HTMLFormElement>) {
    event.preventDefault(); setSaving(true); setError("");
    try {
      if (dialog === "payment") {
        await recordSupplierPayment({ supplierId, amount, paymentMethod: method, notes: notes.trim() || null, allocations: [] });
        setNotice(t("supplierPaymentRecorded"));
      } else {
        await applySupplierCredit({ supplierId, allocations: [] });
        setNotice(t("supplierCreditApplied"));
      }
      setDialog(null); setAmount(0); setNotes(""); await refresh();
    } catch { setError(t("unexpectedError")); }
    finally { setSaving(false); }
  }
  async function submitCredit() {
    setSaving(true); setError("");
    try {
      await applySupplierCredit({ supplierId, allocations: [] });
      setDialog(null); setNotice(t("supplierCreditApplied")); await refresh();
    } catch { setError(t("unexpectedError")); }
    finally { setSaving(false); }
  }
  if (loading) return <p className="text-sm text-slate-500">{t("loading")}</p>;
  if (!supplier || !summary) return <section><Link className="mb-4 block text-sm text-blue-800" to="/suppliers">{t("backToList")}</Link><ErrorNotice>{error || t("loadFailed")}</ErrorNotice></section>;
  const active = supplier.archivedAt === null;
  return <section>
    <div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/suppliers">{t("backToList")}</Link></div>
    <PageHeading title={supplier.name} description={t("supplierDetails")} action={<div className="flex flex-wrap gap-2">
      <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => setEditing(true)} type="button">{t("edit")}</button>
      <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => void toggleArchive()} type="button">{active ? t("archive") : t("reactivate")}</button>
      <Link aria-disabled={!active} className={`rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white ${active ? "" : "pointer-events-none opacity-50"}`} to={active ? "/purchases/new" : "#"}>{t("createSupplierPurchase")}</Link>
    </div>} />
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    {notice && <p className="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-800" role="status">{notice}</p>}
    {!active && <p className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-800">{t("archivedSupplierBlocked")}</p>}
    <dl className="grid gap-5 rounded-xl border border-slate-200 bg-white p-6 sm:grid-cols-2">
      <Field label={t("status")} value={<StatusBadge active={active} />} /><Field label={t("phone")} value={supplier.phone} />
      <Field label={t("address")} value={supplier.address} /><Field label={t("notes")} value={supplier.notes} />
      <Field label={t("createdAt")} value={new Date(supplier.createdAt).toLocaleString(locale)} /><Field label={t("updatedAt")} value={new Date(supplier.updatedAt).toLocaleString(locale)} />
    </dl>
    <div className="mt-6">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3"><h2 className="text-base font-semibold">{t("supplierBalance")}</h2><div className="flex flex-wrap gap-2">
        <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" disabled={!active} onClick={() => setDialog("payment")} type="button">{t("recordSupplierPayment")}</button>
        <button className="rounded-lg border border-emerald-600 px-4 py-2 text-sm font-medium text-emerald-800 disabled:opacity-50" disabled={!active || summary.unallocatedAmount <= 0 || outstanding.length === 0} onClick={() => setDialog("credit")} type="button">{t("applySupplierCredit")}</button>
      </div></div>
      <dl className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {[[t("totalPurchases"), summary.totalPurchases], [t("totalPayments"), summary.totalPayments], [t("remainingPayable"), summary.remainingPurchaseBalance], [t("availableCredit"), summary.availableCredit]].map(([label, value]) =>
          <div className="rounded-xl border border-slate-200 bg-white p-4" key={String(label)}><dt className="text-xs uppercase tracking-wide text-slate-500">{label}</dt><dd className="mt-1 text-lg font-semibold tabular-nums">{money(Number(value))}</dd></div>)}
      </dl>
      <p className="mt-2 text-xs text-slate-500">{t("supplierAccountSeparate")} {t("supplierCreditHint")}</p>
    </div>
    <section className="mt-6 rounded-xl border border-slate-200 bg-white p-5">
      <h2 className="font-semibold">{t("purchaseHistory")}</h2>
      {purchases.length === 0 ? <p className="mt-3 text-sm text-slate-500">{t("supplierNoPurchases")}</p> : <div className="mt-3 overflow-x-auto"><table className="w-full min-w-[640px] text-start text-sm">
        <thead className="text-xs uppercase text-slate-500"><tr><th className="py-2 text-start">{t("purchaseNumber")}</th><th className="py-2 text-start">{t("date")}</th><th className="py-2 text-end">{t("totalAmount")}</th><th className="py-2 text-end">{t("remainingAmount")}</th><th className="py-2" /></tr></thead>
        <tbody className="divide-y divide-slate-100">{purchases.map(p => <tr key={p.id}><td className="py-2"><Link className="text-blue-800 hover:underline" to={`/purchases/${p.id}`}>{p.purchaseNumber}</Link></td><td>{new Date(p.createdAt).toLocaleString(locale)}</td><td className="text-end tabular-nums">{money(p.totalAmount)}</td><td className="text-end tabular-nums">{money(p.remainingAmount)}</td><td className="text-end"><Link className="text-blue-800 hover:underline" to={`/purchases/${p.id}`}>{t("viewSale")}</Link></td></tr>)}</tbody>
      </table></div>}
    </section>
    <section className="mt-5 rounded-xl border border-slate-200 bg-white p-5">
      <h2 className="font-semibold">{t("supplierPayments")}</h2>
      {payments.length === 0 ? <p className="mt-3 text-sm text-slate-500">{t("noPayments")}</p> : <div className="mt-3 overflow-x-auto"><table className="w-full min-w-[720px] text-start text-sm">
        <thead className="text-xs uppercase text-slate-500"><tr><th className="py-2 text-start">{t("paymentDate")}</th><th className="py-2 text-start">{t("paymentMethod")}</th><th className="py-2 text-end">{t("paidAmount")}</th><th className="py-2 text-end">{t("allocatedAmount")}</th><th className="py-2 text-end">{t("unallocatedCredit")}</th><th className="py-2 text-start">{t("paymentAllocations")}</th></tr></thead>
        <tbody className="divide-y divide-slate-100">{payments.map(p => <tr key={p.id}><td className="py-2">{new Date(p.paymentDate).toLocaleString(locale)}</td><td>{p.paymentMethod === "cash" ? t("cashPayment") : p.paymentMethod === "bank_transfer" ? t("paymentBankTransfer") : t("paymentOther")}</td><td className="text-end tabular-nums">{money(p.amount)}</td><td className="text-end tabular-nums">{money(p.allocatedAmount)}</td><td className="text-end tabular-nums">{money(p.unallocatedAmount)}</td><td className="ps-2">{p.allocations.map(a => <Link className="me-2 block text-blue-800 hover:underline" key={a.id} to={`/purchases/${a.purchaseId}`}>{a.purchaseNumber}: {money(a.amount)}{a.reversedAmount > 0 ? ` · ${t("reversedAmount")}: ${money(a.reversedAmount)}` : ""}</Link>)}</td></tr>)}</tbody>
      </table></div>}
    </section>
    {editing && <SupplierForm onCancel={() => setEditing(false)} onSave={save} supplier={supplier} />}
    {dialog && <div className="fixed inset-0 z-30 flex items-center justify-center bg-slate-950/40 p-4" role="presentation"><section aria-modal="true" className="w-full max-w-lg rounded-xl bg-white p-6" role="dialog">
      <h2 className="text-lg font-semibold">{dialog === "payment" ? t("recordSupplierPayment") : t("applySupplierCredit")}</h2>
      {dialog === "payment" ? <form className="mt-4 space-y-4" onSubmit={submitPayment}>
        <label className="block text-sm font-medium">{t("paymentAmount")}<input autoFocus className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" min="1" onChange={e => setAmount(Number(e.target.value))} required type="number" value={amount} /></label>
        <label className="block text-sm font-medium">{t("paymentMethod")}<select className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" onChange={e => setMethod(e.target.value)} value={method}><option value="cash">{t("cashPayment")}</option><option value="bank_transfer">{t("paymentBankTransfer")}</option><option value="other">{t("paymentOther")}</option></select></label>
        <label className="block text-sm font-medium">{t("notes")}<textarea className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" onChange={e => setNotes(e.target.value)} value={notes} /></label>
        <p className="text-xs text-slate-500">{t("supplierPaymentAllocationHint")}</p>
        {error && <ErrorNotice>{error}</ErrorNotice>}<div className="flex justify-end gap-2"><button className="rounded-lg border px-4 py-2" onClick={() => setDialog(null)} type="button">{t("cancel")}</button><button className="rounded-lg bg-blue-700 px-4 py-2 text-white" disabled={saving} type="submit">{t("save")}</button></div>
      </form> : <div className="mt-4 space-y-4"><p className="text-sm text-slate-600">{t("supplierCreditHint")}</p><p className="font-medium">{t("availableCredit")}: {money(summary.unallocatedAmount)}</p>{error && <ErrorNotice>{error}</ErrorNotice>}
        <div className="flex justify-end gap-2"><button className="rounded-lg border px-4 py-2" onClick={() => setDialog(null)} type="button">{t("cancel")}</button><button className="rounded-lg bg-blue-700 px-4 py-2 text-white disabled:opacity-50" disabled={saving || outstanding.length === 0} onClick={() => void submitCredit()} type="button">{saving ? t("loading") : t("applyAllCredit")}</button></div>
      </div>}
    </section></div>}
  </section>;
}
