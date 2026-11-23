import { useState, type ChangeEvent, type FormEvent } from "react";

import { ApiClientError } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, ProductInput } from "../../types/api";
import { ErrorNotice } from "../shared";

const MAX_PHOTO_BYTES = 5 * 1024 * 1024;
const ACCEPTED_PHOTO_TYPES = ["image/png", "image/jpeg", "image/webp"];

export function ProductForm({
  product,
  onSave,
  onCancel,
}: {
  product: Product | null;
  onSave: (input: ProductInput, initialStock: number | null, photo: File | null) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useLanguage();
  const [name, setName] = useState(product?.name ?? "");
  const [description, setDescription] = useState(product?.description ?? "");
  const [price, setPrice] = useState(product?.price.toString() ?? "");
  const [purchasePrice, setPurchasePrice] = useState(product?.purchasePrice.toString() ?? "0");
  const [minStockThreshold, setMinStockThreshold] = useState(
    product?.minStockThreshold.toString() ?? "0",
  );
  const [initialStock, setInitialStock] = useState("0");
  const [photo, setPhoto] = useState<File | null>(null);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  function choosePhoto(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0] ?? null;
    if (!file) {
      setPhoto(null);
      return;
    }
    if (!ACCEPTED_PHOTO_TYPES.includes(file.type) || file.size > MAX_PHOTO_BYTES) {
      event.target.value = "";
      setPhoto(null);
      setError(t("invalidPhoto"));
      return;
    }
    setError("");
    setPhoto(file);
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const sellingAmount = Number(price);
    const purchaseAmount = Number(purchasePrice);
    const thresholdAmount = Number(minStockThreshold);
    const initialAmount = product ? null : Number(initialStock);

    if (!name.trim()) return setError(t("requiredName"));
    if (!Number.isSafeInteger(sellingAmount) || sellingAmount <= 0) {
      return setError(t("positivePrice"));
    }
    if (!Number.isSafeInteger(purchaseAmount) || purchaseAmount < 0) {
      return setError(t("invalidPurchasePrice"));
    }
    if (!Number.isSafeInteger(thresholdAmount) || thresholdAmount < 0) {
      return setError(t("invalidThreshold"));
    }
    if (initialAmount !== null && (!Number.isSafeInteger(initialAmount) || initialAmount < 0)) {
      return setError(t("invalidStockValue"));
    }

    setError("");
    setSaving(true);
    try {
      await onSave(
        {
          name,
          description: description.trim() || null,
          price: sellingAmount,
          purchasePrice: purchaseAmount,
          minStockThreshold: thresholdAmount,
        },
        initialAmount,
        photo,
      );
    } catch (caught) {
      setError(
        t(
          caught instanceof ApiClientError && caught.code === "INVALID_INPUT"
            ? "invalidProduct"
            : "unexpectedError",
        ),
      );
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="fixed inset-0 z-20 flex items-center justify-center bg-slate-950/40 p-4" role="presentation">
      <section aria-labelledby="product-form-title" aria-modal="true" className="max-h-full w-full max-w-2xl overflow-y-auto rounded-xl bg-white p-6 shadow-xl" role="dialog">
        <h2 className="text-lg font-semibold" id="product-form-title">{product ? t("editProduct") : t("addProduct")}</h2>
        <form className="mt-5 space-y-4" onSubmit={submit}>
          <label className="block text-sm font-medium">{t("name")}<input autoFocus className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setName(event.target.value)} required value={name} /></label>
          <label className="block text-sm font-medium">{t("description")}<textarea className="mt-1 block min-h-24 w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setDescription(event.target.value)} value={description} /></label>
          <div className="grid gap-4 sm:grid-cols-2">
            <label className="block text-sm font-medium">{t("price")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="1" onChange={(event) => setPrice(event.target.value)} required step="1" type="number" value={price} /></label>
            <label className="block text-sm font-medium">{t("purchasePrice")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="0" onChange={(event) => setPurchasePrice(event.target.value)} required step="1" type="number" value={purchasePrice} /></label>
            <label className="block text-sm font-medium">{t("minStockThreshold")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="0" onChange={(event) => setMinStockThreshold(event.target.value)} required step="1" type="number" value={minStockThreshold} /></label>
            {product ? (
              <div className="rounded-lg bg-slate-50 px-3 py-2 text-sm text-slate-600">
                <div className="font-medium text-slate-700">{t("stockQuantity")}: {product.stockQuantity}</div>
                <div className="mt-1 text-xs">{t("editStockNote")}</div>
              </div>
            ) : (
              <label className="block text-sm font-medium">{t("initialStock")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="0" onChange={(event) => setInitialStock(event.target.value)} required step="1" type="number" value={initialStock} /></label>
            )}
          </div>
          <div className="rounded-lg border border-dashed border-slate-300 p-4">
            <div className="text-sm font-medium">{t("productPhoto")}</div>
            <p className="mt-1 text-xs text-slate-500">{t("photoHint")}</p>
            <input accept="image/png,image/jpeg,image/webp" className="mt-3 block w-full text-sm" onChange={choosePhoto} type="file" />
            {photo && <p className="mt-2 text-xs text-slate-600">{photo.name}</p>}
            {!photo && product?.imagePath && <p className="mt-2 text-xs text-slate-600">{t("replacePhoto")}</p>}
          </div>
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
