import { useEffect, useMemo, useState } from "react";
import { InHeader } from "../../ui/HeaderSlot";
import { api, niceDate } from "../../api";
import type { CompetitionRow, FixtureRow, Id } from "../../types";
import { ClubLink } from "../../ui/GameNav";
import FixtureList, { ScoreLink } from "./FixtureList";
import MatchDetailsDialog from "./MatchDetails";
import "./matchdetails.css";

type Filter = "all" | "league" | "cup" | "whole";

export default function FixturesPanel({ refresh, clubId, competitionId }: { refresh: number; clubId: Id; competitionId: Id }) {
  const [rows, setRows] = useState<FixtureRow[]>([]);
  const [filter, setFilter] = useState<Filter>("all");
  useEffect(() => {
    api.clubFixtures().then(setRows);
  }, [refresh]);
  const shown = rows.filter((f) => filter === "all" || (filter === "league" ? f.kind !== "cup" : f.kind === "cup"));
  const w = rows.filter((f) => f.home_goals !== null);
  const record = w.reduce(
    (acc, f) => {
      const us = f.home_id === clubId ? f.home_goals! : f.away_goals!;
      const them = f.home_id === clubId ? f.away_goals! : f.home_goals!;
      if (us > them) acc.w++;
      else if (us < them) acc.l++;
      else acc.d++;
      return acc;
    },
    { w: 0, d: 0, l: 0 },
  );
  const tabs: [Filter, string, string][] = [
    ["all", "All", "Your club's matches in every competition"],
    ["league", "League", "Your club's league matches"],
    ["cup", "Cups", "Your club's cup matches"],
    ["whole", "Whole league", "Every match in a league, round by round, with kick-off times"],
  ];
  return (
    <>
      <header className="page-head spread">
        <h1>{filter === "whole" ? "League fixtures and results" : "Fixtures and results"}</h1>
        {filter !== "whole" && (
          <span className="muted">
            Won {record.w}, drawn {record.d}, lost {record.l}
          </span>
        )}
      </header>
      <InHeader>
        <div className="tabs header-tabs" role="tablist">
          {tabs.map(([k, label, tip]) => (
            <button key={k} className={filter === k ? "active" : ""} onClick={() => setFilter(k)} data-tip={tip}>
              {label}
            </button>
          ))}
        </div>
      </InHeader>
      {filter === "whole" ? (
        <WholeLeague refresh={refresh} clubId={clubId} competitionId={competitionId} />
      ) : (
        <>
          <p className="muted small">Click a score for the match details, or "v" for a preview of a match to come.</p>
          <FixtureList rows={shown} clubId={clubId} />
        </>
      )}
    </>
  );
}

/** Every fixture of one league, a round at a time. */
function WholeLeague({ refresh, clubId, competitionId }: { refresh: number; clubId: Id; competitionId: Id }) {
  const [leagues, setLeagues] = useState<CompetitionRow[]>([]);
  const [comp, setComp] = useState<Id>(competitionId);
  const [rows, setRows] = useState<FixtureRow[]>([]);
  const [round, setRound] = useState<number | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  useEffect(() => {
    api.competitions().then((c) => setLeagues(c.filter((x) => x.kind === "league" && x.playable)));
  }, []);
  useEffect(() => {
    api.competitionFixtures(comp).then(setRows);
  }, [comp, refresh]);

  const rounds = useMemo(() => [...new Set(rows.map((f) => f.round))].sort((a, b) => a - b), [rows]);
  // Start on the next round still to be played (the last one once all are done).
  const current = useMemo(() => {
    const next = rows.filter((f) => f.home_goals === null).sort((a, b) => a.date.localeCompare(b.date))[0];
    return next ? next.round : rounds[rounds.length - 1] ?? null;
  }, [rows, rounds]);
  useEffect(() => setRound(null), [comp]);
  const r = round ?? current;
  const idx = r === null ? -1 : rounds.indexOf(r);
  const inRound = rows.filter((f) => f.round === r);
  const days = [...new Set(inRound.map((f) => f.date))].sort();
  const nations = useMemo(() => [...new Set(leagues.map((l) => l.nation_name))], [leagues]);
  const name = inRound[0]?.round_name ?? "";
  const played = inRound.filter((f) => f.home_goals !== null).length;

  return (
    <>
      {open !== null && <MatchDetailsDialog fixture={open} onClose={() => setOpen(null)} />}
      <div className="lf-bar">
        <select value={comp} onChange={(e) => setComp(Number(e.target.value))} aria-label="League">
          {nations.map((n) => (
            <optgroup key={n} label={n}>
              {leagues
                .filter((l) => l.nation_name === n)
                .map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
            </optgroup>
          ))}
        </select>
        <button className="ghost" disabled={idx <= 0} onClick={() => setRound(rounds[idx - 1])} aria-label="Previous round">
          ‹
        </button>
        <select className="lf-round" value={r ?? ""} onChange={(e) => setRound(Number(e.target.value))} aria-label="Round">
          {rounds.map((x) => {
            const f = rows.find((y) => y.round === x);
            return (
              <option key={x} value={x}>
                {f?.round_name ?? `Round ${x}`}
                {x === current ? " (next)" : ""}
              </option>
            );
          })}
        </select>
        <button className="ghost" disabled={idx < 0 || idx >= rounds.length - 1} onClick={() => setRound(rounds[idx + 1])} aria-label="Next round">
          ›
        </button>
        {r !== current && current !== null && (
          <button className="ghost" onClick={() => setRound(current)}>
            Back to the next round
          </button>
        )}
        <span className="muted small">
          {name} · {played} of {inRound.length} played · click a score for match details
        </span>
      </div>
      {rows.length === 0 && <p className="muted">No fixtures for this league yet.</p>}
      {days.map((d) => (
        <section key={d}>
          <div className="lf-day">{niceDate(d)}</div>
          <table className="lf-table fixtures">
            <tbody>
              {inRound
                .filter((f) => f.date === d)
                .map((f) => (
                  <tr key={f.id} className={f.home_id === clubId || f.away_id === clubId ? "mine" : ""}>
                    <td className="ko" data-tip={f.home_goals !== null ? "Full time" : f.kickoff_set ? "Kick-off confirmed" : "Kick-off still to be confirmed: the broadcasters pick their matches about five weeks ahead"}>
                      {f.home_goals !== null ? "FT" : f.kickoff_set ? f.kickoff : `${f.kickoff} TBC`}
                    </td>
                    <td className="num">
                      <ClubLink id={f.home_id} name={f.home} />
                    </td>
                    <td className="score">
                      <ScoreLink f={f} onOpen={setOpen} />
                    </td>
                    <td>
                      <ClubLink id={f.away_id} name={f.away} />
                    </td>
                    <td className="num muted">{f.attendance ? f.attendance.toLocaleString() : f.venue}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </section>
      ))}
    </>
  );
}
