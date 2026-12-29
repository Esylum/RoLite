import { Check, Cpu, Gauge, MemoryStick } from "lucide-react";
import type { AppStateSnapshot, SystemTelemetry } from "../../lib/tauri";

interface PerformanceViewProps {
  telemetry: SystemTelemetry;
  appState: AppStateSnapshot;
  onSelectPreset: (presetId: "ultra-density" | "balanced" | "main-full") => void;
  onSetRamPress: (capMb: number) => void;
}

export function PerformanceView({
  telemetry,
  appState,
  onSelectPreset,
  onSetRamPress,
}: PerformanceViewProps) {
  const presets: {
    id: "ultra-density" | "balanced" | "main-full";
    name: string;
    badge: string;
    subtitle: string;
    bullets: string[];
  }[] = [
    {
      id: "ultra-density",
      name: "Ultra-Density",
      badge: `~${telemetry.capacityUltraDensity} Alts`,
      subtitle: "Recommended for maximum concurrent instances",
      bullets: [
        "10 FPS cap · Graphics Level 1 · Allowlisted Potato FFlags",
        "200×150 auto-minimized window · Muted audio on launch",
        "Windows EcoQoS · Trim every 3 min · 1.8 GB Commit Watchdog",
      ],
    },
    {
      id: "balanced",
      name: "Balanced",
      badge: `~${telemetry.capacityBalanced} Alts`,
      subtitle: "Readable windows with steady RAM reduction",
      bullets: [
        "30 FPS cap · Graphics Level 2",
        "640×360 compact window",
        "Background EcoQoS · Working-set trim every 5 min",
      ],
    },
    {
      id: "main-full",
      name: "MAIN (Full Quality)",
      badge: "Unthrottled",
      subtitle: "Zero limits for your active gameplay account",
      bullets: [
        "Native Roblox FPS & graphics untouched",
        "Excluded from Select-All & batch throttling",
        "Pinned to priority P-Cores while alts use secondary cores",
      ],
    },
  ];

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto p-4">
      <div>
        <h1 className="text-[17px] font-semibold tracking-tight text-ink-primary">
          Low-RAM Performance Engine
        </h1>
        <p className="text-[12px] text-ink-secondary">
          Live capacity estimates computed from your PC&apos;s{" "}
          <span className="tabular text-ink-primary">
            {(telemetry.totalPhysMb / 1024).toFixed(0)} GB RAM
          </span>
          ,{" "}
          <span className="tabular text-ink-primary">
            {(telemetry.totalCommitMb / 1024).toFixed(0)} GB commit limit
          </span>
          , and{" "}
          <span className="tabular text-ink-primary">
            {telemetry.logicalCores} threads
          </span>
          .
        </p>
      </div>

      {/* 3 Preset Selector Cards */}
      <div className="grid grid-cols-1 gap-3 lg:grid-cols-3">
        {presets.map((p) => {
          const selected = appState.activePreset === p.id;
          return (
            <button
              key={p.id}
              type="button"
              onClick={() => onSelectPreset(p.id)}
              className={`flex flex-col rounded-[10px] border p-3.5 text-left transition-colors cursor-pointer ${
                selected
                  ? "border-royal-stroke bg-[linear-gradient(180deg,rgba(139,92,246,0.16),#161622)] shadow-[0_0_0_1px_rgba(139,92,246,0.22)]"
                  : "border-white/[0.10] bg-elevated hover:border-white/[0.18]"
              }`}
            >
              <div className="mb-1 flex items-center justify-between gap-2">
                <span className="flex items-center gap-1.5 text-[13.5px] font-semibold text-ink-primary">
                  {selected && <Check className="h-3.5 w-3.5 text-royal-300" />}
                  {p.name}
                </span>
                <span
                  className={`tabular rounded-full px-2 py-0.5 text-[10.5px] font-medium ${
                    selected
                      ? "border border-royal-stroke/60 bg-royal-500/20 text-royal-200"
                      : "border border-white/[0.08] bg-surface text-ink-secondary"
                  }`}
                >
                  {p.badge}
                </span>
              </div>
              <div className="mb-2.5 text-[11.5px] text-ink-muted">{p.subtitle}</div>
              <ul className="space-y-1 text-[11.5px] text-ink-secondary">
                {p.bullets.map((b) => (
                  <li key={b}>• {b}</li>
                ))}
              </ul>
            </button>
          );
        })}
      </div>

      {/* Hard RAM Press Ceiling Selector */}
      <div className="rounded-[10px] border border-royal-stroke/40 bg-surface p-4">
        <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="text-[13px] font-semibold text-ink-primary">
              Hard RAM Press Cap (Kernel Working-Set Ceiling)
            </div>
            <p className="text-[11.5px] text-ink-secondary">
              Uses Windows <code className="tabular text-royal-200">SetProcessWorkingSetSizeEx</code>{" "}
              to clamp every non-MAIN alt continuously to the cap below (never touches MAIN).
            </p>
          </div>
          <span className="tabular rounded-full border border-status-ok/30 bg-status-ok/12 px-2.5 py-0.5 text-[11px] font-medium text-[#34D399]">
            {appState.ramPressMb === 0 ? "Disabled" : `Active: ${appState.ramPressMb} MB / alt`}
          </span>
        </div>
        <div className="flex flex-wrap gap-2">
          {[
            { mb: 60, label: "60 MB (Extreme)" },
            { mb: 90, label: "90 MB (AFK Idle)" },
            { mb: 120, label: "120 MB (Parked)" },
            { mb: 200, label: "200 MB (Light)" },
            { mb: 300, label: "300 MB (Smooth)" },
            { mb: 500, label: "500 MB (Playable)" },
            { mb: 750, label: "750 MB (High)" },
            { mb: 0, label: "Off (Uncapped)" },
          ].map((opt) => (
            <button
              key={opt.mb}
              type="button"
              onClick={() => onSetRamPress(opt.mb)}
              className={`tabular h-8 rounded-[7px] border px-3 text-[12px] font-medium transition-colors cursor-pointer ${
                appState.ramPressMb === opt.mb
                  ? "border-royal-stroke bg-royal-600 text-white"
                  : "border-white/[0.10] bg-elevated text-ink-secondary hover:bg-hover hover:text-ink-primary"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      {/* Engine Modules Overview */}
      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        <div className="rounded-[10px] border border-white/[0.08] bg-surface p-3.5">
          <div className="mb-1.5 flex items-center gap-2 text-[12.5px] font-semibold text-ink-primary">
            <MemoryStick className="h-4 w-4 text-royal-300" />
            <span>Memory &amp; Watchdog</span>
          </div>
          <p className="text-[11.5px] text-ink-secondary">
            Periodic <code className="tabular text-royal-200">EmptyWorkingSet</code> trims
            reduce physical RAM per alt, paired with a Commit Watchdog to restart leaking
            clients cleanly.
          </p>
        </div>

        <div className="rounded-[10px] border border-white/[0.08] bg-surface p-3.5">
          <div className="mb-1.5 flex items-center gap-2 text-[12.5px] font-semibold text-ink-primary">
            <Gauge className="h-4 w-4 text-royal-300" />
            <span>Safe Config &amp; FFlags</span>
          </div>
          <p className="text-[11.5px] text-ink-secondary">
            Atomically swaps <code className="tabular text-royal-200">GlobalBasicSettings_13.xml</code>{" "}
            and allowlisted rendering FFlags during launch, restoring originals right after boot.
          </p>
        </div>

        <div className="rounded-[10px] border border-white/[0.08] bg-surface p-3.5">
          <div className="mb-1.5 flex items-center gap-2 text-[12.5px] font-semibold text-ink-primary">
            <Cpu className="h-4 w-4 text-royal-300" />
            <span>Windows Job Objects &amp; EcoQoS</span>
          </div>
          <p className="text-[11.5px] text-ink-secondary">
            Applies OS-level CPU rate caps, Efficiency Mode, and core affinity without
            ever touching Roblox process memory.
          </p>
        </div>
      </div>
    </div>
  );
}
