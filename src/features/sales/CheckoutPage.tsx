import { useEffect, useRef, useState } from "react";
import { useSearchParams } from "react-router-dom";

import {
  createSpecialSale,
  getPosProductPhoto,
  listPosCustomers,
  listPosProducts,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { PosCustomer, PosProduct } from "../../types/api";
import { ErrorNotice } from "../shared";
import { useProductPhotoUrls } from "../shared/useProductPhotoUrls";
import { addPurchaseLine, changePurchaseQuantity, removePurchaseLine, type PurchaseLine } from "./purchaseCart";
import {
  calculateRemainingDebt,
  isValidInitialPayment,
} from "./purchaseMath";

const inputClass = "w-full rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm outline-none focus:border-blue-600 focus:ring-2 focus:ring-blue-100";

export default function CheckoutPage() {
  const { t, language } = useLanguage();
  const [searchParams] = useSearchParams();
  const requestedCustomerId = searchParams.get("customerId");
  const [products, setProducts] = useState<PosProduct[]>([]);
  const productPhotoUrls = useProductPhotoUrls(products, getPosProductPhoto);
  const [customers, setCustomers] = useState<PosCustomer[]>([]);
  const [customerSearch, setCustomerSearch] = useState("");
  const [productSearch, setProductSearch] = useState("");
  const [purchase, setPurchase] = useState<PurchaseLine[]>([]);
  const [selectedCustomerId, setSelectedCustomerId] = useState(requestedCustomerId ?? "");
  const [saleNotes, setSaleNotes] = useState("");
  const [paidNow, setPaidNow] = useState("0");
  const [kridiOpen, setKridiOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const submissionLock = useRef(false);

  useEffect(() => {
    let active = true;
    async function loadCatalogue() {
      try {
        const [loadedProducts, loadedCustomers] = await Promise.all([
          listPosProducts(),
          listPosCustomers(),
        ]);
        if (!active) return;
        setProducts(loadedProducts);
        setCustomers(loadedCustomers);
        if (requestedCustomerId && !loadedCustomers.some((customer) => String(customer.id) === requestedCustomerId)) {
          setSelectedCustomerId("");
        }
      } catch {
        if (active) setError(t("loadFailed"));
      } finally {
        if (active) setLoading(false);
      }
    }
    void loadCatalogue();
    return () => { active = false; };
  }, [requestedCustomerId, t]);

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;
  const productsById = new Map(products.map((product) => [product.id, product]));
  const selectedCustomer = customers.find((customer) => String(customer.id) === selectedCustomerId) ?? null;
  const lineTotal=(line:PurchaseLine)=>{const product=productsById.get(line.productId);const price=Number(line.unitPrice)||0;if(product?.productType==="nuts")return Math.floor((price*line.quantity+500)/1000);return price*line.quantity;};
  const total = purchase.reduce((sum,line)=>sum+lineTotal(line),0);
  const cartIsValid = purchase.length > 0 && Number.isSafeInteger(total) && total > 0 && purchase.every((line) => {
    const product = productsById.get(line.productId);
    const price = Number(line.unitPrice);
    const baseFactor=product?.productType==="tobacco"?(line.saleUnit==="cigarette"?1:line.saleUnit==="bundle"?(product.tobaccoBundles.find(b=>b.id===line.bundleId)?.cigaretteQuantity??0):(product.cigarettesPerPack??0)):1;
    return product !== undefined &&
      Number.isSafeInteger(line.quantity) &&
      line.quantity > 0 &&
      line.quantity*baseFactor <= product.stockQuantity &&
      Number.isSafeInteger(price) &&
      price > 0 && (line.saleUnit!=="bundle"||Boolean(line.bundleId)) && (line.priceOverride===undefined || Boolean(line.overrideReason?.trim()&&line.overridePin));
  });
  const parsedPaidNow = paidNow.trim() === "" ? 0 : Number(paidNow);
  const paymentIsValid = isValidInitialPayment(total, parsedPaidNow);
  const dueAfterPayment = paymentIsValid ? calculateRemainingDebt(total, parsedPaidNow) : total;
  const customerQuery = customerSearch.trim().toLocaleLowerCase(language === "ar" ? "ar-DZ" : "fr-DZ");
  const productQuery = productSearch.trim().toLocaleLowerCase(language === "ar" ? "ar-DZ" : "fr-DZ");
  const visibleCustomers = customers.filter((customer) =>
    !customerQuery || customer.name.toLocaleLowerCase(language === "ar" ? "ar-DZ" : "fr-DZ").includes(customerQuery),
  );
  const visibleProducts = products.filter((product) =>
    !productQuery || product.name.toLocaleLowerCase(language === "ar" ? "ar-DZ" : "fr-DZ").includes(productQuery),
  );

  function addProduct(product: PosProduct) {
    const unit=product.productType==="tobacco"?"pack":product.productType==="nuts"?"gram":"unit";
    const def=unit==="pack"?(product.tobaccoPackPrice??product.price):unit==="gram"?(product.nutsSellingPricePerKg??product.price):product.price;
    const available=unit==="pack"?Math.floor(product.stockQuantity/(product.cigarettesPerPack??1)):product.stockQuantity;
    setPurchase((current) => addPurchaseLine(current, product.id, available, def).map((line)=>line.productId===product.id?{...line,saleUnit:unit}:line));
    setError("");
  }

  function removeProduct(productId: number) {
    setPurchase((current) => removePurchaseLine(current, productId));
  }

  function selectCustomer(customerId: string) {
    if (customerId === selectedCustomerId) return;
    if (purchase.length > 0 && !window.confirm(t("customerSwitchClearsCart"))) return;
    setPurchase([]);
    setSaleNotes("");
    setPaidNow("0");
    setKridiOpen(false);
    setSelectedCustomerId(customerId);
    setError("");
  }

  async function completePurchase(initialPayment: number) {
    if (submissionLock.current) return;
    setError("");
    if (!cartIsValid) {
      setError(purchase.length === 0 ? t("cartRequired") : t("positivePrice"));
      return;
    }
    if (!isValidInitialPayment(total, initialPayment)) {
      setError(t("invalidPayment"));
      return;
    }
    if (kridiOpen && !selectedCustomer) {
      setError(t("kridiRequiresCustomer"));
      return;
    }

    submissionLock.current = true;
    setSubmitting(true);
    try {
      const created = await createSpecialSale({
        customerId: selectedCustomer?.id ?? null,
        items: purchase.map((line) => ({
          productId: line.productId,
          quantity: line.quantity,
          saleUnit:line.saleUnit,
          bundleId:line.bundleId,
          priceOverride:line.priceOverride,
          overrideReason:line.overrideReason,
          overridePin:line.overridePin,
        })),
        initialPayment,
        notes: saleNotes.trim() || null,
      });
      setPurchase([]);
      setSelectedCustomerId("");
      setSaleNotes("");
      setPaidNow("0");
      setKridiOpen(false);
      setNotice(`${t("saleCreated")} — ${created.sale.saleNumber}`);
      try {
        const [freshProducts, freshCustomers] = await Promise.all([
          listPosProducts(),
          listPosCustomers(),
        ]);
        setProducts(freshProducts);
        setCustomers(freshCustomers);
      } catch {
        setError(t("loadFailed"));
      }
    } catch {
      setError(t("saleFailed"));
    } finally {
      submissionLock.current = false;
      setSubmitting(false);
    }
  }

  if (loading) return <p aria-live="polite" className="text-sm text-slate-500">{t("loading")}</p>;

  return (
    <section className="-mt-6 sm:-mt-8">
      {notice && <div className="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-900" role="status">{notice}</div>}
      {error && <div className="mb-4"><ErrorNotice>{error}</ErrorNotice></div>}

      <div className="grid items-start gap-1 grid-cols-[minmax(12rem,0.85fr)_minmax(17rem,2fr)_minmax(19rem,1fr)]">
        <section aria-label={t("customers")} className="min-w-0 rounded-xl border border-slate-200 bg-white p-4">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-base font-semibold">{t("customers")}</h2>
            <span className="rounded-full bg-slate-100 px-2 py-0.5 text-xs tabular-nums text-slate-600">{customers.length}</span>
          </div>
          <label className="mt-3 block">
            <span className="sr-only">{t("search")}</span>
            <input className={inputClass} onChange={(event) => setCustomerSearch(event.target.value)} placeholder={t("customerSearchPlaceholder")} type="search" value={customerSearch} />
          </label>
          <button
            aria-pressed={!selectedCustomerId}
            className={`mt-3 w-full rounded-lg px-3 py-2 text-start text-sm font-medium ${!selectedCustomerId ? "bg-blue-50 text-blue-800 ring-1 ring-blue-200" : "text-slate-600 hover:bg-slate-50"}`}
            onClick={() => selectCustomer("")}
            type="button"
          >
            {t("walkInCustomer")}
          </button>
          <div className="mt-2 max-h-[42vh] space-y-1 overflow-y-auto">
            {visibleCustomers.length === 0 ? (
              <p className="px-3 py-4 text-sm text-slate-500">{t("noCustomers")}</p>
            ) : visibleCustomers.map((customer) => {
              const selected = String(customer.id) === selectedCustomerId;
              return (
                <div className={`rounded-lg px-2 py-2 ${selected ? "bg-blue-50 ring-1 ring-blue-200" : "hover:bg-slate-50"}`} key={customer.id}>
                  <div className="flex items-center gap-1">
                    <button aria-pressed={selected} className={`min-w-0 flex-1 text-start text-sm ${selected ? "font-semibold text-blue-900" : "text-slate-700"}`} onClick={() => selectCustomer(String(customer.id))} type="button">
                      <span className="block truncate">{customer.name}</span>
                      {(customer.amountDue > 0 || customer.availableCredit > 0) && <span className={`mt-1 block truncate text-xs tabular-nums ${customer.availableCredit > 0 ? "text-emerald-700" : "text-amber-700"}`}>
                        {customer.availableCredit > 0 ? t("availableCredit") : t("amountDue")}: {money(customer.availableCredit > 0 ? customer.availableCredit : customer.amountDue)}
                      </span>}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        <section aria-label={t("products")} className="min-w-0 rounded-xl border border-slate-200 bg-white p-4">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-base font-semibold">{t("products")}</h2>
          </div>
          <label className="mt-3 block">
            <span className="sr-only">{t("search")}</span>
            <input className={inputClass} onChange={(event) => setProductSearch(event.target.value)} placeholder={t("productSearchPlaceholder")} type="search" value={productSearch} />
          </label>
          {visibleProducts.length === 0 ? (
            <p className="mt-4 text-sm text-slate-500">{t("noProducts")}</p>
          ) : (
            <div className="mt-3 grid max-h-[62vh] grid-cols-2 gap-3 overflow-y-auto p-0.5 sm:grid-cols-3 xl:grid-cols-4">
              {visibleProducts.map((product) => {
                const line = purchase.find((item) => item.productId === product.id);
                const atLimit = product.stockQuantity < 1 || (line?.quantity ?? 0) >= product.stockQuantity;
                return (
                  <div className="group relative min-w-0" key={product.id}>
                  <button
                    aria-label={product.name}
                    className="flex aspect-square w-full min-w-0 flex-col overflow-hidden rounded-xl border border-slate-200 bg-white p-2 text-start hover:border-blue-400 hover:bg-blue-50/40 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-700 disabled:cursor-not-allowed disabled:opacity-55"
                    disabled={atLimit}
                    onClick={() => addProduct(product)}
                    type="button"
                  >
                    <span className="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden rounded-lg bg-slate-50">
                      <span aria-hidden="true" className="text-3xl text-slate-300">▧</span>
                    {productPhotoUrls[product.id] && <img
                      alt=""
                      aria-hidden="true"
                      className="absolute inset-0 h-full w-full object-cover"
                      onError={(event) => { event.currentTarget.style.display = "none"; }}
                      src={productPhotoUrls[product.id]}
                    />}
                      {product.stockQuantity < 1 && <span className="absolute inset-x-1 bottom-1 rounded bg-slate-100/90 px-1 py-0.5 text-center text-[10px] font-medium text-slate-600">{t("outOfStock")}</span>}
                    </span>
                    <span className="mt-1 line-clamp-2 min-h-0 w-full text-center text-xs font-medium leading-4 text-slate-800">{product.name}</span>
                  </button>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        <section aria-label={t("purchaseListTitle")} className="min-w-0 rounded-xl border border-slate-200 bg-white p-4">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-base font-semibold">{t("purchaseListTitle")}</h2>
            <span className="text-xs tabular-nums text-slate-500">{purchase.reduce((count, line) => count + line.quantity, 0)}</span>
          </div>
          {selectedCustomer && <p className="mt-3 truncate rounded-lg bg-blue-50 px-3 py-2 text-sm font-medium text-blue-900">{selectedCustomer.name}</p>}

          {purchase.length === 0 ? (
            <p className="mt-4 rounded-lg bg-slate-50 px-3 py-5 text-center text-sm text-slate-500">{t("cartEmpty")}</p>
          ) : (
            <ul className="mt-3 max-h-[38vh] divide-y divide-slate-100 overflow-y-auto">
              {purchase.map((line) => {
                const product = productsById.get(line.productId);
                if (!product) return null;
                return (
                  <li className="py-3" key={line.productId}>
                    <div className="flex items-center justify-between gap-2">
                      <span className="min-w-0 break-words text-sm font-medium text-slate-900">{product.name}</span>
                      <div className="flex shrink-0 items-center gap-2">
                        <div aria-label={t("quantity")} className="flex items-center gap-1 rounded-full bg-blue-50 p-1">
                          <button aria-label={`${t("decreaseQuantity")} ${product.name}`} className="h-7 w-7 rounded-full text-sm font-semibold text-blue-900 hover:bg-blue-100 disabled:cursor-not-allowed disabled:opacity-40" disabled={line.quantity <= 1} onClick={() => setPurchase((current) => changePurchaseQuantity(current, product.id, -1, product.stockQuantity))} type="button">−</button>
                          <span className="min-w-7 text-center text-xs font-semibold tabular-nums text-blue-900">× {line.quantity}</span>
                          <button aria-label={`${t("increaseQuantity")} ${product.name}`} className="h-7 w-7 rounded-full text-sm font-semibold text-blue-900 hover:bg-blue-100 disabled:cursor-not-allowed disabled:opacity-40" disabled={line.quantity*(line.saleUnit==="pack"?(product.cigarettesPerPack??1):line.saleUnit==="bundle"?(product.tobaccoBundles.find(b=>b.id===line.bundleId)?.cigaretteQuantity??1):1)>product.stockQuantity} onClick={() => setPurchase((current) => changePurchaseQuantity(current, product.id, 1, Math.floor(product.stockQuantity/(line.saleUnit==="pack"?(product.cigarettesPerPack??1):line.saleUnit==="bundle"?(product.tobaccoBundles.find(b=>b.id===line.bundleId)?.cigaretteQuantity??1):1))))} type="button">+</button>
                        </div>
                        <button aria-label={`${t("remove")} ${product.name}`} className="rounded-md px-2 py-1 text-lg leading-none text-slate-400 hover:bg-red-50 hover:text-red-700" onClick={() => removeProduct(product.id)} type="button">×</button>
                      </div>
                    </div>
                    {(product.productType==="tobacco"||product.productType==="nuts")&&<div className="mt-2 grid gap-2 sm:grid-cols-2">
                      <label className="text-xs text-slate-600">{t("saleUnit")}<select className={`${inputClass} mt-1`} onChange={e=>{const unit=e.target.value as "pack"|"cigarette"|"bundle"|"gram";const bundle=product.tobaccoBundles.find(b=>b.isActive);const price=unit==="pack"?product.tobaccoPackPrice:unit==="cigarette"?product.tobaccoCigarettePrice:unit==="bundle"?bundle?.sellingPrice:product.nutsSellingPricePerKg;setPurchase(curr=>curr.map(l=>l.productId===product.id?{...l,quantity:1,saleUnit:unit,bundleId:unit==="bundle"?bundle?.id:undefined,unitPrice:String(price??product.price),priceOverride:undefined,overrideReason:undefined,overridePin:undefined}:l));}} value={line.saleUnit??"unit"}><option value={product.productType==="nuts"?"gram":"pack"}>{product.productType==="nuts"?t("gram"):t("packPrice")}</option>{product.productType==="tobacco"&&<><option value="cigarette">{t("cigarettePrice")}</option><option disabled={product.tobaccoBundles.length===0} value="bundle">{t("tobaccoBundles")}</option></>}</select></label>
                      {line.saleUnit==="bundle"&&<label className="text-xs text-slate-600">{t("tobaccoBundles")}<select className={`${inputClass} mt-1`} onChange={e=>{const b=product.tobaccoBundles.find(x=>String(x.id)===e.target.value);if(b)setPurchase(curr=>curr.map(l=>l.productId===product.id?{...l,bundleId:b.id,unitPrice:String(b.sellingPrice)}:l));}} value={line.bundleId??""}>{product.tobaccoBundles.map(b=><option key={b.id} value={b.id}>{b.cigaretteQuantity} · {money(b.sellingPrice)}</option>)}</select></label>}
                      <label className="text-xs text-slate-600">{product.productType==="nuts"?t("saleQuantityGrams"):t("quantity")}<input className={`${inputClass} mt-1`} min="1" onChange={e=>setPurchase(curr=>curr.map(l=>l.productId===product.id?{...l,quantity:Number(e.target.value)}:l))} type="number" value={line.quantity}/></label>
                      {product.productType==="tobacco"&&<label className="text-xs text-slate-600">{t("priceOverride")}<input className={`${inputClass} mt-1`} min="1" onChange={e=>setPurchase(curr=>curr.map(l=>{if(l.productId!==product.id)return l;const raw=e.target.value;return raw===""?{...l,priceOverride:undefined,unitPrice:String(l.saleUnit==="cigarette"?product.tobaccoCigarettePrice:l.saleUnit==="bundle"?product.tobaccoBundles.find(b=>b.id===l.bundleId)?.sellingPrice:product.tobaccoPackPrice)}:{...l,priceOverride:Number(raw),unitPrice:raw};}))} type="number" value={line.priceOverride??""}/></label>}
                      {product.productType==="tobacco"&&line.priceOverride!==undefined&&<><label className="text-xs text-slate-600">{t("overrideReason")}<input className={`${inputClass} mt-1`} onChange={e=>setPurchase(curr=>curr.map(l=>l.productId===product.id?{...l,overrideReason:e.target.value}:l))} value={line.overrideReason??""}/></label><label className="text-xs text-slate-600">{t("verifyPin")}<input className={`${inputClass} mt-1`} inputMode="numeric" maxLength={12} onChange={e=>setPurchase(curr=>curr.map(l=>l.productId===product.id?{...l,overridePin:e.target.value}:l))} type="password" value={line.overridePin??""}/></label></>}
                    </div>}
                  </li>
                );
              })}
            </ul>
          )}

          {/* <label className="mt-3 block text-xs font-medium text-slate-600">
            {t("saleNotes")}
            <textarea className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal" onChange={(event) => setSaleNotes(event.target.value)} rows={2} value={saleNotes} />
          </label> */}

          <div className="mt-4 border-t border-slate-200 pt-3">
            <div className="flex items-center justify-between gap-3">
              <span className="text-sm font-medium text-slate-600">{t("saleTotal")}</span>
              <span className="text-xl font-bold tabular-nums text-slate-900">{money(total)}</span>
            </div>
            <div className="mt-3 flex flex-col justify-between gap-2">
              <button className="rounded-lg bg-emerald-700 px-3 py-2.5 text-sm font-semibold text-white hover:bg-emerald-800 disabled:cursor-not-allowed disabled:opacity-50" disabled={!cartIsValid || submitting} onClick={() => void completePurchase(total)} type="button">
                {t("fullPayment")}
              </button>
              <button className="rounded-lg border border-amber-400 bg-amber-50 px-3 py-2.5 text-sm font-semibold text-amber-900 hover:bg-amber-100 disabled:cursor-not-allowed disabled:opacity-50" disabled={!cartIsValid || submitting || !selectedCustomer} onClick={() => { setPaidNow("0"); setKridiOpen(true); }} type="button">
                {t("kridi")}
              </button>
            </div>
          </div>

          {kridiOpen && (
            <div aria-labelledby="kridi-title" className="mt-4 rounded-xl border border-amber-200 bg-amber-50/60 p-4" role="group">
              <h3 className="font-semibold text-slate-900" id="kridi-title">{t("kridi")}</h3>
              <p className="mt-1 text-xs text-slate-600">{t("kridiDescription")}</p>
              <dl className="mt-3 space-y-2 text-sm">
                <div className="flex justify-between gap-3"><dt className="text-slate-600">{t("saleTotal")}</dt><dd className="font-medium tabular-nums">{money(total)}</dd></div>
                <label className="block font-medium">
                  {t("amountPaidNow")}
                  <input aria-label={t("amountPaidNow")} className={`${inputClass} mt-1`} max={total} min={0} onChange={(event) => setPaidNow(event.target.value)} step={1} type="number" value={paidNow} />
                </label>
                <div className="flex justify-between gap-3 border-t border-amber-200 pt-2"><dt className="font-medium text-slate-700">{t("remainingAmount")}</dt><dd className="font-bold tabular-nums text-amber-900">{money(dueAfterPayment)}</dd></div>
              </dl>
              {!paymentIsValid && <p className="mt-2 text-xs text-red-700">{t("invalidPayment")}</p>}
              <div className="mt-3 flex justify-end gap-2">
                <button className="rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm font-medium" onClick={() => setKridiOpen(false)} type="button">{t("cancel")}</button>
                <button className="rounded-lg bg-amber-700 px-3 py-2 text-sm font-semibold text-white hover:bg-amber-800 disabled:opacity-50" disabled={!cartIsValid || !paymentIsValid || submitting} onClick={() => void completePurchase(parsedPaidNow)} type="button">{t("confirmPurchase")}</button>
              </div>
            </div>
          )}
        </section>
      </div>
    </section>
  );
}
