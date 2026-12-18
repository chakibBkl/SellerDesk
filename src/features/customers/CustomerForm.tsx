import { useState, type FormEvent } from "react";

import { ApiClientError } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Customer, CustomerInput } from "../../types/api";
import { ErrorNotice } from "../shared";

export function CustomerForm({
  customer,
  onSave,
  onCancel,
}: {
  customer: Customer | null;
  onSave: (input: CustomerInput) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useLanguage();
  const [name, setName] = useState(customer?.name ?? "");
  const [phone, setPhone] = useState(customer?.phone ?? "");
  const [address, setAddress] = useState(customer?.address ?? "");
  const [notes, setNotes] = useState(customer?.notes ?? "");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!name.trim()) return setError(t("requiredName"));
    setError("");
    setSaving(true);
    try {
      await onSave({ name, phone: phone.trim() || null, address: address.trim() || null, notes: notes.trim() || null });
    } catch (caught) {
      setError(t(caught instanceof ApiClientError && caught.code === "INVALID_INPUT" ? "invalidCustomer" : "unexpectedError"));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="fixed inset-0 z-20 flex items-center justify-center bg-slate-950/40 p-4" role="presentation">
      <section aria-labelledby="customer-form-title" aria-modal="true" className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-xl bg-slate-100 p-6 shadow-xl" role="dialog">
        <h2 className="text-lg font-semibold" id="customer-form-title">{customer ? t("editCustomer") : t("addCustomer")}</h2>
        <form className="mt-5 space-y-4" onSubmit={submit}>
          <label className="block text-sm font-medium">{t("name")}<input autoFocus className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setName(event.target.value)} required value={name} /></label>
          <label className="block text-sm font-medium">{t("phone")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setPhone(event.target.value)} value={phone} /></label>
          <label className="block text-sm font-medium">{t("address")}<textarea className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setAddress(event.target.value)} value={address} /></label>
          <label className="block text-sm font-medium">{t("notes")}<textarea className="mt-1 block min-h-20 w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setNotes(event.target.value)} value={notes} /></label>
          {error && <ErrorNotice>{error}</ErrorNotice>}
          <div className="flex justify-end gap-2 pt-2">
            <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={onCancel} type="button">{t("cancel")}</button>
            <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-60" disabled={saving} type="submit">{saving ? t("loading") : t("save")}</button>
          </div>
        </form>
      </section>
    </div>
  );
}
