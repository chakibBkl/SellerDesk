import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";

import { archiveProduct, createProduct, listProducts, reactivateProduct } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, RecordStatus } from "../../types/api";
import { ErrorNotice, PageHeading, SearchAndStatus, StatusBadge } from "../shared";
import { ProductForm } from "./ProductForm";

export default function ProductsPage() {
  const { t, language } = useLanguage();
  const [products, setProducts] = useState<Product[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<RecordStatus>("active");
  const [formOpen, setFormOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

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

  async function save(input: Parameters<typeof createProduct>[0]) {
    await createProduct(input);
    setFormOpen(false);
    await refresh();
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
      {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
      {!error && <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
        {loading ? <p aria-live="polite" className="p-6 text-sm text-slate-500">{t("loading")}</p> : products.length === 0 ? <p className="p-6 text-sm text-slate-500">{t("noProducts")}</p> : (
          <div className="overflow-x-auto"><table className="w-full min-w-[620px] text-start text-sm">
            <thead className="bg-slate-50 text-xs uppercase tracking-wide text-slate-500"><tr><th className="px-4 py-3 text-start">{t("name")}</th><th className="px-4 py-3 text-start">{t("price")}</th><th className="px-4 py-3 text-start">{t("status")}</th><th className="px-4 py-3 text-end">{t("edit")}</th></tr></thead>
            <tbody className="divide-y divide-slate-100">{products.map((product) => <tr key={product.id} className="hover:bg-slate-50">
              <td className="px-4 py-3"><Link className="font-medium text-blue-800 hover:underline" to={`/products/${product.id}`}>{product.name}</Link>{product.description && <div className="mt-1 max-w-md truncate text-xs text-slate-500">{product.description}</div>}</td>
              <td className="px-4 py-3 tabular-nums">{new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ").format(product.price)} {t("currencyUnit")}</td>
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
