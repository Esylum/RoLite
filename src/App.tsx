import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { LeftRail, type ViewId } from "./components/LeftRail";
import { Titlebar } from "./components/Titlebar";
import { AccountsView } from "./features/accounts/AccountsView";
import { LaunchView } from "./features/launch/LaunchView";
import { MonitorView } from "./features/monitor/MonitorView";
import { PerformanceView } from "./features/performance/PerformanceView";
import { SettingsView } from "./features/settings/SettingsView";
import {
  enterSleepToTray,
  getAppState,
  getSystemTelemetry,
  isTauriRuntime,
  listAccounts,
  listGroups,
  listLaunchLogs,
  listRunningInstances,
  quitApp,
  setActivePreset,
  setCloseToSleep,
  setRamPressMb,
  toggleAntiAfk,
  triggerStopAll,
  triggerTrimAll,
  type AccountSummary,
  type AppStateSnapshot,
  type GroupInfo,
  type LaunchLogEntry,
  type RunningInstanceInfo,
  type SystemTelemetry,
} from "./lib/tauri";

const INITIAL_TELEMETRY: SystemTelemetry = {
  totalPhysMb: 16384,
  availPhysMb: 8192,
  usedPhysMb: 8192,
  physLoadPct: 50,
  totalCommitMb: 32768,
  availCommitMb: 16384,
  usedCommitMb: 16384,
  commitLoadPct: 50,
  cpuUsagePct: 0,
  logicalCores: 12,
  roliteWsMb: 0,
  roliteCommitMb: 0,
  capacityUltraDensity: 15,
  capacityBalanced: 10,
};

const INITIAL_STATE: AppStateSnapshot = {
  closeToSleep: true,
  antiAfkEnabled: false,
  ramPressMb: 90,
  nextAfkPulseSec: 0,
  activePreset: "ultra-density",
  dataDir: "D:\\RoLite\\data",
  version: "0.4.0",
  activeInstancesCount: 0,
  multiInstanceActive: true,
};

export function App() {
  const [view, setView] = useState<ViewId>("monitor");
  const [collapsed, setCollapsed] = useState(false);
  const [telemetry, setTelemetry] = useState<SystemTelemetry>(INITIAL_TELEMETRY);
  const [appState, setAppState] = useState<AppStateSnapshot>(INITIAL_STATE);
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [groups, setGroups] = useState<GroupInfo[]>([]);
  const [instances, setInstances] = useState<RunningInstanceInfo[]>([]);
  const [logs, setLogs] = useState<LaunchLogEntry[]>([]);
  const [toast, setToast] = useState<string | null>(null);

  const showToast = useCallback((message: string) => {
    setToast(message);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(null), 3400);
    return () => window.clearTimeout(id);
  }, [toast]);

  const refreshVaultData = useCallback(async () => {
    try {
      const [accs, grps, launchLogs] = await Promise.all([
        listAccounts(),
        listGroups(),
        listLaunchLogs(30),
      ]);
      setAccounts(accs);
      setGroups(grps);
      setLogs(launchLogs);
    } catch {
      // ignore transient startup errors
    }
  }, []);

  const refreshLive = useCallback(async () => {
    try {
      const [t, s, insts] = await Promise.all([
        getSystemTelemetry(),
        getAppState(),
        listRunningInstances(),
      ]);
      setTelemetry(t);
      setAppState({ ...s, activeInstancesCount: insts.length });
      setInstances(insts);
    } catch {
      // ignore during Sleep-to-Tray teardown
    }
  }, []);

  // Initial load + 2-second live telemetry & instance poll
  useEffect(() => {
    void refreshVaultData();
    void refreshLive();
    const id = window.setInterval(() => void refreshLive(), 2000);
    return () => window.clearInterval(id);
  }, [refreshVaultData, refreshLive]);

  // Listen for Rust backend events (login completion, vault updates, tray actions)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const unlisteners: (() => void)[] = [];

    void listen<boolean>("rolite://afk-changed", (event) => {
      setAppState((prev) => ({ ...prev, antiAfkEnabled: event.payload }));
      showToast(`Anti-AFK ${event.payload ? "enabled" : "disabled"} from tray`);
    }).then((fn) => unlisteners.push(fn));

    void listen<string>("rolite://tray-action", (event) => {
      showToast(event.payload);
      void refreshLive();
    }).then((fn) => unlisteners.push(fn));

    void listen("rolite://accounts-changed", () => {
      void refreshVaultData();
    }).then((fn) => unlisteners.push(fn));

    void listen<{ ok: boolean; message: string }>("rolite://login-complete", (event) => {
      showToast(event.payload.message);
      void refreshVaultData();
    }).then((fn) => unlisteners.push(fn));

    void listen<string>("rolite://login-notice", (event) => {
      showToast(event.payload);
    }).then((fn) => unlisteners.push(fn));

    return () => {
      unlisteners.forEach((u) => u());
    };
  }, [showToast, refreshVaultData, refreshLive]);

  const handleSleepToTray = useCallback(async () => {
    const res = await enterSleepToTray();
    if (!isTauriRuntime()) showToast(res.message);
  }, [showToast]);

  const handleTrimAll = useCallback(async () => {
    const res = await triggerTrimAll();
    showToast(res.message);
    await refreshLive();
  }, [showToast, refreshLive]);

  const handleStopAll = useCallback(async () => {
    const res = await triggerStopAll();
    showToast(res.message);
    await refreshLive();
  }, [showToast, refreshLive]);

  const handleToggleAfk = useCallback(async () => {
    const next = await toggleAntiAfk();
    setAppState((prev) => ({ ...prev, antiAfkEnabled: next }));
    showToast(`Anti-AFK ${next ? "ON (idle-only F13)" : "OFF"}`);
  }, [showToast]);

  const handleToggleCloseToSleep = useCallback(
    async (enabled: boolean) => {
      const next = await setCloseToSleep(enabled);
      setAppState((prev) => ({ ...prev, closeToSleep: next }));
      showToast(
        next ? "Close button now enters Sleep-to-Tray" : "Close button will quit RoLite"
      );
    },
    [showToast]
  );

  const handleSelectPreset = useCallback(
    async (presetId: "ultra-density" | "balanced" | "main-full") => {
      await setActivePreset(presetId);
      setAppState((prev) => ({ ...prev, activePreset: presetId }));
      showToast(`Active performance preset: ${presetId}`);
    },
    [showToast]
  );

  const handleSetRamPress = useCallback(
    async (capMb: number) => {
      const res = await setRamPressMb(capMb);
      setAppState((prev) => ({ ...prev, ramPressMb: capMb }));
      showToast(res.message);
      await refreshLive();
    },
    [showToast, refreshLive]
  );

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!e.ctrlKey) return;
      if (e.shiftKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void handleSleepToTray();
        return;
      }
      if (e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        void handleTrimAll();
        return;
      }
      if (!e.shiftKey && !e.altKey) {
        const map: Record<string, ViewId> = {
          "1": "monitor",
          "2": "launch",
          "3": "accounts",
          "4": "performance",
          "5": "settings",
        };
        if (map[e.key]) {
          e.preventDefault();
          setView(map[e.key]);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleSleepToTray, handleTrimAll]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-canvas text-ink-primary">
      <Titlebar
        telemetry={telemetry}
        appState={appState}
        onSleepToTray={() => void handleSleepToTray()}
        onStopAll={() => void handleStopAll()}
      />

      <div className="flex min-h-0 flex-1">
        <LeftRail
          activeView={view}
          collapsed={collapsed}
          telemetry={telemetry}
          onSelectView={setView}
          onToggleCollapse={() => setCollapsed((c) => !c)}
        />

        <main className="min-w-0 flex-1 bg-canvas">
          {view === "monitor" && (
            <MonitorView
              telemetry={telemetry}
              appState={appState}
              accounts={accounts}
              instances={instances}
              onRefreshInstances={refreshLive}
              onTrimAll={() => void handleTrimAll()}
              onToggleAfk={() => void handleToggleAfk()}
              onNavigate={(v) => setView(v)}
              onToast={showToast}
            />
          )}
          {view === "launch" && (
            <LaunchView
              appState={appState}
              accounts={accounts}
              groups={groups}
              instances={instances}
              logs={logs}
              onLaunched={async () => {
                await Promise.all([refreshLive(), refreshVaultData()]);
              }}
              onNavigateAccounts={() => setView("accounts")}
              onToast={showToast}
            />
          )}
          {view === "accounts" && (
            <AccountsView
              accounts={accounts}
              groups={groups}
              onRefresh={refreshVaultData}
              onToast={showToast}
            />
          )}
          {view === "performance" && (
            <PerformanceView
              telemetry={telemetry}
              appState={appState}
              onSelectPreset={(id) => void handleSelectPreset(id)}
              onSetRamPress={(mb) => void handleSetRamPress(mb)}
            />
          )}
          {view === "settings" && (
            <SettingsView
              appState={appState}
              onToggleCloseToSleep={(en) => void handleToggleCloseToSleep(en)}
              onToggleAfk={() => void handleToggleAfk()}
              onQuitApp={() => void quitApp()}
            />
          )}
        </main>
      </div>

      {toast && (
        <div className="fixed right-4 bottom-4 z-50 rounded-[8px] border border-royal-stroke bg-elevated px-3.5 py-2 text-[12px] text-ink-primary shadow-[0_12px_32px_rgba(0,0,0,0.55)]">
          {toast}
        </div>
      )}
    </div>
  );
}
