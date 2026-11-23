import { useEffect, useMemo, useState } from "react";
import { api, niceDate } from "../api";
import { commsApi, whoKey } from "../comms/api";
import StartTalkDialog from "../comms/StartTalkDialog";
import type { CommsView, Contact, Opening } from "../comms/types";
import ChatDialog from "../screens/career/ChatDialog";
import type { FreeWillPulseView, Id, TalkKind } from "../types";
import { PlayerLink } from "../ui/GameNav";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import { dynamicsApi } from "./api";
import type { DynamicsView, DynPlayer, Tier } from "./types";
import "./dynamics.css";

type Section = "hierarchy" | "happiness" | "groups" | "mentoring" | "promises" | "pulse" | "log";

const TIERS: [Tier, string, string][] = [
  ["team_leader", "Team leaders", "The voices the dressing room follows. Their mood spreads to everyone, and a promise broken to one of them is felt by the whole squad."],
  ["highly_influential", "Highly influential", "Senior figures with a big say in the dressing room."],
  ["influential", "Influential", "Players whose views carry some weight."],
  ["other", "Other players", "Newer, younger or fringe players with little say yet."],
];

const TIER_LABEL: Record<Tier, string> = { team_leader: "Team leader", highly_influential: "Highly influential", influential: "Influential", other: "Other" };

function moodClass(m: number) {
  return m >= 15 ? "dyn-good" : m <= -15 ? "dyn-bad" : "dyn-mid";
}

/** A happiness bar from -100 to 100 with the value. */
function Happiness({ value, heading }: { value: number; heading?: number }) {
  const left = 50 + Math.min(value, 0) / 2;
  const width = Math.abs(value) / 2;
  return (
    <span className="dyn-happy" data-tip={heading !== undefined ? `Now ${value}; heading for ${heading}. It moves a quarter of the way each week.` : `Happiness ${value}`}>
      <span className="dyn-track">
        <span className="dyn-zero" />
        <span className={`dyn-fill ${moodClass(value)}`} style={{ left: `${left}%`, width: `${width}%` }} />
        {heading !== undefined && <span className="dyn-heading" style={{ left: `${50 + heading / 2}%` }} />}
      </span>
      <span className="num small">{value > 0 ? `+${value}` : value}</span>
    </span>
  );
}

function Trend({ value }: { value: number }) {
  if (Math.abs(value) < 3) return <span className="muted small" data-tip="About the same as last week">→</span>;
  return value > 0 ? (
    <span className="dyn-up small" data-tip={`Up ${value} since last week`}>▲</span>
  ) : (
    <span className="dyn-down small" data-tip={`Down ${-value} since last week`}>▼</span>
  );
}

function Sparkline({ values, max = 100, min = -100 }: { values: number[]; max?: number; min?: number }) {
  if (values.length < 2) return <span className="muted small">Builds up week by week</span>;
  const w = 160;
  const h = 34;
  const pts = values.map((v, i) => `${(i / (values.length - 1)) * w},${h - ((v - min) / (max - min)) * h}`).join(" ");
  return (
    <svg className="dyn-spark" width={w} height={h} viewBox={`0 0 ${w} ${h}`} aria-hidden>
      <polyline points={pts} fill="none" stroke="currentColor" strokeWidth="2" />
    </svg>
  );
}

const Num = ({ n }: { n: number | null }) => (n === null ? <span className="muted">–</span> : <span className="dyn-number">{n}</span>);

/** Squad > Dynamics: hierarchy, happiness and why, social groups, promises. */
export default function DynamicsPanel({ refresh, onChange }: { refresh: number; onChange: () => void }) {
  const [v, setV] = useState<DynamicsView | null>(null);
  const [pulse, setPulse] = useState<FreeWillPulseView | null>(null);
  const [section, setSection] = useState<Section>("hierarchy");
  const [error, setError] = useState<string | null>(null);
  const [focus, setFocus] = useState<DynPlayer | null>(null);
  const [comms, setComms] = useState<CommsView | null>(null);
  const [contact, setContact] = useState<Contact | null>(null);
  const [chat, setChat] = useState<{ kind: TalkKind; opening?: Opening } | null>(null);
  const [stamp, setStamp] = useState(0);

  useEffect(() => {
    dynamicsApi
      .view()
      .then(setV)
      .catch((e) => setError(String(e)));
    commsApi
      .view()
      .then(setComms)
      .catch(() => setComms(null));
    api
      .freeWillPulse()
      .then(setPulse)
      .catch(() => setPulse(null));
  }, [refresh, stamp]);

  const byId = useMemo(() => new Map((v?.players ?? []).map((p) => [p.id, p])), [v]);
  const reload = () => {
    setStamp((s) => s + 1);
    onChange();
  };

  if (error) return <p className="error">{error}</p>;
  if (!v) return <p className="muted">Loading…</p>;
  if (!v.available) return <p className="muted">Squad dynamics are for club careers (owner, director or manager).</p>;

  const talkTo = (id: Id) => {
    const c = comms?.contacts.find((x) => whoKey(x.who) === whoKey({ kind: "player", id }));
    if (c) setContact(c);
  };
  const name = (id: Id) => byId.get(id)?.name ?? "?";
  const open = v.promises.filter((p) => p.status === "open");
  const unhappy = v.players.filter((p) => p.happiness <= -15).length;

  const row = (p: DynPlayer) => (
    <tr key={p.id} onClick={() => setFocus(p)} className="dyn-row">
      <td>
        <Num n={p.number} />
      </td>
      <td>
        <PlayerLink id={p.id} name={p.name} />
        {p.captain && (
          <span className="tag good" data-tip="Club captain">
            C
          </span>
        )}
        {p.on_loan && (
          <span className="tag" data-tip="On loan here">
            Loan
          </span>
        )}
      </td>
      <td className="muted">{p.position}</td>
      <td className="num">{p.age}</td>
      <td className="num" data-tip="Years at the club">
        {p.years_at_club.toFixed(1)}
      </td>
      <td className="num" data-tip="Influence in the dressing room: time at the club, age, leadership, professionalism, standing in the team, the armband">
        {p.influence}
      </td>
      <td>{p.clique !== null ? v.cliques[p.clique]?.name : <span className="muted">On the fringes</span>}</td>
      <td>
        <Happiness value={p.happiness} heading={p.heading} /> <Trend value={p.trend} />
      </td>
      <td className={moodClass(p.happiness)}>{p.mood_word}</td>
    </tr>
  );

  const head = (
    <thead>
      <tr>
        <th>#</th>
        <th>Player</th>
        <th>Pos</th>
        <th className="num">Age</th>
        <th className="num">Years</th>
        <th className="num">Influence</th>
        <th>Group</th>
        <th>Happiness</th>
        <th />
      </tr>
    </thead>
  );

  return (
    <div className="dyn">
      <div className="dyn-head">
        <div>
          <h2 className="screen-title">Squad dynamics</h2>
          <p className="muted small">Who leads the dressing room, who sticks together, how happy everyone is and why, and the promises you have made.</p>
        </div>
        <div className="dyn-summary">
          <div className="card dyn-stat" data-tip="Average happiness of the senior squad">
            <small className="muted">Happiness</small>
            <strong className={moodClass(v.happiness)}>{v.mood_word}</strong>
            <Sparkline values={v.weeks.map((w) => w.happiness)} />
          </div>
          <div className="card dyn-stat" data-tip="How well the squad gets on: happiness, time together, how far apart the groups are and how many players are on the fringes. Shown for now; it does not change match results yet.">
            <small className="muted">Cohesion</small>
            <strong>
              {v.cohesion_word} <span className="muted small">{v.cohesion}</span>
            </strong>
            <Sparkline values={v.weeks.map((w) => w.cohesion)} min={0} />
          </div>
          <div className="card dyn-stat">
            <small className="muted">Needs attention</small>
            <strong>{unhappy} unhappy</strong>
            <small className="muted">
              {open.length} open {open.length === 1 ? "promise" : "promises"} · {v.asking.length} asking for a word
            </small>
          </div>
        </div>
      </div>

      {v.asking.length > 0 && (
        <div className="notice dyn-asking">
          {v.asking.map(([id, n, reason]) => (
            <div key={id} className="row tight">
              <span>
                <PlayerLink id={id} name={n} /> wants a word: <em>“{reason}”</em>
              </span>
              <button className="secondary small" onClick={() => talkTo(id)} disabled={!comms}>
                Talk to him
              </button>
            </div>
          ))}
        </div>
      )}

      <Tabs header
        tabs={[
          ["hierarchy", "Hierarchy", undefined, "The dressing-room pecking order"],
          ["happiness", "Happiness", unhappy || undefined, "How each player feels and why"],
          ["groups", "Social groups", v.cliques.length, "Cliques inside the squad"],
          ["mentoring", "Mentoring", (v.mentoring?.length ?? 0) || undefined, "Pair senior leaders with younger squadmates to lift morale and maturity"],
          ["promises", "Promises", open.length || undefined, "What you promised and how it is going"],
          [
            "pulse",
            "Club pulse (Free Will)",
            ((pulse?.arcs.length ?? 0) + (pulse?.objections.filter((o) => !o.follows).length ?? 0)) || undefined,
            "Observed personal arcs, tactical Free Will objections, and staff/press whispers",
          ],
          ["log", "Dressing room log", undefined, "What happened lately"],
        ]}
        value={section}
        onChange={setSection}
      />

      {section === "mentoring" && <MentoringSection view={v} onChanged={reload} />}

      {section === "pulse" && <PulseSection pulse={pulse} onTalk={talkTo} canTalk={!!comms} />}

      {section === "hierarchy" && (
        <div className="dyn-tiers">
          {TIERS.map(([tier, label, tip]) => {
            const rows = v.players.filter((p) => p.tier === tier);
            if (!rows.length) return null;
            return (
              <section key={tier} className="card">
                <h3 data-tip={tip}>
                  {label} <span className="muted small">({rows.length})</span>
                </h3>
                <table className="dyn-table">
                  {head}
                  <tbody>{rows.map(row)}</tbody>
                </table>
              </section>
            );
          })}
          <p className="muted small">Click a row to see why a player feels the way he does. Change the captain on the Tactics screen (set pieces).</p>
        </div>
      )}

      {section === "happiness" && (
        <section className="card">
          <table className="dyn-table">
            {head}
            <tbody>{[...v.players].sort((a, b) => a.happiness - b.happiness).map(row)}</tbody>
          </table>
          <p className="muted small">The marker on each bar shows where his happiness is heading. Click a row for the reasons.</p>
        </section>
      )}

      {section === "groups" && (
        <div className="dyn-groups">
          {v.cliques.map((c) => (
            <section key={c.id} className="card dyn-group">
              <div className="row tight spread">
                <h3>{c.name}</h3>
                <Happiness value={c.mood} />
              </div>
              <p className="muted small">{c.bond}</p>
              <ul>
                {c.members.map((m) => {
                  const p = byId.get(m);
                  return (
                    <li key={m}>
                      <Num n={p?.number ?? null} /> <PlayerLink id={m} name={name(m)} />
                      {m === c.leader && (
                        <span className="tag good" data-tip="The group follows his lead">
                          Leader
                        </span>
                      )}
                      {p && <span className={`small ${moodClass(p.happiness)}`}> {p.mood_word}</span>}
                    </li>
                  );
                })}
              </ul>
            </section>
          ))}
          {v.fringe.length > 0 && (
            <section className="card dyn-group">
              <h3>On the fringes</h3>
              <p className="muted small">Not part of any group. New signings settle in over time.</p>
              <ul>
                {v.fringe.map((m) => (
                  <li key={m}>
                    <Num n={byId.get(m)?.number ?? null} /> <PlayerLink id={m} name={name(m)} />
                    {byId.get(m) && <span className={`small ${moodClass(byId.get(m)!.happiness)}`}> {byId.get(m)!.mood_word}</span>}
                  </li>
                ))}
              </ul>
            </section>
          )}
          <p className="muted small dyn-wide">
            Friends pull each other's mood along. Keeping or breaking a promise to one member is noticed by the rest of his group.
          </p>
        </div>
      )}

      {section === "promises" && (
        <section className="card">
          {v.promises.length === 0 ? (
            <p className="muted">No promises yet. You make them in conversations with players (Office, Contacts).</p>
          ) : (
            <table className="dyn-table">
              <thead>
                <tr>
                  <th>Player</th>
                  <th>Promise</th>
                  <th>Made</th>
                  <th>Status</th>
                  <th>Who is watching</th>
                </tr>
              </thead>
              <tbody>
                {v.promises.map((p) => (
                  <tr key={p.id}>
                    <td>
                      <PlayerLink id={p.player} name={p.name} />
                      {p.tier === "team_leader" && (
                        <span className="tag warn" data-tip="A team leader: breaking this hurts the whole squad">
                          Leader
                        </span>
                      )}
                    </td>
                    <td>
                      {p.text}
                      {p.progress && <div className="muted small">{p.progress}</div>}
                    </td>
                    <td className="muted">{niceDate(p.made, false)}</td>
                    <td>
                      <span className={`tag ${p.status === "kept" ? "good" : p.status === "broken" ? "bad" : ""}`}>{p.status}</span>
                    </td>
                    <td className="small">{p.watchers.length ? p.watchers.join(", ") : <span className="muted">Only him</span>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
      )}

      {section === "log" && (
        <section className="card">
          {v.log.length === 0 ? (
            <p className="muted">Nothing yet. Changes show up here week by week.</p>
          ) : (
            <ul className="dyn-log">
              {v.log.map((l, i) => (
                <li key={i} className={l.tone > 0 ? "dyn-good" : l.tone < 0 ? "dyn-bad" : ""}>
                  <span className="muted small">{niceDate(l.date, false)}</span> {l.text}
                </li>
              ))}
            </ul>
          )}
        </section>
      )}

      {focus && (
        <Modal title={focus.name} onClose={() => setFocus(null)}>
          <p className="muted small">
            {focus.number !== null && <>#{focus.number} · </>}
            {focus.position} · {focus.age} · {focus.role} · {TIER_LABEL[focus.tier]}
            {focus.clique !== null && <> · {v.cliques[focus.clique]?.name}</>}
          </p>
          <div className="row tight">
            <Happiness value={focus.happiness} heading={focus.heading} />
            <span className={moodClass(focus.happiness)}>{focus.mood_word}</span>
          </div>
          <table className="dyn-table dyn-factors">
            <tbody>
              {focus.factors.map((f) => (
                <tr key={f.key}>
                  <td>{f.label}</td>
                  <td className={`num ${f.value > 0 ? "dyn-good" : f.value < 0 ? "dyn-bad" : "muted"}`}>{f.value > 0 ? `+${f.value}` : f.value}</td>
                  <td className="small">{f.note}</td>
                </tr>
              ))}
              <tr className="total">
                <td>Heading for</td>
                <td className="num">{focus.heading}</td>
                <td className="small muted">Happiness moves a quarter of the way there each week.</td>
              </tr>
            </tbody>
          </table>
          <div className="row end">
            <button
              onClick={() => {
                const id = focus.id;
                setFocus(null);
                talkTo(id);
              }}
              disabled={!comms}
            >
              Talk to him
            </button>
          </div>
        </Modal>
      )}

      {contact && comms && (
        <StartTalkDialog
          contact={contact}
          view={comms}
          onTalk={(opening) => {
            const kind = contact.kind;
            setContact(null);
            if (kind) setChat({ kind, opening });
          }}
          onClose={(changed) => {
            setContact(null);
            if (changed) reload();
          }}
        />
      )}
      {chat && (
        <ChatDialog
          kind={chat.kind}
          opening={chat.opening}
          onClose={(changed) => {
            setChat(null);
            if (changed) reload();
          }}
        />
      )}
    </div>
  );
}

function MentoringSection({ view, onChanged }: { view: DynamicsView; onChanged: () => void }) {
  const seniors = useMemo(
    () => view.players.filter((p) => p.age >= 24 || p.tier === "team_leader" || p.tier === "highly_influential"),
    [view.players],
  );
  const youths = useMemo(() => view.players.filter((p) => p.age <= 23), [view.players]);
  const [mentorId, setMentorId] = useState<Id>(() => seniors[0]?.id ?? view.players[0]?.id ?? 0);
  const [selected, setSelected] = useState<Id[]>([]);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const toggleMentee = (id: Id) => {
    setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : prev.length < 3 ? [...prev, id] : prev));
  };

  const createGroup = async () => {
    if (!mentorId || selected.length === 0) return;
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      const res = await dynamicsApi.addMentoring(mentorId, selected);
      setMsg(res);
      setSelected([]);
      onChanged();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const removeGroup = async (id: number) => {
    setBusy(true);
    setErr(null);
    try {
      const res = await dynamicsApi.removeMentoring(id);
      setMsg(res);
      onChanged();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div style={{ display: "grid", gap: 12 }}>
      <section className="card">
        <h3>Active mentoring groups</h3>
        <p className="muted small">
          Experienced senior players guide up to 3 younger squadmates each week, lifting morale, maturity, and dressing-room cohesion.
        </p>
        {(view.mentoring?.length ?? 0) === 0 ? (
          <p className="muted small">No mentoring groups set up yet.</p>
        ) : (
          <div style={{ display: "grid", gap: 8 }}>
            {(view.mentoring ?? []).map((g) => (
              <div key={g.id} className="spread" style={{ padding: "8px 10px", background: "var(--surface-2)", borderRadius: 8 }}>
                <div>
                  <strong>
                    <PlayerLink id={g.mentor_id} name={g.mentor_name} />
                  </strong>{" "}
                  <span className="muted small">mentoring</span>{" "}
                  {g.mentees.map(([mid, mname, age], i) => (
                    <span key={mid}>
                      {i > 0 && ", "}
                      <PlayerLink id={mid} name={mname} /> <span className="muted small">({age})</span>
                    </span>
                  ))}
                  <div className="muted small">Started {niceDate(g.started)}</div>
                </div>
                <button className="secondary small" disabled={busy} onClick={() => removeGroup(g.id)}>
                  Disband
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="card">
        <h3>Create mentoring group</h3>
        {msg && <p className="small good">{msg}</p>}
        {err && <p className="error small">{err}</p>}
        <div className="row wrap" style={{ gap: 12, alignItems: "flex-start" }}>
          <label className="field" style={{ minWidth: 220 }}>
            <span className="small muted">Senior mentor</span>
            <select value={mentorId} onChange={(e) => setMentorId(Number(e.target.value))}>
              {(seniors.length > 0 ? seniors : view.players).map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.position}, age {p.age} · {TIER_LABEL[p.tier]})
                </option>
              ))}
            </select>
          </label>
          <div style={{ flex: 1, minWidth: 240 }}>
            <span className="small muted">Pick 1–3 younger squadmates ({selected.length}/3)</span>
            <div className="row wrap tight" style={{ marginTop: 6 }}>
              {(youths.length > 0 ? youths : view.players)
                .filter((p) => p.id !== mentorId)
                .map((p) => (
                  <button
                    key={p.id}
                    type="button"
                    className={`chip small ${selected.includes(p.id) ? "active" : ""}`}
                    onClick={() => toggleMentee(p.id)}
                  >
                    {p.name} ({p.age})
                  </button>
                ))}
            </div>
          </div>
        </div>
        <div style={{ marginTop: 10 }}>
          <button className="primary" disabled={busy || !mentorId || selected.length === 0} onClick={createGroup}>
            Assign mentoring group
          </button>
        </div>
      </section>
    </div>
  );
}

const ARC_META: Record<string, { label: string; tone: "good" | "warn" | "bad" }> = {
  homesick: { label: "Homesick", tone: "warn" },
  party_spiral: { label: "Nightlife spiral", tone: "bad" },
  extra_grind: { label: "Extra training grind", tone: "good" },
  agent_push: { label: "Agent pushing for move", tone: "bad" },
};

function PulseSection({
  pulse,
  onTalk,
  canTalk,
}: {
  pulse: FreeWillPulseView | null;
  onTalk: (id: Id) => void;
  canTalk: boolean;
}) {
  if (!pulse) return <p className="muted">Loading club pulse…</p>;

  const defying = pulse.objections.filter((o) => !o.follows);
  const complying = pulse.objections.filter((o) => o.follows);

  return (
    <div className="pulse-grid">
      <section className="card pulse-card">
        <div className="spread">
          <div>
            <h3>Developing personal arcs</h3>
            <p className="muted small">
              Multi-week stories your staff, dressing-room rumours or the press have picked up on. Intervene early in 1-to-1 talks before they escalate.
            </p>
          </div>
          <span className="tag">{pulse.arcs.length} active</span>
        </div>
        {pulse.arcs.length === 0 ? (
          <p className="muted small">No personal arcs have surfaced to your staff this week.</p>
        ) : (
          <div className="pulse-list">
            {pulse.arcs.map((a) => {
              const meta = ARC_META[a.kind] ?? { label: a.kind, tone: "warn" as const };
              return (
                <div key={`${a.player_id}-${a.kind}`} className="pulse-row">
                  <div className="pulse-row-main">
                    <div className="row tight">
                      <strong>
                        <PlayerLink id={a.player_id} name={a.player_name} />
                      </strong>
                      <span className={`tag ${meta.tone}`}>{meta.label}</span>
                      <span className="tag" data-tip="Arc severity stage (1 = early signs, 3 = crisis/peak)">
                        Stage {a.stage}/3
                      </span>
                      <span className="muted small">via {a.channel}</span>
                    </div>
                    <p className="small" style={{ margin: "4px 0 0" }}>
                      {a.note}
                    </p>
                  </div>
                  <button className="secondary small" disabled={!canTalk} onClick={() => onTalk(a.player_id)}>
                    Talk to him
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </section>

      <section className="card pulse-card">
        <div className="spread">
          <div>
            <h3>Starting XI tactical Free Will</h3>
            <p className="muted small">
              Instructions where a player's ego, role preference or low trust makes him push back on the pitch. High captain leadership and big matches tighten discipline.
            </p>
          </div>
          <span className={`tag ${defying.length > 0 ? "bad" : "good"}`}>
            {defying.length > 0 ? `${defying.length} likely to defy` : "Full compliance"}
          </span>
        </div>
        {pulse.objections.length === 0 ? (
          <p className="muted small">Every starter is comfortable with your current tactical instructions.</p>
        ) : (
          <table className="dyn-table">
            <thead>
              <tr>
                <th>Player</th>
                <th>Instruction</th>
                <th>Why</th>
                <th className="num">Trust</th>
                <th>Verdict</th>
              </tr>
            </thead>
            <tbody>
              {[...defying, ...complying].map((o, i) => (
                <tr key={`${o.player}-${o.refuse}-${i}`}>
                  <td>
                    <PlayerLink id={o.player} name={o.name} />
                  </td>
                  <td>{o.instruction}</td>
                  <td className="small muted">{o.why}</td>
                  <td className="num">{Math.round(o.trust)}</td>
                  <td>
                    {o.follows ? (
                      <span className="tag good" data-tip="Reluctant, but obeys out of trust or leadership">
                        Obeys
                      </span>
                    ) : (
                      <span className="tag bad" data-tip="Likely to ignore this order during matches">
                        Defies
                      </span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      <section className="card pulse-card pulse-wide">
        <div className="spread">
          <div>
            <h3>Recent off-pitch whispers</h3>
            <p className="muted small">
              What players and staff have been doing on their own initiative — only the moments that reached your ears.
            </p>
          </div>
          {pulse.hidden_count > 0 && (
            <span
              className="tag"
              data-tip="Fog of war: players and staff also live private lives outside what staff or press report to you."
            >
              {pulse.hidden_count} private {pulse.hidden_count === 1 ? "moment" : "moments"} unseen
            </span>
          )}
        </div>
        {pulse.recent.length === 0 ? (
          <p className="muted small">Quiet around the training ground so far.</p>
        ) : (
          <ul className="dyn-log">
            {pulse.recent.map((r, i) => (
              <li key={`${r.date}-${r.who_name}-${i}`}>
                <span className="muted small">{niceDate(r.date, false)}</span>{" "}
                <strong>
                  {r.player_id ? <PlayerLink id={r.player_id} name={r.who_name} /> : r.who_name}
                </strong>{" "}
                <span className="tag">{r.activity}</span> {r.note}{" "}
                <span className="muted small">({r.channel})</span>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

