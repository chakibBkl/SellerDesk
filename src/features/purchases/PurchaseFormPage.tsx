import { useEffect, useMemo, useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { apiErrorMessage, createSpecialPurchase, listProducts, listSuppliers } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, Supplier } from "../../types/api";
import { ErrorNotice, PageHeading } from "../shared";
import { isValidCartonQuantity } from "./cartonQuantity";

type Line = { productId: number; quantity: string; purchaseUnit: "unit"|"carton"|"gram"|"kg"; unitPurchasePrice: number };
const inputClass = "rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm";
export default function PurchaseFormPage() {
  const { t, language } = useLanguage();
  const navigate = useNavigate();
  const [suppliers, setSuppliers] = useState<Supplier[]>([]);
  const [products, setProducts] = useState<Product[]>([]);
  const [supplierId, setSupplierId] = useState<number | "">("");
  const [items, setItems] = useState<Line[]>([]);
  const [payment, setPayment] = useState(0);
  const [method, setMethod] = useState("cash");
  const [notes, setNotes] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  useEffect(() => {
    void Promise.all([listSuppliers("", "active"), listProducts("", "active")]).then(([s, p]) => { setSuppliers(s); setProducts(p); })
      .catch((cause) => setError(`${t("loadFailed")}: ${apiErrorMessage(cause)}`));
  }, [t]);
  const gramsFor = (line: Line) => line.purchaseUnit === "kg" ? Math.round(Number(line.quantity) * 1000) : Number(line.quantity);
  const lineTotal = (line: Line) => {
    const product = products.find((p) => p.id === line.productId);
    if (product?.productType === "nuts") return Math.floor((line.unitPurchasePrice * gramsFor(line) + 500) / 1000);
    return line.unitPurchasePrice * Number(line.quantity);
  };
  const total = useMemo(() => items.reduce((sum, item) => sum + lineTotal(item), 0), [items, products]);
  const money = (n: number) => `${new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ").format(n)} ${t("currencyUnit")}`;
  function addItem(productId: number) {
    if (items.some(item => item.productId === productId)) return;
    const product = products.find(item => item.id === productId);
    if (product) setItems(current => [...current, { productId, quantity: "1", purchaseUnit: product.productType === "tobacco" ? "carton" : product.productType === "nuts" ? "kg" : "unit", unitPurchasePrice: product.productType === "nuts" ? (product.nutsPurchasePricePerKg ?? 0) : product.productType === "tobacco" ? 0 : product.purchasePrice }]);
  }
  function updateLine(index: number, field: "quantity" | "unitPurchasePrice" | "purchaseUnit", value: string | number) {
    setItems(current => current.map((item, i) => i === index ? { ...item, [field]: value } : item));
  }
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const invalidCarton = items.some((item) => {
      const product = products.find((candidate) => candidate.id === item.productId);
      return product?.productType === "tobacco" &&
        (item.purchaseUnit !== "carton" || !isValidCartonQuantity(item.quantity));
    });
    if (invalidCarton) { setError(t("invalidCartonQuantity")); return; }
    if (supplierId === "" || items.length === 0 || items.some(item => !Number.isFinite(Number(item.quantity)) || Number(item.quantity) <= 0 || (item.purchaseUnit !== "kg" && !Number.isSafeInteger(Number(item.quantity))) || (item.purchaseUnit === "kg" && !/^\d+(\.\d{1,3})?$/.test(item.quantity)) || !Number.isSafeInteger(item.unitPurchasePrice) || item.unitPurchasePrice < 0)) {
      setError(t("invalidPurchase")); return;
    }
    if (!Number.isSafeInteger(total) || !Number.isSafeInteger(payment) || payment < 0 || payment > total) { setError(t("paymentExceedsPurchase")); return; }
    setError(""); setSaving(true);
    try {
      const created = await createSpecialPurchase({ supplierId, items, initialPayment: payment, paymentMethod: method, notes: notes.trim() || null });
      navigate(`/purchases/${created.purchase.id}`);
    } catch (cause) { setError(`${t("invalidPurchase")}: ${apiErrorMessage(cause)}`); }
    finally { setSaving(false); }
  }
  return <section>
    <div className="mb-4"><Link className="text-sm text-blue-800 hover:underline" to="/purchases">{t("backToList")}</Link></div>
    <PageHeading title={t("createSupplierPurchase")} description={t("costMethodNote")} />
    {suppliers.length === 0 && <div className="mb-4"><ErrorNotice>{t("noActiveSuppliers")}</ErrorNotice></div>}
    {products.length === 0 && <div className="mb-4"><ErrorNotice>{t("noActiveProducts")}</ErrorNotice></div>}
    <form className="space-y-5" onSubmit={submit}>
      <label className="block text-sm font-medium">{t("supplier")}<select className={`mt-1 block w-full ${inputClass}`} onChange={e => setSupplierId(e.target.value ? Number(e.target.value) : "")} required value={supplierId}>
        <option value="">{t("selectSupplier")}</option>{suppliers.map(s => <option key={s.id} value={s.id}>{s.name}</option>)}
      </select></label>
      <section className="rounded-xl border border-slate-200 bg-white p-4">
        <div className="flex flex-wrap items-center justify-between gap-3"><h2 className="font-semibold">{t("purchaseListTitle")}</h2>
          <select aria-label={t("selectProduct")} className={inputClass} onChange={e => { if (e.target.value) addItem(Number(e.target.value)); e.currentTarget.value = ""; }} value="">
            <option value="">{t("selectProduct")}</option>{products.filter(p => !items.some(i => i.productId === p.id)).map(p => <option key={p.id} value={p.id}>{p.name} — {new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ").format(p.stockQuantity)} {t("quantity")}</option>)}
          </select>
        </div>
        {items.length === 0 ? <p className="mt-4 text-sm text-slate-500">{t("cartEmpty")}</p> :
          <div className="mt-4 overflow-x-auto"><table className="w-full min-w-[650px] text-start text-sm">
            <thead className="text-xs uppercase text-slate-500"><tr><th className="py-2 text-start">{t("products")}</th><th className="py-2 text-end">{t("quantity")}</th><th className="py-2 text-end">{t("purchaseUnitPrice")}</th><th className="py-2 text-end">{t("subtotal")}</th><th /></tr></thead>
            <tbody className="divide-y divide-slate-100">{items.map((item, index) => {
              const product = products.find(p => p.id === item.productId)!;
              return <tr key={item.productId}><td className="py-3">{product.name} <span className="text-xs text-slate-500">({t("currentStock")}: {product.stockQuantity})</span></td>
                <td className="py-3 text-end"><div className="inline-flex gap-1"><input aria-label={t("quantity")} className={`w-24 text-end ${inputClass}`} min={item.purchaseUnit === "kg" ? "0.001" : "1"} onChange={e => updateLine(index, "quantity", e.target.value)} step={item.purchaseUnit === "kg" ? "0.001" : "1"} type="number" value={item.quantity} /><select aria-label={t("purchaseUnit")} className={inputClass} onChange={e => updateLine(index,"purchaseUnit",e.target.value)} value={item.purchaseUnit}>{(product.productType==="tobacco"?["carton"]:product.productType==="nuts"?["kg","gram"]:["unit"]).map(unit=><option key={unit} value={unit}>{t(unit as "unit")}</option>)}</select></div></td>
                <td className="py-3 text-end"><input aria-label={t("purchaseUnitPrice")} className={`w-32 text-end ${inputClass}`} min="0" onChange={e => updateLine(index, "unitPurchasePrice", Number(e.target.value))} type="number" value={item.unitPurchasePrice} /></td>
                <td className="py-3 text-end tabular-nums">{money(lineTotal(item))}</td>
                <td className="py-3 ps-3"><button className="text-red-700 hover:underline" onClick={() => setItems(lines => lines.filter((_, i) => i !== index))} type="button">{t("remove")}</button></td>
              </tr>;
            })}</tbody>
          </table></div>}
      </section>
      <section className="grid gap-4 rounded-xl border border-slate-200 bg-white p-5 sm:grid-cols-2">
        <p className="text-lg font-semibold">{t("purchaseTotal")}: <span className="tabular-nums">{money(total)}</span></p>
        <label className="text-sm font-medium">{t("initialSupplierPayment")}<input className={`mt-1 block w-full ${inputClass}`} max={total} min="0" onChange={e => setPayment(Number(e.target.value))} type="number" value={payment} /></label>
        <label className="text-sm font-medium">{t("paymentMethod")}<select className={`mt-1 block w-full ${inputClass}`} onChange={e => setMethod(e.target.value)} value={method}>
          <option value="cash">{t("cashPayment")}</option><option value="bank_transfer">{t("paymentBankTransfer")}</option><option value="other">{t("paymentOther")}</option>
        </select></label>
        <label className="text-sm font-medium">{t("purchaseNotes")}<textarea className={`mt-1 block w-full ${inputClass}`} onChange={e => setNotes(e.target.value)} value={notes} /></label>
      </section>
      {error && <ErrorNotice>{error}</ErrorNotice>}
      <div className="flex justify-end gap-2"><Link className="rounded-lg border border-slate-300 px-4 py-2 text-sm" to="/purchases">{t("cancel")}</Link><button className="rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" disabled={saving || suppliers.length === 0 || products.length === 0} type="submit">{saving ? t("loading") : t("save")}</button></div>
    </form>
  </section>;
}
