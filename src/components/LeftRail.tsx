import {
  Activity,
  Gauge,
  PanelLeftClose,
  PanelLeftOpen,
  Play,
  Settings,
  Users,
} from "lucide-react";
import type { SystemTelemetry } from "../lib/tauri";

export type ViewId = "monitor" | "launch" | "accounts" | "performance" | "settings";

interface LeftRailProps {
  activeView: ViewId;
  collapsed: boolean;
  telemetry: SystemTelemetry;
  onSelectView: (view: ViewId) => void;
  onToggleCollapse: () => void;
}

const NAV_ITEMS: { id: ViewId; label: string; shortcut: string; icon: typeof Activity }[] = [
  { id: "monitor", label: "Monitor", shortcut: "^1", icon: Activity },
  { id: "launch", label: "Launch", shortcut: "^2", icon: Play },
  { id: "accounts", label: "Accounts", shortcut: "^3", icon: Users },
  { id: "performance", label: "Performance", shortcut: "^4", icon: Gauge },
  { id: "settings", label: "Settings", shortcut: "^5", icon: Settings },
];

export function LeftRail({
  activeView,
  collapsed,
  telemetry,
  onSelectView,
  onToggleCollapse,
}: LeftRailProps) {
  return (
    <aside
      className={`flex shrink-0 flex-col justify-between border-r border-white/[0.06] bg-surface p-2.5 transition-[width] duration-150 ${
        collapsed ? "w-[56px]" : "w-[184px]"
      }`}
    >
      <nav className="flex flex-col gap-1">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const active = activeView === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectView(item.id)}
              title={collapsed ? `${item.label} (${item.shortcut})` : undefined}
              className={`flex h-9 items-center rounded-[7px] px-2.5 text-[12.5px] font-medium transition-colors cursor-pointer ${
                collapsed ? "justify-center" : "justify-between"
              } ${
                active
                  ? "border border-royal-stroke/45 bg-royal-500/12 text-royal-200"
                  : "border border-transparent text-ink-secondary hover:bg-hover hover:text-ink-primary"
              }`}
            >
              <span className="flex items-center gap-2.5">
                <Icon
                  className={`h-4 w-4 shrink-0 ${
                    active ? "text-royal-300" : "text-ink-muted"
                  }`}
                />
                {!collapsed && <span>{item.label}</span>}
              </span>
              {!collapsed && (
                <span className="tabular text-[10px] text-ink-muted">
                  {item.shortcut}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="flex flex-col gap-2 border-t border-white/[0.06] pt-2.5">
        {!collapsed && (
          <div className="tabular flex flex-col gap-1 px-1 text-[11px] text-ink-muted">
            <div className="flex justify-between">
              <span>Rust WS</span>
              <span className="text-ink-secondary">{telemetry.roliteWsMb.toFixed(1)} MB</span>
            </div>
            <div className="flex justify-between">
              <span>Sleep Mode</span>
              <span className="text-status-info">~12 MB</span>
            </div>
            <div className="mt-0.5 text-[10.5px] text-royal-300">
              Vault: DPAPI Active
            </div>
          </div>
        )}

        <button
          type="button"
          onClick={onToggleCollapse}
          className="flex h-7 items-center justify-center gap-1.5 rounded-[6px] text-[11px] text-ink-muted transition-colors hover:bg-hover hover:text-ink-primary cursor-pointer"
          title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
        >
          {collapsed ? (
            <PanelLeftOpen className="h-3.5 w-3.5" />
          ) : (
            <>
              <PanelLeftClose className="h-3.5 w-3.5" />
              <span>Collapse</span>
            </>
          )}
        </button>
      </div>
    </aside>
  );
}
