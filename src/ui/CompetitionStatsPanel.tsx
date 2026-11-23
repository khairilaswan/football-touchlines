import { useMemo, useState } from "react";
import Flag from "../intl/Flag";
import type { CompStatRow, Id } from "../types";
import { ClubLink, PlayerLink } from "./GameNav";

type StatView = "all" | "scorers" | "assists" | "rated";

interface BoardDef {
  key: Exclude<StatView, "all">;
  title: string;
  shortTitle: string;
  metric: string;
  perMatch?: boolean;
  decimals?: number;
  rows: CompStatRow[];
}

function fmtVal(v: number, decimals = 0): string {
  return decimals > 0 ? v.toFixed(decimals) : String(Math.round(v));
}

function rankClass(rank: number): string {
  if (rank === 1) return "cstat-rank gold";
  if (rank === 2) return "cstat-rank silver";
  if (rank === 3) return "cstat-rank bronze";
  return "cstat-rank";
}

function CompactBoard({
  board,
  clubId,
  onExpand,
}: {
  board: BoardDef;
  clubId?: Id;
  onExpand: () => void;
}) {
  const decimals = board.decimals ?? 0;
  return (
    <section className="cstat-card">
      <header className="cstat-card-head">
        <h3>{board.title}</h3>
        {board.rows.length > 0 && (
          <button type="button" className="link small" onClick={onExpand}>
            Full view →
          </button>
        )}
      </header>

      {board.rows.length === 0 ? (
        <p className="muted small cstat-empty">No matches played yet.</p>
      ) : (
        <div className="cstat-list">
          <div className="cstat-colhead" aria-hidden>
            <span>#</span>
            <span>Player</span>
            <span className="num">Apps</span>
            <span className="num">{board.metric}</span>
          </div>
          {board.rows.map((r, idx) => {
            const rank = idx + 1;
            const mine = clubId !== undefined && r.club_id === clubId;
            return (
              <div key={r.player_id} className={`cstat-row ${rank === 1 ? "leader" : ""} ${mine ? "mine" : ""}`}>
                <span className={rankClass(rank)}>{rank}</span>
                <div className="cstat-who">
                  <div className="cstat-name-line">
                    {r.nation && (
                      <span className="cstat-flag">
                        <Flag code={r.nation} size={12} />
                      </span>
                    )}
                    <span className="cstat-player">
                      <PlayerLink id={r.player_id} name={r.player} />
                    </span>
                  </div>
                  <div className="cstat-club">
                    {r.club_id ? <ClubLink id={r.club_id} name={r.club} /> : <span>{r.club}</span>}
                  </div>
                </div>
                <span className="cstat-apps num">{r.apps}</span>
                <span className="cstat-val-wrap num">
                  <span className={`cstat-val ${rank === 1 ? "leader" : ""}`}>{fmtVal(r.value, decimals)}</span>
                </span>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}

function ExpandedBoard({ board, clubId }: { board: BoardDef; clubId?: Id }) {
  const decimals = board.decimals ?? 0;
  const maxVal = Math.max(...board.rows.map((r) => r.value), 1);

  return (
    <section className="cstat-card cstat-card-full">
      <header className="cstat-card-head">
        <h3>{board.title}</h3>
        <span className="muted small">{board.rows.length} players ranked</span>
      </header>

      {board.rows.length === 0 ? (
        <p className="muted small cstat-empty">No matches played yet.</p>
      ) : (
        <div className="table-scroll">
          <table className="league cstat-full-table">
            <thead>
              <tr>
                <th className="num" style={{ width: 42 }}>#</th>
                <th>Player</th>
                <th>Club</th>
                <th className="num" style={{ width: 68 }}>Apps</th>
                {board.perMatch && (
                  <th className="num" style={{ width: 92 }}>
                    Per Match
                  </th>
                )}
                <th className="num" style={{ width: 120 }}>
                  {board.metric}
                </th>
              </tr>
            </thead>
            <tbody>
              {board.rows.map((r, idx) => {
                const rank = idx + 1;
                const mine = clubId !== undefined && r.club_id === clubId;
                const pct = Math.max(8, Math.min(100, (r.value / maxVal) * 100));
                return (
                  <tr key={r.player_id} className={mine ? "me" : undefined}>
                    <td className="num">
                      <span className={rankClass(rank)}>{rank}</span>
                    </td>
                    <td>
                      <span className="cstat-name-line">
                        {r.nation && (
                          <span className="cstat-flag">
                            <Flag code={r.nation} size={13} />
                          </span>
                        )}
                        <PlayerLink id={r.player_id} name={r.player} />
                      </span>
                    </td>
                    <td className="muted">
                      {r.club_id ? <ClubLink id={r.club_id} name={r.club} /> : r.club}
                    </td>
                    <td className="num">{r.apps}</td>
                    {board.perMatch && (
                      <td className="num muted">{r.apps > 0 ? (r.value / r.apps).toFixed(2) : "—"}</td>
                    )}
                    <td className="num">
                      <div className="cstat-bar-cell">
                        <span className="cstat-bar-track" aria-hidden>
                          <i style={{ width: `${pct}%` }} />
                        </span>
                        <span className={`cstat-val ${rank === 1 ? "leader" : ""}`}>
                          {fmtVal(r.value, decimals)}
                        </span>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

/**
 * Clean, responsive competition Player Stats view used by both the full
 * CompetitionPage and the Rule #14 CompetitionDetailDialog popup.
 */
export default function CompetitionStatsPanel({
  scorers,
  assists,
  rated,
  clubId,
}: {
  scorers: CompStatRow[];
  assists: CompStatRow[];
  rated: CompStatRow[];
  clubId?: Id;
}) {
  const [view, setView] = useState<StatView>("all");
  const [onlyMine, setOnlyMine] = useState(false);

  const hasMine = useMemo(
    () =>
      clubId !== undefined &&
      [...scorers, ...assists, ...rated].some((r) => r.club_id === clubId),
    [clubId, scorers, assists, rated],
  );

  const filterRows = (rows: CompStatRow[]) =>
    onlyMine && clubId !== undefined ? rows.filter((r) => r.club_id === clubId) : rows;

  const boards: BoardDef[] = [
    { key: "scorers", title: "Top Scorers", shortTitle: "Scorers", metric: "Goals", perMatch: true, rows: filterRows(scorers) },
    { key: "assists", title: "Top Assists", shortTitle: "Assists", metric: "Assists", perMatch: true, rows: filterRows(assists) },
    { key: "rated", title: "Highest Average Rating", shortTitle: "Avg Rating", metric: "Avg", decimals: 2, rows: filterRows(rated) },
  ];

  const activeBoard = boards.find((b) => b.key === view);

  return (
    <div className="cstat-wrap">
      <div className="cstat-toolbar">
        <div className="cstat-pills" role="tablist" aria-label="Player stats category">
          {(
            [
              ["all", "All Leaders"],
              ["scorers", "Top Scorers"],
              ["assists", "Top Assists"],
              ["rated", "Highest Rated"],
            ] as [StatView, string][]
          ).map(([k, label]) => (
            <button
              key={k}
              type="button"
              role="tab"
              aria-selected={view === k}
              className={`cstat-pill ${view === k ? "active" : ""}`}
              onClick={() => setView(k)}
            >
              {label}
            </button>
          ))}
        </div>

        {hasMine && (
          <label className="cstat-filter-toggle">
            <input type="checkbox" checked={onlyMine} onChange={(e) => setOnlyMine(e.target.checked)} />
            <span>My club only</span>
          </label>
        )}
      </div>

      {view === "all" ? (
        <div className="cstat-grid">
          {boards.map((b) => (
            <CompactBoard key={b.key} board={b} clubId={clubId} onExpand={() => setView(b.key)} />
          ))}
        </div>
      ) : (
        activeBoard && <ExpandedBoard board={activeBoard} clubId={clubId} />
      )}
    </div>
  );
}
