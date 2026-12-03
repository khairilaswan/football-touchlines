import { useMemo, useRef, useState } from "react";
import type {
  Catalogue,
  Id,
  Instructions,
  KitView,
  Position,
  SlotPlan,
  SquadRow,
  Tactic,
  TacticView,
} from "../../../types";
import { PITCH_SPOTS, spotLabel } from "../../../ui/pitchSpots";
import type { PitchSpot } from "../../../ui/pitchSpots";
import { MENTALITIES, mentalityName, roleShort } from "./controls";
import { LinkLines, RoleArrows } from "./BoardLayers";
import { toBoard } from "./ShapeBoard";
import { InPossessionDrawer, InTransitionDrawer, OutOfPossessionDrawer } from "./TacticsV3Drawers";
import {
  ConditionHeart,
  FreshnessBadge,
  MiniJersey,
  RolePopoverV3,
  StarMeter,
  SwapPlayerPopoverV3,
} from "./TacticsV3Popovers";
import "./tactics-v3.css";

const BENCH_SIZE = 7;

type OpenDrawer = "in" | "transition" | "out" | null;
type PopoverState = { slot: number; mode: "role" | "swap" } | null;
type DragSource = { kind: "slot"; index: number } | { kind: "player"; id: Id } | null;

function summarizeInPossession(i: Instructions): string[] {
  const out: string[] = [];
  if (i.reception === "space") out.push("Pass Into Space");
  if (i.reception === "feet") out.push("Pass To Feet");
  if (i.build_up === "play_through") out.push("Play Out Of Defense");
  if (i.build_up === "bypass") out.push("Bypass Press");
  if (i.cross_style !== "mixed") out.push(`${i.cross_style.charAt(0).toUpperCase() + i.cross_style.slice(1)} Crosses`);
  if (i.dribbling === "more") out.push("Run At Defense");
  if (i.dribbling === "less") out.push("Dribble Less");
  if (i.patience === "work_into_box") out.push("Work Ball Into Box");
  if (i.patience === "early_crosses") out.push("Hit Early Crosses");
  if (i.shots === "more") out.push("Shoot On Sight");
  if (i.creative_freedom >= 65) out.push("Be More Expressive");
  if (i.creative_freedom <= 35) out.push("Be More Disciplined");
  if (i.tempo >= 65) out.push("Higher Tempo");
  if (i.tempo <= 35) out.push("Lower Tempo");
  if (i.directness >= 65) out.push("More Direct Passing");
  if (i.directness <= 35) out.push("Shorter Passing");
  if (i.width >= 65) out.push("Fairly Wide");
  if (i.width <= 35) out.push("Fairly Narrow");
  if (i.focus !== "mixed") out.push(`Focus ${i.focus}`);
  if (i.support_runs !== "balanced") out.push(i.support_runs.replace(/_/g, " "));
  if (i.advanced.play_for_set_pieces) out.push("Play For Set Pieces");
  return out.length > 0 ? out.slice(0, 7) : ["Balanced Shape", "Standard Tempo"];
}

function summarizeTransition(i: Instructions): string[] {
  const out: string[] = [];
  if (i.distribution === "short") out.push("Take Short Kicks");
  if (i.distribution === "long") out.push("Take Long Kicks");
  if (i.distribution === "quick_throw") out.push("Quick Throws");
  if (i.distribution === "target_man") out.push("To Target Man");
  if (i.gk_target !== "any") out.push(`Distribute To ${i.gk_target.replace(/_/g, " ")}`);
  if (i.gk_speed === "quickly") out.push("Distribute Quickly");
  if (i.gk_speed === "slow_down") out.push("Slow Pace Down");
  if (i.on_win === "counter") out.push("Counter");
  if (i.on_win === "hold_shape") out.push("Hold Shape");
  if (i.on_loss === "counter_press") out.push("Counter-Press");
  if (i.on_loss === "regroup") out.push("Regroup");
  return out.length > 0 ? out.slice(0, 5) : ["Balanced Transitions"];
}

function summarizeOutOfPossession(i: Instructions): string[] {
  const out: string[] = [];
  if (i.engagement >= 65) out.push("High Press");
  else if (i.engagement <= 35) out.push("Low Block");
  else out.push("Mid Block");
  if (i.pressing >= 65) out.push("Much More Often");
  else if (i.pressing <= 35) out.push("Less Often");
  if (i.prevent_short_gk) out.push("Prevent Short GK");
  if (i.tackling === "get_stuck_in") out.push("Get Stuck In");
  if (i.tackling === "stay_on_feet") out.push("Stay On Feet");
  if (i.line_behaviour === "drop_off") out.push("Drop Off More");
  if (i.line_behaviour === "step_up") out.push("Step Up More");
  if (i.trap === "inside") out.push("Trap Inside");
  if (i.trap === "outside") out.push("Trap Outside");
  if (i.cross_engagement === "stop") out.push("Stop Crosses");
  if (i.cross_engagement === "invite") out.push("Invite Crosses");
  return out.slice(0, 6);
}

/** Estimate tactical intensity (0-100) for the top bar Intensity meter. */
function estimateIntensity(i: Instructions): number {
  let score = 25;
  score += i.tempo * 0.22;
  score += i.pressing * 0.25;
  score += i.engagement * 0.14;
  if (i.on_loss === "counter_press") score += 12;
  if (i.on_win === "counter") score += 6;
  if (i.tackling === "get_stuck_in") score += 8;
  if (i.prevent_short_gk) score += 5;
  return Math.max(15, Math.min(100, Math.round(score)));
}

function lineTone(pos: Position): string {
  if (pos === "ST") return "att";
  if (pos === "LW" || pos === "RW" || pos === "AM") return "am";
  if (pos === "CM" || pos === "DM") return "mid";
  if (pos === "LB" || pos === "CB" || pos === "RB") return "def";
  return "gk";
}

function dutyBadge(roleId: string | null | undefined, pos: Position): { text: string; tone: "at" | "su" | "de" } {
  const r = (roleId ?? "").toLowerCase();
  if (pos === "ST" || r.includes("poacher") || r.includes("advanced_forward") || r.includes("inside_forward") || r.includes("shadow") || r.includes("raumd")) {
    return { text: "At", tone: "at" };
  }
  if (pos === "GK" || pos === "CB" || r.includes("stopper") || r.includes("anchor") || r.includes("half_back") || r.includes("defensive") || r.includes("ball_winning")) {
    return { text: "De", tone: "de" };
  }
  return { text: "Su", tone: "su" };
}

export interface TacticsV3ScreenProps {
  view: TacticView;
  catalogue: Catalogue;
  squad: SquadRow[];
  lineup: (Id | null)[];
  bench: Id[];
  kit?: KitView;
  disabled: boolean;
  editable: boolean;
  onPlayer?: (id: Id) => void;
  onCommit: (next: Tactic) => void;
  onSetInstructions: (next: Instructions, commitNow: boolean) => void;
  onApplyStyle: (styleName: string) => void;
  onSetSlot: (slotIndex: number, playerId: Id | null) => void;
  onSwapSlots: (slotA: number, slotB: number) => void;
  onMoveSlot: (phase: "ip" | "oop", slotIndex: number, x: number, y: number) => void;
  onAssignToEmptySpot: (phase: "ip" | "oop", x: number, y: number, playerId: Id) => void;
  onSetBench: (benchIndex: number, playerId: Id | null) => void;
  onSetPlan: (slotIndex: number, plan: SlotPlan) => void;
  onLoadSaved: (name: string) => void;
  onSaveNamed: (name: string) => void;
  onOpenAnalysis: () => void;
}

/**
 * Theme V3 FM24-Inspired Interactive Tactics Screen:
 *   - Top emerald tactic strip (slots, formation, Familiarity & Intensity meters, Quick Pick, Filter)
 *   - Left dark teal tactical rail (Style, Mentality, In Possession / Transition / Out of Possession drawers)
 *   - Center green pitch with full-card drag-to-swap, drag-only empty tactical slots, club-kit jerseys, Role & Swap popovers
 *   - Right dense squad list (Starting XI, S1-S7 subs, Unselected players) with drag-and-drop
 */
export default function TacticsV3Screen({
  view,
  catalogue,
  squad,
  lineup,
  bench,
  kit,
  disabled,
  editable,
  onPlayer,
  onCommit,
  onSetInstructions,
  onApplyStyle,
  onSetSlot,
  onSwapSlots,
  onMoveSlot,
  onAssignToEmptySpot,
  onSetBench,
  onSetPlan,
  onLoadSaved,
  onSaveNamed,
  onOpenAnalysis,
}: TacticsV3ScreenProps) {
  const { tactic } = view;
  const [openDrawer, setOpenDrawer] = useState<OpenDrawer>(null);
  const [phase, setPhase] = useState<"ip" | "oop">("ip");
  const [showMoves, setShowMoves] = useState(false);
  const [showChem, setShowChem] = useState(true);
  const [popover, setPopover] = useState<PopoverState>(null);
  const [dragSrc, setDragSrc] = useState<DragSource>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [hoverSpotKey, setHoverSpotKey] = useState<string | null>(null);
  const [hoverBench, setHoverBench] = useState<number | null>(null);
  const [squadFilter, setSquadFilter] = useState<"all" | "available">("all");
  const [savingPrompt, setSavingPrompt] = useState(false);
  const [saveName, setSaveName] = useState("");
  const draggingRef = useRef(false);

  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);
  const slots = phase === "ip" ? view.slots : view.oop_slots;
  const roleEntryOf = (r: string | null | undefined) => (r ? catalogue.roles.find((x) => x.role === r) : undefined);

  const oopRoleOf = (k: number) => {
    const p = tactic.plans[k];
    if (!p) return null;
    if (p.oop_role) return p.oop_role;
    const ip = catalogue.roles.find((r) => r.role === p.role);
    const op = view.oop_slots[k]?.position ?? view.slots[k].position;
    return ip && ip.phase === "both" && ip.positions.includes(op) ? p.role : (catalogue.defaults.find(([pos]) => pos === op)?.[1] ?? p.role);
  };

  const ipSummary = useMemo(() => summarizeInPossession(tactic.instructions), [tactic.instructions]);
  const trSummary = useMemo(() => summarizeTransition(tactic.instructions), [tactic.instructions]);
  const oopSummary = useMemo(() => summarizeOutOfPossession(tactic.instructions), [tactic.instructions]);
  const intensity = useMemo(() => estimateIntensity(tactic.instructions), [tactic.instructions]);
  const familiarityPct = Math.round(view.familiarity * 100);
  const fluidityWord =
    tactic.instructions.creative_freedom >= 65
      ? "Very Fluid"
      : tactic.instructions.creative_freedom >= 55
        ? "Fluid"
        : tactic.instructions.creative_freedom <= 35
          ? "Highly Structured"
          : "Structured";

  // Players not in starting XI and not on bench.
  const pickedSet = useMemo(() => {
    const s = new Set<Id>();
    for (const id of lineup) if (id !== null) s.add(id);
    for (const id of bench) s.add(id);
    return s;
  }, [lineup, bench]);

  const unselectedSquad = useMemo(() => {
    return squad
      .filter((p) => !p.loaned_to && !pickedSet.has(p.id))
      .filter((p) => (squadFilter === "available" ? p.injury_days === 0 && p.suspended === 0 : true));
  }, [squad, pickedSet, squadFilter]);

  // Display order for starting XI rows in the right table (attackers top -> GK bottom, or tactical order reversed like image.png).
  const xiOrder = useMemo(() => {
    return view.slots
      .map((s, idx) => ({ s, idx }))
      .sort((a, b) => b.s.x - a.s.x || a.s.y - b.s.y)
      .map((x) => x.idx);
  }, [view.slots]);

  // Canonical outfield pitch spots not currently occupied by any active formation slot.
  const emptySpots = useMemo(() => {
    return PITCH_SPOTS.filter(
      (spot) =>
        spot.position !== "GK" &&
        !slots.some((s) => Math.abs(s.x - spot.x) < 0.055 && Math.abs(s.y - spot.y) < 0.08),
    );
  }, [slots]);

  const hasVacantOutfieldSlot = useMemo(
    () => lineup.some((id, k) => k !== 0 && id === null),
    [lineup],
  );

  // Drag-only empty tactical slots: reveal available drop spots only while dragging a valid player/slot.
  const showEmptySpots =
    editable &&
    !disabled &&
    ((dragSrc?.kind === "slot" && dragSrc.index !== 0) ||
      (dragSrc?.kind === "player" && hasVacantOutfieldSlot));

  const customShapeActive =
    phase === "ip" ? tactic.shape.length > 0 : tactic.oop_shape.length > 0;

  const clearDragState = () => {
    setDragSrc(null);
    setHoverSlot(null);
    setHoverSpotKey(null);
    setHoverBench(null);
    window.setTimeout(() => {
      draggingRef.current = false;
    }, 0);
  };

  const handleDropOnPitchSlot = (targetIdx: number, e: React.DragEvent) => {
    e.preventDefault();
    setHoverSlot(null);
    setHoverSpotKey(null);
    if (disabled) {
      clearDragState();
      return;
    }

    const slotPayload = e.dataTransfer.getData("text/fsw-pitch-slot");
    const playerPayload = e.dataTransfer.getData("text/fsw-player");

    if (dragSrc?.kind === "slot") {
      if (dragSrc.index !== targetIdx) onSwapSlots(dragSrc.index, targetIdx);
    } else if (slotPayload !== "") {
      const fromIdx = Number(slotPayload);
      if (!Number.isNaN(fromIdx) && fromIdx !== targetIdx) onSwapSlots(fromIdx, targetIdx);
    } else if (dragSrc?.kind === "player") {
      onSetSlot(targetIdx, dragSrc.id);
    } else if (playerPayload !== "") {
      const pid = Number(playerPayload);
      if (!Number.isNaN(pid) && pid > 0) onSetSlot(targetIdx, pid);
    }
    clearDragState();
  };

  const handleDropOnEmptySpot = (spot: PitchSpot, e: React.DragEvent) => {
    e.preventDefault();
    setHoverSpotKey(null);
    setHoverSlot(null);
    if (disabled) {
      clearDragState();
      return;
    }

    const slotPayload = e.dataTransfer.getData("text/fsw-pitch-slot");
    const playerPayload = e.dataTransfer.getData("text/fsw-player");

    if (dragSrc?.kind === "slot") {
      if (dragSrc.index !== 0) onMoveSlot(phase, dragSrc.index, spot.x, spot.y);
    } else if (slotPayload !== "") {
      const fromIdx = Number(slotPayload);
      if (!Number.isNaN(fromIdx) && fromIdx > 0) onMoveSlot(phase, fromIdx, spot.x, spot.y);
    } else if (dragSrc?.kind === "player") {
      onAssignToEmptySpot(phase, spot.x, spot.y, dragSrc.id);
    } else if (playerPayload !== "") {
      const pid = Number(playerPayload);
      if (!Number.isNaN(pid) && pid > 0) onAssignToEmptySpot(phase, spot.x, spot.y, pid);
    }
    clearDragState();
  };

  const handleDropOnBench = (benchIdx: number, e: React.DragEvent) => {
    e.preventDefault();
    setHoverBench(null);
    if (disabled) {
      setDragSrc(null);
      return;
    }
    const slotPayload = e.dataTransfer.getData("text/fsw-pitch-slot");
    const playerPayload = e.dataTransfer.getData("text/fsw-player");

    if (dragSrc?.kind === "slot" || slotPayload !== "") {
      const fromIdx = dragSrc?.kind === "slot" ? dragSrc.index : Number(slotPayload);
      const fromPlayer = lineup[fromIdx] ?? null;
      const benchPlayer = bench[benchIdx] ?? null;
      if (fromPlayer !== null) {
        const nextLineup = [...lineup];
        nextLineup[fromIdx] = benchPlayer;
        const nextBench = [...bench];
        while (nextBench.length < BENCH_SIZE) nextBench.push(-1);
        nextBench[benchIdx] = fromPlayer;
        onCommit({
          ...tactic,
          auto_select: false,
          lineup: nextLineup,
          bench: nextBench.filter((b, k) => b >= 0 && nextBench.indexOf(b) === k),
        });
      }
    } else if (dragSrc?.kind === "player" || playerPayload !== "") {
      const pid = dragSrc?.kind === "player" ? dragSrc.id : Number(playerPayload);
      if (pid > 0) {
        // If player is in lineup, remove from lineup and place on bench.
        const xiIdx = lineup.indexOf(pid);
        if (xiIdx >= 0) {
          const nextLineup = [...lineup];
          nextLineup[xiIdx] = bench[benchIdx] ?? null;
          const nextBench = [...bench];
          while (nextBench.length < BENCH_SIZE) nextBench.push(-1);
          nextBench[benchIdx] = pid;
          onCommit({
            ...tactic,
            auto_select: false,
            lineup: nextLineup,
            bench: nextBench.filter((b, k) => b >= 0 && nextBench.indexOf(b) === k),
          });
        } else {
          onSetBench(benchIdx, pid);
        }
      }
    }
    setDragSrc(null);
  };

  const boardRoles = slots.map((_, k) => roleEntryOf(phase === "ip" ? tactic.plans[k]?.role : oopRoleOf(k)));
  const partnerships = tactic.instructions.advanced.partnerships ?? [];

  return (
    <div className="v3t-root">
      {/* ==================== TOP TACTICS HEADER BAR (image.png) ==================== */}
      <div className="v3t-top-strip">
        <div className="v3t-top-green">
          <span className="v3t-top-label">TACTICS</span>
          <div className="v3t-slot-tabs">
            {view.saved.slice(0, 3).map((name, idx) => (
              <button
                key={name}
                type="button"
                className="v3t-slot-num"
                disabled={disabled}
                onClick={() => onLoadSaved(name)}
                title={`Load saved tactic: ${name}`}
              >
                {idx + 1}
              </button>
            ))}
            <select
              className="v3t-top-form-select"
              value={tactic.formation}
              disabled={disabled}
              aria-label="Formation"
              onChange={(e) =>
                onCommit({
                  ...tactic,
                  formation: e.target.value,
                  shape: [],
                  oop_shape: [],
                  lineup: [],
                  bench: [],
                  plans: [],
                  style: null,
                })
              }
            >
              {view.formations.map((f) => (
                <option key={f} value={f}>
                  {mentalityName(tactic.instructions.mentality)} {f}
                </option>
              ))}
            </select>
            {editable && (
              <button
                type="button"
                className="v3t-slot-plus"
                disabled={disabled}
                onClick={() => setSavingPrompt((v) => !v)}
                title="Save current tactic to a slot"
              >
                +
              </button>
            )}
          </div>

          <div className="v3t-meters">
            <div className="v3t-meter" title={`Tactical Familiarity: ${familiarityPct}%`}>
              <span>FAMILIARITY</span>
              <div className="v3t-meter-track">
                <i className="fam" style={{ width: `${familiarityPct}%` }} />
              </div>
            </div>
            <div className="v3t-meter" title={`Tactical Intensity: ${intensity}%`}>
              <span>INTENSITY</span>
              <div className="v3t-meter-track">
                <i className="int" style={{ width: `${intensity}%` }} />
              </div>
            </div>
          </div>
        </div>

        <div className="v3t-top-actions">
          <button
            type="button"
            className={`v3t-act-btn ${tactic.auto_select ? "active" : ""}`}
            disabled={disabled}
            onClick={() => onCommit({ ...tactic, auto_select: !tactic.auto_select, lineup: view.lineup, bench: view.bench })}
            title="Automatically pick the strongest fit eleven before each match"
          >
            {tactic.auto_select ? "Auto Pick: ON" : "Auto Pick: OFF"}
          </button>
          <button
            type="button"
            className="v3t-act-btn"
            disabled={disabled}
            onClick={() => onCommit({ ...tactic, auto_select: true, lineup: [], bench: [] })}
            title="Pick the strongest available XI immediately"
          >
            Quick Pick
          </button>
          <button
            type="button"
            className="v3t-act-btn"
            disabled={disabled}
            onClick={() => onCommit({ ...tactic, auto_select: false, lineup: view.slots.map(() => null), bench: [] })}
            title="Clear all starting slots so you can drag players in from scratch"
          >
            Clear XI
          </button>
          <select
            className="v3t-act-select"
            value={squadFilter}
            onChange={(e) => setSquadFilter(e.target.value as "all" | "available")}
            aria-label="Filter squad list"
          >
            <option value="all">Filter: All Squad</option>
            <option value="available">Filter: Available Only</option>
          </select>
        </div>
      </div>

      {savingPrompt && (
        <form
          className="v3t-save-bar"
          onSubmit={(e) => {
            e.preventDefault();
            if (saveName.trim()) {
              onSaveNamed(saveName.trim());
              setSaveName("");
              setSavingPrompt(false);
            }
          }}
        >
          <input
            value={saveName}
            maxLength={24}
            placeholder="Name this tactic slot (e.g. Gegenpress 4-3-3)…"
            onChange={(e) => setSaveName(e.target.value)}
            autoFocus
          />
          <button type="submit" disabled={!saveName.trim()}>
            Save Tactic
          </button>
          <button type="button" className="secondary" onClick={() => setSavingPrompt(false)}>
            Cancel
          </button>
        </form>
      )}

      {/* ==================== MAIN 3-COLUMN WORKSPACE ==================== */}
      <div className="v3t-workspace">
        {/* ---------- COLUMN 1: LEFT TACTICAL RAIL ---------- */}
        <aside className="v3t-left-rail">
          <div className="v3t-rail-block">
            <span className="v3t-rail-sub">TACTICAL STYLE</span>
            <select
              className="v3t-style-select"
              value={tactic.style ?? ""}
              disabled={disabled}
              onChange={(e) => e.target.value && onApplyStyle(e.target.value)}
            >
              <option value="">{tactic.style ? tactic.style.toUpperCase() : "CUSTOM TACTIC"}</option>
              {catalogue.styles.map((s) => (
                <option key={s.name} value={s.name}>
                  {s.name.toUpperCase()}
                </option>
              ))}
            </select>
          </div>

          <div className="v3t-rail-block">
            <span className="v3t-rail-sub">MENTALITY</span>
            <select
              className="v3t-ment-select"
              value={mentalityName(tactic.instructions.mentality)}
              disabled={disabled}
              onChange={(e) => {
                const found = MENTALITIES.find(([m]) => m === e.target.value);
                if (found) onSetInstructions({ ...tactic.instructions, mentality: found[1] }, true);
              }}
            >
              {MENTALITIES.map(([name]) => (
                <option key={name} value={name}>
                  ↗ {name}
                </option>
              ))}
            </select>
          </div>

          {/* IN POSSESSION BOX */}
          <div className={`v3t-phase-box ${openDrawer === "in" ? "is-open" : ""}`}>
            <div className="v3t-phase-head">
              <span>⚽ IN POSSESSION</span>
            </div>
            <ul className="v3t-phase-list">
              {ipSummary.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
            <button
              type="button"
              className="v3t-change-btn"
              onClick={() => setOpenDrawer(openDrawer === "in" ? null : "in")}
            >
              {openDrawer === "in" ? "« DONE" : "» CHANGE"}
            </button>
          </div>

          {/* IN TRANSITION BOX */}
          <div className={`v3t-phase-box ${openDrawer === "transition" ? "is-open" : ""}`}>
            <div className="v3t-phase-head">
              <span>⟳ IN TRANSITION</span>
            </div>
            <ul className="v3t-phase-list">
              {trSummary.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
            <button
              type="button"
              className="v3t-change-btn"
              onClick={() => setOpenDrawer(openDrawer === "transition" ? null : "transition")}
            >
              {openDrawer === "transition" ? "« DONE" : "» CHANGE"}
            </button>
          </div>

          {/* OUT OF POSSESSION BOX */}
          <div className={`v3t-phase-box ${openDrawer === "out" ? "is-open" : ""}`}>
            <div className="v3t-phase-head">
              <span>◎ OUT OF POSSESSION</span>
            </div>
            <ul className="v3t-phase-list">
              {oopSummary.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
            <button
              type="button"
              className="v3t-change-btn"
              onClick={() => setOpenDrawer(openDrawer === "out" ? null : "out")}
            >
              {openDrawer === "out" ? "« DONE" : "» CHANGE"}
            </button>
          </div>
        </aside>

        {/* ---------- COLUMN 2: CENTER PITCH OR INSTRUCTION DRAWER ---------- */}
        <section className="v3t-center-stage">
          {openDrawer === "in" ? (
            <InPossessionDrawer value={tactic.instructions} slots={view.slots} disabled={disabled} onChange={onSetInstructions} />
          ) : openDrawer === "transition" ? (
            <InTransitionDrawer value={tactic.instructions} slots={view.slots} disabled={disabled} onChange={onSetInstructions} />
          ) : openDrawer === "out" ? (
            <OutOfPossessionDrawer value={tactic.instructions} slots={view.oop_slots} disabled={disabled} onChange={onSetInstructions} />
          ) : (
            <div className="v3t-pitch-shell">
              <div className="v3t-pitch-top">
                <div className="v3t-pitch-toggles">
                  <button
                    type="button"
                    className={phase === "ip" ? "active" : ""}
                    onClick={() => setPhase("ip")}
                    title="In Possession Shape"
                  >
                    IP
                  </button>
                  <button
                    type="button"
                    className={phase === "oop" ? "active" : ""}
                    onClick={() => setPhase("oop")}
                    title="Out of Possession Shape"
                  >
                    OOP
                  </button>
                  <button
                    type="button"
                    className={showChem ? "active" : ""}
                    onClick={() => setShowChem((v) => !v)}
                    title="Toggle Chemistry & Partnerships"
                  >
                    Links
                  </button>
                  <button
                    type="button"
                    className={showMoves ? "active" : ""}
                    onClick={() => setShowMoves((v) => !v)}
                    title="Toggle Role Movement Arrows"
                  >
                    Moves
                  </button>
                  {editable && customShapeActive && (
                    <button
                      type="button"
                      className="v3t-reset-shape-btn"
                      disabled={disabled}
                      onClick={() =>
                        onCommit(phase === "ip" ? { ...tactic, shape: [] } : { ...tactic, oop_shape: [] })
                      }
                      title="Reset custom slot positions back to default formation"
                    >
                      ↺ Reset
                    </button>
                  )}
                </div>

                <div className="v3t-formation-title">
                  <span>FORMATION</span>
                  <strong>
                    {mentalityName(tactic.instructions.mentality).toUpperCase()} {tactic.formation}
                  </strong>
                </div>

                <button type="button" className="v3t-analysis-btn" onClick={onOpenAnalysis}>
                  ⊞ Analysis
                </button>
              </div>

              {/* Interactive Classic Green Pitch */}
              <div className={`v3t-green-pitch ${showEmptySpots ? "is-dragging-active" : ""}`}>
                <div className="v3t-pitch-mark half" />
                <div className="v3t-pitch-mark circle" />
                <div className="v3t-pitch-mark box-top" />
                <div className="v3t-pitch-mark box-top-small" />
                <div className="v3t-pitch-mark box-bot" />
                <div className="v3t-pitch-mark box-bot-small" />

                <svg className="v3t-pitch-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                  <LinkLines
                    slots={slots}
                    links={view.chemistry}
                    partnerships={partnerships}
                    showChemistry={showChem}
                    showPartners={showChem}
                  />
                  {showMoves && (
                    <RoleArrows slots={slots} roles={boardRoles} phase={phase === "ip" ? "ball" : "def"} />
                  )}
                </svg>

                {/* DRAG-ONLY AVAILABLE EMPTY TACTICAL SPOTS (Option C) */}
                {showEmptySpots &&
                  emptySpots.map((spot) => {
                    const spotPos = toBoard(spot.x, spot.y);
                    const isHover = hoverSpotKey === spot.key;
                    return (
                      <div
                        key={spot.key}
                        className={`v3t-empty-spot ${isHover ? "is-hover" : ""}`}
                        style={{ left: `${spotPos.left}%`, top: `${spotPos.top}%` }}
                        onDragOver={(e) => {
                          e.preventDefault();
                          e.dataTransfer.dropEffect = "move";
                          if (hoverSpotKey !== spot.key) setHoverSpotKey(spot.key);
                        }}
                        onDragEnter={(e) => {
                          e.preventDefault();
                          setHoverSpotKey(spot.key);
                        }}
                        onDragLeave={(e) => {
                          if (!e.currentTarget.contains(e.relatedTarget as Node | null) && hoverSpotKey === spot.key) {
                            setHoverSpotKey(null);
                          }
                        }}
                        onDrop={(e) => handleDropOnEmptySpot(spot, e)}
                        title={`Drop here to move into ${spot.name} (${spot.label})`}
                      >
                        <span className="v3t-empty-spot-ring" aria-hidden="true">+</span>
                        <span className="v3t-empty-spot-lbl">{spot.label}</span>
                      </div>
                    );
                  })}

                {slots.map((s, i) => {
                  const pos = toBoard(s.x, s.y);
                  const pid = lineup[i] ?? null;
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const pl = tactic.plans[i];
                  const roleId = phase === "ip" ? pl?.role : oopRoleOf(i);
                  const rEntry = roleEntryOf(roleId);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const duty = dutyBadge(roleId, s.position);
                  const famPair = view.role_familiarity[i];
                  const fam = famPair ? (phase === "ip" ? famPair[0] : famPair[1]) : 0.8;
                  const isDropTarget = hoverSlot === i;
                  const isDraggingMe = dragSrc?.kind === "slot" && dragSrc.index === i;
                  const shortName = p ? p.name.split(" ").slice(-1)[0] : "Empty";
                  const canDrag = editable && !disabled;

                  return (
                    <div
                      key={i}
                      className={`v3t-token ${canDrag ? "can-drag" : ""} ${!p ? "is-empty" : ""} ${isDropTarget ? "is-drop-target" : ""} ${isDraggingMe ? "is-dragging" : ""}`}
                      style={{ left: `${pos.left}%`, top: `${pos.top}%` }}
                      draggable={canDrag}
                      onDragStart={(e) => {
                        if (!canDrag) return;
                        draggingRef.current = true;
                        setPopover(null);
                        setDragSrc({ kind: "slot", index: i });
                        e.dataTransfer.setData("text/fsw-pitch-slot", String(i));
                        if (pid !== null) e.dataTransfer.setData("text/fsw-player", String(pid));
                        e.dataTransfer.effectAllowed = "move";
                      }}
                      onDragEnd={clearDragState}
                      onDragOver={(e) => {
                        e.preventDefault();
                        e.dataTransfer.dropEffect = "move";
                        if (hoverSlot !== i) setHoverSlot(i);
                      }}
                      onDragEnter={(e) => {
                        e.preventDefault();
                        setHoverSlot(i);
                      }}
                      onDragLeave={(e) => {
                        if (!e.currentTarget.contains(e.relatedTarget as Node | null) && hoverSlot === i) {
                          setHoverSlot(null);
                        }
                      }}
                      onDrop={(e) => handleDropOnPitchSlot(i, e)}
                      title={
                        canDrag
                          ? p
                            ? i === 0
                              ? `Drag ${p.name} onto another player to swap`
                              : `Drag ${p.name} onto another player to swap, or onto an empty pitch spot to move`
                            : "Drop a player here from the squad list"
                          : undefined
                      }
                    >
                      {/* CLUB-COLOURED PLAYER JERSEY */}
                      <div className="v3t-token-jersey">
                        <MiniJersey gk={s.position === "GK"} number={p?.number ?? i + 1} empty={!p} kit={kit} size={46} />
                      </div>

                      {/* ROLE PILL — Click opens Role & Instructions Popover; drag anywhere on card to move/swap */}
                      <div
                        role="button"
                        tabIndex={0}
                        className="v3t-token-role"
                        onClick={() => {
                          if (draggingRef.current) return;
                          setPopover({ slot: i, mode: "role" });
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            setPopover({ slot: i, mode: "role" });
                          }
                        }}
                        title={`Click to change role & instructions (${rEntry?.name ?? rCode}) · Drag to move or swap`}
                      >
                        <i className={`v3t-role-fam ${fam >= 0.75 ? "good" : fam >= 0.5 ? "mid" : "low"}`} />
                        <span className="v3t-role-code">{rCode}</span>
                        <span className={`v3t-role-duty d-${duty.tone}`}>- {duty.text}</span>
                        <span className="v3t-caret">▾</span>
                      </div>

                      {/* PLAYER NAME PILL — Click opens Swap Player Popover; drag anywhere on card to move/swap */}
                      <div
                        role="button"
                        tabIndex={0}
                        className="v3t-token-name"
                        onClick={() => {
                          if (draggingRef.current) return;
                          setPopover({ slot: i, mode: "swap" });
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            setPopover({ slot: i, mode: "swap" });
                          }
                        }}
                        title={p ? `Click to swap or replace ${p.name} · Drag to move or swap` : "Click to pick a player for this slot"}
                      >
                        <span className="v3t-name-text">{shortName}</span>
                        <span className="v3t-caret">▾</span>
                      </div>
                    </div>
                  );
                })}

                <div className="v3t-fluidity">
                  <span>TEAM FLUIDITY</span>
                  <strong>◇ {fluidityWord}</strong>
                </div>
              </div>

              <div className="v3t-pitch-hint">
                Drag any <strong>player card</strong> onto another slot to swap or onto an empty pitch spot to move · Drag any <strong>player</strong> from the right list onto a slot · Click a <strong>role</strong> or <strong>name</strong> box to customize.
              </div>
            </div>
          )}
        </section>

        {/* ---------- COLUMN 3: RIGHT SQUAD SELECTION LIST (image.png) ---------- */}
        <aside className="v3t-right-squad">
          <div className="v3t-squad-scroll">
            <table className="v3t-squad-table">
              <thead>
                <tr>
                  <th>POS / ROLE</th>
                  <th>ABILITY</th>
                  <th>PLAYER</th>
                  <th>POSITION</th>
                  <th className="center-text">CON</th>
                  <th className="center-text">SHP</th>
                </tr>
              </thead>
              <tbody>
                {/* 11 STARTING XI SLOTS */}
                {xiOrder.map((idx) => {
                  const s = view.slots[idx];
                  const pid = lineup[idx] ?? null;
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const pl = tactic.plans[idx];
                  const rEntry = roleEntryOf(pl?.role);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const duty = dutyBadge(pl?.role, s.position);
                  const rRating = p && pl?.role ? view.role_ratings[p.id]?.[pl.role] : p?.ability;
                  const spotCode = spotLabel(s.x, s.y, s.position);
                  const posList = p ? [p.position, ...p.other_positions].join(", ") : "—";
                  const unavail = p ? p.injury_days > 0 || p.suspended > 0 : false;

                  return (
                    <tr
                      key={`xi-${idx}`}
                      className={`v3t-sq-row is-xi ${!p ? "is-empty" : ""} ${unavail ? "is-unavail" : ""} ${hoverSlot === idx ? "is-drop-target" : ""}`}
                      onDragOver={(e) => {
                        e.preventDefault();
                        if (hoverSlot !== idx) setHoverSlot(idx);
                      }}
                      onDragLeave={() => {
                        if (hoverSlot === idx) setHoverSlot(null);
                      }}
                      onDrop={(e) => handleDropOnPitchSlot(idx, e)}
                    >
                      <td>
                        <div className="v3t-pos-role-cell">
                          <span className={`v3t-pos-tag tone-${lineTone(s.position)}`}>{spotCode}</span>
                          <button
                            type="button"
                            className="v3t-sq-role-btn"
                            onClick={() => setPopover({ slot: idx, mode: "role" })}
                          >
                            <strong>{rCode}</strong>
                            <small className={`d-${duty.tone}`}>
                              {duty.tone === "at" ? "Attack" : duty.tone === "de" ? "Defend" : "Support"}
                            </small>
                          </button>
                        </div>
                      </td>
                      <td>
                        {p ? <StarMeter rating={rRating} size={11} /> : <span className="muted small">—</span>}
                      </td>
                      <td>
                        {p ? (
                          <div
                            className="v3t-drag-player"
                            draggable={editable && !disabled}
                            onDragStart={(e) => {
                              setDragSrc({ kind: "slot", index: idx });
                              e.dataTransfer.setData("text/fsw-player", String(p.id));
                              e.dataTransfer.setData("text/fsw-pitch-slot", String(idx));
                              e.dataTransfer.effectAllowed = "move";
                            }}
                            onDragEnd={clearDragState}
                            onClick={() => onPlayer?.(p.id)}
                            title="Drag onto any pitch slot to swap or empty spot to move, or click to view profile"
                          >
                            <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                            <span className="v3t-sq-name">{p.name}</span>
                          </div>
                        ) : (
                          <button
                            type="button"
                            className="v3t-pick-empty-btn"
                            onClick={() => setPopover({ slot: idx, mode: "swap" })}
                          >
                            + Pick player
                          </button>
                        )}
                      </td>
                      <td className="muted small v3t-pos-str">{posList}</td>
                      <td className="center-text">{p && <ConditionHeart condition={p.condition} />}</td>
                      <td className="center-text">{p && <FreshnessBadge freshness={p.freshness} />}</td>
                    </tr>
                  );
                })}

                {/* SUBSTITUTES S1–S7 */}
                {Array.from({ length: BENCH_SIZE }, (_, bi) => {
                  const pid = bench[bi] ?? null;
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const posList = p ? [p.position, ...p.other_positions].join(", ") : "—";
                  const unavail = p ? p.injury_days > 0 || p.suspended > 0 : false;

                  return (
                    <tr
                      key={`sub-${bi}`}
                      className={`v3t-sq-row is-sub ${unavail ? "is-unavail" : ""} ${hoverBench === bi ? "is-drop-target" : ""}`}
                      onDragOver={(e) => {
                        e.preventDefault();
                        if (hoverBench !== bi) setHoverBench(bi);
                      }}
                      onDragLeave={() => {
                        if (hoverBench === bi) setHoverBench(null);
                      }}
                      onDrop={(e) => handleDropOnBench(bi, e)}
                    >
                      <td>
                        <span className="v3t-pos-tag tone-sub">S{bi + 1}</span>
                      </td>
                      <td className="muted small">{p ? <StarMeter rating={p.ability} size={10} /> : "—"}</td>
                      <td>
                        {p ? (
                          <div
                            className="v3t-drag-player"
                            draggable={editable && !disabled}
                            onDragStart={(e) => {
                              setDragSrc({ kind: "player", id: p.id });
                              e.dataTransfer.setData("text/fsw-player", String(p.id));
                              e.dataTransfer.effectAllowed = "move";
                            }}
                            onDragEnd={clearDragState}
                            onClick={() => onPlayer?.(p.id)}
                            title="Drag onto any pitch slot to put in the starting XI"
                          >
                            <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                            <span className="v3t-sq-name">{p.name}</span>
                          </div>
                        ) : (
                          <span className="muted small">Empty bench slot</span>
                        )}
                      </td>
                      <td className="muted small v3t-pos-str">{posList}</td>
                      <td className="center-text">{p && <ConditionHeart condition={p.condition} />}</td>
                      <td className="center-text">{p && <FreshnessBadge freshness={p.freshness} />}</td>
                    </tr>
                  );
                })}

                {/* UNSELECTED SQUAD */}
                {unselectedSquad.map((p) => {
                  const posList = [p.position, ...p.other_positions].join(", ");
                  const unavail = p.injury_days > 0 || p.suspended > 0;
                  return (
                    <tr key={`res-${p.id}`} className={`v3t-sq-row is-res ${unavail ? "is-unavail" : ""}`}>
                      <td className="muted center-text">-</td>
                      <td className="muted small">
                        <StarMeter rating={p.ability} size={10} />
                      </td>
                      <td>
                        <div
                          className="v3t-drag-player"
                          draggable={editable && !disabled && !unavail}
                          onDragStart={(e) => {
                            setDragSrc({ kind: "player", id: p.id });
                            e.dataTransfer.setData("text/fsw-player", String(p.id));
                            e.dataTransfer.effectAllowed = "move";
                          }}
                          onDragEnd={clearDragState}
                          onClick={() => onPlayer?.(p.id)}
                          title={unavail ? "Player unavailable" : "Drag onto any empty or occupied pitch slot"}
                        >
                          <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                          <span className="v3t-sq-name">{p.name}</span>
                        </div>
                      </td>
                      <td className="muted small v3t-pos-str">{posList}</td>
                      <td className="center-text">
                        <ConditionHeart condition={p.condition} />
                      </td>
                      <td className="center-text">
                        <FreshnessBadge freshness={p.freshness} />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </aside>
      </div>

      {/* ==================== CLICK POPOVERS (image_5.png & image_6.png) ==================== */}
      {popover && popover.mode === "role" && view.slots[popover.slot] && (
        <RolePopoverV3
          slotIndex={popover.slot}
          slot={view.slots[popover.slot]}
          oopSlot={view.oop_slots[popover.slot] ?? view.slots[popover.slot]}
          player={lineup[popover.slot] != null ? byId.get(lineup[popover.slot]!) : undefined}
          plan={tactic.plans[popover.slot]}
          catalogue={catalogue}
          view={view}
          disabled={disabled}
          teammates={view.slots
            .map((s, k) => ({
              slot: k,
              label: `${s.position} ${lineup[k] != null ? (byId.get(lineup[k]!)?.name.split(" ").slice(-1)[0] ?? "") : ""}`.trim(),
            }))
            .filter((t) => t.slot !== popover.slot)}
          opponents={view.opponent?.players}
          onChangePlan={(nextPlan) => onSetPlan(popover.slot, nextPlan)}
          onSwitchToSwap={() => setPopover({ slot: popover.slot, mode: "swap" })}
          onOpenProfile={onPlayer}
          onClose={() => setPopover(null)}
        />
      )}

      {popover && popover.mode === "swap" && view.slots[popover.slot] && (
        <SwapPlayerPopoverV3
          slotIndex={popover.slot}
          slot={view.slots[popover.slot]}
          currentPlayer={lineup[popover.slot] != null ? byId.get(lineup[popover.slot]!) : undefined}
          lineup={lineup}
          bench={bench}
          squad={squad}
          tactic={tactic}
          catalogue={catalogue}
          view={view}
          kit={kit}
          disabled={disabled}
          onPickPlayer={(pid) => onSetSlot(popover.slot, pid)}
          onSwitchToRole={() => setPopover({ slot: popover.slot, mode: "role" })}
          onOpenProfile={onPlayer}
          onClose={() => setPopover(null)}
        />
      )}
    </div>
  );
}
