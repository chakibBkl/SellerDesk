import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import {
  archiveProduct,
  createProduct,
  listProducts,
  reactivateProduct,
  saveProductPhoto,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, ProductInput, RecordStatus } from "../../types/api";
import {
  ErrorNotice,
  PageHeading,
  SearchAndStatus,
  StatusBadge,
  StockBadge,
} from "../shared";
import { ProductForm } from "./ProductForm";

export default function ProductsPage() {
  const { t, language } = useLanguage();
  const [products, setProducts] = useState<Product[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<RecordStatus>("active");
  const [formOpen, setFormOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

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

  async function save(input: ProductInput, initialStock: number | null, photo: File | null) {
    const created = await createProduct({ ...input, initialStock: initialStock ?? 0 });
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
    <section>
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
      {!error && <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
        {loading ? <p aria-live="polite" className="p-6 text-sm text-slate-500">{t("loading")}</p> : products.length === 0 ? <p className="p-6 text-sm text-slate-500">{t("noProducts")}</p> : (
          <div className="overflow-x-auto"><table className="w-full min-w-[980px] text-start text-sm">
            <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500"><tr>
              <th className="px-4 py-3 text-start">{t("name")}</th>
              <th className="px-4 py-3 text-start">{t("price")}</th>
              <th className="px-4 py-3 text-start">{t("purchasePrice")}</th>
              <th className="px-4 py-3 text-start">{t("profitPerUnit")}</th>
              <th className="px-4 py-3 text-start">{t("stockQuantity")}</th>
              <th className="px-4 py-3 text-start">{t("stockStatus")}</th>
              <th className="px-4 py-3 text-start">{t("status")}</th>
              <th className="px-4 py-3 text-end">{t("edit")}</th>
            </tr></thead>
            <tbody className="divide-y divide-slate-100">{products.map((product) => <tr key={product.id} className="hover:bg-slate-50">
              <td className="px-4 py-3"><Link className="font-medium text-blue-800 hover:underline" to={`/products/${product.id}`}>{product.name}</Link>{product.description && <div className="mt-1 max-w-md truncate text-xs text-slate-500">{product.description}</div>}</td>
              <td className="px-4 py-3 tabular-nums">{formatter.format(product.price)} {t("currencyUnit")}</td>
              <td className="px-4 py-3 tabular-nums">{formatter.format(product.purchasePrice)} {t("currencyUnit")}</td>
              <td className="px-4 py-3 tabular-nums">{formatter.format(product.price - product.purchasePrice)} {t("currencyUnit")}</td>
              <td className="px-4 py-3 tabular-nums"><div className="font-medium">{product.stockQuantity}</div><div className="text-xs text-slate-500">{t("minStockThreshold")}: {product.minStockThreshold}</div></td>
              <td className="px-4 py-3"><StockBadge minStockThreshold={product.minStockThreshold} stockQuantity={product.stockQuantity} /></td>
              <td className="px-4 py-3"><StatusBadge active={product.isActive} /></td>
              <td className="px-4 py-3 text-end"><button className="text-sm font-medium text-blue-800 hover:underline" onClick={() => void setArchived(product, product.isActive)} type="button">{product.isActive ? t("archive") : t("reactivate")}</button></td>
            </tr>)}</tbody>
          </table></div>
        )}
      </div>}
      {formOpen && <ProductForm onCancel={() => setFormOpen(false)} onSave={save} product={null} />}
    </section>
  );
}
