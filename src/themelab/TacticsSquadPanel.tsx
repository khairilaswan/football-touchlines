import { useMemo, useState } from "react";
import {
  computeRoleSuitability,
  type PlayerRecord,
  type PositionCode,
  type TacticalSlot,
} from "./tacticsPreviewData";

type SquadFilter = "all" | "def" | "mid" | "att";

interface TacticsSquadPanelProps {
  slots: TacticalSlot[];
  benchIds: string[];
  squad: PlayerRecord[];
  selectedSlotIndex: number | null;
  hoveredSlotIndex: number | null;
  autoPick: boolean;
  onToggleAutoPick: () => void;
  onQuickPick: () => void;
  onClearXI: () => void;
  onSelectSlot: (slotIndex: number) => void;
  onSwapPlayerToSlot: (targetSlotIndex: number, playerId: string) => void;
}

function AbilityStars({ value }: { value: number }) {
  return (
    <span className="tp-stars" aria-label={`${value} out of 5 stars`}>
      {[1, 2, 3, 4, 5].map((i) => {
        const full = value >= i;
        const half = !full && value >= i - 0.5;
        return (
          <span
            key={i}
            className={`tp-star ${full ? "is-full" : half ? "is-half" : "is-empty"}`}
            aria-hidden="true"
          >
            ★
          </span>
        );
      })}
    </span>
  );
}

function ConditionRing({ value, label }: { value: number; label: string }) {
  const r = 7;
  const circ = 2 * Math.PI * r;
  const dash = (value / 100) * circ;
  const color = value >= 90 ? "#34d399" : value >= 80 ? "#fbbf24" : "#f87171";

  return (
    <span className="tp-cond-cell" title={`${label}: ${value}%`}>
      <svg className="tp-mini-ring" viewBox="0 0 18 18" aria-hidden="true">
        <circle cx="9" cy="9" r={r} fill="none" stroke="rgba(255,255,255,0.12)" strokeWidth="2.4" />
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
      <span className="tp-mono tp-cond-num">{value}%</span>
    </span>
  );
}

function matchesFilter(p: PlayerRecord, filter: SquadFilter): boolean {
  if (filter === "all") return true;
  const all = [...p.naturalPositions, ...p.accomplishedPositions];
  if (filter === "def") {
    return all.some((pos) => ["GK", "CB", "LB", "RB", "LWB", "RWB"].includes(pos));
  }
  if (filter === "mid") {
    return all.some((pos) => ["DM", "CM", "AM"].includes(pos));
  }
  return all.some((pos) => ["ST", "LW", "RW", "AM"].includes(pos));
}

export default function TacticsSquadPanel({
  slots,
  benchIds,
  squad,
  selectedSlotIndex,
  hoveredSlotIndex,
  autoPick,
  onToggleAutoPick,
  onQuickPick,
  onClearXI,
  onSelectSlot,
  onSwapPlayerToSlot,
}: TacticsSquadPanelProps) {
  const [filter, setFilter] = useState<SquadFilter>("all");
  const [sortByContextFit, setSortByContextFit] = useState(false);

  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);
  const starterIds = useMemo(
    () => new Set(slots.map((s) => s.playerId).filter(Boolean) as string[]),
    [slots],
  );
  const benchSet = useMemo(() => new Set(benchIds), [benchIds]);

  const contextSlotIndex = selectedSlotIndex ?? hoveredSlotIndex;
  const contextSlot =
    contextSlotIndex !== null ? slots[contextSlotIndex] ?? null : null;

  const benchPlayers = useMemo(() => {
    const list = benchIds
      .map((id) => byId.get(id))
      .filter((p): p is PlayerRecord => Boolean(p) && matchesFilter(p!, filter));
    if (sortByContextFit && contextSlot) {
      return [...list].sort(
        (a, b) =>
          computeRoleSuitability(b, contextSlot.basePosition, contextSlot.roleId).score -
          computeRoleSuitability(a, contextSlot.basePosition, contextSlot.roleId).score,
      );
    }
    return list;
  }, [benchIds, byId, filter, sortByContextFit, contextSlot]);

  const reservePlayers = useMemo(() => {
    const list = squad.filter(
      (p) => !starterIds.has(p.id) && !benchSet.has(p.id) && matchesFilter(p, filter),
    );
    if (sortByContextFit && contextSlot) {
      return [...list].sort(
        (a, b) =>
          computeRoleSuitability(b, contextSlot.basePosition, contextSlot.roleId).score -
          computeRoleSuitability(a, contextSlot.basePosition, contextSlot.roleId).score,
      );
    }
    return list;
  }, [squad, starterIds, benchSet, filter, sortByContextFit, contextSlot]);

  const visibleStarters = useMemo(() => {
    return slots.filter((s) => {
      if (!s.playerId) return filter === "all";
      const p = byId.get(s.playerId);
      return p ? matchesFilter(p, filter) : true;
    });
  }, [slots, byId, filter]);

  const filledCount = slots.filter((s) => Boolean(s.playerId)).length;

  const renderFootBadge = (foot: PlayerRecord["foot"]) => (
    <span className={`tp-foot-tag is-${foot.toLowerCase()}`} title={`Preferred foot: ${foot === "L" ? "Left" : foot === "R" ? "Right" : "Both"}`}>
      {foot}
    </span>
  );

  const renderCandidateFit = (
    p: PlayerRecord,
    pos: PositionCode,
    roleId: string,
  ) => {
    const fit = computeRoleSuitability(p, pos, roleId);
    return (
      <span className={`tp-fit-score tp-mono is-${fit.tier}`} title={fit.reason}>
        {fit.score}%
      </span>
    );
  };

  return (
    <section className="tp-squad-panel" aria-label="Squad selection and fit">
      {/* Squad Actions relocated here from the global tactic bar */}
      <div className="tp-squad-header">
        <div className="tp-squad-actions">
          <button
            type="button"
            className="tp-btn-primary-sm"
            onClick={onQuickPick}
            title="Automatically assign the best-fitting XI and optimize roles"
          >
            Quick Pick
          </button>
          <button
            type="button"
            className={`tp-btn-subtle ${autoPick ? "is-on" : ""}`}
            aria-pressed={autoPick}
            onClick={onToggleAutoPick}
          >
            Auto Pick: {autoPick ? "ON" : "OFF"}
          </button>
          <button type="button" className="tp-btn-subtle" onClick={onClearXI}>
            Clear XI
          </button>
        </div>

        <div className="tp-squad-filter" role="group" aria-label="Filter squad by line">
          {(
            [
              ["all", "All"],
              ["def", "DEF"],
              ["mid", "MID"],
              ["att", "ATT"],
            ] as [SquadFilter, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={`tp-filter-tab ${filter === id ? "is-active" : ""}`}
              aria-pressed={filter === id}
              onClick={() => setFilter(id)}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {/* Context-Aware Pitch Slot Link Banner */}
      {contextSlot && (
        <div className="tp-context-match" data-testid="squad-context-banner">
          <div className="tp-context-match-text">
            <span>
              Matching for <strong>{contextSlot.label}</strong> ({contextSlot.roleId} · {contextSlot.duty})
            </span>
            <span className="tp-context-hint">Click any player below to swap in</span>
          </div>
          <button
            type="button"
            className={`tp-btn-subtle ${sortByContextFit ? "is-on" : ""}`}
            aria-pressed={sortByContextFit}
            onClick={() => setSortByContextFit((v) => !v)}
          >
            Sort by fit
          </button>
        </div>
      )}

      {/* Column Headers */}
      <div className="tp-squad-cols" aria-hidden="true">
        <span>Pos / Role</span>
        <span className="tp-col-num">Fit</span>
        <span>Player</span>
        <span className="tp-col-num">Ability</span>
        <span className="tp-col-num">Con</span>
        <span className="tp-col-num">Shp</span>
      </div>

      {/* Scrollable Grouped Roster */}
      <div className="tp-squad-list">
        {/* STARTING XI */}
        <div className="tp-group-divider">
          <span>Starting XI</span>
          <span className="tp-mono">{filledCount}/11</span>
        </div>

        {visibleStarters.map((slot) => {
          const player = slot.playerId ? byId.get(slot.playerId) ?? null : null;
          const fit = computeRoleSuitability(player, slot.basePosition, slot.roleId);
          const isSelected = selectedSlotIndex === slot.slotIndex;
          const isHovered = hoveredSlotIndex === slot.slotIndex;
          const contextFit =
            contextSlot && player && contextSlot.slotIndex !== slot.slotIndex
              ? computeRoleSuitability(player, contextSlot.basePosition, contextSlot.roleId)
              : null;

          return (
            <button
              key={`xi-${slot.slotIndex}`}
              type="button"
              className={`tp-squad-row ${isSelected ? "is-selected" : ""} ${isHovered ? "is-hovered" : ""} ${fit.tier === "mismatch" ? "is-mismatch-row" : ""} ${contextFit && contextFit.score >= 82 ? "is-recommended" : ""}`}
              draggable={Boolean(player)}
              onDragStart={(e) => {
                if (player) e.dataTransfer.setData("text/plain", player.id);
              }}
              onClick={() => {
                if (selectedSlotIndex !== null && selectedSlotIndex !== slot.slotIndex && player) {
                  onSwapPlayerToSlot(selectedSlotIndex, player.id);
                } else {
                  onSelectSlot(slot.slotIndex);
                }
              }}
              aria-label={
                player
                  ? `${slot.label} ${player.name}, role ${slot.roleId}, fit ${fit.score}%, condition ${player.condition}%`
                  : `${slot.label} empty slot`
              }
            >
              <div className="tp-pos-cell">
                <span className={`tp-pos-code is-${slot.basePosition === "GK" ? "gk" : slot.basePosition.includes("B") ? "def" : slot.basePosition === "ST" || slot.basePosition === "LW" || slot.basePosition === "RW" ? "att" : "mid"}`}>
                  {slot.label}
                </span>
                <span className="tp-pos-role">
                  {slot.roleId} · <em className={`is-${slot.duty.toLowerCase()}`}>{slot.duty}</em>
                </span>
              </div>

              <div className="tp-col-num">
                {player ? (
                  <span className={`tp-fit-score tp-mono is-${fit.tier}`} title={fit.reason}>
                    {fit.score}%
                  </span>
                ) : (
                  <span className="tp-mono tp-muted">—</span>
                )}
              </div>

              <div className="tp-player-cell">
                {player ? (
                  <>
                    <div className="tp-player-line">
                      <span className="tp-num-chip tp-mono">{player.number}</span>
                      <span className="tp-row-name">{player.name}</span>
                      {renderFootBadge(player.foot)}
                    </div>
                    <span className="tp-row-pos">
                      {player.naturalPositions.join(", ")}
                      {player.accomplishedPositions.length
                        ? ` · ${player.accomplishedPositions.slice(0, 2).join(", ")}`
                        : ""}
                    </span>
                  </>
                ) : (
                  <span className="tp-muted">Click to assign player</span>
                )}
              </div>

              <div className="tp-col-num">
                {player ? <AbilityStars value={player.ability} /> : "—"}
              </div>

              <div className="tp-col-num">
                {player ? <ConditionRing value={player.condition} label="Condition" /> : "—"}
              </div>

              <div className="tp-col-num">
                {player ? (
                  <span className="tp-shp-val tp-mono">{player.sharpness}%</span>
                ) : (
                  "—"
                )}
              </div>
            </button>
          );
        })}

        {/* SUBSTITUTES */}
        <div className="tp-group-divider">
          <span>Substitutes</span>
          <span className="tp-mono">{benchPlayers.length}/7</span>
        </div>

        {benchPlayers.map((player, idx) => {
          const evalFit = contextSlot
            ? computeRoleSuitability(player, contextSlot.basePosition, contextSlot.roleId)
            : null;
          return (
            <button
              key={`sub-${player.id}`}
              type="button"
              className={`tp-squad-row is-bench ${evalFit && evalFit.score >= 82 ? "is-recommended" : ""}`}
              draggable
              onDragStart={(e) => e.dataTransfer.setData("text/plain", player.id)}
              onClick={() => {
                if (selectedSlotIndex !== null) {
                  onSwapPlayerToSlot(selectedSlotIndex, player.id);
                }
              }}
              aria-label={`Substitute S${idx + 1} ${player.name}, ${player.naturalPositions.join("/")}${evalFit ? `, fit ${evalFit.score}% for ${contextSlot?.label}` : ""}`}
            >
              <div className="tp-pos-cell">
                <span className="tp-sub-code tp-mono">S{idx + 1}</span>
                <span className="tp-pos-role">{player.naturalPositions[0]}</span>
              </div>

              <div className="tp-col-num">
                {contextSlot ? (
                  renderCandidateFit(player, contextSlot.basePosition, contextSlot.roleId)
                ) : (
                  <span className="tp-mono tp-muted">—</span>
                )}
              </div>

              <div className="tp-player-cell">
                <div className="tp-player-line">
                  <span className="tp-num-chip tp-mono">{player.number}</span>
                  <span className="tp-row-name">{player.name}</span>
                  {renderFootBadge(player.foot)}
                </div>
                <span className="tp-row-pos">
                  {player.naturalPositions.join(", ")}
                  {player.accomplishedPositions.length
                    ? ` · ${player.accomplishedPositions.slice(0, 2).join(", ")}`
                    : ""}
                </span>
              </div>

              <div className="tp-col-num">
                <AbilityStars value={player.ability} />
              </div>

              <div className="tp-col-num">
                <ConditionRing value={player.condition} label="Condition" />
              </div>

              <div className="tp-col-num">
                <span className="tp-shp-val tp-mono">{player.sharpness}%</span>
              </div>
            </button>
          );
        })}

        {/* RESERVES / UNSELECTED */}
        <div className="tp-group-divider">
          <span>Unselected / Reserves</span>
          <span className="tp-mono">{reservePlayers.length}</span>
        </div>

        {reservePlayers.map((player) => {
          const evalFit = contextSlot
            ? computeRoleSuitability(player, contextSlot.basePosition, contextSlot.roleId)
            : null;
          return (
            <button
              key={`res-${player.id}`}
              type="button"
              className={`tp-squad-row is-reserve ${evalFit && evalFit.score >= 82 ? "is-recommended" : ""}`}
              draggable
              onDragStart={(e) => e.dataTransfer.setData("text/plain", player.id)}
              onClick={() => {
                if (selectedSlotIndex !== null) {
                  onSwapPlayerToSlot(selectedSlotIndex, player.id);
                }
              }}
              aria-label={`Reserve ${player.name}, ${player.naturalPositions.join("/")}${evalFit ? `, fit ${evalFit.score}% for ${contextSlot?.label}` : ""}`}
            >
              <div className="tp-pos-cell">
                <span className="tp-res-code tp-mono">RES</span>
                <span className="tp-pos-role">{player.naturalPositions[0]}</span>
              </div>

              <div className="tp-col-num">
                {contextSlot ? (
                  renderCandidateFit(player, contextSlot.basePosition, contextSlot.roleId)
                ) : (
                  <span className="tp-mono tp-muted">—</span>
                )}
              </div>

              <div className="tp-player-cell">
                <div className="tp-player-line">
                  <span className="tp-num-chip tp-mono">{player.number}</span>
                  <span className="tp-row-name">{player.name}</span>
                  {renderFootBadge(player.foot)}
                </div>
                <span className="tp-row-pos">
                  {player.naturalPositions.join(", ")}
                  {player.accomplishedPositions.length
                    ? ` · ${player.accomplishedPositions.slice(0, 2).join(", ")}`
                    : ""}
                </span>
              </div>

              <div className="tp-col-num">
                <AbilityStars value={player.ability} />
              </div>

              <div className="tp-col-num">
                <ConditionRing value={player.condition} label="Condition" />
              </div>

              <div className="tp-col-num">
                <span className="tp-shp-val tp-mono">{player.sharpness}%</span>
              </div>
            </button>
          );
        })}
      </div>
    </section>
  );
}
