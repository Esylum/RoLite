import { useEffect, useRef, useState } from "react";
import { OctagonX } from "lucide-react";

interface HoldPanicButtonProps {
  onConfirm: () => void;
  holdMs?: number;
}

export function HoldPanicButton({ onConfirm, holdMs = 1200 }: HoldPanicButtonProps) {
  const [progress, setProgress] = useState(0);
  const [triggered, setTriggered] = useState(false);
  const timerRef = useRef<number | null>(null);
  const startRef = useRef<number>(0);

  const clear = () => {
    if (timerRef.current !== null) {
      window.clearInterval(timerRef.current);
      timerRef.current = null;
    }
    setProgress(0);
  };

  useEffect(() => clear, []);

  const beginHold = () => {
    if (triggered) return;
    startRef.current = performance.now();
    timerRef.current = window.setInterval(() => {
      const elapsed = performance.now() - startRef.current;
      const pct = Math.min(100, (elapsed / holdMs) * 100);
      setProgress(pct);
      if (pct >= 100) {
        clear();
        setTriggered(true);
        onConfirm();
        window.setTimeout(() => setTriggered(false), 1400);
      }
    }, 30);
  };

  return (
    <button
      type="button"
      onMouseDown={beginHold}
      onMouseUp={clear}
      onMouseLeave={clear}
      onTouchStart={beginHold}
      onTouchEnd={clear}
      title="Hold for 1.2s to terminate all tracked Roblox clients and clear queues"
      className="relative inline-flex h-[26px] items-center gap-1.5 overflow-hidden rounded-[7px] border border-[#E86284]/35 bg-[#E86284]/12 px-2.5 text-[11px] font-medium text-[#FDA4AF] transition-colors hover:border-[#E86284]/55 cursor-pointer"
    >
      <span
        className="pointer-events-none absolute inset-y-0 left-0 bg-[#E86284]/45 transition-[width] duration-75"
        style={{ width: `${progress}%` }}
      />
      <OctagonX className="relative z-10 h-3.5 w-3.5" />
      <span className="relative z-10">{triggered ? "Stopped" : "Hold: Stop All"}</span>
    </button>
  );
}
