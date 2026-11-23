import { useEffect, useState } from "react";
import { money, niceDate } from "../api";
import { PlayerLink } from "../ui/GameNav";
import Tabs from "../ui/Tabs";
import type { Tab } from "../screens/career/CareerScreen";
import { academyApi } from "./api";
import type { AcademyChange, AcademyView, FacilityRow, YouthRow } from "./types";
import "./academy.css";

type Section = "players" | "coaching" | "facilities" | "intakes" | "log";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function Stars({ n, tip }: { n: number; tip: string }) {
  return (
    <span className="acad-stars" data-tip={tip}>
      {[1, 2, 3, 4, 5].map((i) => (
        <i key={i} className={n >= i ? "on" : ""} />
      ))}
    </span>
  );
}

function Bar({ value, tip }: { value: number; tip?: string }) {
  const cls = value >= 65 ? "high" : value >= 40 ? "mid" : "low";
  return (
    <span className="acad-bar" data-tip={tip}>
      <span className="track">
        <span className={`fill ${cls}`} style={{ width: `${Math.min(100, value)}%` }} />
      </span>
      <span className="num small">{value}</span>
    </span>
  );
}

function Levels({ f }: { f: FacilityRow }) {
  return (
    <span className="acad-levels" data-tip={`Level ${f.level} of 5. Clubs in this division usually have level ${f.usual}.`}>
      {[1, 2, 3, 4, 5].map((i) => (
        <i key={i} className={`${f.level >= i ? "on" : ""} ${i === f.usual ? "usual" : ""}`} />
      ))}
    </span>
  );
}

/** Squad > Youth academy: youngsters, youth coaches and academy training, facilities and the yearly intake. */
export default function AcademyPanel({
  refresh,
  onPlayer,
  onChange,
  onTab,
}: {
  refresh: number;
  onPlayer: (id: number) => void;
  onChange: () => void;
  onTab: (t: Tab) => void;
}) {
  const [v, setV] = useState<AcademyView | null>(null);
  const [section, setSection] = useState<Section>("players");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [releasing, setReleasing] = useState<number | null>(null);

  useEffect(() => {
    academyApi
      .view()
      .then(setV)
      .catch((e) => setError(String(e)));
  }, [refresh]);

  async function change(c: AcademyChange) {
    setError(null);
    setNote(null);
    try {
      const r = await academyApi.change(c);
      setV(r.view);
      setNote(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  if (!v) return error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>;
  if (!v.has_academy)
    return (
      <div className="academy">
        <h2 className="screen-title">Youth academy</h2>
        <p className="muted">Clubs in this league do not run an academy.</p>
      </div>
    );

  const due = v.players.filter((p) => p.decision_due).length;
  const latest = v.intakes[0];

  return (
    <div className="academy">
      <div className="acad-head">
        <div>
          <h2 className="screen-title">Youth academy</h2>
          <p className="muted small">
            {v.head ? (
              <>
                Head of youth development: <strong>{v.head.name}</strong>.{" "}
              </>
            ) : (
              <>No youth coach at the club. </>
            )}
            Next intake preview {niceDate(v.next_preview)}, intake day {niceDate(v.next_intake)}.
          </p>
        </div>
        <div className="acad-summary">
          <div className="card stat" data-tip="Quality of academy coaching: the head of youth development leads, other youth coaches add a little">
            <span className="muted small">Coaching</span>
            <strong>{v.quality}</strong>
          </div>
          <div className="card stat" data-tip="How fast academy players grow compared with a usual academy in this division (coaches and training facilities)">
            <span className="muted small">Growth</span>
            <strong className={v.growth_pct > 0 ? "positive" : v.growth_pct < 0 ? "negative" : ""}>
              {v.growth_pct > 0 ? "+" : ""}
              {v.growth_pct}%
            </strong>
          </div>
          <div className="card stat">
            <span className="muted small">Players</span>
            <strong>{v.players.length}</strong>
          </div>
          {v.preview_label && (
            <div className="card stat" data-tip={`${v.preview?.by}'s view of this year's intake, from ${niceDate(v.preview?.date ?? "")}. He can be wrong.`}>
              <span className="muted small">Intake preview</span>
              <strong>{v.preview_label}</strong>
            </div>
          )}
        </div>
      </div>
      {(note || error) && <p className={error ? "error" : "office-note"}>{error ?? note}</p>}

      <Tabs<Section> header
        value={section}
        onChange={setSection}
        tabs={[
          ["players", "Players", due || undefined, due ? `${due} turn nineteen by the summer: promote them or they may be let go` : "The academy squad"],
          ["coaching", "Coaches and training", undefined, "Head of youth development, youth coaches and the academy's week"],
          ["facilities", "Facilities", v.project || v.request ? "•" : undefined, "Training facilities, youth recruitment and junior coaching"],
          ["intakes", "Intakes", undefined, "Past intake days and what became of each youngster"],
          ["log", "Log"],
        ]}
      />

      {section === "players" && (
        <section className="card acad-players">
          {v.players.length === 0 && <p className="muted">The academy is empty until the next intake day.</p>}
          {v.players.length > 0 && (
            <table>
              <thead>
                <tr>
                  <th>Name</th>
                  <th>Pos</th>
                  <th className="num">Age</th>
                  <th className="num" data-tip="Current ability">Ab</th>
                  <th data-tip="The head of youth development's view of how far he can go here">Potential</th>
                  <th>Trains with</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {v.players.map((p) => (
                  <PlayerRow
                    key={p.id}
                    p={p}
                    v={v}
                    releasing={releasing === p.id}
                    setReleasing={setReleasing}
                    change={change}
                    onPlayer={onPlayer}
                  />
                ))}
              </tbody>
            </table>
          )}
          <p className="muted small">
            Academy players turning nineteen are promoted at the end of the season if they are good enough, and let go if not. Promote one earlier to give
            him a first professional contract.
          </p>
        </section>
      )}

      {section === "coaching" && (
        <div className="acad-grid">
          <section className="card">
            <h3>Youth coaches</h3>
            {v.coaches.length === 0 && (
              <p className="muted">
                Nobody coaches the academy, so the youngsters barely improve.{" "}
                <button className="link inline" onClick={() => onTab("recruitment")}>
                  Hire a youth coach
                </button>
              </p>
            )}
            {v.coaches.length > 0 && (
              <table>
                <thead>
                  <tr>
                    <th>Name</th>
                    <th data-tip="Rating for academy work: youth development and coaching">Academy</th>
                    <th className="num" data-tip="Youth development">YD</th>
                    <th className="num" data-tip="Coaching">Co</th>
                    <th className="num" data-tip="Judging potential: how right his views of the youngsters are">JP</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {v.coaches.map((c) => (
                    <tr key={c.id}>
                      <td>
                        {c.name}
                        {c.head && <span className="tag acad-head-tag">Head</span>}
                      </td>
                      <td>
                        <Bar value={c.rating} />
                      </td>
                      <td className="num">{c.youth_development}</td>
                      <td className="num">{c.coaching}</td>
                      <td className="num">{c.judging_potential}</td>
                      <td className="num">
                        {v.can_name_head && !c.head && v.coaches.length > 1 && (
                          <button className="small" onClick={() => change({ kind: "head", staff_id: c.id })}>
                            Make head
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            <p className="muted small">
              {v.players_per_coach.toFixed(1)} academy players per coach; above 20 each one gets less attention.{" "}
              {v.head_named && v.can_name_head && (
                <button className="link inline" onClick={() => change({ kind: "head", staff_id: null })}>
                  Let the best coach lead
                </button>
              )}{" "}
              <button className="link inline" onClick={() => onTab("recruitment")}>
                Find youth coaches
              </button>
            </p>
          </section>
          <section className="card">
            <h3>Academy training</h3>
            <p className="muted small">
              Academy players train on this week, coached by the youth staff. Players moved up to first-team training follow the Training screen instead.
            </p>
            <label className="acad-plan">
              Plan
              <select value={v.plan} disabled={!v.can_coach} onChange={(e) => change({ kind: "plan", key: e.target.value })}>
                {v.plans.map(([k, n]) => (
                  <option key={k} value={k}>
                    {n}
                  </option>
                ))}
              </select>
            </label>
            <p className="small">{v.plans.find((p) => p[0] === v.plan)?.[2]}</p>
            <div className="acad-week">
              {v.sessions.map((s, i) => (
                <div key={i} className="acad-day">
                  <strong className="small">{DAYS[i]}</strong>
                  {s.length === 0 ? <span className="muted small">Rest</span> : s.map((x, j) => <span key={j} className="small">{x}</span>)}
                </div>
              ))}
            </div>
            {!v.can_coach && <p className="muted small">The manager sets the academy's training.</p>}
          </section>
        </div>
      )}

      {section === "facilities" && (
        <div className="acad-facilities">
          {v.project && (
            <p className="office-note">
              Building work: {v.facilities.find((f) => f.key === v.project!.facility)?.name} to level {v.project.level}, ready {niceDate(v.project.done)} (
              {v.project_days_left} days).
            </p>
          )}
          {v.request && (
            <p className="office-note">
              The board is looking at your request ({money(v.request.cost)}) and will answer by {niceDate(v.request.decide_on)}.
            </p>
          )}
          {v.refused_until && !v.owner && <p className="muted small">The board turned down your last request. You can ask again after {niceDate(v.refused_until)}.</p>}
          {v.facilities.map((f) => {
            const busy = !!v.project || !!v.request || (!v.owner && !!v.refused_until);
            return (
              <section className="card acad-facility" key={f.key}>
                <div>
                  <h3>{f.name}</h3>
                  <p className="muted small">{f.description}</p>
                </div>
                <div className="acad-facility-level">
                  <Levels f={f} />
                  <strong>{f.level_name}</strong>
                  <span className={`small ${f.level > f.usual ? "positive" : f.level < f.usual ? "negative" : "muted"}`}>{f.effect}</span>
                </div>
                <div className="acad-facility-act">
                  {f.next_cost === null ? (
                    <span className="muted small">At the top level</span>
                  ) : v.can_build ? (
                    <button
                      disabled={busy}
                      onClick={() => change({ kind: "upgrade", facility: f.key })}
                      data-tip={`${money(f.next_cost)}, about ${f.next_days} days of work. Levels above the division's usual one cost a little each week to run.`}
                    >
                      {v.owner ? "Upgrade" : "Ask the board"} · {money(f.next_cost)}
                    </button>
                  ) : (
                    <span className="muted small">Next level {money(f.next_cost)}</span>
                  )}
                </div>
              </section>
            );
          })}
          <p className="muted small">
            Club balance {money(v.balance)}. Running cost of the levels above the division's usual: {money(v.upkeep)} a week.{" "}
            {v.owner ? "If the club cannot pay, the money comes from your own pocket." : "The owner pays when the board approves; a rich owner may help."}
          </p>
        </div>
      )}

      {section === "intakes" && (
        <div className="acad-intakes">
          {!latest && <p className="muted">No intake day yet in this career. The next one is {niceDate(v.next_intake)}.</p>}
          {v.intakes.map((i) => (
            <section className="card" key={i.year}>
              <h3>
                {i.year} intake <span className="muted small">{niceDate(i.date)}</span>
              </h3>
              <p className="small">
                The year turned out <strong>{i.grade.toLowerCase()}</strong>.
              </p>
              <ul className="acad-intake-list">
                {i.players.map(([id, name, here, senior]) => (
                  <li key={id}>
                    {here ? <PlayerLink id={id} name={name} /> : <span className="muted">{name}</span>}{" "}
                    <span className="muted small">{!here ? "left the club" : senior ? "senior squad" : "academy"}</span>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}

      {section === "log" && (
        <section className="card">
          {v.log.length === 0 && <p className="muted">Nothing yet.</p>}
          <table className="acad-log">
            <tbody>
              {v.log.map(([d, t], i) => (
                <tr key={i}>
                  <td className="muted nowrap">{niceDate(d)}</td>
                  <td>{t}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
    </div>
  );
}

function PlayerRow({
  p,
  v,
  releasing,
  setReleasing,
  change,
  onPlayer,
}: {
  p: YouthRow;
  v: AcademyView;
  releasing: boolean;
  setReleasing: (id: number | null) => void;
  change: (c: AcademyChange) => void;
  onPlayer: (id: number) => void;
}) {
  return (
    <tr className={p.decision_due ? "acad-due" : ""} data-ctx-player={p.id} data-ctx-label={p.name} data-ctx-own="1" onClick={() => onPlayer(p.id)}>
      <td>
        <PlayerLink id={p.id} name={p.name} />
        {p.intake_year && <span className="muted small"> · {p.intake_year} intake</span>}
        {p.decision_due && (
          <span className="tag warn" data-tip="Nineteen by the summer: promoted if good enough, otherwise let go">
            Decision due
          </span>
        )}
      </td>
      <td>{p.position}</td>
      <td className="num">{p.age}</td>
      <td className="num">{p.ability}</td>
      <td>
        <Stars n={p.stars} tip={`${v.head?.name ?? "The academy staff"}: ${p.view}`} />
        <span className="muted small"> {p.view}</span>
      </td>
      <td onClick={(e) => e.stopPropagation()}>
        <div className="seg">
          <button className={!p.first_team ? "on" : ""} disabled={!v.can_coach} onClick={() => change({ kind: "first_team", player_id: p.id, on: false })}>
            Academy
          </button>
          <button
            className={p.first_team ? "on" : ""}
            disabled={!v.can_coach}
            onClick={() => change({ kind: "first_team", player_id: p.id, on: true })}
            data-tip="Trains on the first team's plan with the first-team coaches"
          >
            First team
          </button>
        </div>
      </td>
      <td className="num nowrap" onClick={(e) => e.stopPropagation()}>
        {v.can_decide && !releasing && (
          <>
            <button className="small" onClick={() => change({ kind: "promote", player_id: p.id })} data-tip="Into the senior squad on a first professional contract">
              Promote
            </button>{" "}
            <button className="small secondary" onClick={() => setReleasing(p.id)}>
              Release
            </button>
          </>
        )}
        {v.can_decide && releasing && (
          <>
            <span className="small">Release him?</span>{" "}
            <button className="small secondary" onClick={() => setReleasing(null)}>
              No
            </button>{" "}
            <button
              className="small danger"
              onClick={() => {
                setReleasing(null);
                change({ kind: "release", player_id: p.id });
              }}
            >
              Yes
            </button>
          </>
        )}
      </td>
    </tr>
  );
}
