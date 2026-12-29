import { Minus, Moon, Square, X, Zap } from "lucide-react";
import {
  closeWindow,
  formatGb,
  minimizeWindow,
  toggleMaximizeWindow,
  type AppStateSnapshot,
  type SystemTelemetry,
} from "../lib/tauri";
import { HoldPanicButton } from "./HoldPanicButton";

interface TitlebarProps {
  telemetry: SystemTelemetry;
  appState: AppStateSnapshot;
  onSleepToTray: () => void;
  onStopAll: () => void;
}

export function Titlebar({
  telemetry,
  appState,
  onSleepToTray,
  onStopAll,
}: TitlebarProps) {
  const ramDotColor =
    telemetry.physLoadPct >= 88
      ? "bg-status-danger"
      : telemetry.physLoadPct >= 75
        ? "bg-status-warn"
        : "bg-status-ok";

  const estMax =
    appState.activePreset === "balanced"
      ? telemetry.capacityBalanced
      : telemetry.capacityUltraDensity;

  return (
    <header
      data-tauri-drag-region
      className="flex h-[40px] shrink-0 items-center justify-between border-b border-white/[0.06] bg-canvas px-3"
    >
      {/* Brand */}
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <div className="grid h-5 w-5 place-items-center rounded-[6px] bg-gradient-to-br from-royal-300 via-royal-500 to-royal-600 shadow-[0_0_12px_rgba(182,132,255,0.4)]">
          <Zap className="h-3 w-3 text-white" strokeWidth={2.6} />
        </div>
        <span className="text-[13px] font-semibold tracking-tight text-ink-primary">
          RoLite
        </span>
        <span className="tabular rounded border border-white/[0.06] bg-elevated px-1.5 py-0.5 text-[10px] text-ink-muted">
          v{appState.version}
        </span>
      </div>

      {/* Live Telemetry Pills */}
      <div data-tauri-drag-region className="hidden items-center gap-2 md:flex">
        <div className="tabular inline-flex items-center gap-1.5 rounded-full border border-white/[0.06] bg-surface px-2.5 py-0.5 text-[11px] text-ink-secondary">
          <span className={`h-1.5 w-1.5 rounded-full ${ramDotColor}`} />
          <span>RAM</span>
          <strong className="font-semibold text-ink-primary">
            {formatGb(telemetry.usedPhysMb)} / {formatGb(telemetry.totalPhysMb)} GB
          </strong>
        </div>

        <div className="tabular inline-flex items-center gap-1.5 rounded-full border border-white/[0.06] bg-surface px-2.5 py-0.5 text-[11px] text-ink-secondary">
          <span className="h-1.5 w-1.5 rounded-full bg-royal-300" />
          <strong className="font-semibold text-ink-primary">
            {appState.activeInstancesCount} / ~{estMax}
          </strong>
          <span>ALTS</span>
        </div>
      </div>

      {/* Right Controls */}
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onSleepToTray}
          title="Destroy WebView2 UI and sleep in system tray (~12 MB) · Ctrl+Shift+S"
          className="inline-flex h-[26px] items-center gap-1.5 rounded-[7px] border border-status-info/30 bg-status-info/12 px-2.5 text-[11px] font-medium text-[#7DD3FC] transition-colors hover:bg-status-info/20 cursor-pointer"
        >
          <Moon className="h-3 w-3" />
          <span>Sleep</span>
        </button>

        <HoldPanicButton onConfirm={onStopAll} />

        <div className="ml-1 flex items-center gap-0.5 border-l border-white/[0.06] pl-2">
          <button
            type="button"
            onClick={() => void minimizeWindow()}
            aria-label="Minimize"
            className="grid h-6 w-6 place-items-center rounded-[5px] text-ink-muted transition-colors hover:bg-hover hover:text-ink-primary cursor-pointer"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => void toggleMaximizeWindow()}
            aria-label="Maximize"
            className="grid h-6 w-6 place-items-center rounded-[5px] text-ink-muted transition-colors hover:bg-hover hover:text-ink-primary cursor-pointer"
          >
            <Square className="h-3 w-3" />
          </button>
          <button
            type="button"
            onClick={() => void closeWindow()}
            aria-label="Close"
            title={
              appState.closeToSleep
                ? "Close to Sleep-to-Tray (~12 MB)"
                : "Quit RoLite"
            }
            className="grid h-6 w-6 place-items-center rounded-[5px] text-ink-muted transition-colors hover:bg-status-danger/20 hover:text-status-danger cursor-pointer"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
}
