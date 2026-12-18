import { useEffect, useState } from "react";

import { getSale, listSales } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Sale, SaleDetail } from "../../types/api";
import { ErrorNotice, PaymentStatusBadge } from "../shared";

export function CustomerPurchaseHistory({ customerId, refreshKey = 0 }: { customerId: number | null; refreshKey?: number }) {
  const { t, language } = useLanguage();
  const [sales, setSales] = useState<Sale[]>([]);
  const [details, setDetails] = useState<Record<number, SaleDetail>>({});
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [selectedSaleId, setSelectedSaleId] = useState<number | null>(null);
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const formatter = new Intl.NumberFormat(locale);
  const money = (amount: number) => `${formatter.format(amount)} ${t("currencyUnit")}`;

  useEffect(() => {
    let active = true;
    if (customerId === null) {
      setSales([]);
      setDetails({});
      setSelectedSaleId(null);
      setError("");
      setLoading(false);
      return () => { active = false; };
    }

    setLoading(true);
    setError("");
    setSales([]);
    setDetails({});
    setSelectedSaleId(null);

    async function loadHistory() {
      try {
        const allSales = await listSales("", "all");
        const customerSales = allSales.filter((sale) => sale.customerId === customerId);
        const loadedDetails = await Promise.all(customerSales.map(async (sale) => [sale.id, await getSale(sale.id)] as const));
        if (!active) return;
        setSales(customerSales);
        setDetails(Object.fromEntries(loadedDetails));
      } catch {
        if (active) setError(t("loadFailed"));
      } finally {
        if (active) setLoading(false);
      }
    }
    void loadHistory();
    return () => { active = false; };
  }, [customerId, refreshKey, t]);

  const selectedSale = selectedSaleId === null ? null : sales.find((sale) => sale.id === selectedSaleId) ?? null;
  const selectedDetail = selectedSaleId === null ? null : details[selectedSaleId] ?? null;

  return (
    <section className="mt-4 rounded-xl border border-slate-200 bg-white p-4 sm:p-5" aria-labelledby="customer-purchase-history-title">
      <h2 className="text-base font-semibold" id="customer-purchase-history-title">{t("purchaseHistory")}</h2>
      {customerId === null ? (
        <p className="mt-3 rounded-lg bg-slate-50 px-4 py-6 text-center text-sm text-slate-500">{t("purchaseHistorySelectCustomer")}</p>
      ) : loading ? (
        <p aria-live="polite" className="mt-3 px-2 py-4 text-sm text-slate-500">{t("loading")}</p>
      ) : error ? (
        <div className="mt-3"><ErrorNotice>{error}</ErrorNotice></div>
      ) : sales.length === 0 ? (
        <p className="mt-3 px-2 py-4 text-sm text-slate-500">{t("customerNoPurchases")}</p>
      ) : (
        <div className="mt-3 max-h-[42vh] overflow-auto rounded-lg border border-slate-100">
          <table className="w-full min-w-[860px] text-start text-sm">
            <thead className="sticky top-0 bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
              <tr>
                <th className="px-3 py-2 text-start">{t("saleNumber")}</th>
                <th className="px-3 py-2 text-start">{t("saleDate")}</th>
                <th className="px-3 py-2 text-start">{t("saleItems")}</th>
                <th className="px-3 py-2 text-end">{t("totalAmount")}</th>
                <th className="px-3 py-2 text-end">{t("paidAmount")}</th>
                <th className="px-3 py-2 text-end">{t("remainingAmount")}</th>
                <th className="px-3 py-2 text-start">{t("paymentStatus")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {sales.map((sale) => (
                <tr className="hover:bg-slate-50" key={sale.id}>
                  <td className="px-3 py-2">
                    <button className="font-medium text-blue-800 hover:underline" onClick={() => setSelectedSaleId(sale.id)} type="button">{sale.saleNumber}</button>
                  </td>
                  <td className="px-3 py-2 whitespace-nowrap text-slate-600">{new Date(sale.createdAt).toLocaleString(locale)}</td>
                  <td className="max-w-[28rem] px-3 py-2 text-slate-600">
                    {(details[sale.id]?.items ?? []).map((item) => `${item.productName} × ${item.quantity}`).join(" · ") || t("loading")}
                  </td>
                  <td className="px-3 py-2 text-end tabular-nums">{money(sale.totalAmount)}</td>
                  <td className="px-3 py-2 text-end tabular-nums">{money(sale.paidAmount)}</td>
                  <td className="px-3 py-2 text-end tabular-nums">{money(sale.remainingAmount)}</td>
                  <td className="px-3 py-2"><PaymentStatusBadge status={sale.paymentStatus} /></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {selectedSale && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/45 p-4" role="presentation">
          <section aria-labelledby="purchase-sale-detail-title" aria-modal="true" className="max-h-[90vh] w-full max-w-3xl overflow-y-auto rounded-xl bg-slate-100 p-5 shadow-xl sm:p-6" role="dialog">
            <div className="flex items-start justify-between gap-4">
              <div>
                <h3 className="text-lg font-semibold" id="purchase-sale-detail-title">{t("saleDetails")} — {selectedSale.saleNumber}</h3>
                <p className="mt-1 text-sm text-slate-500">{new Date(selectedSale.createdAt).toLocaleString(locale)}</p>
              </div>
              <button aria-label={t("cancel")} className="rounded-md px-2 py-1 text-lg text-slate-500 hover:bg-slate-100" onClick={() => setSelectedSaleId(null)} type="button">×</button>
            </div>
            {!selectedDetail ? (
              <p aria-live="polite" className="py-8 text-sm text-slate-500">{t("loading")}</p>
            ) : (
              <>
                <p className="mt-3 text-xs text-slate-500">{t("saleSnapshotNote")}</p>
                <div className="mt-4 overflow-x-auto rounded-lg border border-slate-100">
                  <table className="w-full min-w-[480px] text-start text-sm">
                    <thead className="bg-slate-50 text-xs uppercase text-slate-500"><tr>
                      <th className="px-3 py-2 text-start">{t("item")}</th>
                      <th className="px-3 py-2 text-end">{t("quantity")}</th>
                      <th className="px-3 py-2 text-end">{t("unitPrice")}</th>
                      <th className="px-3 py-2 text-end">{t("subtotal")}</th>
                    </tr></thead>
                    <tbody className="divide-y divide-slate-100">{selectedDetail.items.map((item) => (
                      <tr key={item.id}>
                        <td className="px-3 py-2">{item.productName}</td>
                        <td className="px-3 py-2 text-end tabular-nums">{item.quantity}</td>
                        <td className="px-3 py-2 text-end tabular-nums">{money(item.unitPrice)}</td>
                        <td className="px-3 py-2 text-end tabular-nums">{money(item.subtotal)}</td>
                      </tr>
                    ))}</tbody>
                  </table>
                </div>
                <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-lg bg-slate-50 p-3">
                  <PaymentStatusBadge status={selectedDetail.sale.paymentStatus} />
                  <dl className="grid grid-cols-3 gap-x-5 gap-y-1 text-end text-sm">
                    <div><dt className="text-xs text-slate-500">{t("totalAmount")}</dt><dd className="font-semibold tabular-nums">{money(selectedDetail.sale.totalAmount)}</dd></div>
                    <div><dt className="text-xs text-slate-500">{t("paidAmount")}</dt><dd className="font-semibold tabular-nums">{money(selectedDetail.sale.paidAmount)}</dd></div>
                    <div><dt className="text-xs text-slate-500">{t("remainingAmount")}</dt><dd className="font-semibold tabular-nums">{money(selectedDetail.sale.remainingAmount)}</dd></div>
                  </dl>
                </div>
                {selectedDetail.payments.length > 0 && (
                  <div className="mt-5">
                    <h4 className="text-sm font-semibold">{t("payments")}</h4>
                    <ul className="mt-2 divide-y divide-slate-100 rounded-lg border border-slate-100">
                      {selectedDetail.payments.map((payment) => (
                        <li className="flex flex-wrap justify-between gap-2 px-3 py-2 text-sm" key={payment.id}>
                          <span className="text-slate-600">{new Date(payment.paymentDate).toLocaleString(locale)} · {payment.paymentMethod === "cash" ? t("cashPayment") : payment.paymentMethod}</span>
                          <span className="font-medium tabular-nums">{money(payment.amount)} <span className="font-normal text-slate-500">({t("allocatedAmount")}: {money(payment.allocatedAmount)})</span></span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {selectedDetail.cancellation && (
                  <div className="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm">
                    <h4 className="font-semibold">{t("cancellationDetails")}</h4>
                    <p className="mt-1 text-slate-600">{selectedDetail.cancellation.reason}</p>
                    <p className="mt-1 text-slate-600">{t("refundAmount")}: {money(selectedDetail.cancellation.refundedAmount)} · {t("debtCancelled")}: {money(selectedDetail.cancellation.cancelledDebt)}</p>
                  </div>
                )}
                {selectedDetail.sale.notes && (
                  <p className="mt-4 text-sm text-slate-600"><span className="font-medium text-slate-800">{t("notes")}:</span> {selectedDetail.sale.notes}</p>
                )}
              </>
            )}
          </section>
        </div>
      )}
    </section>
  );
}
