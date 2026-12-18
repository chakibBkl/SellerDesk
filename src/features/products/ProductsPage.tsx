import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import {
  archiveProduct,
  createProduct,
  getProductPhoto,
  listProducts,
  reactivateProduct,
  saveTobaccoBundle,
  saveProductPhoto,
  setProductClassification,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, ProductClassificationInput, ProductInput, RecordStatus, TobaccoBundleInput } from "../../types/api";
import {
  ErrorNotice,
  PageHeading,
  SearchAndStatus,
  StatusBadge,
  StockBadge,
} from "../shared";
import { ProductForm } from "./ProductForm";
import { useProductPhotoUrls } from "../shared/useProductPhotoUrls";

export default function ProductsPage() {
  const { t, language } = useLanguage();
  const [products, setProducts] = useState<Product[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<RecordStatus>("active");
  const [formOpen, setFormOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const photoUrls = useProductPhotoUrls(products, getProductPhoto);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      setProducts(await listProducts(search, status));
      setError("");
    } catch {
      setError(t("loadFailed"));
    } finally {
      setLoading(false);
    }
  }, [search, status, t]);

  useEffect(() => { void refresh(); }, [refresh]);

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const alertCount = products.filter(
    (product) => product.isActive && product.stockQuantity <= product.minStockThreshold,
  ).length;

  async function save(input: ProductInput, initialStock: number | null, photo: File | null, classification: ProductClassificationInput, bundles: TobaccoBundleInput[]) {
    const created = await createProduct({ ...input, initialStock: initialStock ?? 0 });
    try {
      await setProductClassification(created.id, classification);
      for (const bundle of bundles) await saveTobaccoBundle(created.id, bundle);
    } catch {
      setFormOpen(false);
      await refresh();
      setError(t("productConfigurationSaveFailed"));
      return;
    }
    let photoFailed = false;
    if (photo) {
      try {
        await saveProductPhoto(created.id, photo);
      } catch {
        photoFailed = true;
      }
    }
    setFormOpen(false);
    await refresh();
    setNotice(photoFailed ? t("photoUploadFailed") : "");
  }

  async function setArchived(product: Product, archived: boolean) {
    if (archived && !window.confirm(t("archiveProductConfirm"))) return;
    try {
      if (archived) await archiveProduct(product.id);
      else await reactivateProduct(product.id);
      await refresh();
    } catch {
      setError(t("unexpectedError"));
    }
  }

  return (
    <section className="flex min-h-[calc(100vh-6rem)] w-full flex-col">
      <PageHeading title={t("products")} description={t("manageProducts")} action={<button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white hover:bg-blue-800" onClick={() => setFormOpen(true)} type="button">{t("addProduct")}</button>} />
      <SearchAndStatus onSearch={setSearch} onStatus={setStatus} placeholder={t("searchProducts")} search={search} status={status} />
      {alertCount > 0 && (
        <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-900" role="status">
          <span className="font-medium">{t("stockAlerts")}: </span>
          {alertCount} {t("productsNeedAttention")}
        </div>
      )}
      {notice && <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-900" role="status">{notice}</div>}
      {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
      {!error && <div className="flex-1 rounded-xl border border-slate-200 bg-slate-100 p-4 sm:p-5">
        {loading ? <p aria-live="polite" className="p-6 text-sm text-slate-500">{t("loading")}</p> : products.length === 0 ? <p className="p-6 text-sm text-slate-500">{t("noProducts")}</p> : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,15rem),1fr))] gap-4">
            {products.map((product) => (
              <article className="min-w-0 overflow-hidden rounded-xl border border-slate-200 bg-slate-100 transition-shadow hover:shadow-md" key={product.id}>
                <Link aria-label={`${product.name} — ${t("edit")}`} className="block focus-visible:outline-2 focus-visible:outline-blue-700" to={`/products/${product.id}`}>
                  <div className="aspect-square overflow-hidden bg-slate-100">
                    {photoUrls[product.id] ? <img alt={product.name} className="h-full w-full object-cover" loading="lazy" src={photoUrls[product.id]} /> : <div aria-hidden="true" className="flex h-full items-center justify-center text-6xl text-slate-300">▧</div>}
                  </div>
                  <div className="px-3 pt-3">
                    <h2 className="truncate text-base font-semibold text-slate-900">{product.name}</h2>
                    <span className="mt-1 inline-flex rounded-full border border-slate-300 bg-white px-2 py-0.5 text-xs font-medium text-slate-700">{t(product.productType === "standard" ? "standardProduct" : product.productType)}</span>
                    {product.description && <p className="mt-1 line-clamp-2 min-h-8 text-xs text-slate-500">{product.description}</p>}
                  </div>
                </Link>
                <dl className="grid grid-cols-2 gap-x-3 gap-y-2 px-3 py-3 text-xs">
                  <div><dt className="text-slate-500">{product.productType === "tobacco" ? t("packPrice") : product.productType === "nuts" ? t("nutsSellingPricePerKg") : t("price")}</dt><dd className="mt-0.5 font-medium tabular-nums">{formatter.format(product.productType === "tobacco" ? product.tobaccoPackPrice ?? 0 : product.productType === "nuts" ? product.nutsSellingPricePerKg ?? 0 : product.price)} {t("currencyUnit")}</dd></div>
                  {product.productType === "standard" ? <><div><dt className="text-slate-500">{t("weightedAverageCost")}</dt><dd className="mt-0.5 font-medium tabular-nums">{formatter.format(product.purchasePrice)} {t("currencyUnit")}</dd></div><div><dt className="text-slate-500">{t("profitPerUnit")}</dt><dd className="mt-0.5 font-medium tabular-nums">{formatter.format(product.price - product.purchasePrice)} {t("currencyUnit")}</dd></div></> : product.productType === "tobacco" ? <><div><dt className="text-slate-500">{t("cigarettePrice")}</dt><dd className="mt-0.5 font-medium tabular-nums">{formatter.format(product.tobaccoCigarettePrice ?? 0)} {t("currencyUnit")}</dd></div><div><dt className="text-slate-500">{t("cigarettesPerPack")}</dt><dd className="mt-0.5 font-medium tabular-nums">{product.cigarettesPerPack ?? "—"}</dd></div></> : <div><dt className="text-slate-500">{t("nutsPurchasePricePerKg")}</dt><dd className="mt-0.5 font-medium tabular-nums">{formatter.format(product.nutsPurchasePricePerKg ?? 0)} {t("currencyUnit")}</dd></div>}
                  <div><dt className="text-slate-500">{t("stockQuantity")} ({t(product.stockUnit)})</dt><dd className="mt-0.5 font-medium tabular-nums">{product.stockQuantity} <span className="font-normal text-slate-500">/ {product.minStockThreshold} {t("minStockThreshold")}</span></dd></div>
                </dl>
                <div className="flex items-center justify-between gap-2 border-t border-slate-100 px-3 py-2.5">
                  <div className="flex flex-wrap items-center gap-2"><StatusBadge active={product.isActive} /><StockBadge minStockThreshold={product.minStockThreshold} stockQuantity={product.stockQuantity} /></div>
                  <button className="shrink-0 text-xs font-medium text-blue-800 hover:underline" onClick={() => void setArchived(product, product.isActive)} type="button">{product.isActive ? t("archive") : t("reactivate")}</button>
                </div>
              </article>
            ))}
          </div>
        )}
      </div>}
      {formOpen && <ProductForm onCancel={() => setFormOpen(false)} onSave={save} product={null} />}
    </section>
  );
}
