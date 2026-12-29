import {
  AlertTriangle,
  Crown,
  LayoutGrid,
  Maximize2,
  Minimize2,
  Play,
  ShieldCheck,
  Sparkles,
  Zap,
} from "lucide-react";
import { useMemo, useState } from "react";
import { DualRamBar } from "../../components/DualRamBar";
import {
  focusInstance,
  formatGb,
  formatUptime,
  killInstance,
  launchAccounts,
  minimizeInstance,
  resetMultiInstance,
  restoreAllWindows,
  runAntiAfkNow,
  setRamPressMb,
  tileTinyWindows,
  tileWindowsGrid,
  trimInstance,
  type AccountSummary,
  type AppStateSnapshot,
  type RunningInstanceInfo,
  type SystemTelemetry,
} from "../../lib/tauri";

interface MonitorViewProps {
  telemetry: SystemTelemetry;
  appState: AppStateSnapshot;
  accounts: AccountSummary[];
  instances: RunningInstanceInfo[];
  onRefreshInstances: () => Promise<void>;
  onTrimAll: () => void;
  onToggleAfk: () => void;
  onNavigate: (view: "launch" | "accounts" | "performance") => void;
  onToast: (msg: string) => void;
}

export function MonitorView({
  telemetry,
  appState,
  accounts,
  instances,
  onRefreshInstances,
  onTrimAll,
  onToggleAfk,
  onNavigate,
  onToast,
}: MonitorViewProps) {
  const [filter, setFilter] = useState("");
  const estMax =
    appState.activePreset === "balanced"
      ? telemetry.capacityBalanced
      : telemetry.capacityUltraDensity;

  const slotCount = Math.min(24, Math.max(8, estMax));
  const commitWarn = telemetry.commitLoadPct >= 78;

  const mainAccount = useMemo(
    () => accounts.find((a) => a.isMain) ?? null,
    [accounts]
  );
  const mainRunning = useMemo(
    () => instances.find((i) => i.isMain) ?? null,
    [instances]
  );

  const filteredInstances = useMemo(() => {
    const q = filter.trim().toLowerCase();
    return instances.filter(
      (i) =>
        !q ||
        i.username.toLowerCase().includes(q) ||
        i.targetLabel.toLowerCase().includes(q)
    );
  }, [instances, filter]);

  const handleLaunchMainHome = async () => {
    if (!mainAccount) {
      onNavigate("accounts");
      return;
    }
    try {
      const res = await launchAccounts([mainAccount.id], "");
      onToast(res.message);
      await onRefreshInstances();
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleTrimOne = async (pid: number) => {
    try {
      const res = await trimInstance(pid);
      onToast(res.message);
      await onRefreshInstances();
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleFocus = async (pid: number) => {
    try {
      await focusInstance(pid);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleMin = async (pid: number) => {
    try {
      await minimizeInstance(pid);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleKill = async (pid: number) => {
    try {
      const res = await killInstance(pid);
      onToast(res.message);
      await onRefreshInstances();
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleResetMulti = async () => {
    try {
      const res = await resetMultiInstance();
      onToast(res.message);
      await onRefreshInstances();
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleTileTiny = async () => {
    try {
      const res = await tileTinyWindows();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleTileGrid = async (cols: number, rows: number) => {
    try {
      const res = await tileWindowsGrid(cols, rows);
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleRestoreAll = async () => {
    try {
      const res = await restoreAllWindows();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleSetCap = async (capMb: number) => {
    try {
      const res = await setRamPressMb(capMb);
      onToast(res.message);
      await onRefreshInstances();
    } catch (e) {
      onToast(String(e));
    }
  };

  const handlePulseAfk = async () => {
    try {
      const res = await runAntiAfkNow();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const formatCountdown = (sec: number) => {
    const m = Math.floor(sec / 60);
    const s = sec % 60;
    return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  };

  return (
    <div className="flex h-full flex-col gap-3.5 overflow-y-auto p-4">
      {!appState.multiInstanceActive && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-[10px] border border-status-warn/40 bg-status-warn/12 px-3.5 py-2.5">
          <div className="flex items-center gap-2.5 text-[12px] text-[#FDE68A]">
            <AlertTriangle className="h-4 w-4 shrink-0 text-status-warn" />
            <span>
              <strong>Multi-Instance Blocked:</strong> Roblox was already running before RoLite
              started. Close existing Roblox to allow independent multi-account windows.
            </span>
          </div>
          <button
            type="button"
            onClick={() => void handleResetMulti()}
            className="h-7 rounded-[7px] bg-status-warn px-3 text-[11.5px] font-semibold text-[#08080D] hover:brightness-110 cursor-pointer"
          >
            Close Existing Roblox &amp; Activate
          </button>
        </div>
      )}

      {/* Pinned Hybrid Hero Strip */}
      <section className="grid grid-cols-1 gap-3 lg:grid-cols-[1.45fr_1fr]">
        {/* System Headroom Card */}
        <div className="flex flex-col justify-between gap-3 rounded-[10px] border border-white/[0.10] bg-surface p-3.5">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
              System Headroom ·{" "}
              {appState.activePreset === "balanced"
                ? "Balanced"
                : appState.activePreset === "main-full"
                  ? "Main Quality"
                  : "Ultra-Density"}
            </span>
            <span className="tabular text-[11px] font-medium text-royal-300">
              ~{estMax} Alt Slots Estimated ({telemetry.logicalCores} Threads)
            </span>
          </div>

          <div className="grid grid-cols-3 gap-2.5">
            <div className="rounded-[8px] border border-white/[0.06] bg-elevated px-3 py-2">
              <div className="text-[11px] text-ink-secondary">Physical RAM</div>
              <div className="tabular text-[17px] font-semibold text-ink-primary">
                {formatGb(telemetry.usedPhysMb)} GB
              </div>
              <div className="tabular text-[10.5px] text-ink-muted">
                {telemetry.physLoadPct}% of {formatGb(telemetry.totalPhysMb)} GB
              </div>
            </div>

            <div className="rounded-[8px] border border-white/[0.06] bg-elevated px-3 py-2">
              <div className="text-[11px] text-ink-secondary">Commit / Pagefile</div>
              <div
                className={`tabular text-[17px] font-semibold ${
                  commitWarn ? "text-status-warn" : "text-ink-primary"
                }`}
              >
                {formatGb(telemetry.usedCommitMb)} GB
              </div>
              <div className="tabular text-[10.5px] text-ink-muted">
                {telemetry.commitLoadPct}% of {formatGb(telemetry.totalCommitMb)} GB
              </div>
            </div>

            <div className="rounded-[8px] border border-white/[0.06] bg-elevated px-3 py-2">
              <div className="text-[11px] text-ink-secondary">Total CPU</div>
              <div className="tabular text-[17px] font-semibold text-ink-primary">
                {telemetry.cpuUsagePct.toFixed(1)}%
              </div>
              <div className="tabular text-[10.5px] text-ink-muted">
                {telemetry.logicalCores} logical cores
              </div>
            </div>
          </div>

          <div className="flex items-center gap-2.5">
            <div
              className="grid flex-1 gap-[3px]"
              style={{ gridTemplateColumns: `repeat(${slotCount}, minmax(0, 1fr))` }}
            >
              {Array.from({ length: slotCount }).map((_, idx) => (
                <div
                  key={idx}
                  className={`h-2 rounded-[2px] ${
                    idx < instances.length ? "bg-royal-500" : "bg-hover"
                  }`}
                />
              ))}
            </div>
            <span className="tabular text-[11px] text-ink-secondary">
              {instances.length}/{estMax}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={onTrimAll}
              className="inline-flex h-7 items-center gap-1.5 rounded-[7px] bg-royal-600 px-3 text-[12px] font-medium text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] transition-colors hover:bg-royal-500 cursor-pointer"
            >
              <Sparkles className="h-3.5 w-3.5" />
              <span>Press RAM Now</span>
            </button>

            <button
              type="button"
              onClick={onToggleAfk}
              className={`inline-flex h-7 items-center gap-1.5 rounded-[7px] border px-2.5 text-[11.5px] font-medium transition-colors cursor-pointer ${
                appState.antiAfkEnabled
                  ? "border-status-ok/35 bg-status-ok/12 text-[#34D399]"
                  : "border-white/[0.10] bg-elevated text-ink-secondary hover:bg-hover hover:text-ink-primary"
              }`}
            >
              <ShieldCheck className="h-3.5 w-3.5" />
              <span className="tabular">
                AFK: {appState.antiAfkEnabled ? formatCountdown(appState.nextAfkPulseSec) : "OFF"}
              </span>
            </button>

            <button
              type="button"
              onClick={() => void handlePulseAfk()}
              title="Send benign F13 Anti-AFK pulse right now"
              className="inline-flex h-7 items-center gap-1 rounded-[7px] border border-white/[0.10] bg-elevated px-2 text-[11px] font-medium text-ink-secondary hover:bg-hover hover:text-ink-primary cursor-pointer"
            >
              <Zap className="h-3 w-3 text-royal-300" />
              <span>Pulse</span>
            </button>

            <div className="ml-1 inline-flex flex-wrap items-center gap-1 rounded-[7px] border border-white/[0.08] bg-elevated p-0.5">
              {[60, 90, 120, 200, 300, 500, 750, 0].map((cap) => (
                <button
                  key={cap}
                  type="button"
                  onClick={() => void handleSetCap(cap)}
                  className={`tabular h-6 rounded-[5px] px-2 text-[10.5px] font-medium transition-colors cursor-pointer ${
                    appState.ramPressMb === cap
                      ? "bg-royal-600 text-white"
                      : "text-ink-muted hover:text-ink-primary"
                  }`}
                >
                  {cap === 0 ? "Off" : `${cap}M`}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-1.5 border-t border-white/[0.06] pt-2">
            <span className="mr-1 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
              Grid:
            </span>
            {[
              [2, 2],
              [3, 2],
              [3, 3],
              [4, 2],
            ].map(([c, r]) => (
              <button
                key={`${c}x${r}`}
                type="button"
                onClick={() => void handleTileGrid(c, r)}
                className="tabular inline-flex h-6 items-center gap-1 rounded-[6px] border border-white/[0.08] bg-elevated px-2 text-[11px] text-ink-secondary hover:border-royal-stroke hover:text-royal-200 cursor-pointer"
              >
                <LayoutGrid className="h-3 w-3" />
                {c}×{r}
              </button>
            ))}
            <button
              type="button"
              onClick={() => void handleTileTiny()}
              className="tabular inline-flex h-6 items-center gap-1 rounded-[6px] border border-white/[0.08] bg-elevated px-2 text-[11px] text-ink-secondary hover:border-royal-stroke hover:text-royal-200 cursor-pointer"
            >
              Tiny
            </button>
            <button
              type="button"
              onClick={() => void handleRestoreAll()}
              className="inline-flex h-6 items-center gap-1 rounded-[6px] border border-white/[0.08] bg-elevated px-2 text-[11px] text-ink-secondary hover:text-ink-primary cursor-pointer"
            >
              <Maximize2 className="h-3 w-3" />
              Restore
            </button>
            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => instances.forEach((i) => void handleMin(i.pid))}
              className="inline-flex h-6 items-center gap-1 rounded-[6px] border border-white/[0.08] bg-elevated px-2 text-[11px] text-ink-secondary hover:text-ink-primary disabled:opacity-40 cursor-pointer"
            >
              <Minimize2 className="h-3 w-3" />
              Min All
            </button>
          </div>
        </div>

        {/* MAIN Account Hero Card */}
        <div className="flex flex-col justify-between gap-3 rounded-[10px] border border-royal-stroke/50 border-l-[3px] border-l-royal-500 bg-[linear-gradient(135deg,rgba(139,92,246,0.14)_0%,#0F0F17_60%)] p-3.5">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-[0.06em] text-royal-300">
              Main Account
            </span>
            <span className="tabular rounded-full border border-royal-stroke/50 bg-royal-500/15 px-2 py-0.5 text-[10px] font-semibold text-royal-200">
              MAIN · FULL QUALITY
            </span>
          </div>

          <div className="flex items-center gap-3">
            {mainAccount?.avatarUrl ? (
              <img
                src={mainAccount.avatarUrl}
                alt={mainAccount.username}
                className="h-10 w-10 rounded-[9px] border border-royal-200/30 object-cover"
              />
            ) : (
              <div className="grid h-10 w-10 place-items-center rounded-[9px] border border-royal-200/30 bg-gradient-to-br from-royal-600 to-royal-700 text-white">
                <Crown className="h-5 w-5" />
              </div>
            )}
            <div>
              <div className="text-[14px] font-semibold text-ink-primary">
                {mainAccount
                  ? mainAccount.alias || mainAccount.displayName
                  : "No MAIN account assigned"}
              </div>
              <div className="tabular text-[11.5px] text-ink-secondary">
                {mainRunning
                  ? `${mainRunning.targetLabel} · ${Math.round(mainRunning.wsMb)} MB WS · ${formatUptime(mainRunning.uptimeSec)}`
                  : mainAccount
                    ? `@${mainAccount.username} · Ready to launch unthrottled`
                    : "Protected from Select-All & throttling"}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-2">
            {mainRunning ? (
              <button
                type="button"
                onClick={() => void handleFocus(mainRunning.pid)}
                className="inline-flex h-7 flex-1 items-center justify-center gap-1.5 rounded-[7px] bg-royal-600 px-3 text-[12px] font-medium text-white hover:bg-royal-500 cursor-pointer"
              >
                <span>Focus MAIN Window</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={() => void handleLaunchMainHome()}
                className="inline-flex h-7 flex-1 items-center justify-center gap-1.5 rounded-[7px] bg-royal-600 px-3 text-[12px] font-medium text-white hover:bg-royal-500 cursor-pointer"
              >
                <Play className="h-3 w-3" />
                <span>
                  {mainAccount ? "Launch MAIN to Roblox Home" : "Assign MAIN Account"}
                </span>
              </button>
            )}
          </div>
        </div>
      </section>

      {/* Filter Bar */}
      <div className="flex items-center justify-between gap-3">
        <input
          type="text"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          placeholder="Filter running clients..."
          className="h-8 w-[260px] rounded-[7px] border border-white/[0.10] bg-surface px-3 text-[12px] text-ink-primary placeholder:text-ink-muted focus:border-royal-300/60 focus:outline-none"
        />
        <div className="flex items-center gap-3">
          <span className="tabular text-[11px] text-ink-muted">
            Commit Watchdog: 1,800 MB
          </span>
          <button
            type="button"
            onClick={() => onNavigate("launch")}
            className="inline-flex h-7 items-center gap-1.5 rounded-[7px] border border-white/[0.10] bg-elevated px-2.5 text-[12px] font-medium text-ink-primary hover:bg-hover cursor-pointer"
          >
            + Launch Batch
          </button>
        </div>
      </div>

      {/* High-Density Live Telemetry Table */}
      <div className="flex-1 overflow-hidden rounded-[10px] border border-white/[0.10] bg-surface">
        <table className="w-full border-collapse text-left">
          <thead>
            <tr className="border-b border-white/[0.06] bg-elevated text-[10.5px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
              <th className="px-3 py-2.5">Account</th>
              <th className="px-3 py-2.5">Status</th>
              <th className="px-3 py-2.5">Target</th>
              <th className="px-3 py-2.5">RAM (Working Set / Commit)</th>
              <th className="px-3 py-2.5">Uptime</th>
              <th className="px-3 py-2.5">Limits</th>
              <th className="px-3 py-2.5 text-right">Actions</th>
            </tr>
          </thead>
          <tbody>
            {filteredInstances.length === 0 ? (
              <tr>
                <td colSpan={7} className="px-6 py-14 text-center">
                  <div className="mx-auto flex max-w-md flex-col items-center gap-2">
                    <div className="text-[13.5px] font-medium text-ink-primary">
                      No Roblox instances running
                    </div>
                    <p className="text-[12px] text-ink-muted">
                      Sign in under <span className="text-royal-300">Accounts</span>, then
                      open <span className="text-royal-300">Launch</span> to start one or
                      more accounts straight into Roblox Home (no link required).
                    </p>
                  </div>
                </td>
              </tr>
            ) : (
              filteredInstances.map((inst) => (
                <tr
                  key={inst.pid}
                  className="h-[42px] border-b border-white/[0.06] transition-colors hover:bg-hover"
                >
                  <td className="px-3 text-[12.5px] font-medium text-ink-primary">
                    <div className="flex items-center gap-2">
                      <span>{inst.username}</span>
                      {inst.isMain && (
                        <span className="tabular rounded-full border border-royal-stroke/50 bg-royal-500/20 px-1.5 text-[9.5px] text-royal-200">
                          MAIN
                        </span>
                      )}
                      <span className="tabular text-[10.5px] text-ink-muted">
                        #{inst.pid}
                      </span>
                    </div>
                  </td>
                  <td className="px-3">
                    {(() => {
                      const autoCapPending =
                        appState.ramPressMb > 0 &&
                        !inst.isMain &&
                        !inst.recentlyTrimmed &&
                        inst.uptimeSec < 20;
                      const secsLeft = Math.max(1, 20 - inst.uptimeSec);
                      if (autoCapPending) {
                        return (
                          <span className="tabular inline-flex items-center gap-1.5 rounded-full border border-status-warn/35 bg-status-warn/12 px-2 py-0.5 text-[11px] font-medium text-[#FBBF24]">
                            <span className="h-1.5 w-1.5 rounded-full bg-status-warn" />
                            Auto-cap in {secsLeft}s
                          </span>
                        );
                      }
                      return (
                        <span
                          className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] font-medium ${
                            inst.recentlyTrimmed
                              ? "border-status-info/30 bg-status-info/12 text-[#7DD3FC]"
                              : "border-status-ok/30 bg-status-ok/12 text-[#34D399]"
                          }`}
                        >
                          <span
                            className={`h-1.5 w-1.5 rounded-full ${
                              inst.recentlyTrimmed ? "bg-status-info" : "bg-status-ok"
                            }`}
                          />
                          {inst.recentlyTrimmed ? "Trimmed" : "Running"}
                        </span>
                      );
                    })()}
                  </td>
                  <td className="px-3 text-[12px] text-ink-secondary">
                    {inst.targetLabel}
                  </td>
                  <td className="px-3">
                    <div className="flex items-center gap-2">
                      <DualRamBar
                        wsMb={inst.wsMb}
                        commitMb={inst.commitMb}
                        recentlyTrimmed={inst.recentlyTrimmed}
                      />
                      {inst.savedPct > 0 && (
                        <span className="tabular rounded-full border border-status-ok/30 bg-status-ok/12 px-1.5 py-0.5 text-[10px] font-semibold text-[#34D399]">
                          -{inst.savedPct}%
                        </span>
                      )}
                    </div>
                  </td>
                  <td className="tabular px-3 text-[12px] text-ink-muted">
                    {formatUptime(inst.uptimeSec)}
                  </td>
                  <td className="px-3">
                    <span className="tabular mr-1 inline-block rounded-[5px] border border-white/[0.06] bg-elevated px-1.5 py-0.5 text-[10.5px] text-ink-secondary">
                      {inst.launchMode.toUpperCase()}
                    </span>
                    {inst.ecoQos && (
                      <span className="tabular mr-1 inline-block rounded-[5px] border border-status-info/25 bg-status-info/10 px-1.5 py-0.5 text-[10.5px] text-[#7DD3FC]">
                        Eco
                      </span>
                    )}
                    {inst.cpuCapPct !== null && (
                      <span className="tabular inline-block rounded-[5px] border border-royal-stroke/40 bg-royal-500/12 px-1.5 py-0.5 text-[10.5px] text-royal-200">
                        {inst.cpuCapPct}% CPU
                      </span>
                    )}
                  </td>
                  <td className="px-3 text-right">
                    <div className="inline-flex gap-1">
                      <button
                        type="button"
                        onClick={() => void handleTrimOne(inst.pid)}
                        className="h-6 rounded-[5px] border border-white/[0.08] bg-elevated px-2 text-[11px] text-ink-secondary hover:border-royal-stroke hover:text-royal-200 cursor-pointer"
                      >
                        Trim
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleFocus(inst.pid)}
                        className="h-6 rounded-[5px] border border-white/[0.08] bg-elevated px-2 text-[11px] text-ink-secondary hover:text-ink-primary cursor-pointer"
                      >
                        Focus
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleKill(inst.pid)}
                        className="h-6 rounded-[5px] border border-white/[0.08] bg-elevated px-2 text-[11px] text-ink-secondary hover:border-status-danger/40 hover:text-status-danger cursor-pointer"
                      >
                        Kill
                      </button>
                    </div>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}
