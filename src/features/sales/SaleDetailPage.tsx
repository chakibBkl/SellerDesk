import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";

import { getSale } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { SaleDetail } from "../../types/api";
import {
  ErrorNotice,
  Field,
  PageHeading,
  PaymentStatusBadge,
} from "../shared";

export default function SaleDetailPage() {
  const { id } = useParams();
  const { t, language } = useLanguage();
  const [detail, setDetail] = useState<SaleDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  useEffect(() => {
    let active = true;
    if (!id || !/^\d+$/.test(id)) {
      setError(t("saleNotFound"));
      setLoading(false);
      return () => {
        active = false;
      };
    }
    getSale(Number(id))
      .then((loaded) => {
        if (active) {
          setDetail(loaded);
          setError("");
        }
      })
      .catch(() => {
        if (active) setError(t("saleNotFound"));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [id, t]);

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;

  if (loading) {
    return (
      <p aria-live="polite" className="text-sm text-slate-500">
        {t("loading")}
      </p>
    );
  }

  if (!detail) {
    return (
      <section>
        <div className="mb-4">
          <Link className="text-sm text-blue-800 hover:underline" to="/sales">
            {t("backToSales")}
          </Link>
        </div>
        <ErrorNotice>{error || t("saleNotFound")}</ErrorNotice>
      </section>
    );
  }

  const { sale, items, payments } = detail;
  const profit = items.reduce(
    (sum, item) => sum + item.quantity * (item.unitPrice - item.purchaseUnitCost),
    0,
  );

  return (
    <section>
      <div className="mb-4">
        <Link className="text-sm text-blue-800 hover:underline" to="/sales">
          {t("backToSales")}
        </Link>
      </div>
      <PageHeading title={sale.saleNumber} description={t("saleDetails")} />

      <div className="rounded-xl border border-slate-200 bg-white p-6">
        <dl className="grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
          <Field
            label={t("customer")}
            value={sale.customerName || t("walkInCustomer")}
          />
          <Field label={t("phone")} value={sale.customerPhone} />
          <Field
            label={t("saleDate")}
            value={new Date(sale.createdAt).toLocaleString(locale)}
          />
          <Field
            label={t("paymentStatus")}
            value={<PaymentStatusBadge status={sale.paymentStatus} />}
          />
          <Field label={t("totalAmount")} value={money(sale.totalAmount)} />
          <Field label={t("paidAmount")} value={money(sale.paidAmount)} />
          <Field label={t("remainingAmount")} value={money(sale.remainingAmount)} />
          <Field label={t("historicalProfit")} value={money(profit)} />
          <Field label={t("saleNotes")} value={sale.notes} />
        </dl>
        <p className="mt-5 border-t border-slate-100 pt-4 text-xs text-slate-500">
          {t("saleSnapshotNote")} {t("saleImmutableNote")}
        </p>
      </div>

      <div className="mt-5 rounded-xl border border-slate-200 bg-white p-6">
        <h2 className="text-base font-semibold">{t("saleItems")}</h2>
        <div className="mt-3 overflow-x-auto">
          <table className="w-full min-w-[760px] text-start text-sm">
            <thead className="text-xs uppercase tracking-wide text-slate-500">
              <tr>
                <th className="py-2 text-start">{t("name")}</th>
                <th className="py-2 text-end">{t("quantity")}</th>
                <th className="py-2 text-end">{t("unitPrice")}</th>
                <th className="py-2 text-end">{t("purchaseUnitCost")}</th>
                <th className="py-2 text-end">{t("subtotal")}</th>
                <th className="py-2 text-end">{t("profit")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {items.map((item) => (
                <tr key={item.id}>
                  <td className="py-2 pe-3 font-medium">{item.productName}</td>
                  <td className="py-2 text-end tabular-nums">{item.quantity}</td>
                  <td className="py-2 text-end tabular-nums">{money(item.unitPrice)}</td>
                  <td className="py-2 text-end tabular-nums">
                    {money(item.purchaseUnitCost)}
                  </td>
                  <td className="py-2 text-end tabular-nums">{money(item.subtotal)}</td>
                  <td className="py-2 text-end tabular-nums">
                    {money(item.quantity * (item.unitPrice - item.purchaseUnitCost))}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      <div className="mt-5 rounded-xl border border-slate-200 bg-white p-6">
        <h2 className="text-base font-semibold">{t("payments")}</h2>
        {payments.length === 0 ? (
          <p className="mt-3 text-sm text-slate-500">{t("noPayments")}</p>
        ) : (
          <div className="mt-3 overflow-x-auto">
            <table className="w-full min-w-[760px] text-start text-sm">
              <thead className="text-xs uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="py-2 text-start">{t("paymentDate")}</th>
                  <th className="py-2 text-start">{t("paymentMethod")}</th>
                  <th className="py-2 text-end">{t("paidAmount")}</th>
                  <th className="py-2 text-end">{t("allocatedAmount")}</th>
                  <th className="py-2 text-end">{t("unallocatedCredit")}</th>
                  <th className="py-2 text-start">{t("notes")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {payments.map((payment) => (
                  <tr key={payment.id}>
                    <td className="py-2 pe-3 text-slate-600">
                      {new Date(payment.paymentDate).toLocaleString(locale)}
                    </td>
                    <td className="py-2 pe-3">
                      {payment.paymentMethod === "cash"
                        ? t("cashPayment")
                        : payment.paymentMethod}
                    </td>
                    <td className="py-2 text-end tabular-nums">{money(payment.amount)}</td>
                    <td className="py-2 text-end tabular-nums">
                      {money(payment.allocatedAmount)}
                    </td>
                    <td className="py-2 text-end tabular-nums">
                      {money(payment.amount - payment.allocatedAmount)}
                    </td>
                    <td className="py-2 ps-3 text-slate-600">
                      {payment.notes || t("emptyValue")}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </section>
  );
}
