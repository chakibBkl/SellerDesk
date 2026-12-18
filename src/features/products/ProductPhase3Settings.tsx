import { useEffect, useState, type FormEvent } from "react";

import {
  listTobaccoBundles,
  saveTobaccoBundle,
  setTobaccoBundleActive,
} from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Product, TobaccoBundle } from "../../types/api";
import { ErrorNotice } from "../shared";

const inputClass = "w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm";

export function ProductPhase3Settings({ product }: { product: Product }) {
  const { t } = useLanguage();
  const [bundles, setBundles] = useState<TobaccoBundle[]>([]);
  const [bundleQuantity, setBundleQuantity] = useState("");
  const [bundlePrice, setBundlePrice] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (product.productType !== "tobacco") {
      setBundles([]);
      return;
    }
    void listTobaccoBundles(product.id)
      .then(setBundles)
      .catch(() => setError(t("loadFailed")));
  }, [product.id, product.productType, t]);

  async function addBundle(event: FormEvent) {
    event.preventDefault();
    const quantity = Number(bundleQuantity);
    const price = Number(bundlePrice);
    if (!Number.isSafeInteger(quantity) || quantity <= 0 || !Number.isSafeInteger(price) || price <= 0) {
      setError(t("invalidBundleConfiguration"));
      return;
    }
    setError("");
    setBusy(true);
    try {
      setBundles(await saveTobaccoBundle(product.id, { cigaretteQuantity: quantity, sellingPrice: price }));
      setBundleQuantity("");
      setBundlePrice("");
    } catch {
      setError(t("unexpectedError"));
    } finally {
      setBusy(false);
    }
  }

  async function toggleBundle(bundle: TobaccoBundle) {
    setError("");
    setBusy(true);
    try {
      await setTobaccoBundleActive(bundle.id, !bundle.isActive);
      setBundles(await listTobaccoBundles(product.id));
    } catch {
      setError(t("unexpectedError"));
    } finally {
      setBusy(false);
    }
  }

  if (product.productType !== "tobacco") return null;

  return (
    <section className="rounded-xl border border-slate-200 bg-white p-5">
      <h2 className="font-semibold">{t("tobaccoBundles")}</h2>
      {error && <div className="mt-3"><ErrorNotice>{error}</ErrorNotice></div>}
      <form className="mt-3 flex flex-wrap gap-2" onSubmit={addBundle}>
        <label className="sr-only" htmlFor="bundle-cigarette-quantity">{t("bundleCigaretteCount")}</label>
        <input className={`${inputClass} max-w-48`} id="bundle-cigarette-quantity" min="1" onChange={(event) => setBundleQuantity(event.target.value)} placeholder={t("bundleCigaretteCount")} required step="1" type="number" value={bundleQuantity} />
        <label className="sr-only" htmlFor="bundle-selling-price">{t("bundlePrice")}</label>
        <input className={`${inputClass} max-w-48`} id="bundle-selling-price" min="1" onChange={(event) => setBundlePrice(event.target.value)} placeholder={t("bundlePrice")} required step="1" type="number" value={bundlePrice} />
        <button className="rounded-md border border-slate-300 px-3 py-2 text-sm disabled:opacity-50" disabled={busy}>{t("addBundle")}</button>
      </form>
      <ul className="mt-3 space-y-1 text-sm">
        {bundles.map((bundle) => (
          <li className="flex items-center justify-between gap-3" key={bundle.id}>
            <span>{bundle.cigaretteQuantity} {t("cigaretteUnit")} · {bundle.sellingPrice} {t("currencyUnit")}</span>
            <span className="flex items-center gap-2">
              <span>{bundle.isActive ? t("activeRecords") : t("archivedRecords")}</span>
              <button className="text-xs text-blue-800 hover:underline" disabled={busy} onClick={() => void toggleBundle(bundle)} type="button">{bundle.isActive ? t("archive") : t("reactivate")}</button>
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
