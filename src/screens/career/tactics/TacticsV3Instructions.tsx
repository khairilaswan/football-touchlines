import { useEffect, useState, type ReactNode } from "react";
import type { Instructions } from "../../../types";
import { MENTALITIES, TeamInstructions, mentalityName } from "./controls";
import { applyTeamInstructionChange, getTeamWarnings, teamOptionConflict } from "./instructionConflicts";

type Phase = "in" | "transition" | "out";

interface TileOption<T> {
  value: T;
  label: string;
}

interface TileSpec {
  id: string;
  title: string;
  valueLabel: string;
  active: boolean;
  tip: string;
  icon: ReactNode;
  options: { label: string; selected: boolean; conflict?: string | null; onSelect: () => void }[];
}

function stepLabel(value: number, labels: [string, string, string, string, string]): string {
  if (value < 20) return labels[0];
  if (value < 42) return labels[1];
  if (value < 58) return labels[2];
  if (value < 78) return labels[3];
  return labels[4];
}

const FIVE_VALS = [10, 30, 50, 70, 90];

/* ==================== MINIMALIST TACTICAL SVG DIAGRAMS ==================== */

function SvgPassing({ level }: { level: number }) {
  const activeIdx = level < 25 ? 3 : level < 45 ? 2 : level < 65 ? 1 : 0;
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      {[
        { y: 10, x2: 72 },
        { y: 20, x2: 60 },
        { y: 30, x2: 46 },
        { y: 40, x2: 34 },
      ].map((r, i) => {
        const on = i === activeIdx;
        return (
          <g key={i} opacity={on ? 1 : 0.35}>
            <line x1="16" y1={r.y} x2={r.x2} y2={r.y} stroke={on ? "#22c55e" : "#cbd5e1"} strokeWidth={on ? 2.5 : 1.5} strokeLinecap="round" />
            <circle cx={r.x2 + 4} cy={r.y} r="2.2" fill={on ? "#ffffff" : "#94a3b8"} />
          </g>
        );
      })}
    </svg>
  );
}

function SvgTempo({ level }: { level: number }) {
  const frac = Math.max(0.08, Math.min(1, level / 100));
  const arcLen = 94;
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <path d="M 14 42 A 30 30 0 0 1 74 42 Z" fill="rgba(255,255,255,0.06)" stroke="#cbd5e1" strokeWidth="1.6" />
      <path
        d="M 14 42 A 30 30 0 0 1 74 42"
        fill="none"
        stroke="#facc15"
        strokeWidth="4.5"
        strokeDasharray={`${(arcLen * frac).toFixed(1)} ${arcLen}`}
        strokeLinecap="round"
      />
      <circle cx="44" cy="34" r="6" fill="rgba(255,255,255,0.14)" />
      <path d="M45 29 L41 34 H44.5 L43 39 L47 33.5 H43.8 Z" fill="#ffffff" />
    </svg>
  );
}

function SvgWidth({ level }: { level: number }) {
  const narrow = level < 45;
  const wide = level > 55;
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="14" y="10" width="60" height="32" fill="none" stroke="#e2e8f0" strokeWidth="1.6" />
      <rect x="33" y="10" width="22" height="10" fill="none" stroke="#e2e8f0" strokeWidth="1.3" />
      <path d="M39 20 A5 5 0 0 0 49 20" fill="none" stroke="#e2e8f0" strokeWidth="1.2" />
      {narrow ? (
        <>
          <path d="M22 32 H36 M32 28 L36 32 L32 36" stroke="#22c55e" strokeWidth="2.4" fill="none" strokeLinecap="round" />
          <path d="M66 32 H52 M56 28 L52 32 L56 36" stroke="#22c55e" strokeWidth="2.4" fill="none" strokeLinecap="round" />
        </>
      ) : wide ? (
        <>
          <path d="M36 32 H20 M24 28 L20 32 L24 36" stroke="#22c55e" strokeWidth="2.4" fill="none" strokeLinecap="round" />
          <path d="M52 32 H68 M64 28 L68 32 L64 36" stroke="#22c55e" strokeWidth="2.4" fill="none" strokeLinecap="round" />
        </>
      ) : (
        <>
          <path d="M26 32 H38 M50 32 H62" stroke="#94a3b8" strokeWidth="2" strokeLinecap="round" />
        </>
      )}
    </svg>
  );
}

function SvgTransitionAtt({ mode }: { mode: string }) {
  const color = mode === "counter" ? "#ef4444" : mode === "hold_shape" ? "#38bdf8" : "#94a3b8";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <circle cx="44" cy="26" r="18" fill="none" stroke={color} strokeWidth="1.5" opacity="0.4" />
      <circle cx="44" cy="26" r="12" fill="none" stroke={color} strokeWidth="2" opacity="0.7" />
      <circle cx="44" cy="26" r="6" fill="#ffffff" />
    </svg>
  );
}

function SvgCreative({ level }: { level: number }) {
  const glow = level > 58 ? "#22c55e" : level < 42 ? "#38bdf8" : "#cbd5e1";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <circle cx="44" cy="26" r="12" fill="none" stroke="#ffffff" strokeWidth="1.8" />
      <polygon points="44,18 49,22 47,29 41,29 39,22" fill={glow} opacity="0.85" />
      <path d="M22 18 L24 22 L28 24 L24 26 L22 30 L20 26 L16 24 L20 22 Z" fill={glow} opacity="0.65" />
      <path d="M66 24 L67.5 27 L70.5 28.5 L67.5 30 L66 33 L64.5 30 L61.5 28.5 L64.5 27 Z" fill={glow} opacity="0.65" />
    </svg>
  );
}

function SvgStopwatch({ active }: { active: boolean }) {
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="40" y="6" width="8" height="4" rx="1" fill="#e2e8f0" />
      <circle cx="44" cy="28" r="16" fill="none" stroke={active ? "#facc15" : "#e2e8f0"} strokeWidth="1.8" />
      <line x1="44" y1="28" x2="44" y2="17" stroke={active ? "#facc15" : "#94a3b8"} strokeWidth="2" strokeLinecap="round" />
      <circle cx="44" cy="28" r="2" fill="#ffffff" />
    </svg>
  );
}

function SvgSetPiece({ active }: { active: boolean }) {
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="34" y1="12" x2="34" y2="40" stroke="#e2e8f0" strokeWidth="1.8" strokeLinecap="round" />
      <polygon points="34,12 48,17 34,22" fill="#e2e8f0" />
      <circle cx="38" cy="38" r="3" fill="#ffffff" />
      <path d="M48 34 Q60 24 54 12" fill="none" stroke={active ? "#22c55e" : "#ef4444"} strokeWidth="2" strokeLinecap="round" />
      <path d="M51 15 L54 11 L58 14" fill="none" stroke={active ? "#22c55e" : "#ef4444"} strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
}

function SvgPatience({ mode }: { mode: string }) {
  const box = mode === "work_into_box";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="16" y1="14" x2="72" y2="14" stroke="#e2e8f0" strokeWidth="1.6" />
      <rect x="30" y="14" width="28" height="10" fill={box ? "rgba(34,197,94,0.38)" : "rgba(255,255,255,0.06)"} stroke={box ? "#22c55e" : "#cbd5e1"} strokeWidth="1.4" />
      <path d="M24 38 Q30 28 36 25" fill="none" stroke={box ? "#22c55e" : "#94a3b8"} strokeWidth="2" />
      <path d="M44 40 V26" fill="none" stroke={box ? "#22c55e" : "#94a3b8"} strokeWidth="2" />
      <path d="M64 38 Q58 28 52 25" fill="none" stroke={box ? "#22c55e" : "#94a3b8"} strokeWidth="2" />
    </svg>
  );
}

function SvgEarlyCross({ active }: { active: boolean }) {
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="16" y1="12" x2="72" y2="12" stroke="#e2e8f0" strokeWidth="1.5" />
      <rect x="26" y="12" width="36" height="16" fill="none" stroke="#cbd5e1" strokeWidth="1.3" />
      <path d="M16 44 Q28 24 44 20" fill="none" stroke={active ? "#22c55e" : "#94a3b8"} strokeWidth="2.2" strokeLinecap="round" />
      <path d="M72 44 Q60 24 44 20" fill="none" stroke={active ? "#22c55e" : "#94a3b8"} strokeWidth="2.2" strokeLinecap="round" />
      <circle cx="44" cy="20" r="2.6" fill={active ? "#4ade80" : "#e2e8f0"} />
    </svg>
  );
}

function SvgShots({ mode }: { mode: string }) {
  const more = mode === "more";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="16" y1="14" x2="72" y2="14" stroke="#e2e8f0" strokeWidth="1.5" />
      <rect x="24" y="14" width="40" height="18" fill="none" stroke="#cbd5e1" strokeWidth="1.4" />
      <circle cx="44" cy="40" r="2.2" fill="#ffffff" />
      <line x1="44" y1="36" x2="44" y2="18" stroke={more ? "#22c55e" : "#e2e8f0"} strokeWidth="2.2" />
      <path d="M40 22 L44 17 L48 22" fill="none" stroke={more ? "#22c55e" : "#e2e8f0"} strokeWidth="2" />
    </svg>
  );
}

function SvgCrossing({ mode }: { mode: string }) {
  const active = mode !== "mixed";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="16" y1="14" x2="72" y2="14" stroke="#e2e8f0" strokeWidth="1.5" />
      <rect x="24" y="14" width="40" height="18" fill="none" stroke="#cbd5e1" strokeWidth="1.4" />
      <rect x="40" y="14" width="8" height="16" fill={active ? "rgba(34,197,94,0.35)" : "rgba(255,255,255,0.12)"} />
      <path d="M18 36 Q26 20 44 22" fill="none" stroke={active ? "#22c55e" : "#cbd5e1"} strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
}

function SvgDribbling({ mode }: { mode: string }) {
  const col = mode === "more" ? "#22c55e" : mode === "less" ? "#38bdf8" : "#e2e8f0";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <circle cx="20" cy="36" r="3.2" fill="#ffffff" />
      <path d="M24 34 L36 24 L46 32 L66 16" fill="none" stroke={col} strokeWidth="2" strokeDasharray="3 3" />
      <polygon points="68,14 61,15 65,20" fill={col} />
      <text x="36" y="38" fill="#94a3b8" fontSize="9" fontWeight="700">×</text>
      <text x="52" y="22" fill="#94a3b8" fontSize="9" fontWeight="700">×</text>
    </svg>
  );
}

function SvgPitchMini({ highlight }: { highlight?: "left" | "centre" | "right" | "flanks" | "none" }) {
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="16" y="8" width="56" height="36" fill="rgba(255,255,255,0.04)" stroke="#e2e8f0" strokeWidth="1.4" />
      <line x1="44" y1="8" x2="44" y2="44" stroke="rgba(255,255,255,0.3)" strokeWidth="1" />
      <circle cx="44" cy="26" r="6" fill="none" stroke="rgba(255,255,255,0.3)" strokeWidth="1" />
      {(highlight === "left" || highlight === "flanks") && <rect x="17" y="9" width="54" height="10" fill="rgba(34,197,94,0.32)" />}
      {(highlight === "right" || highlight === "flanks") && <rect x="17" y="33" width="54" height="10" fill="rgba(34,197,94,0.32)" />}
      {highlight === "centre" && <rect x="17" y="19" width="54" height="14" fill="rgba(34,197,94,0.32)" />}
      <path d="M30 26 H58 M53 22 L58 26 L53 30" fill="none" stroke={highlight && highlight !== "none" ? "#22c55e" : "#cbd5e1"} strokeWidth="1.8" />
    </svg>
  );
}

function SvgReception({ mode }: { mode: string }) {
  const space = mode === "space";
  const feet = mode === "feet";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <circle cx="20" cy="36" r="2.2" fill="#ffffff" />
      <rect x="58" y="12" width="12" height="12" fill={space ? "rgba(34,197,94,0.4)" : "rgba(255,255,255,0.22)"} />
      <circle cx="64" cy="36" r="3.4" fill={feet ? "#22c55e" : "#ffffff"} />
      <path d="M24 34 Q40 16 55 18" fill="none" stroke={space ? "#22c55e" : "#e2e8f0"} strokeWidth="2" />
      <line x1="25" y1="36" x2="57" y2="36" stroke={feet ? "#22c55e" : "#e2e8f0"} strokeWidth="2" />
    </svg>
  );
}

function SvgBuildUp({ mode }: { mode: string }) {
  const active = mode !== "balanced";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <circle cx="44" cy="40" r="2.8" fill="#ffffff" />
      <circle cx="32" cy="26" r="2.8" fill="#ffffff" />
      <circle cx="44" cy="12" r="2.8" fill="#ffffff" />
      <path d="M42 36 L34 29 M34 23 L42 15" stroke={active ? "#22c55e" : "#cbd5e1"} strokeWidth="2.2" strokeLinecap="round" />
      <text x="42" y="29" fill="#94a3b8" fontSize="9" fontWeight="700">×</text>
      <text x="58" y="29" fill="#94a3b8" fontSize="9" fontWeight="700">×</text>
    </svg>
  );
}

function SvgGoalKicks({ mode }: { mode: string }) {
  const short = mode === "short";
  const long = mode === "long" || mode === "target_man";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="18" y="10" width="52" height="32" fill="none" stroke="#e2e8f0" strokeWidth="1.5" />
      <circle cx="44" cy="42" r="2.5" fill="#ffffff" />
      <line x1="44" y1="38" x2="44" y2={long ? 14 : 26} stroke="#22c55e" strokeWidth="2" />
      {short && (
        <>
          <line x1="41" y1="38" x2="31" y2="28" stroke="#22c55e" strokeWidth="2" />
          <line x1="47" y1="38" x2="57" y2="28" stroke="#22c55e" strokeWidth="2" />
        </>
      )}
    </svg>
  );
}

function SvgGkSpeed({ mode }: { mode: string }) {
  const fast = mode === "quickly";
  const col = fast ? "#2dd4bf" : mode === "slow_down" ? "#f59e0b" : "#94a3b8";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="44" y1="38" x2="44" y2="14" stroke="#ffffff" strokeWidth="2.4" />
      <path d="M39 19 L44 13 L49 19" fill="none" stroke="#ffffff" strokeWidth="2.2" />
      {[20, 27, 34].map((y) => (
        <g key={y} stroke={col} strokeWidth="1.8" fill="none" strokeLinecap="round">
          <path d={`M27 ${y} L31 ${y - 4} L35 ${y}`} />
          <path d={`M53 ${y} L57 ${y - 4} L61 ${y}`} />
        </g>
      ))}
    </svg>
  );
}

function SvgEngagement({ level }: { level: number }) {
  const y = 38 - (level / 100) * 24;
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="28" y="6" width="32" height="40" fill="rgba(255,255,255,0.06)" stroke="#cbd5e1" strokeWidth="1.3" />
      <rect x="28" y={y} width="32" height={46 - y} fill="rgba(255,255,255,0.12)" />
      <line x1="18" y1={y} x2="70" y2={y} stroke="#ffffff" strokeWidth="3" strokeLinecap="round" />
    </svg>
  );
}

function SvgDefLine({ level }: { level: number }) {
  const y = 37 - (level / 100) * 20;
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="18" y="10" width="52" height="32" fill="rgba(255,255,255,0.04)" stroke="#e2e8f0" strokeWidth="1.5" />
      <rect x="18" y={y - 5} width="52" height="10" fill="rgba(234,179,8,0.28)" />
      {[28, 39, 49, 60].map((x) => (
        <circle key={x} cx={x} cy={y} r="2.6" fill="#facc15" stroke="#0b0d14" strokeWidth="0.8" />
      ))}
    </svg>
  );
}

function SvgLineBehaviour({ mode }: { mode: string }) {
  const drop = mode === "drop_off";
  const step = mode === "step_up";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="16" y="10" width="56" height="32" fill="rgba(16,185,129,0.2)" stroke="#e2e8f0" strokeWidth="1.5" />
      {[26, 38, 50, 62].map((x) => (
        <circle key={x} cx={x} cy="32" r="2.6" fill="#ffffff" />
      ))}
      {drop ? (
        <g stroke="#34d399" strokeWidth="2.4" fill="none" strokeLinecap="round">
          <path d="M30 18 L35 23 L40 18" />
          <path d="M48 18 L53 23 L58 18" />
        </g>
      ) : step ? (
        <g stroke="#f59e0b" strokeWidth="2.4" fill="none" strokeLinecap="round">
          <path d="M30 23 L35 18 L40 23" />
          <path d="M48 23 L53 18 L58 23" />
        </g>
      ) : (
        <line x1="24" y1="22" x2="64" y2="22" stroke="#cbd5e1" strokeWidth="1.5" strokeDasharray="3 3" />
      )}
    </svg>
  );
}

function SvgTriggerPress({ level }: { level: number }) {
  const high = level >= 60;
  const col = high ? "#22c55e" : "#cbd5e1";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <circle cx="44" cy="36" r="4" fill="#e2e8f0" />
      <g stroke={col} strokeWidth="2.2" fill="none" strokeLinecap="round">
        <path d="M40 24 L44 20 L48 24" />
        <path d="M28 29 L33 27 L34 32" />
        <path d="M60 29 L55 27 L54 32" />
      </g>
      <g stroke={col} strokeWidth="1.5" fill="none" opacity="0.45" strokeLinecap="round">
        <path d="M40 16 L44 12 L48 16" />
        <path d="M21 24 L26 22 L27 27" />
        <path d="M67 24 L62 22 L61 27" />
      </g>
    </svg>
  );
}

function SvgTackling({ mode }: { mode: string }) {
  const hard = mode === "get_stuck_in";
  const soft = mode === "stay_on_feet";
  const col = hard ? "#ef4444" : soft ? "#38bdf8" : "#94a3b8";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      {[20, 30, 40].map((x, idx) => (
        <path
          key={x}
          d={`M${x} 20 L${x + 6} 26 L${x} 32`}
          fill="none"
          stroke={col}
          strokeWidth="2.6"
          opacity={0.45 + idx * 0.25}
          strokeLinecap="round"
        />
      ))}
      <path d="M52 24 L59 18 L63 22 L60 32 L50 32 Z" fill="#ffffff" />
    </svg>
  );
}

function SvgDefTransition({ mode }: { mode: string }) {
  const col = mode === "counter_press" ? "#22c55e" : mode === "regroup" ? "#38bdf8" : "#cbd5e1";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <rect x="28" y="6" width="32" height="40" fill="rgba(255,255,255,0.06)" stroke="#cbd5e1" strokeWidth="1.4" />
      <path d="M39 22 L44 17 L49 22" fill="none" stroke={mode === "counter_press" ? col : "#e2e8f0"} strokeWidth="2.4" strokeLinecap="round" />
      <path d="M39 30 L44 35 L49 30" fill="none" stroke={mode === "regroup" ? col : "#e2e8f0"} strokeWidth="2.4" strokeLinecap="round" />
    </svg>
  );
}

function SvgShortGk({ active }: { active: boolean }) {
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="22" y1="12" x2="66" y2="12" stroke="#e2e8f0" strokeWidth="1.5" />
      <rect x="34" y="12" width="20" height="8" fill="none" stroke="#e2e8f0" strokeWidth="1.3" />
      <line x1="44" y1="18" x2="44" y2="36" stroke="#ffffff" strokeWidth="2.2" />
      <path d="M40 32 L44 37 L48 32" fill="none" stroke="#ffffff" strokeWidth="2" />
      <path d="M24 30 L29 34 L24 38" fill="none" stroke={active ? "#22c55e" : "#ef4444"} strokeWidth="2.2" />
      <path d="M64 30 L59 34 L64 38" fill="none" stroke={active ? "#22c55e" : "#ef4444"} strokeWidth="2.2" />
    </svg>
  );
}

function SvgCrossEngage({ mode }: { mode: string }) {
  const col = mode === "stop" ? "#22c55e" : mode === "invite" ? "#f59e0b" : "#cbd5e1";
  return (
    <svg viewBox="0 0 88 52" className="v3-tac-svg" aria-hidden="true">
      <line x1="16" y1="38" x2="72" y2="38" stroke="#e2e8f0" strokeWidth="1.6" />
      <rect x="32" y="30" width="24" height="8" fill="none" stroke="#e2e8f0" strokeWidth="1.4" />
      <path d="M20 18 Q24 34 34 34" fill="none" stroke={col} strokeWidth="2" />
      <path d="M68 18 Q64 34 54 34" fill="none" stroke={col} strokeWidth="2" />
      <circle cx="36" cy="20" r="2.6" fill="#ffffff" />
      <circle cx="52" cy="20" r="2.6" fill="#ffffff" />
    </svg>
  );
}

/* ==================== MAIN VISUAL INSTRUCTION GRID ==================== */

export default function TacticsV3Instructions({
  value,
  phase,
  disabled,
  compact = false,
  onBackToPitch,
  onChange,
}: {
  value: Instructions;
  phase: Phase;
  disabled?: boolean;
  compact?: boolean;
  onBackToPitch?: () => void;
  onChange: (next: Instructions, commit: boolean) => void;
}) {
  const [viewMode, setViewMode] = useState<"cards" | "detailed">("cards");
  const [openTile, setOpenTile] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(null), 2600);
    return () => window.clearTimeout(id);
  }, [toast]);

  const commitChange = (candidate: Instructions, commit = true) => {
    const { next, cleared } = applyTeamInstructionChange(value, candidate);
    if (cleared.length > 0) setToast(`Replaced ${cleared.join(" & ")}`);
    onChange(next, commit);
  };

  const set = <K extends keyof Instructions>(k: K, v: Instructions[K]) => commitChange({ ...value, [k]: v }, true);
  const setAdv = <K extends keyof Instructions["advanced"]>(k: K, v: Instructions["advanced"][K]) =>
    commitChange({ ...value, advanced: { ...value.advanced, [k]: v } }, true);

  const mkStepOptions = (
    conflictKey: string,
    current: number,
    labels: [string, string, string, string, string],
    setter: (v: number) => void,
  ) =>
    FIVE_VALS.map((val, idx) => ({
      label: labels[idx],
      selected: stepLabel(current, labels) === labels[idx],
      conflict: stepLabel(current, labels) === labels[idx] ? null : teamOptionConflict(value, conflictKey, val),
      onSelect: () => {
        setter(val);
        setOpenTile(null);
      },
    }));

  const mkEnumOptions = <T extends string>(
    conflictKey: string,
    current: T,
    opts: TileOption<T>[],
    setter: (v: T) => void,
  ) =>
    opts.map((o) => ({
      label: o.label,
      selected: current === o.value,
      conflict: current === o.value ? null : teamOptionConflict(value, conflictKey, o.value),
      onSelect: () => {
        setter(o.value);
        setOpenTile(null);
      },
    }));

  const phaseTitle =
    phase === "in" ? "In Possession" : phase === "transition" ? "In Transition" : "Out of Possession";
  const phaseWarnings = getTeamWarnings(value).filter((w) => w.phase === phase);

  let tiles: TileSpec[] = [];

  if (phase === "in") {
    const dirLabels: [string, string, string, string, string] = ["Much Shorter", "Shorter", "Mixed", "More Direct", "Much Direct"];
    const tmpLabels: [string, string, string, string, string] = ["Much Lower", "Lower", "Standard", "Higher", "Much Higher"];
    const widLabels: [string, string, string, string, string] = ["Very Narrow", "Narrower", "Standard", "Wider", "Very Wide"];
    const creLabels: [string, string, string, string, string] = ["Very Disciplined", "Disciplined", "Balanced", "Expressive", "Very Expressive"];

    tiles = [
      {
        id: "directness",
        title: "PASSING DIRECTNESS",
        valueLabel: stepLabel(value.directness, dirLabels),
        active: value.directness < 42 || value.directness > 58,
        tip: "Short patient passing at the low end; direct vertical balls at the high end.",
        icon: <SvgPassing level={value.directness} />,
        options: mkStepOptions("directness", value.directness, dirLabels, (v) => set("directness", v)),
      },
      {
        id: "tempo",
        title: "TEMPO",
        valueLabel: stepLabel(value.tempo, tmpLabels),
        active: value.tempo < 42 || value.tempo > 58,
        tip: "How quickly players move the ball on once they receive it.",
        icon: <SvgTempo level={value.tempo} />,
        options: mkStepOptions("tempo", value.tempo, tmpLabels, (v) => set("tempo", v)),
      },
      {
        id: "width",
        title: "ATTACKING WIDTH",
        valueLabel: stepLabel(value.width, widLabels),
        active: value.width < 42 || value.width > 58,
        tip: "How far apart the team stretches across the pitch in possession.",
        icon: <SvgWidth level={value.width} />,
        options: mkStepOptions("width", value.width, widLabels, (v) => set("width", v)),
      },
      {
        id: "creative",
        title: "CREATIVE FREEDOM",
        valueLabel: stepLabel(value.creative_freedom, creLabels),
        active: value.creative_freedom < 42 || value.creative_freedom > 58,
        tip: "Whether players stick rigidly to shape or express flair and roam.",
        icon: <SvgCreative level={value.creative_freedom} />,
        options: mkStepOptions("creative_freedom", value.creative_freedom, creLabels, (v) => set("creative_freedom", v)),
      },
      {
        id: "time_wasting",
        title: "TIME WASTING",
        valueLabel: value.time_wasting ? "Waste Time" : "Less Often",
        active: value.time_wasting,
        tip: "Slow down restarts and protect leads late in matches.",
        icon: <SvgStopwatch active={value.time_wasting} />,
        options: [
          { label: "Less Often", selected: !value.time_wasting, onSelect: () => { set("time_wasting", false); setOpenTile(null); } },
          {
            label: "Waste Time",
            selected: value.time_wasting,
            conflict: value.time_wasting ? null : teamOptionConflict(value, "time_wasting", true),
            onSelect: () => { set("time_wasting", true); setOpenTile(null); },
          },
        ],
      },
      {
        id: "set_pieces",
        title: "PLAY FOR SET PIECES",
        valueLabel: value.advanced.play_for_set_pieces ? "Play for Set Pieces" : "Keep Ball in Play",
        active: value.advanced.play_for_set_pieces,
        tip: "Actively look to win corners and free kicks in the final third.",
        icon: <SvgSetPiece active={value.advanced.play_for_set_pieces} />,
        options: [
          { label: "Keep Ball in Play", selected: !value.advanced.play_for_set_pieces, onSelect: () => { setAdv("play_for_set_pieces", false); setOpenTile(null); } },
          { label: "Play for Set Pieces", selected: value.advanced.play_for_set_pieces, onSelect: () => { setAdv("play_for_set_pieces", true); setOpenTile(null); } },
        ],
      },
      {
        id: "work_into_box",
        title: "WORK BALL INTO BOX",
        valueLabel: value.patience === "work_into_box" ? "Work Ball Into Box" : "Standard",
        active: value.patience === "work_into_box",
        tip: "Be patient in the final third and work clear openings into the penalty area. Conflicts with Shoot on Sight and Hit Early Crosses.",
        icon: <SvgPatience mode={value.patience} />,
        options: [
          {
            label: "Standard",
            selected: value.patience !== "work_into_box",
            onSelect: () => { set("patience", value.patience === "work_into_box" ? "standard" : value.patience); setOpenTile(null); },
          },
          {
            label: "Work Ball Into Box",
            selected: value.patience === "work_into_box",
            conflict: value.patience === "work_into_box" ? null : teamOptionConflict(value, "work_into_box", true),
            onSelect: () => { set("patience", "work_into_box"); setOpenTile(null); },
          },
        ],
      },
      {
        id: "early_crosses",
        title: "HIT EARLY CROSSES",
        valueLabel: value.patience === "early_crosses" ? "Hit Early Crosses" : "Standard",
        active: value.patience === "early_crosses",
        tip: "Whip crosses in early from deeper wide areas before the opposition defence sets. Conflicts with Work Ball Into Box and Look for Cutbacks.",
        icon: <SvgEarlyCross active={value.patience === "early_crosses"} />,
        options: [
          {
            label: "Standard",
            selected: value.patience !== "early_crosses",
            onSelect: () => { set("patience", value.patience === "early_crosses" ? "standard" : value.patience); setOpenTile(null); },
          },
          {
            label: "Hit Early Crosses",
            selected: value.patience === "early_crosses",
            conflict: value.patience === "early_crosses" ? null : teamOptionConflict(value, "early_crosses", true),
            onSelect: () => { set("patience", "early_crosses"); setOpenTile(null); },
          },
        ],
      },
      {
        id: "shots",
        title: "SHOTS FROM DISTANCE",
        valueLabel: value.shots === "more" ? "Shoot on Sight" : value.shots === "less" ? "Fewer Shots" : "Balanced",
        active: value.shots !== "standard",
        tip: "Encourage long shots (conflicts with Work Ball Into Box) or wait for high-xG chances.",
        icon: <SvgShots mode={value.shots} />,
        options: mkEnumOptions(
          "shots",
          value.shots,
          [
            { value: "less", label: "Fewer Shots" },
            { value: "standard", label: "Balanced" },
            { value: "more", label: "Shoot on Sight" },
          ],
          (v) => set("shots", v),
        ),
      },
      {
        id: "cross_style",
        title: "CROSSING STYLE",
        valueLabel: value.cross_style === "low" ? "Low Crosses" : value.cross_style === "whipped" ? "Whipped" : value.cross_style === "floated" ? "Floated" : "Mixed",
        active: value.cross_style !== "mixed",
        tip: "Delivery type into the penalty area.",
        icon: <SvgCrossing mode={value.cross_style} />,
        options: mkEnumOptions(
          "cross_style",
          value.cross_style,
          [
            { value: "mixed", label: "Mixed" },
            { value: "floated", label: "Floated Crosses" },
            { value: "whipped", label: "Whipped Crosses" },
            { value: "low", label: "Low Crosses" },
          ],
          (v) => set("cross_style", v),
        ),
      },
      {
        id: "dribbling",
        title: "DRIBBLING",
        valueLabel: value.dribbling === "more" ? "Run at Defence" : value.dribbling === "less" ? "Dribble Less" : "Balanced",
        active: value.dribbling !== "standard",
        tip: "Encourage ball-carrying or quick passing movement.",
        icon: <SvgDribbling mode={value.dribbling} />,
        options: mkEnumOptions(
          "dribbling",
          value.dribbling,
          [
            { value: "less", label: "Dribble Less" },
            { value: "standard", label: "Balanced" },
            { value: "more", label: "Run at Defence" },
          ],
          (v) => set("dribbling", v),
        ),
      },
      {
        id: "support_runs",
        title: "SUPPORTING RUNS",
        valueLabel: value.support_runs.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase()),
        active: value.support_runs !== "balanced",
        tip: "Full-back overlapping and underlapping support patterns.",
        icon: <SvgPitchMini highlight={value.support_runs === "balanced" ? "none" : "flanks"} />,
        options: mkEnumOptions(
          "support_runs",
          value.support_runs,
          [
            { value: "balanced", label: "Balanced" },
            { value: "overlap_left", label: "Overlap Left" },
            { value: "overlap_right", label: "Overlap Right" },
            { value: "overlap_both", label: "Overlap Both" },
            { value: "underlap_left", label: "Underlap Left" },
            { value: "underlap_right", label: "Underlap Right" },
            { value: "underlap_both", label: "Underlap Both" },
          ],
          (v) => set("support_runs", v),
        ),
      },
      {
        id: "focus",
        title: "PROGRESS THROUGH",
        valueLabel: value.focus === "mixed" ? "Balanced" : value.focus === "flanks" ? "Both Flanks" : value.focus.charAt(0).toUpperCase() + value.focus.slice(1),
        active: value.focus !== "mixed",
        tip: "Preferred pitch channels for progressing the ball.",
        icon: <SvgPitchMini highlight={value.focus === "mixed" ? "none" : value.focus} />,
        options: mkEnumOptions(
          "focus",
          value.focus,
          [
            { value: "mixed", label: "Balanced" },
            { value: "left", label: "Left Flank" },
            { value: "centre", label: "Middle" },
            { value: "right", label: "Right Flank" },
            { value: "flanks", label: "Both Flanks" },
          ],
          (v) => set("focus", v),
        ),
      },
      {
        id: "reception",
        title: "PASS RECEPTION",
        valueLabel: value.reception === "feet" ? "Into Feet" : value.reception === "space" ? "Pass Into Space" : "Balanced",
        active: value.reception !== "balanced",
        tip: "Play safe passes to feet or vertical balls into space ahead of runners.",
        icon: <SvgReception mode={value.reception} />,
        options: mkEnumOptions(
          "reception",
          value.reception,
          [
            { value: "balanced", label: "Balanced" },
            { value: "feet", label: "Into Feet" },
            { value: "space", label: "Pass Into Space" },
          ],
          (v) => set("reception", v),
        ),
      },
      {
        id: "build_up",
        title: "BUILD-UP STRATEGY",
        valueLabel: value.build_up === "play_through" ? "Play Through Press" : value.build_up === "bypass" ? "Bypass Press" : "Balanced",
        active: value.build_up !== "balanced",
        tip: "How defenders and midfielders handle opposition pressing.",
        icon: <SvgBuildUp mode={value.build_up} />,
        options: mkEnumOptions(
          "build_up",
          value.build_up,
          [
            { value: "balanced", label: "Balanced" },
            { value: "play_through", label: "Play Through Press" },
            { value: "bypass", label: "Bypass Press" },
          ],
          (v) => set("build_up", v),
        ),
      },
      {
        id: "own_box",
        title: "IN YOUR OWN BOX",
        valueLabel: value.advanced.own_box === "play_out" ? "Play It Out" : value.advanced.own_box === "clear" ? "Clear It" : "Players Decide",
        active: (value.advanced.own_box ?? "balanced") !== "balanced",
        tip: "Keep passing out of your own box, or get it clear when there is any danger. Defenders with little composure clear more whatever you choose.",
        icon: <SvgBuildUp mode={value.advanced.own_box === "play_out" ? "play_through" : value.advanced.own_box === "clear" ? "bypass" : "balanced"} />,
        options: mkEnumOptions(
          "own_box",
          value.advanced.own_box ?? "balanced",
          [
            { value: "balanced", label: "Players Decide" },
            { value: "play_out", label: "Play It Out" },
            { value: "clear", label: "Clear It" },
          ],
          (v) => setAdv("own_box", v),
        ),
      },
    ];
  } else if (phase === "transition") {
    tiles = [
      {
        id: "on_win",
        title: "ATTACKING TRANSITION",
        valueLabel: value.on_win === "counter" ? "Counter-Attack" : value.on_win === "hold_shape" ? "Hold Shape" : "Balanced",
        active: value.on_win !== "balanced",
        tip: "Immediate reaction when winning the ball.",
        icon: <SvgTransitionAtt mode={value.on_win} />,
        options: mkEnumOptions(
          "on_win",
          value.on_win,
          [
            { value: "counter", label: "Counter-Attack" },
            { value: "balanced", label: "Balanced" },
            { value: "hold_shape", label: "Hold Shape" },
          ],
          (v) => set("on_win", v),
        ),
      },
      {
        id: "on_loss",
        title: "DEFENSIVE TRANSITION",
        valueLabel: value.on_loss === "counter_press" ? "Counter-Press" : value.on_loss === "regroup" ? "Regroup" : "Balanced",
        active: value.on_loss !== "balanced",
        tip: "Immediate reaction upon losing possession.",
        icon: <SvgDefTransition mode={value.on_loss} />,
        options: mkEnumOptions(
          "on_loss",
          value.on_loss,
          [
            { value: "counter_press", label: "Counter-Press" },
            { value: "balanced", label: "Balanced" },
            { value: "regroup", label: "Regroup" },
          ],
          (v) => set("on_loss", v),
        ),
      },
      {
        id: "distribution",
        title: "GOAL KICKS",
        valueLabel: value.distribution.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase()),
        active: value.distribution !== "mixed",
        tip: "How the goalkeeper distributes goal kicks.",
        icon: <SvgGoalKicks mode={value.distribution} />,
        options: mkEnumOptions(
          "distribution",
          value.distribution,
          [
            { value: "mixed", label: "Mixed" },
            { value: "short", label: "Short" },
            { value: "long", label: "Long" },
            { value: "quick_throw", label: "Quick Throws" },
            { value: "target_man", label: "To Target Man" },
          ],
          (v) => set("distribution", v),
        ),
      },
      {
        id: "gk_speed",
        title: "GK DISTRIBUTION (SPEED)",
        valueLabel: value.gk_speed === "quickly" ? "Distribute Quickly" : value.gk_speed === "slow_down" ? "Slow Pace Down" : "Standard",
        active: value.gk_speed !== "balanced",
        tip: "Restart speed after goalkeeper claims.",
        icon: <SvgGkSpeed mode={value.gk_speed} />,
        options: mkEnumOptions(
          "gk_speed",
          value.gk_speed,
          [
            { value: "slow_down", label: "Slow Pace Down" },
            { value: "balanced", label: "Standard" },
            { value: "quickly", label: "Distribute Quickly" },
          ],
          (v) => set("gk_speed", v),
        ),
      },
      {
        id: "gk_target",
        title: "GK DISTRIBUTION",
        valueLabel: value.gk_target.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase()),
        active: value.gk_target !== "any",
        tip: "Primary target for goalkeeper passes.",
        icon: <SvgPitchMini highlight={value.gk_target === "any" ? "none" : "centre"} />,
        options: mkEnumOptions(
          "gk_target",
          value.gk_target,
          [
            { value: "any", label: "Anyone" },
            { value: "centre_backs", label: "Centre-Backs" },
            { value: "full_backs", label: "Full-Backs" },
            { value: "playmaker", label: "Playmaker" },
            { value: "flanks", label: "Flanks" },
            { value: "target_forward", label: "Target Forward" },
            { value: "over_defence", label: "Over Defence" },
          ],
          (v) => set("gk_target", v),
        ),
      },
    ];
  } else {
    const engLabels: [string, string, string, string, string] = ["Very Low Block", "Low Block", "Mid Block", "High Press", "Very High"];
    const linLabels: [string, string, string, string, string] = ["Much Deeper", "Lower", "Standard", "Higher", "Much Higher"];
    const prsLabels: [string, string, string, string, string] = ["Rarely", "Less Often", "Standard", "More Often", "Relentless"];

    tiles = [
      {
        id: "engagement",
        title: "LINE OF ENGAGEMENT",
        valueLabel: stepLabel(value.engagement, engLabels),
        active: value.engagement < 42 || value.engagement > 58,
        tip: "Where your forwards begin engaging opposition build-up.",
        icon: <SvgEngagement level={value.engagement} />,
        options: mkStepOptions("engagement", value.engagement, engLabels, (v) => set("engagement", v)),
      },
      {
        id: "line_height",
        title: "DEFENSIVE LINE",
        valueLabel: stepLabel(value.line_height, linLabels),
        active: value.line_height < 42 || value.line_height > 58,
        tip: "Height of the back line out of possession.",
        icon: <SvgDefLine level={value.line_height} />,
        options: mkStepOptions("line_height", value.line_height, linLabels, (v) => set("line_height", v)),
      },
      {
        id: "line_behaviour",
        title: "DEFENSIVE LINE BEHAVIOUR",
        valueLabel: value.line_behaviour === "drop_off" ? "Drop Off More" : value.line_behaviour === "step_up" ? "Step Up More" : "Balanced",
        active: value.line_behaviour !== "balanced",
        tip: "Whether defenders drop off runners or step up for offside.",
        icon: <SvgLineBehaviour mode={value.line_behaviour} />,
        options: mkEnumOptions(
          "line_behaviour",
          value.line_behaviour,
          [
            { value: "drop_off", label: "Drop Off More" },
            { value: "balanced", label: "Balanced" },
            { value: "step_up", label: "Step Up More" },
          ],
          (v) => set("line_behaviour", v),
        ),
      },
      {
        id: "pressing",
        title: "TRIGGER PRESS",
        valueLabel: stepLabel(value.pressing, prsLabels),
        active: value.pressing < 42 || value.pressing > 58,
        tip: "Frequency and intensity of closing down ball carriers.",
        icon: <SvgTriggerPress level={value.pressing} />,
        options: mkStepOptions("pressing", value.pressing, prsLabels, (v) => set("pressing", v)),
      },
      {
        id: "on_loss",
        title: "DEFENSIVE TRANSITION",
        valueLabel: value.on_loss === "counter_press" ? "Counter-Press" : value.on_loss === "regroup" ? "Regroup" : "Standard",
        active: value.on_loss !== "balanced",
        tip: "Immediate pressing or regrouping when possession is lost.",
        icon: <SvgDefTransition mode={value.on_loss} />,
        options: mkEnumOptions(
          "on_loss",
          value.on_loss,
          [
            { value: "counter_press", label: "Counter-Press" },
            { value: "balanced", label: "Standard" },
            { value: "regroup", label: "Regroup" },
          ],
          (v) => set("on_loss", v),
        ),
      },
      {
        id: "tackling",
        title: "TACKLING",
        valueLabel: value.tackling === "get_stuck_in" ? "Get Stuck In" : value.tackling === "stay_on_feet" ? "Stay on Feet" : "Standard",
        active: value.tackling !== "normal",
        tip: "Tackling aggressiveness in duels.",
        icon: <SvgTackling mode={value.tackling} />,
        options: mkEnumOptions(
          "tackling",
          value.tackling,
          [
            { value: "stay_on_feet", label: "Stay on Feet" },
            { value: "normal", label: "Standard" },
            { value: "get_stuck_in", label: "Get Stuck In" },
          ],
          (v) => set("tackling", v),
        ),
      },
      {
        id: "prevent_short_gk",
        title: "SHORT GOALKEEPER DIST.",
        valueLabel: value.prevent_short_gk ? "Prevent Short" : "No",
        active: value.prevent_short_gk,
        tip: "Mark defenders high up to deny short goalkeeper build-up.",
        icon: <SvgShortGk active={value.prevent_short_gk} />,
        options: [
          { label: "No", selected: !value.prevent_short_gk, onSelect: () => { set("prevent_short_gk", false); setOpenTile(null); } },
          {
            label: "Prevent Short",
            selected: value.prevent_short_gk,
            conflict: value.prevent_short_gk ? null : teamOptionConflict(value, "prevent_short_gk", true),
            onSelect: () => { set("prevent_short_gk", true); setOpenTile(null); },
          },
        ],
      },
      {
        id: "trap",
        title: "PRESSING TRAP",
        valueLabel: value.trap === "inside" ? "Trap Inside" : value.trap === "outside" ? "Trap Outside" : "Balanced",
        active: value.trap !== "none",
        tip: "Force opposition play into crowded central zones or towards the touchline.",
        icon: <SvgPitchMini highlight={value.trap === "inside" ? "centre" : value.trap === "outside" ? "flanks" : "none"} />,
        options: mkEnumOptions(
          "trap",
          value.trap,
          [
            { value: "none", label: "Balanced" },
            { value: "inside", label: "Trap Inside" },
            { value: "outside", label: "Trap Outside" },
          ],
          (v) => set("trap", v),
        ),
      },
      {
        id: "cross_engagement",
        title: "CROSS ENGAGEMENT",
        valueLabel: value.cross_engagement === "stop" ? "Stop Crosses" : value.cross_engagement === "invite" ? "Invite Crosses" : "Balanced",
        active: value.cross_engagement !== "balanced",
        tip: "Close down wide crossers tightly or defend the box.",
        icon: <SvgCrossEngage mode={value.cross_engagement} />,
        options: mkEnumOptions(
          "cross_engagement",
          value.cross_engagement,
          [
            { value: "stop", label: "Stop Crosses" },
            { value: "balanced", label: "Balanced" },
            { value: "invite", label: "Invite Crosses" },
          ],
          (v) => set("cross_engagement", v),
        ),
      },
    ];
  }

  return (
    <div className={`v3-tac-wrap ${compact ? "is-compact" : ""}`}>
      <div className="v3-tac-header">
        <div className="v3-tac-title-row">
          {onBackToPitch && (
            <button type="button" className="v3t-back-pitch-btn" onClick={onBackToPitch}>
              ← Pitch
            </button>
          )}
          <strong>Instructions</strong>
          <span className="muted">{phaseTitle}</span>
          {toast && <span className="v3-tac-toast">{toast}</span>}
          {phase === "in" && !compact && (
            <label className="v3-mentality-inline">
              <span className="muted small">Mentality</span>
              <select
                value={mentalityName(value.mentality)}
                disabled={disabled}
                onChange={(e) => {
                  const found = MENTALITIES.find(([m]) => m === e.target.value);
                  if (found) set("mentality", found[1]);
                }}
              >
                {MENTALITIES.map(([name]) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>

        <div className="v3-scale-seg v3-seg-two" role="tablist" aria-label="Instruction view mode">
          <button type="button" className={viewMode === "cards" ? "active" : ""} onClick={() => setViewMode("cards")}>
            Visual Tiles
          </button>
          <button type="button" className={viewMode === "detailed" ? "active" : ""} onClick={() => setViewMode("detailed")}>
            Detailed Controls
          </button>
        </div>
      </div>

      {phaseWarnings.length > 0 && (
        <div className="v3-tac-warnings">
          {phaseWarnings.map((w) => (
            <span key={w.id} className="v3-tac-warn-pill">
              ⚠ {w.text}
            </span>
          ))}
        </div>
      )}

      {viewMode === "detailed" ? (
        <div className={compact ? "v3-tac-detailed-scroll" : undefined}>
          <TeamInstructions value={value} phase={phase} disabled={disabled} onChange={commitChange} />
        </div>
      ) : (
        <div className={`v3-instr-grid ${phase === "transition" ? "is-transition-grid" : ""}`}>
          {tiles.map((tile, idx) => {
            const isOpen = openTile === tile.id;
            const isFeatured = phase === "transition" && idx < 2;
            return (
              <div
                key={tile.id}
                className={`v3-instr-tile ${tile.active ? "is-active" : ""} ${isOpen ? "is-open" : ""} ${isFeatured ? "is-featured" : ""}`}
                data-tip={tile.tip}
              >
                <button
                  type="button"
                  className="v3-instr-tile-btn"
                  disabled={disabled}
                  onClick={() => setOpenTile(isOpen ? null : tile.id)}
                  aria-expanded={isOpen}
                >
                  <span className="v3-instr-kicker">{tile.title}</span>
                  <div className="v3-instr-art">{tile.icon}</div>
                  <span className="v3-instr-val">{tile.valueLabel}</span>
                </button>
                {isOpen && !disabled && (
                  <div className="v3-instr-popover" role="menu">
                    {tile.options.map((opt) => (
                      <button
                        key={opt.label}
                        type="button"
                        role="menuitem"
                        className={`${opt.selected ? "selected" : ""} ${opt.conflict ? "is-conflict" : ""}`.trim()}
                        data-tip={opt.conflict ? `Conflicting · ${opt.conflict} on click` : undefined}
                        onClick={opt.onSelect}
                      >
                        <span>{opt.label}</span>
                        {opt.conflict && <span className="v3-instr-conflict-tag">{opt.conflict}</span>}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
