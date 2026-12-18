import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";

import {
  apiErrorMessage,
  createFlexyManualTransaction,
  listFlexyManualTransactions,
  listFlexyRecharges,
  listFlexyReplenishments,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { FlexyManualTransaction, FlexyRecharge, FlexyReplenishment } from "../../types/api";
import { ErrorNotice, PageHeading } from "../shared";

const field = "w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm";

function localDate(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export default function FlexyPage() {
  const { t, language } = useLanguage();
  const today = useMemo(() => localDate(new Date()), []);
  const [start, setStart] = useState(today);
  const [end, setEnd] = useState(today);
  const [amount, setAmount] = useState("");
  const [profit, setProfit] = useState("");
  const [transactions, setTransactions] = useState<FlexyManualTransaction[]>([]);
  const [legacyRecharges, setLegacyRecharges] = useState<FlexyRecharge[]>([]);
  const [legacyReplenishments, setLegacyReplenishments] = useState<FlexyReplenishment[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";
  const formatter = useMemo(() => new Intl.NumberFormat(locale), [locale]);
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;
  const parsedAmount = amount.trim() === "" ? null : Number(amount);
  const parsedProfit = profit.trim() === "" ? null : Number(profit);
  const preview = parsedAmount !== null && parsedProfit !== null &&
    Number.isSafeInteger(parsedAmount) && Number.isSafeInteger(parsedProfit) &&
    parsedAmount >= 0 && parsedProfit >= 0 && Number.isSafeInteger(parsedAmount + parsedProfit)
    ? parsedAmount + parsedProfit
    : null;

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const [rows, recharges, replenishments] = await Promise.all([
        listFlexyManualTransactions(start, end),
        listFlexyRecharges(),
        listFlexyReplenishments(),
      ]);
      setTransactions(rows);
      setLegacyRecharges(recharges);
      setLegacyReplenishments(replenishments);
      setError("");
    } catch (cause) {
      setError(`${t("loadFailed")}: ${apiErrorMessage(cause)}`);
    } finally {
      setLoading(false);
    }
  }, [start, end, t]);

  useEffect(() => { void refresh(); }, [refresh]);

  const totals = useMemo(() => transactions.reduce(
    (result, row) => ({ amount: result.amount + row.amountDzd, profit: result.profit + row.profitDzd, collected: result.collected + row.totalCollectedDzd }),
    { amount: 0, profit: 0, collected: 0 },
  ), [transactions]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError("");
    setNotice("");
    if (parsedAmount === null || parsedProfit === null || !Number.isSafeInteger(parsedAmount) ||
        !Number.isSafeInteger(parsedProfit) || parsedAmount < 0 || parsedProfit < 0 ||
        !Number.isSafeInteger(parsedAmount + parsedProfit)) {
      setError(t("invalidFlexyTransaction"));
      return;
    }
    setBusy(true);
    try {
      await createFlexyManualTransaction({ amountDzd: parsedAmount, profitDzd: parsedProfit });
      setAmount("");
      setProfit("");
      setNotice(t("flexyTransactionSaved"));
      await refresh();
    } catch (cause) {
      setError(`${t("unexpectedError")}: ${apiErrorMessage(cause)}`);
    } finally {
      setBusy(false);
    }
  }

  return <section className="space-y-6">
    <PageHeading title={t("flexyTitle")} description={t("flexySimpleDescription")} />
    {notice && <p className="rounded-lg bg-emerald-50 p-3 text-sm text-emerald-800" role="status">{notice}</p>}
    {error && <ErrorNotice>{error}</ErrorNotice>}

    <form className="grid gap-4 rounded-lg border border-slate-200 bg-white p-5 md:grid-cols-3" onSubmit={(event) => void submit(event)}>
      <label className="block text-sm font-medium">{t("flexyAmount")}
        <input aria-label={t("flexyAmount")} className={`${field} mt-1`} min="0" onChange={(event) => setAmount(event.target.value)} required step="1" type="number" value={amount} />
      </label>
      <label className="block text-sm font-medium">{t("flexyProfitInput")}
        <input aria-label={t("flexyProfitInput")} className={`${field} mt-1`} min="0" onChange={(event) => setProfit(event.target.value)} required step="1" type="number" value={profit} />
      </label>
      <div className="flex flex-col justify-end gap-2">
        <p className="text-sm text-slate-700">{t("cashCollected")}: <strong className="tabular-nums">{preview === null ? "—" : money(preview)}</strong></p>
        <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" disabled={busy} type="submit">{busy ? t("loading") : t("recordFlexyTransaction")}</button>
      </div>
    </form>

    <section className="rounded-lg border border-slate-200 bg-white p-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <h2 className="font-semibold">{t("flexyHistory")}</h2>
        <div className="flex flex-wrap gap-3">
          <label className="text-xs text-slate-600">{t("startDate")}<input aria-label={t("startDate")} className={`${field} mt-1`} onChange={(event) => setStart(event.target.value)} type="date" value={start} /></label>
          <label className="text-xs text-slate-600">{t("endDate")}<input aria-label={t("endDate")} className={`${field} mt-1`} onChange={(event) => setEnd(event.target.value)} type="date" value={end} /></label>
        </div>
      </div>
      <div className="mt-4 grid gap-3 sm:grid-cols-3">
        {[[t("flexyAmount"), totals.amount], [t("flexyProfitInput"), totals.profit], [t("cashCollected"), totals.collected]].map(([label, value]) =>
          <div className="rounded-md bg-slate-50 p-3" key={label as string}><p className="text-xs text-slate-500">{label}</p><p className="mt-1 font-semibold tabular-nums">{money(value as number)}</p></div>)}
      </div>
      {loading ? <p className="mt-4 text-sm text-slate-500">{t("loading")}</p> : transactions.length === 0 ? <p className="mt-4 text-sm text-slate-500">{t("noFlexyHistory")}</p> :
        <div className="mt-4 overflow-x-auto"><table className="w-full min-w-[560px] text-sm">
          <thead className="text-xs uppercase text-slate-500"><tr><th className="py-2 text-start">{t("date")}</th><th className="text-end">{t("flexyAmount")}</th><th className="text-end">{t("flexyProfitInput")}</th><th className="text-end">{t("cashCollected")}</th></tr></thead>
          <tbody className="divide-y divide-slate-100">{transactions.map((row) => <tr key={row.id}><td className="py-2"><bdi>{new Date(row.createdAt).toLocaleString(locale)}</bdi></td><td className="text-end tabular-nums">{money(row.amountDzd)}</td><td className="text-end tabular-nums">{money(row.profitDzd)}</td><td className="text-end tabular-nums">{money(row.totalCollectedDzd)}</td></tr>)}</tbody>
        </table></div>}
    </section>

    {(legacyRecharges.length > 0 || legacyReplenishments.length > 0) && <details className="rounded-lg border border-slate-200 bg-white p-5">
      <summary className="cursor-pointer font-semibold">{t("legacyFlexyHistory")}</summary>
      {legacyRecharges.length > 0 && <div className="mt-4 overflow-x-auto"><h3 className="mb-2 text-sm font-medium">{t("flexyHistory")}</h3><table className="w-full min-w-[600px] text-sm"><thead><tr><th className="py-2 text-start">{t("date")}</th><th className="text-start">{t("customer")}</th><th className="text-end">{t("rechargeFaceValue")}</th><th className="text-end">{t("cashCollected")}</th><th className="text-end">{t("flexyMarginProfit")}</th></tr></thead><tbody className="divide-y">{legacyRecharges.map((row) => <tr key={row.id}><td className="py-2"><bdi>{new Date(row.createdAt).toLocaleString(locale)}</bdi></td><td>{row.customerName ?? t("emptyValue")}</td><td className="text-end tabular-nums">{money(row.faceValueDzd)}</td><td className="text-end tabular-nums">{money(row.cashCollectedDzd)}</td><td className="text-end tabular-nums">{money(row.cancelledAt ? 0 : row.marginDzd)}</td></tr>)}</tbody></table></div>}
      {legacyReplenishments.length > 0 && <div className="mt-4 overflow-x-auto"><h3 className="mb-2 text-sm font-medium">{t("flexyReplenishmentHistory")}</h3><table className="w-full min-w-[420px] text-sm"><thead><tr><th className="py-2 text-start">{t("date")}</th><th className="text-end">{t("replenishmentAmount")}</th><th className="text-start">{t("description")}</th></tr></thead><tbody className="divide-y">{legacyReplenishments.map((row) => <tr key={row.id}><td className="py-2"><bdi>{row.paymentDate}</bdi></td><td className="text-end tabular-nums">{money(row.amountDzd)}</td><td>{row.notes ?? t("emptyValue")}</td></tr>)}</tbody></table></div>}
    </details>}
  </section>;
}
