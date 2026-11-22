import { useState, type FormEvent } from "react";

import { ApiClientError } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, ProductInput } from "../../types/api";
import { ErrorNotice } from "../shared";

export function ProductForm({
  product,
  onSave,
  onCancel,
}: {
  product: Product | null;
  onSave: (input: ProductInput) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useLanguage();
  const [name, setName] = useState(product?.name ?? "");
  const [description, setDescription] = useState(product?.description ?? "");
  const [price, setPrice] = useState(product?.price.toString() ?? "");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const amount = Number(price);
    if (!name.trim()) return setError(t("requiredName"));
    if (!Number.isSafeInteger(amount) || amount <= 0) return setError(t("positivePrice"));
    setError("");
    setSaving(true);
    try {
      await onSave({ name, description: description.trim() || null, price: amount });
    } catch (caught) {
      setError(t(caught instanceof ApiClientError && caught.code === "INVALID_INPUT" ? "invalidProduct" : "unexpectedError"));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="fixed inset-0 z-20 flex items-center justify-center bg-slate-950/40 p-4" role="presentation">
      <section aria-labelledby="product-form-title" aria-modal="true" className="w-full max-w-lg rounded-xl bg-white p-6 shadow-xl" role="dialog">
        <h2 className="text-lg font-semibold" id="product-form-title">{product ? t("editProduct") : t("addProduct")}</h2>
        <form className="mt-5 space-y-4" onSubmit={submit}>
          <label className="block text-sm font-medium">{t("name")}<input autoFocus className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setName(event.target.value)} required value={name} /></label>
          <label className="block text-sm font-medium">{t("description")}<textarea className="mt-1 block min-h-24 w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setDescription(event.target.value)} value={description} /></label>
          <label className="block text-sm font-medium">{t("price")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="1" onChange={(event) => setPrice(event.target.value)} required step="1" type="number" value={price} /></label>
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
