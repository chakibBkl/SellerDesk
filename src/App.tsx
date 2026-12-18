import { useEffect, useState, type FormEvent } from "react";
import { NavLink, Outlet, Route, Routes, useLocation } from "react-router-dom";

import { AppIcon, type AppIconName } from "./components/common/AppIcon";
import { useLanguage } from "./lib/i18n";
import { useManagement } from "./lib/management";
import {
  handleSidebarShortcut,
  persistSidebarExpanded,
  readSidebarExpanded,
  SIDEBAR_STORAGE_KEY,
  sidebarWidthClass,
} from "./lib/sidebar";
import ProductsPage from "./features/products/ProductsPage";
import ProductDetailPage from "./features/products/ProductDetailPage";
import CustomersPage from "./features/customers/CustomersPage";
import CustomerDetailPage from "./features/customers/CustomerDetailPage";
import SalesPage from "./features/sales/SalesPage";
import CheckoutPage from "./features/sales/CheckoutPage";
import SaleDetailPage from "./features/sales/SaleDetailPage";
import DashboardPage from "./features/dashboard/DashboardPage";
import ReportsPage from "./features/reports/ReportsPage";
import SettingsPage from "./features/settings/SettingsPage";
import SuppliersPage from "./features/suppliers/SuppliersPage";
import SupplierDetailPage from "./features/suppliers/SupplierDetailPage";
import PurchasesPage from "./features/purchases/PurchasesPage";
import PurchaseFormPage from "./features/purchases/PurchaseFormPage";
import PurchaseDetailPage from "./features/purchases/PurchaseDetailPage";
import FlexyPage from "./features/flexy/FlexyPage";

type NavigationItem = {
  label: "dashboard" | "newSale" | "salesHistory" | "plannedPurchases" | "productsAndStock" | "customers" | "plannedSuppliers" | "plannedPayments" | "reports" | "settings";
  path: string;
  icon: AppIconName;
  end?: boolean;
  nested?: boolean;
};

const navigationGroups: {
  label: "managementGroup" | "partiesGroup" | "financeGroup" | "configurationGroup";
  items: NavigationItem[];
}[] = [
  {
    label: "managementGroup",
    items: [
      { label: "dashboard", path: "/dashboard", icon: "dashboard" },
      { label: "newSale", path: "/", icon: "sale", end: true },
      { label: "salesHistory", path: "/sales", icon: "sale", nested: true },
      { label: "plannedPurchases", path: "/purchases", icon: "purchase" },
      { label: "productsAndStock", path: "/products", icon: "products" },
    ],
  },
  {
    label: "partiesGroup",
    items: [
      { label: "customers", path: "/customers", icon: "customers" },
      { label: "plannedSuppliers", path: "/suppliers", icon: "suppliers" },
    ],
  },
  {
    label: "financeGroup",
    items: [
      { label: "plannedPayments", path: "/payments", icon: "payments" },
      { label: "reports", path: "/reports", icon: "reports" },
    ],
  },
  {
    label: "configurationGroup",
    items: [{ label: "settings", path: "/settings", icon: "settings" }],
  },
];

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false']), [role='textbox']") !== null
  );
}

function ApplicationShell() {
  const { language, setLanguage, t } = useLanguage();
  const management = useManagement();
  const { pathname } = useLocation();
  const [sidebarExpanded, setSidebarExpanded] = useState(() =>
    readSidebarExpanded(() => window.localStorage.getItem(SIDEBAR_STORAGE_KEY)),
  );

  useEffect(() => {
    persistSidebarExpanded(
      (value) => window.localStorage.setItem(SIDEBAR_STORAGE_KEY, value),
      sidebarExpanded,
    );
  }, [sidebarExpanded]);

  useEffect(() => {
    function handleShortcut(event: KeyboardEvent) {
      handleSidebarShortcut(event, isEditableTarget(event.target), () => {
        setSidebarExpanded((expanded) => !expanded);
      });
    }

    window.addEventListener("keydown", handleShortcut);
    return () => window.removeEventListener("keydown", handleShortcut);
  }, []);

  return (
    <div className="flex min-h-screen bg-slate-950 text-slate-900">
      <aside
        className={`flex min-h-screen shrink-0 flex-col border-e border-slate-200 bg-slate-100 py-4 transition-[width] duration-200 ease-in-out ${sidebarWidthClass(sidebarExpanded)} ${sidebarExpanded ? "px-3" : "px-2"}`}
      >
        <header className={`mb-7 flex min-h-11 items-center ${sidebarExpanded ? "flex-row justify-between gap-2" : "flex-col justify-center gap-3"}`}>
          <NavLink
            aria-label="SellerDesk"
            className={`flex min-h-10 min-w-0 items-center gap-3 rounded-lg px-1 text-lg font-semibold tracking-tight text-slate-900 ${sidebarExpanded ? "flex-1" : "justify-center"}`}
            end
            to="/"
          >
            <span className="grid size-8 shrink-0 place-items-center rounded-md bg-blue-700 text-sm font-bold text-white">S</span>
            {sidebarExpanded && <span className="truncate">SellerDesk</span>}
          </NavLink>
          <button
            aria-controls="primary-navigation"
            aria-expanded={sidebarExpanded}
            aria-label={t(sidebarExpanded ? "collapseSidebar" : "expandSidebar")}
            className="grid size-10 shrink-0 place-items-center rounded-md text-slate-700 hover:bg-slate-50 hover:text-slate-900 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-700"
            onClick={() => setSidebarExpanded((expanded) => !expanded)}
            title={t(sidebarExpanded ? "collapseSidebar" : "expandSidebar")}
            type="button"
          >
            <AppIcon name="sidebarToggle" size={20} />
          </button>
        </header>

        <nav aria-label={t("primaryNavigation")} className="min-w-0 flex-1 space-y-5" id="primary-navigation">
          {navigationGroups.map((group) => (
            <section aria-label={t(group.label)} className="space-y-1" key={group.label}>
              {sidebarExpanded && (
                <h2 className="px-3 pb-1 text-[0.68rem] font-semibold uppercase tracking-[0.12em] text-slate-500">
                  {t(group.label)}
                </h2>
              )}
              {group.items.map((item) => (
                <NavLink
                  aria-label={t(item.label)}
                  title={sidebarExpanded ? undefined : t(item.label)}
                  className={({ isActive }) =>
                    [
                      "group relative flex min-h-10 items-center gap-3 rounded-md border-s-2 text-sm transition-colors",
                      sidebarExpanded ? "px-3" : "justify-center px-2",
                      item.nested && sidebarExpanded ? "ms-3 min-h-9 text-[0.82rem]" : "",
                      isActive || (item.end && pathname === "/sales/new")
                        ? "border-blue-600 bg-blue-50 font-semibold text-blue-800"
                        : "border-transparent text-slate-700 hover:bg-slate-50 hover:text-slate-900",
                    ].join(" ")
                  }
                  end={item.end}
                  key={item.path}
                  aria-current={item.end && pathname === "/sales/new" ? "page" : undefined}
                  to={item.path}
                >
                  <AppIcon className="shrink-0" name={item.icon} size={19} />
                  {sidebarExpanded ? (
                    <span className="min-w-0 truncate">{t(item.label)}</span>
                  ) : (
                    <span
                      aria-hidden="true"
                      className="pointer-events-none absolute start-full top-1/2 z-50 ms-2 -translate-y-1/2 whitespace-nowrap rounded-md border border-slate-200 bg-slate-100 px-2.5 py-1.5 text-xs font-medium text-slate-900 opacity-0 shadow-sm transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"
                    >
                      {t(item.label)}
                    </span>
                  )}
                </NavLink>
              ))}
            </section>
          ))}
        </nav>

        <div className="mt-5 border-t border-slate-200 pt-4">
          {sidebarExpanded && <p className="mb-2 px-3 text-xs text-slate-500">{t("language")}</p>}
          <button
            aria-label={t("switchLanguage")}
            className={`w-full rounded-md border border-slate-300 px-2 py-2 text-sm font-medium text-slate-800 hover:bg-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-700 ${sidebarExpanded ? "sm:px-3" : ""}`}
            onClick={() => setLanguage(language === "fr" ? "ar" : "fr")}
            type="button"
          >
            <span className="sm:hidden">{language === "fr" ? "AR" : "FR"}</span>
            <span className="hidden sm:inline">{language === "fr" ? t("arabic") : t("french")}</span>
          </button>
          {management.unlocked && <button
            aria-label={t("managementLock")}
            className="mt-2 w-full rounded-md border border-slate-300 px-2 py-2 text-xs font-medium text-slate-700 hover:bg-white"
            onClick={() => void management.lock()}
            type="button"
          >{sidebarExpanded ? t("managementLock") : "🔒"}</button>}
        </div>
      </aside>

      <main className="min-w-0 flex-1 overflow-x-hidden bg-slate-950 px-4 py-6 sm:px-7 sm:py-8">
        <div className="mx-auto w-full max-w-[1600px]">
          <Outlet />
        </div>
      </main>
    </div>
  );
}

function NotFound() {
  const { t } = useLanguage();
  return <p className="text-sm text-slate-600">{t("pageNotFound")}</p>;
}

function ManagementGate() {
  const { t } = useLanguage();
  const { status, unlocked, loading, setupPin, unlock } = useManagement();
  const [pin, setPin] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  if (loading || !status) return <p className="p-6 text-sm text-slate-600">{t("loading")}</p>;
  if (unlocked) return <Outlet />;
  const securityStatus = status;

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError("");
    if (!securityStatus.pinConfigured && pin !== confirmation) { setError(t("managementPinMismatch")); return; }
    if (!/^\d{6,12}$/.test(pin)) { setError(t("managementPinLength")); return; }
    if (securityStatus.lockSecondsRemaining > 0) { setError(t("managementWrongPin")); return; }
    setBusy(true);
    try {
      if (securityStatus.pinConfigured) await unlock(pin);
      else await setupPin(pin);
      setPin("");
      setConfirmation("");
    } catch {
      setError(t("managementWrongPin"));
    } finally { setBusy(false); }
  }

  return <section className="mx-auto mt-12 max-w-md rounded-lg border border-slate-200 bg-white p-6">
    <h1 className="text-xl font-semibold">{t("managementAccess")}</h1>
    <p className="mt-2 text-sm text-slate-600">{securityStatus.pinConfigured ? t("managementPinEnter") : t("managementPinConfigured")}</p>
    <p className="mt-1 text-xs text-slate-500">{t("managementLocked")}</p>
    <form className="mt-5 space-y-3" onSubmit={(event) => void submit(event)}>
      <label className="block text-sm font-medium">{securityStatus.pinConfigured ? t("managementPin") : t("managementPinSetup")}
        <input autoComplete="new-password" className="mt-1 w-full rounded-md border border-slate-300 px-3 py-2 text-sm" inputMode="numeric" maxLength={12} onChange={(event) => setPin(event.target.value)} type="password" value={pin} />
      </label>
      {!securityStatus.pinConfigured && <label className="block text-sm font-medium">{t("managementPinConfirm")}
        <input autoComplete="new-password" className="mt-1 w-full rounded-md border border-slate-300 px-3 py-2 text-sm" inputMode="numeric" maxLength={12} onChange={(event) => setConfirmation(event.target.value)} type="password" value={confirmation} />
      </label>}
      {error && <p role="alert" className="text-sm text-red-700">{error}</p>}
      <button className="w-full rounded-md bg-blue-700 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50" disabled={busy || securityStatus.lockSecondsRemaining > 0} type="submit">
        {securityStatus.pinConfigured ? t("managementUnlock") : t("managementSetup")}
      </button>
    </form>
  </section>;
}

export default function App() {
  return (
    <Routes>
      <Route element={<ApplicationShell />}>
        <Route element={<CheckoutPage />} path="/" />
        <Route element={<CheckoutPage />} path="/sales/new" />
        <Route element={<ManagementGate />}>
          <Route element={<DashboardPage />} path="/dashboard" />
          <Route element={<ProductsPage />} path="/products" />
          <Route element={<ProductDetailPage />} path="/products/:id" />
          <Route element={<CustomersPage />} path="/customers" />
          <Route element={<CustomerDetailPage />} path="/customers/:id" />
          <Route element={<SalesPage />} path="/sales" />
          <Route element={<SaleDetailPage />} path="/sales/:id" />
          <Route element={<PurchasesPage />} path="/purchases" />
          <Route element={<PurchaseFormPage />} path="/purchases/new" />
          <Route element={<PurchaseDetailPage />} path="/purchases/:id" />
          <Route element={<SuppliersPage />} path="/suppliers" />
          <Route element={<SupplierDetailPage />} path="/suppliers/:id" />
          <Route element={<FlexyPage />} path="/payments" />
          <Route element={<ReportsPage />} path="/reports" />
          <Route element={<SettingsPage />} path="/settings" />
        </Route>
        <Route element={<NotFound />} path="*" />
      </Route>
    </Routes>
  );
}
