import { useState, type ChangeEvent, type FormEvent } from "react";

import { ApiClientError } from "../../lib/api";
import type { ProductClassificationInput, TobaccoBundleInput } from "../../types/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, ProductInput } from "../../types/api";
import { ErrorNotice } from "../shared";

const MAX_PHOTO_BYTES = 5 * 1024 * 1024;
const ACCEPTED_PHOTO_TYPES = ["image/png", "image/jpeg", "image/webp"];

export function ProductForm({
  product,
  onSave,
  onCancel,
  onAdjustStock,
}: {
  product: Product | null;
  onSave: (input: ProductInput, initialStock: number | null, photo: File | null, classification: ProductClassificationInput, bundles: TobaccoBundleInput[]) => Promise<void>;
  onCancel: () => void;
  onAdjustStock?: (product: Product, targetStock: number, reason: string) => Promise<number>;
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
  const [currentStock, setCurrentStock] = useState(product?.stockQuantity ?? 0);
  const [targetStock, setTargetStock] = useState(String(product?.stockQuantity ?? 0));
  const [stockReason, setStockReason] = useState("");
  const [stockError, setStockError] = useState("");
  const [stockSaving, setStockSaving] = useState(false);
  const [photo, setPhoto] = useState<File | null>(null);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [productType, setProductType] = useState<ProductClassificationInput["productType"]>(product?.productType ?? "standard");
  const [origin, setOrigin] = useState<ProductClassificationInput["origin"]>(product?.origin ?? null);
  const [packsPerCarton, setPacksPerCarton] = useState(String(product?.packsPerCarton ?? ""));
  const [cigarettesPerPack, setCigarettesPerPack] = useState(String(product?.cigarettesPerPack ?? ""));
  const [packPrice, setPackPrice] = useState(String(product?.tobaccoPackPrice ?? ""));
  const [cigarettePrice, setCigarettePrice] = useState(String(product?.tobaccoCigarettePrice ?? ""));
  const [nutsPurchasePricePerKg, setNutsPurchasePricePerKg] = useState(String(product?.nutsPurchasePricePerKg ?? ""));
  const [nutsSellingPricePerKg, setNutsSellingPricePerKg] = useState(String(product?.nutsSellingPricePerKg ?? ""));
  const [bundles, setBundles] = useState<TobaccoBundleInput[]>([]);
  const [bundleQuantity, setBundleQuantity] = useState("");
  const [bundlePrice, setBundlePrice] = useState("");

  async function updateStock() {
    if (!product || !onAdjustStock) return;
    const target = Number(targetStock);
    if (!Number.isSafeInteger(target) || target < 0) {
      setStockError(t("invalidStockValue"));
      return;
    }
    if (target === currentStock) {
      setStockError("");
      return;
    }
    if (!stockReason.trim()) {
      setStockError(t("reasonRequired"));
      return;
    }
    setStockSaving(true);
    setStockError("");
    try {
      const updatedStock = await onAdjustStock(product, target, stockReason.trim());
      setCurrentStock(updatedStock);
      setTargetStock(String(updatedStock));
      setStockReason("");
    } catch {
      setStockError(t("stockAdjustmentFailed"));
    } finally {
      setStockSaving(false);
    }
  }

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
    if (productType === "standard" && (!Number.isSafeInteger(sellingAmount) || sellingAmount <= 0)) {
      return setError(t("positivePrice"));
    }
    if ((productType === "standard" || product) && (!Number.isSafeInteger(purchaseAmount) || purchaseAmount < 0)) {
      return setError(t("invalidPurchasePrice"));
    }
    if (!Number.isSafeInteger(thresholdAmount) || thresholdAmount < 0) {
      return setError(t("invalidThreshold"));
    }
    if (initialAmount !== null && (!Number.isSafeInteger(initialAmount) || initialAmount < 0)) {
      return setError(t("invalidStockValue"));
    }
    if (product && product.stockQuantity > 0 && product.productType !== productType) {
      return setError(t("productTypeChangeRequiresEmptyStock"));
    }
    const tobaccoValues = [packsPerCarton, cigarettesPerPack, packPrice, cigarettePrice].map(Number);
    const nutsValues = [nutsPurchasePricePerKg, nutsSellingPricePerKg].map(Number);
    if (productType === "tobacco" && tobaccoValues.some((value) => !Number.isSafeInteger(value) || value <= 0)) {
      return setError(t("invalidTobaccoConfiguration"));
    }
    if (productType === "nuts" && (!Number.isSafeInteger(nutsValues[0]) || nutsValues[0] < 0 || !Number.isSafeInteger(nutsValues[1]) || nutsValues[1] <= 0)) {
      return setError(t("invalidNutsConfiguration"));
    }

    setError("");
    setSaving(true);
    try {
      const classification: ProductClassificationInput = {
        productType,
        origin,
        packsPerCarton: productType === "tobacco" ? tobaccoValues[0] : null,
        cigarettesPerPack: productType === "tobacco" ? tobaccoValues[1] : null,
        packPrice: productType === "tobacco" ? tobaccoValues[2] : null,
        cigarettePrice: productType === "tobacco" ? tobaccoValues[3] : null,
        nutsPurchasePricePerKg: productType === "nuts" ? nutsValues[0] : null,
        nutsSellingPricePerKg: productType === "nuts" ? nutsValues[1] : null,
      };
      await onSave(
        {
          name,
          description: description.trim() || null,
          price: productType === "tobacco" ? tobaccoValues[2] : productType === "nuts" ? nutsValues[1] : sellingAmount,
          purchasePrice: productType === "standard" || product ? purchaseAmount : 0,
          minStockThreshold: thresholdAmount,
        },
        initialAmount !== null && productType !== "standard" ? 0 : initialAmount,
        photo,
        classification,
        productType === "tobacco" && !product ? bundles : [],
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
      <section aria-labelledby="product-form-title" aria-modal="true" className="max-h-full w-full max-w-2xl overflow-y-auto rounded-xl bg-slate-100 p-6 shadow-xl" role="dialog">
        <h2 className="text-lg font-semibold" id="product-form-title">{product ? t("editProduct") : t("addProduct")}</h2>
        <form className="mt-5 space-y-4" onSubmit={submit}>
          <label className="block text-sm font-medium">{t("name")}<input autoFocus className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setName(event.target.value)} required value={name} /></label>
          <label className="block text-sm font-medium">{t("description")}<textarea className="mt-1 block min-h-24 w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setDescription(event.target.value)} value={description} /></label>
          <div className="grid gap-4 sm:grid-cols-2">
            <label className="block text-sm font-medium">{t("productType")}<select className="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-normal" disabled={Boolean(product && product.stockQuantity > 0)} onChange={(event) => setProductType(event.target.value as ProductClassificationInput["productType"])} value={productType}><option value="standard">{t("standardProduct")}</option><option value="tobacco">{t("tobacco")}</option><option value="nuts">{t("nuts")}</option></select></label>
            <label className="block text-sm font-medium">{t("origin")}<select className="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-normal" onChange={(event) => setOrigin(event.target.value ? event.target.value as "local" | "imported" : null)} value={origin ?? ""}><option value="">{t("unknownOrigin")}</option><option value="local">{t("localOrigin")}</option><option value="imported">{t("importedOrigin")}</option></select></label>
          </div>
          {productType === "tobacco" && <div className="rounded-lg border border-slate-200 bg-white p-4"><h3 className="text-sm font-semibold">{t("tobaccoConfiguration")}</h3><div className="mt-3 grid gap-3 sm:grid-cols-2">
            <label className="block text-sm">{t("tobaccoPacksPerCarton")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2" min="1" onChange={(event) => setPacksPerCarton(event.target.value)} required step="1" type="number" value={packsPerCarton} /></label>
            <label className="block text-sm">{t("cigarettesPerPack")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2" min="1" onChange={(event) => setCigarettesPerPack(event.target.value)} required step="1" type="number" value={cigarettesPerPack} /></label>
            <label className="block text-sm">{t("packPrice")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2" min="1" onChange={(event) => setPackPrice(event.target.value)} required step="1" type="number" value={packPrice} /></label>
            <label className="block text-sm">{t("cigarettePrice")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2" min="1" onChange={(event) => setCigarettePrice(event.target.value)} required step="1" type="number" value={cigarettePrice} /></label>
          </div>{!product && <div className="mt-4 border-t border-slate-200 pt-3"><h4 className="text-sm font-medium">{t("tobaccoBundles")}</h4><div className="mt-2 flex flex-wrap gap-2"><label className="sr-only" htmlFor="new-bundle-quantity">{t("bundleCigaretteCount")}</label><input className="w-36 rounded-lg border border-slate-300 px-3 py-2 text-sm" id="new-bundle-quantity" min="1" onChange={(event) => setBundleQuantity(event.target.value)} placeholder={t("bundleCigaretteCount")} step="1" type="number" value={bundleQuantity} /><label className="sr-only" htmlFor="new-bundle-price">{t("bundlePrice")}</label><input className="w-36 rounded-lg border border-slate-300 px-3 py-2 text-sm" id="new-bundle-price" min="1" onChange={(event) => setBundlePrice(event.target.value)} placeholder={t("bundlePrice")} step="1" type="number" value={bundlePrice} /><button className="rounded-lg border border-slate-300 px-3 py-2 text-sm" onClick={() => { const quantity = Number(bundleQuantity); const amount = Number(bundlePrice); if (!Number.isSafeInteger(quantity) || quantity <= 0 || !Number.isSafeInteger(amount) || amount <= 0 || bundles.some((bundle) => bundle.cigaretteQuantity === quantity)) { setError(t("invalidBundleConfiguration")); return; } setBundles((current) => [...current, { cigaretteQuantity: quantity, sellingPrice: amount }]); setBundleQuantity(""); setBundlePrice(""); setError(""); }} type="button">{t("addBundle")}</button></div><ul className="mt-2 space-y-1 text-sm">{bundles.map((bundle) => <li className="flex items-center justify-between gap-3" key={bundle.cigaretteQuantity}><span>{bundle.cigaretteQuantity} · {bundle.sellingPrice} {t("currencyUnit")}</span><button aria-label={`${t("remove")} ${bundle.cigaretteQuantity}`} className="text-blue-800 hover:underline" onClick={() => setBundles((current) => current.filter((item) => item.cigaretteQuantity !== bundle.cigaretteQuantity))} type="button">{t("remove")}</button></li>)}</ul></div>}</div>}
          {productType === "nuts" && <div className="rounded-lg border border-slate-200 bg-white p-4"><h3 className="text-sm font-semibold">{t("nutsConfiguration")}</h3><div className="mt-3 grid gap-3 sm:grid-cols-2"><label className="block text-sm">{t("nutsPurchasePricePerKg")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2" min="0" onChange={(event) => setNutsPurchasePricePerKg(event.target.value)} required step="1" type="number" value={nutsPurchasePricePerKg} /></label><label className="block text-sm">{t("nutsSellingPricePerKg")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2" min="1" onChange={(event) => setNutsSellingPricePerKg(event.target.value)} required step="1" type="number" value={nutsSellingPricePerKg} /></label></div></div>}
          <div className="grid gap-4 sm:grid-cols-2">
            {productType === "standard" && <><label className="block text-sm font-medium">{t("price")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="1" onChange={(event) => setPrice(event.target.value)} required step="1" type="number" value={price} /></label>
            <label className="block text-sm font-medium">{product ? t("weightedAverageCost") : t("purchasePrice")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal read-only:bg-slate-50" min="0" onChange={(event) => setPurchasePrice(event.target.value)} readOnly={Boolean(product && product.stockQuantity > 0)} required step="1" type="number" value={purchasePrice} />{product && product.stockQuantity > 0 && <span className="mt-1 block text-xs font-normal text-slate-500">{t("weightedAverageCostLocked")}</span>}</label></>}
            <label className="block text-sm font-medium">{t("minStockThreshold")}<input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="0" onChange={(event) => setMinStockThreshold(event.target.value)} required step="1" type="number" value={minStockThreshold} /></label>
            {product ? (
              onAdjustStock ? (
                <div className="rounded-lg border border-slate-200 bg-slate-50 p-3">
                  <div className="text-sm font-medium text-slate-700">{t("currentStock")}: <span className="tabular-nums">{currentStock}</span></div>
                  <label className="mt-2 block text-sm font-medium">{t("newStockQuantity")}
                    <input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" min="0" onChange={(event) => setTargetStock(event.target.value)} required step="1" type="number" value={targetStock} />
                  </label>
                  <label className="mt-2 block text-sm font-medium">{t("reason")}
                    <input className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal" onChange={(event) => setStockReason(event.target.value)} placeholder={t("adjustmentReasonPlaceholder")} value={stockReason} />
                  </label>
                  {stockError && <p className="mt-2 text-xs text-red-700" role="alert">{stockError}</p>}
                  <button className="mt-3 rounded-lg border border-slate-300 px-3 py-2 text-xs font-medium text-slate-700 hover:bg-white disabled:cursor-not-allowed disabled:opacity-50" disabled={stockSaving || Number(targetStock) === currentStock} onClick={() => void updateStock()} type="button">{stockSaving ? t("loading") : t("applyAdjustment")}</button>
                </div>
              ) : (
                <div className="rounded-lg bg-slate-50 px-3 py-2 text-sm text-slate-600">
                  <div className="font-medium text-slate-700">{t("stockQuantity")}: {product.stockQuantity}</div>
                  <div className="mt-1 text-xs">{t("editStockNote")}</div>
                </div>
              )
            ) : productType !== "standard" ? (
              <div className="rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm text-slate-600">{t("specialProductInitialStockHint")}</div>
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
