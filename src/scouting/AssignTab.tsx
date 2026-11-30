// Scouts as people, their assignments, and recruitment focuses.
import { useEffect, useState } from "react";
import { money, niceDate } from "../api";
import Modal from "../ui/Modal";
import { PlayerLink } from "../ui/GameNav";
import { parseMoney } from "../screens/career/market";
import { recruitApi } from "../recruitment/api";
import type { Brief, Focus, RecruitView, Target } from "../recruitment/types";
import type { Id, Position } from "../types";
import { scoutApi } from "./api";
import type { FocusInput, FocusView, MatchOption, NationView, ScoutCard, Tournament } from "./types";
import { Empty, Intro, Meter, Panel, RowTable, Stars } from "./ui";
import { EntityLink } from "../ui/EntityCard";

const POSITIONS: Position[] = ["GK", "RB", "CB", "LB", "DM", "CM", "AM", "RW", "LW", "ST"];
const TARGETS: [Target, string][] = [
  ["first_team", "First-team players"],
  ["squad", "Squad players"],
  ["prospect", "Prospects (21 and under)"],
  ["any", "Anyone"],
];
const LENGTHS: [string, string][] = [
  ["7", "1 week"],
  ["14", "2 weeks"],
  ["30", "1 month"],
  ["90", "3 months"],
  ["180", "6 months"],
  ["365", "A full season"],
  ["", "Until I stop it"],
];

/* ------------------------------------------------------------------ Scouts */

export function ScoutsTab({ canAct, onAssign }: { canAct: boolean; onAssign: (s?: ScoutCard) => void }) {
  const [scouts, setScouts] = useState<ScoutCard[] | null>(null);
  useEffect(() => {
    scoutApi.scouts().then(setScouts);
  }, []);
  if (!scouts) return <p className="muted">Loading…</p>;
  return (
    <>
      <Intro>
        Each scout is a person: how well he judges ability and potential, where he knows people, his blind spots and his record so far. Hire more from the Staff tab.
      </Intro>
      {scouts.length === 0 && <Empty>The club has no scouts yet.</Empty>}
      <div className="sc-cards">
        {scouts.map((s) => (
          <section key={s.id} className="card sc-scout">
            <header>
              <div>
                <strong><EntityLink kind="staff" id={s.id}>{s.name}</EntityLink></strong>
                <span className="muted small">
                  {" "}
                  · {s.role.replace(/_/g, " ")} · {s.age} · {s.nation_name}
                </span>
              </div>
              <Stars half={s.quality} tip="How good his reports are" />
            </header>
            <div className="sc-attrs">
              <span>Judging ability</span>
              <Meter value={s.judging_ability} wide />
              <b>{s.judging_ability}</b>
              <span>Judging potential</span>
              <Meter value={s.judging_potential} wide />
              <b>{s.judging_potential}</b>
              <span>Adaptability</span>
              <Meter value={s.adaptability} wide />
              <b>{s.adaptability}</b>
              <span>Contacts</span>
              <Meter value={s.contacts} wide />
              <b>{s.contacts}</b>
            </div>
            <p className="small">
              <span className="muted">Knows: </span>
              {s.knows.slice(0, 4).map(([code, name, f]) => (
                <span key={code} className="sc-tag" data-tip={`${f}% familiar`}>
                  {name}
                </span>
              ))}
            </p>
            {s.bias_label && (
              <p className="small sc-bias" data-tip={s.bias_blurb ?? undefined}>
                Leans: <strong>{s.bias_label}</strong> <span className="muted">{s.bias_blurb}</span>
              </p>
            )}
            <p className="small">
              <span className="muted">Record: </span>
              {s.record_text}
            </p>
            {s.calls.length > 0 && (
              <div className="sc-calls small">
                {s.calls.slice(0, 4).map(([pid, name, rec, right]) => (
                  <span key={pid} className={`sc-call ${right === null ? "" : right ? "good" : "bad"}`}>
                    <PlayerLink id={pid} name={name} /> {rec}
                    {right === null ? "" : right ? " ✓" : " ✗"}
                  </span>
                ))}
              </div>
            )}
            <footer>
              {s.stuck_until ? (
                <span className="sc-warn small">Held up until {niceDate(s.stuck_until, false)}</span>
              ) : s.assignment ? (
                <span className="small">
                  <span className="muted">Now: </span>
                  <strong>{s.assignment.focus_text}</strong>
                  {s.assignment.until ? <span className="muted"> until {niceDate(s.assignment.until, false)}</span> : ""}
                </span>
              ) : (
                <span className="muted small">Free</span>
              )}
              {canAct && (
                <button className="small secondary" onClick={() => onAssign(s)}>
                  {s.assignment ? "Change" : "Assign"}
                </button>
              )}
            </footer>
          </section>
        ))}
      </div>
    </>
  );
}

/* ------------------------------------------------------------- Assignments */

export function AssignmentsTab({ canAct, onAssign, onOpen, view, reloadView }: { canAct: boolean; onAssign: () => void; onOpen: (id: Id) => void; view: RecruitView; reloadView: () => void }) {
  const [focuses, setFocuses] = useState<FocusView[] | null>(null);
  const [edit, setEdit] = useState<FocusInput | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    scoutApi.focuses().then(setFocuses);
  }, []);
  const act = (p: Promise<FocusView[]>) =>
    p.then(setFocuses).catch((e) => setError(String(e)));

  return (
    <>
      <Intro
        action={
          canAct && (
            <button onClick={onAssign} disabled={view.scouts.length === 0}>
              New assignment
            </button>
          )
        }
      >
        Send a scout to a league, a country, a region, one match or a tournament, for a week up to a whole season. Every Monday he reports on players who fit
        the brief.
      </Intro>
      {error && <p className="error small">{error}</p>}
      <Panel title="Assignments">
        {view.assignments.length === 0 && view.pending.length === 0 ? (
          <Empty>No scout is out right now.</Empty>
        ) : (
          <>
            {view.assignments.length > 0 && (
              <table className="sc-table">
                <thead>
                  <tr>
                    <th>Scout</th>
                    <th>Where</th>
                    <th>Brief</th>
                    <th className="num">Watched</th>
                    <th>Until</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {view.assignments.map((a) => (
                    <tr key={a.id}>
                      <td>
                        <strong><EntityLink kind="staff" id={a.scout_id}>{a.scout}</EntityLink></strong>
                      </td>
                      <td>{a.focus_text}</td>
                      <td className="small">{briefText(a.brief)}</td>
                      <td className="num">{a.watched}</td>
                      <td className="small">{a.until ? niceDate(a.until, false) : "Open"}</td>
                      <td>
                        {canAct && (
                          <button
                            className="small secondary"
                            onClick={() =>
                              recruitApi
                                .cancel(a.id)
                                .then(reloadView)
                                .catch((e) => setError(String(e)))
                            }
                          >
                            Stop
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            {view.pending.length > 0 && (
              <div style={{ marginTop: view.assignments.length > 0 ? 12 : 0 }}>
                <h4 className="small muted" style={{ margin: "0 0 6px" }}>Individual player reports in progress</h4>
                <table className="sc-table">
                  <thead>
                    <tr>
                      <th>Player</th>
                      <th>Status</th>
                      <th>Report due</th>
                    </tr>
                  </thead>
                  <tbody>
                    {view.pending.map(([id, name, ready]) => (
                      <tr key={id}>
                        <td>
                          <strong><PlayerLink id={id} name={name} /></strong>
                        </td>
                        <td>
                          <span className="sc-tag">Scouting in progress</span>
                        </td>
                        <td className="small">{niceDate(ready, false)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </>
        )}
      </Panel>

      <Panel
        title="Recruitment focuses"
        action={
          canAct && (
            <button className="small" onClick={() => setEdit(blankFocus())}>
              New focus
            </button>
          )
        }
      >
        <p className="muted small">
          A focus is a standing wish list, such as "a left-footed centre-back under 24 for less than £5m". Scouts keep an eye out for it wherever they go, and
          new matches show up here.
        </p>
        {!focuses ? (
          <p className="muted">Loading…</p>
        ) : focuses.length === 0 ? (
          <Empty>No focuses yet.</Empty>
        ) : (
          focuses.map((f) => (
            <div key={f.id} className={`sc-focus ${f.active ? "" : "off"}`}>
              <div className="sc-focus-head" onClick={() => (setOpen(open === f.id ? null : f.id), f.fresh.length && scoutApi.focusSeen(f.id))}>
                <span className="sc-caret">{open === f.id ? "▾" : "▸"}</span>
                <strong>{f.name}</strong>
                <span className="muted small">{f.summary}</span>
                <span className="spacer" />
                <span className="sc-tag">{f.found.length} found</span>
                {f.fresh.length > 0 && <span className="badge">{f.fresh.length} new</span>}
                {canAct && (
                  <span className="row tight" onClick={(e) => e.stopPropagation()}>
                    <button className="small secondary" onClick={() => setEdit({ ...f })}>
                      Edit
                    </button>
                    <button className="small secondary" onClick={() => act(scoutApi.focusToggle(f.id))}>
                      {f.active ? "Pause" : "Resume"}
                    </button>
                    <button className="small secondary" onClick={() => act(scoutApi.focusDelete(f.id))}>
                      Delete
                    </button>
                  </span>
                )}
              </div>
              {open === f.id && <RowTable rows={f.rows} onOpen={onOpen} />}
            </div>
          ))
        )}
      </Panel>
      {edit && (
        <FocusDialog
          f={edit}
          onClose={() => setEdit(null)}
          onSave={(x) =>
            scoutApi
              .focusSave(x)
              .then((v) => (setFocuses(v), setEdit(null)))
              .catch((e) => setError(String(e)))
          }
        />
      )}
    </>
  );
}

function briefText(b: Brief): string {
  const parts = [TARGETS.find(([k]) => k === b.target)?.[1] ?? "Anyone"];
  if (b.position) parts.push(b.position);
  if (b.min_age || b.max_age) parts.push(`age ${b.min_age ?? 15}–${b.max_age ?? 40}`);
  if (b.max_value) parts.push(`fee up to ${money(b.max_value)}`);
  if (b.max_wage) parts.push(`wage up to ${money(b.max_wage)}/wk`);
  return parts.join(", ");
}

function blankFocus(): FocusInput {
  return { id: null, name: "", position: null, min_age: null, max_age: null, max_fee: null, max_wage: null, min_now: null, min_later: null, nation: null, foot: null };
}

function FocusDialog({ f, onClose, onSave }: { f: FocusInput; onClose: () => void; onSave: (f: FocusInput) => void }) {
  const [x, setX] = useState<FocusInput>(f);
  const [fee, setFee] = useState(f.max_fee ? String(f.max_fee) : "");
  const [wage, setWage] = useState(f.max_wage ? String(f.max_wage) : "");
  const [nations, setNations] = useState<NationView[]>([]);
  useEffect(() => {
    scoutApi.overview().then((o) => setNations(o.nations));
  }, []);
  const num = (s: string) => (s ? Number(s) : null);
  return (
    <Modal
      title={f.id ? "Edit focus" : "New recruitment focus"}
      onClose={onClose}
      size="wide"
      footer={
        <button disabled={!x.name.trim()} onClick={() => onSave({ ...x, max_fee: parseMoney(fee), max_wage: parseMoney(wage) })}>
          Save focus
        </button>
      }
    >
      <div className="sc-form">
        <label className="span-2">
          Name
          <input placeholder="e.g. Young left back" value={x.name} onChange={(e) => setX({ ...x, name: e.target.value })} />
        </label>
        <label>
          Position
          <select value={x.position ?? ""} onChange={(e) => setX({ ...x, position: (e.target.value || null) as Position | null })}>
            <option value="">Any</option>
            {POSITIONS.map((p) => (
              <option key={p}>{p}</option>
            ))}
          </select>
        </label>
        <label>
          Foot
          <select value={x.foot ?? ""} onChange={(e) => setX({ ...x, foot: (e.target.value || null) as FocusInput["foot"] })}>
            <option value="">Either</option>
            <option value="left">Left</option>
            <option value="right">Right</option>
            <option value="both">Both</option>
          </select>
        </label>
        <label>
          Age from
          <input type="number" min={15} max={40} value={x.min_age ?? ""} onChange={(e) => setX({ ...x, min_age: num(e.target.value) })} />
        </label>
        <label>
          Age to
          <input type="number" min={15} max={40} value={x.max_age ?? ""} onChange={(e) => setX({ ...x, max_age: num(e.target.value) })} />
        </label>
        <label>
          Fee up to
          <input placeholder="e.g. 5m" value={fee} onChange={(e) => setFee(e.target.value)} />
        </label>
        <label>
          Wage up to (a week)
          <input placeholder="e.g. 20k" value={wage} onChange={(e) => setWage(e.target.value)} />
        </label>
        <label>
          Good enough now
          <select value={x.min_now ?? ""} onChange={(e) => setX({ ...x, min_now: num(e.target.value) })}>
            <option value="">Any</option>
            {[4, 5, 6, 7, 8, 9].map((h) => (
              <option key={h} value={h}>
                {h / 2}★ or better
              </option>
            ))}
          </select>
        </label>
        <label>
          Or could become
          <select value={x.min_later ?? ""} onChange={(e) => setX({ ...x, min_later: num(e.target.value) })}>
            <option value="">Any</option>
            {[5, 6, 7, 8, 9, 10].map((h) => (
              <option key={h} value={h}>
                {h / 2}★ or better
              </option>
            ))}
          </select>
        </label>
        <label>
          From
          <select value={x.nation ?? ""} onChange={(e) => setX({ ...x, nation: e.target.value || null })}>
            <option value="">Anywhere</option>
            {nations.map((n) => (
              <option key={n.code} value={n.code}>
                {n.name}
              </option>
            ))}
          </select>
        </label>
      </div>
      <p className="muted small">Stars compare a player with your first eleven. Leave a box empty to not mind.</p>
    </Modal>
  );
}

/* --------------------------------------------------------- Assign dialog */

type WhereKind = "competition" | "nation" | "region" | "match" | "tournament" | "club" | "free_agents" | "youth" | "everywhere";

export function AssignDialog({
  scoutId,
  start,
  startName,
  onClose,
  onDone,
}: {
  scoutId?: Id;
  start?: Focus;
  startName?: string;
  onClose: () => void;
  onDone: () => void;
}) {
  const [view, setView] = useState<RecruitView | null>(null);
  const [nations, setNations] = useState<NationView[]>([]);
  const [matches, setMatches] = useState<MatchOption[]>([]);
  const [tours, setTours] = useState<Tournament[]>([]);
  const [scout, setScout] = useState<Id | null>(scoutId ?? null);
  const [kind, setKind] = useState<WhereKind>((start?.kind as WhereKind) ?? "competition");
  const [pick, setPick] = useState<string>("");
  const [brief, setBrief] = useState<Brief>({ position: null, min_age: null, max_age: null, max_value: null, max_wage: null, target: "squad" });
  const [fee, setFee] = useState("");
  const [wage, setWage] = useState("");
  const [days, setDays] = useState("90");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    recruitApi.view().then((v) => {
      setView(v);
      if (scout === null) setScout(v.scouts.find((s) => !s.assignment)?.id ?? v.scouts[0]?.id ?? null);
    });
    scoutApi.overview().then((o) => setNations(o.nations));
    scoutApi.matches().then(setMatches);
    scoutApi.tournaments().then(setTours);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!view)
    return (
      <Modal title="New assignment" onClose={onClose}>
        <p className="muted">Loading…</p>
      </Modal>
    );

  const options: [string, string][] =
    kind === "competition"
      ? view.competitions.map(([id, n]) => [String(id), n])
      : kind === "nation"
        ? nations.map((n) => [n.code, `${n.name} (${n.knowledge}% known)`])
        : kind === "region"
          ? view.regions.map((r) => [r, r])
          : kind === "match"
            ? matches.map((m) => [String(m.fixture), `${niceDate(m.date, false)}: ${m.label} (${m.competition})`])
            : kind === "tournament"
              ? tours.map((t) => [`${t.key}|${t.nation ?? ""}`, `${t.name}, ${t.when}${t.open ? " (on now)" : ""}`])
              : kind === "club" && start?.kind === "club"
                ? [[String(start.id), startName ?? "The club"]]
                : [];
  const chosen = pick && options.some(([k]) => k === pick) ? pick : (options[0]?.[0] ?? "");

  const focus = (): Focus | null => {
    switch (kind) {
      case "competition":
        return chosen ? { kind, id: Number(chosen) } : null;
      case "club":
        return chosen ? { kind, id: Number(chosen) } : null;
      case "nation":
        return chosen ? { kind, code: chosen } : null;
      case "region":
        return chosen ? { kind, name: chosen } : null;
      case "match":
        return chosen ? { kind, fixture: Number(chosen) } : null;
      case "tournament": {
        if (!chosen) return null;
        const [key, nation] = chosen.split("|");
        return { kind, key, nation: nation || null };
      }
      default:
        return { kind };
    }
  };

  const submit = async () => {
    const f = focus();
    if (scout === null || !f) return;
    setError(null);
    try {
      await scoutApi.assign(scout, f, { ...brief, max_value: parseMoney(fee), max_wage: parseMoney(wage) }, kind === "match" ? null : days ? Number(days) : null);
      onDone();
    } catch (e) {
      setError(String(e));
    }
  };
  const num = (s: string) => (s ? Number(s) : null);
  const kinds: [WhereKind, string, string][] = [
    ["competition", "League", "Every club in one league"],
    ["nation", "Country", "Every club in one country"],
    ["region", "Region", "Clubs in one region at home"],
    ["match", "One match", "He goes to a match and reports on everyone who plays"],
    ["tournament", "Tournament", "A cup or a youth tournament"],
    ...(start?.kind === "club" ? [["club", "This club", "One club's squad and academy"] as [WhereKind, string, string]] : []),
    ["free_agents", "Free agents", "Players without a club"],
    ["youth", "Youngsters", "Players 19 and under"],
    ["everywhere", "Everywhere", "Anyone, anywhere"],
  ];

  return (
    <Modal
      title="New assignment"
      onClose={onClose}
      size="wide"
      footer={
        <>
          {error && <span className="error small">{error}</span>}
          <span className="spacer" />
          <button onClick={submit} disabled={scout === null || !focus()}>
            Send the scout
          </button>
        </>
      }
    >
      {view.scouts.length === 0 ? (
        <p>You have no scouts. Hire one from the Staff tab first.</p>
      ) : (
        <div className="sc-steps">
          <section>
            <h4>
              <span className="sc-num">1</span> Who
            </h4>
            <select value={scout ?? ""} onChange={(e) => setScout(Number(e.target.value))}>
              {view.scouts.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name} (ability {s.judging_ability}, potential {s.judging_potential}){s.assignment ? " · busy" : ""}
                </option>
              ))}
            </select>
          </section>
          <section>
            <h4>
              <span className="sc-num">2</span> Where
            </h4>
            <div className="sc-seg">
              {kinds.map(([k, t, tip]) => (
                <button key={k} className={kind === k ? "active" : ""} data-tip={tip} onClick={() => (setKind(k), setPick(""))}>
                  {t}
                </button>
              ))}
            </div>
            {options.length > 0 && (
              <select value={chosen} onChange={(e) => setPick(e.target.value)}>
                {options.map(([k, t]) => (
                  <option key={k} value={k}>
                    {t}
                  </option>
                ))}
              </select>
            )}
            {(kind === "match" || kind === "tournament") && options.length === 0 && <p className="muted small">Nothing coming up in the next few weeks.</p>}
            <p className="muted small">{kinds.find(([k]) => k === kind)?.[2]}. Scouting abroad costs more and depends on how well he knows the country.</p>
          </section>
          <section>
            <h4>
              <span className="sc-num">3</span> Brief
            </h4>
            <div className="sc-form">
              <label>
                Looking for
                <select value={brief.target} onChange={(e) => setBrief({ ...brief, target: e.target.value as Target })}>
                  {TARGETS.map(([k, t]) => (
                    <option key={k} value={k}>
                      {t}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Position
                <select value={brief.position ?? ""} onChange={(e) => setBrief({ ...brief, position: (e.target.value || null) as Position | null })}>
                  <option value="">Any</option>
                  {POSITIONS.map((p) => (
                    <option key={p}>{p}</option>
                  ))}
                </select>
              </label>
              <label>
                Age from
                <input type="number" min={15} max={40} value={brief.min_age ?? ""} onChange={(e) => setBrief({ ...brief, min_age: num(e.target.value) })} />
              </label>
              <label>
                Age to
                <input type="number" min={15} max={40} value={brief.max_age ?? ""} onChange={(e) => setBrief({ ...brief, max_age: num(e.target.value) })} />
              </label>
              <label>
                Fee up to
                <input placeholder="e.g. 2m" value={fee} onChange={(e) => setFee(e.target.value)} />
              </label>
              <label>
                Wage up to (a week)
                <input placeholder="e.g. 15k" value={wage} onChange={(e) => setWage(e.target.value)} />
              </label>
            </div>
          </section>
          {kind !== "match" && (
            <section>
              <h4>
                <span className="sc-num">4</span> How long
              </h4>
              <div className="sc-seg">
                {LENGTHS.map(([k, t]) => (
                  <button key={k} className={days === k ? "active" : ""} onClick={() => setDays(k)}>
                    {t}
                  </button>
                ))}
              </div>
            </section>
          )}
        </div>
      )}
    </Modal>
  );
}
