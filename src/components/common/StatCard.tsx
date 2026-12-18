import type { ReactNode } from "react";

export function StatCard({
  title,
  value,
  subtitle,
  trend,
  icon,
}: {
  title: string;
  value: ReactNode;
  subtitle?: string;
  trend?: { label: string; value: number; positive: boolean };
  icon?: ReactNode;
}) {
  return (
    <div className="rounded-xl border border-slate-200 bg-slate-100 p-5 shadow-sm">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <p className="text-sm text-slate-500">{title}</p>
          <p className="mt-1 text-2xl font-semibold tracking-tight text-slate-900 tabular-nums">
            {value}
          </p>
          {subtitle && <p className="mt-1 text-xs text-slate-400">{subtitle}</p>}
          {trend && (
            <p className={`mt-1 text-xs font-medium ${trend.positive ? "text-emerald-600" : "text-red-600"}`}>
              {trend.label} {trend.value > 0 ? "+" : ""}{trend.value}
            </p>
          )}
        </div>
        {icon && <div className="text-slate-300">{icon}</div>}
      </div>
    </div>
  );
}