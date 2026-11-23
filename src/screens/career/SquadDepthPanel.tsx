import { useEffect, useMemo, useState } from "react";
import { api } from "../../api";
import type { Position, SquadRow, TacticView } from "../../types";
import { PlayerLink } from "../../ui/GameNav";

const DEPTH_ROWS: [string, Position[]][] = [
  ["Attack", ["LW", "ST", "RW"]],
  ["Attacking Midfield", ["AM"]],
  ["Midfield", ["CM", "DM"]],
  ["Defence", ["LB", "CB", "RB"]],
  ["Goalkeeper", ["GK"]],
];

function expiryClass(expires: string | null | undefined, today?: string): string {
  if (!expires || !today) return "muted";
  const yrs = Number(expires.slice(0, 4)) - Number(today.slice(0, 4));
  if (yrs <= 0) return "negative";
  if (yrs === 1) return "warn";
  return "muted";
}

/**
 * Squad Planner / Depth Chart: visual formation view showing 1st choice,
 * 2nd choice, and top youth prospect at every position, highlighting thin
 * positions and expiring contracts at a glance.
 */
export default function SquadDepthPanel({
  rows,
  today,
  refresh,
}: {
  rows: SquadRow[];
  today?: string;
  refresh: number;
}) {
  const [tactic, setTactic] = useState<TacticView | null>(null);

  useEffect(() => {
    api.tacticView().then(setTactic).catch(() => {});
  }, [refresh]);

  const activePositions = useMemo(() => {
    const counts = new Map<Position, number>();
    if (tactic) {
      for (const s of tactic.slots) {
        counts.set(s.position, (counts.get(s.position) ?? 0) + 1);
      }
    }
    return counts;
  }, [tactic]);

  const byPos = useMemo(() => {
    const map = new Map<Position, { seniors: SquadRow[]; youth: SquadRow[] }>();
    const available = rows.filter((p) => !p.loaned_to);
    for (const pos of ["GK", "LB", "CB", "RB", "DM", "CM", "AM", "LW", "RW", "ST"] as Position[]) {
      const seniors = available
        .filter((p) => !p.youth && p.position === pos)
        .sort((a, b) => b.ability - a.ability);
      const youth = available
        .filter((p) => p.youth && p.position === pos)
        .sort((a, b) => b.ability - a.ability);
      map.set(pos, { seniors, youth });
    }
    return map;
  }, [rows]);

  return (
    <div className="depth-chart">
      <div className="row spread wrap" style={{ marginBottom: 10 }}>
        <p className="muted small" style={{ margin: 0 }}>
          {tactic ? `Current formation: ${tactic.tactic.formation}. ` : ""}
          1st choice, 2nd choice, and top youth prospect per position. Red year = contract expiring soon.
        </p>
        <div className="row tight small">
          <span className="tag">Used in tactic</span>
          <span className="tag warn">Thin depth</span>
        </div>
      </div>

      <div className="depth-pitch">
        {DEPTH_ROWS.map(([band, positions]) => (
          <div key={band} className="depth-band">
            {positions.map((pos) => {
              const group = byPos.get(pos) ?? { seniors: [], youth: [] };
              const needed = activePositions.get(pos) ?? 0;
              const thin = needed > 0 && group.seniors.length < needed + 1;
              return (
                <div key={pos} className={`depth-slot ${needed > 0 ? "in-tactic" : "unused"} ${thin ? "thin" : ""}`}>
                  <div className="spread">
                    <span className={`pos pos-${pos}`}>{pos}</span>
                    {needed > 0 && <span className="small muted">×{needed} in XI</span>}
                    {thin && <span className="tag warn" style={{ fontSize: 10 }}>Thin</span>}
                  </div>
                  <div className="depth-list">
                    {group.seniors.slice(0, Math.max(2, needed + 1)).map((p, idx) => (
                      <div key={p.id} className="depth-row">
                        <span className="muted small">{idx + 1}.</span>
                        <PlayerLink id={p.id} name={p.name} />
                        <span className="spacer" />
                        <span className="num small strong">{p.ability}</span>
                        <span className={`small ${expiryClass(p.contract_expires, today)}`}>
                          {p.contract_expires?.slice(2, 4) ? `'${p.contract_expires.slice(2, 4)}` : "—"}
                        </span>
                      </div>
                    ))}
                    {group.seniors.length === 0 && <span className="muted small">No natural senior</span>}
                    {group.youth.slice(0, 1).map((p) => (
                      <div key={p.id} className="depth-row youth">
                        <span className="tag" style={{ fontSize: 10 }}>U21</span>
                        <PlayerLink id={p.id} name={p.name} />
                        <span className="spacer" />
                        <span className="num small">{p.ability}</span>
                      </div>
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}
