import { useEffect, useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";

import { createSale, listCustomers, listProducts } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import type { Customer, Product } from "../../types/api";
import { ErrorNotice, PageHeading } from "../shared";

interface CartLine {
  productId: number;
  quantity: number;
}

export default function CheckoutPage() {
  const { t, language } = useLanguage();
  const navigate = useNavigate();
  const [products, setProducts] = useState<Product[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [search, setSearch] = useState("");
  const [cart, setCart] = useState<CartLine[]>([]);
  const [customerId, setCustomerId] = useState("");
  const [payment, setPayment] = useState("0");
  const [notes, setNotes] = useState("");
  const [loading, setLoading] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let active = true;
    Promise.all([listProducts("", "active"), listCustomers("", "active")])
      .then(([loadedProducts, loadedCustomers]) => {
        if (!active) return;
        setProducts(loadedProducts);
        setCustomers(loadedCustomers);
      })
      .catch(() => {
        if (active) setError(t("loadFailed"));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [t]);

  const formatter = new Intl.NumberFormat(language === "ar" ? "ar-DZ" : "fr-DZ");
  const money = (value: number) => `${formatter.format(value)} ${t("currencyUnit")}`;
  const productsById = new Map(products.map((product) => [product.id, product]));
  const total = cart.reduce(
    (sum, line) => sum + (productsById.get(line.productId)?.price ?? 0) * line.quantity,
    0,
  );
  const parsedPayment = payment.trim() === "" ? 0 : Number(payment);
  const paymentIsValid = Number.isSafeInteger(parsedPayment) && parsedPayment >= 0;
  const isWalkIn = customerId === "";
  const walkInOverpayment = isWalkIn && paymentIsValid && parsedPayment > total;
  const credit = !isWalkIn && paymentIsValid ? Math.max(parsedPayment - total, 0) : 0;
  const query = search.trim().toLowerCase();
  const visibleProducts = products.filter(
    (product) => !query || product.name.toLowerCase().includes(query),
  );

  function addProduct(product: Product) {
    setCart((current) => {
      const existing = current.find((line) => line.productId === product.id);
      if (existing) {
        if (existing.quantity >= product.stockQuantity) return current;
        return current.map((line) =>
          line.productId === product.id
            ? { ...line, quantity: line.quantity + 1 }
            : line,
        );
      }
      return [...current, { productId: product.id, quantity: 1 }];
    });
  }

  function updateQuantity(productId: number, quantity: number) {
    const product = productsById.get(productId);
    if (!product || !Number.isSafeInteger(quantity) || quantity < 1) return;
    setCart((current) =>
      current.map((line) =>
        line.productId === productId
          ? { ...line, quantity: Math.min(quantity, product.stockQuantity) }
          : line,
      ),
    );
  }

  function removeLine(productId: number) {
    setCart((current) => current.filter((line) => line.productId !== productId));
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError("");
    if (cart.length === 0) {
      setError(t("cartRequired"));
      return;
    }
    for (const line of cart) {
      const product = productsById.get(line.productId);
      if (!product) {
        setError(t("unexpectedError"));
        return;
      }
      if (!Number.isSafeInteger(line.quantity) || line.quantity < 1) {
        setError(t("invalidQuantity"));
        return;
      }
      if (line.quantity > product.stockQuantity) {
        setError(t("insufficientStock"));
        return;
      }
    }
    if (!paymentIsValid) {
      setError(t("invalidPayment"));
      return;
    }
    if (walkInOverpayment) {
      setError(t("paymentExceedsTotal"));
      return;
    }

    setSubmitting(true);
    try {
      const created = await createSale({
        customerId: customerId === "" ? null : Number(customerId),
        items: cart.map((line) => ({
          productId: line.productId,
          quantity: line.quantity,
        })),
        initialPayment: parsedPayment,
        notes: notes.trim() || null,
      });
      navigate(`/sales/${created.sale.id}`);
    } catch {
      setError(t("saleFailed"));
    } finally {
      setSubmitting(false);
    }
  }

  if (loading) {
    return (
      <p aria-live="polite" className="text-sm text-slate-500">
        {t("loading")}
      </p>
    );
  }

  return (
    <section>
      <div className="mb-4">
        <Link className="text-sm text-blue-800 hover:underline" to="/sales">
          {t("backToSales")}
        </Link>
      </div>
      <PageHeading title={t("newSale")} description={t("checkoutDescription")} />

      {error && (
        <div className="mb-4">
          <ErrorNotice>{error}</ErrorNotice>
        </div>
      )}

      <div className="grid gap-5 xl:grid-cols-[1.1fr_1fr]">
        <div className="rounded-xl border border-slate-200 bg-white p-5">
          <h2 className="text-base font-semibold">{t("products")}</h2>
          <label className="mt-3 block">
            <span className="sr-only">{t("search")}</span>
            <input
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-blue-600 focus:ring-2 focus:ring-blue-100"
              onChange={(event) => setSearch(event.target.value)}
              placeholder={t("productSearchPlaceholder")}
              type="search"
              value={search}
            />
          </label>
          {visibleProducts.length === 0 ? (
            <p className="mt-4 text-sm text-slate-500">{t("noProducts")}</p>
          ) : (
            <ul className="mt-3 divide-y divide-slate-100">
              {visibleProducts.map((product) => {
                const inCart = cart.find((line) => line.productId === product.id);
                const soldOut = product.stockQuantity <= 0;
                const atLimit = soldOut || (inCart?.quantity ?? 0) >= product.stockQuantity;
                return (
                  <li className="flex flex-wrap items-center gap-3 py-3" key={product.id}>
                    <div className="min-w-0 flex-1">
                      <div className="font-medium text-slate-900">{product.name}</div>
                      <div className="mt-1 text-xs text-slate-500">
                        {t("availableStock")}: {product.stockQuantity}
                      </div>
                    </div>
                    <div className="text-sm font-medium tabular-nums">{money(product.price)}</div>
                    <button
                      className="rounded-lg border border-slate-300 px-3 py-1.5 text-sm font-medium hover:bg-slate-50 disabled:opacity-50"
                      disabled={atLimit}
                      onClick={() => addProduct(product)}
                      type="button"
                    >
                      {t("addToCart")}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        <form
          className="rounded-xl border border-slate-200 bg-white p-5"
          onSubmit={submit}
        >
          <h2 className="text-base font-semibold">{t("cart")}</h2>
          {cart.length === 0 ? (
            <p className="mt-3 text-sm text-slate-500">{t("cartEmpty")}</p>
          ) : (
            <div className="mt-3 overflow-x-auto">
              <table className="w-full min-w-[460px] text-start text-sm">
                <thead className="text-xs uppercase tracking-wide text-slate-500">
                  <tr>
                    <th className="py-2 text-start">{t("item")}</th>
                    <th className="py-2 text-end">{t("unitPrice")}</th>
                    <th className="py-2 text-center">{t("quantity")}</th>
                    <th className="py-2 text-end">{t("subtotal")}</th>
                    <th className="py-2 text-end">{t("remove")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {cart.map((line) => {
                    const product = productsById.get(line.productId);
                    if (!product) return null;
                    return (
                      <tr key={line.productId}>
                        <td className="py-2 pe-2">{product.name}</td>
                        <td className="py-2 text-end tabular-nums">{money(product.price)}</td>
                        <td className="py-2 text-center">
                          <input
                            aria-label={`${t("quantity")} ${product.name}`}
                            className="w-16 rounded-lg border border-slate-300 px-2 py-1 text-center"
                            max={product.stockQuantity}
                            min={1}
                            onChange={(event) =>
                              updateQuantity(line.productId, Number(event.target.value))
                            }
                            step="1"
                            type="number"
                            value={line.quantity}
                          />
                        </td>
                        <td className="py-2 text-end tabular-nums">
                          {money(product.price * line.quantity)}
                        </td>
                        <td className="py-2 text-end">
                          <button
                            className="text-sm font-medium text-red-700 hover:underline"
                            onClick={() => removeLine(line.productId)}
                            type="button"
                          >
                            {t("remove")}
                          </button>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}

          <div className="mt-5 grid gap-4">
            <label className="block text-sm font-medium">
              {t("customer")}
              <select
                className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal"
                onChange={(event) => setCustomerId(event.target.value)}
                value={customerId}
              >
                <option value="">{t("walkInCustomer")}</option>
                {customers.map((customer) => (
                  <option key={customer.id} value={customer.id}>
                    {customer.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="block text-sm font-medium">
              {t("initialPayment")}
              <input
                className="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-normal"
                min="0"
                onChange={(event) => setPayment(event.target.value)}
                step="1"
                type="number"
                value={payment}
              />
            </label>
            {walkInOverpayment && (
              <p className="text-sm text-red-700" role="alert">
                {t("paymentExceedsTotal")}
              </p>
            )}
            {credit > 0 && (
              <p className="rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900" role="status">
                {t("overpaymentCredit")} {t("unallocatedCredit")}: {money(credit)}
              </p>
            )}
            <label className="block text-sm font-medium">
              {t("saleNotes")}
              <textarea
                className="mt-1 block min-h-20 w-full rounded-lg border border-slate-300 px-3 py-2 font-normal"
                onChange={(event) => setNotes(event.target.value)}
                value={notes}
              />
            </label>
          </div>

          <dl className="mt-5 space-y-2 rounded-lg bg-slate-50 px-4 py-3 text-sm">
            <div className="flex items-center justify-between">
              <dt className="text-slate-600">{t("saleTotal")}</dt>
              <dd className="font-semibold tabular-nums">{money(total)}</dd>
            </div>
            <div className="flex items-center justify-between">
              <dt className="text-slate-600">{t("paidAmount")}</dt>
              <dd className="tabular-nums">{money(paymentIsValid ? parsedPayment : 0)}</dd>
            </div>
            <div className="flex items-center justify-between">
              <dt className="text-slate-600">{t("remainingAmount")}</dt>
              <dd className="tabular-nums">
                {money(Math.max(total - (paymentIsValid ? parsedPayment : 0), 0))}
              </dd>
            </div>
          </dl>

          <button
            className="mt-5 w-full rounded-lg bg-blue-700 px-4 py-2.5 text-sm font-medium text-white hover:bg-blue-800 disabled:opacity-60"
            disabled={submitting || cart.length === 0}
            type="submit"
          >
            {submitting ? t("loading") : t("completeSale")}
          </button>
        </form>
      </div>
    </section>
  );
}
