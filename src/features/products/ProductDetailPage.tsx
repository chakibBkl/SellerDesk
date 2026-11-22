import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";

import { archiveProduct, getProduct, reactivateProduct, updateProduct } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product } from "../../types/api";
import { ErrorNotice, Field, PageHeading, StatusBadge } from "../shared";
import { ProductForm } from "./ProductForm";

export default function ProductDetailPage() {
  const { id } = useParams();
  const { t, language } = useLanguage();
  const [product, setProduct] = useState<Product | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [editing, setEditing] = useState(false);

  async function refresh() {
    if (!id || !/^\d+$/.test(id)) {
      setError(t("loadFailed")); setLoading(false); return;
    }
    try { setProduct(await getProduct(Number(id))); setError(""); }
    catch { setError(t("loadFailed")); }
    finally { setLoading(false); }
  }
  useEffect(() => { void refresh(); }, [id]);

  async function save(input: Parameters<typeof updateProduct>[1]) {
    if (!product) return;
    setProduct(await updateProduct(product.id, input));
    setEditing(false);
  }

  async function toggleArchive() {
    if (!product) return;
    if (product.isActive && !window.confirm(t("archiveProductConfirm"))) return;
    try {
      setProduct(product.isActive ? await archiveProduct(product.id) : await reactivateProduct(product.id));
    } catch { setError(t("unexpectedError")); }
  }

  if (loading) return <p aria-live="polite" className="text-sm text-slate-500">{t("loading")}</p>;
  if (!product) return <section><div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/products">{t("backToList")}</Link></div><ErrorNotice>{error || t("loadFailed")}</ErrorNotice></section>;
  return <section>
    <div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/products">{t("backToList")}</Link></div>
    <PageHeading title={product.name} description={t("productDetails")} action={<div className="flex gap-2"><button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => setEditing(true)} type="button">{t("edit")}</button><button className="rounded-lg border border-slate-300 px-4 py-2 text-sm" onClick={() => void toggleArchive()} type="button">{product.isActive ? t("archive") : t("reactivate")}</button></div>} />
    {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}
    <dl className="grid gap-5 rounded-xl border border-slate-200 bg-white p-6 sm:grid-cols-2">
      <Field label={t("name")} value={product.name} />
      <Field label={t("status")} value={<StatusBadge active={product.isActive} />} />
      <Field label={t("price")} value={`${new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ").format(product.price)} ${t("currencyUnit")}`} />
      <Field label={t("description")} value={product.description} />
      <Field label={t("createdAt")} value={new Date(product.createdAt).toLocaleString(language === "ar" ? "ar-DZ" : "fr-DZ")} />
      <Field label={t("updatedAt")} value={new Date(product.updatedAt).toLocaleString(language === "ar" ? "ar-DZ" : "fr-DZ")} />
    </dl>
    {editing && <ProductForm onCancel={() => setEditing(false)} onSave={save} product={product} />}
  </section>;
}
