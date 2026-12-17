import { useEffect, useMemo, useState } from "react";
import { api } from "../../api";
import type { Position, SquadRow, TacticView } from "../../types";
import { PlayerLink } from "../../ui/GameNav";
import {
  DEPTH_BANDS,
  type DepthMetric,
  type DepthScope,
  type PositionDepthSummary,
  abilityToStars,
  buildPositionDepthMap,
  computeDepthHealth,
  expiryTone,
  formatShortContract,
  formatStars,
} from "./squadDepthHelpers";
import "./squadDepth.css";

const METRIC_OPTIONS: [DepthMetric, string][] = [
  ["ability", "Ability"],
  ["stars", "Stars"],
  ["age", "Age"],
  ["contract", "Contract"],
];

function metricValue(p: SquadRow, metric: DepthMetric): string {
  switch (metric) {
    case "ability":
      return String(p.ability);
    case "stars":
      return formatStars(abilityToStars(p.ability));
    case "age":
      return `${p.age}y`;
    case "contract":
      return formatShortContract(p.contract_expires);
  }
}

function healthLabel(status: PositionDepthSummary["status"]): string {
  switch (status) {
    case "strong":
      return "Strong";
    case "ok":
      return "Covered";
    case "thin":
      return "Thin";
    case "unused":
      return "Not in XI";
  }
}

/**
 * Squad Depth Chart: crisp tactical SVG pitch canvas with Active Formation /
 * All Positions switcher, Ability/Stars/Age/Contract metric view, secondary
 * cover toggle, injury/loan badges, and a right-side Depth Health summary rail.
 */
export default function SquadDepthPanel({
  rows,
  today,
  refresh,
  previewTactic,
}: {
  rows: SquadRow[];
  today?: string;
  refresh: number;
  previewTactic?: TacticView | null;
}) {
  const [liveTactic, setLiveTactic] = useState<TacticView | null>(null);
  const [scope, setScope] = useState<DepthScope>("formation");
  const [metric, setMetric] = useState<DepthMetric>("ability");
  const [showSecondary, setShowSecondary] = useState(true);
  const [focusedPos, setFocusedPos] = useState<Position | null>(null);

  useEffect(() => {
    if (previewTactic !== undefined) return;
    api.tacticView().then(setLiveTactic).catch(() => {});
  }, [refresh, previewTactic]);

  const tactic = previewTactic !== undefined ? previewTactic : liveTactic;

  const activePositions = useMemo(() => {
    const counts = new Map<Position, number>();
    if (tactic) {
      for (const s of tactic.slots) {
        counts.set(s.position, (counts.get(s.position) ?? 0) + 1);
      }
    }
    return counts;
  }, [tactic]);

  const effectiveScope: DepthScope = activePositions.size > 0 ? scope : "all";

  const byPos = useMemo(
    () => buildPositionDepthMap(rows, activePositions),
    [rows, activePositions],
  );

  const health = useMemo(
    () => computeDepthHealth(byPos, rows, activePositions, today),
    [byPos, rows, activePositions, today],
  );

  const visibleBands = useMemo(() => {
    return DEPTH_BANDS.map(([band, positions]) => {
      const filtered =
        effectiveScope === "formation"
          ? positions.filter((pos) => (activePositions.get(pos) ?? 0) > 0)
          : positions;
      return [band, filtered] as [string, Position[]];
    }).filter(([, positions]) => positions.length > 0);
  }, [effectiveScope, activePositions]);

  return (
    <div className="sdc-shell">
      {/* Compact Controls Toolbar */}
      <div className="sdc-toolbar">
        <div className="sdc-toolbar-left">
          {tactic && (
            <span className="sdc-formation-tag">
              {tactic.tactic.formation}
            </span>
          )}

          {activePositions.size > 0 && (
            <div className="sdc-seg" role="tablist" aria-label="Depth chart scope">
              <button
                type="button"
                role="tab"
                aria-selected={effectiveScope === "formation"}
                className={`sdc-seg-btn ${effectiveScope === "formation" ? "is-active" : ""}`}
                onClick={() => setScope("formation")}
              >
                Active Formation
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={effectiveScope === "all"}
                className={`sdc-seg-btn ${effectiveScope === "all" ? "is-active" : ""}`}
                onClick={() => setScope("all")}
              >
                All Positions (10)
              </button>
            </div>
          )}

          <label className="check sdc-check">
            <input
              type="checkbox"
              checked={showSecondary}
              onChange={(e) => setShowSecondary(e.target.checked)}
            />
            Show secondary cover
          </label>
        </div>

        <div className="sdc-toolbar-right">
          <div className="sdc-seg" role="group" aria-label="Player metric">
            {METRIC_OPTIONS.map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={`sdc-seg-btn ${metric === id ? "is-active" : ""}`}
                onClick={() => setMetric(id)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Main Tactical Pitch + Depth Health Rail */}
      <div className="sdc-layout">
        <div className="sdc-pitch-wrap">
          {/* Crisp SVG Tactical Pitch Markings */}
          <svg
            className="sdc-pitch-svg"
            viewBox="0 0 1000 720"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <g fill="none" stroke="#a7f3d0" strokeWidth="2">
              <rect x="24" y="20" width="952" height="680" rx="4" />
              <line x1="24" y1="360" x2="976" y2="360" />
              <circle cx="500" cy="360" r="82" />
              <circle cx="500" cy="360" r="4" fill="#a7f3d0" />
              <rect x="275" y="20" width="450" height="118" />
              <rect x="385" y="20" width="230" height="44" />
              <rect x="275" y="582" width="450" height="118" />
              <rect x="385" y="656" width="230" height="44" />
            </g>
          </svg>

          <div className="sdc-pitch-bands">
            {visibleBands.map(([band, positions]) => (
              <div key={band} className="sdc-band" aria-label={band}>
                {positions.map((pos) => {
                  const summary = byPos.get(pos)!;
                  const maxNatural = Math.max(2, summary.needed + 1);
                  const shownNatural = summary.naturalSeniors.slice(0, maxNatural);
                  const shownSecondary = showSecondary ? summary.secondaryCover.slice(0, 2) : [];
                  const topYouth = summary.youth.slice(0, 1);

                  return (
                    <article
                      key={pos}
                      className={`sdc-card is-${summary.status} ${focusedPos === pos ? "is-focused" : ""}`}
                      onClick={() => setFocusedPos((prev) => (prev === pos ? null : pos))}
                    >
                      <header className="sdc-card-head">
                        <div className="sdc-card-head-left">
                          <span className={`pos pos-${pos}`}>{pos}</span>
                          {summary.needed > 0 && <span className="sdc-need">×{summary.needed} XI</span>}
                        </div>
                        <span className={`sdc-health-lbl is-${summary.status}`}>
                          {healthLabel(summary.status)}
                        </span>
                      </header>

                      <div className="sdc-player-list">
                        {shownNatural.map((p, idx) => {
                          const expTone = expiryTone(p.contract_expires, today);
                          const isStarter = summary.needed > 0 && idx < summary.needed;
                          return (
                            <div key={p.id} className={`sdc-row ${isStarter ? "is-starter" : ""}`}>
                              <span className="sdc-rank">{idx + 1}.</span>
                              <span className="sdc-name-wrap">
                                <PlayerLink id={p.id} name={p.name} />
                                {p.injury_days > 0 && (
                                  <span className="sdc-flag is-inj" title={`Injured (${p.injury_days}d)`}>
                                    INJ
                                  </span>
                                )}
                                {p.suspended > 0 && (
                                  <span className="sdc-flag is-sus" title={`Suspended (${p.suspended})`}>
                                    SUS
                                  </span>
                                )}
                                {p.loan_from && (
                                  <span className="sdc-flag is-loan" title={`On loan from ${p.loan_from}`}>
                                    LN
                                  </span>
                                )}
                              </span>
                              <span className="sdc-metric-cell">
                                <span className={`sdc-val ${metric === "contract" ? `sdc-sub-exp ${expTone}` : ""}`}>
                                  {metricValue(p, metric)}
                                </span>
                                {metric !== "contract" && (
                                  <span className={`sdc-sub-exp ${expTone}`}>
                                    {formatShortContract(p.contract_expires)}
                                  </span>
                                )}
                              </span>
                            </div>
                          );
                        })}

                        {shownNatural.length === 0 && (
                          <div className="sdc-empty-slot">No natural senior</div>
                        )}

                        {shownSecondary.map((p) => {
                          const expTone = expiryTone(p.contract_expires, today);
                          return (
                            <div key={`sec-${p.id}`} className="sdc-row is-secondary">
                              <span className="sdc-rank is-sec-tag" title={`Secondary cover (natural ${p.position})`}>
                                2°
                              </span>
                              <span className="sdc-name-wrap">
                                <PlayerLink id={p.id} name={p.name} />
                                {p.injury_days > 0 && <span className="sdc-flag is-inj">INJ</span>}
                              </span>
                              <span className="sdc-metric-cell">
                                <span className={`sdc-val ${metric === "contract" ? `sdc-sub-exp ${expTone}` : ""}`}>
                                  {metricValue(p, metric)}
                                </span>
                                {metric !== "contract" && (
                                  <span className={`sdc-sub-exp ${expTone}`}>
                                    {formatShortContract(p.contract_expires)}
                                  </span>
                                )}
                              </span>
                            </div>
                          );
                        })}

                        {topYouth.map((p) => (
                          <div key={`y-${p.id}`} className="sdc-row is-youth">
                            <span className="sdc-rank is-youth-tag">U21</span>
                            <span className="sdc-name-wrap">
                              <PlayerLink id={p.id} name={p.name} />
                            </span>
                            <span className="sdc-metric-cell">
                              <span className="sdc-val">{metricValue(p, metric)}</span>
                            </span>
                          </div>
                        ))}
                      </div>
                    </article>
                  );
                })}
              </div>
            ))}
          </div>
        </div>

        {/* Right-Side Depth Health Summary Rail */}
        <aside className="card sdc-rail" aria-label="Squad depth health">
          <div className="sdc-rail-head">
            <h3>Depth Health</h3>
            <span className="small muted">{health.xiCount} XI slots</span>
          </div>

          <div className="sdc-kpis">
            <div className="sdc-kpi">
              <span className="sdc-kpi-lbl">Avg XI Ability</span>
              <span className="sdc-kpi-val">{health.avgXiAbility || "—"}</span>
            </div>
            <div className="sdc-kpi">
              <span className="sdc-kpi-lbl">Avg XI Age</span>
              <span className="sdc-kpi-val">{health.avgXiAge ? health.avgXiAge.toFixed(1) : "—"}</span>
            </div>
          </div>

          <div className="sdc-rail-sec">
            <div className="sdc-rail-sec-head">
              <span>Thin positions</span>
              <span>{health.thinPositions.length}</span>
            </div>
            {health.thinPositions.length === 0 ? (
              <p className="small muted" style={{ margin: 0 }}>
                Every active formation slot has at least one fit backup.
              </p>
            ) : (
              <div className="sdc-thin-list">
                {health.thinPositions.map((s) => (
                  <button
                    key={s.pos}
                    type="button"
                    className="sdc-thin-btn"
                    onClick={() => setFocusedPos((prev) => (prev === s.pos ? null : s.pos))}
                    title="Highlight position on pitch"
                  >
                    <span className={`pos pos-${s.pos}`}>{s.pos}</span>
                    <span className="sdc-thin-meta">
                      {s.fitNaturalCount} fit / ×{s.needed} XI
                      {s.injuredNaturalCount > 0 ? ` (${s.injuredNaturalCount} inj)` : ""}
                    </span>
                  </button>
                ))}
              </div>
            )}
          </div>

          <div className="sdc-rail-sec">
            <div className="sdc-rail-sec-head">
              <span>Expiring soon</span>
              <span>{health.expiringPlayers.length}</span>
            </div>
            {health.expiringPlayers.length === 0 ? (
              <p className="small muted" style={{ margin: 0 }}>
                No senior contracts expiring within 12 months.
              </p>
            ) : (
              <div className="sdc-exp-list">
                {health.expiringPlayers.slice(0, 6).map((p) => (
                  <div key={p.id} className="sdc-exp-row">
                    <span className="sdc-exp-left">
                      <span className={`pos pos-${p.position}`}>{p.position}</span>
                      <PlayerLink id={p.id} name={p.name} />
                    </span>
                    <span className={`sdc-sub-exp ${expiryTone(p.contract_expires, today)}`}>
                      {formatShortContract(p.contract_expires)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="sdc-rail-sec">
            <div className="sdc-rail-sec-head">
              <span>Availability</span>
            </div>
            <div className="sdc-status-line">
              <span>Injured seniors</span>
              <strong>{health.injuredSeniors}</strong>
            </div>
            <div className="sdc-status-line">
              <span>Suspended seniors</span>
              <strong>{health.suspendedSeniors}</strong>
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
}
