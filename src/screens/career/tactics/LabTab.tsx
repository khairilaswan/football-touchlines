import "./analysis.css";
import { useState, type ReactNode } from "react";
import { api } from "../../../api";
import type { Id, LabView, MatchSummary, Tactic, TestReport } from "../../../types";
import AnalysisMaps from "./AnalysisMaps";
import { mentalityName, Seg } from "./controls";

type Part = "opponent" | "h2h" | "review" | "compare" | "last";

/** The analyst's desk: the next opponent, a review of the tactic, recommendations, test matches and past matches. */
export default function LabTab({
  lab,
  tactic,
  disabled,
  commit,
  reload,
  onPlayer,
  onImported,
  headToHead,
  team,
}: {
  /** The head-to-head preview and counter builder. */
  headToHead?: ReactNode;
  lab: LabView;
  tactic: Tactic;
  disabled?: boolean;
  commit: (t: Tactic) => void;
  reload: (l?: LabView) => void;
  onPlayer?: (id: Id) => void;
  onImported: (p: Promise<unknown>) => void;
  team?: "senior" | "reserve" | "youth";
}) {
  const [part, setPart] = useState<Part>("opponent");
  const [test, setTest] = useState<TestReport | null>(null);
  const [testing, setTesting] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [text, setText] = useState("");
  const r = lab.report;
  const rv = lab.review;

  async function runTest() {
    setTesting(true);
    setMsg(null);
    try {
      setTest(await api.tacticTest(6));
    } catch (e) {
      setMsg(String(e));
    } finally {
      setTesting(false);
    }
  }

  return (
    <div style={{ display: "grid", gap: 12 }}>
      <Seg<Part>
        value={part}
        onChange={setPart}
        options={[
          ["opponent", "Next opponent", "The analyst's report and suggested instructions"],
          ["h2h", "Head-to-head", "Both shapes on one pitch, who outnumbers whom, the key duels and a counter-tactic you can apply or save"],
          ["review", "Tactic review", "Strengths, weaknesses, conflicts, space left open and match-ups"],
          ["compare", "Matches and tools", "Recent matches side by side, recommendations, test matches, import and export"],
          ["last", "Last match", "Maps of the last match"],
        ]}
      />
      {msg && <p className="error">{msg}</p>}

      {part === "opponent" &&
        (r ? (
          <div className="two-col">
            <section className="card">
              <h2>
                {r.name} <span className="muted small">form {r.form || "—"}</span>
              </h2>
              <p className="muted small">
                {r.formation}
                {r.oop_formation && r.oop_formation !== r.formation ? ` / ${r.oop_formation} without the ball` : ""} · {r.style ?? "No set style"} · {r.mentality}
              </p>
              <ul className="plain">
                {r.approach.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
              <h3>Strengths</h3>
              <ul className="plain good">
                {r.strengths.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
              <h3>Weaknesses</h3>
              <ul className="plain bad">
                {r.weaknesses.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
              <h3>Against a press</h3>
              <p>{r.pressing}</p>
              <h3>Set pieces</h3>
              <p>{r.set_pieces}</p>
            </section>
            <section className="card">
              <h3>Dangerous players</h3>
              <table className="lineup-table">
                <tbody>
                  {r.dangerous.map((d) => (
                    <tr key={d.id}>
                      <td>
                        <span className={`pos pos-${d.position}`}>{d.position}</span>
                      </td>
                      <td>{d.name}</td>
                      <td className="muted small">{d.reason}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <h3>The assistant suggests</h3>
              <ul className="plain">
                {r.advice.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
              <div className="row tight" style={{ flexWrap: "wrap", marginTop: 8 }}>
                <button
                  disabled={disabled || r.suggested.length === 0}
                  onClick={() => commit({ ...tactic, opposition: [...tactic.opposition.filter((o) => !r.suggested.some((s) => s.player != null && s.player === o.player)), ...r.suggested] })}
                  data-tip="Adds these instructions to the Opposition tab; you can change them there"
                >
                  Use these instructions
                </button>
                <label className="check" data-tip="Before every match the assistant replaces named opposition instructions with their own for that opponent.">
                  <input type="checkbox" checked={lab.delegate_opposition} disabled={disabled} onChange={(e) => api.delegateOpposition(e.target.checked).then(reload)} />
                  Let the assistant set opposition instructions every match
                </label>
              </div>
            </section>
          </div>
        ) : (
          <p className="muted">No match coming up.</p>
        ))}

      {part === "h2h" && headToHead}

      {part === "review" && (
        <>
          <div className="two-col">
            <section className="card">
              <h3>Strengths</h3>
              <ul className="plain good">
                {rv.strengths.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
              <h3>Weaknesses</h3>
              <ul className="plain bad">
                {rv.weaknesses.length ? rv.weaknesses.map((x, i) => <li key={i}>{x}</li>) : <li className="muted">None found.</li>}
              </ul>
              <h3>Conflicts</h3>
              <ul className="plain bad">
                {rv.conflicts.length ? rv.conflicts.map((x, i) => <li key={i}>{x}</li>) : <li className="muted">Roles and instructions fit together.</li>}
              </ul>
              <h3>Warnings</h3>
              <ul className="plain">
                {rv.warnings.length ? rv.warnings.map((x, i) => <li key={i}>{x}</li>) : <li className="muted">Nobody out of position.</li>}
              </ul>
              <p className="muted small" data-tip="How much there is to learn in the tactic, against what the squad and coaches can take in. A tactic over capacity takes longer to drill.">
                Complexity {rv.complexity.toFixed(0)} of about {rv.capacity.toFixed(0)} the squad can take in.
              </p>
            </section>
            <section className="card">
              <h3>Space left open without the ball</h3>
              <div className="coverage" role="img" aria-label="Space left open without the ball">
                {Array.from({ length: 4 }, (_, row) => (
                  <div key={row} className="coverage-row">
                    {Array.from({ length: 6 }, (_, col) => (
                      <i key={col} className={rv.open_space[row * 6 + col] ? "open" : ""} />
                    ))}
                  </div>
                ))}
              </div>
              <p className="muted small">Own goal on the left. Red areas are more than 13 m from the nearest player in the shape without the ball.</p>
              <ul className="plain">
                {rv.open_notes.slice(0, 5).map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
              <h3>Match-ups against the next opponent</h3>
              {rv.matchups.length ? (
                <table className="lineup-table">
                  <tbody>
                    {rv.matchups.map((m, i) => (
                      <tr key={i} data-tip={m.note}>
                        <td>
                          <span className={`pos pos-${m.our_position}`}>{m.our_position}</span> {m.ours}
                        </td>
                        <td className={m.edge >= 5 ? "good" : m.edge <= -5 ? "bad" : "muted"}>{m.edge > 0 ? `+${m.edge}` : m.edge}</td>
                        <td>
                          {m.theirs} <span className={`pos pos-${m.their_position}`}>{m.their_position}</span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              ) : (
                <p className="muted">No match coming up.</p>
              )}
            </section>
          </div>
          <section className="card">
            <h3>How the players feel about their roles</h3>
            {rv.disagreements.length ? (
              <table className="lineup-table">
                <tbody>
                  {rv.disagreements.map((d) => (
                    <tr key={d.player}>
                      <td>
                        <button className="link" onClick={() => onPlayer?.(d.player)}>
                          {d.name}
                        </button>
                      </td>
                      <td className="muted small">{d.note}</td>
                      <td>
                        {d.promised ? (
                          <span className="muted small">Promised a change</span>
                        ) : (
                          d.preferred && (
                            <button
                              className="secondary small"
                              disabled={disabled}
                              data-tip={`Promise to play him as a ${d.preferred_name} within four weeks. Breaking it costs trust.`}
                              onClick={() =>
                                api
                                  .promiseRole(d.player, d.preferred!)
                                  .then((m) => {
                                    setMsg(m);
                                    reload();
                                  })
                                  .catch((e) => setMsg(String(e)))
                              }
                            >
                              Promise {d.preferred_name}
                            </button>
                          )
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p className="muted">Nobody is unhappy with his role.</p>
            )}
          </section>
        </>
      )}

      {part === "compare" && (
        <>
          <section className="card">
            <h3>Recent matches</h3>
            {lab.matches.length ? <Compare matches={lab.matches.slice(-10).reverse()} /> : <p className="muted">Matches appear here once played.</p>}
          </section>
          <div className="two-col">
            <section className="card">
              <h3>Shapes for this squad</h3>
              <p className="muted small">The average fit of the best eleven in each shape.</p>
              <table className="lineup-table">
                <tbody>
                  {lab.formations.map((f) => (
                    <tr key={f.name} className={f.name === tactic.formation ? "highlight" : ""}>
                      <td>{f.name}</td>
                      <td className="num">{f.score.toFixed(1)}</td>
                      <td className="muted small">{f.note}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </section>
            <section className="card">
              <h3>Styles for this squad</h3>
              <p className="muted small">How well the squad suits each style's roles.</p>
              <table className="lineup-table">
                <tbody>
                  {lab.styles.slice(0, 8).map((f) => (
                    <tr key={f.name} className={f.name === tactic.style ? "highlight" : ""} data-tip={f.note}>
                      <td>{f.name}</td>
                      <td className="num">{f.score.toFixed(1)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </section>
          </div>
          <div className="two-col">
            <section className="card">
              <h3>Test the tactic</h3>
              <p className="muted small">Plays six behind-closed-doors matches against the next opponent in the full match engine. Nothing counts and nobody tires.</p>
              <button disabled={testing} onClick={runTest}>
                {testing ? "Playing…" : "Run test matches"}
              </button>
              {test && (
                <div style={{ marginTop: 8 }}>
                  <p>
                    Against {test.opponent}: won {test.wins}, drew {test.draws}, lost {test.losses}. Average {test.goals_for}–{test.goals_against}, xG {test.xg_for}–{test.xg_against}, shots {test.shots_for}–{test.shots_against}, possession {test.possession}%, field
                    tilt {test.field_tilt}%.
                  </p>
                  <ul className="plain">
                    {test.notes.map((n, i) => (
                      <li key={i}>{n}</li>
                    ))}
                  </ul>
                </div>
              )}
            </section>
            <section className="card">
              <h3>Share a tactic</h3>
              <p className="muted small">Export the tactic as text to keep or share. Line-ups, takers and named opposition players stay behind; importing keeps your line-up.</p>
              <div className="row tight">
                <button
                  className="secondary small"
                  onClick={() =>
                    api
                      .tacticExport(tactic.style ?? tactic.formation, team)
                      .then((t) => {
                        setText(t);
                        navigator.clipboard?.writeText(t).catch(() => undefined);
                        setMsg("Tactic copied as text.");
                      })
                      .catch((e) => setMsg(String(e)))
                  }
                >
                  Export
                </button>
                <button className="secondary small" disabled={disabled || !text.trim()} onClick={() => onImported(api.tacticImport(text, team))}>
                  Import
                </button>
              </div>
              <textarea aria-label="Tactic text" rows={5} style={{ width: "100%", marginTop: 6, fontFamily: "monospace", fontSize: 11 }} value={text} onChange={(e) => setText(e.target.value)} placeholder="Paste a tactic here to import it" />
            </section>
          </div>
        </>
      )}

      {part === "last" && (lab.last ? <section className="card"><h3>{`${lab.last.home} ${lab.last.score[0]}–${lab.last.score[1]} ${lab.last.away}`}</h3><AnalysisMaps view={lab.last} /></section> : <p className="muted">The maps of a match are kept until the game is closed. Play a match to see them.</p>)}
    </div>
  );
}

function Compare({ matches }: { matches: MatchSummary[] }) {
  const v = (x: number | null | undefined, d = 0) => (x == null ? "—" : x.toFixed(d));
  return (
    <div style={{ overflowX: "auto" }}>
      <table className="grid">
        <thead>
          <tr>
            <th>Date</th>
            <th>Opponent</th>
            <th>Score</th>
            <th className="num">xG</th>
            <th className="num">Shots</th>
            <th className="num">Poss.</th>
            <th className="num">Pass %</th>
            <th className="num" data-tip="Share of final-third possession">Tilt</th>
            <th className="num" data-tip="Balls won in their half">High wins</th>
            <th className="num" data-tip="Balls won back within five seconds">Counter-press</th>
            <th className="num">Crosses</th>
            <th>Set-up</th>
          </tr>
        </thead>
        <tbody>
          {matches.map((m, i) => (
            <tr key={i}>
              <td>{m.date}</td>
              <td>
                {m.home ? "" : "@ "}
                {m.opponent}
              </td>
              <td className={m.goals_for > m.goals_against ? "good" : m.goals_for < m.goals_against ? "bad" : ""}>
                {m.goals_for}–{m.goals_against}
              </td>
              <td className="num">
                {m.xg_for.toFixed(1)}–{m.xg_against.toFixed(1)}
              </td>
              <td className="num">
                {m.shots_for}–{m.shots_against}
              </td>
              <td className="num">{v(m.possession)}%</td>
              <td className="num">{v(m.pass_pct)}%</td>
              <td className="num">{m.field_tilt == null ? "—" : `${v(m.field_tilt)}%`}</td>
              <td className="num">{v(m.high_turnovers)}</td>
              <td className="num">{v(m.counter_press_wins)}</td>
              <td className="num">{v(m.crosses)}</td>
              <td className="muted small">
                {m.formation}
                {m.style ? `, ${m.style}` : ""}, {mentalityName(m.mentality).toLowerCase()}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
