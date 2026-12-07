import { useEffect, useState } from "react";
import { api, niceDate, ordinal, scoreText } from "../../api";
import type { MatchDetails, MatchLineupLine, ResultStatsView } from "../../types";
import Modal from "../../ui/Modal";
import { ClubLink, CompetitionLink, PlayerLink } from "../../ui/GameNav";
import { NationLink } from "../../intl/NationLink";
import ConditionsStrip from "../../components/ConditionsStrip";
import "./matchdetails.css";
import Visuals from "../../analytics/Visuals";

type View = "summary" | "stats" | "lineups" | "charts";

/**
 * Match details for one fixture. A played match shows goals, cards,
 * substitutions, team numbers and both line-ups with ratings; a match to
 * come shows kick-off, venue, forecast, referee, table places, form,
 * earlier meetings, leading scorers and who is missing.
 */
export default function MatchDetailsDialog({ fixture, onClose, intl }: { fixture: number; onClose: () => void; intl?: boolean }) {
  const [d, setD] = useState<MatchDetails | null>(null);
  const [error, setError] = useState("");
  const [view, setView] = useState<View>("summary");
  const [shown, setShown] = useState(fixture);
  useEffect(() => {
    setD(null);
    setView("summary");
    (intl ? api.intlMatchDetails(shown) : api.matchDetails(shown)).then(setD, (e) => setError(String(e)));
  }, [shown, intl]);

  const f = d?.fixture;
  return (
    <Modal onClose={onClose} size="wide" className="md-dialog" title={f ? `${f.home} ${f.home_goals !== null ? scoreText(f) : "v"} ${f.away}` : "Match details"}>
      {error && <p className="error">{error}</p>}
      {!d || !f ? (
        !error && <p className="muted">Loading…</p>
      ) : (
        <>
          <div className="md-head">
            <div className="md-side">
              {intl ? <NationLink code={f.home_kit.code} name={f.home} className="md-club" /> : <ClubLink id={f.home_id} name={f.home} className="md-club" />}
              {d.standing[0] && <small className="muted">{ordinal(d.standing[0].position)} · {d.standing[0].points} pts</small>}
            </div>
            <div className="md-score">
              {d.played ? (
                <>
                  <strong>
                    {f.home_goals}–{f.away_goals}
                  </strong>
                  {d.half_time && (
                    <small className="muted">
                      HT {d.half_time[0]}–{d.half_time[1]}
                      {f.extra_time && " · aet"}
                      {f.penalties && ` · ${f.penalties[0]}–${f.penalties[1]} pens`}
                    </small>
                  )}
                  {f.aggregate && (
                    <small className="muted">
                      Aggregate {f.aggregate[0]}–{f.aggregate[1]}
                    </small>
                  )}
                </>
              ) : (
                <>
                  <strong>{d.kickoff}</strong>
                  <small className="muted">{d.days_away === 0 ? "Today" : d.days_away === 1 ? "Tomorrow" : `In ${d.days_away} days`}</small>
                </>
              )}
            </div>
            <div className="md-side right">
              {intl ? <NationLink code={f.away_kit.code} name={f.away} className="md-club" /> : <ClubLink id={f.away_id} name={f.away} className="md-club" />}
              {d.standing[1] && <small className="muted">{ordinal(d.standing[1].position)} · {d.standing[1].points} pts</small>}
            </div>
          </div>
          <p className="md-meta muted small">
            <CompetitionLink id={f.competition_id} name={d.competition} /> · {f.round_name} · {d.day}
            {d.played ? "" : `, ${d.kickoff}`} · {d.venue}
            {d.played && f.attendance
              ? ` · Crowd ${f.attendance.toLocaleString()}${f.away_attendance ? ` (${f.away_attendance.toLocaleString()} away)` : ""}`
              : d.capacity
                ? ` · Holds ${d.capacity.toLocaleString()}`
                : ""}
          </p>
          {!d.played && d.kickoff_note && <p className="md-meta small muted">Kick-off: {d.kickoff_note}.</p>}

          {d.played && (
            <div className="tabs md-tabs" role="tablist">
              {(
                [
                  ["summary", "Summary"],
                  ["stats", "Team stats"],
                  ["lineups", "Line-ups and ratings"],
                  ["charts", "Charts"],
                ] as [View, string][]
              )
                .filter(([k]) => !(intl && k === "charts"))
                .map(([k, label]) => (
                <button key={k} className={view === k ? "active" : ""} onClick={() => setView(k)}>
                  {label}
                </button>
              ))}
            </div>
          )}

          {d.played ? (
            <>
              {view === "summary" && <PlayedSummary d={d} />}
              {view === "stats" && <StatsView d={d} />}
              {view === "lineups" && <Lineups d={d} />}
              {view === "charts" && <Visuals page="match" args={{ fixture: f.id }} />}
            </>
          ) : (
            <Preview d={d} />
          )}

          {d.meetings.length > 0 && (
            <section className="md-section">
              <h3>Earlier meetings</h3>
              <table className="md-meetings">
                <tbody>
                  {d.meetings.map((m, i) => (
                    <tr key={i} className={m.fixture_id ? "clickable" : ""} onClick={() => m.fixture_id && setShown(m.fixture_id)}>
                      <td className="muted">{niceDate(m.date)}</td>
                      <td className="muted">
                        <CompetitionLink id={m.competition_id} intlKey={m.intl_key} name={m.competition} />
                      </td>
                      <td className="num">{m.home}</td>
                      <td className="score">
                        {m.home_goals}–{m.away_goals}
                      </td>
                      <td>{m.away}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </section>
          )}
          {d.notes.map((n) => (
            <p key={n} className="muted small">
              {n}
            </p>
          ))}
        </>
      )}
    </Modal>
  );
}

function PlayedSummary({ d }: { d: MatchDetails }) {
  type Line = { minute: number; stoppage?: number; team: number; key: string; body: JSX.Element };
  const lines: Line[] = [];
  d.goals.forEach((g, i) =>
    lines.push({
      minute: g.minute,
      stoppage: g.stoppage,
      team: g.team,
      key: `g${i}`,
      body: (
        <>
          <span className="md-ico goal" aria-label="Goal">
            ⚽
          </span>
          <PlayerLink id={g.player_id} name={g.player} />
          {g.penalty && <small className="muted"> (pen)</small>}
          {g.own_goal && <small className="muted"> (og)</small>}
          {g.assist && g.assist_id && (
            <small className="muted">
              {" "}
              assist <PlayerLink id={g.assist_id} name={g.assist} />
            </small>
          )}
          <strong className="md-running">
            {" "}
            {g.score[0]}–{g.score[1]}
          </strong>
        </>
      ),
    }),
  );
  d.events.forEach((e, i) =>
    lines.push({
      minute: e.minute,
      team: e.team,
      key: `e${i}`,
      body:
        e.kind === "sub" ? (
          <>
            <span className="md-ico sub" aria-label="Substitution">
              ⇄
            </span>
            {e.other && e.other_id ? <PlayerLink id={e.other_id} name={e.other} /> : "?"} <small className="muted">on for</small>{" "}
            <PlayerLink id={e.player_id} name={e.player} />
          </>
        ) : (
          <>
            <span className={`md-ico ${e.kind}`} aria-label={e.kind} />
            <PlayerLink id={e.player_id} name={e.player} />
            {e.kind === "injury" && <small className="muted"> injured</small>}
          </>
        ),
    }),
  );
  lines.sort((a, b) => a.minute - b.minute || (a.stoppage ?? 0) - (b.stoppage ?? 0));
  const potm = d.player_of_match;
  return (
    <>
      {lines.length === 0 ? (
        <p className="muted">A quiet one: no goals, cards or changes recorded.</p>
      ) : (
        <ol className="md-timeline">
          {lines.map((l) => (
            <li key={l.key} className={l.team === 0 ? "home" : "away"}>
              <span className="md-min">{l.stoppage ? `${l.minute}+${l.stoppage}` : l.minute}'</span>
              <span className="md-what">{l.body}</span>
            </li>
          ))}
        </ol>
      )}
      <div className="md-strip">
        {potm && (
          <span className="cond-chip" data-tip="Highest-rated player in the match">
            Player of the match: <PlayerLink id={potm.id} name={potm.name} /> ({potm.rating.toFixed(1)})
          </span>
        )}
        {d.stats && (
          <span className="cond-chip" data-tip="Expected goals: how many goals the chances were worth">
            xG {d.stats[0].xg.toFixed(2)} – {d.stats[1].xg.toFixed(2)}
          </span>
        )}
        {d.formations && (
          <span className="cond-chip">
            {d.formations[0]} v {d.formations[1]}
          </span>
        )}
      </div>
      {d.conditions && <ConditionsStrip c={d.conditions} advice={false} compact />}
    </>
  );
}

const STAT_ROWS: [keyof ResultStatsView, string, (v: number) => string][] = [
  ["possession", "Possession", (v) => `${Math.round(v)}%`],
  ["shots", "Shots", String],
  ["on_target", "On target", String],
  ["xg", "Expected goals (xG)", (v) => v.toFixed(2)],
  ["passes", "Passes", String],
  ["pass_pct", "Pass completion", (v) => `${Math.round(v)}%`],
  ["tackles", "Tackles", String],
  ["fouls", "Fouls", String],
  ["corners", "Corners", String],
];

function StatsView({ d }: { d: MatchDetails }) {
  if (!d.stats) return <p className="muted">Team numbers were not kept for this match.</p>;
  const [h, a] = d.stats;
  const rows = STAT_ROWS.map(([k, label, fmt]) => ({ label, hv: h[k], av: a[k], fmt }));
  if (d.events.length > 0) {
    rows.push({ label: "Yellow cards", hv: d.cards[0][0], av: d.cards[1][0], fmt: String });
    rows.push({ label: "Red cards", hv: d.cards[0][1], av: d.cards[1][1], fmt: String });
  }
  return (
    <table className="md-stats">
      <tbody>
        {rows.map((r) => {
          const total = r.hv + r.av || 1;
          return (
            <tr key={r.label}>
              <td className="num strong">{r.fmt(r.hv)}</td>
              <td className="md-bar-cell">
                <div className="md-label">{r.label}</div>
                <div className="md-bars">
                  <span className="home" style={{ width: `${(r.hv / total) * 100}%` }} />
                  <span className="away" style={{ width: `${(r.av / total) * 100}%` }} />
                </div>
              </td>
              <td className="strong">{r.fmt(r.av)}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

function plural(n: number, word: string) {
  return `${n} ${word}${n === 1 ? "" : "s"}`;
}

function ratingTone(r: number) {
  return r >= 7.5 ? "good" : r >= 6.5 ? "" : r >= 6 ? "ok" : "bad";
}

function LineupTable({ title, rows, formation }: { title: string; rows: MatchLineupLine[]; formation?: string }) {
  const starters = rows.filter((r) => r.started);
  const subs = rows.filter((r) => !r.started);
  const line = (p: MatchLineupLine) => (
    <tr key={p.id}>
      <td className="num muted">{p.number || ""}</td>
      <td>
        <span className={`pos pos-${p.position}`}>{p.position}</span> <PlayerLink id={p.id} name={p.name} />
        {p.goals > 0 && <span className="md-tag"> {"⚽".repeat(Math.min(p.goals, 4))}</span>}
        {p.assists > 0 && <small className="muted"> {p.assists}A</small>}
        {p.yellow && <span className="md-ico yellow small" aria-label="Yellow card" />}
        {p.red && <span className="md-ico red small" aria-label="Red card" />}
        {p.off !== null && <small className="muted"> off {p.off}'</small>}
        {p.on !== null && <small className="muted"> on {p.on}'</small>}
      </td>
      <td className="num muted">{p.minutes}'</td>
      <td className={`num strong md-rating tone-${p.rating > 0 ? ratingTone(p.rating) : ""}`}>{p.rating > 0 ? p.rating.toFixed(1) : "–"}</td>
    </tr>
  );
  return (
    <section className="md-lineup">
      <h3>
        {title} {formation && <small className="muted">{formation}</small>}
      </h3>
      <table>
        <tbody>
          {starters.map(line)}
          {subs.length > 0 && (
            <tr className="md-subhead">
              <td colSpan={4} className="muted small">
                Substitutes used
              </td>
            </tr>
          )}
          {subs.map(line)}
        </tbody>
      </table>
    </section>
  );
}

function Lineups({ d }: { d: MatchDetails }) {
  if (d.lineups[0].length === 0 && d.lineups[1].length === 0) return <p className="muted">Line-ups were not kept for this match.</p>;
  return (
    <div className="md-two">
      <LineupTable title={d.fixture.home} rows={d.lineups[0]} formation={d.formations?.[0]} />
      <LineupTable title={d.fixture.away} rows={d.lineups[1]} formation={d.formations?.[1]} />
    </div>
  );
}

function Form({ form }: { form: string }) {
  if (!form) return <span className="muted">–</span>;
  return (
    <span className="md-form">
      {form.split("").map((c, i) => (
        <span key={i} className={`md-f md-f-${c.toLowerCase()}`}>
          {c}
        </span>
      ))}
    </span>
  );
}

function Preview({ d }: { d: MatchDetails }) {
  const f = d.fixture;
  const side = (i: 0 | 1) => {
    const s = d.standing[i];
    return (
      <section className="md-lineup">
        <h3>{i === 0 ? f.home : f.away}</h3>
        {s ? (
          <p className="small">
            {ordinal(s.position)} in the league, {s.points} points from {s.played} · scored {s.goals_for}, conceded {s.goals_against}
            <br />
            Form <Form form={s.form} />
          </p>
        ) : (
          <p className="muted small">Not in a league table this season.</p>
        )}
        <h4>Leading scorers</h4>
        {d.scorers[i].length === 0 ? (
          <p className="muted small">No goals yet.</p>
        ) : (
          <ul className="md-list">
            {d.scorers[i].map((p) => (
              <li key={p.id}>
                <PlayerLink id={p.id} name={p.name} /> <span className="muted small">{plural(p.goals, "goal")}, {plural(p.assists, "assist")}</span>
              </li>
            ))}
          </ul>
        )}
        <h4>Missing</h4>
        {d.absent[i].length === 0 ? (
          <p className="muted small">Nobody injured or suspended.</p>
        ) : (
          <ul className="md-list">
            {d.absent[i].map((p) => (
              <li key={p.id}>
                <PlayerLink id={p.id} name={p.name} /> <span className="muted small">{p.reason}</span>
              </li>
            ))}
          </ul>
        )}
      </section>
    );
  };
  return (
    <>
      {d.conditions ? (
        <ConditionsStrip c={d.conditions} confidence={d.forecast_confidence ?? undefined} compact />
      ) : null}
      {d.conditions && !d.referee_known && <p className="muted small">The referee is named two days before the match.</p>}
      <div className="md-two">
        {side(0)}
        {side(1)}
      </div>
    </>
  );
}
