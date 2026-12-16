import { useMemo, useState } from "react";
import {
  ASTON_VILLA_OPPONENT,
  AVAILABLE_PLAYER_INSTRUCTIONS,
  ROLES,
  computeRoleSuitability,
  type Duty,
  type FormationId,
  type PlayerRecord,
  type SynergyLink,
  type TacticalPhase,
  type TacticalSlot,
  type TacticSlotSnapshot,
  type ZoneCell,
} from "./tacticsPreviewData";

interface TacticsPitchCanvasProps {
  tactic: TacticSlotSnapshot;
  compareSlot: TacticSlotSnapshot | null;
  squad: PlayerRecord[];
  phase: TacticalPhase;
  selectedSlotIndex: number | null;
  hoveredSlotIndex: number | null;
  synergies: SynergyLink[];
  zones: ZoneCell[];
  showZones: boolean;
  showOpponent: boolean;
  showCompare: boolean;
  showMoves: boolean;
  showLinks: boolean;
  fluidity: string;
  onChangePhase: (phase: TacticalPhase) => void;
  onChangeFormation: (formation: FormationId) => void;
  onToggleZones: () => void;
  onToggleOpponent: () => void;
  onToggleCompare: () => void;
  onToggleMoves: () => void;
  onToggleLinks: () => void;
  onSelectSlot: (slotIndex: number | null) => void;
  onHoverSlot: (slotIndex: number | null) => void;
  onUpdateSlotRole: (slotIndex: number, roleId: string, duty: Duty) => void;
  onTogglePlayerInstruction: (slotIndex: number, instruction: string) => void;
  onDropPlayerOnSlot: (slotIndex: number, playerId: string) => void;
}

function JerseySvg({
  number,
  isGk,
  tier,
}: {
  number: number | string;
  isGk: boolean;
  tier: "natural" | "accomplished" | "makeshift" | "mismatch";
}) {
  const fill = isGk ? "#eab308" : "#1d4ed8";
  const sleeve = isGk ? "#ca8a04" : "#1e40af";
  const stroke =
    tier === "mismatch"
      ? "#f87171"
      : tier === "makeshift"
        ? "#fbbf24"
        : isGk
          ? "#fef08a"
          : "#93c5fd";
  const numColor = isGk ? "#18181b" : "#ffffff";

  return (
    <svg className="tp-jersey" viewBox="0 0 44 38" aria-hidden="true">
      <path
        d="M12 4 L17 2 C19 6 25 6 27 2 L32 4 L41 11 L37 19 L32 16 L32 35 L12 35 L12 16 L7 19 L3 11 Z"
        fill={fill}
        stroke={stroke}
        strokeWidth="1.6"
        strokeLinejoin="round"
      />
      <path d="M12 4 L3 11 L7 19 L12 16 Z" fill={sleeve} opacity="0.55" />
      <path d="M32 4 L41 11 L37 19 L32 16 Z" fill={sleeve} opacity="0.55" />
      <text
        x="22"
        y="24"
        textAnchor="middle"
        fill={numColor}
        fontSize="13.5"
        fontWeight="800"
        fontFamily="JetBrains Mono, monospace"
      >
        {number}
      </text>
    </svg>
  );
}

function FitArc({
  score,
  tier,
}: {
  score: number;
  tier: "natural" | "accomplished" | "makeshift" | "mismatch";
}) {
  const r = 7;
  const circ = 2 * Math.PI * r;
  const dash = (score / 100) * circ;
  const color =
    tier === "natural"
      ? "#34d399"
      : tier === "accomplished"
        ? "#60a5fa"
        : tier === "makeshift"
          ? "#fbbf24"
          : "#f87171";

  return (
    <svg className="tp-fit-ring" viewBox="0 0 18 18" aria-hidden="true">
      <circle cx="9" cy="9" r={r} fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth="2.4" />
      <circle
        cx="9"
        cy="9"
        r={r}
        fill="none"
        stroke={color}
        strokeWidth="2.4"
        strokeDasharray={`${dash} ${circ}`}
        strokeLinecap="round"
        transform="rotate(-90 9 9)"
      />
    </svg>
  );
}

export default function TacticsPitchCanvas({
  tactic,
  compareSlot,
  squad,
  phase,
  selectedSlotIndex,
  hoveredSlotIndex,
  synergies,
  zones,
  showZones,
  showOpponent,
  showCompare,
  showMoves,
  showLinks,
  fluidity,
  onChangePhase,
  onChangeFormation,
  onToggleZones,
  onToggleOpponent,
  onToggleCompare,
  onToggleMoves,
  onToggleLinks,
  onSelectSlot,
  onHoverSlot,
  onUpdateSlotRole,
  onTogglePlayerInstruction,
  onDropPlayerOnSlot,
}: TacticsPitchCanvasProps) {
  const [dragOverSlot, setDragOverSlot] = useState<number | null>(null);
  const [activeSynergyId, setActiveSynergyId] = useState<string | null>(null);
  const [activeZoneId, setActiveZoneId] = useState<string | null>(null);

  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);

  const getSlotCoords = (s: TacticalSlot, p: TacticalPhase) => {
    if (p === "oop") return s.oop;
    if (p === "transition") {
      // Midpoint between IP and OOP with slight forward spring for attackers
      return {
        x: Math.round((s.ip.x + s.oop.x) / 2),
        y: Math.round((s.ip.y + s.oop.y) / 2),
      };
    }
    return s.ip;
  };

  const selectedSlot =
    selectedSlotIndex !== null ? tactic.slots[selectedSlotIndex] ?? null : null;
  const selectedPlayer =
    selectedSlot?.playerId ? byId.get(selectedSlot.playerId) ?? null : null;

  const activeSynergy = synergies.find((l) => l.id === activeSynergyId) ?? null;
  const activeZone = zones.find((z) => z.id === activeZoneId) ?? null;

  const compatibleRoles = useMemo(() => {
    if (!selectedSlot) return [];
    return Object.values(ROLES).filter((r) =>
      r.compatiblePositions.includes(selectedSlot.basePosition),
    );
  }, [selectedSlot]);

  return (
    <section className="tp-pitch-stage" aria-label="Interactive tactical board">
      {/* Unified Phase Switcher + Formation + Tactical Overlays */}
      <div className="tp-pitch-toolbar">
        <div className="tp-phase-tabs" role="tablist" aria-label="Tactical phase">
          {(
            [
              ["ip", "In Possession"],
              ["oop", "Out of Possession"],
              ["transition", "In Transition"],
            ] as [TacticalPhase, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={phase === id}
              className={`tp-phase-tab ${phase === id ? "is-active" : ""}`}
              onClick={() => onChangePhase(id)}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="tp-pitch-tools">
          <label className="tp-inline-select">
            <span className="tp-inline-label">Shape</span>
            <select
              aria-label="Formation"
              value={tactic.formation}
              onChange={(e) => onChangeFormation(e.target.value as FormationId)}
            >
              <option value="3-5-2">3-5-2</option>
              <option value="4-2-3-1">4-2-3-1</option>
              <option value="4-3-3">4-3-3</option>
              <option value="3-4-2-1">3-4-2-1</option>
            </select>
          </label>

          <button
            type="button"
            className={`tp-overlay-btn ${showZones ? "is-active" : ""}`}
            aria-pressed={showZones}
            onClick={onToggleZones}
          >
            Zones
          </button>

          <button
            type="button"
            className={`tp-overlay-btn ${showOpponent ? "is-active" : ""}`}
            aria-pressed={showOpponent}
            onClick={onToggleOpponent}
          >
            vs Villa
          </button>

          {compareSlot && (
            <button
              type="button"
              className={`tp-overlay-btn ${showCompare ? "is-active" : ""}`}
              aria-pressed={showCompare}
              onClick={onToggleCompare}
            >
              Slot {compareSlot.id}
            </button>
          )}
        </div>
      </div>

      {/* Pitch Canvas Surface */}
      <div
        className="tp-pitch-canvas"
        data-testid="tactics-pitch-board"
        data-phase={phase}
        onClick={(e) => {
          if (e.target === e.currentTarget) {
            onSelectSlot(null);
            setActiveSynergyId(null);
            setActiveZoneId(null);
          }
        }}
      >
        {/* Crisp SVG Pitch Geometry, Mowed Stripes, Vectors & Synergy Lines */}
        <svg className="tp-pitch-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
          <defs>
            <linearGradient id="tp-grass-grad" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="#14502c" />
              <stop offset="50%" stopColor="#175c33" />
              <stop offset="100%" stopColor="#124727" />
            </linearGradient>
            <marker id="tp-arrow-move" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="4.5" markerHeight="4.5" orient="auto">
              <path d="M 0 1.5 L 8 5 L 0 8.5 z" fill="rgba(212, 255, 0, 0.78)" />
            </marker>
            <marker id="tp-arrow-opp" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="4" markerHeight="4" orient="auto">
              <path d="M 0 1.5 L 8 5 L 0 8.5 z" fill="rgba(244, 63, 94, 0.75)" />
            </marker>
          </defs>

          <rect x="0" y="0" width="100" height="100" fill="url(#tp-grass-grad)" />

          {/* Mowed pitch bands */}
          {[0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map((i) => (
            <rect
              key={i}
              x="0"
              y={i * 10}
              width="100"
              height="10"
              fill={i % 2 === 0 ? "rgba(255,255,255,0.025)" : "rgba(0,0,0,0.04)"}
            />
          ))}

          {/* Pitch Markings */}
          <g stroke="rgba(255,255,255,0.28)" strokeWidth="0.35" fill="none">
            <rect x="3" y="3" width="94" height="94" />
            <line x1="3" y1="50" x2="97" y2="50" />
            <circle cx="50" cy="50" r="10.5" />
            <circle cx="50" cy="50" r="0.6" fill="rgba(255,255,255,0.4)" />
            {/* Opponent Penalty Box (Top) */}
            <rect x="24" y="3" width="52" height="15" />
            <rect x="37" y="3" width="26" height="5.5" />
            <path d="M 41 18 A 9 7 0 0 0 59 18" />
            {/* Own Penalty Box (Bottom) */}
            <rect x="24" y="82" width="52" height="15" />
            <rect x="37" y="91.5" width="26" height="5.5" />
            <path d="M 41 82 A 9 7 0 0 1 59 82" />
          </g>

          {/* Defensive Line & Engagement Line Indicators (OOP) */}
          {phase === "oop" && (
            <g>
              <line
                x1="4"
                x2="96"
                y1={84 - tactic.instructions.defensiveLine * 3}
                y2={84 - tactic.instructions.defensiveLine * 3}
                stroke="rgba(96, 165, 250, 0.55)"
                strokeWidth="0.45"
                strokeDasharray="1.8 1.4"
              />
              <line
                x1="4"
                x2="96"
                y1={46 - tactic.instructions.lineOfEngagement * 4.5}
                y2={46 - tactic.instructions.lineOfEngagement * 4.5}
                stroke="rgba(251, 191, 36, 0.55)"
                strokeWidth="0.45"
                strokeDasharray="1.8 1.4"
              />
            </g>
          )}

          {/* Phase Morph / Role Movement Arrows */}
          {showMoves &&
            tactic.slots.map((s) => {
              const role = ROLES[s.roleId];
              const cur = getSlotCoords(s, phase);
              const origin = phase === "oop" ? s.ip : s.oop;
              const target =
                phase === "oop"
                  ? cur
                  : {
                      x: Math.max(8, Math.min(92, cur.x + (role?.movementDelta.dx ?? 0))),
                      y: Math.max(8, Math.min(92, cur.y + (role?.movementDelta.dy ?? 0))),
                    };

              const startX = phase === "oop" ? origin.x : cur.x;
              const startY = phase === "oop" ? origin.y : cur.y;
              const endX = phase === "oop" ? cur.x : target.x;
              const endY = phase === "oop" ? cur.y : target.y;
              const dist = Math.hypot(endX - startX, endY - startY);
              if (dist < 2.2) return null;

              return (
                <g key={`move-${s.slotIndex}`}>
                  {phase === "oop" && (
                    <circle
                      cx={origin.x}
                      cy={origin.y}
                      r="1.35"
                      fill="none"
                      stroke="rgba(212,255,0,0.45)"
                      strokeWidth="0.35"
                      strokeDasharray="0.9 0.7"
                    />
                  )}
                  <line
                    x1={startX}
                    y1={startY}
                    x2={endX}
                    y2={endY}
                    stroke="rgba(212, 255, 0, 0.65)"
                    strokeWidth="0.5"
                    strokeDasharray="1.5 1.1"
                    markerEnd="url(#tp-arrow-move)"
                  />
                </g>
              );
            })}

          {/* Synergy Partnership Curved Lines */}
          {showLinks &&
            synergies.map((link) => {
              const a = tactic.slots[link.fromSlot];
              const b = tactic.slots[link.toSlot];
              if (!a || !b) return null;
              const pa = getSlotCoords(a, phase);
              const pb = getSlotCoords(b, phase);
              const mx = (pa.x + pb.x) / 2;
              const my = (pa.y + pb.y) / 2 - 4.5;
              const stroke =
                link.strength === "strong"
                  ? "rgba(74, 222, 128, 0.85)"
                  : link.strength === "strained"
                    ? "rgba(248, 113, 113, 0.8)"
                    : "rgba(250, 204, 21, 0.72)";
              return (
                <path
                  key={link.id}
                  d={`M ${pa.x} ${pa.y} Q ${mx} ${my} ${pb.x} ${pb.y}`}
                  fill="none"
                  stroke={stroke}
                  strokeWidth={activeSynergyId === link.id ? "0.95" : "0.6"}
                  strokeDasharray={link.strength === "strained" ? "1.6 1.2" : undefined}
                />
              );
            })}

          {/* Aston Villa Key Threat Run Arrows */}
          {showOpponent && (
            <g>
              <line
                x1="50"
                y1="69"
                x2="65"
                y2="77"
                stroke="rgba(244, 63, 94, 0.7)"
                strokeWidth="0.55"
                strokeDasharray="1.4 1"
                markerEnd="url(#tp-arrow-opp)"
              />
              <line
                x1="20"
                y1="57"
                x2="16"
                y2="68"
                stroke="rgba(244, 63, 94, 0.7)"
                strokeWidth="0.55"
                strokeDasharray="1.4 1"
                markerEnd="url(#tp-arrow-opp)"
              />
            </g>
          )}
        </svg>

        {/* Live 3x3 Zone Coverage Overlay */}
        {showZones && (
          <div className="tp-zone-grid" role="region" aria-label="Pitch zone coverage analysis">
            {zones.map((z) => (
              <button
                key={z.id}
                type="button"
                className={`tp-zone-cell is-${z.status} ${activeZoneId === z.id ? "is-focused" : ""}`}
                aria-label={`${z.label}: ${z.status} (${z.score}%)`}
                onClick={() => setActiveZoneId((cur) => (cur === z.id ? null : z.id))}
              >
                <span className="tp-zone-score tp-mono">{z.score}%</span>
                <span className="tp-zone-tag">
                  {z.status === "strong" ? "Solid" : z.status === "contested" ? "Contested" : "Exposed"}
                </span>
              </button>
            ))}
          </div>
        )}

        {/* Compare Slot 2 Ghost Positions */}
        {showCompare &&
          compareSlot &&
          compareSlot.slots.map((gs) => {
            const gpos = getSlotCoords(gs, phase);
            return (
              <div
                key={`ghost-${gs.slotIndex}`}
                className="tp-ghost-marker"
                style={{ left: `${gpos.x}%`, top: `${gpos.y}%` }}
                aria-hidden="true"
              >
                <span>{gs.label}</span>
              </div>
            );
          })}

        {/* Aston Villa 4-2-3-1 Opponent Ghost Markers */}
        {showOpponent &&
          ASTON_VILLA_OPPONENT.players.map((op) => (
            <div
              key={`opp-${op.number}`}
              className={`tp-opp-marker ${op.threat ? "is-threat" : ""}`}
              style={{ left: `${op.x}%`, top: `${op.y}%` }}
              title={op.threat ? `${op.name} (${op.pos}) — ${op.threat}` : `${op.name} (${op.pos})`}
            >
              <span className="tp-opp-num tp-mono">{op.number}</span>
              <span className="tp-opp-name">{op.name}</span>
            </div>
          ))}

        {/* Interactive Synergy Clickable Midpoint Buttons */}
        {showLinks &&
          synergies.map((link) => {
            const a = tactic.slots[link.fromSlot];
            const b = tactic.slots[link.toSlot];
            if (!a || !b) return null;
            const pa = getSlotCoords(a, phase);
            const pb = getSlotCoords(b, phase);
            const mx = (pa.x + pb.x) / 2;
            const my = (pa.y + pb.y) / 2 - 2.5;
            return (
              <button
                key={`syn-btn-${link.id}`}
                type="button"
                className={`tp-syn-node is-${link.strength} ${activeSynergyId === link.id ? "is-active" : ""}`}
                style={{ left: `${mx}%`, top: `${my}%` }}
                aria-label={`Inspect synergy: ${link.title}`}
                onClick={(e) => {
                  e.stopPropagation();
                  setActiveSynergyId((cur) => (cur === link.id ? null : link.id));
                  onSelectSlot(null);
                }}
              >
                {link.strength === "strained" ? "!" : "↔"}
              </button>
            );
          })}

        {/* Starting XI Player Cards */}
        {tactic.slots.map((slot) => {
          const player = slot.playerId ? byId.get(slot.playerId) ?? null : null;
          const coords = getSlotCoords(slot, phase);
          const fit = computeRoleSuitability(player, slot.basePosition, slot.roleId);
          const isSelected = selectedSlotIndex === slot.slotIndex;
          const isHovered = hoveredSlotIndex === slot.slotIndex;
          const isDragOver = dragOverSlot === slot.slotIndex;

          return (
            <div
              key={slot.slotIndex}
              className={`tp-player-node ${isSelected ? "is-selected" : ""} ${isHovered ? "is-hovered" : ""} ${isDragOver ? "is-drag-over" : ""} is-${fit.tier}`}
              style={{ left: `${coords.x}%`, top: `${coords.y}%` }}
              onDragOver={(e) => {
                e.preventDefault();
                setDragOverSlot(slot.slotIndex);
              }}
              onDragLeave={() => setDragOverSlot(null)}
              onDrop={(e) => {
                e.preventDefault();
                setDragOverSlot(null);
                const pid = e.dataTransfer.getData("text/plain");
                if (pid) onDropPlayerOnSlot(slot.slotIndex, pid);
              }}
            >
              <button
                type="button"
                className="tp-player-card"
                draggable={Boolean(player)}
                onDragStart={(e) => {
                  if (player) {
                    e.dataTransfer.setData("text/plain", player.id);
                    e.dataTransfer.effectAllowed = "move";
                  }
                }}
                onMouseEnter={() => onHoverSlot(slot.slotIndex)}
                onMouseLeave={() => onHoverSlot(null)}
                onClick={(e) => {
                  e.stopPropagation();
                  setActiveSynergyId(null);
                  onSelectSlot(isSelected ? null : slot.slotIndex);
                }}
                aria-label={`${slot.label}: ${player ? player.name : "Unassigned"}, ${slot.roleId} ${slot.duty}, fit ${fit.score}% (${fit.label})`}
                aria-expanded={isSelected}
              >
                <div className="tp-shirt-wrap">
                  <JerseySvg
                    number={player ? player.number : "—"}
                    isGk={slot.basePosition === "GK"}
                    tier={fit.tier}
                  />
                  {(fit.tier === "mismatch" || fit.tier === "makeshift") && (
                    <span
                      className={`tp-warn-badge is-${fit.tier}`}
                      title={fit.reason}
                    >
                      !
                    </span>
                  )}
                </div>

                <div className="tp-card-plate">
                  <div className="tp-card-role-row">
                    <FitArc score={fit.score} tier={fit.tier} />
                    <span className="tp-role-code">{slot.roleId}</span>
                    <span className={`tp-duty-chip is-${slot.duty.toLowerCase()}`}>
                      {slot.duty.toUpperCase()}
                    </span>
                  </div>
                  <div className="tp-card-name-row">
                    <span className="tp-player-name">
                      {player ? player.shortName : "Empty"}
                    </span>
                  </div>
                  {fit.tier === "mismatch" && (
                    <div className="tp-card-mismatch-note">Out of role</div>
                  )}
                </div>
              </button>
            </div>
          );
        })}

        {/* Anchored Role & Player Popover (when a player card is clicked) */}
        {selectedSlot && (
          <div
            className={`tp-popover ${getSlotCoords(selectedSlot, phase).x > 55 ? "is-left" : "is-right"}`}
            role="dialog"
            aria-label={`Configure ${selectedSlot.label}`}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="tp-popover-head">
              <div>
                <div className="tp-popover-kicker">
                  {selectedSlot.label} · {selectedSlot.basePosition}
                </div>
                <h4 className="tp-popover-title">
                  {selectedPlayer ? `#${selectedPlayer.number} ${selectedPlayer.name}` : "Unassigned Slot"}
                </h4>
              </div>
              <button
                type="button"
                className="tp-close-btn"
                aria-label="Close role inspector"
                onClick={() => onSelectSlot(null)}
              >
                ×
              </button>
            </div>

            {selectedPlayer && (() => {
              const fit = computeRoleSuitability(
                selectedPlayer,
                selectedSlot.basePosition,
                selectedSlot.roleId,
              );
              const roleDef = ROLES[selectedSlot.roleId];
              return (
                <div className="tp-popover-body">
                  <div className={`tp-fit-banner is-${fit.tier}`}>
                    <div className="tp-fit-banner-top">
                      <strong>
                        {fit.label} ({fit.score}%)
                      </strong>
                      <span className="tp-mono">
                        Foot: {selectedPlayer.foot} · Nat: {selectedPlayer.naturalPositions.join("/")}
                      </span>
                    </div>
                    <p>{fit.reason}</p>
                  </div>

                  {/* Role Selector */}
                  <div className="tp-pop-section">
                    <span className="tp-pop-label">Role</span>
                    <div className="tp-role-grid">
                      {compatibleRoles.map((r) => {
                        const rFit = computeRoleSuitability(
                          selectedPlayer,
                          selectedSlot.basePosition,
                          r.id,
                        );
                        const isCur = r.id === selectedSlot.roleId;
                        return (
                          <button
                            key={r.id}
                            type="button"
                            className={`tp-role-opt ${isCur ? "is-active" : ""}`}
                            onClick={() =>
                              onUpdateSlotRole(
                                selectedSlot.slotIndex,
                                r.id,
                                r.duties.includes(selectedSlot.duty)
                                  ? selectedSlot.duty
                                  : r.defaultDuty,
                              )
                            }
                          >
                            <span>{r.name}</span>
                            <span className={`tp-mono tp-fit-mini is-${rFit.tier}`}>
                              {rFit.score}%
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  {/* Duty Toggle */}
                  {roleDef && (
                    <div className="tp-pop-section">
                      <span className="tp-pop-label">Duty</span>
                      <div className="tp-duty-bar">
                        {roleDef.duties.map((d) => (
                          <button
                            key={d}
                            type="button"
                            className={`tp-duty-btn ${selectedSlot.duty === d ? "is-active" : ""}`}
                            aria-pressed={selectedSlot.duty === d}
                            onClick={() => onUpdateSlotRole(selectedSlot.slotIndex, selectedSlot.roleId, d)}
                          >
                            {d === "At" ? "Attack" : d === "Su" ? "Support" : "Defend"}
                          </button>
                        ))}
                      </div>
                    </div>
                  )}

                  {/* Key Role Attributes */}
                  {roleDef && (
                    <div className="tp-pop-section">
                      <span className="tp-pop-label">Key Attributes ({roleDef.short})</span>
                      <div className="tp-attr-grid">
                        {roleDef.keyAttributes.map((attr) => {
                          const val = selectedPlayer.attributes[attr] ?? 12;
                          return (
                            <div key={attr} className="tp-attr-cell">
                              <span>{attr}</span>
                              <strong
                                className={`tp-mono ${val >= 16 ? "is-elite" : val <= 10 ? "is-weak" : ""}`}
                              >
                                {val}
                              </strong>
                            </div>
                          );
                        })}
                      </div>
                    </div>
                  )}

                  {/* Player Instructions */}
                  <div className="tp-pop-section">
                    <span className="tp-pop-label">Player Instructions</span>
                    <div className="tp-pi-grid">
                      {AVAILABLE_PLAYER_INSTRUCTIONS.slice(0, 6).map((pi) => {
                        const active = selectedSlot.playerInstructions.includes(pi);
                        return (
                          <button
                            key={pi}
                            type="button"
                            className={`tp-pi-btn ${active ? "is-active" : ""}`}
                            aria-pressed={active}
                            onClick={() =>
                              onTogglePlayerInstruction(selectedSlot.slotIndex, pi)
                            }
                          >
                            {pi}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </div>
              );
            })()}
          </div>
        )}

        {/* Synergy Explanation Callout */}
        {activeSynergy && (
          <div className="tp-callout-card" role="status" onClick={(e) => e.stopPropagation()}>
            <div className="tp-callout-head">
              <strong>{activeSynergy.title}</strong>
              <button
                type="button"
                className="tp-close-btn"
                aria-label="Close synergy details"
                onClick={() => setActiveSynergyId(null)}
              >
                ×
              </button>
            </div>
            <p>{activeSynergy.detail}</p>
            <span className="tp-callout-meta tp-mono">
              {activeSynergy.matchesTogether} matches paired · Status: {activeSynergy.strength}
            </span>
          </div>
        )}

        {/* Active Zone Callout */}
        {showZones && activeZone && (
          <div className="tp-callout-card is-zone" role="status" onClick={(e) => e.stopPropagation()}>
            <div className="tp-callout-head">
              <strong>
                {activeZone.label} · {activeZone.score}%
              </strong>
              <button
                type="button"
                className="tp-close-btn"
                aria-label="Close zone note"
                onClick={() => setActiveZoneId(null)}
              >
                ×
              </button>
            </div>
            <p>{activeZone.note}</p>
          </div>
        )}

        {/* Compact Pitch Footer Strip */}
        <div className="tp-pitch-footer">
          <div className="tp-pitch-meta">
            <span>Fluidity: <strong>{fluidity}</strong></span>
            <span aria-hidden="true">·</span>
            <span>
              {phase === "ip"
                ? `In Possession (${tactic.formation})`
                : phase === "oop"
                  ? `Out of Possession (${tactic.formation === "3-5-2" ? "5-3-2 Block" : tactic.formation})`
                  : "Transition Shape"}
            </span>
            {showOpponent && (
              <>
                <span aria-hidden="true">·</span>
                <span className="tp-opp-legend">Overlay: Aston Villa 4-2-3-1</span>
              </>
            )}
          </div>

          <div className="tp-pitch-toggles">
            <label className="tp-check">
              <input type="checkbox" checked={showLinks} onChange={onToggleLinks} />
              <span>Links</span>
            </label>
            <label className="tp-check">
              <input type="checkbox" checked={showMoves} onChange={onToggleMoves} />
              <span>Moves</span>
            </label>
          </div>
        </div>
      </div>
    </section>
  );
}
