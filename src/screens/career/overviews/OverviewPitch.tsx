import { useMemo } from "react";
import Kit from "../../../components/Kit";
import type { Id, KitView, SquadRow, TacticView } from "../../../types";
import { gkKitColours, jerseyNumberInk, layoutOverviewPitchSlots } from "./pitchLayout";

function surname(name: string): string {
  const parts = name.trim().split(/\s+/);
  return parts.length > 1 ? parts[parts.length - 1] : name;
}

export interface OverviewPitchProps {
  formation: string;
  kit: KitView;
  slots: TacticView["slots"];
  lineup: (Id | null)[];
  squadById: Map<Id, SquadRow>;
  onPlayer: (id: Id) => void;
  onEmptySlot: () => void;
}

/**
 * Broadcast-grade horizontal tactical pitch for Team Overview.
 * Renders proper left-to-right pitch markings (vertical halfway line,
 * centre circle, penalty boxes, arcs, corner flags) and club-kit jersey markers.
 */
export default function OverviewPitch({
  formation,
  kit,
  slots,
  lineup,
  squadById,
  onPlayer,
  onEmptySlot,
}: OverviewPitchProps) {
  const laid = useMemo(() => layoutOverviewPitchSlots(slots), [slots]);
  const gkColours = useMemo(() => gkKitColours(kit.primary), [kit.primary]);
  const outfieldInk = useMemo(() => jerseyNumberInk(kit.primary), [kit.primary]);
  const gkInk = useMemo(() => jerseyNumberInk(gkColours.primary), [gkColours.primary]);

  return (
    <div className="v4-ov-pitch" aria-label={`Formation ${formation}`}>
      <svg
        className="v4-ov-pitch-svg"
        viewBox="0 0 640 400"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <defs>
          <radialGradient id="v4-pitch-glow" cx="50%" cy="46%" r="65%">
            <stop offset="0%" stopColor="rgba(52, 211, 153, 0.14)" />
            <stop offset="100%" stopColor="rgba(4, 17, 14, 0.42)" />
          </radialGradient>
        </defs>

        {/* Subtle alternating mowed turf stripes */}
        {Array.from({ length: 10 }).map((_, i) => (
          <rect
            key={i}
            x={i * 64}
            y={0}
            width={64}
            height={400}
            fill={i % 2 === 0 ? "rgba(16, 185, 129, 0.14)" : "rgba(5, 122, 85, 0.08)"}
          />
        ))}
        <rect x="0" y="0" width="640" height="400" fill="url(#v4-pitch-glow)" />

        {/* Pitch chalk markings */}
        <g
          fill="none"
          stroke="rgba(255, 255, 255, 0.28)"
          strokeWidth="1.6"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          {/* Outer boundary */}
          <rect x="24" y="18" width="592" height="364" rx="2" />

          {/* Halfway line & centre circle */}
          <line x1="320" y1="18" x2="320" y2="382" />
          <circle cx="320" cy="200" r="52" />
          <circle cx="320" cy="200" r="2.8" fill="rgba(255, 255, 255, 0.42)" stroke="none" />

          {/* Left goal & penalty areas (defending) */}
          <rect x="13" y="172" width="11" height="56" stroke="rgba(255, 255, 255, 0.22)" />
          <rect x="24" y="96" width="92" height="208" />
          <rect x="24" y="152" width="34" height="96" />
          <circle cx="88" cy="200" r="2.4" fill="rgba(255, 255, 255, 0.42)" stroke="none" />
          <path d="M 116 156 A 52 52 0 0 1 116 244" />

          {/* Right goal & penalty areas (attacking) */}
          <rect x="616" y="172" width="11" height="56" stroke="rgba(255, 255, 255, 0.22)" />
          <rect x="524" y="96" width="92" height="208" />
          <rect x="582" y="152" width="34" height="96" />
          <circle cx="552" cy="200" r="2.4" fill="rgba(255, 255, 255, 0.42)" stroke="none" />
          <path d="M 524 156 A 52 52 0 0 0 524 244" />

          {/* Corner arcs */}
          <path d="M 24 29 A 11 11 0 0 0 35 18" />
          <path d="M 605 18 A 11 11 0 0 0 616 29" />
          <path d="M 35 382 A 11 11 0 0 0 24 371" />
          <path d="M 616 371 A 11 11 0 0 0 605 382" />
        </g>
      </svg>

      <span className="v4-ov-pitch-dir" aria-hidden="true">
        ATTACK →
      </span>

      {slots.map((slot, idx) => {
        const pos = laid[idx];
        const pid = lineup[idx] ?? null;
        const p = pid !== null ? squadById.get(pid) : null;
        const primary = pos.isGk ? gkColours.primary : kit.primary;
        const secondary = pos.isGk ? gkColours.secondary : kit.secondary;
        const pattern = pos.isGk ? "plain" : kit.pattern;
        const details = pos.isGk ? undefined : kit.details;
        const ink = pos.isGk ? gkInk : outfieldInk;
        const shirtText = p?.number != null ? String(p.number) : slot.position;

        const isInjured = (p?.injury_days ?? 0) > 0;
        const isSuspended = (p?.suspended ?? 0) > 0;
        const isTired = p != null && !isInjured && p.condition < 0.72;
        const statusTone = isInjured ? "bad" : isSuspended || isTired ? "warn" : null;
        const statusTitle = isInjured
          ? `Injured (${p!.injury_days}d)`
          : isSuspended
            ? "Suspended"
            : isTired
              ? `Low condition (${Math.round(p!.condition * 100)}%)`
              : p
                ? `Condition ${Math.round(p.condition * 100)}%`
                : "Open slot";

        return (
          <button
            key={`${slot.position}-${idx}`}
            type="button"
            className={`v4-ov-pitch-node ${p ? "" : "is-empty"} ${pos.isGk ? "is-gk" : ""}`}
            style={{ left: `${pos.leftPct}%`, top: `${pos.topPct}%` }}
            onClick={() => (p ? onPlayer(p.id) : onEmptySlot())}
            title={p ? `${p.name} · ${slot.position} · ${statusTitle}` : `${slot.position} · Open slot`}
          >
            <span className="v4-ov-pitch-kit">
              <Kit primary={primary} secondary={secondary} pattern={pattern} details={details} size={30} />
              <em className="v4-ov-pitch-num" style={{ color: ink }}>
                {shirtText}
              </em>
              {statusTone && <i className={`v4-ov-pitch-flag tone-${statusTone}`} aria-label={statusTitle} />}
            </span>
            <span className="v4-ov-pitch-tag">
              <b className="v4-ov-pitch-pos">{slot.position}</b>
              <span className="v4-ov-pitch-name">{p ? surname(p.name) : "Open"}</span>
            </span>
          </button>
        );
      })}
    </div>
  );
}
