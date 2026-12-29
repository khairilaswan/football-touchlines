import { useEffect, useMemo, useState } from "react";
import type {
  Catalogue,
  Id,
  Instructions,
  LivePlayer,
  LiveSnapshot,
  MatchCommand,
  OpponentPlayer,
  Position,
  Slot,
  SlotPlan,
  TacticView,
} from "../../../types";
import { api } from "../../../api";
import { roleShort } from "../tactics/controls";
import { toBoard } from "../tactics/ShapeBoard";
import TacticsV3Instructions from "../tactics/TacticsV3Instructions";
import { RolePopoverV3 } from "../tactics/TacticsV3Popovers";
import {
  countActiveRailItems,
  structuredInPossession,
  structuredOutOfPossession,
  structuredTransition,
} from "../tactics/structuredInstructions";
import { spotLabel } from "../../../ui/pitchSpots";
import { autoAssign, energyColour, EnergyMeter, energyTip } from "./TouchlineDialog";
import { buildLiveBaseline, liveShapeSignature, planOfLivePlayer } from "./matchUiHelpers";
import "../tactics/tactics-v3.css";
import "../tactics/roles-fm.css";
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

const planOf = planOfLivePlayer;

export interface InMatchTacticsV3Props {
  catalogue: Catalogue;
  snapshot: LiveSnapshot;
  side: number;
  name: (id: Id) => string;
  natural: (id: Id) => Position;
  initialPhase?: PhaseTab;
  onCommand: (c: MatchCommand) => Promise<string | null>;
  onFeedback: (msg: string) => void;
  onOpenSubs?: () => void;
}

export default function InMatchTacticsV3({
  catalogue,
  snapshot,
  side,
  name,
  natural,
  initialPhase = "ip",
  onCommand,
  onFeedback,
  onOpenSubs,
}: InMatchTacticsV3Props) {
  const onPitch = useMemo(
    () => snapshot.players.filter((p) => p.team === side && p.on_pitch),
    [snapshot.players, side],
  );
  const subsLeft = snapshot.max_subs - snapshot.subs_used[side];
  const surname = (id: Id) => name(id).split(" ").slice(-1)[0];

  const [phaseTab, setPhaseTab] = useState<PhaseTab>(initialPhase);
  const [editingInstructions, setEditingInstructions] = useState(false);
  const [savedNames, setSavedNames] = useState<string[]>([]);
  const [tacticView, setTacticView] = useState<TacticView | undefined>(undefined);
  useEffect(() => {
    api.tacticView().then((v) => {
      setSavedNames(v.saved);
      setTacticView(v);
    }).catch(() => setSavedNames([]));
  }, []);

  // --- Staged tactical state (atomic Undo / Cancel / Confirm Changes) ---
  const [instr, setInstr] = useState<Instructions>(snapshot.instructions[side]);
  const [instrDirty, setInstrDirty] = useState(false);

  const layoutOf = (f: string): Slot[] =>
    catalogue.layouts.find(([n]) => n === f)?.[1] ?? catalogue.layouts[0][1];
  const [formation, setFormation] = useState(snapshot.formation[side]);
  const [oopFormation, setOopFormation] = useState<string>("__keep");
  const [assignment, setAssignment] = useState<(Id | null)[]>([]);
  const [shapeDirty, setShapeDirty] = useState(false);

  const [roleEdits, setRoleEdits] = useState<Record<number, SlotPlan>>({});
  const [editingPlayer, setEditingPlayer] = useState<Id | null>(null);
  const [dragSlotIdx, setDragSlotIdx] = useState<number | null>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [applying, setApplying] = useState(false);

  const liveSig = useMemo(() => liveShapeSignature(onPitch), [onPitch]);
  const liveBaseline = useMemo(
    () => buildLiveBaseline(onPitch, layoutOf(snapshot.formation[side])),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [liveSig, snapshot.formation[side]],
  );

  // Sync baseline assignment whenever the on-pitch XI, slots, or formation changes.
  useEffect(() => {
    setFormation(snapshot.formation[side]);
    setOopFormation("__keep");
    setAssignment(liveBaseline.assignment);
    setShapeDirty(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveBaseline]);

  // Keep instructions synced when not dirty.
  useEffect(() => {
    if (!instrDirty) setInstr(snapshot.instructions[side]);
  }, [snapshot.instructions, side, instrDirty]);

  const layout = useMemo(() => layoutOf(formation), [formation, catalogue.layouts]);
  const sameFormation = formation === snapshot.formation[side];
  const ipDisplaySlots: Slot[] = useMemo(
    () => (sameFormation && liveBaseline.isLiveShape ? liveBaseline.ipSlots : layout),
    [sameFormation, liveBaseline, layout],
  );
  const oopDisplaySlots: Slot[] = useMemo(() => {
    if (oopFormation !== "__keep" && oopFormation !== "") return layoutOf(oopFormation);
    if (oopFormation === "") return ipDisplaySlots;
    return sameFormation && liveBaseline.isLiveShape ? liveBaseline.oopSlots : layout;
  }, [oopFormation, ipDisplaySlots, sameFormation, liveBaseline, layout, catalogue.layouts]);
  const displaySlots: Slot[] = phaseTab === "oop" ? oopDisplaySlots : ipDisplaySlots;

  const byPitchId = useMemo(() => new Map(onPitch.map((p) => [p.id, p])), [onPitch]);

  const effectivePlan = (p: LivePlayer): SlotPlan => roleEdits[p.id] ?? planOf(p);
  const roleEditCount = Object.keys(roleEdits).length;
  const totalChanges = (instrDirty ? 1 : 0) + (shapeDirty ? 1 : 0) + roleEditCount;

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
    setAssignment(liveBaseline.assignment);
    setShapeDirty(false);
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
              const pos = ipDisplaySlots[k]?.position ?? "CM";
              const defRole = catalogue.defaults.find(([p]) => p === pos)?.[1] ?? "central_midfielder";
              return {
                role: defRole,
                oop_role: null,
                instructions: {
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
                },
              };
            })
          : [];
        const line = await onCommand({
          type: "formation",
          formation,
          assignment,
          plans: stagedPlans,
          shape: keepRoles && liveBaseline.isLiveShape ? liveBaseline.ipSlots : undefined,
          oop_formation: oopFormation === "__keep" ? null : oopFormation === "" ? "" : oopFormation,
          oop_shape:
            keepRoles && oopFormation === "__keep" && liveBaseline.isLiveShape
              ? liveBaseline.oopSlots
              : undefined,
        });
        if (line) notes.push(line);
        setShapeDirty(false);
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

  const railGroups = useMemo(() => {
    if (phaseTab === "oop") return structuredOutOfPossession(instr);
    if (phaseTab === "transition") return structuredTransition(instr);
    return structuredInPossession(instr);
  }, [phaseTab, instr]);

  const activeRailCount = useMemo(() => countActiveRailItems(railGroups), [railGroups]);
  const railPhaseLabel =
    phaseTab === "oop" ? "OUT OF POSSESSION" : phaseTab === "transition" ? "IN TRANSITION" : "IN POSSESSION";
  const railPhaseIcon = phaseTab === "oop" ? "🛡" : phaseTab === "transition" ? "⇄" : "⚽";

  const editedLivePlayer = editingPlayer != null ? byPitchId.get(editingPlayer) : undefined;
  const editedSlotIndex = useMemo(() => {
    if (!editedLivePlayer) return 0;
    const idx = assignment.indexOf(editedLivePlayer.id);
    return idx >= 0 ? idx : 0;
  }, [editedLivePlayer, assignment]);

  const liveTeammates = useMemo(
    () =>
      assignment
        .map((pid, idx) => {
          const lp = pid != null ? byPitchId.get(pid) : undefined;
          const sl = displaySlots[idx];
          if (!lp || !sl) return null;
          return {
            slot: idx,
            label: `${spotLabel(sl.x, sl.y, sl.position)} · ${surname(lp.id)}`,
            plan: effectivePlan(lp),
          };
        })
        .filter((x): x is { slot: number; label: string; plan: SlotPlan } => x !== null),
    [assignment, byPitchId, displaySlots, roleEdits],
  );

  const liveOpponents: OpponentPlayer[] = useMemo(
    () =>
      snapshot.players
        .filter((p) => p.team !== side && p.on_pitch)
        .map((p) => ({
          id: p.id,
          name: name(p.id),
          position: p.position,
          ability: Math.round(p.rating * 10),
          foot: "right" as const,
        })),
    [snapshot.players, side, name],
  );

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
          {onOpenSubs && (
            <button
              type="button"
              className="secondary small"
              onClick={onOpenSubs}
              title="Open the dedicated Substitutions tab"
            >
              Substitutions ({subsLeft} left) →
            </button>
          )}
        </div>
      </div>

      {/* ==================== 3-COLUMN MAIN-GAME V3 BODY ==================== */}
      <div className="imt-body">
        {/* COLUMN 1: STRUCTURED PHASE INSTRUCTIONS RAIL (MATCHING MAIN TACTICS V3) */}
        <aside className={`v3t-left-rail imt-v3-rail ${editingInstructions ? "is-editing" : ""}`}>
          <div className="v3t-rail-phase-head">
            <span className="v3t-rail-phase-title">
              <span className="v3t-rail-phase-icon" aria-hidden="true">
                {railPhaseIcon}
              </span>
              {railPhaseLabel}
            </span>
            <span className="v3t-rail-count" title="Active team instructions in this phase">
              {activeRailCount}
            </span>
          </div>

          <div className="v3t-rail-items">
            {railGroups.map((grp) => (
              <div key={grp.title} className="v3t-rail-group">
                <div className="v3t-rail-group-title">{grp.title}</div>
                {grp.items.map((item) => (
                  <button
                    key={item.label}
                    type="button"
                    className={`v3t-rail-row ${item.active ? "is-active" : ""}`}
                    onClick={() => setEditingInstructions(true)}
                    title={`Click to adjust ${item.label}`}
                  >
                    <span className="v3t-rail-lbl">{item.label}</span>
                    <span className="v3t-rail-val">{item.value}</span>
                  </button>
                ))}
              </div>
            ))}
          </div>

          <button
            type="button"
            className={`v3t-change-btn ${editingInstructions ? "is-open" : ""}`}
            onClick={() => setEditingInstructions((v) => !v)}
          >
            {editingInstructions ? "← BACK TO PITCH" : "» CHANGE"}
          </button>
        </aside>

        {/* COLUMN 2: INTERACTIVE PITCH OR VISUAL INSTRUCTIONS EDITOR */}
        <section className={`v3t-center-stage imt-pitch-col ${editingInstructions ? "is-instr-mode" : ""}`}>
          <div className="v3t-stage-tabs" role="tablist" aria-label="Tactical phase">
            <button
              type="button"
              role="tab"
              aria-selected={phaseTab === "ip"}
              className={`v3t-stage-tab ${phaseTab === "ip" ? "active" : ""}`}
              onClick={() => setPhaseTab("ip")}
            >
              In possession
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={phaseTab === "oop"}
              className={`v3t-stage-tab ${phaseTab === "oop" ? "active" : ""}`}
              onClick={() => setPhaseTab("oop")}
            >
              Out of possession
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={phaseTab === "transition"}
              className={`v3t-stage-tab ${phaseTab === "transition" ? "active" : ""}`}
              onClick={() => setPhaseTab("transition")}
            >
              In transition
            </button>
          </div>

          {editingInstructions ? (
            <div className="v3t-instr-stage imt-instr-stage">
              <TacticsV3Instructions
                value={instr}
                phase={instrPhase}
                compact
                onBackToPitch={() => setEditingInstructions(false)}
                onChange={(next) => {
                  setInstr(next);
                  setInstrDirty(true);
                }}
              />
            </div>
          ) : (
            <>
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
                  const pl = lp ? effectivePlan(lp) : undefined;
                  const activeRoleId = phaseTab === "oop" ? (pl?.oop_role ?? pl?.role) : pl?.role;
                  const rEntry = activeRoleId ? catalogue.roles.find((r) => r.role === activeRoleId) : undefined;
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const hasRoleEdit = pid != null && roleEdits[pid] !== undefined;

                  return (
                    <div
                      key={`slot-${idx}`}
                      className={`imt-pitch-node ${hoverSlot === idx ? "is-hover" : ""}`}
                      style={{ left: `${pos.left}%`, top: `${pos.top}%` }}
                      draggable={pid != null}
                      onDragStart={(e) => {
                        if (pid == null) return;
                        setDragSlotIdx(idx);
                        e.dataTransfer.setData("text/fsw-imt-pitch", String(idx));
                        e.dataTransfer.effectAllowed = "move";
                      }}
                      onDragEnd={() => {
                        setDragSlotIdx(null);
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
                        const fromPitch = e.dataTransfer.getData("text/fsw-imt-pitch");
                        if (dragSlotIdx !== null) {
                          swapSlots(dragSlotIdx, idx);
                        } else if (fromPitch) {
                          swapSlots(Number(fromPitch), idx);
                        }
                        setDragSlotIdx(null);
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
                          onClick={() => lp && setEditingPlayer(lp.id)}
                          title="Drag to swap positions or click to adjust role & instructions"
                        >
                          {lp ? surname(lp.id) : "Empty"}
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
                Drag players on the pitch to swap positions · Click any player or role badge to edit role &amp; instructions
              </div>
            </>
          )}
        </section>

        {/* COLUMN 3: ON-PITCH XI TACTICAL ROLES & LIVE PERFORMANCE */}
        <aside className="imt-right-squad">
          <div className="ims-panel-head">
            <strong>On-Pitch XI Roles ({onPitch.length})</strong>
            <span className="muted small">Click role to edit</span>
          </div>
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
                  const activeRoleId = phaseTab === "oop" ? (pl.oop_role ?? pl.role) : pl.role;
                  const rEntry = catalogue.roles.find((r) => r.role === activeRoleId);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const bl = bodyLanguage(lp);
                  const hasRoleEdit = roleEdits[lp.id] !== undefined;
                  return (
                    <tr key={`xi-${lp.id}`} className={`v3t-sq-row is-xi ${hasRoleEdit ? "is-queued" : ""}`}>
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
                          onClick={() => setEditingPlayer(lp.id)}
                          title="Click to edit role & player instructions"
                        >
                          <span className="muted">{lp.number}</span> <strong>{surname(lp.id)}</strong>
                          {lp.yellow > 0 && <span className="card-y" title="Booked" />}
                          {lp.injured && <span className="negative small"> Inj</span>}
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
              </tbody>
            </table>
          </div>
        </aside>
      </div>

      {/* ==================== ATOMIC BOTTOM CONFIRMATION BAR ==================== */}
      <div className="imt-confirm-bar">
        <button type="button" className="secondary" disabled={totalChanges === 0 || applying} onClick={resetAll}>
          Undo
        </button>
        <div className="imt-confirm-status small muted">
          {totalChanges > 0 ? (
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
        <RolePopoverV3
          slotIndex={editedSlotIndex}
          slot={editedLivePlayer.ip_slot}
          oopSlot={editedLivePlayer.oop_slot}
          player={{ id: editedLivePlayer.id, name: name(editedLivePlayer.id) }}
          plan={effectivePlan(editedLivePlayer)}
          catalogue={catalogue}
          view={tacticView}
          teamInstructions={instr}
          disabled={applying}
          initialPhase={phaseTab === "oop" ? "oop" : "ip"}
          teammates={liveTeammates}
          opponents={liveOpponents}
          onChangePlan={(next) =>
            setRoleEdits((prev) => ({
              ...prev,
              [editedLivePlayer.id]: next,
            }))
          }
          onClose={() => setEditingPlayer(null)}
        />
      )}
    </div>
  );
}
