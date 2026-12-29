import { useEffect, useMemo, useState } from "react";
import { statApi } from "./api";
import type { ImpactRow, ImpactView, Query, StatLabView } from "./types";
import { DEFAULT_QUERY } from "./types";

type SortKey = "name" | "apps" | "starts" | "goals" | "assists" | "rating" | "with" | "without" | "diff" | "win";

const COLS: [SortKey, string, string][] = [
  ["apps", "Apps", "Matches he played in"],
  ["starts", "Starts", ""],
  ["goals", "Goals", ""],
  ["assists", "Ast", "Assists"],
  ["rating", "Avg", "Average match rating"],
  ["win", "Win %", "Win rate when he played"],
  ["with", "Pts with", "Points a game when he played"],
  ["without", "Pts without", "Points a game when he did not play"],
  ["diff", "Difference", "Points a game with him minus without him"],
];

function val(r: ImpactRow, k: SortKey): number | string {
  switch (k) {
    case "name":
      return r.name;
    case "with":
      return r.with.ppg;
    case "without":
      return r.without.n ? r.without.ppg : -1;
    case "diff":
      return r.without.n ? r.ppg_diff : -99;
    case "win":
      return r.with.win_pct;
    default:
      return r[k];
  }
}

export default function ImpactTab({ view, onOpen, onPlayer }: { view: StatLabView; onOpen: (q: Query) => void; onPlayer: (id: number) => void }) {
  const [scope, setScope] = useState<Query>(DEFAULT_QUERY);
  const [data, setData] = useState<ImpactView | null>(null);
  const [error, setError] = useState("");
  const [text, setText] = useState("");
  const [current, setCurrent] = useState(true);
  const [minApps, setMinApps] = useState(3);
  const [sort, setSort] = useState<[SortKey, boolean]>(["apps", false]);

  useEffect(() => {
    let cancelled = false;
    statApi
      .impact(scope)
      .then((res) => {
        if (cancelled) return;
        setData(res);
        setError("");
      })
      .catch((e) => {
        if (cancelled) return;
        setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [scope]);

  const rows = useMemo(() => {
    if (!data) return [];
    const t = text.trim().toLowerCase();
    const list = data.rows.filter((r) => (!current || r.current) && r.apps >= minApps && (!t || r.name.toLowerCase().includes(t) || r.position.toLowerCase() === t));
    const [k, asc] = sort;
    return [...list].sort((a, b) => {
      const x = val(a, k);
      const y = val(b, k);
      const c = typeof x === "string" ? x.localeCompare(y as string) : (x as number) - (y as number);
      return asc ? c : -c;
    });
  }, [data, text, current, minApps, sort]);

  const maxDiff = Math.max(0.5, ...rows.filter((r) => r.without.n).map((r) => Math.abs(r.ppg_diff)));
  const head = (k: SortKey, l: string, tip = "") => (
    <th key={k} className={`num sortable ${sort[0] === k ? "sorted" : ""}`} data-tip={tip || undefined} onClick={() => setSort([k, sort[0] === k ? !sort[1] : k === "name"])}>
      {l}
      {sort[0] === k ? (sort[1] ? " ▲" : " ▼") : ""}
    </th>
  );

  return (
    <div className="sf-impact">
      {error && <p className="error small">{error}</p>}
      <section className="card">
        <div className="sf-filterbar">
          <input className="sf-search" placeholder="Search a player or position (e.g. ST)…" value={text} onChange={(e) => setText(e.target.value)} />
          <select className="sf-select" value={scope.season} onChange={(e) => setScope({ ...scope, season: e.target.value })}>
            {view.seasons.map((s) => (
              <option key={s.value} value={s.value}>
                {s.label}
              </option>
            ))}
          </select>
          <select className="sf-select" value={scope.competition} onChange={(e) => setScope({ ...scope, competition: e.target.value })}>
            <option value="competitive">All competitive</option>
            <option value="league">League</option>
            <option value="cup">Domestic cups</option>
            <option value="continental">Continental</option>
          </select>
          <div className="sf-seg">
            {[
              ["any", "Any venue"],
              ["home", "Home"],
              ["away", "Away"],
            ].map(([k, l]) => (
              <button key={k} className={scope.venue === k ? "on" : ""} onClick={() => setScope({ ...scope, venue: k })}>
                {l}
              </button>
            ))}
          </div>
          <select className="sf-select" value={minApps} onChange={(e) => setMinApps(Number(e.target.value))} data-tip="Hide players with fewer appearances">
            {[1, 3, 5, 10].map((n) => (
              <option key={n} value={n}>
                {n}+ apps
              </option>
            ))}
          </select>
          <label className="sf-check">
            <input type="checkbox" checked={current} onChange={(e) => setCurrent(e.target.checked)} /> Current squad only
          </label>
        </div>
        {data && (
          <p className="muted small sf-scope">
            {data.n} matches {data.scope}. Click a player to open his record in the Stat Finder.
            {data.no_lineups > 0 && ` ${data.no_lineups} earlier matches have no line-up data and are left out.`}
          </p>
        )}
        {data && rows.length === 0 ? (
          <p className="muted">No players match these filters.</p>
        ) : (
          <table className="sf-table">
            <thead>
              <tr>
                <th className={`sortable ${sort[0] === "name" ? "sorted" : ""}`} onClick={() => setSort(["name", sort[0] === "name" ? !sort[1] : true])}>
                  Player
                </th>
                <th>Pos</th>
                {COLS.map(([k, l, t]) => head(k, l, t))}
                <th className="num" data-tip="Won, drawn, lost when he played">
                  Record with
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.id} className="clickable" data-ctx-player={r.id} data-ctx-label={r.name} onClick={() => onOpen({ ...scope, players: [{ player: r.id, mode: "played" }] })}>
                  <td>
                    <button
                      className="link"
                      data-ctx-player={r.id}
                      data-ctx-label={r.name}
                      onClick={(e) => {
                        e.stopPropagation();
                        onPlayer(r.id);
                      }}
                    >
                      {r.name}
                    </button>
                  </td>
                  <td className="muted">{r.position}</td>
                  <td className="num">{r.apps}</td>
                  <td className="num">{r.starts}</td>
                  <td className="num">{r.goals || ""}</td>
                  <td className="num">{r.assists || ""}</td>
                  <td className="num">{r.rating ? r.rating.toFixed(2) : "—"}</td>
                  <td className="num">{Math.round(r.with.win_pct)}%</td>
                  <td className="num strong">{r.with.ppg.toFixed(2)}</td>
                  <td className="num muted">{r.without.n ? r.without.ppg.toFixed(2) : "—"}</td>
                  <td className="num">
                    {r.without.n ? (
                      <span className="sf-diff">
                        <span className="sf-diff-track">
                          <span
                            className={`sf-diff-bar ${r.ppg_diff >= 0 ? "up" : "down"}`}
                            style={{ width: `${(50 * Math.abs(r.ppg_diff)) / maxDiff}%`, [r.ppg_diff >= 0 ? "left" : "right"]: "50%" }}
                          />
                        </span>
                        <span className={r.ppg_diff >= 0 ? "pos" : "neg"}>
                          {r.ppg_diff >= 0 ? "+" : ""}
                          {r.ppg_diff.toFixed(2)}
                        </span>
                      </span>
                    ) : (
                      <span className="muted small" data-tip="He played in every match">
                        ever-present
                      </span>
                    )}
                  </td>
                  <td className="num nowrap">
                    {r.with.w}-{r.with.d}-{r.with.l}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
    </div>
  );
}
