import { useCallback, useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";

import {
  archiveCustomer,
  getCustomer,
  getCustomerFinancialSummary,
  listCustomerOutstandingSales,
  listCustomerPayments,
  listSales,
  reactivateCustomer,
  updateCustomer,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type {
  Customer,
  CustomerFinancialSummary,
  CustomerPayment,
  OutstandingSale,
  Sale,
} from "../../types/api";
import {
  CustomerPaymentStatusBadge,
  ErrorNotice,
  Field,
  PageHeading,
  PaymentStatusBadge,
  StatusBadge,
} from "../shared";
import { CustomerForm } from "./CustomerForm";
import { ApplyCreditDialog, RecordPaymentDialog } from "./PaymentDialogs";

function Stat({ label, value, tone }: { label: string; value: string; tone?: "due" | "credit" }) {
  const classes =
    tone === "due"
      ? "text-red-700"
      : tone === "credit"
        ? "text-emerald-700"
        : "text-slate-900";
  return (
    <div className="rounded-xl border border-slate-200 bg-white p-4">
      <dt className="text-xs uppercase tracking-wide text-slate-500">{label}</dt>
      <dd className={`mt-1 text-lg font-semibold tabular-nums ${classes}`}>{value}</dd>
    </div>
  );
}

export default function CustomerDetailPage() {
  const { id } = useParams();
  const { t, language } = useLanguage();
  const [customer, setCustomer] = useState<Customer | null>(null);
  const [summary, setSummary] = useState<CustomerFinancialSummary | null>(null);
  const [payments, setPayments] = useState<CustomerPayment[]>([]);
  const [outstanding, setOutstanding] = useState<OutstandingSale[]>([]);
  const [sales, setSales] = useState<Sale[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [editing, setEditing] = useState(false);
  const [dialog, setDialog] = useState<"payment" | "credit" | null>(null);

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;

  const refresh = useCallback(async () => {
    if (!id || !/^\d+$/.test(id)) {
      setError(t("loadFailed"));
      setLoading(false);
      return;
    }
    const customerId = Number(id);
    try {
      const [loadedCustomer, loadedSummary, loadedPayments, loadedOutstanding, allSales] =
        await Promise.all([
          getCustomer(customerId),
          getCustomerFinancialSummary(customerId),
          listCustomerPayments(customerId),
          listCustomerOutstandingSales(customerId),
          listSales("", "all"),
        ]);
      setCustomer(loadedCustomer);
      setSummary(loadedSummary);
      setPayments(loadedPayments);
      setOutstanding(loadedOutstanding);
      setSales(allSales.filter((sale) => sale.customerId === customerId));
      setError("");
    } catch {
      setError(t("loadFailed"));
    } finally {
      setLoading(false);
    }
  }, [id, t]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function save(input: Parameters<typeof updateCustomer>[1]) {
    if (!customer) return;
    setCustomer(await updateCustomer(customer.id, input));
    setEditing(false);
  }

  async function toggleArchive() {
    if (!customer) return;
    const active = customer.archivedAt === null;
    if (active && !window.confirm(t("archiveCustomerConfirm"))) return;
    try {
      setCustomer(active ? await archiveCustomer(customer.id) : await reactivateCustomer(customer.id));
      await refresh();
    } catch {
      setError(t("unexpectedError"));
    }
  }

  function handleSaved(message: string) {
    setDialog(null);
    setNotice(message);
    void refresh();
  }

  if (loading) return <p aria-live="polite" className="text-sm text-slate-500">{t("loading")}</p>;
  if (!customer || !summary) {
    return (
      <section>
        <div className="mb-4">
          <Link className="text-sm text-blue-800 hover:underline" to="/customers">{t("backToList")}</Link>
        </div>
        <ErrorNotice>{error || t("loadFailed")}</ErrorNotice>
      </section>
    );
  }

  const active = customer.archivedAt === null;
  return (
    <section>
      <div className="mb-4">
        <Link className="text-sm text-blue-800 hover:underline" to="/customers">{t("backToList")}</Link>
      </div>
      <PageHeading
        title={customer.name}
        description={t("customerDetails")}
        action={
          <div className="flex flex-wrap gap-2">
            <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => setEditing(true)} type="button">{t("edit")}</button>
            <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => void toggleArchive()} type="button">{active ? t("archive") : t("reactivate")}</button>
          </div>
        }
      />

      {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
      {notice && (
        <div className="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-800" role="status">{notice}</div>
      )}
      {!active && (
        <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-800">{t("archivedPaymentBlocked")}</div>
      )}

      <dl className="grid gap-5 rounded-xl border border-slate-200 bg-white p-6 sm:grid-cols-2">
        <Field label={t("name")} value={customer.name} />
        <Field label={t("status")} value={<StatusBadge active={active} />} />
        <Field label={t("phone")} value={customer.phone} />
        <Field label={t("address")} value={customer.address} />
        <Field label={t("notes")} value={customer.notes} />
        <Field label={t("createdAt")} value={new Date(customer.createdAt).toLocaleString(locale)} />
        <Field label={t("updatedAt")} value={new Date(customer.updatedAt).toLocaleString(locale)} />
      </dl>

      <div className="mt-5">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <h2 className="text-base font-semibold">{t("financialSummary")}</h2>
          <div className="flex flex-wrap items-center gap-2">
            <CustomerPaymentStatusBadge status={summary.paymentStatus} />
            <button
              className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800 disabled:cursor-not-allowed disabled:opacity-50"
              disabled={!active}
              onClick={() => { setNotice(""); setDialog("payment"); }}
              type="button"
            >
              {t("recordPayment")}
            </button>
            <button
              className="rounded-lg border border-emerald-600 px-4 py-2 text-sm font-medium text-emerald-700 hover:bg-emerald-50 disabled:cursor-not-allowed disabled:opacity-50"
              disabled={!active || summary.unallocatedAmount <= 0 || outstanding.length === 0}
              onClick={() => { setNotice(""); setDialog("credit"); }}
              type="button"
            >
              {t("applyCredit")}
            </button>
          </div>
        </div>
        <dl className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <Stat label={t("totalPurchases")} value={money(summary.totalPurchases)} />
          <Stat label={t("totalPayments")} value={money(summary.totalPayments)} />
          <Stat label={t("remainingDebt")} value={money(summary.remainingDebt)} tone="due" />
          <Stat label={t("unallocatedCredit")} value={money(summary.unallocatedAmount)} tone="credit" />
        </dl>
      </div>

      <div className="mt-5 rounded-xl border border-slate-200 bg-white p-6">
        <h2 className="text-base font-semibold">{t("purchaseHistory")}</h2>
        {sales.length === 0 ? (
          <p className="mt-3 text-sm text-slate-500">{t("customerNoPurchases")}</p>
        ) : (
          <div className="mt-3 overflow-x-auto">
            <table className="w-full min-w-[720px] text-start text-sm">
              <thead className="text-xs uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="py-2 text-start">{t("saleNumber")}</th>
                  <th className="py-2 text-start">{t("saleDate")}</th>
                  <th className="py-2 text-end">{t("totalAmount")}</th>
                  <th className="py-2 text-end">{t("paidAmount")}</th>
                  <th className="py-2 text-end">{t("remainingAmount")}</th>
                  <th className="py-2 text-start">{t("paymentStatus")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {sales.map((sale) => (
                  <tr key={sale.id}>
                    <td className="py-2 pe-3">
                      <Link className="font-medium text-blue-800 hover:underline" to={`/sales/${sale.id}`}>{sale.saleNumber}</Link>
                    </td>
                    <td className="py-2 pe-3 text-slate-600">{new Date(sale.createdAt).toLocaleString(locale)}</td>
                    <td className="py-2 text-end tabular-nums">{money(sale.totalAmount)}</td>
                    <td className="py-2 text-end tabular-nums">{money(sale.paidAmount)}</td>
                    <td className="py-2 text-end tabular-nums">{money(sale.remainingAmount)}</td>
                    <td className="py-2 ps-3"><PaymentStatusBadge status={sale.paymentStatus} /></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <div className="mt-5 rounded-xl border border-slate-200 bg-white p-6">
        <h2 className="text-base font-semibold">{t("paymentHistory")}</h2>
        {payments.length === 0 ? (
          <p className="mt-3 text-sm text-slate-500">{t("noPayments")}</p>
        ) : (
          <div className="mt-3 overflow-x-auto">
            <table className="w-full min-w-[820px] text-start text-sm">
              <thead className="text-xs uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="py-2 text-start">{t("paymentDate")}</th>
                  <th className="py-2 text-start">{t("paymentMethod")}</th>
                  <th className="py-2 text-end">{t("paidAmount")}</th>
                  <th className="py-2 text-end">{t("allocatedAmount")}</th>
                  <th className="py-2 text-end">{t("unallocatedCredit")}</th>
                  <th className="py-2 text-start">{t("paymentAllocations")}</th>
                  <th className="py-2 text-start">{t("notes")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {payments.map((payment) => (
                  <tr key={payment.id}>
                    <td className="py-2 pe-3 text-slate-600">{new Date(payment.paymentDate).toLocaleString(locale)}</td>
                    <td className="py-2 pe-3">{payment.paymentMethod === "cash" ? t("cashPayment") : payment.paymentMethod}</td>
                    <td className="py-2 text-end tabular-nums">{money(payment.amount)}</td>
                    <td className="py-2 text-end tabular-nums">{money(payment.allocatedAmount)}</td>
                    <td className="py-2 text-end tabular-nums">{money(payment.unallocatedAmount)}</td>
                    <td className="py-2 pe-3 text-slate-600">
                      {payment.allocations.length === 0 ? (
                        <span className="text-slate-400">{t("emptyValue")}</span>
                      ) : (
                        <ul className="space-y-0.5">
                          {payment.allocations.map((allocation) => (
                            <li key={allocation.id}>
                              {allocation.saleNumber} — {money(allocation.amount)}
                            </li>
                          ))}
                        </ul>
                      )}
                    </td>
                    <td className="py-2 ps-3 text-slate-600">{payment.notes || t("emptyValue")}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {editing && <CustomerForm customer={customer} onCancel={() => setEditing(false)} onSave={save} />}
      {dialog === "payment" && (
        <RecordPaymentDialog
          customerId={customer.id}
          onClose={() => setDialog(null)}
          onSaved={() => handleSaved(t("paymentRecorded"))}
          outstanding={outstanding}
        />
      )}
      {dialog === "credit" && (
        <ApplyCreditDialog
          creditAvailable={summary.unallocatedAmount}
          customerId={customer.id}
          onClose={() => setDialog(null)}
          onSaved={() => handleSaved(t("creditApplied"))}
          outstanding={outstanding}
        />
      )}
    </section>
  );
}
