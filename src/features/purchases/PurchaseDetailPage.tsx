import { useCallback, useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { cancelPurchase, getPurchase } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { PurchaseDetail } from "../../types/api";
import { ErrorNotice, Field, PageHeading, PaymentStatusBadge } from "../shared";

export default function PurchaseDetailPage() {
  const { id } = useParams();
  const { t, language } = useLanguage();
  const [detail, setDetail] = useState<PurchaseDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [cancelOpen, setCancelOpen] = useState(false);
  const [reason, setReason] = useState("");
  const [saving, setSaving] = useState(false);
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const money = (n: number) => `${new Intl.NumberFormat(locale).format(n)} ${t("currencyUnit")}`;
  const refresh = useCallback(async () => {
    if (!id || !/^\d+$/.test(id)) { setError(t("loadFailed")); setLoading(false); return; }
    try { setDetail(await getPurchase(Number(id))); setError(""); }
    catch { setError(t("loadFailed")); }
    finally { setLoading(false); }
  }, [id, t]);
  useEffect(() => { void refresh(); }, [refresh]);
  async function submitCancellation() {
    if (!detail || !reason.trim()) { setError(t("cancellationReasonRequired")); return; }
    if (!window.confirm(t("cancelPurchaseConfirm"))) return;
    setSaving(true); setError("");
    try { setDetail(await cancelPurchase(detail.purchase.id, { reason: reason.trim() })); setCancelOpen(false); setReason(""); }
    catch { setError(t("insufficientCancelableStock")); }
    finally { setSaving(false); }
  }
  if (loading) return <p className="text-sm text-slate-500">{t("loading")}</p>;
  if (!detail) return <section><Link className="mb-4 block text-sm text-blue-800" to="/purchases">{t("backToList")}</Link><ErrorNotice>{error || t("loadFailed")}</ErrorNotice></section>;
  const p = detail.purchase;
  return <section>
    <div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/purchases">{t("backToList")}</Link></div>
    <PageHeading title={p.purchaseNumber} description={t("purchaseDetails")} action={!detail.cancellation && <button className="rounded-lg border border-red-300 px-4 py-2 text-sm font-medium text-red-800 hover:bg-red-50" onClick={() => setCancelOpen(true)} type="button">{t("cancelPurchase")}</button>} />
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    <dl className="grid gap-4 rounded-xl border border-slate-200 bg-white p-5 sm:grid-cols-2 lg:grid-cols-3">
      <Field label={t("supplier")} value={<Link className="text-blue-800 hover:underline" to={`/suppliers/${p.supplierId}`}>{p.supplierName}</Link>} />
      <Field label={t("date")} value={new Date(p.createdAt).toLocaleString(locale)} />
      <Field label={t("paymentStatus")} value={<PaymentStatusBadge status={p.paymentStatus === "cancelled" ? "cancelled" : p.paymentStatus} />} />
      <Field label={t("totalAmount")} value={money(p.totalAmount)} /><Field label={t("paidAmount")} value={money(p.paidAmount)} /><Field label={t("remainingAmount")} value={money(p.remainingAmount)} />
      <Field label={t("purchaseNotes")} value={p.notes} />
    </dl>
    <section className="mt-5 rounded-xl border border-slate-200 bg-white p-5">
      <h2 className="font-semibold">{t("purchaseListTitle")}</h2><p className="mt-1 text-xs text-slate-500">{t("purchaseSnapshotNote")}</p>
      <div className="mt-3 overflow-x-auto"><table className="w-full min-w-[620px] text-start text-sm">
        <thead className="text-xs uppercase text-slate-500"><tr><th className="py-2 text-start">{t("products")}</th><th className="py-2 text-end">{t("quantity")}</th><th className="py-2 text-end">{t("purchaseUnitPrice")}</th><th className="py-2 text-end">{t("subtotal")}</th></tr></thead>
        <tbody className="divide-y divide-slate-100">{detail.items.map(item => <tr key={item.id}><td className="py-3">{item.productName}</td><td className="py-3 text-end tabular-nums">{item.quantity}</td><td className="py-3 text-end tabular-nums">{money(item.unitPurchasePrice)}</td><td className="py-3 text-end tabular-nums">{money(item.subtotal)}</td></tr>)}</tbody>
        <tfoot><tr><th className="pt-3 text-start" colSpan={3}>{t("purchaseTotal")}</th><th className="pt-3 text-end tabular-nums">{money(p.totalAmount)}</th></tr></tfoot>
      </table></div>
    </section>
    <section className="mt-5 rounded-xl border border-slate-200 bg-white p-5">
      <h2 className="font-semibold">{t("purchasePayments")}</h2>
      {detail.payments.length === 0 ? <p className="mt-3 text-sm text-slate-500">{t("noPayments")}</p> :
        <div className="mt-3 overflow-x-auto"><table className="w-full min-w-[580px] text-start text-sm"><thead className="text-xs uppercase text-slate-500"><tr><th className="py-2 text-start">{t("paymentDate")}</th><th className="py-2 text-start">{t("paymentMethod")}</th><th className="py-2 text-end">{t("amount")}</th><th className="py-2 text-start">{t("notes")}</th></tr></thead>
          <tbody className="divide-y divide-slate-100">{detail.payments.map(payment => { const allocation = payment.allocations.find(a => a.purchaseId === p.id); return <tr key={payment.id}><td className="py-2">{new Date(payment.paymentDate).toLocaleString(locale)}</td><td>{payment.paymentMethod === "cash" ? t("cashPayment") : payment.paymentMethod === "bank_transfer" ? t("paymentBankTransfer") : t("paymentOther")}</td><td className="text-end tabular-nums">{money(allocation?.amount ?? 0)}{allocation?.reversedAmount ? <span className="block text-xs text-slate-500">{t("reversedAmount")}: {money(allocation.reversedAmount)}</span> : null}</td><td className="ps-3">{payment.notes || t("emptyValue")}</td></tr>; })}</tbody>
        </table></div>}
    </section>
    {detail.cancellation && <section className="mt-5 rounded-xl border border-amber-200 bg-amber-50 p-5"><h2 className="font-semibold">{t("cancellationDetails")}</h2><dl className="mt-3 grid gap-4 sm:grid-cols-2"><Field label={t("cancellationReason")} value={detail.cancellation.reason} /><Field label={t("date")} value={new Date(detail.cancellation.cancelledAt).toLocaleString(locale)} /><Field label={t("debtCancelled")} value={money(detail.cancellation.cancelledDebt)} /></dl></section>}
    {cancelOpen && <div className="fixed inset-0 z-30 flex items-center justify-center bg-slate-950/40 p-4" role="presentation"><section aria-modal="true" className="w-full max-w-lg rounded-xl bg-white p-6" role="dialog"><h2 className="text-lg font-semibold">{t("cancelPurchase")}</h2>
      <label className="mt-4 block text-sm font-medium">{t("purchaseCancellationReason")}<textarea autoFocus className="mt-1 min-h-24 w-full rounded-lg border border-slate-300 px-3 py-2" onChange={e => setReason(e.target.value)} value={reason} /></label>
      <p className="mt-2 text-sm text-slate-600">{t("cancelPurchaseConfirm")}</p>{error && <div className="mt-3"><ErrorNotice>{error}</ErrorNotice></div>}
      <div className="mt-5 flex justify-end gap-2"><button className="rounded-lg border px-4 py-2" onClick={() => setCancelOpen(false)} type="button">{t("cancel")}</button><button className="rounded-lg bg-red-700 px-4 py-2 text-white disabled:opacity-50" disabled={saving} onClick={() => void submitCancellation()} type="button">{saving ? t("loading") : t("confirmCancellation")}</button></div>
    </section></div>}
  </section>;
}
