import { useState, type FormEvent } from "react";

import { ApiClientError } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Supplier, SupplierInput } from "../../types/api";
import { ErrorNotice } from "../shared";

export function SupplierForm({ supplier, onSave, onCancel }: {
  supplier: Supplier | null;
  onSave: (input: SupplierInput) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useLanguage();
  const [name, setName] = useState(supplier?.name ?? "");
  const [phone, setPhone] = useState(supplier?.phone ?? "");
  const [address, setAddress] = useState(supplier?.address ?? "");
  const [notes, setNotes] = useState(supplier?.notes ?? "");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!name.trim()) { setError(t("requiredName")); return; }
    setSaving(true); setError("");
    try {
      await onSave({ name: name.trim(), phone: phone.trim() || null, address: address.trim() || null, notes: notes.trim() || null });
    } catch (caught) {
      setError(t(caught instanceof ApiClientError && caught.code === "INVALID_INPUT" ? "invalidSupplier" : "unexpectedError"));
    } finally { setSaving(false); }
  }
  return <div className="fixed inset-0 z-30 flex items-center justify-center bg-slate-950/40 p-4" role="presentation">
    <section aria-labelledby="supplier-form-title" aria-modal="true" className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-xl bg-white p-6 shadow-xl" role="dialog">
      <h2 className="text-lg font-semibold" id="supplier-form-title">{supplier ? t("editSupplier") : t("addSupplier")}</h2>
      <form className="mt-5 space-y-4" onSubmit={submit}>
        <label className="block text-sm font-medium">{t("name")}<input autoFocus className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={e => setName(e.target.value)} required value={name} /></label>
        <label className="block text-sm font-medium">{t("phone")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={e => setPhone(e.target.value)} value={phone} /></label>
        <label className="block text-sm font-medium">{t("address")}<textarea className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={e => setAddress(e.target.value)} value={address} /></label>
        <label className="block text-sm font-medium">{t("notes")}<textarea className="mt-1 block min-h-20 w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={e => setNotes(e.target.value)} value={notes} /></label>
        {error && <ErrorNotice>{error}</ErrorNotice>}
        <div className="flex justify-end gap-2 pt-2">
          <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={onCancel} type="button">{t("cancel")}</button>
          <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-60" disabled={saving} type="submit">{saving ? t("loading") : t("save")}</button>
        </div>
      </form>
    </section>
  </div>;
}
