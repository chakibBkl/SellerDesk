import type { ReactNode } from "react";

import type { RecordStatus } from "../types/api";
import { useLanguage } from "../lib/i18n";

export function PageHeading({ title, description, action }: { title: string; description: string; action?: ReactNode }) {
  return (
    <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight text-slate-900">{title}</h1>
        <p className="mt-1 text-sm text-slate-600">{description}</p>
      </div>
      {action}
    </div>
  );
}

export function SearchAndStatus({
  search,
  onSearch,
  status,
  onStatus,
  placeholder,
}: {
  search: string;
  onSearch: (value: string) => void;
  status: RecordStatus;
  onStatus: (value: RecordStatus) => void;
  placeholder: string;
}) {
  const { t } = useLanguage();
  return (
    <div className="mb-4 flex flex-wrap gap-3">
      <label className="min-w-56 flex-1">
        <span className="sr-only">{t("search")}</span>
        <input className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-blue-600 focus:ring-2 focus:ring-blue-100" onChange={(event) => onSearch(event.target.value)} placeholder={placeholder} type="search" value={search} />
      </label>
      <select aria-label={t("status")} className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" onChange={(event) => onStatus(event.target.value as RecordStatus)} value={status}>
        <option value="all">{t("allRecords")}</option>
        <option value="active">{t("activeRecords")}</option>
        <option value="archived">{t("archivedRecords")}</option>
      </select>
    </div>
  );
}

export function StatusBadge({ active }: { active: boolean }) {
  const { t } = useLanguage();
  return <span className={`inline-flex rounded-full px-2.5 py-1 text-xs font-medium ${active ? "bg-emerald-50 text-emerald-800" : "bg-slate-100 text-slate-600"}`}>{active ? t("active") : t("archived")}</span>;
}

export function Field({ label, value }: { label: string; value: ReactNode }) {
  const { t } = useLanguage();
  return <div className="min-w-0"><dt className="text-sm text-slate-500">{label}</dt><dd className="mt-1 whitespace-pre-wrap break-words text-sm font-medium text-slate-900">{value || t("emptyValue")}</dd></div>;
}

export function ErrorNotice({ children }: { children: ReactNode }) {
  return <p className="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-800" role="alert">{children}</p>;
}
