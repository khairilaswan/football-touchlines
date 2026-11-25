import { useEffect, useMemo, useState } from "react";
import Crest from "../../../components/Crest";
import { ClubLink, CompetitionLink } from "../../../ui/GameNav";
import { MatchLink } from "../../../ui/MatchLink";
import type { MatchLogRow, PlayerAnalysisView } from "../../../analytics/types";
import "./playerAnalysis.css";

type SortKey =
  | "date"
  | "competition"
  | "app"
  | "minutes"
  | "goals"
  | "assists"
  | "shots"
  | "sot"
  | "tackles"
  | "passes"
  | "fouls"
  | "yc"
  | "rc";

function sortValue(row: MatchLogRow, key: SortKey): number | string {
  switch (key) {
    case "date":
      return `${row.date}:${String(row.fixture_id).padStart(8, "0")}`;
    case "competition":
      return row.competition.toLowerCase();
    case "app":
      return row.app === "Start" ? 3 : row.app === "Sub" ? 2 : 1;
    case "minutes":
      return row.minutes;
    case "goals":
      return row.goals ?? -1;
    case "assists":
      return row.assists ?? -1;
    case "shots":
      return row.shots ?? -1;
    case "sot":
      return row.shots_on_target ?? -1;
    case "tackles":
      return row.tackles_won ?? -1;
    case "passes":
      return row.passes_completed ?? -1;
    case "fouls":
      return row.fouls_committed ?? -1;
    case "yc":
      return row.yellow;
    case "rc":
      return row.red ? 1 : 0;
  }
}

export default function PlayerMatchLog({
  data,
  onInspectMatch,
}: {
  data: PlayerAnalysisView;
  onInspectMatch?: (fixtureId: number) => void;
}) {
  const [compFilter, setCompFilter] = useState<string>("all");
  const [sortKey, setSortKey] = useState<SortKey>("date");
  const [sortAsc, setSortAsc] = useState(false);

  useEffect(() => {
    setCompFilter("all");
  }, [data.player_id]);

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) {
      setSortAsc((a) => !a);
    } else {
      setSortKey(key);
      setSortAsc(key === "competition");
    }
  };

  const rows = useMemo(() => {
    const filtered = compFilter === "all" ? data.match_log : data.match_log.filter((r) => String(r.competition_id) === compFilter);
    return [...filtered].sort((a, b) => {
      const va = sortValue(a, sortKey);
      const vb = sortValue(b, sortKey);
      const cmp = typeof va === "string" && typeof vb === "string" ? va.localeCompare(vb) : Number(va) - Number(vb);
      return sortAsc ? cmp : -cmp;
    });
  }, [data.match_log, compFilter, sortKey, sortAsc]);

  const totals = useMemo(() => {
    let apps = 0,
      starts = 0,
      mins = 0,
      goals = 0,
      assists = 0,
      ratingSum = 0,
      ratingN = 0;
    for (const r of rows) {
      if (r.played) {
        apps += 1;
        if (r.app === "Start") starts += 1;
        mins += r.minutes;
        goals += r.goals ?? 0;
        assists += r.assists ?? 0;
        if (r.rating != null && r.rating > 0) {
          ratingSum += r.rating;
          ratingN += 1;
        }
      }
    }
    return { apps, starts, mins, goals, assists, avg: ratingN > 0 ? (ratingSum / ratingN).toFixed(2) : "—" };
  }, [rows]);

  const th = (key: SortKey, label: string, opts?: { num?: boolean; tip?: string }) => {
    const active = sortKey === key;
    return (
      <th
        className={`sortable ${active ? "sorted" : ""} ${opts?.num ? "num" : ""}`}
        data-tip={opts?.tip}
        onClick={() => toggleSort(key)}
      >
        {label}
        <span className="pa-sort-ico" aria-hidden>
          {active ? (sortAsc ? "↑" : "↓") : "↕"}
        </span>
      </th>
    );
  };

  const dash = <span className="muted">—</span>;

  return (
    <div className="pa-root">
      <section className="pa-ml-card">
        <header className="pa-band-head">
          <h3>MATCH LOG</h3>
          <span className="muted small">{data.season_label}</span>
        </header>

        <div className="pa-ml-bar">
          <select
            className="pa-select"
            aria-label="Filter match log by competition"
            value={compFilter}
            onChange={(e) => setCompFilter(e.target.value)}
          >
            <option value="all">All competitions</option>
            {data.competitions.map((c) => (
              <option key={c.id} value={String(c.id)}>
                {c.name} ({c.matches})
              </option>
            ))}
          </select>

          <div className="pa-ml-summary">
            <span>
              Apps <strong>{totals.apps}</strong> ({totals.starts} starts)
            </span>
            <span>
              Mins <strong>{totals.mins}</strong>
            </span>
            <span>
              G <strong>{totals.goals}</strong>
            </span>
            <span>
              A <strong>{totals.assists}</strong>
            </span>
            <span>
              Avg <strong>{totals.avg}</strong>
            </span>
          </div>
        </div>

        <div className="pa-ml-scroll">
          <table className="pa-ml-table">
            <thead>
              <tr>
                {th("date", "DATE")}
                {th("competition", "COMPETITION")}
                <th>HOME</th>
                <th>AWAY</th>
                <th>RESULT</th>
                {th("app", "APP", { tip: "Start, Sub, or unused Bench" })}
                {th("minutes", "MINS", { num: true, tip: "Minutes played" })}
                {th("goals", "G", { num: true, tip: "Goals" })}
                {th("assists", "A", { num: true, tip: "Assists" })}
                {th("shots", "SH", { num: true, tip: "Total shots" })}
                {th("sot", "SOT", { num: true, tip: "Shots on target" })}
                {th("tackles", "TKL", { num: true, tip: "Tackles won / attempted" })}
                {th("passes", "PASS", { num: true, tip: "Passes completed / attempted" })}
                {th("fouls", "FC", { num: true, tip: "Fouls committed" })}
                {th("yc", "YC", { num: true, tip: "Yellow cards" })}
                {th("rc", "RC", { num: true, tip: "Red cards" })}
                {onInspectMatch && <th aria-label="Pitch map" />}
              </tr>
            </thead>
            <tbody>
              {rows.length === 0 && (
                <tr>
                  <td colSpan={onInspectMatch ? 17 : 16} className="muted" style={{ padding: "18px 12px", textAlign: "center" }}>
                    No matches recorded for this filter yet.
                  </td>
                </tr>
              )}
              {rows.map((r) => {
                const resCls = r.outcome === "W" ? "pa-res-w" : r.outcome === "L" ? "pa-res-l" : "pa-res-d";
                const canInspect = r.detailed && r.played && data.matches.some((m) => m.fixture_id === r.fixture_id);
                return (
                  <tr key={`${r.season}-${r.fixture_id}`} className={!r.played ? "is-bench" : ""}>
                    <td>{r.date_short}</td>
                    <td>
                      <span className="pa-ml-comp">
                        <span className={`pa-comp-dot ${r.comp_kind}`} aria-hidden />
                        <CompetitionLink id={r.competition_id} name={r.competition} />
                      </span>
                    </td>
                    <td>
                      <span className="pa-ml-club">
                        <Crest
                          club={r.home_id}
                          seed={r.home_kit.crest}
                          primary={r.home_kit.primary}
                          secondary={r.home_kit.secondary}
                          code={r.home_kit.code}
                          size={17}
                          title={r.home_name}
                        />
                        <ClubLink id={r.home_id} name={r.home_code} />
                      </span>
                    </td>
                    <td>
                      <span className="pa-ml-club">
                        <Crest
                          club={r.away_id}
                          seed={r.away_kit.crest}
                          primary={r.away_kit.primary}
                          secondary={r.away_kit.secondary}
                          code={r.away_kit.code}
                          size={17}
                          title={r.away_name}
                        />
                        <ClubLink id={r.away_id} name={r.away_code} />
                      </span>
                    </td>
                    <td>
                      <MatchLink fixture={r.fixture_id} played className={resCls}>
                        {r.result_text}
                      </MatchLink>
                    </td>
                    <td>{r.app}</td>
                    <td className="num">{r.minutes}</td>
                    <td className="num">{r.played && r.goals !== null ? r.goals : dash}</td>
                    <td className="num">{r.played && r.assists !== null ? r.assists : dash}</td>
                    <td className="num">{r.played && r.shots !== null ? r.shots : dash}</td>
                    <td className="num">{r.played && r.shots_on_target !== null ? r.shots_on_target : dash}</td>
                    <td className="num">
                      {r.played && r.tackles_won !== null && r.tackles_att !== null ? `${r.tackles_won}/${r.tackles_att}` : dash}
                    </td>
                    <td className="num">
                      {r.played && r.passes_completed !== null && r.passes_att !== null ? `${r.passes_completed}/${r.passes_att}` : dash}
                    </td>
                    <td className="num">{r.played && r.fouls_committed !== null ? r.fouls_committed : dash}</td>
                    <td className="num">
                      {r.yellow > 0 ? <span className="pa-card-yc" title={`${r.yellow} yellow card${r.yellow > 1 ? "s" : ""}`} /> : ""}
                    </td>
                    <td className="num">{r.red ? <span className="pa-card-rc" title="Red card" /> : ""}</td>
                    {onInspectMatch && (
                      <td className="num">
                        {canInspect && (
                          <button
                            type="button"
                            className="pa-map-jump"
                            data-tip="Open this match in Analysis pitch maps"
                            onClick={() => onInspectMatch(r.fixture_id)}
                          >
                            Map
                          </button>
                        )}
                      </td>
                    )}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
