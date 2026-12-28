import type { LiveSnapshot, TeamStats } from "../../../types";
import type { Line } from "./commentary";
import { Spoken } from "./TeamTalk";
import { BETWEEN_SPEEDS, WATCH_MODES, type BetweenSpeed, type WatchMode } from "./highlightDirector";

export interface BetweenHighlightsPanelProps {
  watchMode: WatchMode;
  betweenSpeed: BetweenSpeed;
  onBetweenSpeed: (speed: BetweenSpeed) => void;
  clockText: string;
  homeName: string;
  awayName: string;
  homeColor: string;
  awayColor: string;
  score: [number, number];
  stats: [TeamStats, TeamStats];
  snapshot: LiveSnapshot;
  lines: Line[];
  side: number;
  playerName: (id: number) => string;
}

function statRows(stats: [TeamStats, TeamStats]): [string, number, number, string, string][] {
  const [a, b] = stats;
  return [
    ["Possession", a.possession, b.possession, `${Math.round(a.possession)}%`, `${Math.round(b.possession)}%`],
    ["Shots (OT)", a.shots, b.shots, `${a.shots} (${a.on_target})`, `${b.shots} (${b.on_target})`],
    ["xG", a.xg, b.xg, a.xg.toFixed(2), b.xg.toFixed(2)],
    ["Corners", a.corners, b.corners, String(a.corners), String(b.corners)],
    ["Fouls", a.fouls, b.fouls, String(a.fouls), String(b.fouls)],
  ];
}

/**
 * Companion FM-style Overview & Live Commentary panel shown beside the 2D pitch
 * between highlights (running at 2x / 8x / 16x / 36x, 16x default).
 */
export default function BetweenHighlightsPanel({
  watchMode,
  betweenSpeed,
  onBetweenSpeed,
  clockText,
  homeName,
  awayName,
  homeColor,
  awayColor,
  score,
  stats,
  snapshot,
  lines,
  side,
  playerName,
}: BetweenHighlightsPanelProps) {
  const modeMeta = WATCH_MODES.find((m) => m.id === watchMode) ?? WATCH_MODES[0];
  const rows = statRows(stats);
  const recentLines = lines.slice(-10).reverse();

  const onPitch = snapshot.players.filter((p) => p.on_pitch);
  const standout = [...onPitch].sort((a, b) => b.rating - a.rating)[0];
  const tired = onPitch
    .filter((p) => p.team === side && p.position !== "GK" && p.fitness < 0.72)
    .sort((a, b) => a.fitness - b.fitness)[0];

  return (
    <aside className="between-intel" aria-label="Match overview and commentary between highlights" data-testid="between-highlights-panel">
      <div className="between-head">
        <div className="between-mode-meta">
          <span className="between-mode-pill">{modeMeta.label}</span>
          <span className="between-clock">{clockText}</span>
        </div>
        <div className="between-speed-group" role="group" aria-label="Between-highlights 2D speed">
          <span className="between-speed-lbl">2D</span>
          {BETWEEN_SPEEDS.map((s) => (
            <button
              key={s}
              type="button"
              className={`between-speed-btn ${betweenSpeed === s ? "is-active" : ""}`}
              aria-pressed={betweenSpeed === s}
              onClick={() => onBetweenSpeed(s)}
            >
              {s}×
            </button>
          ))}
        </div>
      </div>

      <section className="between-overview" aria-label="Live match overview">
        <div className="between-score-row">
          <span className="between-team" style={{ borderLeftColor: homeColor }}>
            {homeName}
          </span>
          <strong className="between-score">
            {score[0]} – {score[1]}
          </strong>
          <span className="between-team is-away" style={{ borderRightColor: awayColor }}>
            {awayName}
          </span>
        </div>
        <div className="between-stats">
          {rows.map(([label, a, b, ta, tb]) => {
            const total = a + b || 1;
            const leftPct = Math.round((a / total) * 100);
            return (
              <div className="between-stat-row" key={label}>
                <span className="between-stat-val">{ta}</span>
                <div className="between-stat-mid">
                  <span className="between-stat-lbl">{label}</span>
                  <div className="between-stat-bar" aria-hidden="true">
                    <span className="between-stat-fill is-home" style={{ width: `${leftPct}%`, background: homeColor }} />
                    <span className="between-stat-fill is-away" style={{ width: `${100 - leftPct}%`, background: awayColor }} />
                  </div>
                </div>
                <span className="between-stat-val is-right">{tb}</span>
              </div>
            );
          })}
        </div>
        {(standout?.rating >= 7.2 || tired) && (
          <div className="between-notes">
            {standout && standout.rating >= 7.2 && (
              <span className="between-note-item">
                Top: <strong>{playerName(standout.id)}</strong> ({standout.rating.toFixed(1)})
              </span>
            )}
            {tired && (
              <span className="between-note-item is-warn">
                Tiring: <strong>{playerName(tired.id)}</strong> ({Math.round(tired.fitness * 100)}%)
              </span>
            )}
          </div>
        )}
      </section>

      <section className="between-comm" aria-label="Live commentary between highlights">
        <div className="between-comm-head">
          <span>Commentary</span>
          <span className="muted">Waiting for next highlight…</span>
        </div>
        <ul className="between-comm-list">
          {recentLines.length === 0 ? (
            <li className="muted">Match under way — tracking play in 2D…</li>
          ) : (
            recentLines.map((ln, idx) => (
              <li key={`${ln.frame}-${idx}`} className={`bc-${ln.tone}`}>
                <span className="bc-min">{ln.minute || ""}</span>
                <span className="bc-text">
                  {ln.speaker && <strong>{ln.speaker}: </strong>}
                  {ln.speaker ? <Spoken text={ln.text} /> : ln.text}
                </span>
              </li>
            ))
          )}
        </ul>
      </section>
    </aside>
  );
}
