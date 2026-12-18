import { useState } from "react";
import type { FormEvent, ReactNode } from "react";

import { applyCustomerCredit, recordCustomerPayment } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { AllocationInput, OutstandingSale } from "../../types/api";
import { ErrorNotice } from "../shared";

type AllocationMode = "fifo" | "manual";

function Modal({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4" role="dialog" aria-modal="true">
      <div className="max-h-[90vh] w-full max-w-2xl overflow-y-auto rounded-xl bg-slate-100 p-6 shadow-xl">
        <div className="mb-4 flex items-start justify-between gap-4">
          <h2 className="text-lg font-semibold text-slate-900">{title}</h2>
          <button aria-label="close" className="rounded-md px-2 py-1 text-slate-500 hover:bg-slate-100" onClick={onClose} type="button">
            ×
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

function useMoney() {
  const { t, language } = useLanguage();
  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  return (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;
}

function AllocationEditor({
  outstanding,
  mode,
  onMode,
  values,
  onValues,
}: {
  outstanding: OutstandingSale[];
  mode: AllocationMode;
  onMode: (mode: AllocationMode) => void;
  values: Record<number, string>;
  onValues: (values: Record<number, string>) => void;
}) {
  const { t } = useLanguage();
  const money = useMoney();

  if (outstanding.length === 0) {
    return <p className="mt-4 text-sm text-slate-500">{t("noOutstandingSales")}</p>;
  }

  return (
    <div className="mt-4">
      <div className="flex flex-wrap gap-5">
        <label className="flex items-center gap-2 text-sm">
          <input checked={mode === "fifo"} name="allocationMode" onChange={() => onMode("fifo")} type="radio" />
          {t("fifoAllocation")}
        </label>
        <label className="flex items-center gap-2 text-sm">
          <input checked={mode === "manual"} name="allocationMode" onChange={() => onMode("manual")} type="radio" />
          {t("manualAllocation")}
        </label>
      </div>
      {mode === "fifo" ? (
        <p className="mt-2 text-xs text-slate-500">{t("noAllocationHint")}</p>
      ) : (
        <div className="mt-3 overflow-x-auto">
          <table className="w-full text-start text-sm">
            <thead className="text-xs uppercase tracking-wide text-slate-500">
              <tr>
                <th className="py-2 text-start">{t("saleNumber")}</th>
                <th className="py-2 text-end">{t("remainingAmount")}</th>
                <th className="py-2 text-end">{t("amountToAllocate")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {outstanding.map((sale) => (
                <tr key={sale.id}>
                  <td className="py-2 pe-3 font-medium">{sale.saleNumber}</td>
                  <td className="py-2 text-end tabular-nums">{money(sale.remainingAmount)}</td>
                  <td className="py-2 text-end">
                    <input
                      className="w-28 rounded-lg border border-slate-300 px-2 py-1 text-end text-sm"
                      max={sale.remainingAmount}
                      min={0}
                      onChange={(event) => onValues({ ...values, [sale.id]: event.target.value })}
                      type="number"
                      value={values[sale.id] ?? ""}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function collectAllocations(
  outstanding: OutstandingSale[],
  values: Record<number, string>,
): { allocations: AllocationInput[]; total: number; error: "invalid" | "exceeds_sale" | null } {
  const allocations: AllocationInput[] = [];
  let total = 0;
  for (const sale of outstanding) {
    const raw = values[sale.id];
    if (!raw) continue;
    const value = Number(raw);
    if (!Number.isInteger(value) || value < 0) return { allocations: [], total: 0, error: "invalid" };
    if (value > sale.remainingAmount) return { allocations: [], total: 0, error: "exceeds_sale" };
    if (value > 0) {
      allocations.push({ saleId: sale.id, amount: value });
      total += value;
    }
  }
  return { allocations, total, error: null };
}

export function RecordPaymentDialog({
  customerId,
  outstanding,
  onClose,
  onSaved,
}: {
  customerId: number;
  outstanding: OutstandingSale[];
  onClose: () => void;
  onSaved: () => void;
}) {
  const { t } = useLanguage();
  const [amount, setAmount] = useState("");
  const [notes, setNotes] = useState("");
  const [mode, setMode] = useState<AllocationMode>("fifo");
  const [values, setValues] = useState<Record<number, string>>({});
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError("");
    const paymentAmount = Number(amount);
    if (!Number.isInteger(paymentAmount) || paymentAmount <= 0) {
      setError(t("invalidPaymentAmount"));
      return;
    }

    let allocations: AllocationInput[] = [];
    if (mode === "manual") {
      const collected = collectAllocations(outstanding, values);
      if (collected.error === "invalid") {
        setError(t("invalidPaymentAmount"));
        return;
      }
      if (collected.error === "exceeds_sale") {
        setError(t("allocationExceedsSale"));
        return;
      }
      if (collected.total > paymentAmount) {
        setError(t("allocationExceedsPayment"));
        return;
      }
      allocations = collected.allocations;
    }

    setSaving(true);
    try {
      await recordCustomerPayment({
        customerId,
        amount: paymentAmount,
        notes: notes.trim() ? notes.trim() : null,
        allocations,
      });
      onSaved();
    } catch {
      setError(t("paymentFailed"));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal onClose={onClose} title={t("recordPayment")}>
      <form onSubmit={(event) => void submit(event)}>
        <div className="grid gap-4 sm:grid-cols-2">
          <label className="block">
            <span className="text-sm text-slate-600">{t("paymentAmount")}</span>
            <input
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
              min={1}
              onChange={(event) => setAmount(event.target.value)}
              type="number"
              value={amount}
            />
          </label>
          <label className="block">
            <span className="text-sm text-slate-600">{t("notes")}</span>
            <input
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
              onChange={(event) => setNotes(event.target.value)}
              type="text"
              value={notes}
            />
          </label>
        </div>
        <AllocationEditor mode={mode} onMode={setMode} onValues={setValues} outstanding={outstanding} values={values} />
        {error && <div className="mt-4"><ErrorNotice>{error}</ErrorNotice></div>}
        <div className="mt-6 flex justify-end gap-2">
          <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={onClose} type="button">{t("cancel")}</button>
          <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800 disabled:opacity-60" disabled={saving} type="submit">{t("save")}</button>
        </div>
      </form>
    </Modal>
  );
}

export function ApplyCreditDialog({
  customerId,
  creditAvailable,
  outstanding,
  onClose,
  onSaved,
}: {
  customerId: number;
  creditAvailable: number;
  outstanding: OutstandingSale[];
  onClose: () => void;
  onSaved: () => void;
}) {
  const { t } = useLanguage();
  const money = useMoney();
  const [mode, setMode] = useState<AllocationMode>("fifo");
  const [values, setValues] = useState<Record<number, string>>({});
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError("");

    let allocations: AllocationInput[] = [];
    if (mode === "manual") {
      const collected = collectAllocations(outstanding, values);
      if (collected.error === "invalid") {
        setError(t("invalidPaymentAmount"));
        return;
      }
      if (collected.error === "exceeds_sale") {
        setError(t("allocationExceedsSale"));
        return;
      }
      if (collected.total <= 0) {
        setError(t("invalidPaymentAmount"));
        return;
      }
      if (collected.total > creditAvailable) {
        setError(t("allocationExceedsPayment"));
        return;
      }
      allocations = collected.allocations;
    }

    setSaving(true);
    try {
      await applyCustomerCredit({ customerId, allocations });
      onSaved();
    } catch {
      setError(t("creditApplyFailed"));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal onClose={onClose} title={t("applyCredit")}>
      <p className="text-sm text-slate-600">
        {t("unallocatedCredit")}: <span className="font-medium text-slate-900">{money(creditAvailable)}</span>
      </p>
      <form className="mt-2" onSubmit={(event) => void submit(event)}>
        <AllocationEditor mode={mode} onMode={setMode} onValues={setValues} outstanding={outstanding} values={values} />
        {error && <div className="mt-4"><ErrorNotice>{error}</ErrorNotice></div>}
        <div className="mt-6 flex justify-end gap-2">
          <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={onClose} type="button">{t("cancel")}</button>
          <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800 disabled:opacity-60" disabled={saving || outstanding.length === 0} type="submit">{t("applyCredit")}</button>
        </div>
      </form>
    </Modal>
  );
}
