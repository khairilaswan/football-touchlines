import { useEffect, useState } from "react";
import { api, label, money, niceDate } from "../../api";
import type {
  AnalysisFocus,
  BossAsk,
  Id,
  Lifestyle,
  Position,
  RecoveryPlan,
  RoleAction,
  RolePlayerRow,
  RoleView,
  TermsOffer,
  TrainingFocus,
} from "../../types";

const FOCUS: TrainingFocus[] = ["balanced", "attacking", "defending", "playmaking", "physical", "goalkeeping", "fitness"];
const POSITIONS: Position[] = ["GK", "LB", "CB", "RB", "DM", "CM", "LW", "AM", "RW", "ST"];

/** The "My job" screen for the director, staff, footballer, agent and journalist seats. */
export default function RolePanel({ refresh, onChange }: { refresh: number; onChange: () => void }) {
  const [view, setView] = useState<RoleView | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .roleView()
      .then(setView)
      .catch((e) => setError(String(e)));
  }, [refresh]);

  const act = async (a: RoleAction) => {
    setError(null);
    try {
      const r = await api.roleAction(a);
      setView(r.view);
      setNote(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  };

  if (!view) return <p className="muted">{error ?? "Loading…"}</p>;
  return (
    <div className="role-panel">
      <header className="page-head">
        <h1 className="keep">{view.title}</h1>
      </header>
      {note && <p className="note">{note}</p>}
      {error && <p className="error">{error}</p>}
      <section className="card">
        <h3>This season</h3>
        <dl className="scoreboard">
          {view.scoreboard.map(([k, v]) => (
            <div key={k}>
              <dt className="muted small">{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
      </section>
      {view.offers.length > 0 && <Offers offers={view.offers} act={act} />}
      {view.staff && <StaffJobPanel v={view} act={act} />}
      {view.footballer && <FootballerPanel v={view} act={act} />}
      {view.agent && <AgentPanel v={view} act={act} />}
      {view.journalist && <JournalistPanel v={view} act={act} />}
      {view.seasons.length > 0 && (
        <section className="card">
          <h3>Past seasons</h3>
          <table className="data">
            <tbody>
              {view.seasons
                .slice()
                .reverse()
                .map((s) => (
                  <tr key={s.year}>
                    <td>
                      {s.year}/{String((s.year + 1) % 100).padStart(2, "0")}
                    </td>
                    <td className="small">{s.lines.map(([k, v]) => `${k} ${v}`).join(" · ")}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </section>
      )}
    </div>
  );
}

type Act = (a: RoleAction) => void;

function Offers({ offers, act }: { offers: TermsOffer[]; act: Act }) {
  const [ask, setAsk] = useState<Record<number, string>>({});
  return (
    <section className="card highlight">
      <h3>Offers waiting for your answer</h3>
      {offers.map((o) => (
        <div key={o.deal_id} className="offer">
          <p>
            <strong>{o.club}</strong> offer {o.player} {money(o.wage)} a week for {o.years} years, {money(o.bonus)} to sign.
          </p>
          <div className="row tight wrap">
            <button onClick={() => act({ action: "answer_terms", deal: o.deal_id, accept: true, wage: null })}>Accept</button>
            <input
              type="number"
              placeholder="Ask for a wage"
              value={ask[o.deal_id] ?? ""}
              onChange={(e) => setAsk({ ...ask, [o.deal_id]: e.target.value })}
            />
            <button
              className="secondary"
              disabled={!ask[o.deal_id]}
              onClick={() => act({ action: "answer_terms", deal: o.deal_id, accept: true, wage: Number(ask[o.deal_id]) })}
            >
              Ask for more
            </button>
            <button className="secondary" onClick={() => act({ action: "answer_terms", deal: o.deal_id, accept: false, wage: null })}>
              Turn down
            </button>
          </div>
        </div>
      ))}
    </section>
  );
}

function Training({ value, act }: { value: TrainingFocus; act: Act }) {
  return (
    <label className="row tight">
      Training focus
      <select value={value} onChange={(e) => act({ action: "set_training", focus: e.target.value as TrainingFocus })}>
        {FOCUS.map((f) => (
          <option key={f} value={f}>
            {label(f)}
          </option>
        ))}
      </select>
    </label>
  );
}

function PlayerTable({ rows, extra }: { rows: RolePlayerRow[]; extra?: (r: RolePlayerRow) => React.ReactNode }) {
  return (
    <table className="data">
      <thead>
        <tr>
          <th>Name</th>
          <th>Pos</th>
          <th>Age</th>
          <th>Club</th>
          <th>Ability</th>
          <th>Wage</th>
          <th />
          {extra && <th />}
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.id}>
            <td>{r.name}</td>
            <td>{r.position}</td>
            <td>{r.age}</td>
            <td>{r.club}</td>
            <td>{r.ability}</td>
            <td>{r.wage ? money(r.wage) : "-"}</td>
            <td className="muted small">{r.note}</td>
            {extra && <td>{extra(r)}</td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function StaffJobPanel({ v, act }: { v: RoleView; act: Act }) {
  const s = v.staff!;
  return (
    <>
      {s.offer && (
        <section className="card highlight">
          <h3>Job offer</h3>
          <p>
            {s.offer[0]} want you, on {money(s.offer[1])} a week. The offer stands until {niceDate(s.offer[2], false)}.
          </p>
          <div className="row tight">
            <button onClick={() => act({ action: "accept_job" })}>Take the job</button>
            <button className="secondary" onClick={() => act({ action: "decline_job" })}>
              Stay
            </button>
          </div>
        </section>
      )}
      {s.job === "coach" && (
        <section className="card">
          <h3>Training</h3>
          <p className="muted small">The focus decides which attributes improve. Fitness weeks are lighter and players recover faster.</p>
          <Training value={s.training} act={act} />
        </section>
      )}
      {s.job === "scout" && (
        <section className="card">
          <h3>The brief</h3>
          <div className="row tight wrap">
            <select
              value={s.brief.position ?? ""}
              onChange={(e) => act({ action: "set_brief", brief: { ...s.brief, position: (e.target.value || null) as Position | null } })}
            >
              <option value="">Any position</option>
              {POSITIONS.map((p) => (
                <option key={p}>{p}</option>
              ))}
            </select>
            <label className="row tight">
              Up to age
              <input
                type="number"
                value={s.brief.max_age}
                min={16}
                max={40}
                onChange={(e) => act({ action: "set_brief", brief: { ...s.brief, max_age: Number(e.target.value) } })}
              />
            </label>
            <label className="row tight">
              Value up to
              <input
                type="number"
                step={100000}
                value={s.brief.max_value}
                onChange={(e) => act({ action: "set_brief", brief: { ...s.brief, max_value: Number(e.target.value) } })}
              />
            </label>
          </div>
          <h3>Reports</h3>
          {s.finds.length === 0 ? (
            <p className="muted small">Reports arrive every Monday.</p>
          ) : (
            <PlayerTable
              rows={s.finds.map(([r, f]) => ({ ...r, note: `you rate ${f.ability}, up to ${f.potential}${f.signed ? " · signed" : ""}` }))}
              extra={(r) => {
                const f = s.finds.find(([x]) => x.id === r.id)![1];
                return f.recommended ? (
                  <span className="muted small">Recommended</span>
                ) : (
                  <button className="secondary" onClick={() => act({ action: "recommend", player: r.id })}>
                    Recommend
                  </button>
                );
              }}
            />
          )}
        </section>
      )}
      {s.job === "physio" && (
        <section className="card">
          <h3>Treatment room</h3>
          {s.injuries.length === 0 ? (
            <p className="muted small">Nobody is injured.</p>
          ) : (
            <table className="data">
              <tbody>
                {s.injuries.map((i) => (
                  <tr key={i.id}>
                    <td>{i.name}</td>
                    <td>{i.days} days</td>
                    <td>
                      {(["cautious", "standard", "aggressive"] as RecoveryPlan[]).map((p) => (
                        <button key={p} className={i.plan === p ? "" : "secondary"} onClick={() => act({ action: "set_plan", player: i.id, plan: p })}>
                          {label(p)}
                        </button>
                      ))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted small">Aggressive plans bring players back sooner, but they are more likely to break down again for a month.</p>
        </section>
      )}
      {s.job === "analyst" && (
        <section className="card">
          <h3>Next opponent</h3>
          {!s.report ? (
            <p className="muted small">No match coming up.</p>
          ) : (
            <>
              <p>
                <strong>{s.report.opponent}</strong> · {s.report.formation}
              </p>
              <ul className="small">
                {s.report.style.map((x) => (
                  <li key={x}>{x}</li>
                ))}
                {s.report.danger && <li>Danger man: {s.report.danger}</li>}
              </ul>
              <div className="row tight">
                {(
                  [
                    ["their_attack", "Stop their attack"],
                    ["their_defence", "Go at their defence"],
                    ["their_press", "Beat their press"],
                  ] as [AnalysisFocus, string][]
                ).map(([f, t]) => (
                  <button key={f} className={s.report!.chosen === f ? "" : "secondary"} onClick={() => act({ action: "set_focus", focus: f })}>
                    {t}
                  </button>
                ))}
              </div>
            </>
          )}
        </section>
      )}
    </>
  );
}

function FootballerPanel({ v, act }: { v: RoleView; act: Act }) {
  const f = v.footballer!;
  return (
    <>
      {f.me && (
        <section className="card">
          <h3>{f.me.name}</h3>
          <p className="muted small">
            {f.me.position}, {f.me.age}, {f.me.club} · ability {f.me.ability} · {money(f.me.wage)} a week · standing with the manager {Math.round(f.standing)}
            {f.listed ? " · transfer listed" : ""}
          </p>
          <div className="row tight wrap">
            <Training value={f.training} act={act} />
            <label className="row tight">
              Lifestyle
              <select value={f.lifestyle} onChange={(e) => act({ action: "set_lifestyle", lifestyle: e.target.value as Lifestyle })}>
                <option value="professional">Professional</option>
                <option value="balanced">Balanced</option>
                <option value="socialite">Socialite</option>
              </select>
            </label>
          </div>
        </section>
      )}
      <section className="card">
        <h3>Talk to the manager</h3>
        <div className="row tight wrap">
          {(
            [
              ["minutes", "Ask for more minutes"],
              ["new_contract", "Ask for a new contract"],
              ["transfer", "Ask for a transfer"],
              ["commit", "Say you are committed"],
            ] as [BossAsk, string][]
          ).map(([a, t]) => (
            <button key={a} className="secondary" onClick={() => act({ action: "ask_boss", ask: a })}>
              {t}
            </button>
          ))}
        </div>
      </section>
      <section className="card">
        <h3>Your agent</h3>
        <p className="small">{f.agent ?? "You represent yourself."}</p>
        <select value="" onChange={(e) => act({ action: "choose_agent", agent: e.target.value === "none" ? null : Number(e.target.value) })}>
          <option value="">Change agent…</option>
          <option value="none">Represent myself</option>
          {f.agents.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name} · {a.detail}
            </option>
          ))}
        </select>
        {f.can_retire && !f.retired && (
          <p>
            <button className="secondary" onClick={() => act({ action: "retire" })}>
              Retire at the end of the season
            </button>
          </p>
        )}
        {f.retired && <p className="muted small">You retire at the end of this season.</p>}
      </section>
    </>
  );
}

function AgentPanel({ v, act }: { v: RoleView; act: Act }) {
  const a = v.agent!;
  const [pitchTo, setPitchTo] = useState<Record<Id, Id>>({});
  return (
    <>
      <section className="card">
        <h3>Clients</h3>
        <PlayerTable
          rows={a.clients}
          extra={(r) => (
            <div className="row tight">
              <select value={pitchTo[r.id] ?? ""} onChange={(e) => setPitchTo({ ...pitchTo, [r.id]: Number(e.target.value) })}>
                <option value="">Pitch to…</option>
                {a.clubs.map(([id, name, tier]) => (
                  <option key={id} value={id}>
                    {name} (tier {tier})
                  </option>
                ))}
              </select>
              <button className="secondary" disabled={!pitchTo[r.id]} onClick={() => act({ action: "pitch", player: r.id, club: pitchTo[r.id] })}>
                Pitch
              </button>
              <button className="secondary" onClick={() => act({ action: "release", player: r.id })}>
                Release
              </button>
            </div>
          )}
        />
      </section>
      <section className="card">
        <h3>Players you could sign</h3>
        <p className="muted small">You can ask each player once a season.</p>
        <PlayerTable
          rows={a.prospects}
          extra={(r) => (
            <button className="secondary" onClick={() => act({ action: "approach", player: r.id })}>
              Approach
            </button>
          )}
        />
      </section>
    </>
  );
}

function JournalistPanel({ v, act }: { v: RoleView; act: Act }) {
  const j = v.journalist!;
  const [who, setWho] = useState<Id | "">("");
  return (
    <>
      <p className="muted small">
        {j.outlet} · covering {j.beat}
        {j.fired ? " · fired" : ""}
      </p>
      <section className="card">
        <h3>Notebook</h3>
        {j.notebook.length === 0 ? (
          <p className="muted small">No tips yet. Sources call on Mondays.</p>
        ) : (
          <table className="data">
            <tbody>
              {j.notebook.map((t) => (
                <tr key={t.id}>
                  <td>{t.text}</td>
                  <td className="muted small">
                    {t.source} · {t.sources} source{t.sources > 1 ? "s" : ""} · {niceDate(t.date, false)}
                  </td>
                  <td>
                    <button className="secondary" onClick={() => act({ action: "publish", tip: t.id, claim: null })}>
                      Publish
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        <div className="row tight">
          <select value={who} onChange={(e) => setWho(e.target.value ? Number(e.target.value) : "")}>
            <option value="">Interview a player…</option>
            {j.squad.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name} · {p.detail}
              </option>
            ))}
          </select>
          <button className="secondary" disabled={who === ""} onClick={() => who !== "" && act({ action: "interview", player: who })}>
            Interview
          </button>
        </div>
      </section>
      <section className="card">
        <h3>Published</h3>
        {j.stories.length === 0 ? (
          <p className="muted small">Nothing yet.</p>
        ) : (
          <ul className="small">
            {j.stories.map((s, i) => (
              <li key={i}>
                {niceDate(s.date, false)} · {s.headline}
                {s.confirmed ? " · confirmed" : s.exposed ? " · exposed as false" : ""}
              </li>
            ))}
          </ul>
        )}
      </section>
    </>
  );
}
