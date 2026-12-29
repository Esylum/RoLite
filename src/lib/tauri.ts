import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export interface SystemTelemetry {
  totalPhysMb: number;
  availPhysMb: number;
  usedPhysMb: number;
  physLoadPct: number;
  totalCommitMb: number;
  availCommitMb: number;
  usedCommitMb: number;
  commitLoadPct: number;
  cpuUsagePct: number;
  logicalCores: number;
  roliteWsMb: number;
  roliteCommitMb: number;
  capacityUltraDensity: number;
  capacityBalanced: number;
}

export interface AppStateSnapshot {
  closeToSleep: boolean;
  antiAfkEnabled: boolean;
  ramPressMb: number;
  nextAfkPulseSec: number;
  activePreset: "ultra-density" | "balanced" | "main-full";
  dataDir: string;
  version: string;
  activeInstancesCount: number;
  multiInstanceActive: boolean;
}

export interface ActionResult {
  ok: boolean;
  message: string;
}

export interface GroupInfo {
  id: number;
  name: string;
  colorHex: string;
  sortOrder: number;
}

export interface AccountSummary {
  id: number;
  robloxUserId: number;
  username: string;
  displayName: string;
  alias: string;
  notes: string;
  avatarUrl: string;
  groupId: number | null;
  isMain: boolean;
  cookieStatus: "valid" | "expired" | "unchecked" | string;
  lastCheckedAt: string | null;
  createdAt: string;
}

export interface ImportCookiesResult {
  added: number;
  failed: number;
  errors: string[];
}

export interface RunningInstanceInfo {
  pid: number;
  accountId: number;
  username: string;
  displayName: string;
  isMain: boolean;
  launchMode: string;
  targetLabel: string;
  uptimeSec: number;
  wsMb: number;
  peakWsMb: number;
  savedPct: number;
  commitMb: number;
  recentlyTrimmed: boolean;
  ecoQos: boolean;
  cpuCapPct: number | null;
}

export interface LaunchLogEntry {
  id: number;
  accountId: number;
  username: string;
  launchMode: string;
  targetRaw: string;
  placeId: number | null;
  pid: number | null;
  status: string;
  launchedAt: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const FALLBACK_TELEMETRY: SystemTelemetry = {
  totalPhysMb: 16384,
  availPhysMb: 8192,
  usedPhysMb: 8192,
  physLoadPct: 50,
  totalCommitMb: 32768,
  availCommitMb: 18432,
  usedCommitMb: 14336,
  commitLoadPct: 44,
  cpuUsagePct: 12.4,
  logicalCores: 12,
  roliteWsMb: 18.4,
  roliteCommitMb: 24.1,
  capacityUltraDensity: 15,
  capacityBalanced: 10,
};

const FALLBACK_STATE: AppStateSnapshot = {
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

export async function getSystemTelemetry(): Promise<SystemTelemetry> {
  if (!isTauriRuntime()) return FALLBACK_TELEMETRY;
  return invoke<SystemTelemetry>("get_system_telemetry");
}

export async function getAppState(): Promise<AppStateSnapshot> {
  if (!isTauriRuntime()) return FALLBACK_STATE;
  return invoke<AppStateSnapshot>("get_app_state");
}

export async function enterSleepToTray(): Promise<ActionResult> {
  if (!isTauriRuntime()) {
    return { ok: true, message: "Browser preview: Sleep-to-Tray destroys WebView2 in desktop app." };
  }
  return invoke<ActionResult>("enter_sleep_to_tray");
}

export async function toggleAntiAfk(): Promise<boolean> {
  if (!isTauriRuntime()) {
    FALLBACK_STATE.antiAfkEnabled = !FALLBACK_STATE.antiAfkEnabled;
    return FALLBACK_STATE.antiAfkEnabled;
  }
  return invoke<boolean>("toggle_anti_afk");
}

export async function setCloseToSleep(enabled: boolean): Promise<boolean> {
  if (!isTauriRuntime()) {
    FALLBACK_STATE.closeToSleep = enabled;
    return enabled;
  }
  return invoke<boolean>("set_close_to_sleep", { enabled });
}

export async function setActivePreset(presetId: string): Promise<string> {
  if (!isTauriRuntime()) {
    FALLBACK_STATE.activePreset = presetId as AppStateSnapshot["activePreset"];
    return presetId;
  }
  return invoke<string>("set_active_preset", { presetId });
}

export async function triggerTrimAll(): Promise<ActionResult> {
  if (!isTauriRuntime()) return { ok: true, message: "Trim All invoked." };
  return invoke<ActionResult>("trigger_trim_all");
}

export async function triggerStopAll(): Promise<ActionResult> {
  if (!isTauriRuntime()) return { ok: true, message: "Stop All invoked." };
  return invoke<ActionResult>("trigger_stop_all");
}

export async function quitApp(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("quit_app");
}

// Vault & Accounts
export async function listAccounts(): Promise<AccountSummary[]> {
  if (!isTauriRuntime()) return [];
  return invoke<AccountSummary[]>("list_accounts");
}

export async function listGroups(): Promise<GroupInfo[]> {
  if (!isTauriRuntime()) return [{ id: 1, name: "Alts", colorHex: "#8B5CF6", sortOrder: 0 }];
  return invoke<GroupInfo[]>("list_groups");
}

export async function createGroup(name: string, colorHex: string): Promise<GroupInfo> {
  return invoke<GroupInfo>("create_group", { name, colorHex });
}

export async function openRobloxLogin(): Promise<ActionResult> {
  if (!isTauriRuntime()) {
    return { ok: false, message: "Run RoLite desktop app to open the Roblox sign-in window." };
  }
  return invoke<ActionResult>("open_roblox_login");
}

export async function importCookies(
  rawLines: string,
  groupId: number | null
): Promise<ImportCookiesResult> {
  return invoke<ImportCookiesResult>("import_cookies", { rawLines, groupId });
}

export async function validateAccountCookie(accountId: number): Promise<ActionResult> {
  return invoke<ActionResult>("validate_account_cookie", { accountId });
}

export async function validateAllAccounts(): Promise<ActionResult> {
  return invoke<ActionResult>("validate_all_accounts");
}

export async function updateAccountMeta(
  accountId: number,
  alias: string,
  notes: string,
  groupId: number | null
): Promise<AccountSummary> {
  return invoke<AccountSummary>("update_account_meta", { accountId, alias, notes, groupId });
}

export async function setMainAccount(
  accountId: number,
  isMain: boolean
): Promise<ActionResult> {
  return invoke<ActionResult>("set_main_account", { accountId, isMain });
}

export async function deleteAccount(accountId: number): Promise<ActionResult> {
  return invoke<ActionResult>("delete_account", { accountId });
}

// Launch & Live Monitor
export async function launchAccounts(
  accountIds: number[],
  targetRaw: string
): Promise<ActionResult> {
  return invoke<ActionResult>("launch_accounts", { accountIds, targetRaw });
}

export async function listRunningInstances(): Promise<RunningInstanceInfo[]> {
  if (!isTauriRuntime()) return [];
  return invoke<RunningInstanceInfo[]>("list_running_instances");
}

export async function listLaunchLogs(limit = 30): Promise<LaunchLogEntry[]> {
  if (!isTauriRuntime()) return [];
  return invoke<LaunchLogEntry[]>("list_launch_logs", { limit });
}

export async function trimInstance(pid: number): Promise<ActionResult> {
  return invoke<ActionResult>("trim_instance", { pid });
}

export async function focusInstance(pid: number): Promise<ActionResult> {
  return invoke<ActionResult>("focus_instance", { pid });
}

export async function minimizeInstance(pid: number): Promise<ActionResult> {
  return invoke<ActionResult>("minimize_instance", { pid });
}

export async function killInstance(pid: number): Promise<ActionResult> {
  return invoke<ActionResult>("kill_instance", { pid });
}

export async function resetMultiInstance(): Promise<ActionResult> {
  return invoke<ActionResult>("reset_multi_instance");
}

export async function tileTinyWindows(): Promise<ActionResult> {
  return invoke<ActionResult>("tile_tiny_windows");
}

export async function setRamPressMb(capMb: number): Promise<ActionResult> {
  return invoke<ActionResult>("set_ram_press_mb", { capMb });
}

export async function tileWindowsGrid(cols: number, rows: number): Promise<ActionResult> {
  return invoke<ActionResult>("tile_windows_grid", { cols, rows });
}

export async function restoreAllWindows(): Promise<ActionResult> {
  return invoke<ActionResult>("restore_all_windows");
}

export async function openAccountBrowser(accountId: number): Promise<ActionResult> {
  return invoke<ActionResult>("open_account_browser", { accountId });
}

export async function closeAllBrowserProfiles(): Promise<ActionResult> {
  return invoke<ActionResult>("close_all_browser_profiles");
}

export async function runAntiAfkNow(): Promise<ActionResult> {
  return invoke<ActionResult>("run_anti_afk_now");
}

// Window Controls
export async function minimizeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().minimize();
}

export async function toggleMaximizeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().toggleMaximize();
}

export async function closeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().close();
}

export function formatGb(mb: number): string {
  return (mb / 1024).toFixed(1);
}

export function formatUptime(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  return [h, m, s].map((v) => String(v).padStart(2, "0")).join(":");
}
