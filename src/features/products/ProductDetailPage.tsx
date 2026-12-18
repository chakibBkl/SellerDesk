import { useEffect, useState, type ChangeEvent, type FormEvent } from "react";
import { Link, useParams } from "react-router-dom";

import {
  archiveProduct,
  decreaseStock,
  getProduct,
  getProductPhoto,
  increaseStock,
  listStockMovements,
  reactivateProduct,
  reconcileStock,
  removeProductPhoto,
  saveProductPhoto,
  setProductClassification,
  updateProduct,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type {
  Product,
  ProductClassificationInput,
  ProductInput,
  StockMovement,
  StockReconciliation,
} from "../../types/api";
import { ErrorNotice, Field, PageHeading, StatusBadge, StockBadge } from "../shared";
import { ProductForm } from "./ProductForm";
import { ProductPhase3Settings } from "./ProductPhase3Settings";

const MAX_PHOTO_BYTES = 5 * 1024 * 1024;
const ACCEPTED_PHOTO_TYPES = ["image/png", "image/jpeg", "image/webp"];

export default function ProductDetailPage() {
  const { id } = useParams();
  const { t, language } = useLanguage();
  const [product, setProduct] = useState<Product | null>(null);
  const [movements, setMovements] = useState<StockMovement[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [editing, setEditing] = useState(false);
  const [photoUrl, setPhotoUrl] = useState<string | null>(null);
  const [photoMissing, setPhotoMissing] = useState(false);
  const [adjustmentType, setAdjustmentType] = useState<"manual_increase" | "manual_decrease">("manual_increase");
  const [quantity, setQuantity] = useState("");
  const [reason, setReason] = useState("");
  const [adjusting, setAdjusting] = useState(false);
  const [reconciliation, setReconciliation] = useState<StockReconciliation | null>(null);

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const locale = language === "ar" ? "ar-DZ" : "fr-DZ";

  async function refresh() {
    if (!id || !/^\d+$/.test(id)) {
      setError(t("loadFailed"));
      setLoading(false);
      return;
    }
    try {
      const [loadedProduct, loadedMovements] = await Promise.all([
        getProduct(Number(id)),
        listStockMovements(Number(id)),
      ]);
      setProduct(loadedProduct);
      setMovements(loadedMovements);
      setError("");
    } catch {
      setError(t("loadFailed"));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => { void refresh(); }, [id]);

  useEffect(() => {
    let active = true;
    let objectUrl: string | null = null;
    if (!product?.imagePath) {
      setPhotoUrl(null);
      setPhotoMissing(false);
      return () => { active = false; };
    }
    getProductPhoto(product.id)
      .then((photo) => {
        if (!active) return;
        if (!photo) {
          setPhotoUrl(null);
          setPhotoMissing(true);
          return;
        }
        objectUrl = URL.createObjectURL(
          new Blob([new Uint8Array(photo.data)], { type: photo.mimeType }),
        );
        setPhotoUrl(objectUrl);
        setPhotoMissing(false);
      })
      .catch(() => {
        if (!active) return;
        setPhotoUrl(null);
        setPhotoMissing(true);
      });
    return () => {
      active = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [product?.id, product?.imagePath]);

  async function save(input: ProductInput, _initialStock: number | null, photo: File | null, classification: ProductClassificationInput) {
    if (!product) return;
    let updated = await updateProduct(product.id, input);
    updated = await setProductClassification(product.id, classification);
    let photoFailed = false;
    if (photo) {
      try {
        updated = await saveProductPhoto(product.id, photo);
      } catch {
        photoFailed = true;
      }
    }
    setProduct(updated);
    setEditing(false);
    if (photoFailed) {
      setError(t("photoUploadFailed"));
    } else {
      setNotice(t("productSaved"));
    }
  }

  async function toggleArchive() {
    if (!product) return;
    if (product.isActive && !window.confirm(t("archiveProductConfirm"))) return;
    try {
      setProduct(product.isActive ? await archiveProduct(product.id) : await reactivateProduct(product.id));
    } catch {
      setError(t("unexpectedError"));
    }
  }

  async function replacePhoto(event: ChangeEvent<HTMLInputElement>) {
    if (!product) return;
    const file = event.target.files?.[0];
    if (!file) return;
    if (!ACCEPTED_PHOTO_TYPES.includes(file.type) || file.size > MAX_PHOTO_BYTES) {
      event.target.value = "";
      setError(t("invalidPhoto"));
      return;
    }
    try {
      setProduct(await saveProductPhoto(product.id, file));
      setNotice(t("productSaved"));
      setError("");
    } catch {
      setError(t("photoUploadFailed"));
    } finally {
      event.target.value = "";
    }
  }

  async function removePhoto() {
    if (!product) return;
    try {
      setProduct(await removeProductPhoto(product.id));
      setNotice(t("photoRemoved"));
      setError("");
    } catch {
      setError(t("unexpectedError"));
    }
  }

  async function submitAdjustment(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!product) return;
    const amount = Number(quantity);
    if (!Number.isSafeInteger(amount) || amount <= 0) {
      setError(t("invalidStockValue"));
      return;
    }
    if (!reason.trim()) {
      setError(t("reasonRequired"));
      return;
    }
    setAdjusting(true);
    setError("");
    try {
      if (adjustmentType === "manual_increase") {
        await increaseStock(product.id, amount, reason.trim());
      } else {
        await decreaseStock(product.id, amount, reason.trim());
      }
      setQuantity("");
      setReason("");
      setReconciliation(null);
      setNotice(t("stockAdjusted"));
      await refresh();
    } catch {
      setError(t("stockAdjustmentFailed"));
    } finally {
      setAdjusting(false);
    }
  }

  async function runReconciliation() {
    if (!product) return;
    try {
      setReconciliation(await reconcileStock(product.id));
      setError("");
    } catch {
      setError(t("unexpectedError"));
    }
  }

  function movementLabel(movement: StockMovement) {
    if (movement.referenceType === "purchase") return t("purchaseReceiptMovement");
    if (movement.referenceType === "purchase_cancellation") return t("purchaseCancellationMovement");
    const type = movement.movementType;
    switch (type) {
      case "initial_stock":
        return t("initialStockMovement");
      case "manual_increase":
        return t("manualIncreaseMovement");
      case "manual_decrease":
        return t("manualDecreaseMovement");
      case "sale":
        return t("saleMovement");
    }
  }

  function signedQuantity(movement: StockMovement) {
    return movement.movementType === "manual_decrease" || movement.movementType === "sale"
      ? -movement.quantityChange
      : movement.quantityChange;
  }

  if (loading) return <p aria-live="polite" className="text-sm text-slate-500">{t("loading")}</p>;
  if (!product) return <section><div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/products">{t("backToList")}</Link></div><ErrorNotice>{error || t("loadFailed")}</ErrorNotice></section>;

  return <section>
    <div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/products">{t("backToList")}</Link></div>
    <PageHeading title={product.name} description={t("productDetails")} action={<div className="flex gap-2"><button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => setEditing(true)} type="button">{t("edit")}</button><button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => void toggleArchive()} type="button">{product.isActive ? t("archive") : t("reactivate")}</button></div>} />
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    {notice && <div className="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-800" role="status">{notice}</div>}
    {!product.isActive && <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-900">{t("archivedStockNote")}</div>}

    <div className="grid gap-5 lg:grid-cols-[1.2fr_1fr]">
      <dl className="grid gap-5 rounded-xl border border-slate-200 bg-slate-100 p-6 sm:grid-cols-2">
        <Field label={t("name")} value={product.name} />
        <Field label={t("status")} value={<StatusBadge active={product.isActive} />} />
        <Field label={t("productType")} value={t(product.productType === "standard" ? "standardProduct" : product.productType)} />
        <Field label={t("origin")} value={product.origin ? t(product.origin === "local" ? "localOrigin" : "importedOrigin") : t("unknownOrigin")} />
        <Field label={product.productType === "tobacco" ? t("packPrice") : product.productType === "nuts" ? t("nutsSellingPricePerKg") : t("price")} value={`${formatter.format(product.productType === "tobacco" ? product.tobaccoPackPrice ?? 0 : product.productType === "nuts" ? product.nutsSellingPricePerKg ?? 0 : product.price)} ${t("currencyUnit")}`} />
        {product.productType === "standard" && <><Field label={t("weightedAverageCost")} value={`${formatter.format(product.purchasePrice)} ${t("currencyUnit")}`} /><Field label={t("profitPerUnit")} value={`${formatter.format(product.price - product.purchasePrice)} ${t("currencyUnit")}`} /></>}
        {product.productType === "tobacco" && <><Field label={t("cigarettePrice")} value={`${formatter.format(product.tobaccoCigarettePrice ?? 0)} ${t("currencyUnit")}`} /><Field label={t("tobaccoPacksPerCarton")} value={String(product.packsPerCarton ?? "—")} /><Field label={t("cigarettesPerPack")} value={String(product.cigarettesPerPack ?? "—")} /></>}
        {product.productType === "nuts" && <Field label={t("nutsPurchasePricePerKg")} value={`${formatter.format(product.nutsPurchasePricePerKg ?? 0)} ${t("currencyUnit")}`} />}
        <Field label={`${t("stockQuantity")} (${t(product.stockUnit)})`} value={String(product.stockQuantity)} />
        <Field label={t("minStockThreshold")} value={String(product.minStockThreshold)} />
        <Field label={t("stockStatus")} value={<StockBadge minStockThreshold={product.minStockThreshold} stockQuantity={product.stockQuantity} />} />
        <Field label={t("description")} value={product.description} />
        <Field label={t("createdAt")} value={new Date(product.createdAt).toLocaleString(locale)} />
        <Field label={t("updatedAt")} value={new Date(product.updatedAt).toLocaleString(locale)} />
      </dl>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-6">
        <h2 className="text-base font-semibold">{t("productPhoto")}</h2>
        <div className="mt-3 flex min-h-44 items-center justify-center overflow-hidden rounded-lg bg-slate-50">
          {photoUrl ? (
            <img alt={product.name} className="max-h-64 w-full object-contain" src={photoUrl} />
          ) : (
            <p className="px-4 text-center text-sm text-slate-500">{photoMissing ? t("photoUnavailable") : t("noPhoto")}</p>
          )}
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <label className="cursor-pointer rounded-lg border border-slate-300 px-3 py-2 text-sm">
            {product.imagePath ? t("replacePhoto") : t("choosePhoto")}
            <input accept="image/png,image/jpeg,image/webp" className="sr-only" onChange={replacePhoto} type="file" />
          </label>
          {product.imagePath && <button className="rounded-lg border border-red-200 px-3 py-2 text-sm text-red-700" onClick={() => void removePhoto()} type="button">{t("removePhoto")}</button>}
        </div>
        <p className="mt-2 text-xs text-slate-500">{t("photoHint")}</p>
      </div>
    </div>
    <div className="mt-5"><ProductPhase3Settings product={product}/></div>

    <div className="mt-5 grid gap-5 lg:grid-cols-2">
      <form className="rounded-xl border border-slate-200 bg-slate-100 p-6" onSubmit={submitAdjustment}>
        <h2 className="text-base font-semibold">{t("adjustStock")}</h2>
        <div className="mt-4 grid gap-4 sm:grid-cols-2">
          <label className="block text-sm font-medium">{t("movementType")}
            <select className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setAdjustmentType(event.target.value as "manual_increase" | "manual_decrease")} value={adjustmentType}>
              <option value="manual_increase">{t("increaseStock")}</option>
              <option value="manual_decrease">{t("decreaseStock")}</option>
            </select>
          </label>
          <label className="block text-sm font-medium">{t("quantity")}
            <input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="1" onChange={(event) => setQuantity(event.target.value)} required step="1" type="number" value={quantity} />
          </label>
        </div>
        <label className="mt-4 block text-sm font-medium">{t("reason")}
          <input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setReason(event.target.value)} placeholder={t("adjustmentReasonPlaceholder")} required value={reason} />
        </label>
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-60" disabled={adjusting} type="submit">{adjusting ? t("loading") : t("applyAdjustment")}</button>
          <button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => void runReconciliation()} type="button">{t("reconcileStock")}</button>
        </div>
        {reconciliation && (
          <div className={`mt-4 rounded-lg px-3 py-2 text-sm ${reconciliation.matches ? "bg-emerald-50 text-emerald-800" : "bg-red-50 text-red-800"}`} role="status">
            <div>{reconciliation.matches ? t("reconciliationMatches") : t("reconciliationMismatch")}</div>
            <div className="mt-1 text-xs">{t("expectedStock")}: {reconciliation.expectedQuantity} · {t("cachedStock")}: {reconciliation.cachedQuantity}</div>
          </div>
        )}
      </form>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-6">
        <h2 className="text-base font-semibold">{t("stockHistory")}</h2>
        {movements.length === 0 ? <p className="mt-3 text-sm text-slate-500">{t("noStockMovements")}</p> : (
          <div className="mt-3 overflow-x-auto">
            <table className="w-full min-w-[520px] text-start text-sm">
              <thead className="text-xs uppercase tracking-wide text-slate-500"><tr>
                <th className="py-2 text-start">{t("movementDate")}</th>
                <th className="py-2 text-start">{t("movementType")}</th>
                <th className="py-2 text-end">{t("movementQuantity")}</th>
                <th className="py-2 text-start">{t("movementReason")}</th>
              </tr></thead>
              <tbody className="divide-y divide-slate-100">
                {movements.map((movement) => <tr key={movement.id}>
                  <td className="py-2 pe-3 text-xs text-slate-600">{new Date(movement.createdAt).toLocaleString(locale)}</td>
                  <td className="py-2 pe-3">{movementLabel(movement)}</td>
                  <td className={`py-2 pe-3 text-end tabular-nums ${signedQuantity(movement) < 0 ? "text-red-700" : "text-emerald-700"}`}>{signedQuantity(movement) > 0 ? "+" : ""}{signedQuantity(movement)}</td>
                  <td className="py-2 text-slate-600">{movement.reason || movement.notes || t("emptyValue")}</td>
                </tr>)}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>

    {editing && <ProductForm onCancel={() => setEditing(false)} onSave={save} product={product} />}
  </section>;
}
