import { useEffect, useState } from "react";
import { statApi } from "./api";
import { Matches } from "./Finder";
import type { Query, QueryResult, StatLabView } from "./types";
import { DEFAULT_QUERY } from "./types";

/** Every match in the book, with search and quick filters. */
export default function MatchLog({ view }: { view: StatLabView; onPlayer?: (id: number) => void }) {
  const [q, setQ] = useState<Query>({ ...DEFAULT_QUERY, season: "all", competition: "all" });
  const [r, setR] = useState<QueryResult | null>(null);
  const [error, setError] = useState("");
  const [text, setText] = useState("");

  useEffect(() => {
    let cancelled = false;
    statApi
      .query(q)
      .then((res) => {
        if (cancelled) return;
        setR(res);
        setError("");
      })
      .catch((e) => {
        if (cancelled) return;
        setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [q]);

  return (
    <section className="card sf-log">
      <div className="sf-filterbar">
        <input className="sf-search" placeholder="Search opponent, competition, scorer, shape…" value={text} onChange={(e) => setText(e.target.value)} />
        <select className="sf-select" value={q.season} onChange={(e) => setQ({ ...q, season: e.target.value })}>
          {view.seasons.map((s) => (
            <option key={s.value} value={s.value}>
              {s.label}
            </option>
          ))}
        </select>
        <select className="sf-select" value={q.competition} onChange={(e) => setQ({ ...q, competition: e.target.value })}>
          <option value="all">All matches</option>
          <option value="competitive">Competitive only</option>
          <option value="league">League</option>
          <option value="cup">Domestic cups</option>
          <option value="continental">Continental</option>
          <option value="friendly">Friendlies</option>
        </select>
        <div className="sf-seg">
          {[
            ["any", "All results"],
            ["won", "Won"],
            ["drew", "Drawn"],
            ["lost", "Lost"],
          ].map(([k, l]) => (
            <button key={k} className={q.result === k ? "on" : ""} onClick={() => setQ({ ...q, result: k })}>
              {l}
            </button>
          ))}
        </div>
      </div>
      {error && <p className="error small">{error}</p>}
      {r && (
        <>
          <p className="muted small sf-scope">
            {r.n} matches · {r.summary.w}-{r.summary.d}-{r.summary.l} · goals {r.summary.gf}–{r.summary.ga}. Click a match to see its goals.
          </p>
          {r.n === 0 ? <p className="muted">No matches yet.</p> : <Matches rows={r.rows} windowed={false} search={text} />}
        </>
      )}
    </section>
  );
}
