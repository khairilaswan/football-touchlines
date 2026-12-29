import { Fragment, useEffect, useMemo, useState } from "react";
import { niceDate } from "../api";
import { statApi } from "./api";
import Picker, { type PickItem } from "./Picker";
import type { MatchRow, PlayerMode, Query, QueryResult, SavedView, StatLabView, Summary } from "./types";
import { DEFAULT_QUERY } from "./types";

const MODES: [PlayerMode, string, string][] = [
  ["played", "played", "Took part, from the start or off the bench"],
  ["started", "started", "In the starting eleven"],
  ["sub", "came off the bench", "Came on as a substitute"],
  ["not_played", "did not play", "Not on the pitch at all"],
  ["not_started", "did not start", "On the bench or left out"],
  ["scored", "scored", "Scored at least once"],
  ["assisted", "set up a goal", "Made at least one assist"],
  ["on_pitch", "was on the pitch", "Counts only the minutes he was on: goals while he played"],
  ["off_pitch", "was off the pitch", "Counts only the minutes he was not on"],
];

const WINDOWS: [string, number, number][] = [
  ["Whole match", 0, 120],
  ["0-15", 0, 15],
  ["16-30", 16, 30],
  ["31-45", 31, 45],
  ["1st half", 0, 45],
  ["2nd half", 46, 90],
  ["Last 15", 76, 90],
  ["Extra time", 91, 120],
];

const FOCUS: [Query["focus"], string, string][] = [
  ["results", "Results", "Wins, draws and defeats"],
  ["scored", "Goals scored", "When and how often we score"],
  ["conceded", "Goals conceded", "When and how often we let goals in"],
];

function Select({ value, onChange, options }: { value: string; onChange: (v: string) => void; options: [string, string][] }) {
  return (
    <select className="sf-select" value={value} onChange={(e) => onChange(e.target.value)}>
      {options.map(([v, l]) => (
        <option key={v} value={v}>
          {l}
        </option>
      ))}
    </select>
  );
}

function Field({ label, tip, children }: { label: string; tip?: string; children: React.ReactNode }) {
  return (
    <label className="sf-field">
      <span className="sf-field-label" data-tip={tip}>
        {label}
      </span>
      {children}
    </label>
  );
}

/** How many filters differ from the plain question. */
function changed(q: Query): number {
  const d = DEFAULT_QUERY;
  let n = q.players.length;
  for (const k of ["season", "competition", "venue", "formation", "opponent", "opp_shape", "result", "half_time", "first_goal", "state"] as const) {
    if (q[k] !== d[k]) n++;
  }
  if (q.from !== d.from || q.to !== d.to) n++;
  return n;
}

export default function Finder({
  view,
  query,
  setQuery,
  onPlayer,
  onSaved,
}: {
  view: StatLabView;
  query: Query;
  setQuery: (q: Query) => void;
  onPlayer: (id: number) => void;
  onSaved: (s: SavedView[]) => void;
}) {
  const [result, setResult] = useState<QueryResult | null>(null);
  const [error, setError] = useState("");
  const [saveName, setSaveName] = useState<string | null>(null);
  const [savedNote, setSavedNote] = useState("");

  useEffect(() => {
    let cancelled = false;
    const t = setTimeout(() => {
      statApi
        .query(query)
        .then((r) => {
          if (cancelled) return;
          setResult(r);
          setError("");
        })
        .catch((e) => {
          if (cancelled) return;
          setError(String(e));
        });
    }, 120);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [query]);

  const set = (patch: Partial<Query>) => {
    setSavedNote("");
    setQuery({ ...query, ...patch });
  };

  const players: PickItem[] = useMemo(
    () =>
      view.players.map((p) => ({
        value: String(p.id),
        label: p.name,
        detail: `${p.position || "—"} · ${p.apps} apps${p.goals ? ` · ${p.goals} ${p.goals === 1 ? "goal" : "goals"}` : ""}`,
        group: p.current ? "Current squad" : "Former players",
      })),
    [view.players],
  );
  const opponents: PickItem[] = useMemo(
    () => [
      { value: "any", label: "Any opponent" },
      { value: "stronger", label: "Stronger sides", detail: "Higher reputation than us", group: "By strength" },
      { value: "similar", label: "Sides of our level", group: "By strength" },
      { value: "weaker", label: "Weaker sides", detail: "Lower reputation than us", group: "By strength" },
      ...view.opponents.map((o) => ({ ...o, group: "Clubs" })),
    ],
    [view.opponents],
  );
  const shapes = (list: { value: string; label: string; detail?: string }[]): [string, string][] => [
    ["any", "Any shape"],
    ["back:3", "Back three"],
    ["back:4", "Back four"],
    ["back:5", "Back five"],
    ...list.map((o) => [o.value, `${o.label}${o.detail ? `  (${o.detail})` : ""}`] as [string, string]),
  ];
  const windowIdx = WINDOWS.findIndex(([, a, b]) => a === query.from && b === query.to);
  const custom = windowIdx < 0;

  const save = () => {
    if (saveName === null) {
      setSaveName(result?.headline.replace(/\.$/, "") ?? "");
      return;
    }
    statApi
      .save(saveName, query)
      .then((s) => {
        onSaved(s);
        setSaveName(null);
        setError("");
        setSavedNote("Saved. It shows on the Insights tab and updates after every match.");
      })
      .catch((e) => setError(String(e)));
  };

  return (
    <div className="sf-finder">
      <aside className="card sf-builder">
        <div className="sf-builder-head">
          <h3>Build a question</h3>
          {changed(query) > 0 && (
            <button className="link" onClick={() => setQuery({ ...DEFAULT_QUERY, focus: query.focus })}>
              Clear filters ({changed(query)})
            </button>
          )}
        </div>

        <div className="sf-group">
          <h5>Show me</h5>
          <div className="sf-seg full">
            {FOCUS.map(([k, l, t]) => (
              <button key={k} className={query.focus === k ? "on" : ""} onClick={() => set({ focus: k })} data-tip={t}>
                {l}
              </button>
            ))}
          </div>
        </div>

        <div className="sf-group">
          <h5>Which matches</h5>
          <Field label="Season">
            <Select value={query.season} onChange={(season) => set({ season })} options={view.seasons.map((s) => [s.value, s.label])} />
          </Field>
          <Field label="Competition">
            <Select
              value={query.competition}
              onChange={(competition) => set({ competition })}
              options={[
                ["competitive", "All competitive matches"],
                ["league", "League"],
                ["cup", "Domestic cups"],
                ["continental", "Continental"],
                ["playoff", "Play-offs"],
                ["friendly", "Friendlies"],
                ["all", "Everything incl. friendlies"],
                ...view.competitions.map((c) => [c.value, `${c.label}  (${c.detail})`] as [string, string]),
              ]}
            />
          </Field>
          <Field label="Venue">
            <div className="sf-seg">
              {[
                ["any", "Any"],
                ["home", "Home"],
                ["away", "Away"],
                ["neutral", "Neutral"],
              ].map(([k, l]) => (
                <button key={k} className={query.venue === k ? "on" : ""} onClick={() => set({ venue: k })}>
                  {l}
                </button>
              ))}
            </div>
          </Field>
          <Field label="Opponent">
            <Picker items={opponents} value={query.opponent} onChange={(opponent) => set({ opponent })} placeholder="Any opponent" />
          </Field>
        </div>

        <div className="sf-group">
          <h5>Players</h5>
          {query.players.map((c, i) => (
            <div className="sf-player-cond" key={i}>
              <Picker items={players} value={String(c.player)} onChange={(v) => set({ players: query.players.map((x, j) => (j === i ? { ...x, player: Number(v) } : x)) })} placeholder="Choose a player" />
              <select
                className="sf-select"
                value={c.mode}
                onChange={(e) => set({ players: query.players.map((x, j) => (j === i ? { ...x, mode: e.target.value as PlayerMode } : x)) })}
                title={MODES.find((m) => m[0] === c.mode)?.[2]}
              >
                {MODES.map(([k, l]) => (
                  <option key={k} value={k}>
                    {l}
                  </option>
                ))}
              </select>
              <button className="sf-x" onClick={() => set({ players: query.players.filter((_, j) => j !== i) })} aria-label="Remove">
                ×
              </button>
            </div>
          ))}
          {query.players.length < 4 && view.players.length > 0 && (
            <button className="sf-add" onClick={() => set({ players: [...query.players, { player: view.players[0].id, mode: "played" }] })}>
              + Add a player condition
            </button>
          )}
        </div>

        <div className="sf-group">
          <h5>Tactics</h5>
          <Field label="Our shape" tip="Back three, four or five go by the shape without the ball when you set one; a named formation is the kick-off shape.">
            <Select value={query.formation} onChange={(formation) => set({ formation })} options={shapes(view.formations)} />
          </Field>
          <Field label="Their shape">
            <Select value={query.opp_shape} onChange={(opp_shape) => set({ opp_shape })} options={shapes(view.opp_formations)} />
          </Field>
        </div>

        <div className="sf-group">
          <h5>How the match went</h5>
          <Field label="At half-time">
            <Select
              value={query.half_time}
              onChange={(half_time) => set({ half_time })}
              options={[
                ["any", "Any score"],
                ["leading", "We were ahead"],
                ["level", "Level"],
                ["behind", "We were behind"],
              ]}
            />
          </Field>
          <Field label="First goal">
            <Select
              value={query.first_goal}
              onChange={(first_goal) => set({ first_goal })}
              options={[
                ["any", "Either side"],
                ["us", "We scored first"],
                ["them", "They scored first"],
                ["none", "Goalless"],
              ]}
            />
          </Field>
          <Field label="Result">
            <Select
              value={query.result}
              onChange={(result) => set({ result })}
              options={[
                ["any", "Any result"],
                ["won", "Won"],
                ["drew", "Drew"],
                ["lost", "Lost"],
                ["unbeaten", "Did not lose"],
                ["winless", "Did not win"],
              ]}
            />
          </Field>
        </div>

        <div className="sf-group">
          <h5 data-tip="Which goals count: only those in this part of the match. Results always use the full match.">Part of the match</h5>
          <div className="sf-chips small">
            {WINDOWS.map(([l, a, b], i) => (
              <button key={l} className={windowIdx === i ? "on" : ""} onClick={() => set({ from: a, to: b })}>
                {l}
              </button>
            ))}
            <button className={custom ? "on" : ""} onClick={() => set({ from: 1, to: 30 })}>
              Custom
            </button>
          </div>
          {custom && (
            <div className="sf-range">
              <span className="muted small">From minute</span>
              <input type="number" min={0} max={120} value={query.from} onChange={(e) => set({ from: Math.max(0, Math.min(120, Number(e.target.value) || 0)) })} />
              <span className="muted small">to</span>
              <input type="number" min={0} max={120} value={query.to} onChange={(e) => set({ to: Math.max(query.from, Math.min(120, Number(e.target.value) || 0)) })} />
            </div>
          )}
          <Field label="Score at the time" tip="Counts only the minutes when the score was like this">
            <Select
              value={query.state}
              onChange={(state) => set({ state })}
              options={[
                ["any", "Any score"],
                ["leading", "We were ahead"],
                ["level", "Level"],
                ["behind", "We were behind"],
                ["not_behind", "Not behind"],
                ["not_leading", "Not ahead"],
              ]}
            />
          </Field>
        </div>
      </aside>

      <div className="sf-result">
        {error && <p className="error">{error}</p>}
        {result && (
          <>
            <section className={`card sf-answer tone-${result.tone}`}>
              <span className="sf-answer-kicker">Answer</span>
              <p className="sf-answer-text">{result.headline}</p>
              <div className="sf-conds">
                {result.conditions.map((c) => (
                  <span key={c} className="sf-cond">
                    {c}
                  </span>
                ))}
                {result.window && <span className="sf-cond window">{result.window}</span>}
              </div>
              {(result.no_lineups > 0 || result.no_shape > 0) && (
                <p className="muted small">
                  {result.no_lineups > 0 && `${result.no_lineups} earlier ${result.no_lineups === 1 ? "match was" : "matches were"} left out: no line-up data. `}
                  {result.no_shape > 0 && `${result.no_shape} left out: shape not recorded.`}
                </p>
              )}
              <div className="sf-answer-foot">
                {saveName !== null ? (
                  <div className="sf-save">
                    <input autoFocus value={saveName} onChange={(e) => setSaveName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && save()} />
                    <button className="primary" onClick={save}>
                      Save
                    </button>
                    <button onClick={() => setSaveName(null)}>Cancel</button>
                  </div>
                ) : (
                  <button onClick={save} disabled={result.n === 0}>
                    Save this stat
                  </button>
                )}
                {savedNote && <span className="muted small">{savedNote}</span>}
              </div>
            </section>
            {result.n > 0 && <Figures r={result} />}
            {result.n > 0 && (
              <div className="sf-two">
                <section className="card">
                  <h3>When the goals came</h3>
                  <Bands r={result} />
                </section>
                <section className="card">
                  <h3>Scorers in these matches</h3>
                  {result.scorers.length === 0 ? (
                    <p className="muted">No goals {result.window || "in these matches"}.</p>
                  ) : (
                    <table className="sf-table compact">
                      <thead>
                        <tr>
                          <th>Player</th>
                          <th className="num">Goals</th>
                          <th className="num">Assists</th>
                          <th className="num">Apps</th>
                        </tr>
                      </thead>
                      <tbody>
                        {result.scorers.map((s) => (
                          <tr key={s.id} className="clickable" data-ctx-player={s.id} data-ctx-label={s.name} onClick={() => onPlayer(s.id)}>
                            <td>{s.name}</td>
                            <td className="num strong">{s.goals}</td>
                            <td className="num">{s.assists}</td>
                            <td className="num muted">{s.apps || "—"}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                  <div className="sf-runs">
                    <span>
                      Longest winning run <strong>{result.runs.best_wins}</strong>
                    </span>
                    <span>
                      Longest unbeaten run <strong>{result.runs.best_unbeaten}</strong>
                    </span>
                    {result.runs.current && (
                      <span>
                        Latest <strong>{result.runs.current}</strong>
                      </span>
                    )}
                  </div>
                </section>
              </div>
            )}
            {result.n > 0 && (
              <section className="card">
                <h3>
                  The matches <span className="muted small">{result.n}</span>
                </h3>
                <Matches rows={result.rows} windowed={result.windowed} />
              </section>
            )}
          </>
        )}
      </div>
    </div>
  );
}

function pct(a: number, b: number) {
  return b > 0 ? Math.round((100 * a) / b) : 0;
}

function Tile({ label, value, sub, base, tip }: { label: string; value: string; sub?: string; base?: string; tip?: string }) {
  return (
    <div className="sf-tile" data-tip={tip}>
      <span className="sf-tile-label">{label}</span>
      <span className="sf-tile-num">{value}</span>
      {sub && <span className="muted small">{sub}</span>}
      {base && <span className="sf-base">{base}</span>}
    </div>
  );
}

function Figures({ r }: { r: QueryResult }) {
  const s = r.summary;
  const b: Summary | null = r.baseline;
  const all = (f: (x: Summary) => string) => (b ? `All matches: ${f(b)}` : undefined);
  return (
    <div className="sf-figures">
      <Tile label="Matches" value={String(s.n)} base={all((x) => String(x.n))} />
      <Tile label="Record" value={`${s.w}-${s.d}-${s.l}`} sub="won, drawn, lost" base={all((x) => `${x.w}-${x.d}-${x.l}`)} />
      <Tile label="Win rate" value={`${Math.round(s.win_pct)}%`} base={all((x) => `${Math.round(x.win_pct)}%`)} />
      <Tile label="Points a game" value={s.ppg.toFixed(2)} base={all((x) => x.ppg.toFixed(2))} />
      <Tile label="Goals" value={`${s.gf}–${s.ga}`} sub={`${(s.gf / s.n).toFixed(1)} for, ${(s.ga / s.n).toFixed(1)} against a game`} base={all((x) => `${x.gf}–${x.ga}`)} />
      <Tile label="Clean sheets" value={String(s.clean)} sub={`${pct(s.clean, s.n)}% of matches`} base={all((x) => `${pct(x.clean, x.n)}%`)} />
      {r.windowed && (
        <>
          <Tile
            label={`Scored ${r.window}`}
            value={String(s.wgf)}
            sub={`in ${s.scored_in} of ${s.exposed} matches`}
            base={all((x) => `in ${pct(x.scored_in, x.exposed)}% of matches`)}
            tip={`${s.minutes} minutes played in this part of the match`}
          />
          <Tile
            label={`Conceded ${r.window}`}
            value={String(s.wga)}
            sub={`kept out in ${s.exposed - s.conceded_in} of ${s.exposed}`}
            base={all((x) => `kept out in ${pct(x.exposed - x.conceded_in, x.exposed)}%`)}
          />
        </>
      )}
    </div>
  );
}

function Bands({ r }: { r: QueryResult }) {
  const max = Math.max(1, ...r.bands.map((b) => Math.max(b.scored, b.conceded)));
  return (
    <div className="sf-bands">
      <div className="sf-bands-legend muted small">
        <span className="dot for" /> scored <span className="dot against" /> conceded
        {r.windowed && <span> · highlighted: the part you chose</span>}
      </div>
      {r.bands.map((b) => (
        <div key={b.label} className={`sf-band ${b.in_window ? "in" : ""}`}>
          <span className="sf-band-label">{b.label}</span>
          <div className="sf-band-bars">
            <div className="bar for" style={{ width: `${(100 * b.scored) / max}%` }}>
              {b.scored > 0 && <span>{b.scored}</span>}
            </div>
            <div className="bar against" style={{ width: `${(100 * b.conceded) / max}%` }}>
              {b.conceded > 0 && <span>{b.conceded}</span>}
            </div>
          </div>
        </div>
      ))}
    </div>
  );
}

const VENUE = { home: "H", away: "A", neutral: "N" } as const;

export function Matches({ rows, windowed, search = "" }: { rows: MatchRow[]; windowed: boolean; search?: string }) {
  const [open, setOpen] = useState<string | null>(null);
  const [limit, setLimit] = useState(40);
  const t = search.trim().toLowerCase();
  const shown = t
    ? rows.filter((r) => [r.opponent, r.competition, r.round, r.formation, r.opp_formation, r.season, ...r.goals.map((g) => g.name)].some((x) => x.toLowerCase().includes(t)))
    : rows;
  if (shown.length === 0) return <p className="muted">No matches match “{search}”.</p>;
  return (
    <>
      <table className="sf-table sf-matches">
        <thead>
          <tr>
            <th>Date</th>
            <th>Competition</th>
            <th>Opponent</th>
            <th className="num">Score</th>
            <th className="num" data-tip="Half-time score">
              HT
            </th>
            <th>Shapes</th>
            {windowed && (
              <th className="num" data-tip="Goals in the part of the match you chose, for and against">
                In window
              </th>
            )}
          </tr>
        </thead>
        <tbody>
          {shown.slice(0, limit).map((r) => {
            const key = `${r.season}-${r.fixture_id}`;
            return (
              <Fragment key={key}>
                <tr className="clickable" onClick={() => setOpen(open === key ? null : key)}>
                  <td className="nowrap">{niceDate(r.date)}</td>
                  <td>
                    {r.competition}
                    {r.round && <span className="muted small"> · {r.round}</span>}
                  </td>
                  <td>
                    {r.opponent} <span className="muted small">({VENUE[r.venue]})</span>
                  </td>
                  <td className="num nowrap">
                    <span className={`sf-res r-${r.result}`}>{r.result}</span> {r.gf}–{r.ga}
                    {r.penalties && <span className="muted small"> ({r.penalties[0]}–{r.penalties[1]} pens)</span>}
                  </td>
                  <td className="num muted">
                    {r.half_time[0]}–{r.half_time[1]}
                  </td>
                  <td className="muted small">
                    {r.formation || "—"} v {r.opp_formation || "—"}
                  </td>
                  {windowed && <td className="num">{r.exposed || r.wgf + r.wga > 0 ? `${r.wgf}–${r.wga}` : <span className="muted">—</span>}</td>}
                </tr>
                {open === key && (
                  <tr className="sf-goals-row">
                    <td colSpan={windowed ? 7 : 6}>
                      {r.goals.length === 0 ? (
                        <span className="muted">No goals.</span>
                      ) : (
                        <div className="sf-goal-line">
                          {r.goals.map((g, i) => (
                            <span key={i} className={`sf-goal ${g.ours ? "ours" : "theirs"} ${windowed && !g.counted ? "faded" : ""}`}>
                              <b>{g.minute}</b> {g.name}
                            </span>
                          ))}
                        </div>
                      )}
                      {!r.lineups && <span className="muted small"> Line-up not recorded for this match.</span>}
                    </td>
                  </tr>
                )}
              </Fragment>
            );
          })}
        </tbody>
      </table>
      {shown.length > limit && (
        <button className="link" onClick={() => setLimit(limit + 60)}>
          Show more ({shown.length - limit} left)
        </button>
      )}
    </>
  );
}
