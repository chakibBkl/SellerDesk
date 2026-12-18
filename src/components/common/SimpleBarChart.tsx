interface BarChartPoint {
  period: string;
  revenue: number;
  grossProfit: number;
}

export function SimpleBarChart({
  data,
  height = 200,
  revenueLabel = "Revenue",
  grossProfitLabel = "Gross profit",
  ariaLabel = "Sales and gross profit trend",
}: {
  data: BarChartPoint[];
  height?: number;
  revenueLabel?: string;
  grossProfitLabel?: string;
  ariaLabel?: string;
}) {
  if (data.length === 0) return null;

  const maxValue = Math.max(...data.flatMap((d) => [d.revenue, d.grossProfit]), 1);

  const barWidth = 30;
  const gap = 16;
  const chartHeight = height - 40; // space for labels

  return (
    <div className="w-full h-[calc(100%+40px)]">
      <svg
        width="100%"
        height={height}
        className="w-full h-auto"
        viewBox={`0 0 ${data.length * (barWidth + gap)} ${height}`}
        role="img"
        aria-label={ariaLabel}
      >
        <defs>
          <linearGradient id="grad-revenue" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#d9aa70" />
            <stop offset="100%" stopColor="#c89555" />
          </linearGradient>
          <linearGradient id="grad-profit" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#42b18d" />
            <stop offset="100%" stopColor="#2e9d79" />
          </linearGradient>
        </defs>
        {data.map((point, index) => {
          const x = index * (barWidth + gap);
          const revenueHeight = Math.max(
            (point.revenue / maxValue) * chartHeight,
            4
          );
          const profitHeight = Math.max(
            (point.grossProfit / maxValue) * chartHeight,
            4
          );
          const baseY = height - 30;

          return (
            <g key={point.period}>
              <rect
                x={x + 2}
                y={baseY - revenueHeight}
                width={barWidth / 2 - 2}
                height={revenueHeight}
                fill="url(#grad-revenue)"
                rx={2}
              />
              <rect
                x={x + barWidth / 2}
                y={baseY - profitHeight}
                width={barWidth / 2 - 2}
                height={profitHeight}
                fill="url(#grad-profit)"
                rx={2}
              />
              <text
                x={x + barWidth / 2 - 1}
                y={baseY + 15}
                textAnchor="middle"
                fontSize="10"
                fill="#aab4c0"
              >
                {point.period}
              </text>
            </g>
          );
        })}
      </svg>
      <div className="mt-2 flex gap-4 text-xs text-slate-500">
        <span>
          <span className="mr-1" style={{ color: "#c89555" }}>█</span>
          {revenueLabel}
        </span>
        <span>
          <span className="mr-1" style={{ color: "#2e9d79" }}>█</span>
          {grossProfitLabel}
        </span>
      </div>
    </div>
  );
}
