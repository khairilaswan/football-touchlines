import { useEffect, useMemo, useState } from "react";
import type {
  Catalogue,
  Id,
  Instructions,
  LivePlayer,
  LiveSnapshot,
  MatchCommand,
  MatchPlayer,
  Position,
  Slot,
  SlotPlan,
} from "../../../types";
import { api } from "../../../api";
import { PlanEditor, roleShort, TeamInstructions } from "../tactics/controls";
import { toBoard } from "../tactics/ShapeBoard";
import { spotLabel } from "../../../ui/pitchSpots";
import { autoAssign, energyColour, EnergyMeter, energyTip, SubWord } from "./TouchlineDialog";
import "./in-match-tactics.css";

type PhaseTab = "ip" | "oop" | "transition";

const MENTALITIES: [string, number][] = [
  ["Very Defensive", 15],
  ["Defensive", 30],
  ["Cautious", 42],
  ["Balanced", 50],
  ["Positive", 62],
  ["Attacking", 75],
  ["Very Attacking", 90],
];

function mentalityLabel(v: number): string {
  let best = MENTALITIES[3][0];
  let diff = 999;
  for (const [label, n] of MENTALITIES) {
    const d = Math.abs(v - n);
    if (d < diff) {
      diff = d;
      best = label;
    }
  }
  return best;
}

const GROUP: Record<Position, string> = {
  GK: "gk",
  LB: "def",
  CB: "def",
  RB: "def",
  DM: "mid",
  CM: "mid",
  AM: "mid",
  LW: "att",
  RW: "att",
  ST: "att",
};

function fitBadge(natural: Position, slot: Position): { cls: string; label: string } {
  if (natural === slot) return { cls: "good", label: "Natural" };
  if (GROUP[natural] === GROUP[slot]) return { cls: "mid", label: "Can cover" };
  if ((natural === "GK") !== (slot === "GK")) return { cls: "bad", label: "Out of pos." };
  return { cls: "low", label: "Unfamiliar" };
}

function fitRank(natural: Position, slot: Position): number {
  return natural === slot ? 0 : GROUP[natural] === GROUP[slot] ? 1 : (natural === "GK") !== (slot === "GK") ? 3 : 2;
}

function lineTone(pos: Position): "gk" | "def" | "mid" | "att" {
  if (pos === "GK") return "gk";
  if (pos === "CB" || pos === "LB" || pos === "RB") return "def";
  if (pos === "DM" || pos === "CM" || pos === "AM") return "mid";
  return "att";
}

/** Translate live PDS states / rating into FM-style matchday body language. */
function bodyLanguage(p: LivePlayer): { text: string; tone: "good" | "warn" | "bad" | "neutral" } {
  const st = (p.states ?? []).map((s) => s.toLowerCase());
  if (st.some((s) => s.includes("fired") || s.includes("inspired") || s.includes("zone"))) {
    return { text: "Appeared inspired", tone: "good" };
  }
  if (st.some((s) => s.includes("confidence") || s.includes("boost") || s.includes("determined") || s.includes("prove"))) {
    return { text: "Seemed motivated", tone: "good" };
  }
  if (st.some((s) => s.includes("rattled") || s.includes("angry") || s.includes("frustrated"))) {
    return { text: "Looks rattled", tone: "bad" };
  }
  if (st.some((s) => s.includes("nervous") || s.includes("anxious") || s.includes("burnout") || s.includes("distracted"))) {
    return { text: "Looks anxious", tone: "warn" };
  }
  if (p.overdrafting || p.fitness < 0.48) {
    return { text: "Looking jaded", tone: "warn" };
  }
  if (p.rating >= 7.4) return { text: "Appeared confident", tone: "good" };
  if (p.rating <= 6.0 && p.minutes >= 20) return { text: "Looking frustrated", tone: "warn" };
  return { text: "Composed", tone: "neutral" };
}

const planOf = (p: LivePlayer): SlotPlan => ({
  role: p.role,
  oop_role: p.oop_role,
  instructions: p.instructions,
});

export interface InMatchTacticsV3Props {
  catalogue: Catalogue;
  snapshot: LiveSnapshot;
  side: number;
  name: (id: Id) => string;
  natural: (id: Id) => Position;
  bench: MatchPlayer[];
  subsMade: { off: Id; on: Id; minute: string }[];
  preselectOff: Id | null;
  initialPhase?: PhaseTab;
  onSnapshot: (s: LiveSnapshot) => void;
  onCommand: (c: MatchCommand) => Promise<string | null>;
  onFeedback: (msg: string) => void;
}

export default function InMatchTacticsV3({
  catalogue,
  snapshot,
  side,
  name,
  natural,
  bench,
  subsMade,
  preselectOff,
  initialPhase = "ip",
  onSnapshot,
  onCommand,
  onFeedback,
}: InMatchTacticsV3Props) {
  const onPitch = useMemo(
    () => snapshot.players.filter((p) => p.team === side && p.on_pitch),
    [snapshot.players, side],
  );
  const used = useMemo(
    () => new Set(snapshot.players.filter((p) => p.team === side).map((p) => p.id)),
    [snapshot.players, side],
  );
  const freeBench = useMemo(() => bench.filter((p) => !used.has(p.id)), [bench, used]);
  const subsLeft = snapshot.max_subs - snapshot.subs_used[side];
  const surname = (id: Id) => name(id).split(" ").slice(-1)[0];

  const [phaseTab, setPhaseTab] = useState<PhaseTab>(initialPhase);
  const [savedNames, setSavedNames] = useState<string[]>([]);
  useEffect(() => {
    api.tacticView().then((v) => setSavedNames(v.saved)).catch(() => setSavedNames([]));
  }, []);

  // --- Staged tactical state (FM Slide 9 atomic Undo / Cancel / Confirm Changes) ---
  const [instr, setInstr] = useState<Instructions>(snapshot.instructions[side]);
  const [instrDirty, setInstrDirty] = useState(false);

  const layoutOf = (f: string): Slot[] =>
    catalogue.layouts.find(([n]) => n === f)?.[1] ?? catalogue.layouts[0][1];
  const [formation, setFormation] = useState(snapshot.formation[side]);
  const [oopFormation, setOopFormation] = useState<string>("__keep");
  const [assignment, setAssignment] = useState<(Id | null)[]>([]);
  const [shapeDirty, setShapeDirty] = useState(false);

  const [pairs, setPairs] = useState<[Id, Id][]>([]);
  const [pickOff, setPickOff] = useState<Id | null>(preselectOff);
  const [roleEdits, setRoleEdits] = useState<Record<number, SlotPlan>>({});
  const [editingPlayer, setEditingPlayer] = useState<Id | null>(null);
  const [dragPayload, setDragPayload] = useState<{ kind: "pitch" | "bench"; id: Id; slotIdx?: number } | null>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [applying, setApplying] = useState(false);

  const pitchKey = onPitch.map((p) => p.id).join(",");

  // Sync baseline assignment whenever the on-pitch XI changes (after confirmed sub/red card).
  useEffect(() => {
    const baseLayout = layoutOf(snapshot.formation[side]);
    const assigned = autoAssign(
      baseLayout.map((s) => s.position),
      onPitch.map((p) => ({ id: p.id, position: p.position, natural: natural(p.id) })),
    );
    setFormation(snapshot.formation[side]);
    setOopFormation("__keep");
    setAssignment(assigned);
    setShapeDirty(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pitchKey, snapshot.formation[side]]);

  // Keep instructions synced when not dirty.
  useEffect(() => {
    if (!instrDirty) setInstr(snapshot.instructions[side]);
  }, [snapshot.instructions, side, instrDirty]);

  const layout = useMemo(() => layoutOf(formation), [formation, catalogue.layouts]);
  const oopLayout = useMemo(
    () => (oopFormation !== "__keep" ? layoutOf(oopFormation) : layout),
    [oopFormation, layout, catalogue.layouts],
  );
  const displaySlots: Slot[] = useMemo(() => {
    const base = phaseTab === "oop" ? oopLayout : layout;
    const sameForm = formation === snapshot.formation[side] && oopFormation === "__keep";
    return base.map((s, i) => {
      const pid = assignment[i];
      const p = sameForm && pid != null ? onPitch.find((x) => x.id === pid) : undefined;
      if (!p) return s;
      const liveSlot = phaseTab === "oop" ? p.oop_slot : p.ip_slot;
      return liveSlot.position === s.position ? liveSlot : s;
    });
  }, [phaseTab, oopLayout, layout, formation, oopFormation, snapshot.formation, side, assignment, onPitch]);

  const byPitchId = useMemo(() => new Map(onPitch.map((p) => [p.id, p])), [onPitch]);
  const byBenchId = useMemo(() => new Map(bench.map((p) => [p.id, p])), [bench]);

  const effectivePlan = (p: LivePlayer): SlotPlan => roleEdits[p.id] ?? planOf(p);
  const roleEditCount = Object.keys(roleEdits).length;
  const totalChanges = (instrDirty ? 1 : 0) + (shapeDirty ? 1 : 0) + pairs.length + roleEditCount;

  const posOf = (id: Id): Position => byPitchId.get(id)?.position ?? natural(id);

  const benchSorted = useMemo(() => {
    if (pickOff === null) return freeBench;
    return [...freeBench].sort(
      (a, b) => fitRank(a.natural_position, posOf(pickOff)) - fitRank(b.natural_position, posOf(pickOff)),
    );
  }, [freeBench, pickOff, byPitchId]);

  const queueSub = (offId: Id, onId: Id) => {
    if (pairs.some(([o, n]) => o === offId || n === onId)) return;
    if (pairs.length >= subsLeft) {
      onFeedback("No substitutions remaining.");
      return;
    }
    setPairs((prev) => [...prev, [offId, onId]]);
    setPickOff(null);
  };

  const swapSlots = (a: number, b: number) => {
    if (a === b) return;
    setAssignment((prev) => {
      const next = [...prev];
      const tmp = next[a] ?? null;
      next[a] = next[b] ?? null;
      next[b] = tmp;
      return next;
    });
    setShapeDirty(true);
  };

  const resetAll = () => {
    setInstr(snapshot.instructions[side]);
    setInstrDirty(false);
    setFormation(snapshot.formation[side]);
    setOopFormation("__keep");
    setAssignment(
      autoAssign(
        layoutOf(snapshot.formation[side]).map((s) => s.position),
        onPitch.map((p) => ({ id: p.id, position: p.position, natural: natural(p.id) })),
      ),
    );
    setShapeDirty(false);
    setPairs([]);
    setPickOff(null);
    setRoleEdits({});
    setEditingPlayer(null);
  };

  const confirmAll = async () => {
    if (applying || totalChanges === 0) return;
    setApplying(true);
    const notes: string[] = [];
    try {
      if (shapeDirty) {
        const keepRoles = formation === snapshot.formation[side];
        const stagedPlans: SlotPlan[] = keepRoles
          ? assignment.map((pid, k) => {
              const lp = pid != null ? byPitchId.get(pid) : undefined;
              if (lp) return effectivePlan(lp);
              const pos = layout[k]?.position ?? "CM";
              const defRole = catalogue.defaults.find(([p]) => p === pos)?.[1] ?? "central_midfielder";
              return { role: defRole, oop_role: null, instructions: { shooting: 0, dribbling: 0, passing: 0, crossing: 0, forward_runs: 0, width: 0, channels: false, hold_position: false, roam: false, dribble_direction: "standard", hold_up: false, cross_from: "standard", cross_target: "any", pressing: 0, tackling: 0, mark_tightly: false, mark_position: null, mark_player: null, stay_back: false, attack_space: "auto", through_balls: 0, cutbacks: false, weak_side: false, third_man: false, stay_forward: false, drop_deeper: false, press_player: null, protect: null, shadow_playmaker: false, cover_full_back: false, zone: null, effort: 0 } };
            })
          : [];
        const line = await onCommand({
          type: "formation",
          formation,
          assignment,
          plans: stagedPlans,
          oop_formation: oopFormation === "__keep" ? null : oopFormation === "" ? "" : oopFormation,
        });
        if (line) notes.push(line);
        setShapeDirty(false);
      }
      if (pairs.length > 0) {
        const line = await onCommand({ type: "substitutions", pairs });
        if (line) notes.push(line);
        setPairs([]);
        setPickOff(null);
      }
      for (const [pidStr, pl] of Object.entries(roleEdits)) {
        const pid = Number(pidStr);
        const line = await onCommand({ type: "plan", player: pid, plan: pl });
        if (line) notes.push(line);
      }
      setRoleEdits({});
      if (instrDirty) {
        const line = await onCommand({ type: "instructions", instructions: instr });
        if (line) notes.push(line);
        setInstrDirty(false);
      }
      if (notes.length > 0) onFeedback(notes[notes.length - 1]);
    } finally {
      setApplying(false);
    }
  };

  const switchToSaved = async (savedName: string) => {
    if (applying) return;
    setApplying(true);
    try {
      const t = await api.savedTacticGet(savedName);
      const slots = t.shape.length === 11 ? t.shape : layoutOf(t.formation);
      const nextAssign = autoAssign(
        slots.map((s) => s.position),
        onPitch.map((p) => ({ id: p.id, position: p.position, natural: natural(p.id) })),
      );
      const line = await onCommand({
        type: "formation",
        formation: t.formation,
        assignment: nextAssign,
        plans: t.plans,
        shape: t.shape,
        oop_formation: t.oop_formation,
        oop_shape: t.oop_shape,
      });
      if (line === null) return;
      await onCommand({ type: "instructions", instructions: t.instructions });
      await onCommand({ type: "set_pieces", set_pieces: t.set_pieces });
      await onCommand({ type: "opposition", opposition: t.opposition });
      setInstr(t.instructions);
      setInstrDirty(false);
      setFormation(t.formation);
      setOopFormation("__keep");
      setAssignment(nextAssign);
      setShapeDirty(false);
      setRoleEdits({});
      onFeedback(`Switched to ${savedName}: ${line}`);
    } catch (e) {
      onFeedback(String(e));
    } finally {
      setApplying(false);
    }
  };

  const xiOrder = useMemo(
    () =>
      displaySlots
        .map((s, idx) => ({ s, idx }))
        .sort((a, b) => b.s.x - a.s.x || a.s.y - b.s.y)
        .map((x) => x.idx),
    [displaySlots],
  );

  const instrPhase: "in" | "transition" | "out" =
    phaseTab === "transition" ? "transition" : phaseTab === "oop" ? "out" : "in";

  const editedLivePlayer = editingPlayer != null ? byPitchId.get(editingPlayer) : undefined;

  return (
    <div className="v3t-root imt-root">
      {/* ==================== TOP STRIP (MAIN-GAME V3 FORMAT) ==================== */}
      <div className="v3t-top-strip imt-top-strip">
        <div className="v3t-top-controls">
          <label className="v3t-top-field">
            <span>MENTALITY</span>
            <select
              className="v3t-top-select"
              value={mentalityLabel(instr.mentality)}
              onChange={(e) => {
                const found = MENTALITIES.find(([m]) => m === e.target.value);
                if (found) {
                  setInstr({ ...instr, mentality: found[1] });
                  setInstrDirty(true);
                }
              }}
            >
              {MENTALITIES.map(([label]) => (
                <option key={label} value={label}>
                  ↗ {label}
                </option>
              ))}
            </select>
          </label>

          <label className="v3t-top-field">
            <span>{phaseTab === "oop" ? "OOP FORMATION" : "FORMATION"}</span>
            {phaseTab === "oop" ? (
              <select
                className="v3t-top-select"
                value={oopFormation}
                onChange={(e) => {
                  setOopFormation(e.target.value);
                  setShapeDirty(true);
                }}
              >
                <option value="__keep">Keep current</option>
                <option value="">Same as {formation}</option>
                {catalogue.formations.map((f) => (
                  <option key={f} value={f}>
                    {f}
                  </option>
                ))}
              </select>
            ) : (
              <select
                className="v3t-top-select"
                value={formation}
                onChange={(e) => {
                  const nextForm = e.target.value;
                  setFormation(nextForm);
                  setAssignment(
                    autoAssign(
                      layoutOf(nextForm).map((s) => s.position),
                      onPitch.map((p) => ({ id: p.id, position: p.position, natural: natural(p.id) })),
                    ),
                  );
                  setShapeDirty(true);
                }}
              >
                {catalogue.formations.map((f) => (
                  <option key={f} value={f}>
                    {f}
                  </option>
                ))}
              </select>
            )}
          </label>
        </div>

        <div className="imt-top-mid">
          <span className="subs-count" data-tip="Substitutions left in this match">
            {Array.from({ length: snapshot.max_subs }, (_, k) => (
              <span
                key={k}
                className={
                  k < snapshot.subs_used[side]
                    ? "used"
                    : k < snapshot.subs_used[side] + pairs.length
                      ? "queued"
                      : ""
                }
              />
            ))}
            <strong>{subsLeft - pairs.length}</strong> / {snapshot.max_subs} subs left
          </span>
          {savedNames.length > 0 && (
            <div className="imt-saved-pills">
              <span className="muted small">Saved:</span>
              {savedNames.slice(0, 3).map((sn) => (
                <button
                  key={sn}
                  type="button"
                  className="secondary small"
                  disabled={applying}
                  onClick={() => void switchToSaved(sn)}
                  title="Switch to this saved tactic immediately"
                >
                  {sn}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* ==================== 3-COLUMN MAIN-GAME V3 + FM SLIDE 9 BODY ==================== */}
      <div className="imt-body">
        {/* COLUMN 1: PHASE INSTRUCTIONS RAIL */}
        <aside className="imt-left-rail">
          <div className="imt-rail-tabs">
            <button
              type="button"
              className={phaseTab === "ip" ? "active" : ""}
              onClick={() => setPhaseTab("ip")}
            >
              In poss.
            </button>
            <button
              type="button"
              className={phaseTab === "transition" ? "active" : ""}
              onClick={() => setPhaseTab("transition")}
            >
              Transition
            </button>
            <button
              type="button"
              className={phaseTab === "oop" ? "active" : ""}
              onClick={() => setPhaseTab("oop")}
            >
              Out of poss.
            </button>
          </div>
          <div className="imt-rail-scroll">
            <TeamInstructions
              value={instr}
              phase={instrPhase}
              onChange={(next) => {
                setInstr(next);
                setInstrDirty(true);
              }}
            />
          </div>
        </aside>

        {/* COLUMN 2: INTERACTIVE PITCH */}
        <section className="imt-pitch-col">
          <div className="v3t-center-tabs">
            <button
              type="button"
              className={phaseTab === "ip" ? "active" : ""}
              onClick={() => setPhaseTab("ip")}
            >
              In possession
            </button>
            <button
              type="button"
              className={phaseTab === "oop" ? "active" : ""}
              onClick={() => setPhaseTab("oop")}
            >
              Out of possession
            </button>
            <button
              type="button"
              className={phaseTab === "transition" ? "active" : ""}
              onClick={() => setPhaseTab("transition")}
            >
              In transition
            </button>
          </div>

          <div className="v3t-green-pitch imt-pitch">
            <div className="v3t-pitch-lines" aria-hidden="true">
              <div className="v3t-pl-half" />
              <div className="v3t-pl-circle" />
              <div className="v3t-pl-box-top" />
              <div className="v3t-pl-six-top" />
              <div className="v3t-pl-box-bot" />
              <div className="v3t-pl-six-bot" />
            </div>

            {displaySlots.map((s, idx) => {
              const pid = assignment[idx] ?? null;
              const lp = pid != null ? byPitchId.get(pid) : undefined;
              const pos = toBoard(s.x, s.y);
              const queued = pid != null ? pairs.find(([o]) => o === pid) : undefined;
              const subIn = queued ? byBenchId.get(queued[1]) : undefined;
              const pl = lp ? effectivePlan(lp) : undefined;
              const activeRoleId = phaseTab === "oop" ? (pl?.oop_role ?? pl?.role) : pl?.role;
              const rEntry = activeRoleId ? catalogue.roles.find((r) => r.role === activeRoleId) : undefined;
              const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
              const hasRoleEdit = pid != null && roleEdits[pid] !== undefined;
              const isSelectedOff = pid != null && pickOff === pid;

              return (
                <div
                  key={`slot-${idx}`}
                  className={`imt-pitch-node ${hoverSlot === idx ? "is-hover" : ""} ${queued ? "is-queued" : ""} ${isSelectedOff ? "is-pick-off" : ""}`}
                  style={{ left: `${pos.left}%`, top: `${pos.top}%` }}
                  draggable={pid != null}
                  onDragStart={(e) => {
                    if (pid == null) return;
                    setDragPayload({ kind: "pitch", id: pid, slotIdx: idx });
                    e.dataTransfer.setData("text/fsw-imt-pitch", String(idx));
                    e.dataTransfer.effectAllowed = "move";
                  }}
                  onDragEnd={() => {
                    setDragPayload(null);
                    setHoverSlot(null);
                  }}
                  onDragOver={(e) => {
                    e.preventDefault();
                    if (hoverSlot !== idx) setHoverSlot(idx);
                  }}
                  onDragLeave={() => {
                    if (hoverSlot === idx) setHoverSlot(null);
                  }}
                  onDrop={(e) => {
                    e.preventDefault();
                    setHoverSlot(null);
                    const fromBench = e.dataTransfer.getData("text/fsw-imt-bench");
                    const fromPitch = e.dataTransfer.getData("text/fsw-imt-pitch");
                    if (dragPayload?.kind === "bench" && pid != null) {
                      queueSub(pid, dragPayload.id);
                    } else if (fromBench && pid != null) {
                      queueSub(pid, Number(fromBench));
                    } else if (dragPayload?.kind === "pitch" && dragPayload.slotIdx !== undefined) {
                      swapSlots(dragPayload.slotIdx, idx);
                    } else if (fromPitch) {
                      swapSlots(Number(fromPitch), idx);
                    }
                    setDragPayload(null);
                  }}
                >
                  <div className={`imt-shirt ${s.position === "GK" ? "is-gk" : ""}`}>
                    <span>{lp?.number ?? "?"}</span>
                    {lp && lp.yellow > 0 && <i className="imt-card-y" title="Yellow card" />}
                    {lp?.injured && <i className="imt-inj" title="Injured">+</i>}
                    {lp && <em className="imt-rat">{lp.rating.toFixed(1)}</em>}
                  </div>
                  <div className="imt-card-box">
                    <button
                      type="button"
                      className={`imt-role-pill ${hasRoleEdit ? "is-edited" : ""}`}
                      disabled={!lp}
                      onClick={() => lp && setEditingPlayer(lp.id)}
                      title="Click to edit role & player instructions"
                    >
                      {rCode}
                    </button>
                    <button
                      type="button"
                      className="imt-name-pill"
                      disabled={!lp}
                      onClick={() => lp && setPickOff(pickOff === lp.id ? null : lp.id)}
                      title="Click to select for substitution, or drag a bench player here"
                    >
                      {subIn ? `▲ ${subIn.name.split(" ").slice(-1)[0]}` : lp ? surname(lp.id) : "Empty"}
                    </button>
                    {lp && (
                      <div className="imt-mini-bar" title={energyTip(lp)}>
                        <span style={{ width: `${Math.round(lp.fitness * 100)}%`, background: energyColour(lp.fitness) }} />
                      </div>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
          <div className="v3t-pitch-hint">
            Drag players on pitch to swap · Drag a sub onto a player to queue a change · Click a role badge to edit instructions
          </div>
        </section>

        {/* COLUMN 3: FM SLIDE 9 MATCHDAY SQUAD + BENCH + QUEUED SUBS */}
        <aside className="imt-right-squad">
          {pairs.length > 0 && (
            <div className="imt-queued-box">
              <div className="imt-queued-head">
                <strong>Queued substitutions ({pairs.length})</strong>
                <button type="button" className="link small" onClick={() => setPairs([])}>
                  Clear
                </button>
              </div>
              {pairs.map(([o, n], k) => (
                <div className="imt-sub-item" key={`${o}-${n}`}>
                  <div className="imt-sub-item-main">
                    <div className="small">
                      <span className="sub-off">▼ {surname(o)}</span> →{" "}
                      <span className="sub-on">▲ {name(n)}</span>
                    </div>
                    <SubWord player={n} name={name(n)} snapshot={snapshot} side={side} onSnapshot={onSnapshot} />
                  </div>
                  <button
                    type="button"
                    className="secondary small"
                    aria-label="Remove queued sub"
                    onClick={() => setPairs(pairs.filter((_, j) => j !== k))}
                  >
                    ×
                  </button>
                </div>
              ))}
            </div>
          )}

          <div className="imt-squad-scroll">
            <table className="v3t-squad-table imt-squad-table">
              <thead>
                <tr>
                  <th>POS / ROLE</th>
                  <th>PLAYER</th>
                  <th className="center-text">CON</th>
                  <th>BODY LANGUAGE</th>
                  <th className="center-text">G</th>
                  <th className="center-text">RAT</th>
                </tr>
              </thead>
              <tbody>
                {xiOrder.map((idx) => {
                  const s = displaySlots[idx];
                  const pid = assignment[idx] ?? null;
                  const lp = pid != null ? byPitchId.get(pid) : undefined;
                  if (!lp) return null;
                  const pl = effectivePlan(lp);
                  const rEntry = catalogue.roles.find((r) => r.role === pl.role);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const bl = bodyLanguage(lp);
                  const queued = pairs.find(([o]) => o === lp.id);
                  const isOff = pickOff === lp.id;
                  return (
                    <tr
                      key={`xi-${lp.id}`}
                      className={`v3t-sq-row is-xi ${isOff ? "is-pick-off" : ""} ${queued ? "is-queued" : ""}`}
                      onDragOver={(e) => e.preventDefault()}
                      onDrop={(e) => {
                        e.preventDefault();
                        const fromBench = e.dataTransfer.getData("text/fsw-imt-bench");
                        if (dragPayload?.kind === "bench") queueSub(lp.id, dragPayload.id);
                        else if (fromBench) queueSub(lp.id, Number(fromBench));
                        setDragPayload(null);
                      }}
                    >
                      <td>
                        <div className="v3t-pos-role-cell">
                          <span className={`v3t-pos-tag tone-${lineTone(s.position)}`}>{s.position}</span>
                          <button
                            type="button"
                            className="v3t-sq-role-btn"
                            onClick={() => setEditingPlayer(lp.id)}
                            title="Edit role & instructions"
                          >
                            <strong>{rCode}</strong>
                          </button>
                        </div>
                      </td>
                      <td>
                        <button
                          type="button"
                          className="imt-row-player-btn"
                          onClick={() => setPickOff(isOff ? null : lp.id)}
                          title="Click to replace with a substitute"
                        >
                          <span className="muted">{lp.number}</span> <strong>{surname(lp.id)}</strong>
                          {lp.yellow > 0 && <span className="card-y" title="Booked" />}
                          {lp.injured && <span className="negative small"> Inj</span>}
                          {queued && <span className="sub-out-tag"> ▼ {surname(queued[1])}</span>}
                        </button>
                      </td>
                      <td className="center-text" data-tip={energyTip(lp)}>
                        <EnergyMeter p={lp} />
                      </td>
                      <td className={`small imt-bl-${bl.tone}`}>{bl.text}</td>
                      <td className="center-text small">{lp.goals > 0 ? lp.goals : "–"}</td>
                      <td className="center-text">
                        <strong>{lp.rating.toFixed(1)}</strong>
                      </td>
                    </tr>
                  );
                })}

                {/* BENCH S1..Sn */}
                {benchSorted.map((bp, bi) => {
                  const queued = pairs.some(([, n]) => n === bp.id);
                  const f = pickOff != null ? fitBadge(bp.natural_position, posOf(pickOff)) : null;
                  const prep = snapshot.bench_prep?.find((b) => b.team === side && b.player === bp.id);
                  return (
                    <tr
                      key={`bench-${bp.id}`}
                      className={`v3t-sq-row is-sub ${queued ? "is-queued" : ""}`}
                      draggable={!queued && subsLeft - pairs.length > 0}
                      onDragStart={(e) => {
                        setDragPayload({ kind: "bench", id: bp.id });
                        e.dataTransfer.setData("text/fsw-imt-bench", String(bp.id));
                        e.dataTransfer.effectAllowed = "move";
                      }}
                      onDragEnd={() => {
                        setDragPayload(null);
                        setHoverSlot(null);
                      }}
                    >
                      <td>
                        <span className="v3t-pos-tag tone-sub">S{bi + 1}</span>
                      </td>
                      <td>
                        <button
                          type="button"
                          className="imt-row-player-btn"
                          disabled={queued || pickOff === null || subsLeft - pairs.length <= 0}
                          onClick={() => pickOff !== null && queueSub(pickOff, bp.id)}
                          title={
                            pickOff !== null
                              ? `Bring ${bp.name} on for ${surname(pickOff)}`
                              : "Drag onto any pitch/XI player or click an XI player first"
                          }
                        >
                          <span className="muted">{bp.number}</span> {bp.name}
                          <span className="muted small"> ({bp.natural_position})</span>
                          {f && <span className={`imt-fit-${f.cls}`}> · {f.label}</span>}
                          {queued && <span className="sub-in-tag"> ▲ on</span>}
                        </button>
                      </td>
                      <td className="center-text">
                        <span className="energy" title={`Condition ${Math.round(bp.condition * 100)}%`}>
                          <span style={{ width: `${bp.condition * 100}%`, background: energyColour(bp.condition) }} />
                        </span>
                      </td>
                      <td className="small muted">
                        {prep?.ready ? "Warmed up" : prep?.warming != null ? `Warming (${prep.warming}')` : "Ready on bench"}
                      </td>
                      <td className="center-text muted small">–</td>
                      <td className="center-text muted small">–</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>

            {subsMade.length > 0 && (
              <div className="imt-subs-made">
                <span className="muted small">Already made: </span>
                {subsMade.map((m) => (
                  <span key={`${m.off}-${m.on}`} className="small" style={{ marginRight: 10 }}>
                    {m.minute} ▼ {surname(m.off)} / ▲ {surname(m.on)}
                  </span>
                ))}
              </div>
            )}
          </div>
        </aside>
      </div>

      {/* ==================== FM SLIDE 9 ATOMIC BOTTOM CONFIRMATION BAR ==================== */}
      <div className="imt-confirm-bar">
        <button type="button" className="secondary" disabled={totalChanges === 0 || applying} onClick={resetAll}>
          Undo
        </button>
        <div className="imt-confirm-status small muted">
          {pickOff !== null ? (
            <span>
              Selected <strong>{name(pickOff)}</strong> to come off — click a substitute on the bench or drag one onto the pitch.
            </span>
          ) : totalChanges > 0 ? (
            <span>
              <strong>{totalChanges}</strong> pending tactical {totalChanges === 1 ? "change" : "changes"} staged — click Confirm Changes to apply.
            </span>
          ) : (
            <span>All live tactics synced with the pitch.</span>
          )}
        </div>
        <div className="row tight">
          <button type="button" className="secondary" disabled={totalChanges === 0 || applying} onClick={resetAll}>
            Cancel
          </button>
          <button type="button" disabled={totalChanges === 0 || applying} onClick={() => void confirmAll()}>
            {applying ? "Applying…" : "Confirm Changes"}
          </button>
        </div>
      </div>

      {/* ==================== PLAYER ROLE & INSTRUCTIONS POPOVER ==================== */}
      {editedLivePlayer && (
        <div className="v3t-pop-backdrop" onMouseDown={(e) => e.target === e.currentTarget && setEditingPlayer(null)}>
          <div className="v3t-pop imt-role-pop" role="dialog" aria-label="Edit player role">
            <header className="row spread" style={{ marginBottom: 10 }}>
              <strong>
                {name(editedLivePlayer.id)} ({editedLivePlayer.position}) — Role &amp; Instructions
              </strong>
              <button type="button" className="secondary small" onClick={() => setEditingPlayer(null)}>
                Done
              </button>
            </header>
            <PlanEditor
              plan={effectivePlan(editedLivePlayer)}
              roles={catalogue.roles}
              defaults={catalogue.defaults}
              position={editedLivePlayer.position}
              oopPosition={editedLivePlayer.oop_slot.position}
              onChange={(next) =>
                setRoleEdits((prev) => ({
                  ...prev,
                  [editedLivePlayer.id]: next,
                }))
              }
            />
          </div>
        </div>
      )}
    </div>
  );
}
