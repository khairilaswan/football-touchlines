import TeamTalk, { Spoken, type Talks } from "./TeamTalk";
import { BRIEF_PHRASES } from "./phrases";
import { useEffect, useMemo, useState } from "react";
import type { AnalysisView, Catalogue, Id, Instructions, LivePlayer, LiveSnapshot, MatchCommand, MatchPlayer, PlayerInstructions, Position, Shout, Slot, SlotPlan, TalkPhase } from "../../../types";
import Modal from "../../../ui/Modal";
import Tabs from "../../../ui/Tabs";
import { api } from "../../../api";
import { PlanEditor, roleShort, TeamInstructions } from "../tactics/controls";
import AnalysisMaps from "../tactics/AnalysisMaps";
import { PRESETS } from "../tactics/MatchPlanTab";
import ShapeBoard from "../tactics/ShapeBoard";
import { sayLines } from "../../../voice/say";
import ChatFace from "../../../ui/ChatFace";
import { EntityLink } from "../../../ui/EntityCard";
import InMatchTacticsV3 from "./InMatchTacticsV3";

export type TouchTab = "tactics" | "talk" | "subs" | "in" | "transition" | "out" | "roles" | "shape" | "plan" | "analysis";

export const SHOUTS: [Shout, string, string][] = [
  ["encourage", "Encourage", "Lift the players. Works best when level or behind."],
  ["praise", "Praise", "Tell them they are doing well. Can make them complacent when losing."],
  ["demand_more", "Demand more", "Ask for more effort. Good when losing; resented when winning."],
  ["fire_up", "Fire up", "Get them into their tackles: more aggression, more fouls."],
  ["calm_down", "Calm down", "Settle nerves and cut out rash challenges."],
  ["focus", "Focus", "Concentrate: fewer careless decisions. Good for seeing a lead out."],
  ["rage", "Lose it", "Tear into them: a jolt when losing badly, resented otherwise, and it costs focus."],
];

export function energyColour(e: number) {
  return e > 0.7 ? "#2e9e5b" : e > 0.5 ? "#c9a227" : "#c94a3f";
}

export function burstColour(e: number, cap: number, overdrafting?: boolean) {
  if (overdrafting) return "#ef4444";
  const ratio = cap > 0.01 ? e / cap : 0;
  return ratio > 0.55 ? "#38bdf8" : ratio > 0.25 ? "#f59e0b" : "#ef4444";
}

export function energyTip(p: Pick<LivePlayer, "fitness" | "energy" | "energy_cap" | "overdrafting">) {
  const fit = Math.round(p.fitness * 100);
  const en = Math.round(p.energy * 100);
  const cap = Math.round((p.energy_cap ?? p.fitness) * 100);
  return `Fitness ${fit}% · Energy ${en}% (cap ${cap}%)${p.overdrafting ? " · ⚠ Overdrafting (draining fitness & injury risk)" : ""}`;
}

export function EnergyMeter({
  p,
  className = "energy",
}: {
  p: Pick<LivePlayer, "fitness" | "energy" | "energy_cap" | "overdrafting">;
  className?: string;
}) {
  const fit = Math.max(0, Math.min(1, p.fitness));
  const en = Math.max(0, Math.min(1, p.energy));
  const cap = Math.max(0, Math.min(1, p.energy_cap ?? fit));
  return (
    <span className={`${className}${p.overdrafting ? " overdraft" : ""}`}>
      <span className="fit-cap" style={{ width: `${fit * 100}%`, background: energyColour(fit) }} />
      <span className="burst-fill" style={{ width: `${en * 100}%`, background: burstColour(en, cap, p.overdrafting) }} />
    </span>
  );
}

/** Assigns the players on the pitch to the slots of a new formation. */
export function autoAssign(slots: Position[], players: { id: Id; position: Position; natural: Position }[]): (Id | null)[] {
  const left = [...players];
  const out: (Id | null)[] = slots.map(() => null);
  const take = (i: number, pick: (p: (typeof left)[number]) => boolean) => {
    const k = left.findIndex(pick);
    if (k >= 0) out[i] = left.splice(k, 1)[0].id;
  };
  // Same slot position first, then natural position, then anyone (keepers stay keepers).
  slots.forEach((s, i) => take(i, (p) => p.position === s && (s === "GK") === (p.natural === "GK")));
  slots.forEach((s, i) => out[i] === null && take(i, (p) => p.natural === s));
  slots.forEach((s, i) => out[i] === null && take(i, (p) => (s === "GK") === (p.position === "GK")));
  slots.forEach((_, i) => out[i] === null && take(i, () => true));
  return out;
}

export type { Talks } from "./TeamTalk";

const NEUTRAL: PlayerInstructions = {
  shooting: 0,
  dribbling: 0,
  passing: 0,
  crossing: 0,
  forward_runs: 0,
  width: 0,
  channels: false,
  hold_position: false,
  roam: false,
  dribble_direction: "standard",
  hold_up: false,
  cross_from: "standard",
  cross_target: "any",
  pressing: 0,
  tackling: 0,
  mark_tightly: false,
  mark_position: null,
  mark_player: null,
  stay_back: false,
  attack_space: "auto",
  through_balls: 0,
  cutbacks: false,
  weak_side: false,
  third_man: false,
  stay_forward: false,
  drop_deeper: false,
  press_player: null,
  protect: null,
  shadow_playmaker: false,
  cover_full_back: false,
  zone: null,
  effort: 0,
};

const GROUP: Record<Position, string> = { GK: "gk", LB: "def", CB: "def", RB: "def", DM: "mid", CM: "mid", AM: "mid", LW: "att", RW: "att", ST: "att" };

/** How well a bench player's position fits the one he would take over. */
function fit(natural: Position, slot: Position): [string, string] | null {
  if (natural === slot) return ["natural", "Natural"];
  if (GROUP[natural] === GROUP[slot]) return ["ok", "Can cover"];
  if ((natural === "GK") !== (slot === "GK")) return ["bad", "Out of position"];
  return ["poor", "Unfamiliar"];
}
const fitRank = (natural: Position, slot: Position) => (natural === slot ? 0 : GROUP[natural] === GROUP[slot] ? 1 : (natural === "GK") !== (slot === "GK") ? 3 : 2);

const planOf = (p: LivePlayer): SlotPlan => ({ role: p.role, oop_role: p.oop_role, instructions: p.instructions });

export default function TouchlineDialog({
  catalogue,
  snapshot,
  side,
  name,
  natural,
  bench,
  initialTab,
  notice,
  preselectOff,
  subsMade = [],
  talkPhase = null,
  onSnapshot,
  atBreak,
  talks,
  onTalk,
  onClose,
  onCommand,
}: {
  catalogue: Catalogue;
  snapshot: LiveSnapshot;
  side: number;
  name: (id: Id) => string;
  natural: (id: Id) => Position;
  bench: MatchPlayer[];
  initialTab: TouchTab;
  notice: string | null;
  preselectOff: Id | null;
  /** Substitutions this side has already made. */
  subsMade?: { off: Id; on: Id; minute: string }[];
  /** Whether a dressing-room talk is on now (shows the Team talk tab). */
  talkPhase?: TalkPhase | null;
  /** A talk changed the match picture. */
  onSnapshot: (s: LiveSnapshot) => void;
  atBreak: boolean;
  talks: Talks;
  onTalk: (t: Talks) => void;
  onClose: () => void;
  /** Sends a change; resolves to the reaction line, or null when it failed. */
  onCommand: (c: MatchCommand) => Promise<string | null>;
}) {
  const normalizeTab = (t: TouchTab): TouchTab =>
    t === "talk" || t === "plan" || t === "analysis" ? t : "tactics";
  const initialPhase: "ip" | "oop" | "transition" =
    initialTab === "out" ? "oop" : initialTab === "transition" ? "transition" : "ip";
  const [tab, setTab] = useState<TouchTab>(normalizeTab(initialTab));
  const [feedback, setFeedback] = useState<string | null>(null);
  const onPitch = snapshot.players.filter((p) => p.team === side && p.on_pitch);
  const used = new Set(snapshot.players.filter((p) => p.team === side).map((p) => p.id));
  const subsLeft = snapshot.max_subs - snapshot.subs_used[side];
  const surname = (id: Id) => name(id).split(" ").slice(-1)[0];

  async function send(c: MatchCommand) {
    const line = await onCommand(c);
    if (line !== null) setFeedback(line);
    return line;
  }

  // ----- team instructions
  const [instr, setInstr] = useState<Instructions>(snapshot.instructions[side]);
  const [dirty, setDirty] = useState(false);

  // ----- roles
  const [player, setPlayer] = useState<Id | null>(onPitch[0]?.id ?? null);
  const current = onPitch.find((p) => p.id === player) ?? onPitch[0];
  const [plan, setPlan] = useState<SlotPlan | null>(current ? planOf(current) : null);
  const planDirty = !!current && !!plan && JSON.stringify(plan) !== JSON.stringify(planOf(current));
  function pick(id: Id) {
    setPlayer(id);
    const p = onPitch.find((x) => x.id === id);
    if (p) setPlan(planOf(p));
  }

  // ----- substitutions
  const [off, setOff] = useState<Id | null>(preselectOff);
  const [pairs, setPairs] = useState<[Id, Id][]>([]);
  const freeBench = bench.filter((p) => !used.has(p.id));
  const posOf = (id: Id): Position => onPitch.find((p) => p.id === id)?.position ?? natural(id);
  const benchSorted = off === null ? freeBench : [...freeBench].sort((a, b) => fitRank(a.natural_position, posOf(off)) - fitRank(b.natural_position, posOf(off)));

  // ----- formation
  const layoutOf = (f: string): Slot[] => catalogue.layouts.find(([n]) => n === f)?.[1] ?? catalogue.layouts[0][1];
  const [formation, setFormation] = useState(snapshot.formation[side]);
  const [assignment, setAssignment] = useState<(Id | null)[]>([]);
  const [slotSel, setSlotSel] = useState(0);
  const pitchKey = onPitch.map((p) => p.id).join(",");
  const reassign = (f: string) =>
    setAssignment(
      autoAssign(
        layoutOf(f).map((s) => s.position),
        onPitch.map((p) => ({ id: p.id, position: p.position, natural: natural(p.id) })),
      ),
    );
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => reassign(formation), [pitchKey]);
  const layout = layoutOf(formation);
  // Spots dragged on the board; null until something is moved.
  const [spots, setSpots] = useState<Slot[] | null>(null);
  const sameFormation = formation === snapshot.formation[side];
  const baseSpots: Slot[] = layout.map((s, i) => {
    const p = sameFormation ? onPitch.find((x) => x.id === assignment[i]) : undefined;
    return p && p.ip_slot.position === s.position ? p.ip_slot : s;
  });
  const shownSpots = spots ?? baseSpots;
  function place(i: number, id: Id) {
    const next = [...assignment];
    const j = next.indexOf(id);
    if (j >= 0) next[j] = next[i] ?? null;
    next[i] = id;
    setAssignment(next);
    setSlotSel(i);
  }
  const [oopFormation, setOopFormation] = useState<string>("__keep");
  const changedShape = useMemo(() => formation !== snapshot.formation[side] || oopFormation !== "__keep", [formation, oopFormation, snapshot, side]);
  const [saved, setSaved] = useState<string[]>([]);
  useEffect(() => {
    api
      .tacticView()
      .then((v) => setSaved(v.saved))
      .catch(() => setSaved([]));
  }, []);

  /** Switches to a saved tactic: shapes, roles, instructions and set pieces. */
  async function switchTo(savedName: string) {
    try {
      const t = await api.savedTacticGet(savedName);
      const slots = t.shape.length === 11 ? t.shape : layoutOf(t.formation);
      const assignment = autoAssign(
        slots.map((s) => s.position),
        onPitch.map((p) => ({ id: p.id, position: p.position, natural: natural(p.id) })),
      );
      const line = await send({ type: "formation", formation: t.formation, assignment, plans: t.plans, shape: t.shape, oop_formation: t.oop_formation, oop_shape: t.oop_shape });
      if (line === null) return;
      await send({ type: "instructions", instructions: t.instructions });
      await send({ type: "set_pieces", set_pieces: t.set_pieces });
      await send({ type: "opposition", opposition: t.opposition });
      setInstr(t.instructions);
      setFormation(t.formation);
      setOopFormation("__keep");
      setFeedback(`Switched to ${savedName}: ${line}`);
    } catch (e) {
      setFeedback(String(e));
    }
  }


  const tabs: [TouchTab, string, string?, string?][] = [
    ...(talkPhase ? [["talk", "Team talk", undefined, "Talk to the team and to individual players"] as [TouchTab, string, string?, string?]] : []),
    ["tactics", "Tactics & Subs", `${subsLeft}`, "Main-game V3 tactics board, live matchday squad, substitutions and roles"],
    ["plan", "Assistant and plan", snapshot.suggestions?.[side]?.length ? `${snapshot.suggestions[side].length}` : undefined, "The assistant's suggestions, quick changes and the match plan"],
    ["analysis", "Analysis", undefined, "Maps of the match so far"],
  ];

  // ----- analysis
  const [analysis, setAnalysis] = useState<AnalysisView | null>(null);
  useEffect(() => {
    if (tab === "analysis")
      api
        .matchAnalysis()
        .then(setAnalysis)
        .catch((e) => setFeedback(String(e)));
  }, [tab, snapshot.frame]);
  const delegated = snapshot.delegated?.[side] ?? false;
  const matchPlan = snapshot.plans?.[side];
  const active = snapshot.plan_active?.[side] ?? [];

  return (
    <Modal title="Touchline" onClose={onClose} size="huge" className="touchline" footer={<button onClick={onClose}>{atBreak ? "Done" : "Back to the match"}</button>}>
      {notice && <div className="notice">{notice}</div>}
      <Tabs value={tab} onChange={(t) => (setTab(t), setFeedback(null))} tabs={tabs} />
      {feedback && <div className="feedback">✓ {feedback}</div>}

      {tab === "talk" && (
        <TeamTalk
          phase={talkPhase ?? "half_time"}
          side={side}
          snapshot={snapshot}
          players={onPitch}
          bench={bench.map((p) => p.id)}
          name={name}
          talks={talks}
          onTalk={onTalk}
          onSnapshot={onSnapshot}
        />
      )}

      {tab === "tactics" && (
        <InMatchTacticsV3
          catalogue={catalogue}
          snapshot={snapshot}
          side={side}
          name={name}
          natural={natural}
          bench={bench}
          subsMade={subsMade}
          preselectOff={preselectOff}
          initialPhase={initialPhase}
          onSnapshot={onSnapshot}
          onCommand={onCommand}
          onFeedback={setFeedback}
        />
      )}

      {tab === "subs" && (
        <div className="subs-board">
          <div className="subs-head">
            <span className="subs-count" data-tip="Substitutions left in this match">
              {Array.from({ length: snapshot.max_subs }, (_, k) => (
                <span key={k} className={k < snapshot.subs_used[side] ? "used" : k < snapshot.subs_used[side] + pairs.length ? "queued" : ""} />
              ))}
              <strong>{subsLeft - pairs.length}</strong> of {snapshot.max_subs} left
            </span>
            <span className="muted small">
              {off === null ? "1. Pick the player to take off." : `2. Pick who replaces ${surname(off)}. The bench is sorted by fit for ${posOf(off)}.`}
            </span>
          </div>
          <div className="subs-cols">
            <section>
              <h3>On the pitch</h3>
              <div className="picker-list">
                {onPitch.map((p) => {
                  const queued = pairs.find(([o]) => o === p.id);
                  return (
                    <button key={p.id} className={`${off === p.id ? "on" : ""}${queued ? " queued" : ""}`} disabled={!!queued || subsLeft - pairs.length <= 0} onClick={() => setOff(off === p.id ? null : p.id)}>
                      <span className={`pos pos-${p.position}`}>{p.position}</span>
                      <span>
                        <span className="muted">{p.number}</span> {name(p.id)}
                        {p.injured && <span className="negative"> injured</span>}
                        {p.yellow > 0 && <span className="card-y" data-tip="Booked" />}
                        {queued && <span className="sub-out-tag"> ▼ off for {surname(queued[1])}</span>}
                      </span>
                      <span data-tip={energyTip(p)}>
                        <EnergyMeter p={p} />
                      </span>
                      <strong data-tip="Match rating so far">{p.rating.toFixed(1)}</strong>
                    </button>
                  );
                })}
              </div>
            </section>
            <section>
              <h3>Bench</h3>
              <div className="picker-list">
                {freeBench.length === 0 && <p className="muted">Nobody left on the bench.</p>}
                {benchSorted.map((p) => {
                  const queued = pairs.some(([, n]) => n === p.id);
                  const f = off === null ? null : fit(p.natural_position, posOf(off));
                  return (
                    <button
                      key={p.id}
                      className={queued ? "queued" : ""}
                      disabled={queued || off === null}
                      data-tip={off === null ? "Pick a player to take off first" : undefined}
                      onClick={() => {
                        if (off === null) return;
                        setPairs([...pairs, [off, p.id]]);
                        setOff(null);
                      }}
                    >
                      <span className={`pos pos-${p.natural_position}`}>{p.natural_position}</span>
                      <span>
                        <span className="muted">{p.number}</span> {p.name}
                        {f && <span className={`fit fit-${f[0]}`}> {f[1]}</span>}
                        {queued && <span className="sub-in-tag"> ▲ coming on</span>}
                        <WarmTag snapshot={snapshot} side={side} player={p.id} />
                      </span>
                      <span className="energy" data-tip={`Condition ${Math.round(p.condition * 100)}%`}>
                        <span style={{ width: `${p.condition * 100}%`, background: energyColour(p.condition) }} />
                      </span>
                      <span />
                    </button>
                  );
                })}
              </div>
            </section>
            <section className="subs-summary">
              <h3>Changes to make</h3>
              {pairs.length === 0 && <p className="muted small">None yet. Each change you pick appears here; nothing happens on the pitch until you confirm.</p>}
              {pairs.map(([o, n], k) => (
                <div className="sub-card" key={`${o}-${n}`}>
                  <div>
                    <div className="sub-off">
                      ▼ <span className={`pos pos-${posOf(o)}`}>{posOf(o)}</span> {name(o)}
                    </div>
                    <div className="sub-on">
                      ▲ {name(n)} <span className="muted small">takes the same position and role</span>
                    </div>
                    <SubWord player={n} name={name(n)} snapshot={snapshot} side={side} onSnapshot={onSnapshot} />
                  </div>
                  <button className="secondary small" aria-label={`Cancel ${surname(o)} off for ${surname(n)}`} onClick={() => setPairs(pairs.filter((_, j) => j !== k))}>
                    ×
                  </button>
                </div>
              ))}
              <div className="row spread">
                <button className="secondary" disabled={pairs.length === 0 && off === null} onClick={() => (setPairs([]), setOff(null))}>
                  Clear
                </button>
                <button
                  disabled={pairs.length === 0 || pairs.length > subsLeft}
                  onClick={async () => {
                    if ((await send({ type: "substitutions", pairs })) !== null) setPairs([]);
                    setOff(null);
                  }}
                >
                  {pairs.length > 1 ? `Confirm ${pairs.length} substitutions` : "Confirm substitution"}
                </button>
              </div>
              <h3>Already made</h3>
              {subsMade.length === 0 ? (
                <p className="muted small">No substitutions yet.</p>
              ) : (
                <ul className="subs-made">
                  {subsMade.map((m) => (
                    <li key={`${m.off}-${m.on}`}>
                      <span className="minute">{m.minute}</span>
                      <span className="sub-off">▼ {name(m.off)}</span>
                      <span className="sub-on">▲ {name(m.on)}</span>
                    </li>
                  ))}
                </ul>
              )}
              <p className="muted small">Use Roles or Formation to move players around after a change.</p>
            </section>
          </div>
        </div>
      )}

      {(tab === "in" || tab === "transition" || tab === "out") && (
        <>
          <TeamInstructions
            value={instr}
            phase={tab}
            onChange={(next) => {
              setInstr(next);
              setDirty(true);
            }}
          />
          <div className="row end">
            <button
              disabled={!dirty}
              onClick={async () => {
                if ((await send({ type: "instructions", instructions: instr })) !== null) setDirty(false);
              }}
            >
              Apply team instructions
            </button>
          </div>
        </>
      )}

      {tab === "roles" && (
        <div className="tactics-board">
          <div className="picker-list">
            {onPitch.map((p) => {
              const r = catalogue.roles.find((x) => x.role === p.role);
              return (
                <button key={p.id} className={current?.id === p.id ? "on" : ""} onClick={() => pick(p.id)}>
                  <span className={`pos pos-${p.position}`}>{p.position}</span>
                  <span>{name(p.id)}</span>
                  <span className="muted small">
                    {r ? r.name : ""}
                    {p.oop_role !== p.role ? ` / ${catalogue.roles.find((x) => x.role === p.oop_role)?.name ?? ""}` : ""}
                  </span>
                  <span />
                </button>
              );
            })}
          </div>
          {current && plan && (
            <div style={{ display: "grid", gap: 10, alignContent: "start" }}>
              <PlanEditor plan={plan} roles={catalogue.roles} defaults={catalogue.defaults} position={current.position} oopPosition={current.oop_slot.position} onChange={setPlan} />
              <div className="row end">
                {!planDirty && <span className="muted small">Change the roles or instructions, then apply.</span>}
                <button disabled={!planDirty} onClick={() => send({ type: "plan", player: current.id, plan })}>
                  Apply to {surname(current.id)}
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      {tab === "shape" && (
        <div className="touch-shape">
          <section>
            {saved.length > 0 && (
              <div className="row tight" style={{ flexWrap: "wrap", marginBottom: 8 }}>
                <span className="muted small">Switch to a saved tactic:</span>
                {saved.map((n) => (
                  <button key={n} className="secondary small" onClick={() => switchTo(n)} data-tip="Shapes, roles, instructions, set pieces and opposition instructions all change at once">
                    {n}
                  </button>
                ))}
              </div>
            )}
            <label className="field">
              <span className="muted small">With the ball</span>
              <select
                value={formation}
                onChange={(e) => {
                  setFormation(e.target.value);
                  reassign(e.target.value);
                  setSpots(null);
                  setSlotSel(0);
                }}
              >
                {catalogue.formations.map((f) => (
                  <option key={f}>{f}</option>
                ))}
              </select>
            </label>
            <label className="field" data-tip="The shape the team drops into without the ball">
              <span className="muted small">Without the ball</span>
              <select value={oopFormation} onChange={(e) => setOopFormation(e.target.value)}>
                <option value="__keep">{formation === snapshot.formation[side] ? "Keep as it is" : "Same shape"}</option>
                <option value="">Same shape</option>
                {catalogue.formations.map((f) => (
                  <option key={f}>{f}</option>
                ))}
              </select>
            </label>
            <ShapeBoard
              className="small-pitch"
              slots={shownSpots}
              selected={slotSel}
              onSelect={setSlotSel}
              onMove={(i, x, y) => setSpots(shownSpots.map((s, k) => (k === i ? { ...s, x, y } : s)))}
              onSwap={(a, b) => {
                const next = [...assignment];
                [next[a], next[b]] = [next[b] ?? null, next[a] ?? null];
                setAssignment(next);
                setSlotSel(b);
              }}
              onDropPlayer={place}
              label={(i) => {
                const s = layout[i];
                const id = assignment[i] ?? null;
                const p = id !== null ? onPitch.find((x) => x.id === id) : undefined;
                const off = id !== null && natural(id) !== s.position;
                const role = p && p.position === s.position ? catalogue.roles.find((r) => r.role === p.role) : undefined;
                return {
                  off,
                  tip: `${off ? "Not this player's natural position. " : ""}Drag to move the spot, or drop it on another to swap players.`,
                  body: (
                    <>
                      <span className={`pos pos-${s.position}`}>{s.position}</span>
                      {role && p && <span className="role-chip">{roleShort(role.name)}</span>}
                      <small>{id !== null ? surname(id) : "—"}</small>
                      {p && <EnergyMeter p={p} className="slot-energy" />}
                    </>
                  ),
                };
              }}
            />
            <p className="muted small">
              Drag a spot to move it, drop one player on another to swap them, or drag a name from the list onto a spot.
              {spots && (
                <button className="link small" onClick={() => setSpots(null)}>
                  {" "}
                  Reset spots
                </button>
              )}
            </p>
          </section>
          <section>
            <h3>
              <span className={`pos pos-${layout[slotSel]?.position}`}>{layout[slotSel]?.position}</span> Who plays here?
            </h3>
            <div className="picker-list">
              {onPitch.map((p) => (
                <button
                  key={p.id}
                  className={assignment[slotSel] === p.id ? "on" : ""}
                  draggable
                  onDragStart={(e) => e.dataTransfer.setData("text/fsw-player", String(p.id))}
                  onClick={() => place(slotSel, p.id)}
                >
                  <span className={`pos pos-${natural(p.id)}`}>{natural(p.id)}</span>
                  <span>{name(p.id)}</span>
                  <span className="muted small">{p.position !== natural(p.id) ? `now ${p.position}` : ""}</span>
                  <span />
                </button>
              ))}
            </div>
            <p className="muted small">Players moved to a new position take its default role; change it on the Roles tab.</p>
            <div className="row end">
              <button
                disabled={!changedShape && !spots && assignment.every((id, i) => onPitch.find((p) => p.id === id)?.position === layout[i]?.position)}
                onClick={() => {
                  // Players who stay in their position keep their role; the rest take the default.
                  const plans = layout.map((slot, i) => {
                    const p = onPitch.find((x) => x.id === assignment[i]);
                    if (p && p.position === slot.position) return planOf(p);
                    const d = catalogue.defaults.find(([pos]) => pos === slot.position);
                    return { role: d ? d[1] : (p?.role ?? ""), oop_role: null, instructions: { ...NEUTRAL } } as SlotPlan;
                  });
                  // Keeping the shape without the ball: each player keeps their spot.
                  const keep = oopFormation === "__keep" && formation === snapshot.formation[side];
                  const oopShape = keep ? assignment.map((id) => onPitch.find((p) => p.id === id)?.oop_slot) : [];
                  // The same formation keeps any custom spots with the ball too.
                  const sameShape = formation === snapshot.formation[side];
                  const ipShape = spots ? spots : sameShape ? assignment.map((id) => onPitch.find((p) => p.id === id)?.ip_slot) : [];
                  send({
                    type: "formation",
                    formation,
                    assignment,
                    plans,
                    shape: ipShape.every((x) => x) ? (ipShape as Slot[]) : [],
                    oop_formation: oopFormation && oopFormation !== "__keep" ? oopFormation : null,
                    oop_shape: oopShape.every((s) => s) ? (oopShape as Slot[]) : [],
                  }).then((l) => l !== null && setSpots(null));
                }}
              >
                {changedShape ? `Switch to ${formation}` : "Apply positions"}
              </button>
            </div>
          </section>
        </div>
      )}

      {tab === "plan" && (
        <div className="two-col">
          <section>
            <h3>The assistant says</h3>
            {snapshot.suggestions?.[side]?.length ? (
              <div className="touch-suggestions">
                {snapshot.suggestions[side].map((sg, i) => (
                  <div key={i}>
                    <span>{sg.text}</span>
                    {sg.preset !== "none" && (
                      <button className="secondary small" onClick={() => send({ type: "preset", preset: sg.preset })}>
                        Do it
                      </button>
                    )}
                  </div>
                ))}
              </div>
            ) : (
              <p className="muted">Nothing to suggest right now.</p>
            )}
            <h3>Quick changes</h3>
            <div className="shouts">
              {PRESETS.filter(([p]) => p !== "none").map(([p, text, tip]) => (
                <button key={p} className="secondary" data-tip={tip} onClick={() => send({ type: "preset", preset: p })}>
                  {text}
                </button>
              ))}
            </div>
            <button className="secondary small" style={{ marginTop: 8 }} onClick={() => send({ type: "revert" })} data-tip="Go back to the instructions and shape the team started the match with">
              Back to the starting tactic
            </button>
          </section>
          <section>
            <h3>Who runs the touchline</h3>
            <label className="check" data-tip="The assistant makes tactical changes and substitutions as an AI manager would, until you take back control.">
              <input type="checkbox" checked={delegated} onChange={(e) => send({ type: "delegate", on: e.target.checked })} />
              Let the assistant make the changes
            </label>
            <h3>Match plan</h3>
            {matchPlan && matchPlan.rules.length ? (
              <table className="lineup-table">
                <tbody>
                  {matchPlan.rules.map((r, i) => (
                    <tr key={i} className={active[i] ? "highlight" : ""}>
                      <td>{r.name || PRESETS.find((p) => p[0] === r.then.preset)?.[1]}</td>
                      <td className="muted small">
                        from {r.when.from_minute}′{r.when.to_minute ? ` to ${r.when.to_minute}′` : ""}
                      </td>
                      <td className="muted small">{active[i] ? "In force" : ""}</td>
                      <td>
                        <button className="secondary small" onClick={() => send({ type: "match_plan", plan: { ...matchPlan, rules: matchPlan.rules.filter((_, k) => k !== i) } })} data-tip="Drop this rule for the rest of the match">
                          Drop
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p className="muted">No plan rules for this match. Set them up before kick-off in Tactics, Match plan.</p>
            )}
            {matchPlan && matchPlan.subs.length > 0 && <p className="muted small">{matchPlan.subs.length} planned substitution(s).</p>}
          </section>
        </div>
      )}

      {tab === "analysis" && (analysis ? <AnalysisMaps view={analysis} /> : <p className="muted">Loading…</p>)}
    </Modal>
  );
}

/** Whether a substitute is warm, warming up or cold. */
function WarmTag({ snapshot, side, player }: { snapshot: LiveSnapshot; side: number; player: Id }) {
  const prep = snapshot.bench_prep?.find((b) => b.team === side && b.player === player);
  if (!prep || prep.warming === null) return null;
  return prep.ready ? (
    <span className="tag good small" data-tip="Warmed up: he comes on sharp">
      {" "}
      warm
    </span>
  ) : (
    <span className="tag small" data-tip="Still warming up">
      {" "}
      warming {prep.warming}'
    </span>
  );
}

/** A word with a substitute before he goes on: ready-made lines or your own words (LLM), and his answer. */
export function SubWord({ player, name, snapshot, side, onSnapshot }: { player: Id; name: string; snapshot: LiveSnapshot; side: number; onSnapshot: (s: LiveSnapshot) => void }) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState("");
  const [tone, setTone] = useState<Shout | "auto">("auto");
  const [said, setSaid] = useState<{ you: string; them: string; landed: string } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const briefed = snapshot.bench_prep?.some((b) => b.team === side && b.player === player && b.briefed !== null) ?? false;
  async function word(text: string, shout: Shout | null) {
    const clean = text.trim();
    if (!clean || busy) return;
    setBusy(true);
    setErr(null);
    try {
      const r = await api.benchTalk({ kind: "player", id: player }, clean, shout, "brief", []);
      onSnapshot(r.snapshot);
      setSaid({ you: clean, them: r.said.text, landed: r.line });
      sayLines("bench", [{ who: { kind: "player", id: player }, text: r.said.text }], "stadium");
      setDraft("");
      setOpen(false);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  }
  const first = name.split(" ").slice(-1)[0];
  return (
    <div className="sub-word">
      {said ? (
        <div className="small">
          <div>
            <strong>You:</strong> “{said.you}”{said.landed && <span className="muted"> · {said.landed}</span>}
          </div>
          <div className="dock-them dock-line">
            <ChatFace who={{ kind: "player", id: player }} name={name} size={22} />
            <span className="face-body">
              <strong>
                <EntityLink kind="player" id={player}>
                  {first}
                </EntityLink>
                :{" "}
              </strong>
              <Spoken text={said.them} />
            </span>
          </div>
        </div>
      ) : briefed ? (
        <span className="muted small">You have had a word with {first}.</span>
      ) : (
        <>
          <button className="link small" onClick={() => setOpen((o) => !o)} aria-expanded={open} data-tip="What you tell him before he goes on lifts (or rattles) him when he comes on, depending on who he is.">
            Have a word with {first} before he goes on ▾
          </button>
          {open && (
            <div className="sub-word-box">
              <div className="bench-asks brief">
                {BRIEF_PHRASES.map((p) => (
                  <button key={p.text} className="chip small" disabled={busy} onClick={() => word(p.text, p.tone)}>
                    {p.text}
                  </button>
                ))}
              </div>
              <form
                className="row tight"
                style={{ marginTop: 6 }}
                onSubmit={(e) => {
                  e.preventDefault();
                  void word(draft, tone === "auto" ? null : tone);
                }}
              >
                <input
                  type="text"
                  value={draft}
                  disabled={busy}
                  onChange={(e) => setDraft(e.target.value)}
                  placeholder={`Tell ${first} in your own words…`}
                  style={{ flex: 1, minWidth: 140 }}
                />
                <select
                  value={tone}
                  disabled={busy}
                  onChange={(e) => setTone(e.target.value as Shout | "auto")}
                  aria-label="Tone"
                  className="small"
                >
                  <option value="auto">Read from my words</option>
                  <option value="encourage">Encourage</option>
                  <option value="fire_up">Fire up</option>
                  <option value="demand_more">Demand more</option>
                  <option value="calm_down">Calm down</option>
                  <option value="focus">Focus</option>
                  <option value="praise">Praise</option>
                </select>
                <button type="submit" className="small" disabled={busy || !draft.trim()}>
                  {busy ? "…" : "Say it"}
                </button>
              </form>
            </div>
          )}
        </>
      )}
      {err && <p className="muted small">{err}</p>}
    </div>
  );
}
