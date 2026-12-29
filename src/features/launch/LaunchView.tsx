import { AlertTriangle, CheckSquare, Clock, Home, Play, Server, Square } from "lucide-react";
import { useMemo, useState } from "react";
import {
  launchAccounts,
  resetMultiInstance,
  type AccountSummary,
  type AppStateSnapshot,
  type GroupInfo,
  type LaunchLogEntry,
  type RunningInstanceInfo,
} from "../../lib/tauri";

type ServerMode = "same" | "private" | "emptiest" | "spread";

interface LaunchViewProps {
  appState: AppStateSnapshot;
  accounts: AccountSummary[];
  groups: GroupInfo[];
  instances: RunningInstanceInfo[];
  logs: LaunchLogEntry[];
  onLaunched: () => Promise<void>;
  onNavigateAccounts: () => void;
  onToast: (msg: string) => void;
}

export function LaunchView({
  appState,
  accounts,
  groups,
  instances,
  logs,
  onLaunched,
  onNavigateAccounts,
  onToast,
}: LaunchViewProps) {
  const [target, setTarget] = useState("");
  const [mode, setMode] = useState<ServerMode>("same");
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [launching, setLaunching] = useState(false);

  const runningAccountIds = useMemo(
    () => new Set(instances.map((i) => i.accountId)),
    [instances]
  );

  const groupMap = useMemo(() => {
    const m = new Map<number, GroupInfo>();
    groups.forEach((g) => m.set(g.id, g));
    return m;
  }, [groups]);

  const isAppMode = target.trim().length === 0;

  const toggleId = (id: number) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const selectAllAlts = () => {
    const altIds = accounts
      .filter((a) => !a.isMain && a.cookieStatus === "valid")
      .map((a) => a.id);
    setSelectedIds(altIds);
  };

  const handleLaunch = async () => {
    if (selectedIds.length === 0) {
      onToast("Select at least one account first.");
      return;
    }
    setLaunching(true);
    try {
      const res = await launchAccounts(selectedIds, target);
      onToast(res.message);
      await onLaunched();
    } catch (e) {
      onToast(String(e));
    } finally {
      setLaunching(false);
    }
  };

  const modes: { id: ServerMode; label: string }[] = [
    { id: "same", label: "Same Server" },
    { id: "private", label: "Private Server" },
    { id: "emptiest", label: "Emptiest" },
    { id: "spread", label: "Spread" },
  ];

  const handleResetMulti = async () => {
    try {
      const res = await resetMultiInstance();
      onToast(res.message);
      await onLaunched();
    } catch (e) {
      onToast(String(e));
    }
  };

  return (
    <div className="flex h-full flex-col gap-3.5 overflow-y-auto p-4">
      {!appState.multiInstanceActive && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-[10px] border border-status-warn/40 bg-status-warn/12 px-3.5 py-2.5">
          <div className="flex items-center gap-2.5 text-[12px] text-[#FDE68A]">
            <AlertTriangle className="h-4 w-4 shrink-0 text-status-warn" />
            <span>
              <strong>Multi-Instance Blocked:</strong> An existing Roblox window holds the lock.
              Close it first so multiple accounts run independently without overlapping.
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

      <div>
        <h1 className="text-[17px] font-semibold tracking-tight text-ink-primary">
          Launch Batch
        </h1>
        <p className="text-[12px] text-ink-secondary">
          Leave the target box empty to launch directly into{" "}
          <strong className="text-royal-200">Roblox Home (No Link Needed)</strong>, or paste a
          game URL / Place ID / Private Server link.
        </p>
      </div>

      {/* Target Bar */}
      <div className="flex gap-2.5">
        <input
          type="text"
          value={target}
          onChange={(e) => setTarget(e.target.value)}
          onKeyDown={(e) => {
            if (e.ctrlKey && e.key === "Enter") void handleLaunch();
          }}
          placeholder="Optional — leave empty for Roblox Home (App Mode), or paste game URL / Place ID"
          className="h-9 flex-1 rounded-[7px] border border-white/[0.10] bg-surface px-3 text-[12.5px] text-ink-primary placeholder:text-ink-muted focus:border-royal-300/60 focus:outline-none"
        />
        <button
          type="button"
          disabled={launching || selectedIds.length === 0}
          onClick={() => void handleLaunch()}
          className="inline-flex h-9 items-center gap-1.5 rounded-[7px] bg-royal-600 px-4 text-[12.5px] font-medium text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] transition-colors hover:bg-royal-500 disabled:opacity-50 cursor-pointer"
        >
          {isAppMode ? <Home className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
          <span>
            {launching
              ? "Launching..."
              : isAppMode
                ? `Launch ${selectedIds.length || ""} to Roblox Home`
                : `Launch ${selectedIds.length || ""} into Game`}
          </span>
        </button>
      </div>

      <div className="grid flex-1 grid-cols-1 gap-3.5 lg:grid-cols-[1.4fr_1fr]">
        {/* Account Picker */}
        <div className="flex flex-col rounded-[10px] border border-white/[0.10] bg-surface p-3.5">
          <div className="mb-2.5 flex items-center justify-between gap-2">
            <span className="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
              Select Accounts ({selectedIds.length}/{accounts.length})
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={selectAllAlts}
                className="text-[11px] font-medium text-royal-300 hover:text-royal-200 cursor-pointer"
              >
                Select All Alts (excl. MAIN)
              </button>
              {selectedIds.length > 0 && (
                <button
                  type="button"
                  onClick={() => setSelectedIds([])}
                  className="text-[11px] text-ink-muted hover:text-ink-primary cursor-pointer"
                >
                  Clear
                </button>
              )}
            </div>
          </div>

          {accounts.length === 0 ? (
            <div className="flex flex-1 flex-col items-center justify-center gap-2.5 rounded-[8px] border border-dashed border-white/[0.08] bg-elevated/40 p-8 text-center">
              <div className="text-[13px] font-medium text-ink-primary">
                No accounts in vault yet
              </div>
              <p className="max-w-xs text-[12px] text-ink-muted">
                Sign in with your Roblox accounts in the Accounts tab first.
              </p>
              <button
                type="button"
                onClick={onNavigateAccounts}
                className="mt-1 h-8 rounded-[7px] bg-royal-600 px-3.5 text-[12px] font-medium text-white hover:bg-royal-500 cursor-pointer"
              >
                Go to Account Vault
              </button>
            </div>
          ) : (
            <div className="flex flex-col divide-y divide-white/[0.05] overflow-y-auto rounded-[8px] border border-white/[0.06] bg-elevated/50">
              {accounts.map((acc) => {
                const checked = selectedIds.includes(acc.id);
                const running = runningAccountIds.has(acc.id);
                const grp = acc.groupId ? groupMap.get(acc.groupId) : undefined;
                return (
                  <button
                    key={acc.id}
                    type="button"
                    onClick={() => toggleId(acc.id)}
                    className={`flex h-10 items-center justify-between px-3 text-left transition-colors cursor-pointer ${
                      checked ? "bg-royal-500/14" : "hover:bg-hover"
                    }`}
                  >
                    <div className="flex items-center gap-2.5">
                      {checked ? (
                        <CheckSquare className="h-4 w-4 text-royal-300" />
                      ) : (
                        <Square className="h-4 w-4 text-ink-muted" />
                      )}
                      <span className="text-[12.5px] font-medium text-ink-primary">
                        {acc.alias || acc.displayName}
                      </span>
                      <span className="tabular text-[11px] text-ink-muted">
                        @{acc.username}
                      </span>
                      {acc.isMain && (
                        <span className="tabular rounded-full border border-royal-stroke/50 bg-royal-500/20 px-1.5 text-[9.5px] font-semibold text-royal-200">
                          MAIN
                        </span>
                      )}
                    </div>

                    <div className="flex items-center gap-2">
                      {grp && (
                        <span className="text-[10.5px] text-ink-muted">{grp.name}</span>
                      )}
                      {running && (
                        <span className="rounded-full border border-status-ok/30 bg-status-ok/12 px-2 py-0.5 text-[10px] font-medium text-[#34D399]">
                          Running
                        </span>
                      )}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Right Column: Routing + Persistent Launch Logs */}
        <div className="flex flex-col gap-3.5">
          <div className="flex flex-col gap-3 rounded-[10px] border border-white/[0.10] bg-surface p-3.5">
            <div className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
              <Server className="h-3.5 w-3.5 text-royal-300" />
              <span>Launch Mode &amp; RAM Gate</span>
            </div>

            <div className="grid grid-cols-2 gap-1.5">
              {modes.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => setMode(m.id)}
                  className={`h-7 rounded-[7px] border text-[11.5px] font-medium transition-colors cursor-pointer ${
                    mode === m.id
                      ? "border-royal-stroke bg-royal-500/15 text-royal-200"
                      : "border-white/[0.08] bg-elevated text-ink-secondary hover:bg-hover"
                  }`}
                >
                  {m.label}
                </button>
              ))}
            </div>

            <div className="rounded-[8px] border border-white/[0.06] bg-elevated p-2.5 text-[11.5px] text-ink-secondary">
              <div className="mb-1 font-medium text-ink-primary">
                {isAppMode ? "App Mode Active (No Link Needed)" : "Direct Play Mode"}
              </div>
              <ul className="tabular space-y-0.5 text-[11px]">
                <li>
                  • Multi-instance lock:{" "}
                  <span
                    className={
                      appState.multiInstanceActive ? "text-[#34D399]" : "text-status-warn"
                    }
                  >
                    {appState.multiInstanceActive ? "ACTIVE (Isolated)" : "BLOCKED"}
                  </span>
                </li>
                <li>• Auto-trim daemon: 15s loop (~60–150 MB WS target)</li>
                <li>• Ultra-Density: 10 FPS · Potato FFlags · 240×160 · 12% CPU cap</li>
              </ul>
            </div>
          </div>

          {/* Saved Launch Logs (persisted in SQLite) */}
          <div className="flex flex-1 flex-col gap-2 rounded-[10px] border border-white/[0.10] bg-surface p-3.5">
            <div className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
              <Clock className="h-3.5 w-3.5 text-royal-300" />
              <span>Saved Launch History</span>
            </div>

            {logs.length === 0 ? (
              <div className="py-6 text-center text-[11.5px] text-ink-muted">
                No launch history recorded yet.
              </div>
            ) : (
              <div className="flex max-h-[210px] flex-col divide-y divide-white/[0.05] overflow-y-auto">
                {logs.slice(0, 12).map((log) => (
                  <div
                    key={log.id}
                    className="flex items-center justify-between gap-2 py-1.5 text-[11.5px]"
                  >
                    <div className="min-w-0">
                      <span className="font-medium text-ink-primary">{log.username}</span>
                      <span className="ml-1.5 text-ink-muted">
                        {log.launchMode === "app"
                          ? "Roblox Home"
                          : log.placeId
                            ? `Place #${log.placeId}`
                            : log.targetRaw}
                      </span>
                    </div>
                    <span
                      className={`tabular shrink-0 rounded px-1.5 py-0.5 text-[10px] ${
                        log.status === "launched"
                          ? "bg-status-ok/12 text-[#34D399]"
                          : "bg-status-danger/12 text-[#FDA4AF]"
                      }`}
                    >
                      {log.launchMode.toUpperCase()}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
