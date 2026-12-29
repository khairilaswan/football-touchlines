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
import { suggestMentoringGroup } from "./mentoringSuggest";
import type { DynamicsView, DynPlayer, Tier } from "./types";
import "./dynamics.css";

export type Section = "dressing_room" | "happiness" | "mentoring" | "promises" | "pulse" | "log";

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

/** Squad > Dynamics: unified dressing room (hierarchy + social groups), happiness, mentoring, promises. */
export default function DynamicsPanel({
  refresh,
  onChange,
  initialData,
  initialSection = "dressing_room",
}: {
  refresh: number;
  onChange: () => void;
  initialData?: DynamicsView;
  initialSection?: Section;
}) {
  const [v, setV] = useState<DynamicsView | null>(initialData ?? null);
  const [pulse, setPulse] = useState<FreeWillPulseView | null>(null);
  const [section, setSection] = useState<Section>(initialSection);
  const [error, setError] = useState<string | null>(null);
  const [focus, setFocus] = useState<DynPlayer | null>(null);
  const [comms, setComms] = useState<CommsView | null>(null);
  const [contact, setContact] = useState<Contact | null>(null);
  const [chat, setChat] = useState<{ kind: TalkKind; opening?: Opening } | null>(null);
  const [stamp, setStamp] = useState(0);
  const [happySort, setHappySort] = useState<{
    col: "number" | "name" | "position" | "age" | "years" | "influence" | "group" | "happiness" | "status";
    dir: "asc" | "desc";
  }>({ col: "happiness", dir: "asc" });

  useEffect(() => {
    if (initialData) {
      setV(initialData);
      return;
    }
    let live = true;
    dynamicsApi
      .view()
      .then((data) => live && setV(data))
      .catch((e) => live && setError(String(e)));
    commsApi
      .view()
      .then((data) => live && setComms(data))
      .catch(() => live && setComms(null));
    api
      .freeWillPulse()
      .then((data) => live && setPulse(data))
      .catch(() => live && setPulse(null));
    return () => {
      live = false;
    };
  }, [refresh, stamp, initialData]);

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
  const open = v.promises.filter((p) => p.status === "open");
  const unhappy = v.players.filter((p) => p.happiness <= -15).length;

  const toggleHappySort = (
    col: "number" | "name" | "position" | "age" | "years" | "influence" | "group" | "happiness" | "status",
  ) => {
    setHappySort((prev) => {
      if (prev.col === col) return { col, dir: prev.dir === "asc" ? "desc" : "asc" };
      const numeric = col === "age" || col === "years" || col === "influence" || col === "happiness";
      return { col, dir: numeric ? "desc" : "asc" };
    });
  };

  const sortClass = (col: typeof happySort.col, extra = "") => {
    const dirCls = happySort.col === col ? (happySort.dir === "asc" ? "is-sort-asc" : "is-sort-desc") : "";
    return `fsw-sort-th ${extra} ${dirCls}`.trim();
  };

  const posRank = (pos: string) =>
    ["GK", "LB", "LWB", "CB", "RB", "RWB", "DM", "CM", "AM", "LW", "RW", "ST"].indexOf(pos);

  const sortedHappinessPlayers = [...v.players].sort((a, b) => {
    const m = happySort.dir === "asc" ? 1 : -1;
    let cmp = 0;
    switch (happySort.col) {
      case "number":
        cmp = (a.number ?? 999) - (b.number ?? 999);
        break;
      case "name":
        cmp = a.name.localeCompare(b.name);
        break;
      case "position":
        cmp = posRank(a.position) - posRank(b.position);
        break;
      case "age":
        cmp = a.age - b.age;
        break;
      case "years":
        cmp = a.years_at_club - b.years_at_club;
        break;
      case "influence":
        cmp = a.influence - b.influence;
        break;
      case "group": {
        const ga = a.clique !== null ? (v.cliques[a.clique]?.name ?? "zzz") : "zzz";
        const gb = b.clique !== null ? (v.cliques[b.clique]?.name ?? "zzz") : "zzz";
        cmp = ga.localeCompare(gb);
        break;
      }
      case "status":
        cmp = a.mood_word.localeCompare(b.mood_word);
        break;
      case "happiness":
      default:
        cmp = a.happiness - b.happiness;
        break;
    }
    return cmp !== 0 ? cmp * m : a.name.localeCompare(b.name);
  });

  const row = (p: DynPlayer) => (
    <tr key={p.id} onClick={() => setFocus(p)} className="dyn-row">
      <td className="dyn-col-num">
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
      <td className="muted dyn-col-pos">{p.position}</td>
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
      <td className={`dyn-col-status ${moodClass(p.happiness)}`}>{p.mood_word}</td>
    </tr>
  );

  const head = (
    <thead>
      <tr>
        <th className={sortClass("number", "dyn-col-num")} onClick={() => toggleHappySort("number")}>#</th>
        <th className={sortClass("name")} onClick={() => toggleHappySort("name")}>Player</th>
        <th className={sortClass("position", "dyn-col-pos")} onClick={() => toggleHappySort("position")}>Pos</th>
        <th className={sortClass("age", "num")} onClick={() => toggleHappySort("age")}>Age</th>
        <th className={sortClass("years", "num")} onClick={() => toggleHappySort("years")}>Years</th>
        <th className={sortClass("influence", "num")} onClick={() => toggleHappySort("influence")}>Influence</th>
        <th className={sortClass("group")} onClick={() => toggleHappySort("group")}>Group</th>
        <th className={sortClass("happiness")} onClick={() => toggleHappySort("happiness")}>Happiness</th>
        <th className={sortClass("status", "dyn-col-status")} onClick={() => toggleHappySort("status")}>Status</th>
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
          ["dressing_room", "Dressing room", v.cliques.length || undefined, "Hierarchy pyramid and social groups in one unified view"],
          ["happiness", "Happiness", unhappy || undefined, "How each player feels and why"],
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

      {section === "mentoring" && <MentoringSection view={v} onChanged={reload} previewMode={Boolean(initialData)} />}

      {section === "pulse" && <PulseSection pulse={pulse} onTalk={talkTo} canTalk={!!comms} />}

      {section === "dressing_room" && (
        <DressingRoomSection view={v} byId={byId} onFocus={setFocus} />
      )}

      {section === "happiness" && (
        <section className="card">
          <table className="dyn-table" data-sort-mode="custom">
            {head}
            <tbody>{sortedHappinessPlayers.map(row)}</tbody>
          </table>
          <p className="muted small">The marker on each bar shows where his happiness is heading. Click any column header to sort, or click a row for the reasons.</p>
        </section>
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

type GroupHighlight = number | "fringe" | null;

function DressingRoomSection({
  view,
  byId,
  onFocus,
}: {
  view: DynamicsView;
  byId: Map<Id, DynPlayer>;
  onFocus: (p: DynPlayer) => void;
}) {
  const [lockedGroup, setLockedGroup] = useState<GroupHighlight>(null);
  const [hoverGroup, setHoverGroup] = useState<GroupHighlight>(null);
  const [showOthers, setShowOthers] = useState(false);

  const activeGroup = hoverGroup !== null ? hoverGroup : lockedGroup;
  const maxInfluence = useMemo(
    () => Math.max(100, ...view.players.map((p) => p.influence)),
    [view.players],
  );
  const cliqueById = useMemo(
    () => new Map(view.cliques.map((c) => [c.id, c])),
    [view.cliques],
  );

  const playerGroupKey = (p: DynPlayer): GroupHighlight =>
    p.clique !== null ? p.clique : "fringe";

  const toggleLock = (g: GroupHighlight) => {
    setLockedGroup((cur) => (cur === g ? null : g));
  };

  const renderTierCard = (tier: Tier, label: string, tip: string) => {
    const rows = view.players.filter((p) => p.tier === tier);
    if (!rows.length) return null;
    const isOther = tier === "other";
    const visible = isOther && !showOthers && activeGroup === null ? rows.slice(0, 8) : rows;
    const hiddenCount = rows.length - visible.length;

    return (
      <section key={tier} className={`card dr-tier-card dr-tier-${tier}`}>
        <div className="dr-tier-head">
          <div className="dr-tier-title-wrap">
            <h3 data-tip={tip}>{label}</h3>
            <span className="dr-tier-count">{rows.length}</span>
          </div>
          {isOther && rows.length > 8 && activeGroup === null && (
            <button
              type="button"
              className="link small"
              onClick={() => setShowOthers((s) => !s)}
            >
              {showOthers ? "Show compact" : `Show all ${rows.length}`}
            </button>
          )}
        </div>

        <div className={`dr-tier-grid ${isOther ? "is-compact" : ""}`}>
          {visible.map((p) => {
            const gKey = playerGroupKey(p);
            const isMatch = activeGroup !== null && activeGroup === gKey;
            const isDim = activeGroup !== null && activeGroup !== gKey;
            const cliqueName = p.clique !== null ? cliqueById.get(p.clique)?.name ?? "Group" : "Fringes";
            const barPct = Math.max(8, Math.min(100, Math.round((p.influence / maxInfluence) * 100)));

            return (
              <button
                key={p.id}
                type="button"
                className={`dr-player-card ${isMatch ? "is-highlighted" : ""} ${isDim ? "is-dimmed" : ""}`}
                onClick={() => onFocus(p)}
                onMouseEnter={() => setHoverGroup(gKey)}
                onMouseLeave={() => setHoverGroup(null)}
                title={`${p.name} · ${p.position} · Influence ${p.influence} · ${p.years_at_club.toFixed(1)} yrs · ${cliqueName} · Click for happiness breakdown`}
              >
                <div className="dr-player-top">
                  <span className="dr-player-left">
                    <Num n={p.number} />
                    <span className="dr-player-name">{p.name}</span>
                    {p.captain && <span className="dr-cap-mark" title="Club captain">C</span>}
                  </span>
                  <span className="dr-player-pos">{p.position}</span>
                </div>
                <div className="dr-player-mid">
                  <span className="dr-inf-track" aria-hidden="true">
                    <i style={{ width: `${barPct}%` }} />
                  </span>
                  <span className="dr-inf-num">{p.influence}</span>
                </div>
                <div className="dr-player-bot">
                  <span className="dr-player-group">{cliqueName}</span>
                  <span className={`dr-player-mood ${moodClass(p.happiness)}`}>
                    {p.mood_word}
                  </span>
                </div>
              </button>
            );
          })}
        </div>
        {hiddenCount > 0 && (
          <div className="dr-tier-more">
            <button type="button" className="link small" onClick={() => setShowOthers(true)}>
              +{hiddenCount} more squad players
            </button>
          </div>
        )}
      </section>
    );
  };

  return (
    <div className="dr-layout">
      <div className="dr-hierarchy-col">
        <div className="dr-col-head">
          <div>
            <span className="dr-eyebrow">Pecking order</span>
            <h3>Hierarchy pyramid</h3>
          </div>
          <span className="muted small">Hover or click a group to cross-highlight · Click a player for details</span>
        </div>
        <div className="dr-pyramid">
          {TIERS.map(([tier, label, tip]) => renderTierCard(tier, label, tip))}
        </div>
      </div>

      <div className="dr-social-col">
        <div className="dr-col-head">
          <div>
            <span className="dr-eyebrow">Squad chemistry</span>
            <h3>Social groups</h3>
          </div>
          {lockedGroup !== null && (
            <button type="button" className="link small" onClick={() => setLockedGroup(null)}>
              Clear filter
            </button>
          )}
        </div>

        <div className="dr-cliques-grid">
          {view.cliques.map((c) => {
            const isActive = activeGroup === c.id;
            const isLocked = lockedGroup === c.id;
            return (
              <section
                key={c.id}
                className={`card dr-clique-card ${isActive ? "is-highlighted" : ""} ${isLocked ? "is-locked" : ""}`}
                onMouseEnter={() => setHoverGroup(c.id)}
                onMouseLeave={() => setHoverGroup(null)}
                onClick={() => toggleLock(c.id)}
                role="button"
                tabIndex={0}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    toggleLock(c.id);
                  }
                }}
                aria-pressed={isLocked}
              >
                <div className="dr-clique-head">
                  <div>
                    <h4>{c.name}</h4>
                    <span className="muted small">{c.members.length} players</span>
                  </div>
                  <Happiness value={c.mood} />
                </div>
                <p className="dr-clique-bond">{c.bond}</p>
                <ul className="dr-member-list">
                  {c.members.map((m) => {
                    const p = byId.get(m);
                    return (
                      <li key={m} className={m === c.leader ? "is-leader" : ""}>
                        <span className="dr-member-main" onClick={(e) => e.stopPropagation()}>
                          <Num n={p?.number ?? null} />
                          <PlayerLink id={m} name={p?.name ?? "?"} />
                          {m === c.leader && (
                            <span className="dr-leader-label" title="The group follows his lead">
                              Leader
                            </span>
                          )}
                        </span>
                        {p && <span className={`small ${moodClass(p.happiness)}`}>{p.mood_word}</span>}
                      </li>
                    );
                  })}
                </ul>
              </section>
            );
          })}
        </div>

        {view.fringe.length > 0 && (
          <section
            className={`card dr-fringe-card ${activeGroup === "fringe" ? "is-highlighted" : ""} ${lockedGroup === "fringe" ? "is-locked" : ""}`}
            onMouseEnter={() => setHoverGroup("fringe")}
            onMouseLeave={() => setHoverGroup(null)}
            onClick={() => toggleLock("fringe")}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                toggleLock("fringe");
              }
            }}
            aria-pressed={lockedGroup === "fringe"}
          >
            <div className="dr-clique-head">
              <div>
                <h4>On the fringes</h4>
                <span className="muted small">
                  {view.fringe.length} players not yet settled in a social group
                </span>
              </div>
            </div>
            <ul className="dr-fringe-grid">
              {view.fringe.map((m) => {
                const p = byId.get(m);
                return (
                  <li key={m} onClick={(e) => e.stopPropagation()}>
                    <Num n={p?.number ?? null} />
                    <PlayerLink id={m} name={p?.name ?? "?"} />
                    {p && <span className={`dr-fringe-mood ${moodClass(p.happiness)}`}>{p.mood_word}</span>}
                  </li>
                );
              })}
            </ul>
          </section>
        )}

        <p className="muted small">
          Friends pull each other&apos;s mood along. Keeping or breaking a promise to one member is felt by the rest of his group.
        </p>
      </div>
    </div>
  );
}

function MentoringSection({
  view,
  onChanged,
  previewMode = false,
}: {
  view: DynamicsView;
  onChanged: () => void;
  previewMode?: boolean;
}) {
  const seniors = useMemo(
    () => view.players.filter((p) => p.age >= 24 || p.tier === "team_leader" || p.tier === "highly_influential"),
    [view.players],
  );
  const youths = useMemo(() => view.players.filter((p) => p.age <= 23), [view.players]);
  const [mentorId, setMentorId] = useState<Id>(() => seniors[0]?.id ?? view.players[0]?.id ?? 0);
  const [selected, setSelected] = useState<Id[]>([]);
  const [delegated, setDelegated] = useState<boolean>(Boolean(view.mentoring_delegated));
  const [staffLabel, setStaffLabel] = useState<string | null>(view.mentoring_staff ?? null);
  const [suggestionNote, setSuggestionNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    setDelegated(Boolean(view.mentoring_delegated));
    setStaffLabel(view.mentoring_staff ?? null);
  }, [view.mentoring_delegated, view.mentoring_staff]);

  const toggleMentee = (id: Id) => {
    if (delegated) return;
    setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : prev.length < 3 ? [...prev, id] : prev));
  };

  const toggleDelegation = async (next: boolean) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    setSuggestionNote(null);
    if (previewMode) {
      setDelegated(next);
      setStaffLabel(next ? "Sebastián Parrilla (Assistant Manager)" : null);
      setMsg(next ? "Mentoring delegated to Sebastián Parrilla." : "You are now managing mentoring groups directly.");
      setBusy(false);
      return;
    }
    try {
      const res = await dynamicsApi.setMentoringDelegate(next);
      setDelegated(next);
      setMsg(res);
      onChanged();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const askStaffSuggestion = () => {
    setErr(null);
    const suggestion = suggestMentoringGroup(view.players, view.mentoring ?? []);
    if (!suggestion) {
      setSuggestionNote("Your staff found no unmentored younger players left to pair right now.");
      return;
    }
    setMentorId(suggestion.mentor.id);
    setSelected(suggestion.mentees.map((m) => m.id));
    setSuggestionNote(suggestion.rationale);
  };

  const createGroup = async () => {
    if (delegated || !mentorId || selected.length === 0) return;
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      const res = await dynamicsApi.addMentoring(mentorId, selected);
      setMsg(res);
      setSelected([]);
      setSuggestionNote(null);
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
    <div className="dyn-mentoring-wrap">
      <section className="card dyn-delegate-bar">
        <div className="dyn-delegate-main">
          <label className="dyn-delegate-toggle">
            <input
              type="checkbox"
              checked={delegated}
              disabled={busy}
              onChange={(e) => void toggleDelegation(e.target.checked)}
            />
            <span>
              <strong>Delegate mentoring to staff</strong>
              <span className="muted small">
                {delegated
                  ? `Handled by ${staffLabel || "your coaching staff"} — pairs senior leaders with younger squadmates automatically.`
                  : "You control mentoring groups directly. Toggle on to let your coaching staff pair mentors for you."}
              </span>
            </span>
          </label>
        </div>
        <button
          type="button"
          className="secondary small"
          onClick={() => window.dispatchEvent(new CustomEvent("fsw-go", { detail: "duties" }))}
        >
          Responsibilities →
        </button>
      </section>

      {msg && <p className="small good dyn-mentor-feedback">{msg}</p>}
      {err && <p className="error small dyn-mentor-feedback">{err}</p>}

      <section className="card">
        <h3>Active mentoring groups</h3>
        <p className="muted small">
          Experienced senior players guide up to 3 younger squadmates each week, lifting morale, maturity, and dressing-room cohesion.
        </p>
        {(view.mentoring?.length ?? 0) === 0 ? (
          <p className="muted small">
            {delegated
              ? "Your staff will review and assign suitable mentoring groups at the next squad check-in."
              : "No mentoring groups set up yet."}
          </p>
        ) : (
          <div className="dyn-mentor-list">
            {(view.mentoring ?? []).map((g) => (
              <div key={g.id} className="spread dyn-mentor-row">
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
                <button className="secondary small" disabled={busy || delegated} onClick={() => removeGroup(g.id)}>
                  Disband
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className={`card dyn-mentor-creator ${delegated ? "dyn-delegated-locked" : ""}`} aria-disabled={delegated}>
        <div className="spread dyn-creator-head">
          <div>
            <h3>Create mentoring group</h3>
            {delegated && (
              <p className="muted small">
                Manual assignment is locked while mentoring is delegated to {staffLabel || "staff"}.
              </p>
            )}
          </div>
          {!delegated && (
            <button
              type="button"
              className="secondary small"
              disabled={busy}
              onClick={askStaffSuggestion}
            >
              Ask staff to suggest group
            </button>
          )}
        </div>

        {suggestionNote && !delegated && (
          <div className="dyn-suggest-note" role="status">
            <strong>Staff advice:</strong> {suggestionNote}
          </div>
        )}

        <div className="row wrap" style={{ gap: 12, alignItems: "flex-start" }}>
          <label className="field" style={{ minWidth: 230 }}>
            <span className="small muted">Senior mentor</span>
            <select
              value={mentorId}
              disabled={delegated || busy}
              onChange={(e) => setMentorId(Number(e.target.value))}
            >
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
                    disabled={delegated || busy}
                    className={`chip small ${selected.includes(p.id) ? "active" : ""}`}
                    onClick={() => toggleMentee(p.id)}
                  >
                    {p.name} ({p.age})
                  </button>
                ))}
            </div>
          </div>
        </div>
        <div className="dyn-creator-actions">
          <button
            className="primary"
            disabled={delegated || busy || !mentorId || selected.length === 0}
            onClick={createGroup}
          >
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

