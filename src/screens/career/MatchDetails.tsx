import { useEffect, useState, type CSSProperties } from "react";
import { api, niceDate, ordinal, scoreText } from "../../api";
import type { KitView, MatchDetails, MatchLineupLine, MatchMeeting, ResultStatsView } from "../../types";
import Modal from "../../ui/Modal";
import { ClubLink, CompetitionLink, PlayerLink } from "../../ui/GameNav";
import { NationLink } from "../../intl/NationLink";
import ConditionsStrip from "../../components/ConditionsStrip";
import Crest from "../../components/Crest";
import "./matchdetails.css";
import Visuals from "../../analytics/Visuals";

type View = "summary" | "stats" | "lineups" | "charts";

function parseHexRgb(hex: string): [number, number, number] | null {
  const clean = hex.replace("#", "").trim();
  if (clean.length !== 6) return null;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return null;
  return [r, g, b];
}

function colorDistance(a: string, b: string): number {
  const ra = parseHexRgb(a);
  const rb = parseHexRgb(b);
  if (!ra || !rb) return 999;
  const dr = ra[0] - rb[0];
  const dg = ra[1] - rb[1];
  const db = ra[2] - rb[2];
  return Math.sqrt(dr * dr + dg * dg + db * db);
}

/** Pick distinct bar colours when two clubs share a similar primary kit colour. */
function distinctClubAccent(homeKit: KitView, awayKit: KitView): [string, string] {
  const home = homeKit.primary || "#38bdf8";
  let away = awayKit.primary || "#f43f5e";
  if (colorDistance(home, away) < 95) {
    if (awayKit.secondary && colorDistance(home, awayKit.secondary) >= 95) {
      away = awayKit.secondary;
    } else {
      away = "#94a3b8";
    }
  }
  return [home, away];
}

function summarizeMeetings(meetings: MatchMeeting[], homeName: string, awayName: string) {
  let homeWins = 0;
  let awayWins = 0;
  let draws = 0;
  for (const m of meetings) {
    if (m.home_goals === m.away_goals) {
      draws += 1;
    } else {
      const winner = m.home_goals > m.away_goals ? m.home : m.away;
      if (winner === homeName) homeWins += 1;
      else if (winner === awayName) awayWins += 1;
    }
  }
  return { homeWins, awayWins, draws };
}

function absentTone(reason: string): "bad" | "warn" {
  const lower = reason.toLowerCase();
  if (lower.includes("suspend") || lower.includes("ban") || lower.includes("doubt") || lower.includes("intl") || lower.includes("international")) {
    return "warn";
  }
  return "bad";
}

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
        <MatchDetailsContent d={d} intl={intl} view={view} onView={setView} onSelectFixture={setShown} />
      )}
    </Modal>
  );
}

export function MatchDetailsContent({
  d,
  intl,
  view,
  onView,
  onSelectFixture,
}: {
  d: MatchDetails;
  intl?: boolean;
  view: View;
  onView: (v: View) => void;
  onSelectFixture: (id: number) => void;
}) {
  const f = d.fixture;
  const [homeAccent, awayAccent] = distinctClubAccent(f.home_kit, f.away_kit);
  const heroStyle = {
    "--md-home": homeAccent,
    "--md-away": awayAccent,
  } as CSSProperties;

  const h2h = d.meetings.length > 0 ? summarizeMeetings(d.meetings, f.home, f.away) : null;
  const countdownText =
    d.days_away === 0 ? "Today" : d.days_away === 1 ? "Tomorrow" : d.days_away > 1 ? `In ${d.days_away} days` : "Upcoming";

  return (
    <div className="md-v4-root" style={heroStyle}>
      {/* ==================== BROADCAST HERO MATCHUP ==================== */}
      <header className={`md-hero ${d.played ? "is-played" : "is-preview"}`}>
        <div className="md-hero-top">
          <span className="md-hero-comp">
            <CompetitionLink id={f.competition_id} name={d.competition} />
            <span className="md-dot" aria-hidden="true">·</span>
            <span>{f.round_name}</span>
          </span>
          <span className="md-hero-venue">
            <span>{d.day}{d.played ? "" : `, ${d.kickoff}`}</span>
            <span className="md-dot" aria-hidden="true">·</span>
            <span>{d.venue}</span>
            {d.played && f.attendance ? (
              <>
                <span className="md-dot" aria-hidden="true">·</span>
                <span className="num">
                  Crowd {f.attendance.toLocaleString()}
                  {f.away_attendance ? ` (${f.away_attendance.toLocaleString()} away)` : ""}
                </span>
              </>
            ) : d.capacity ? (
              <>
                <span className="md-dot" aria-hidden="true">·</span>
                <span className="num">Holds {d.capacity.toLocaleString()}</span>
              </>
            ) : null}
          </span>
        </div>

        <div className="md-hero-grid">
          <div className="md-hero-side home">
            <div className="md-hero-team-copy">
              {intl ? (
                <NationLink code={f.home_kit.code} name={f.home} className="md-club" />
              ) : (
                <ClubLink id={f.home_id} name={f.home} className="md-club" />
              )}
              {d.standing[0] && (
                <div className="md-hero-sub">
                  <span className="num">
                    {ordinal(d.standing[0].position)} · {d.standing[0].points} pts
                  </span>
                  {d.standing[0].form && <Form form={d.standing[0].form} />}
                </div>
              )}
            </div>
            <div className="md-hero-crest">
              <Crest
                club={intl ? undefined : f.home_id}
                seed={f.home_kit.crest}
                primary={f.home_kit.primary}
                secondary={f.home_kit.secondary}
                code={f.home_kit.code}
                size={46}
              />
            </div>
          </div>

          <div className="md-hero-center">
            {d.played ? (
              <>
                <div className="md-hero-score">
                  <span>{f.home_goals}</span>
                  <span className="md-score-sep">–</span>
                  <span>{f.away_goals}</span>
                </div>
                <div className="md-hero-status">
                  {f.penalties
                    ? `FT · ${f.penalties[0]}–${f.penalties[1]} pens`
                    : f.extra_time
                      ? "AET"
                      : "Full Time"}
                  {d.half_time ? ` · HT ${d.half_time[0]}–${d.half_time[1]}` : ""}
                </div>
                {f.aggregate && (
                  <div className="md-hero-agg">
                    Aggregate {f.aggregate[0]}–{f.aggregate[1]}
                  </div>
                )}
              </>
            ) : (
              <>
                <div className="md-hero-kickoff">{d.kickoff}</div>
                <div className="md-hero-status">{countdownText}</div>
              </>
            )}
          </div>

          <div className="md-hero-side away">
            <div className="md-hero-crest">
              <Crest
                club={intl ? undefined : f.away_id}
                seed={f.away_kit.crest}
                primary={f.away_kit.primary}
                secondary={f.away_kit.secondary}
                code={f.away_kit.code}
                size={46}
              />
            </div>
            <div className="md-hero-team-copy">
              {intl ? (
                <NationLink code={f.away_kit.code} name={f.away} className="md-club" />
              ) : (
                <ClubLink id={f.away_id} name={f.away} className="md-club" />
              )}
              {d.standing[1] && (
                <div className="md-hero-sub">
                  {d.standing[1].form && <Form form={d.standing[1].form} />}
                  <span className="num">
                    {ordinal(d.standing[1].position)} · {d.standing[1].points} pts
                  </span>
                </div>
              )}
            </div>
          </div>
        </div>

        {!d.played && d.kickoff_note && (
          <div className="md-hero-foot">
            Kick-off: {d.kickoff_note}.
          </div>
        )}
      </header>

      {/* ==================== PLAYED VIEW TABS ==================== */}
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
            .map(([k, lbl]) => (
              <button key={k} type="button" role="tab" aria-selected={view === k} className={view === k ? "active" : ""} onClick={() => onView(k)}>
                {lbl}
              </button>
            ))}
        </div>
      )}

      {/* ==================== MAIN CONTENT ==================== */}
      {d.played ? (
        <>
          {view === "summary" && <PlayedSummary d={d} />}
          {view === "stats" && <StatsView d={d} />}
          {view === "lineups" && <Lineups d={d} intl={intl} />}
          {view === "charts" && <Visuals page="match" args={{ fixture: f.id }} />}
        </>
      ) : (
        <Preview d={d} intl={intl} />
      )}

      {/* ==================== EARLIER MEETINGS (H2H) ==================== */}
      {d.meetings.length > 0 && (
        <section className="md-section md-card">
          <div className="md-section-head">
            <h3>Earlier meetings</h3>
            {h2h && (
              <span className="md-h2h-tally num">
                {f.home} {h2h.homeWins}W · {h2h.draws}D · {h2h.awayWins}W {f.away}
              </span>
            )}
          </div>
          <table className="md-meetings">
            <tbody>
              {d.meetings.map((m, i) => (
                <tr key={i} className={m.fixture_id ? "clickable" : ""} onClick={() => m.fixture_id && onSelectFixture(m.fixture_id)}>
                  <td className="muted num">{niceDate(m.date)}</td>
                  <td className="muted">
                    <CompetitionLink id={m.competition_id} intlKey={m.intl_key} name={m.competition} />
                  </td>
                  <td className={`num ${m.home_goals > m.away_goals ? "strong" : ""}`}>{m.home}</td>
                  <td className="score">
                    {m.home_goals}–{m.away_goals}
                  </td>
                  <td className={m.away_goals > m.home_goals ? "strong" : ""}>{m.away}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      {d.notes.length > 0 && (
        <div className="md-notes">
          {d.notes.map((n) => (
            <p key={n} className="muted small">
              {n}
            </p>
          ))}
        </div>
      )}
    </div>
  );
}

function PlayedSummary({ d }: { d: MatchDetails }) {
  type Line = { minute: number; stoppage?: number; team: number; key: string; isGoal?: boolean; body: JSX.Element };
  const lines: Line[] = [];
  d.goals.forEach((g, i) =>
    lines.push({
      minute: g.minute,
      stoppage: g.stoppage,
      team: g.team,
      key: `g${i}`,
      isGoal: true,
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
      {(potm || d.stats || d.formations) && (
        <div className="md-telemetry-bar">
          {potm && (
            <div className="md-telemetry-item" data-tip="Highest-rated player in the match">
              <span className="md-telemetry-k">Player of the match</span>
              <span className="md-telemetry-v">
                <PlayerLink id={potm.id} name={potm.name} />{" "}
                <strong className="md-rating tone-good num">{potm.rating.toFixed(1)}</strong>
              </span>
            </div>
          )}
          {d.stats && (
            <div className="md-telemetry-item" data-tip="Expected goals: how many goals the chances were worth">
              <span className="md-telemetry-k">Expected goals (xG)</span>
              <strong className="md-telemetry-v">
                {d.stats[0].xg.toFixed(2)} – {d.stats[1].xg.toFixed(2)}
              </strong>
            </div>
          )}
          {d.formations && (
            <div className="md-telemetry-item">
              <span className="md-telemetry-k">Formations</span>
              <strong className="md-telemetry-v">
                {d.formations[0]} v {d.formations[1]}
              </strong>
            </div>
          )}
        </div>
      )}

      <section className="md-card md-timeline-card">
        <div className="md-section-head">
          <h3>Match timeline</h3>
          <span className="muted small num">{lines.length} {lines.length === 1 ? "key event" : "key events"}</span>
        </div>
        {lines.length === 0 ? (
          <p className="muted small">A quiet one: no goals, cards or changes recorded.</p>
        ) : (
          <ol className="md-timeline">
            {lines.map((l) => (
              <li key={l.key} className={`${l.team === 0 ? "home" : "away"} ${l.isGoal ? "is-goal" : ""}`}>
                <span className="md-min">{l.stoppage ? `${l.minute}+${l.stoppage}` : l.minute}'</span>
                <span className="md-what">{l.body}</span>
              </li>
            ))}
          </ol>
        )}
      </section>

      {d.conditions && (
        <div className="md-cond-card">
          <ConditionsStrip c={d.conditions} advice={false} compact />
        </div>
      )}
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
  const rows = STAT_ROWS.map(([k, lbl, fmt]) => ({ label: lbl, hv: h[k], av: a[k], fmt }));
  if (d.events.length > 0) {
    rows.push({ label: "Yellow cards", hv: d.cards[0][0], av: d.cards[1][0], fmt: String });
    rows.push({ label: "Red cards", hv: d.cards[0][1], av: d.cards[1][1], fmt: String });
  }
  return (
    <section className="md-card md-stats-card">
      <table className="md-stats">
        <tbody>
          {rows.map((r) => {
            const total = r.hv + r.av || 1;
            const hLead = r.hv > r.av;
            const aLead = r.av > r.hv;
            return (
              <tr key={r.label}>
                <td className={`num ${hLead ? "strong md-stat-lead" : "muted"}`}>{r.fmt(r.hv)}</td>
                <td className="md-bar-cell">
                  <div className="md-label">{r.label}</div>
                  <div className="md-bars">
                    <span className="home" style={{ width: `${(r.hv / total) * 100}%` }} />
                    <span className="away" style={{ width: `${(r.av / total) * 100}%` }} />
                  </div>
                </td>
                <td className={`num ${aLead ? "strong md-stat-lead" : "muted"}`}>{r.fmt(r.av)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}

function ratingTone(r: number) {
  return r >= 7.5 ? "good" : r >= 6.5 ? "" : r >= 6 ? "ok" : "bad";
}

function LineupTable({
  title,
  kit,
  clubId,
  rows,
  formation,
  sideClass,
}: {
  title: string;
  kit: KitView;
  clubId?: number;
  rows: MatchLineupLine[];
  formation?: string;
  sideClass: "home" | "away";
}) {
  const starters = rows.filter((r) => r.started);
  const subs = rows.filter((r) => !r.started);
  const line = (p: MatchLineupLine) => (
    <tr key={p.id}>
      <td className="num muted md-lu-num">{p.number || ""}</td>
      <td className="md-lu-player">
        <span className={`pos pos-${p.position}`}>{p.position}</span> <PlayerLink id={p.id} name={p.name} />
        {p.goals > 0 && <span className="md-tag"> {"⚽".repeat(Math.min(p.goals, 4))}</span>}
        {p.assists > 0 && <small className="muted"> {p.assists}A</small>}
        {p.yellow && <span className="md-ico yellow small" aria-label="Yellow card" />}
        {p.red && <span className="md-ico red small" aria-label="Red card" />}
        {p.off !== null && <small className="muted"> off {p.off}'</small>}
        {p.on !== null && <small className="muted"> on {p.on}'</small>}
      </td>
      <td className="num muted md-lu-min">{p.minutes}'</td>
      <td className={`num strong md-rating tone-${p.rating > 0 ? ratingTone(p.rating) : ""}`}>{p.rating > 0 ? p.rating.toFixed(1) : "–"}</td>
    </tr>
  );
  return (
    <section className={`md-dossier md-lineup is-${sideClass}`}>
      <div className="md-dossier-head">
        <div className="md-dossier-club">
          <Crest club={clubId} seed={kit.crest} primary={kit.primary} secondary={kit.secondary} code={kit.code} size={22} />
          <h3>{title}</h3>
        </div>
        {formation && <span className="md-dossier-meta num">{formation}</span>}
      </div>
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

function Lineups({ d, intl }: { d: MatchDetails; intl?: boolean }) {
  if (d.lineups[0].length === 0 && d.lineups[1].length === 0) return <p className="muted">Line-ups were not kept for this match.</p>;
  return (
    <div className="md-two">
      <LineupTable
        title={d.fixture.home}
        kit={d.fixture.home_kit}
        clubId={intl ? undefined : d.fixture.home_id}
        rows={d.lineups[0]}
        formation={d.formations?.[0]}
        sideClass="home"
      />
      <LineupTable
        title={d.fixture.away}
        kit={d.fixture.away_kit}
        clubId={intl ? undefined : d.fixture.away_id}
        rows={d.lineups[1]}
        formation={d.formations?.[1]}
        sideClass="away"
      />
    </div>
  );
}

function Form({ form }: { form: string }) {
  if (!form) return <span className="muted">–</span>;
  return (
    <span className="md-form" aria-label={`Recent form ${form}`}>
      {form.split("").map((c, i) => (
        <span key={i} className={`md-f md-f-${c.toLowerCase()}`}>
          {c}
        </span>
      ))}
    </span>
  );
}

function Preview({ d, intl }: { d: MatchDetails; intl?: boolean }) {
  const f = d.fixture;
  const side = (i: 0 | 1) => {
    const s = d.standing[i];
    const kit = i === 0 ? f.home_kit : f.away_kit;
    const clubName = i === 0 ? f.home : f.away;
    const clubId = intl ? undefined : i === 0 ? f.home_id : f.away_id;
    const gd = s ? s.goals_for - s.goals_against : 0;

    return (
      <section className={`md-dossier is-${i === 0 ? "home" : "away"}`}>
        <div className="md-dossier-head">
          <div className="md-dossier-club">
            <Crest club={clubId} seed={kit.crest} primary={kit.primary} secondary={kit.secondary} code={kit.code} size={22} />
            <h3>{clubName}</h3>
          </div>
          {s?.form && <Form form={s.form} />}
        </div>

        {s ? (
          <div className="md-kpi-row" aria-label={`${clubName} league snapshot`}>
            <div className="md-kpi">
              <span className="md-kpi-k">Pos</span>
              <strong className="md-kpi-v num">{ordinal(s.position)}</strong>
            </div>
            <div className="md-kpi">
              <span className="md-kpi-k">Pts</span>
              <strong className="md-kpi-v num">{s.points}</strong>
            </div>
            <div className="md-kpi">
              <span className="md-kpi-k">Pld</span>
              <strong className="md-kpi-v num">{s.played}</strong>
            </div>
            <div className="md-kpi">
              <span className="md-kpi-k">GF / GA</span>
              <strong className="md-kpi-v num">
                {s.goals_for}/{s.goals_against}
                <small className={`md-gd ${gd > 0 ? "pos" : gd < 0 ? "neg" : ""}`}>
                  {gd > 0 ? `+${gd}` : gd}
                </small>
              </strong>
            </div>
          </div>
        ) : (
          <p className="muted small md-dossier-empty">Not in a league table this season.</p>
        )}

        <div className="md-dossier-block">
          <h4>Leading scorers</h4>
          {d.scorers[i].length === 0 ? (
            <p className="muted small md-dossier-empty">No goals scored yet this season.</p>
          ) : (
            <ul className="md-list">
              {d.scorers[i].map((p) => (
                <li key={p.id} className="md-list-row">
                  <PlayerLink id={p.id} name={p.name} />
                  <span className="md-list-stat num">
                    <strong>{p.goals}G</strong>
                    {p.assists > 0 ? <span className="muted"> · {p.assists}A</span> : null}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="md-dossier-block">
          <h4>Availability</h4>
          {d.absent[i].length === 0 ? (
            <p className="md-avail-ok">Full squad available</p>
          ) : (
            <ul className="md-list">
              {d.absent[i].map((p) => (
                <li key={p.id} className="md-list-row">
                  <PlayerLink id={p.id} name={p.name} />
                  <span className={`md-absent-reason tone-${absentTone(p.reason)}`}>{p.reason}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>
    );
  };

  return (
    <>
      {d.conditions && (
        <div className="md-cond-card">
          <ConditionsStrip c={d.conditions} confidence={d.forecast_confidence ?? undefined} compact />
          {!d.referee_known && (
            <p className="muted small md-cond-foot">The referee is named two days before the match.</p>
          )}
        </div>
      )}
      <div className="md-two">
        {side(0)}
        {side(1)}
      </div>
    </>
  );
}
