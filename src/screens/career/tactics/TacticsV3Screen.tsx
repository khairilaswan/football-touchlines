import { useEffect, useMemo, useRef, useState } from "react";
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
import { useGameNav } from "../../../ui/GameNav";
import { MENTALITIES, mentalityName, roleShort } from "./controls";
import { LinkLines, RoleArrows } from "./BoardLayers";
import { toBoard } from "./ShapeBoard";
import TacticsV3Instructions from "./TacticsV3Instructions";
import {
  ConditionHeart,
  FreshnessBadge,
  MiniJersey,
  RolePopoverV3,
  StarMeter,
  SwapPlayerPopoverV3,
} from "./TacticsV3Popovers";
import { getTeamWarnings } from "./instructionConflicts";
import { nextSortState, positionRank, sortReserveRows, sortTacticsGroup, type TacticsSortKey, type TacticsSortState } from "./squadSort";
import "./tactics-v3.css";
import "./roles-fm.css";

const BENCH_SIZE = 7;

type CenterTab = "ip" | "oop" | "transition";
type PopoverState = { slot: number; mode: "role" | "swap" } | null;
type DragSource = { kind: "slot"; index: number } | { kind: "player"; id: Id } | null;

interface RailItem {
  label: string;
  value: string;
  active: boolean;
}

interface RailGroup {
  title: string;
  items: RailItem[];
}

function stepWord(v: number, labels: [string, string, string, string, string]): string {
  if (v < 20) return labels[0];
  if (v < 42) return labels[1];
  if (v < 58) return labels[2];
  if (v < 78) return labels[3];
  return labels[4];
}

function titleWords(s: string): string {
  return s.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

function structuredInPossession(i: Instructions): RailGroup[] {
  const dir = stepWord(i.directness, ["Much Shorter", "Shorter", "Mixed", "More Direct", "Much Direct"]);
  const tmp = stepWord(i.tempo, ["Much Lower", "Lower", "Standard", "Higher", "Much Higher"]);
  const wid = stepWord(i.width, ["Very Narrow", "Narrower", "Standard", "Wider", "Very Wide"]);
  const cre = stepWord(i.creative_freedom, ["Very Disciplined", "Disciplined", "Balanced", "Expressive", "Very Expressive"]);
  return [
    {
      title: "PACE & SHAPE",
      items: [
        { label: "Passing Directness", value: dir, active: i.directness < 42 || i.directness > 58 },
        { label: "Tempo", value: tmp, active: i.tempo < 42 || i.tempo > 58 },
        { label: "Attacking Width", value: wid, active: i.width < 42 || i.width > 58 },
        { label: "Creative Freedom", value: cre, active: i.creative_freedom < 42 || i.creative_freedom > 58 },
        { label: "Time Wasting", value: i.time_wasting ? "Waste Time" : "Less Often", active: i.time_wasting },
      ],
    },
    {
      title: "BUILD-UP",
      items: [
        {
          label: "Build-Up Strategy",
          value: i.build_up === "play_through" ? "Play Through Press" : i.build_up === "bypass" ? "Bypass Press" : "Balanced",
          active: i.build_up !== "balanced",
        },
        {
          label: "Pass Reception",
          value: i.reception === "space" ? "Pass Into Space" : i.reception === "feet" ? "Into Feet" : "Balanced",
          active: i.reception !== "balanced",
        },
        {
          label: "Progress Through",
          value: i.focus === "mixed" ? "Balanced" : titleWords(i.focus),
          active: i.focus !== "mixed",
        },
        {
          label: "Supporting Runs",
          value: i.support_runs === "balanced" ? "Balanced" : titleWords(i.support_runs),
          active: i.support_runs !== "balanced",
        },
      ],
    },
    {
      title: "FINAL THIRD",
      items: [
        {
          label: "Work Ball Into Box",
          value: i.patience === "work_into_box" ? "Work Into Box" : "Standard",
          active: i.patience === "work_into_box",
        },
        {
          label: "Hit Early Crosses",
          value: i.patience === "early_crosses" ? "Hit Early Crosses" : "Standard",
          active: i.patience === "early_crosses",
        },
        {
          label: "Dribbling",
          value: i.dribbling === "more" ? "Run At Defense" : i.dribbling === "less" ? "Dribble Less" : "Balanced",
          active: i.dribbling !== "standard",
        },
        {
          label: "Crossing Style",
          value: i.cross_style === "mixed" ? "Mixed" : `${titleWords(i.cross_style)} Crosses`,
          active: i.cross_style !== "mixed",
        },
        {
          label: "Shots From Distance",
          value: i.shots === "more" ? "Shoot On Sight" : i.shots === "less" ? "Be Selective" : "Balanced",
          active: i.shots !== "standard",
        },
        {
          label: "Play For Set Pieces",
          value: i.advanced.play_for_set_pieces ? "Play for Set Pieces" : "Keep Ball in Play",
          active: i.advanced.play_for_set_pieces,
        },
      ],
    },
  ];
}

function structuredOutOfPossession(i: Instructions): RailGroup[] {
  const eng = stepWord(i.engagement, ["Very Low Block", "Low Block", "Mid Block", "High Press", "Very High"]);
  const lin = stepWord(i.line_height, ["Much Deeper", "Lower", "Standard", "Higher", "Much Higher"]);
  const prs = stepWord(i.pressing, ["Rarely", "Less Often", "Standard", "More Often", "Relentless"]);
  return [
    {
      title: "PRESSING",
      items: [
        { label: "Line of Engagement", value: eng, active: i.engagement < 42 || i.engagement > 58 },
        { label: "Trigger Press", value: prs, active: i.pressing < 42 || i.pressing > 58 },
        {
          label: "Defensive Transition",
          value: i.on_loss === "counter_press" ? "Counter-Press" : i.on_loss === "regroup" ? "Regroup" : "Standard",
          active: i.on_loss !== "balanced",
        },
        {
          label: "Pressing Trap",
          value: i.trap === "inside" ? "Trap Inside" : i.trap === "outside" ? "Trap Outside" : "Balanced",
          active: i.trap !== "none",
        },
        {
          label: "Short GK Dist.",
          value: i.prevent_short_gk ? "Prevent Short" : "No",
          active: i.prevent_short_gk,
        },
      ],
    },
    {
      title: "DEFENSIVE LINE & BOX",
      items: [
        { label: "Defensive Line", value: lin, active: i.line_height < 42 || i.line_height > 58 },
        {
          label: "Line Behaviour",
          value: i.line_behaviour === "step_up" ? "Step Up More" : i.line_behaviour === "drop_off" ? "Drop Off More" : "Balanced",
          active: i.line_behaviour !== "balanced",
        },
        {
          label: "Tackling",
          value: i.tackling === "get_stuck_in" ? "Get Stuck In" : i.tackling === "stay_on_feet" ? "Stay On Feet" : "Standard",
          active: i.tackling !== "normal",
        },
        {
          label: "Cross Engagement",
          value: i.cross_engagement === "stop" ? "Stop Crosses" : i.cross_engagement === "invite" ? "Invite Crosses" : "Balanced",
          active: i.cross_engagement !== "balanced",
        },
      ],
    },
  ];
}

function structuredTransition(i: Instructions): RailGroup[] {
  return [
    {
      title: "ON TURNOVER",
      items: [
        {
          label: "Attacking Transition",
          value: i.on_win === "counter" ? "Counter-Attack" : i.on_win === "hold_shape" ? "Hold Shape" : "Balanced",
          active: i.on_win !== "balanced",
        },
        {
          label: "Defensive Transition",
          value: i.on_loss === "counter_press" ? "Counter-Press" : i.on_loss === "regroup" ? "Regroup" : "Balanced",
          active: i.on_loss !== "balanced",
        },
      ],
    },
    {
      title: "GK DISTRIBUTION",
      items: [
        {
          label: "Goal Kicks",
          value: titleWords(i.distribution),
          active: i.distribution !== "mixed",
        },
        {
          label: "GK Dist. Speed",
          value: i.gk_speed === "quickly" ? "Distribute Quickly" : i.gk_speed === "slow_down" ? "Slow Pace Down" : "Standard",
          active: i.gk_speed !== "balanced",
        },
        {
          label: "GK Distribution",
          value: i.gk_target === "any" ? "Anyone" : titleWords(i.gk_target),
          active: i.gk_target !== "any",
        },
      ],
    },
  ];
}

/** Auto-generate a clean tactical label like "4-2-3-1 Geg Positive". */
function suggestTacticName(tactic: Tactic): string {
  const form = tactic.formation;
  const styleAbbr = tactic.style
    ? tactic.style
        .trim()
        .split(/[\s-]+/)
        .map((w) => w.slice(0, 3))
        .join("")
        .slice(0, 4)
    : "";
  const ment = mentalityName(tactic.instructions.mentality);
  const raw = [form, styleAbbr, ment].filter(Boolean).join(" ");
  return raw.slice(0, 24);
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
  onDeleteSaved?: (name: string) => void;
  onOpenAnalysis: () => void;
}

/**
 * Theme V3 Interactive Tactics Screen:
 *   - Top bar: Tactical Style, Mentality, Saved Tactic Slot tabs + Save, Familiarity & Intensity meters, Squad pick actions
 *   - Left dark teal rail: Phase-synced structured instructions summary + pinned Change / Back to Pitch button
 *   - Center stage: 3 phase tabs (In possession, Out of possession, In transition), inline Formation dropdown, full-card drag pitch, and seamless Visual Tiles editor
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
  onDeleteSaved,
  onOpenAnalysis,
}: TacticsV3ScreenProps) {
  const { tactic } = view;
  const [activeTab, setActiveTab] = useState<CenterTab>("ip");
  const [editingInstructions, setEditingInstructions] = useState(false);
  const [showMoves, setShowMoves] = useState(false);
  const [showChem, setShowChem] = useState(true);
  const [popover, setPopover] = useState<PopoverState>(null);
  const nav = useGameNav();
  const setFocusSlot = nav?.setTacticsFocusSlot;
  const focusedPitchSlot = popover?.slot ?? null;
  useEffect(() => {
    setFocusSlot?.(focusedPitchSlot);
  }, [setFocusSlot, focusedPitchSlot]);
  useEffect(() => () => {
    setFocusSlot?.(null);
  }, [setFocusSlot]);
  const [dragSrc, setDragSrc] = useState<DragSource>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [hoverSpotKey, setHoverSpotKey] = useState<string | null>(null);
  const [hoverBench, setHoverBench] = useState<number | null>(null);
  const [squadFilter, setSquadFilter] = useState<"all" | "available">("all");
  const [savingPrompt, setSavingPrompt] = useState(false);
  const [saveName, setSaveName] = useState("");
  const [activeSavedName, setActiveSavedName] = useState<string | null>(null);
  const [benchPickPlayer, setBenchPickPlayer] = useState<Id | null>(null);
  const [benchPickSlot, setBenchPickSlot] = useState<number | null>(null);
  const draggingRef = useRef(false);
  const squadScrollRef = useRef<HTMLDivElement | null>(null);

  const pitchPhase: "ip" | "oop" = activeTab === "oop" ? "oop" : "ip";
  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);
  const slots = pitchPhase === "ip" ? view.slots : view.oop_slots;
  const roleEntryOf = (r: string | null | undefined) => (r ? catalogue.roles.find((x) => x.role === r) : undefined);

  const oopRoleOf = (k: number) => {
    const p = tactic.plans[k];
    if (!p) return null;
    if (p.oop_role) return p.oop_role;
    const ip = catalogue.roles.find((r) => r.role === p.role);
    const op = view.oop_slots[k]?.position ?? view.slots[k].position;
    return ip && ip.phase === "both" && ip.positions.includes(op) ? p.role : (catalogue.defaults.find(([pos]) => pos === op)?.[1] ?? p.role);
  };

  const ipItems = useMemo(() => structuredInPossession(tactic.instructions), [tactic.instructions]);
  const trItems = useMemo(() => structuredTransition(tactic.instructions), [tactic.instructions]);
  const oopItems = useMemo(() => structuredOutOfPossession(tactic.instructions), [tactic.instructions]);
  const suggestedName = useMemo(() => suggestTacticName(tactic), [tactic]);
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

  const [sortState, setSortState] = useState<TacticsSortState | null>(null);

  const unselectedSquad = useMemo(() => {
    return squad
      .filter((p) => !p.loaned_to && !pickedSet.has(p.id))
      .filter((p) => (squadFilter === "available" ? p.injury_days === 0 && p.suspended === 0 : true));
  }, [squad, pickedSet, squadFilter]);

  // Display order for starting XI rows in the right table (attackers top -> GK bottom).
  const xiOrder = useMemo(() => {
    return view.slots
      .map((s, idx) => ({ s, idx }))
      .sort((a, b) => b.s.x - a.s.x || a.s.y - b.s.y)
      .map((x) => x.idx);
  }, [view.slots]);

  const sortedXiOrder = useMemo(() => {
    return sortTacticsGroup(
      xiOrder.map((idx, naturalOrder) => {
        const s = view.slots[idx];
        const pid = lineup[idx] ?? null;
        const p = pid !== null ? byId.get(pid) : undefined;
        const pl = tactic.plans[idx];
        const rRating = p && pl?.role ? (view.role_ratings[p.id]?.[pl.role] ?? p.ability) : (p?.ability ?? 0);
        return {
          item: idx,
          naturalOrder,
          hasPlayer: !!p,
          slotRank: positionRank(s.position),
          slotLabel: spotLabel(s.x, s.y, s.position),
          ability: rRating,
          playerName: p?.name ?? "",
          position: p?.position ?? s.position,
          condition: p?.condition ?? -1,
          freshness: p?.freshness ?? null,
        };
      }),
      sortState,
    );
  }, [xiOrder, view.slots, view.role_ratings, lineup, byId, tactic.plans, sortState]);

  const sortedBenchIndices = useMemo(() => {
    return sortTacticsGroup(
      Array.from({ length: BENCH_SIZE }, (_, bi) => {
        const pid = bench[bi] ?? null;
        const p = pid !== null ? byId.get(pid) : undefined;
        return {
          item: bi,
          naturalOrder: bi,
          hasPlayer: !!p,
          slotRank: bi,
          slotLabel: `S${bi + 1}`,
          ability: p?.ability ?? 0,
          playerName: p?.name ?? "",
          position: p?.position ?? null,
          condition: p?.condition ?? -1,
          freshness: p?.freshness ?? null,
        };
      }),
      sortState,
    );
  }, [bench, byId, sortState]);

  const sortedUnselectedSquad = useMemo(
    () => sortReserveRows(unselectedSquad, sortState),
    [unselectedSquad, sortState],
  );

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
    pitchPhase === "ip" ? tactic.shape.length > 0 : tactic.oop_shape.length > 0;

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
      if (dragSrc.index !== 0) onMoveSlot(pitchPhase, dragSrc.index, spot.x, spot.y);
    } else if (slotPayload !== "") {
      const fromIdx = Number(slotPayload);
      if (!Number.isNaN(fromIdx) && fromIdx > 0) onMoveSlot(pitchPhase, fromIdx, spot.x, spot.y);
    } else if (dragSrc?.kind === "player") {
      onAssignToEmptySpot(pitchPhase, spot.x, spot.y, dragSrc.id);
    } else if (playerPayload !== "") {
      const pid = Number(playerPayload);
      if (!Number.isNaN(pid) && pid > 0) onAssignToEmptySpot(pitchPhase, spot.x, spot.y, pid);
    }
    clearDragState();
  };

  const handleDropOnBench = (benchIdx: number, e: React.DragEvent) => {
    e.preventDefault();
    setHoverBench(null);
    if (disabled) {
      clearDragState();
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
    clearDragState();
  };

  const boardRoles = slots.map((_, k) => roleEntryOf(pitchPhase === "ip" ? tactic.plans[k]?.role : oopRoleOf(k)));
  const partnerships = tactic.instructions.advanced.partnerships ?? [];

  const openSaveDialog = (prefill?: string) => {
    setSaveName(prefill ?? suggestedName);
    setSavingPrompt(true);
  };

  const maxSlots = Math.min(3, catalogue.max_saved || 3);
  const savedSlots = view.saved.slice(0, maxSlots);
  const canAddMoreSlots = editable && savedSlots.length < maxSlots;

  const railTitle =
    activeTab === "ip"
      ? "IN POSSESSION"
      : activeTab === "oop"
        ? "OUT OF POSSESSION"
        : "IN TRANSITION";
  const railIcon = activeTab === "ip" ? "⚽" : activeTab === "oop" ? "◎" : "⟳";
  const railGroups =
    activeTab === "ip" ? ipItems : activeTab === "oop" ? oopItems : trItems;
  const railActiveCount = railGroups.reduce(
    (sum, g) => sum + g.items.filter((x) => x.active).length,
    0,
  );

  const showInstructions = activeTab === "transition" || editingInstructions;
  const instrPhase: "in" | "transition" | "out" =
    activeTab === "transition" ? "transition" : activeTab === "oop" ? "out" : "in";

  return (
    <div className="v3t-root">
      {/* ==================== TOP TACTICS HEADER BAR ==================== */}
      <div className="v3t-top-strip">
        {/* Left: Tactical Style & Mentality */}
        <div className="v3t-top-controls">
          <label className="v3t-top-field">
            <span>TACTICAL STYLE</span>
            <select
              className="v3t-top-select"
              value={tactic.style ?? ""}
              disabled={disabled}
              onChange={(e) => {
                if (e.target.value) {
                  setActiveSavedName(null);
                  onApplyStyle(e.target.value);
                }
              }}
            >
              <option value="">{tactic.style ? tactic.style : "Custom Tactic"}</option>
              {catalogue.styles.map((s) => (
                <option key={s.name} value={s.name}>
                  {s.name}
                </option>
              ))}
            </select>
          </label>

          <label className="v3t-top-field">
            <span>MENTALITY</span>
            <select
              className="v3t-top-select"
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
          </label>
        </div>

        {/* Center: Emerald Saved Slot Selector + Blended Save + Familiarity / Intensity */}
        <div className="v3t-top-green">
          <div className="v3t-slot-tabs">
            {savedSlots.length === 0 ? (
              <span
                className="v3t-slot-tab is-active is-static"
                title={`Active tactic: ${suggestedName}`}
              >
                <span className="v3t-slot-badge">1</span>
                <span className="v3t-slot-name">{suggestedName}</span>
              </span>
            ) : (
              savedSlots.map((name, idx) => {
                const isActive = activeSavedName === name || (activeSavedName === null && idx === 0);
                return (
                  <div key={name} className={`v3t-slot-tab-wrap ${isActive ? "is-active" : ""}`}>
                    <button
                      type="button"
                      className={`v3t-slot-tab ${isActive ? "is-active" : ""}`}
                      disabled={disabled}
                      onClick={() => {
                        setActiveSavedName(name);
                        onLoadSaved(name);
                      }}
                      title={`Load saved tactic: ${name}`}
                    >
                      <span className="v3t-slot-badge">{idx + 1}</span>
                      <span className="v3t-slot-name">{name}</span>
                    </button>
                    {editable && onDeleteSaved && (
                      <button
                        type="button"
                        className="v3t-slot-del"
                        disabled={disabled}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (activeSavedName === name) setActiveSavedName(null);
                          onDeleteSaved(name);
                        }}
                        title={`Delete saved tactic "${name}"`}
                        aria-label={`Delete ${name}`}
                      >
                        ×
                      </button>
                    )}
                  </div>
                );
              })
            )}

            {canAddMoreSlots && (
              <button
                type="button"
                className="v3t-slot-plus"
                disabled={disabled}
                onClick={() => openSaveDialog(suggestedName)}
                title={`Add saved tactic slot ${savedSlots.length === 0 ? 2 : savedSlots.length + 1}`}
              >
                <span className="v3t-slot-plus-ico">+</span>
                <span>{savedSlots.length === 0 ? 2 : savedSlots.length + 1}</span>
              </button>
            )}

            {editable && (
              <button
                type="button"
                className="v3t-save-trigger"
                disabled={disabled}
                onClick={() => openSaveDialog(activeSavedName ?? suggestedName)}
                title="Save current tactic (auto-suggested name, editable)"
              >
                <svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M3 2h8l2 2v10H3V2z" />
                  <path d="M5.5 2v4h5V2" />
                  <path d="M5.5 14v-4h5v4" />
                </svg>
                <span>Save</span>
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
            {(() => {
              const warns = getTeamWarnings(tactic.instructions, view);
              const clashes = view.chemistry.filter((l) => !l.good).length;
              const synergies = view.chemistry.filter((l) => l.good).length;
              const issueCount = warns.length + clashes;
              const tip = [
                ...warns.map((w) => `⚠ ${w.text}`),
                ...view.chemistry.filter((l) => !l.good).map((l) => `! ${l.text}`),
                ...view.chemistry.filter((l) => l.good).map((l) => `✓ ${l.text}`),
              ].join("\n");
              return (
                <button
                  type="button"
                  className={`v3t-alerts-pill ${issueCount > 0 ? "has-warn" : synergies > 0 ? "all-good" : ""}`}
                  onClick={onOpenAnalysis}
                  data-tip={tip || "No tactical conflicts detected. Click to open full Analysis."}
                >
                  {issueCount > 0
                    ? `⚠ ${issueCount} ${issueCount === 1 ? "alert" : "alerts"}${synergies > 0 ? ` · ${synergies} ✓` : ""}`
                    : synergies > 0
                      ? `✓ ${synergies} ${synergies === 1 ? "synergy" : "synergies"}`
                      : "✓ Balanced"}
                </button>
              );
            })()}
          </div>
        </div>

        {/* Right: Squad Selection Quick Actions */}
        <div className="v3t-top-actions">
          <label
            className={`v3t-act-btn ${tactic.auto_select ? "active" : ""}`}
            style={{ display: "inline-flex", alignItems: "center", gap: 5, cursor: disabled ? "not-allowed" : "pointer" }}
            title="Automatically pick the strongest fit eleven before each match"
          >
            <input
              type="checkbox"
              checked={tactic.auto_select}
              disabled={disabled}
              style={{ margin: 0, accentColor: "var(--v4-accent-1, #d4ff00)" }}
              onChange={(e) => onCommit({ ...tactic, auto_select: e.target.checked, lineup: view.lineup, bench: view.bench })}
            />
            <span>Auto-pick</span>
          </label>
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
            const trimmed = saveName.trim();
            if (trimmed) {
              onSaveNamed(trimmed);
              setActiveSavedName(trimmed);
              setSaveName("");
              setSavingPrompt(false);
            }
          }}
        >
          <span className="v3t-save-bar-lbl">Save tactic slot:</span>
          <input
            value={saveName}
            maxLength={24}
            placeholder={suggestedName}
            onChange={(e) => setSaveName(e.target.value)}
            onFocus={(e) => e.currentTarget.select()}
            onKeyDown={(e) => {
              if (e.key === "Escape") setSavingPrompt(false);
            }}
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
        {/* ---------- COLUMN 1: PHASE-SYNCED LEFT INSTRUCTION RAIL (ALL INSTRUCTIONS, GROUPED) ---------- */}
        <aside className={`v3t-left-rail ${showInstructions ? "is-editing" : ""}`}>
          <div className="v3t-rail-phase-head">
            <span className="v3t-rail-phase-title">
              <span className="v3t-rail-phase-icon" aria-hidden="true">{railIcon}</span>
              <span>{railTitle}</span>
            </span>
            {railActiveCount > 0 && (
              <span className="v3t-rail-count" title={`${railActiveCount} customized instruction${railActiveCount > 1 ? "s" : ""}`}>
                {railActiveCount}
              </span>
            )}
          </div>

          <div className="v3t-rail-items">
            {railGroups.map((group) => (
              <div key={group.title} className="v3t-rail-group">
                <div className="v3t-rail-group-title">{group.title}</div>
                {group.items.map((item) => (
                  <button
                    key={item.label}
                    type="button"
                    className={`v3t-rail-row ${item.active ? "is-active" : ""}`}
                    onClick={() => {
                      if (activeTab !== "transition") setEditingInstructions(true);
                    }}
                    title={
                      activeTab === "transition"
                        ? `${item.label}: ${item.value}`
                        : `Click to edit ${item.label} (${item.value})`
                    }
                  >
                    <span className="v3t-rail-lbl">{item.label}</span>
                    <span className="v3t-rail-val">{item.value}</span>
                  </button>
                ))}
              </div>
            ))}
          </div>

          {activeTab === "transition" ? (
            <button
              type="button"
              className="v3t-change-btn is-open"
              onClick={() => {
                setActiveTab("ip");
                setEditingInstructions(false);
              }}
            >
              « BACK TO PITCH
            </button>
          ) : (
            <button
              type="button"
              className={`v3t-change-btn ${editingInstructions ? "is-open" : ""}`}
              onClick={() => setEditingInstructions((v) => !v)}
            >
              {editingInstructions ? "« DONE" : "» CHANGE"}
            </button>
          )}
        </aside>

        {/* ---------- COLUMN 2: CENTER STAGE (3 TABS + PITCH OR VISUAL TILES) ---------- */}
        <section className={`v3t-center-stage ${showInstructions ? "is-instr-mode" : ""}`}>
          {/* Persistent 3-Tab Phase Bar across the top of Center Stage */}
          <div className="v3t-stage-tabs" role="tablist" aria-label="Tactical phases">
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === "ip"}
              className={`v3t-stage-tab ${activeTab === "ip" ? "active" : ""}`}
              onClick={() => {
                if (activeTab === "ip" && editingInstructions) {
                  setEditingInstructions(false);
                } else {
                  setActiveTab("ip");
                }
              }}
            >
              <span>In possession</span>
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={activeTab === "oop"}
              className={`v3t-stage-tab ${activeTab === "oop" ? "active" : ""}`}
              onClick={() => {
                if (activeTab === "oop" && editingInstructions) {
                  setEditingInstructions(false);
                } else {
                  setActiveTab("oop");
                }
              }}
            >
              <span>Out of possession</span>
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={activeTab === "transition"}
              className={`v3t-stage-tab ${activeTab === "transition" ? "active" : ""}`}
              onClick={() => {
                setActiveTab("transition");
                setEditingInstructions(false);
              }}
            >
              <span>In transition</span>
            </button>
          </div>

          {showInstructions ? (
            <div className="v3t-instr-stage">
              <TacticsV3Instructions
                key={instrPhase}
                value={tactic.instructions}
                phase={instrPhase}
                compact
                disabled={disabled}
                onChange={onSetInstructions}
                onBackToPitch={() => {
                  setEditingInstructions(false);
                  if (activeTab === "transition") setActiveTab("ip");
                }}
              />
            </div>
          ) : (
            <div className="v3t-pitch-shell">
              {/* Interactive Classic Green Pitch */}
              <div className={`v3t-green-pitch ${showEmptySpots ? "is-dragging-active" : ""}`}>
                <div className="v3t-pitch-mark half" />
                <div className="v3t-pitch-mark circle" />
                <div className="v3t-pitch-mark box-top" />
                <div className="v3t-pitch-mark box-top-small" />
                <div className="v3t-pitch-mark box-bot" />
                <div className="v3t-pitch-mark box-bot-small" />

                {/* Top-left on grass: Inline Formation Selector */}
                <div className="v3t-pitch-overlay-tl">
                  <label className="v3t-form-pill">
                    <span>FORMATION</span>
                    {pitchPhase === "ip" ? (
                      <select
                        value={tactic.formation}
                        disabled={disabled}
                        aria-label="In possession formation"
                        onChange={(e) => {
                          setActiveSavedName(null);
                          onCommit({
                            ...tactic,
                            formation: e.target.value,
                            shape: [],
                            oop_shape: [],
                            lineup: [],
                            bench: [],
                            plans: [],
                            style: null,
                          });
                        }}
                      >
                        {view.formations.map((f) => (
                          <option key={f} value={f}>
                            {f}
                          </option>
                        ))}
                      </select>
                    ) : (
                      <select
                        value={tactic.oop_formation ?? ""}
                        disabled={disabled}
                        aria-label="Out of possession formation"
                        onChange={(e) =>
                          onCommit({
                            ...tactic,
                            oop_formation: e.target.value || null,
                            oop_shape: [],
                            style: null,
                          })
                        }
                      >
                        <option value="">Same ({tactic.formation})</option>
                        {view.formations.map((f) => (
                          <option key={f} value={f}>
                            {f}
                          </option>
                        ))}
                      </select>
                    )}
                  </label>
                </div>

                {/* Top-right on grass: Reset Shape (when custom) & Analysis */}
                <div className="v3t-pitch-overlay-tr">
                  {editable && customShapeActive && (
                    <button
                      type="button"
                      className="v3t-analysis-btn v3t-reset-shape-btn"
                      disabled={disabled}
                      onClick={() =>
                        onCommit(pitchPhase === "ip" ? { ...tactic, shape: [] } : { ...tactic, oop_shape: [] })
                      }
                      title="Reset custom slot positions back to default formation"
                    >
                      ↺ Reset
                    </button>
                  )}
                  <button type="button" className="v3t-analysis-btn" onClick={onOpenAnalysis}>
                    ⊞ Analysis
                  </button>
                </div>

                <svg className="v3t-pitch-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                  <LinkLines
                    slots={slots}
                    links={view.chemistry}
                    partnerships={partnerships}
                    showChemistry={showChem}
                    showPartners={showChem}
                  />
                  {showMoves && (
                    <RoleArrows slots={slots} roles={boardRoles} phase={pitchPhase === "ip" ? "ball" : "def"} />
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
                  const roleId = pitchPhase === "ip" ? pl?.role : oopRoleOf(i);
                  const rEntry = roleEntryOf(roleId);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const duty = dutyBadge(roleId, s.position);
                  const famPair = view.role_familiarity[i];
                  const fam = famPair ? (pitchPhase === "ip" ? famPair[0] : famPair[1]) : 0.8;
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

                {/* Bottom-right on grass: Links & Moves Checkboxes */}
                <div className="v3t-pitch-checks">
                  <label className="v3t-pitch-check" title="Toggle Chemistry & Partnerships lines">
                    <input
                      type="checkbox"
                      checked={showChem}
                      onChange={(e) => setShowChem(e.target.checked)}
                    />
                    <span>Links</span>
                  </label>
                  <label className="v3t-pitch-check" title="Toggle Role Movement arrows">
                    <input
                      type="checkbox"
                      checked={showMoves}
                      onChange={(e) => setShowMoves(e.target.checked)}
                    />
                    <span>Moves</span>
                  </label>
                </div>
              </div>

              <div className="v3t-pitch-hint">
                Drag cards to <strong>swap</strong> or move to <strong>empty spots</strong> · Drag from squad list to assign · Click <strong>role</strong> or <strong>name</strong> to edit
              </div>
            </div>
          )}
        </section>

        {/* ---------- COLUMN 3: RIGHT SQUAD SELECTION LIST (image.png) ---------- */}
        <aside className="v3t-right-squad">
          <div
            className="v3t-squad-scroll"
            ref={squadScrollRef}
            onDragOver={(e) => {
              const el = squadScrollRef.current;
              if (!el) return;
              const rect = el.getBoundingClientRect();
              const edge = 58;
              if (e.clientY - rect.top < edge) {
                el.scrollTop = Math.max(0, el.scrollTop - 18);
              } else if (rect.bottom - e.clientY < edge) {
                el.scrollTop += 18;
              }
            }}
          >
            {editable && !disabled && dragSrc?.kind === "player" && !bench.includes(dragSrc.id) && (
              <div className="v3t-bench-drop-dock">
                <span className="v3t-bench-drop-dock-lbl">Drop to bench:</span>
                {Array.from({ length: BENCH_SIZE }, (_, bi) => {
                  const bp = bench[bi] != null ? byId.get(bench[bi]!) : undefined;
                  const lastName = bp ? bp.name.split(" ").slice(-1)[0] : "Empty";
                  return (
                    <span
                      key={`dock-${bi}`}
                      className={`v3t-bench-drop-pill ${hoverBench === bi ? "is-hover" : ""}`}
                      onDragOver={(e) => {
                        e.preventDefault();
                        if (hoverBench !== bi) setHoverBench(bi);
                      }}
                      onDragLeave={() => {
                        if (hoverBench === bi) setHoverBench(null);
                      }}
                      onDrop={(e) => handleDropOnBench(bi, e)}
                      title={bp ? `Replace ${bp.name} on S${bi + 1}` : `Put on S${bi + 1}`}
                    >
                      S{bi + 1}: {lastName}
                    </span>
                  );
                })}
              </div>
            )}
            <table className="v3t-squad-table">
              <thead>
                <tr>
                  {(
                    [
                      ["pos_role", "POS / ROLE", false],
                      ["ability", "ABILITY", false],
                      ["player", "PLAYER", false],
                      ["position", "POSITION", false],
                      ["con", "CON", true],
                      ["shp", "SHP", true],
                    ] as [TacticsSortKey, string, boolean][]
                  ).map(([colKey, colLabel, centered]) => {
                    const active = sortState?.key === colKey;
                    const ariaSort = active ? (sortState.dir === "asc" ? "ascending" : "descending") : "none";
                    return (
                      <th key={colKey} className={centered ? "center-text" : undefined} aria-sort={ariaSort}>
                        <button
                          type="button"
                          className={`v3t-sort-btn ${centered ? "is-center" : ""} ${active ? "is-active" : ""}`}
                          onClick={() => setSortState((cur) => nextSortState(cur, colKey))}
                          title={`Sort XI, bench, and reserves independently by ${colLabel}`}
                        >
                          <span>{colLabel}</span>
                          <span className="v3t-sort-arrow" aria-hidden="true">
                            {active ? (sortState.dir === "asc" ? "▲" : "▼") : "⇅"}
                          </span>
                        </button>
                      </th>
                    );
                  })}
                </tr>
              </thead>
              <tbody>
                {/* 11 STARTING XI SLOTS */}
                {sortedXiOrder.map((idx) => {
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
                {sortedBenchIndices.map((bi) => {
                  const pid = bench[bi] ?? null;
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const posList = p ? [p.position, ...p.other_positions].join(", ") : "—";
                  const unavail = p ? p.injury_days > 0 || p.suspended > 0 : false;
                  const pickOpen = benchPickSlot === bi;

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
                        <button
                          type="button"
                          className={`v3t-pos-tag tone-sub ${editable && !disabled ? "clickable" : ""}`}
                          disabled={!editable || disabled}
                          onClick={() => {
                            setBenchPickPlayer(null);
                            setBenchPickSlot(pickOpen ? null : bi);
                          }}
                          title="Click to choose or change this substitute"
                        >
                          S{bi + 1}
                        </button>
                      </td>
                      <td className="muted small">{p ? <StarMeter rating={p.ability} size={10} /> : "—"}</td>
                      <td>
                        {pickOpen ? (
                          <select
                            className="v3t-top-select"
                            autoFocus
                            value={pid ?? ""}
                            onBlur={() => setBenchPickSlot(null)}
                            onChange={(e) => {
                              const val = e.target.value;
                              setBenchPickSlot(null);
                              if (val === "") {
                                onSetBench(bi, null);
                              } else {
                                onSetBench(bi, Number(val));
                              }
                            }}
                          >
                            <option value="">— Empty bench slot —</option>
                            {p && <option value={p.id}>{p.name} ({p.position})</option>}
                            {unselectedSquad
                              .filter((u) => u.injury_days === 0 && u.suspended === 0)
                              .map((u) => (
                                <option key={u.id} value={u.id}>
                                  {u.name} ({u.position}, {u.ability})
                                </option>
                              ))}
                          </select>
                        ) : p ? (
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
                            title="Drag onto any pitch slot to put in the starting XI, or click S-badge to change"
                          >
                            <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                            <span className="v3t-sq-name">{p.name}</span>
                          </div>
                        ) : (
                          <button
                            type="button"
                            className="v3t-pick-empty-btn"
                            disabled={!editable || disabled}
                            onClick={() => setBenchPickSlot(bi)}
                          >
                            + Pick sub
                          </button>
                        )}
                      </td>
                      <td className="muted small v3t-pos-str">{posList}</td>
                      <td className="center-text">{p && <ConditionHeart condition={p.condition} />}</td>
                      <td className="center-text">{p && <FreshnessBadge freshness={p.freshness} />}</td>
                    </tr>
                  );
                })}

                {/* UNSELECTED SQUAD */}
                {sortedUnselectedSquad.map((p) => {
                  const posList = [p.position, ...p.other_positions].join(", ");
                  const unavail = p.injury_days > 0 || p.suspended > 0;
                  const picking = benchPickPlayer === p.id;
                  const firstEmptyBench = Array.from({ length: BENCH_SIZE }, (_, i) => i).find((i) => bench[i] == null);
                  return (
                    <tr key={`res-${p.id}`} className={`v3t-sq-row is-res ${unavail ? "is-unavail" : ""}`}>
                      <td className="muted center-text">
                        {editable && !disabled && !unavail ? (
                          <button
                            type="button"
                            className="v3t-sub-quick-btn"
                            onClick={() => {
                              setBenchPickSlot(null);
                              if (firstEmptyBench !== undefined) {
                                onSetBench(firstEmptyBench, p.id);
                              } else {
                                setBenchPickPlayer(picking ? null : p.id);
                              }
                            }}
                            title={
                              firstEmptyBench !== undefined
                                ? `Add ${p.name} to bench (S${firstEmptyBench + 1})`
                                : `Choose a bench slot (S1–S${BENCH_SIZE}) to replace with ${p.name}`
                            }
                          >
                            {picking ? "×" : "+ Sub"}
                          </button>
                        ) : (
                          "-"
                        )}
                      </td>
                      <td className="muted small">
                        <StarMeter rating={p.ability} size={10} />
                      </td>
                      <td colSpan={picking ? 4 : 1}>
                        {picking ? (
                          <div className="v3t-bench-picker-bar">
                            <span className="small muted">Put {p.name.split(" ").slice(-1)[0]} on:</span>
                            {Array.from({ length: BENCH_SIZE }, (_, bi) => {
                              const bp = bench[bi] != null ? byId.get(bench[bi]!) : undefined;
                              return (
                                <button
                                  key={bi}
                                  type="button"
                                  className="v3t-bench-drop-pill"
                                  onClick={() => {
                                    onSetBench(bi, p.id);
                                    setBenchPickPlayer(null);
                                  }}
                                  title={bp ? `Replace ${bp.name}` : `Place on S${bi + 1}`}
                                >
                                  S{bi + 1}{bp ? ` (${bp.name.split(" ").slice(-1)[0]})` : ""}
                                </button>
                              );
                            })}
                          </div>
                        ) : (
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
                            title={unavail ? "Player unavailable" : "Drag onto pitch or top bench dock, or click + Sub"}
                          >
                            <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                            <span className="v3t-sq-name">{p.name}</span>
                          </div>
                        )}
                      </td>
                      {!picking && (
                        <>
                          <td className="muted small v3t-pos-str">{posList}</td>
                          <td className="center-text">
                            <ConditionHeart condition={p.condition} />
                          </td>
                          <td className="center-text">
                            <FreshnessBadge freshness={p.freshness} />
                          </td>
                        </>
                      )}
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
          initialPhase={pitchPhase}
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
