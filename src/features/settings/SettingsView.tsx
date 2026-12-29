import { FolderOpen, Keyboard, Moon, Power } from "lucide-react";
import type { AppStateSnapshot } from "../../lib/tauri";

interface SettingsViewProps {
  appState: AppStateSnapshot;
  onToggleCloseToSleep: (enabled: boolean) => void;
  onToggleAfk: () => void;
  onQuitApp: () => void;
}

export function SettingsView({
  appState,
  onToggleCloseToSleep,
  onToggleAfk,
  onQuitApp,
}: SettingsViewProps) {
  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto p-4">
      <div>
        <h1 className="text-[17px] font-semibold tracking-tight text-ink-primary">
          Settings
        </h1>
        <p className="text-[12px] text-ink-secondary">
          Sleep-to-Tray behavior, portable storage, shortcuts, and attribution.
        </p>
      </div>

      {/* Sleep-to-Tray Section */}
      <section className="rounded-[10px] border border-white/[0.10] bg-surface p-4">
        <div className="mb-3 flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.06em] text-royal-300">
          <Moon className="h-3.5 w-3.5" />
          <span>Sleep-to-Tray &amp; Background Daemon</span>
        </div>

        <div className="flex flex-col divide-y divide-white/[0.06]">
          <div className="flex items-center justify-between py-2.5">
            <div>
              <div className="text-[13px] font-medium text-ink-primary">
                Close button enters Sleep-to-Tray
              </div>
              <div className="text-[11.5px] text-ink-muted">
                Destroys WebView2 renderer when clicking X, dropping RoLite to ~10–15 MB
                while keeping the Rust daemon and tray menu active.
              </div>
            </div>
            <button
              type="button"
              onClick={() => onToggleCloseToSleep(!appState.closeToSleep)}
              className={`h-6 w-11 rounded-full p-0.5 transition-colors cursor-pointer ${
                appState.closeToSleep ? "bg-royal-500" : "bg-active"
              }`}
            >
              <span
                className={`block h-5 w-5 rounded-full bg-white transition-transform ${
                  appState.closeToSleep ? "translate-x-5" : "translate-x-0"
                }`}
              />
            </button>
          </div>

          <div className="flex items-center justify-between py-2.5">
            <div>
              <div className="text-[13px] font-medium text-ink-primary">
                Idle-Only Anti-AFK (Opt-In)
              </div>
              <div className="text-[11.5px] text-ink-muted">
                Sends a benign F13 pulse only after &gt;15s of user inactivity. Halts
                immediately on mouse or keyboard input.
              </div>
            </div>
            <button
              type="button"
              onClick={onToggleAfk}
              className={`h-6 w-11 rounded-full p-0.5 transition-colors cursor-pointer ${
                appState.antiAfkEnabled ? "bg-status-ok" : "bg-active"
              }`}
            >
              <span
                className={`block h-5 w-5 rounded-full bg-white transition-transform ${
                  appState.antiAfkEnabled ? "translate-x-5" : "translate-x-0"
                }`}
              />
            </button>
          </div>
        </div>
      </section>

      {/* Storage & Shortcuts */}
      <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2">
        <section className="rounded-[10px] border border-white/[0.10] bg-surface p-4">
          <div className="mb-2.5 flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
            <FolderOpen className="h-3.5 w-3.5 text-royal-300" />
            <span>Portable Data Folder</span>
          </div>
          <div className="tabular rounded-[7px] border border-white/[0.08] bg-elevated px-3 py-2 text-[12px] text-ink-primary">
            {appState.dataDir}
          </div>
          <p className="mt-2 text-[11.5px] text-ink-muted">
            Vault database, rotating logs, and cached avatars live locally inside this
            folder. Zero cloud telemetry.
          </p>
        </section>

        <section className="rounded-[10px] border border-white/[0.10] bg-surface p-4">
          <div className="mb-2.5 flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
            <Keyboard className="h-3.5 w-3.5 text-royal-300" />
            <span>Keyboard Shortcuts</span>
          </div>
          <div className="tabular grid grid-cols-2 gap-y-1.5 text-[11.5px] text-ink-secondary">
            <span>Ctrl+1 … Ctrl+5</span>
            <span className="text-right text-ink-muted">Switch Views</span>
            <span>Ctrl+Shift+S</span>
            <span className="text-right text-ink-muted">Sleep-to-Tray</span>
            <span>Ctrl+Shift+T</span>
            <span className="text-right text-ink-muted">Trim All RAM</span>
          </div>
        </section>
      </div>

      {/* Footer / Attribution / Explicit Quit */}
      <section className="flex flex-wrap items-center justify-between gap-3 rounded-[10px] border border-white/[0.08] bg-surface p-4">
        <div className="text-[11.5px] text-ink-muted">
          <strong className="text-ink-primary">RoLite v{appState.version}</strong> · Esylum
          Interactives (MIT). Inspired by{" "}
          <span className="text-royal-300">inspectsoftware/RoALT</span>. Independent
          project, not affiliated with Roblox Corporation.
        </div>
        <button
          type="button"
          onClick={onQuitApp}
          className="inline-flex h-8 items-center gap-1.5 rounded-[7px] border border-status-danger/35 bg-status-danger/12 px-3 text-[12px] font-medium text-[#FDA4AF] transition-colors hover:bg-status-danger/22 cursor-pointer"
        >
          <Power className="h-3.5 w-3.5" />
          <span>Quit RoLite Completely</span>
        </button>
      </section>
    </div>
  );
}
