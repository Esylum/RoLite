interface DualRamBarProps {
  wsMb: number;
  commitMb: number;
  watchdogLimitMb?: number;
  recentlyTrimmed?: boolean;
}

export function DualRamBar({
  wsMb,
  commitMb,
  watchdogLimitMb = 1800,
  recentlyTrimmed = false,
}: DualRamBarProps) {
  const wsPct = Math.min(100, Math.round((wsMb / watchdogLimitMb) * 100));
  const commitPct = Math.min(100, Math.round((commitMb / watchdogLimitMb) * 100));
  const isDanger = commitMb >= watchdogLimitMb * 0.9;
  const isWarn = !isDanger && commitMb >= watchdogLimitMb * 0.78;

  return (
    <div className="w-[185px]">
      <div className="tabular mb-1 flex items-center justify-between text-[11px]">
        <span className="font-semibold text-ink-primary">{Math.round(wsMb)} MB</span>
        <span className="text-ink-muted">/ {(commitMb / 1024).toFixed(2)} GB</span>
      </div>
      <div className="relative h-[6px] overflow-hidden rounded-full bg-active">
        <div
          className={`absolute inset-y-0 left-0 border-r transition-[width] duration-200 ${
            isDanger
              ? "border-status-danger bg-status-danger/30"
              : isWarn
                ? "border-status-warn bg-status-warn/28"
                : "border-royal-200/75 bg-royal-500/30"
          }`}
          style={{ width: `${commitPct}%` }}
        />
        <div
          className={`absolute inset-y-0 left-0 rounded-full transition-[width,background-color] duration-200 ${
            recentlyTrimmed ? "bg-status-info" : "bg-royal-500"
          }`}
          style={{ width: `${wsPct}%` }}
        />
      </div>
    </div>
  );
}
