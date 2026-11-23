import { useEffect, useState } from "react";
import {
  NavLink,
  Outlet,
  Route,
  Routes,
  useOutletContext,
} from "react-router-dom";

import { getDatabaseHealth } from "./lib/api";
import { useLanguage } from "./lib/i18n";
import type { DatabaseHealth } from "./types/api";
import ProductsPage from "./features/products/ProductsPage";
import ProductDetailPage from "./features/products/ProductDetailPage";
import CustomersPage from "./features/customers/CustomersPage";
import CustomerDetailPage from "./features/customers/CustomerDetailPage";
import SalesPage from "./features/sales/SalesPage";
import CheckoutPage from "./features/sales/CheckoutPage";
import SaleDetailPage from "./features/sales/SaleDetailPage";

interface ShellContext {
  databaseHealth: DatabaseHealth | null;
  databaseError: boolean;
}

function ApplicationShell() {
  const { language, setLanguage, t } = useLanguage();
  const [databaseHealth, setDatabaseHealth] = useState<DatabaseHealth | null>(null);
  const [databaseError, setDatabaseError] = useState(false);

  useEffect(() => {
    let active = true;

    getDatabaseHealth()
      .then((health) => {
        if (active) setDatabaseHealth(health);
      })
      .catch(() => {
        if (active) {
          setDatabaseError(true);
        }
      });

    return () => {
      active = false;
    };
  }, []);

  return (
    <div className="flex min-h-screen bg-slate-50 text-slate-900">
      <aside className="flex w-60 shrink-0 flex-col border-e border-slate-200 bg-white px-5 py-6">
        <div className="text-xl font-semibold tracking-tight">SellerDesk</div>
        <nav aria-label={t("primaryNavigation")} className="mt-9">
          <div className="space-y-1">
            {[
              { to: "/", label: t("home"), end: true },
              { to: "/products", label: t("products"), end: false },
              { to: "/customers", label: t("customers"), end: false },
              { to: "/sales", label: t("sales"), end: false },
            ].map((item) => (
              <NavLink
                className={({ isActive }) => `block rounded-lg px-3 py-2 text-sm font-medium ${isActive ? "bg-blue-50 text-blue-800" : "text-slate-600 hover:bg-slate-50"}`}
                end={item.end}
                key={item.to}
                to={item.to}
              >
                {item.label}
              </NavLink>
            ))}
          </div>
        </nav>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center justify-between border-b border-slate-200 bg-white px-7 py-4">
          <span className="text-sm text-slate-500">{t("localApplication")}</span>
          <button
            aria-label={t("switchLanguage")}
            className="rounded-md border border-slate-300 px-3 py-2 text-sm font-medium hover:bg-slate-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-700"
            onClick={() => setLanguage(language === "fr" ? "ar" : "fr")}
            type="button"
          >
            {language === "fr" ? t("arabic") : t("french")}
          </button>
        </header>

        <main className="w-full flex-1 px-7 py-8">
          <Outlet context={{ databaseHealth, databaseError }} />
        </main>
      </div>
    </div>
  );
}

function FoundationHome() {
  const { t } = useLanguage();
  const { databaseHealth, databaseError } = useOutletContext<ShellContext>();

  return (
    <section className="mx-auto max-w-4xl">
      <h1 className="text-2xl font-semibold tracking-tight">{t("welcomeTitle")}</h1>
      <p className="mt-2 max-w-2xl text-sm leading-6 text-slate-600">
        {t("foundationDescription")}
      </p>

      <div className="mt-8 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
        <h2 className="text-base font-semibold">{t("databaseStatus")}</h2>
        {databaseHealth ? (
          <dl className="mt-4 grid gap-3 text-sm sm:grid-cols-2">
            <HealthItem
              label={t("databaseState")}
              value={
                databaseHealth.foreignKeysEnabled &&
                databaseHealth.integrityCheck.toLowerCase() === "ok"
                  ? t("databaseReady")
                  : t("databaseProblem")
              }
            />
            <HealthItem
              label={t("schemaVersion")}
              value={databaseHealth.schemaVersion.toString()}
            />
            <HealthItem
              label={t("foreignKeys")}
              value={databaseHealth.foreignKeysEnabled ? t("enabled") : t("disabled")}
            />
            <HealthItem label={t("journalMode")} value={databaseHealth.journalMode} />
          </dl>
        ) : databaseError ? (
          <p className="mt-3 text-sm text-red-700" role="alert">
            {t("databaseUnavailable")}
          </p>
        ) : (
          <p aria-live="polite" className="mt-3 text-sm text-slate-500">
            {t("checkingDatabase")}
          </p>
        )}
      </div>
    </section>
  );
}

function HealthItem({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <dt className="text-slate-500">{label}</dt>
      <dd className="mt-1 font-medium text-slate-900">{value}</dd>
    </div>
  );
}

function NotFound() {
  const { t } = useLanguage();
  return <p className="text-sm text-slate-600">{t("pageNotFound")}</p>;
}

export default function App() {
  return (
    <Routes>
      <Route element={<ApplicationShell />}>
        <Route element={<FoundationHome />} path="/" />
        <Route element={<ProductsPage />} path="/products" />
        <Route element={<ProductDetailPage />} path="/products/:id" />
        <Route element={<CustomersPage />} path="/customers" />
        <Route element={<CustomerDetailPage />} path="/customers/:id" />
        <Route element={<SalesPage />} path="/sales" />
        <Route element={<CheckoutPage />} path="/sales/new" />
        <Route element={<SaleDetailPage />} path="/sales/:id" />
        <Route element={<NotFound />} path="*" />
      </Route>
    </Routes>
  );
}
