import { useEffect, useMemo, useRef, useState } from "react";
import type {
  Id,
  SquadRow,
} from "../../../types";
import { PITCH_SPOTS, spotLabel } from "../../../ui/pitchSpots";
import type { PitchSpot } from "../../../ui/pitchSpots";
import { useGameNav } from "../../../ui/GameNav";
import { MENTALITIES, mentalityName, roleShort } from "./controls";
import { LinkLines, RoleArrows } from "./BoardLayers";
import { projectSpotToBoardPercent, resolvePitchTokenPositions } from "./pitchLayout";
import TacticsV3Instructions from "./TacticsV3Instructions";
import {
  FreshnessBadge,
  MiniJersey,
  RolePopoverV3,
  StarMeter,
  SwapPlayerPopoverV3,
} from "./TacticsV3Popovers";
import type { TacticsV3ScreenProps } from "./TacticsV3Screen";
import { getTeamWarnings } from "./instructionConflicts";
import {
  nextSortState,
  positionRank,
  sortReserveRows,
  sortTacticsGroup,
  type TacticsSortKey,
  type TacticsSortState,
} from "./squadSort";
import {
  buildV4InstructionControls,
  computeBestLineupAndBench,
  computeV4Duty,
  computeV4ZoneCoverage,
  estimateV4Intensity,
  evaluateSlotSuitability,
  findBestAvailablePlayerForSlot,
  findBestEmptySlotForPlayer,
  getV4StyleProfile,
  intensityTier,
  lineToneForPosition,
  positionGroupForFilter,
  resetPhaseInstructions,
  scorePlayerForSlot,
  type V4Phase,
} from "./tacticsV4Helpers";
import { computeDutyBalance } from "./roleDuties";
import "./tactics-v4.css";
import "./roles-fm.css";

const BENCH_SIZE = 7;

type PopoverState = { slot: number; mode: "role" | "swap" } | null;
type DragSource = { kind: "slot"; index: number } | { kind: "player"; id: Id } | null;
type SquadFilter = "all" | "available" | "DEF" | "MID" | "ATT";

function suggestTacticName(formation: string, style: string | null, mentality: number): string {
  if (style) return `${formation} ${style}`.slice(0, 32);
  const m = mentalityName(mentality);
  return `${formation} ${m}`.slice(0, 32);
}

/** Compact radial condition ring + exact numeric % (replaces opaque binary green heart). */
function ConditionRing({ condition }: { condition: number }) {
  const pct = Math.max(0, Math.min(100, Math.round(condition <= 1 ? condition * 100 : condition)));
  const tone = pct >= 85 ? "good" : pct >= 70 ? "mid" : "low";
  const r = 7;
  const circ = 2 * Math.PI * r;
  const dash = (pct / 100) * circ;
  return (
    <span className={`v4t-con-cell tone-${tone}`} title={`Match Condition: ${pct}%`}>
      <svg width="18" height="18" viewBox="0 0 18 18" className="v4t-con-svg" aria-hidden="true">
        <circle cx="9" cy="9" r={r} fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth="2.2" />
        <circle
          cx="9"
          cy="9"
          r={r}
          fill="none"
          stroke="currentColor"
          strokeWidth="2.2"
          strokeDasharray={`${dash.toFixed(1)} ${circ.toFixed(1)}`}
          strokeLinecap="round"
          transform="rotate(-90 9 9)"
        />
      </svg>
      <span className="v4t-con-pct">{pct}%</span>
    </span>
  );
}

export interface TacticsV4ScreenProps extends TacticsV3ScreenProps {
  nextFixtureLabel?: string | null;
  canUndo?: boolean;
  canRedo?: boolean;
  undoLabel?: string | null;
  redoLabel?: string | null;
  onUndo?: () => void;
  onRedo?: () => void;
}

/**
 * V4 Broadcast Portal Tactics Workstation:
 *   - Neutral dark-slate tactic header strip (untruncated names, calibrated intensity & familiarity, alert summary)
 *   - Left direct inline instructions rail (style profile micro-bars, active-only default with Show all / Reset / Visual Tiles)
 *   - Center tactical pitch (unified single-row phase switcher, live 3x3 Zone Control overlay, suitability arcs & explicit mismatch flags, high-contrast AT/SU/DE duty chips, IP↔OOP morph trails)
 *   - Right context-aware squad panel (owns Quick Pick, Auto Pick, Clear XI, position filters, radial condition %, section dividers, and slot-matching fit sort)
 */
export default function TacticsV4Screen({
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
  nextFixtureLabel,
  canUndo = false,
  canRedo = false,
  undoLabel = null,
  redoLabel = null,
  onUndo,
  onRedo,
}: TacticsV4ScreenProps) {
  const { tactic } = view;
  const [activePhase, setActivePhase] = useState<V4Phase>("ip");
  const [showAllInstructions, setShowAllInstructions] = useState(false);
  const [showVisualTiles, setShowVisualTiles] = useState(false);
  const [showZones, setShowZones] = useState(false);
  const [showLinks, setShowLinks] = useState(true);
  const [showMoves, setShowMoves] = useState(false);

  const [selectedSlot, setSelectedSlot] = useState<number | null>(null);
  const [sortBySlotFit, setSortBySlotFit] = useState(true);
  const [popover, setPopover] = useState<PopoverState>(null);
  const nav = useGameNav();
  const setFocusSlot = nav?.setTacticsFocusSlot;
  const focusedPitchSlot = popover?.slot ?? selectedSlot;
  useEffect(() => {
    setFocusSlot?.(focusedPitchSlot ?? null);
  }, [setFocusSlot, focusedPitchSlot]);
  useEffect(() => () => {
    setFocusSlot?.(null);
  }, [setFocusSlot]);
  const [dragSrc, setDragSrc] = useState<DragSource>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [hoverSpotKey, setHoverSpotKey] = useState<string | null>(null);
  const [hoverBench, setHoverBench] = useState<number | null>(null);
  const [squadFilter, setSquadFilter] = useState<SquadFilter>("all");
  const [sortState, setSortState] = useState<TacticsSortState | null>(null);

  const [savingPrompt, setSavingPrompt] = useState(false);
  const [saveName, setSaveName] = useState("");
  const [activeSavedName, setActiveSavedName] = useState<string | null>(null);
  const [benchPickPlayer, setBenchPickPlayer] = useState<Id | null>(null);
  const [benchPickSlot, setBenchPickSlot] = useState<number | null>(null);
  const [actionCue, setActionCue] = useState<string | null>(null);
  const [flashSlot, setFlashSlot] = useState<number | null>(null);

  const draggingRef = useRef(false);
  const squadScrollRef = useRef<HTMLDivElement | null>(null);
  const pitchLayerRef = useRef<HTMLDivElement | null>(null);
  const [pitchSize, setPitchSize] = useState<{ width: number; height: number }>({ width: 620, height: 580 });
  const cueTimerRef = useRef<number | null>(null);
  const flashTimerRef = useRef<number | null>(null);

  useEffect(() => {
    const el = pitchLayerRef.current;
    if (!el) return;
    const measure = () => {
      const rect = el.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        setPitchSize((prev) =>
          Math.abs(prev.width - rect.width) > 1 || Math.abs(prev.height - rect.height) > 1
            ? { width: rect.width, height: rect.height }
            : prev,
        );
      }
    };
    measure();
    if (typeof ResizeObserver === "undefined") {
      window.addEventListener("resize", measure);
      return () => window.removeEventListener("resize", measure);
    }
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [showVisualTiles]);

  useEffect(() => {
    return () => {
      if (cueTimerRef.current !== null) window.clearTimeout(cueTimerRef.current);
      if (flashTimerRef.current !== null) window.clearTimeout(flashTimerRef.current);
    };
  }, []);

  useEffect(() => {
    if (!editable || (!onUndo && !onRedo)) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey) return;
      const mod = e.ctrlKey || e.metaKey;
      if (!mod) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) {
        return;
      }
      if (document.querySelector(".modal-backdrop")) return;
      const key = e.key.toLowerCase();
      if (key === "z" && !e.shiftKey) {
        if (canUndo && !disabled && onUndo) {
          e.preventDefault();
          onUndo();
        }
      } else if ((key === "z" && e.shiftKey) || (key === "y" && !e.shiftKey)) {
        if (canRedo && !disabled && onRedo) {
          e.preventDefault();
          onRedo();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [editable, disabled, canUndo, canRedo, onUndo, onRedo]);

  const showCue = (msg: string) => {
    setActionCue(msg);
    if (cueTimerRef.current !== null) window.clearTimeout(cueTimerRef.current);
    cueTimerRef.current = window.setTimeout(() => setActionCue(null), 3200);
  };

  const pulseSlot = (slotIdx: number) => {
    setFlashSlot(slotIdx);
    if (flashTimerRef.current !== null) window.clearTimeout(flashTimerRef.current);
    flashTimerRef.current = window.setTimeout(() => setFlashSlot(null), 900);
  };

  const pitchPhase: "ip" | "oop" = activePhase === "oop" ? "oop" : "ip";
  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);
  const slots = pitchPhase === "ip" ? view.slots : view.oop_slots;

  const roleEntryOf = (r: string | null | undefined) =>
    r ? catalogue.roles.find((x) => x.role === r) : undefined;

  const oopRoleOf = (k: number) => {
    const p = tactic.plans[k];
    if (!p) return null;
    if (p.oop_role) return p.oop_role;
    const ip = catalogue.roles.find((r) => r.role === p.role);
    const op = view.oop_slots[k]?.position ?? view.slots[k].position;
    return ip && ip.phase === "both" && ip.positions.includes(op)
      ? p.role
      : (catalogue.defaults.find(([pos]) => pos === op)?.[1] ?? p.role);
  };

  const suggestedName = useMemo(
    () => suggestTacticName(tactic.formation, tactic.style, tactic.instructions.mentality),
    [tactic.formation, tactic.style, tactic.instructions.mentality],
  );

  const intensity = useMemo(() => estimateV4Intensity(tactic.instructions), [tactic.instructions]);
  const intensityInfo = useMemo(() => intensityTier(intensity), [intensity]);
  const familiarityPct = Math.round(view.familiarity <= 1 ? view.familiarity * 100 : view.familiarity);
  const styleProfile = useMemo(() => getV4StyleProfile(tactic.instructions), [tactic.instructions]);

  const fluidityWord =
    tactic.instructions.creative_freedom >= 65
      ? "Very Fluid"
      : tactic.instructions.creative_freedom >= 55
        ? "Fluid"
        : tactic.instructions.creative_freedom <= 35
          ? "Highly Structured"
          : "Structured";

  // Suitability per slot
  const slotSuitabilities = useMemo(() => {
    return slots.map((s, idx) => {
      const pid = lineup[idx] ?? null;
      const p = pid !== null ? byId.get(pid) : undefined;
      const roleId = pitchPhase === "ip" ? tactic.plans[idx]?.role : oopRoleOf(idx);
      const fitEntry = view.fit.find((f) => f.slot === idx);
      return evaluateSlotSuitability(p, s, roleId, view.role_ratings, fitEntry);
    });
  }, [slots, lineup, byId, pitchPhase, tactic.plans, view.fit, view.role_ratings]);

  const mismatchCount = useMemo(
    () => slotSuitabilities.filter((s, idx) => lineup[idx] != null && s.tier === "mismatch").length,
    [slotSuitabilities, lineup],
  );

  const slotExtraHeights = useMemo(
    () => slotSuitabilities.map((s, idx) => (lineup[idx] != null && s.tier === "mismatch" ? 18 : 0)),
    [slotSuitabilities, lineup],
  );

  const resolvedPitch = useMemo(
    () =>
      resolvePitchTokenPositions(slots, {
        width: pitchSize.width,
        height: pitchSize.height,
        extraHeights: slotExtraHeights,
      }),
    [slots, pitchSize.width, pitchSize.height, slotExtraHeights],
  );

  const resolvedIpPitch = useMemo(
    () =>
      pitchPhase === "oop"
        ? resolvePitchTokenPositions(view.slots, {
            width: pitchSize.width,
            height: pitchSize.height,
          })
        : resolvedPitch,
    [pitchPhase, view.slots, pitchSize.width, pitchSize.height, resolvedPitch],
  );

  const avgFitPct = useMemo(() => {
    const filled = slotSuitabilities.filter((_, idx) => lineup[idx] != null);
    if (filled.length === 0) return 0;
    return Math.round(filled.reduce((acc, s) => acc + s.score, 0) / filled.length);
  }, [slotSuitabilities, lineup]);

  const dutyBalance = useMemo(
    () => computeDutyBalance(tactic.plans, view.slots, catalogue, tactic.instructions.mentality),
    [tactic.plans, view.slots, catalogue, tactic.instructions.mentality],
  );

  // Direct inline controls for left rail
  const phaseControls = useMemo(
    () => buildV4InstructionControls(tactic.instructions, activePhase),
    [tactic.instructions, activePhase],
  );
  const activeControlCount = useMemo(
    () => phaseControls.filter((c) => c.active).length,
    [phaseControls],
  );
  const visibleControls = useMemo(() => {
    if (showAllInstructions) return phaseControls;
    return phaseControls.filter((c) => c.active);
  }, [phaseControls, showAllInstructions]);

  const groupedVisibleControls = useMemo(() => {
    const groups: { title: string; items: typeof visibleControls }[] = [];
    for (const ctrl of visibleControls) {
      let g = groups.find((x) => x.title === ctrl.group);
      if (!g) {
        g = { title: ctrl.group, items: [] };
        groups.push(g);
      }
      g.items.push(ctrl);
    }
    return groups;
  }, [visibleControls]);

  // Live 3x3 zone coverage overlay
  const zoneCells = useMemo(
    () =>
      showZones
        ? computeV4ZoneCoverage(slots, lineup, byId, view, tactic.instructions, activePhase)
        : [],
    [showZones, slots, lineup, byId, view, tactic.instructions, activePhase],
  );

  // Squad grouping & filtering
  const pickedSet = useMemo(() => {
    const s = new Set<Id>();
    for (const id of lineup) if (id !== null) s.add(id);
    for (const id of bench) s.add(id);
    return s;
  }, [lineup, bench]);

  const matchesSquadFilter = (p: SquadRow): boolean => {
    if (squadFilter === "all") return true;
    if (squadFilter === "available") return p.injury_days === 0 && p.suspended === 0 && !p.on_leave_until;
    const grp = positionGroupForFilter(p.position);
    if (grp === squadFilter) return true;
    return p.other_positions.some((op) => positionGroupForFilter(op) === squadFilter);
  };

  const unselectedSquad = useMemo(() => {
    return squad
      .filter((p) => !p.loaned_to && !pickedSet.has(p.id))
      .filter(matchesSquadFilter);
  }, [squad, pickedSet, squadFilter]);

  const xiOrder = useMemo(() => {
    return view.slots
      .map((s, idx) => ({ s, idx }))
      .sort((a, b) => b.s.x - a.s.x || a.s.y - b.s.y)
      .map((x) => x.idx);
  }, [view.slots]);

  const sortedXiOrder = useMemo(() => {
    const filtered = xiOrder.filter((idx) => {
      if (squadFilter === "all") return true;
      const pid = lineup[idx];
      if (pid == null) return true;
      const p = byId.get(pid);
      return p ? matchesSquadFilter(p) : true;
    });
    return sortTacticsGroup(
      filtered.map((idx, naturalOrder) => {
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
  }, [xiOrder, view.slots, view.role_ratings, lineup, byId, tactic.plans, sortState, squadFilter]);

  const targetSlotObj = selectedSlot !== null ? slots[selectedSlot] : null;
  const targetRoleId =
    selectedSlot !== null
      ? pitchPhase === "ip"
        ? tactic.plans[selectedSlot]?.role
        : oopRoleOf(selectedSlot)
      : null;

  const sortedBenchIndices = useMemo(() => {
    const base = Array.from({ length: BENCH_SIZE }, (_, bi) => bi).filter((bi) => {
      if (squadFilter === "all") return true;
      const pid = bench[bi] ?? null;
      if (pid == null) return true;
      const p = byId.get(pid);
      return p ? matchesSquadFilter(p) : true;
    });

    if (selectedSlot !== null && sortBySlotFit && targetSlotObj && !sortState) {
      return [...base].sort((a, b) => {
        const pa = bench[a] != null ? byId.get(bench[a]!) : undefined;
        const pb = bench[b] != null ? byId.get(bench[b]!) : undefined;
        if (!pa && !pb) return a - b;
        if (!pa) return 1;
        if (!pb) return -1;
        return (
          scorePlayerForSlot(pb, targetSlotObj, targetRoleId, view.role_ratings) -
          scorePlayerForSlot(pa, targetSlotObj, targetRoleId, view.role_ratings)
        );
      });
    }

    return sortTacticsGroup(
      base.map((bi, naturalOrder) => {
        const pid = bench[bi] ?? null;
        const p = pid !== null ? byId.get(pid) : undefined;
        return {
          item: bi,
          naturalOrder,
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
  }, [bench, byId, sortState, squadFilter, selectedSlot, sortBySlotFit, targetSlotObj, targetRoleId, view.role_ratings]);

  const sortedUnselectedSquad = useMemo(() => {
    if (selectedSlot !== null && sortBySlotFit && targetSlotObj && !sortState) {
      return [...unselectedSquad].sort(
        (a, b) =>
          scorePlayerForSlot(b, targetSlotObj, targetRoleId, view.role_ratings) -
          scorePlayerForSlot(a, targetSlotObj, targetRoleId, view.role_ratings),
      );
    }
    return sortReserveRows(unselectedSquad, sortState);
  }, [unselectedSquad, sortState, selectedSlot, sortBySlotFit, targetSlotObj, targetRoleId, view.role_ratings]);

  // Empty pitch spots shown while dragging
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

  // One-shot global Hungarian Quick Pick (does NOT silently toggle Auto: ON)
  const handleQuickPick = () => {
    if (disabled || !editable) return;
    const plansWithOop = view.slots.map((_, k) => ({
      role: tactic.plans[k]?.role ?? (catalogue.defaults.find(([pos]) => pos === view.slots[k].position)?.[1] ?? "central_defender"),
      oop_role: oopRoleOf(k),
    }));
    const picked = computeBestLineupAndBench(
      view.slots,
      plansWithOop,
      squad,
      view.role_ratings,
      BENCH_SIZE,
      view.fit,
    );
    setSelectedSlot(null);
    onCommit({
      ...tactic,
      auto_select: false,
      lineup: picked.lineup,
      bench: picked.bench,
    });
    showCue("Quick Pick applied — strongest natural XI & balanced bench");
  };

  // Right-click a Pitch Card or Starting XI Row:
  //   - Filled -> empties that slot
  //   - Already Empty -> fills with best available sub or reserve
  const handleRightClickSlot = (slotIdx: number, e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (disabled || !editable) return;

    const slot = view.slots[slotIdx];
    if (!slot) return;
    const spot = spotLabel(slot.x, slot.y, slot.position);
    const currentPid = lineup[slotIdx] ?? null;

    if (currentPid !== null) {
      const currentPlayer = byId.get(currentPid);
      const lastName = currentPlayer ? currentPlayer.name.split(" ").slice(-1)[0] : "player";
      onSetSlot(slotIdx, null);
      pulseSlot(slotIdx);
      showCue(`Cleared ${spot} (${lastName})`);
      return;
    }

    // Bonus #2: Right-click already-empty slot -> auto-fill with best available sub or reserve
    const plansWithOop = view.slots.map((_, k) => ({
      role: tactic.plans[k]?.role ?? (catalogue.defaults.find(([pos]) => pos === view.slots[k].position)?.[1] ?? "central_defender"),
      oop_role: oopRoleOf(k),
    }));
    const best = findBestAvailablePlayerForSlot(
      slotIdx,
      view.slots,
      lineup,
      plansWithOop,
      squad,
      view.role_ratings,
      view.fit,
    );
    if (!best) {
      showCue(`No suitable available player for ${spot}`);
      return;
    }
    const lastName = best.player.name.split(" ").slice(-1)[0];
    onSetSlot(slotIdx, best.player.id);
    pulseSlot(slotIdx);
    showCue(`Filled ${spot} with ${lastName} (${best.suitability.score}%)`);
  };

  // Right-click a Substitute or Reserve (Bonus #1) row -> fills the most suitable empty XI slot
  const handleRightClickCandidate = (player: SquadRow, e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (disabled || !editable) return;

    const lastName = player.name.split(" ").slice(-1)[0];
    if (player.on_leave_until) {
      showCue(`${lastName} is on leave until ${player.on_leave_until}`);
      return;
    }
    if (player.injury_days > 0 || player.suspended > 0 || player.loaned_to) {
      showCue(`${lastName} is unavailable`);
      return;
    }

    const hasAnyEmpty = view.slots.some((_, k) => lineup[k] === null || lineup[k] === undefined);
    if (!hasAnyEmpty) {
      showCue("Starting XI is full — right-click a starter to vacate a slot");
      return;
    }

    const plansWithOop = view.slots.map((_, k) => ({
      role: tactic.plans[k]?.role ?? (catalogue.defaults.find(([pos]) => pos === view.slots[k].position)?.[1] ?? "central_defender"),
      oop_role: oopRoleOf(k),
    }));
    const match = findBestEmptySlotForPlayer(
      player,
      view.slots,
      lineup,
      plansWithOop,
      view.role_ratings,
      view.fit,
    );
    if (!match) {
      showCue(
        player.position === "GK"
          ? `No empty GK slot for ${lastName}`
          : `No empty outfield slot for ${lastName}`,
      );
      return;
    }

    const targetSlot = view.slots[match.slotIndex];
    const spot = spotLabel(targetSlot.x, targetSlot.y, targetSlot.position);
    onSetSlot(match.slotIndex, player.id);
    pulseSlot(match.slotIndex);
    showCue(`Placed ${lastName} into ${spot} (${match.suitability.score}%)`);
  };

  const boardRoles = slots.map((_, k) =>
    roleEntryOf(pitchPhase === "ip" ? tactic.plans[k]?.role : oopRoleOf(k)),
  );
  const partnerships = tactic.instructions.advanced.partnerships ?? [];

  const maxSlots = Math.min(3, catalogue.max_saved || 3);
  const savedSlots = view.saved.slice(0, maxSlots);
  const canAddMoreSlots = editable && savedSlots.length < maxSlots;

  const openSaveDialog = (prefill?: string) => {
    setSaveName(prefill ?? suggestedName);
    setSavingPrompt(true);
  };

  const warns = useMemo(() => getTeamWarnings(tactic.instructions, view), [tactic.instructions, view]);
  const clashes = useMemo(() => view.chemistry.filter((l) => !l.good).length, [view.chemistry]);
  const synergies = useMemo(() => view.chemistry.filter((l) => l.good).length, [view.chemistry]);
  const totalIssues = warns.length + clashes + mismatchCount;

  const filledXiCount = lineup.filter((id) => id !== null).length;

  const instrPhase: "in" | "transition" | "out" =
    activePhase === "transition" ? "transition" : activePhase === "oop" ? "out" : "in";

  const phaseTitle =
    activePhase === "ip"
      ? "In Possession"
      : activePhase === "oop"
        ? "Out of Possession"
        : "In Transition";

  return (
    <div className="v4t-root" data-testid="v4-tactics-workstation">
      {/* ==================== 1. NEUTRAL DARK-SLATE TACTIC HEADER BAR ==================== */}
      <header className="v4t-top-strip">
        <div className="v4t-top-left">
          <label className="v4t-field">
            <span className="v4t-field-lbl">Tactical Style</span>
            <select
              className="v4t-select"
              value={tactic.style ?? ""}
              disabled={disabled}
              aria-label="Tactical Style"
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

          <label className="v4t-field">
            <span className="v4t-field-lbl">Mentality</span>
            <select
              className="v4t-select"
              value={mentalityName(tactic.instructions.mentality)}
              disabled={disabled}
              aria-label="Mentality"
              onChange={(e) => {
                const entry = MENTALITIES.find(([name]) => name === e.target.value);
                if (entry) {
                  onSetInstructions({ ...tactic.instructions, mentality: entry[1] }, true);
                }
              }}
            >
              {MENTALITIES.map(([name]) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>

          <div className="v4t-slots-group" role="group" aria-label="Saved tactic slots">
            {savedSlots.length > 0 ? (
              savedSlots.map((name, idx) => {
                const isActive = activeSavedName === name || (activeSavedName === null && idx === 0);
                return (
                  <div key={name} className={`v4t-slot-chip ${isActive ? "is-active" : ""}`}>
                    <button
                      type="button"
                      className="v4t-slot-btn"
                      disabled={disabled}
                      onClick={() => {
                        setActiveSavedName(name);
                        onLoadSaved(name);
                      }}
                      title={`Load saved tactic "${name}"`}
                    >
                      <span className="v4t-slot-num">{idx + 1}</span>
                      <span className="v4t-slot-name">{name}</span>
                    </button>
                    {editable && onDeleteSaved && (
                      <button
                        type="button"
                        className="v4t-slot-del"
                        disabled={disabled}
                        aria-label={`Delete saved tactic ${name}`}
                        onClick={() => {
                          if (activeSavedName === name) setActiveSavedName(null);
                          onDeleteSaved(name);
                        }}
                      >
                        ×
                      </button>
                    )}
                  </div>
                );
              })
            ) : (
              <div className="v4t-slot-chip is-active is-static">
                <span className="v4t-slot-num">1</span>
                <span className="v4t-slot-name">{suggestedName}</span>
              </div>
            )}

            {canAddMoreSlots && (
              <button
                type="button"
                className="v4t-btn-subtle"
                disabled={disabled}
                onClick={() => openSaveDialog(suggestedName)}
                title="Save as additional tactic slot"
              >
                + Slot {savedSlots.length + 1}
              </button>
            )}

            {editable && (
              <button
                type="button"
                className="v4t-btn-subtle"
                disabled={disabled}
                onClick={() => openSaveDialog(activeSavedName ?? suggestedName)}
                title="Save current tactic"
              >
                Save
              </button>
            )}

            {editable && (onUndo || onRedo) && (
              <div className="v4t-history-group" role="group" aria-label="Tactics edit history">
                <button
                  type="button"
                  className="v4t-history-btn"
                  data-testid="v4t-undo-btn"
                  disabled={disabled || !canUndo}
                  onClick={() => {
                    if (!canUndo || !onUndo) return;
                    const label = undoLabel;
                    onUndo();
                    showCue(label ? `Undid: ${label}` : "Undid last change");
                  }}
                  aria-label={undoLabel ? `Undo: ${undoLabel}` : "Undo"}
                  title={undoLabel ? `Undo: ${undoLabel} (Ctrl+Z)` : "Nothing to undo (Ctrl+Z)"}
                >
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <path d="M9 14L4 9l5-5" />
                    <path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
                  </svg>
                  <span>Undo</span>
                </button>
                <button
                  type="button"
                  className="v4t-history-btn"
                  data-testid="v4t-redo-btn"
                  disabled={disabled || !canRedo}
                  onClick={() => {
                    if (!canRedo || !onRedo) return;
                    const label = redoLabel;
                    onRedo();
                    showCue(label ? `Redid: ${label}` : "Redid change");
                  }}
                  aria-label={redoLabel ? `Redo: ${redoLabel}` : "Redo"}
                  title={redoLabel ? `Redo: ${redoLabel} (Ctrl+Shift+Z)` : "Nothing to redo (Ctrl+Shift+Z)"}
                >
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <path d="M15 14l5-5-5-5" />
                    <path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13" />
                  </svg>
                  <span>Redo</span>
                </button>
              </div>
            )}
          </div>
        </div>

        <div className="v4t-top-right">
          {nextFixtureLabel && (
            <div className="v4t-next-match" title="Upcoming match">
              <span className="v4t-meta-lbl">Next</span>
              <strong>{nextFixtureLabel}</strong>
            </div>
          )}

          <div className="v4t-meter" title={`Tactical Familiarity: ${familiarityPct}%`}>
            <div className="v4t-meter-head">
              <span>Familiarity</span>
              <strong>{familiarityPct}%</strong>
            </div>
            <div className="v4t-meter-track">
              <i className="v4t-meter-fill is-fam" style={{ width: `${familiarityPct}%` }} />
            </div>
          </div>

          <div className="v4t-meter" title={`Physical Intensity: ${intensity}% (${intensityInfo.label})`}>
            <div className="v4t-meter-head">
              <span>Intensity</span>
              <strong className={`tone-${intensityInfo.tone}`}>{intensity}%</strong>
            </div>
            <div className="v4t-meter-track">
              <i className={`v4t-meter-fill is-int-${intensityInfo.tone}`} style={{ width: `${intensity}%` }} />
            </div>
          </div>

          <button
            type="button"
            data-testid="v4t-status-btn"
            className={`v4t-status-btn ${totalIssues > 0 ? "has-warn" : "is-ok"}`}
            onClick={onOpenAnalysis}
            title={
              totalIssues > 0
                ? `${mismatchCount} role mismatches, ${warns.length} instruction alerts, ${clashes} clashes. Click for Analysis.`
                : `${synergies} tactical synergies active. Click for Analysis.`
            }
          >
            {mismatchCount > 0 ? (
              <>
                <span aria-hidden="true">⚠</span>
                <span>{mismatchCount} out of role</span>
              </>
            ) : totalIssues > 0 ? (
              <>
                <span aria-hidden="true">⚠</span>
                <span>{totalIssues} {totalIssues === 1 ? "alert" : "alerts"}</span>
              </>
            ) : (
              <>
                <span aria-hidden="true">✓</span>
                <span>{synergies > 0 ? `${synergies} ${synergies === 1 ? "synergy" : "synergies"}` : "Balanced"}</span>
              </>
            )}
          </button>
        </div>
      </header>

      {savingPrompt && (
        <form
          className="v4t-save-bar"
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
          <span className="v4t-save-lbl">Save tactic preset:</span>
          <input
            value={saveName}
            maxLength={28}
            placeholder={suggestedName}
            aria-label="Tactic preset name"
            onChange={(e) => setSaveName(e.target.value)}
            onFocus={(e) => e.currentTarget.select()}
            onKeyDown={(e) => {
              if (e.key === "Escape") setSavingPrompt(false);
            }}
            autoFocus
          />
          <button type="submit" className="v4t-btn-accent" disabled={disabled || !saveName.trim()}>
            Save Slot
          </button>
          <button type="button" className="v4t-btn-subtle" onClick={() => setSavingPrompt(false)}>
            Cancel
          </button>
        </form>
      )}

      {/* ==================== 2. THREE-COLUMN TACTICAL WORKSTATION ==================== */}
      <div className="v4t-grid">
        {/* ---------- COLUMN 1: DIRECT INLINE INSTRUCTIONS RAIL ---------- */}
        <aside className="v4t-rail" aria-label="Team Instructions">
          <div className="v4t-profile-box">
            <div className="v4t-profile-head">
              <span>Style Fingerprint</span>
              <span className="v4t-profile-fluid">{fluidityWord}</span>
            </div>
            <div className="v4t-profile-bars">
              {styleProfile.map((m) => (
                <div key={m.key} className="v4t-profile-row">
                  <span className="v4t-profile-lbl">{m.label}</span>
                  <div className="v4t-profile-track">
                    <i style={{ width: `${m.value}%` }} />
                  </div>
                  <span className="v4t-profile-val">{m.value}</span>
                </div>
              ))}
            </div>
          </div>

          <div className="v4t-rail-header">
            <div className="v4t-rail-title-row">
              <h3>{phaseTitle}</h3>
              <span className="v4t-rail-count">
                {activeControlCount} active
              </span>
            </div>
            <div className="v4t-rail-actions-row">
              <button
                type="button"
                className={`v4t-rail-btn ${showAllInstructions ? "is-on" : ""}`}
                onClick={() => setShowAllInstructions((v) => !v)}
              >
                {showAllInstructions ? "Active only" : `Show all (${phaseControls.length})`}
              </button>
              <button
                type="button"
                className="v4t-rail-btn"
                disabled={disabled || activeControlCount === 0}
                onClick={() => onSetInstructions(resetPhaseInstructions(tactic.instructions, activePhase), true)}
                title={`Reset ${phaseTitle} instructions to balanced`}
              >
                Reset
              </button>
              <button
                type="button"
                className={`v4t-rail-btn ${showVisualTiles ? "is-on" : ""}`}
                onClick={() => setShowVisualTiles((v) => !v)}
                title="Open full visual tile instruction editor"
              >
                {showVisualTiles ? "Pitch" : "Tiles"}
              </button>
            </div>
          </div>

          <div className="v4t-rail-scroll">
            {groupedVisibleControls.length === 0 ? (
              <div className="v4t-rail-empty">
                <p>All {phaseTitle.toLowerCase()} instructions are currently balanced.</p>
                <button
                  type="button"
                  className="v4t-btn-subtle"
                  onClick={() => setShowAllInstructions(true)}
                >
                  Show all {phaseControls.length} controls
                </button>
              </div>
            ) : (
              groupedVisibleControls.map((group) => (
                <div key={group.title} className="v4t-rail-group">
                  <div className="v4t-rail-group-title">{group.title}</div>
                  {group.items.map((ctrl) => (
                    <div
                      key={ctrl.id}
                      className={`v4t-instr-card ${ctrl.active ? "is-active" : ""}`}
                    >
                      <div className="v4t-instr-top">
                        <span className="v4t-instr-label">{ctrl.label}</span>
                        {ctrl.kind === "step" && (
                          <strong className="v4t-instr-val">
                            {ctrl.stepLabels[ctrl.stepIndex]}
                          </strong>
                        )}
                      </div>

                      {ctrl.kind === "step" ? (
                        <div className="v4t-step-bar" role="group" aria-label={ctrl.label}>
                          {ctrl.stepLabels.map((lbl, sIdx) => {
                            const filled = sIdx <= ctrl.stepIndex;
                            const isCurrent = sIdx === ctrl.stepIndex;
                            return (
                              <button
                                key={lbl}
                                type="button"
                                disabled={disabled}
                                className={`v4t-step-seg ${filled ? "is-filled" : ""} ${isCurrent ? "is-current" : ""}`}
                                aria-label={`${ctrl.label}: ${lbl}`}
                                aria-pressed={isCurrent}
                                title={lbl}
                                onClick={() =>
                                  onSetInstructions(ctrl.applyStep(sIdx, tactic.instructions), true)
                                }
                              />
                            );
                          })}
                        </div>
                      ) : (
                        <div className="v4t-choice-row" role="group" aria-label={ctrl.label}>
                          {ctrl.options.map((opt) => {
                            const isSel = ctrl.value === opt.value;
                            return (
                              <button
                                key={opt.value}
                                type="button"
                                disabled={disabled}
                                aria-pressed={isSel}
                                className={`v4t-choice-btn ${isSel ? "is-selected" : ""}`}
                                onClick={() =>
                                  onSetInstructions(ctrl.applyChoice(opt.value, tactic.instructions), true)
                                }
                              >
                                {opt.label}
                              </button>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              ))
            )}
          </div>
        </aside>

        {/* ---------- COLUMN 2: TACTICAL PITCH STAGE ---------- */}
        <section className="v4t-pitch-stage" aria-label="Tactical Pitch">
          {/* Unified Single-Row Toolbar */}
          <div className="v4t-pitch-toolbar">
            <div className="v4t-phase-tabs" role="tablist" aria-label="Tactical Phase">
              {(
                [
                  ["ip", "In Possession"],
                  ["oop", "Out of Possession"],
                  ["transition", "In Transition"],
                ] as [V4Phase, string][]
              ).map(([pKey, pLabel]) => (
                <button
                  key={pKey}
                  type="button"
                  role="tab"
                  aria-selected={activePhase === pKey}
                  className={`v4t-phase-tab ${activePhase === pKey ? "is-active" : ""}`}
                  onClick={() => {
                    setActivePhase(pKey);
                    if (showVisualTiles && pKey !== "transition") setShowVisualTiles(false);
                  }}
                >
                  {pLabel}
                </button>
              ))}
            </div>

            <div className="v4t-pitch-tools">
              <label className="v4t-form-wrap">
                <span className="v4t-sr-only">Formation</span>
                {pitchPhase === "ip" ? (
                  <select
                    className="v4t-form-select"
                    value={tactic.formation}
                    disabled={disabled}
                    aria-label="In possession formation"
                    onChange={(e) => {
                      setActiveSavedName(null);
                      setSelectedSlot(null);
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
                    className="v4t-form-select"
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
                    <option value="">OOP: {tactic.formation}</option>
                    {view.formations.map((f) => (
                      <option key={f} value={f}>
                        OOP: {f}
                      </option>
                    ))}
                  </select>
                )}
              </label>

              <button
                type="button"
                className={`v4t-tool-btn ${showZones ? "is-on" : ""}`}
                aria-pressed={showZones}
                onClick={() => setShowZones((v) => !v)}
                title="Toggle live 3x3 tactical zone control overlay"
              >
                Zones
              </button>
              <button
                type="button"
                className={`v4t-tool-btn ${showLinks ? "is-on" : ""}`}
                aria-pressed={showLinks}
                onClick={() => setShowLinks((v) => !v)}
                title="Toggle chemistry and partnership links"
              >
                Links
              </button>
              <button
                type="button"
                className={`v4t-tool-btn ${showMoves ? "is-on" : ""}`}
                aria-pressed={showMoves}
                onClick={() => setShowMoves((v) => !v)}
                title="Toggle role movement arrows"
              >
                Moves
              </button>
              {editable && customShapeActive && (
                <button
                  type="button"
                  className="v4t-tool-btn"
                  disabled={disabled}
                  onClick={() =>
                    onCommit(pitchPhase === "ip" ? { ...tactic, shape: [] } : { ...tactic, oop_shape: [] })
                  }
                  title="Reset custom slot coordinates"
                >
                  Reset
                </button>
              )}
              <button
                type="button"
                className="v4t-tool-btn"
                onClick={onOpenAnalysis}
                title="Open full tactical analysis"
              >
                Analysis
              </button>
            </div>
          </div>

          {showVisualTiles ? (
            <div className="v4t-tiles-stage">
              <TacticsV3Instructions
                key={instrPhase}
                value={tactic.instructions}
                phase={instrPhase}
                compact
                disabled={disabled}
                onChange={onSetInstructions}
                onBackToPitch={() => setShowVisualTiles(false)}
              />
            </div>
          ) : (
            <div className="v4t-pitch-frame">
              <div
                className={`v4t-pitch ${showEmptySpots ? "is-dragging" : ""} ${pitchPhase === "oop" ? "is-oop" : ""}`}
                data-testid="v4-tactics-pitch"
                onClick={(e) => {
                  if (e.target === e.currentTarget) setSelectedSlot(null);
                }}
              >
                {/* Chalk markings */}
                <div className="v4t-mark half" />
                <div className="v4t-mark circle" />
                <div className="v4t-mark spot-center" />
                <div className="v4t-mark box-top" />
                <div className="v4t-mark box-top-small" />
                <div className="v4t-mark box-bot" />
                <div className="v4t-mark box-bot-small" />

                {/* Live 3x3 Tactical Zone Coverage Overlay */}
                {showZones && (
                  <div className="v4t-zones-grid" aria-label="Tactical zone control overlay">
                    {zoneCells.map((cell) => (
                      <div key={cell.id} className={`v4t-zone-cell tier-${cell.tier}`}>
                        <span className="v4t-zone-lbl">{cell.label}</span>
                        <span className="v4t-zone-score">
                          {cell.score}
                          {cell.tier === "exposed" ? " !" : ""}
                        </span>
                      </div>
                    ))}
                  </div>
                )}

                <div
                  ref={pitchLayerRef}
                  className="v4t-pitch-layer"
                  style={{ ["--v4t-token-scale" as string]: resolvedPitch.tokenScale }}
                >
                {/* SVG Chemistry, Partnerships, Role Arrows & IP↔OOP Morph Trails */}
                <svg className="v4t-pitch-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                  {pitchPhase === "oop" &&
                    slots.map((_, idx) => {
                      const from = resolvedIpPitch.positions[idx];
                      const to = resolvedPitch.positions[idx];
                      if (!from || !to) return null;
                      const dist = Math.hypot(to.left - from.left, to.top - from.top);
                      if (dist < 2.2) return null;
                      return (
                        <g key={`morph-${idx}`} opacity="0.62">
                          <line
                            x1={from.left}
                            y1={from.top}
                            x2={to.left}
                            y2={to.top}
                            stroke="#38bdf8"
                            strokeWidth="0.65"
                            strokeDasharray="1.8 1.5"
                          />
                          <circle cx={from.left} cy={from.top} r="1.15" fill="rgba(56, 189, 248, 0.55)" />
                        </g>
                      );
                    })}
                  <LinkLines
                    slots={slots}
                    links={view.chemistry}
                    partnerships={partnerships}
                    showChemistry={showLinks}
                    showPartners={showLinks}
                    positions={resolvedPitch.positions}
                  />
                  {showMoves && (
                    <RoleArrows
                      slots={slots}
                      roles={boardRoles}
                      phase={pitchPhase === "ip" ? "ball" : "def"}
                      selected={selectedSlot ?? undefined}
                      positions={resolvedPitch.positions}
                    />
                  )}
                </svg>

                {/* Drag-only Empty Pitch Spots */}
                {showEmptySpots &&
                  emptySpots.map((spot) => {
                    const spotPos = projectSpotToBoardPercent(spot, slots, {
                      width: pitchSize.width,
                      height: pitchSize.height,
                    });
                    const isHover = hoverSpotKey === spot.key;
                    return (
                      <div
                        key={spot.key}
                        className={`v4t-empty-spot ${isHover ? "is-hover" : ""}`}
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
                        <span className="v4t-empty-plus" aria-hidden="true">+</span>
                        <span className="v4t-empty-lbl">{spot.label}</span>
                      </div>
                    );
                  })}

                {/* 11 Player Cards */}
                {slots.map((s, i) => {
                  const pos = resolvedPitch.positions[i] ?? { left: 50, top: 50 };
                  const pid = lineup[i] ?? null;
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const pl = tactic.plans[i];
                  const roleId = pitchPhase === "ip" ? pl?.role : oopRoleOf(i);
                  const rEntry = roleEntryOf(roleId);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const duty = computeV4Duty(roleId, s.position, {
                    plan: pl,
                    phase: pitchPhase,
                    roleEntry: rEntry,
                    mentality: tactic.instructions.mentality,
                  });
                  const suit = slotSuitabilities[i];
                  const isMismatch = !!p && suit.tier === "mismatch";
                  const isSelected = selectedSlot === i;
                  const isDropTarget = hoverSlot === i;
                  const isDraggingMe = dragSrc?.kind === "slot" && dragSrc.index === i;
                  const shortName = p ? p.name.split(" ").slice(-1)[0] : "Empty";
                  const canDrag = editable && !disabled;

                  return (
                    <div
                      key={i}
                      data-testid={`v4t-pitch-slot-${i}`}
                      className={`v4t-token ${canDrag ? "can-drag" : ""} ${!p ? "is-empty" : ""} ${
                        isMismatch ? "is-mismatch" : ""
                      } ${isSelected ? "is-selected" : ""} ${isDropTarget ? "is-drop-target" : ""} ${
                        isDraggingMe ? "is-dragging" : ""
                      } ${flashSlot === i ? "is-flashed" : ""}`}
                      style={{ left: `${pos.left}%`, top: `${pos.top}%` }}
                      draggable={canDrag}
                      onClick={() => {
                        if (draggingRef.current) return;
                        setSelectedSlot((cur) => (cur === i ? null : i));
                      }}
                      onContextMenu={(e) => handleRightClickSlot(i, e)}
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
                        p
                          ? `${p.name} (${p.position}) · ${rEntry?.name ?? rCode} · Fit ${suit.score}% (${suit.label})${p.on_leave_until ? ` · On leave until ${p.on_leave_until}` : ""} · Right-click to clear`
                          : `Empty ${spotLabel(s.x, s.y, s.position)} slot — right-click to auto-fill, or drop/click to pick`
                      }
                    >
                      <div className="v4t-jersey-wrap">
                        <MiniJersey gk={s.position === "GK"} number={p?.number ?? i + 1} empty={!p} kit={kit} size={38} />
                        {p && (
                          <span
                            className={`v4t-fit-badge tier-${suit.tier}`}
                            title={suit.reason}
                          >
                            {suit.score}%{isMismatch ? " !" : ""}
                          </span>
                        )}
                      </div>

                      {p?.on_leave_until && (
                        <span className="v4t-leave-tag" title={`On leave until ${p.on_leave_until}`}>
                          On leave
                        </span>
                      )}

                      {isMismatch && (
                        <span className="v4t-mismatch-tag" title={suit.reason}>
                          Out of role
                        </span>
                      )}

                      <div className="v4t-card-plate">
                        <button
                          type="button"
                          className="v4t-role-btn"
                          aria-label={
                            duty.showBadge
                              ? `${shortName} role ${rCode} ${duty.full}`
                              : `${shortName} role ${rCode}`
                          }
                          title={
                            duty.showBadge
                              ? `${rEntry?.name ?? rCode} — ${duty.full}`
                              : (rEntry?.name ?? rCode)
                          }
                          onClick={(e) => {
                            e.stopPropagation();
                            if (draggingRef.current) return;
                            setSelectedSlot(i);
                            setPopover({ slot: i, mode: "role" });
                          }}
                        >
                          <span className="v4t-role-code">{rCode}</span>
                          {duty.showBadge && (
                            <span className={`v4t-duty-chip d-${duty.tone}`}>{duty.code}</span>
                          )}
                        </button>

                        <button
                          type="button"
                          className="v4t-name-btn"
                          aria-label={p ? `Swap ${p.name}` : `Pick player for ${spotLabel(s.x, s.y, s.position)}`}
                          onClick={(e) => {
                            e.stopPropagation();
                            if (draggingRef.current) return;
                            setSelectedSlot(i);
                            setPopover({ slot: i, mode: "swap" });
                          }}
                        >
                          <span className="v4t-name-txt">{shortName}</span>
                          <span className="v4t-caret" aria-hidden="true">▾</span>
                        </button>
                      </div>
                    </div>
                  );
                })}
                </div>
              </div>

              <div className="v4t-pitch-footer">
                <div className="v4t-pitch-stats">
                  <span>
                    Fluidity <strong>{fluidityWord}</strong>
                  </span>
                  <span className="v4t-dot" aria-hidden="true">·</span>
                  <span>
                    Avg Role Fit <strong>{avgFitPct}%</strong>
                  </span>
                  <span className="v4t-dot" aria-hidden="true">·</span>
                  <span
                    className={`v4t-duty-balance tone-${dutyBalance.tone}`}
                    data-testid="v4t-duty-balance"
                    title={`In-Possession Outfield Duty Split: ${dutyBalance.defend} Defend, ${dutyBalance.support} Support, ${dutyBalance.attack} Attack${dutyBalance.automatic > 0 ? ` (${dutyBalance.automatic} Automatic)` : ""}`}
                  >
                    Duties{" "}
                    <strong>
                      {dutyBalance.defend}D · {dutyBalance.support}S · {dutyBalance.attack}A
                    </strong>{" "}
                    <em className="v4t-duty-bal-tag">{dutyBalance.label}</em>
                  </span>
                  {activePhase === "transition" && (
                    <>
                      <span className="v4t-dot" aria-hidden="true">·</span>
                      <span className="v4t-trans-note">
                        Win: <strong>{tactic.instructions.on_win.replace(/_/g, " ")}</strong> · Loss:{" "}
                        <strong>{tactic.instructions.on_loss.replace(/_/g, " ")}</strong>
                      </span>
                    </>
                  )}
                </div>
                <span className="v4t-pitch-hint">
                  Right-click starter to clear · Right-click sub, reserve or empty slot to fill · Drag to swap
                </span>
              </div>
            </div>
          )}
        </section>

        {/* ---------- COLUMN 3: CONTEXT-AWARE SQUAD PANEL ---------- */}
        <aside className="v4t-squad-panel" aria-label="Squad Selection">
          <div className="v4t-squad-header">
            <div className="v4t-squad-head-top">
              <div className="v4t-squad-title-wrap">
                <h3>Squad Selection</h3>
                <span className="v4t-xi-count" data-testid="v4t-xi-count">{filledXiCount}/11 XI</span>
              </div>
              <div className="v4t-squad-actions">
                <label
                  data-testid="v4t-auto-pick"
                  className={`v4t-sq-check ${tactic.auto_select ? "is-on" : ""} ${disabled ? "is-disabled" : ""}`}
                  title="Automatically pick the strongest fit eleven before each match"
                >
                  <input
                    type="checkbox"
                    checked={tactic.auto_select}
                    disabled={disabled}
                    onChange={(e) =>
                      onCommit({
                        ...tactic,
                        auto_select: e.target.checked,
                        lineup: view.lineup,
                        bench: view.bench,
                      })
                    }
                  />
                  <span>Auto-pick</span>
                </label>
                <button
                  type="button"
                  data-testid="v4t-quick-pick"
                  className="v4t-sq-act is-primary"
                  disabled={disabled}
                  onClick={handleQuickPick}
                  title="One-shot pick of the strongest natural XI & balanced bench"
                >
                  Quick Pick
                </button>
                <button
                  type="button"
                  className="v4t-sq-act"
                  disabled={disabled}
                  onClick={() => {
                    onCommit({
                      ...tactic,
                      auto_select: false,
                      lineup: view.slots.map(() => null),
                      bench: [],
                    });
                    showCue("Cleared Starting XI & bench");
                  }}
                  title="Clear all starting slots"
                >
                  Clear XI
                </button>
              </div>
            </div>

            <div className="v4t-squad-filter-row" role="group" aria-label="Filter squad">
              {(
                [
                  ["all", "All"],
                  ["available", "Avail"],
                  ["DEF", "DEF"],
                  ["MID", "MID"],
                  ["ATT", "ATT"],
                ] as [SquadFilter, string][]
              ).map(([fk, fl]) => (
                <button
                  key={fk}
                  type="button"
                  className={`v4t-filter-btn ${squadFilter === fk ? "is-active" : ""}`}
                  onClick={() => setSquadFilter(fk)}
                >
                  {fl}
                </button>
              ))}
            </div>

            {selectedSlot !== null && targetSlotObj && (
              <div className="v4t-match-banner" role="status">
                <div className="v4t-match-copy">
                  <span>Matching for</span>
                  <strong>
                    {spotLabel(targetSlotObj.x, targetSlotObj.y, targetSlotObj.position)}
                    {targetRoleId ? ` · ${roleShort(roleEntryOf(targetRoleId)?.name ?? targetRoleId)}` : ""}
                  </strong>
                </div>
                <div className="v4t-match-btns">
                  <button
                    type="button"
                    className={`v4t-rail-btn ${sortBySlotFit ? "is-on" : ""}`}
                    onClick={() => {
                      setSortState(null);
                      setSortBySlotFit((v) => !v);
                    }}
                  >
                    Sort by fit
                  </button>
                  <button
                    type="button"
                    className="v4t-rail-btn"
                    aria-label="Clear slot selection"
                    onClick={() => setSelectedSlot(null)}
                  >
                    ×
                  </button>
                </div>
              </div>
            )}
            {actionCue && (
              <div className="v4t-action-cue" role="status" data-testid="v4t-action-cue">
                <span>{actionCue}</span>
              </div>
            )}
          </div>

          <div
            className="v4t-squad-scroll"
            ref={squadScrollRef}
            onDragOver={(e) => {
              const el = squadScrollRef.current;
              if (!el) return;
              const rect = el.getBoundingClientRect();
              const edge = 56;
              if (e.clientY - rect.top < edge) el.scrollTop = Math.max(0, el.scrollTop - 18);
              else if (rect.bottom - e.clientY < edge) el.scrollTop += 18;
            }}
          >
            {editable && !disabled && dragSrc?.kind === "player" && !bench.includes(dragSrc.id) && (
              <div className="v4t-bench-dock">
                <span className="v4t-bench-dock-lbl">Drop to bench:</span>
                {Array.from({ length: BENCH_SIZE }, (_, bi) => {
                  const bp = bench[bi] != null ? byId.get(bench[bi]!) : undefined;
                  const lastName = bp ? bp.name.split(" ").slice(-1)[0] : "Empty";
                  return (
                    <span
                      key={`dock-${bi}`}
                      className={`v4t-bench-pill ${hoverBench === bi ? "is-hover" : ""}`}
                      onDragOver={(e) => {
                        e.preventDefault();
                        if (hoverBench !== bi) setHoverBench(bi);
                      }}
                      onDragLeave={() => {
                        if (hoverBench === bi) setHoverBench(null);
                      }}
                      onDrop={(e) => handleDropOnBench(bi, e)}
                    >
                      S{bi + 1}: {lastName}
                    </span>
                  );
                })}
              </div>
            )}

            <table className="v4t-table">
              <colgroup>
                <col style={{ width: "76px" }} />
                <col style={{ width: "38px" }} />
                <col />
                <col style={{ width: "54px" }} />
                <col style={{ width: "52px" }} />
                <col style={{ width: "32px" }} />
              </colgroup>
              <thead>
                <tr>
                  {(
                    [
                      ["pos_role", "Pos / Role", false],
                      [null, "Fit", true],
                      ["player", "Player", false],
                      ["ability", "Ability", false],
                      ["con", "Con", true],
                      ["shp", "Shp", true],
                    ] as [TacticsSortKey | null, string, boolean][]
                  ).map(([colKey, colLabel, centered]) => {
                    if (!colKey) {
                      return (
                        <th key={colLabel} className="is-center">
                          <span>{colLabel}</span>
                        </th>
                      );
                    }
                    const active = sortState?.key === colKey;
                    const ariaSort = active ? (sortState.dir === "asc" ? "ascending" : "descending") : "none";
                    return (
                      <th key={colKey} className={centered ? "is-center" : undefined} aria-sort={ariaSort}>
                        <button
                          type="button"
                          className={`v4t-sort-btn ${centered ? "is-center" : ""} ${active ? "is-active" : ""}`}
                          onClick={() => setSortState((cur) => nextSortState(cur, colKey))}
                        >
                          <span>{colLabel}</span>
                          <span className="v4t-sort-arrow" aria-hidden="true">
                            {active ? (sortState.dir === "asc" ? "▲" : "▼") : "⇅"}
                          </span>
                        </button>
                      </th>
                    );
                  })}
                </tr>
              </thead>

              <tbody>
                {/* SECTION 1: STARTING XI */}
                <tr className="v4t-sec-row">
                  <td colSpan={6}>
                    <div className="v4t-sec-inner">
                      <span>Starting XI</span>
                      <span>{filledXiCount} / 11</span>
                    </div>
                  </td>
                </tr>

                {sortedXiOrder.map((idx) => {
                  const s = view.slots[idx];
                  const pid = lineup[idx] ?? null;
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const pl = tactic.plans[idx];
                  const roleId = pitchPhase === "ip" ? pl?.role : oopRoleOf(idx);
                  const rEntry = roleEntryOf(roleId);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const duty = computeV4Duty(roleId, s.position, {
                    plan: pl,
                    phase: pitchPhase,
                    roleEntry: rEntry,
                    mentality: tactic.instructions.mentality,
                  });
                  const suit = slotSuitabilities[idx];
                  const isMismatch = !!p && suit.tier === "mismatch";
                  const rRating = p && roleId ? view.role_ratings[p.id]?.[roleId] : p?.ability;
                  const spotCode = spotLabel(s.x, s.y, s.position);
                  const posList = p ? [p.position, ...p.other_positions].join(", ") : "—";
                  const unavail = p ? p.injury_days > 0 || p.suspended > 0 || Boolean(p.on_leave_until) : false;
                  const isSel = selectedSlot === idx;

                  return (
                    <tr
                      key={`xi-${idx}`}
                      data-testid={`v4t-xi-row-${idx}`}
                      className={`v4t-row is-xi ${!p ? "is-empty" : ""} ${isMismatch ? "is-mismatch" : ""} ${
                        isSel ? "is-selected" : ""
                      } ${unavail ? "is-unavail" : ""} ${hoverSlot === idx ? "is-drop-target" : ""} ${
                        flashSlot === idx ? "is-flashed" : ""
                      }`}
                      onClick={() => {
                        if (selectedSlot !== null && selectedSlot !== idx && editable && !disabled) {
                          onSwapSlots(selectedSlot, idx);
                          setSelectedSlot(null);
                        } else {
                          setSelectedSlot(isSel ? null : idx);
                        }
                      }}
                      onContextMenu={(e) => handleRightClickSlot(idx, e)}
                      title={
                        p
                          ? `${p.name}${p.on_leave_until ? ` · On leave until ${p.on_leave_until}` : ""} · Right-click to clear ${spotCode}`
                          : `Empty ${spotCode} · Right-click to auto-fill with best available player`
                      }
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
                        <div className="v4t-pos-cell">
                          <span className={`v4t-pos-tag tone-${lineToneForPosition(s.position)}`}>
                            {spotCode}
                          </span>
                          <button
                            type="button"
                            className="v4t-sq-role-btn"
                            onClick={(e) => {
                              e.stopPropagation();
                              setSelectedSlot(idx);
                              setPopover({ slot: idx, mode: "role" });
                            }}
                          >
                            <strong>{rCode}</strong>
                            {duty.showBadge && (
                              <small className={`d-${duty.tone}`} title={duty.full}>
                                {duty.code}
                              </small>
                            )}
                          </button>
                        </div>
                      </td>
                      <td className="is-center">
                        {p ? (
                          <span className={`v4t-fit-num tier-${suit.tier}`} title={suit.reason}>
                            {suit.score}%{isMismatch ? "!" : ""}
                          </span>
                        ) : (
                          <span className="v4t-muted">—</span>
                        )}
                      </td>
                      <td>
                        {p ? (
                          <div
                            className="v4t-player-cell"
                            draggable={editable && !disabled}
                            onDragStart={(e) => {
                              setDragSrc({ kind: "slot", index: idx });
                              e.dataTransfer.setData("text/fsw-player", String(p.id));
                              e.dataTransfer.setData("text/fsw-pitch-slot", String(idx));
                              e.dataTransfer.effectAllowed = "move";
                            }}
                            onDragEnd={clearDragState}
                          >
                            <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                            <div className="v4t-player-info">
                              <button
                                type="button"
                                className="v4t-player-link"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  onPlayer?.(p.id);
                                }}
                              >
                                {p.name}
                              </button>
                              <span className="v4t-player-pos">
                                {posList}
                                {p.on_leave_until && (
                                  <span className="v4t-leave-pill" title={`On leave until ${p.on_leave_until}`}>
                                    On leave
                                  </span>
                                )}
                              </span>
                            </div>
                          </div>
                        ) : (
                          <button
                            type="button"
                            className="v4t-pick-empty"
                            onClick={(e) => {
                              e.stopPropagation();
                              setPopover({ slot: idx, mode: "swap" });
                            }}
                          >
                            + Pick player
                          </button>
                        )}
                      </td>
                      <td>{p ? <StarMeter rating={rRating} size={10} /> : <span className="v4t-muted">—</span>}</td>
                      <td className="is-center">{p && <ConditionRing condition={p.condition} />}</td>
                      <td className="is-center">{p && <FreshnessBadge freshness={p.freshness} />}</td>
                    </tr>
                  );
                })}

                {/* SECTION 2: SUBSTITUTES */}
                <tr className="v4t-sec-row">
                  <td colSpan={6}>
                    <div className="v4t-sec-inner">
                      <span>Substitutes</span>
                      <span>{bench.filter((id) => id != null).length} / {BENCH_SIZE}</span>
                    </div>
                  </td>
                </tr>

                {sortedBenchIndices.map((bi) => {
                  const pid = bench[bi] ?? null;
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const posList = p ? [p.position, ...p.other_positions].join(", ") : "—";
                  const unavail = p ? p.injury_days > 0 || p.suspended > 0 || Boolean(p.on_leave_until) : false;
                  const pickOpen = benchPickSlot === bi;
                  const targetSuit =
                    p && targetSlotObj
                      ? evaluateSlotSuitability(p, targetSlotObj, targetRoleId, view.role_ratings)
                      : null;

                  return (
                    <tr
                      key={`sub-${bi}`}
                      data-testid={`v4t-sub-row-${bi}`}
                      className={`v4t-row is-sub ${unavail ? "is-unavail" : ""} ${
                        targetSuit && targetSuit.score >= 80 ? "is-recommended" : ""
                      } ${hoverBench === bi ? "is-drop-target" : ""}`}
                      onClick={() => {
                        if (selectedSlot !== null && p && editable && !disabled && !unavail) {
                          onSetSlot(selectedSlot, p.id);
                          setSelectedSlot(null);
                        }
                      }}
                      onContextMenu={(e) => {
                        if (p) handleRightClickCandidate(p, e);
                      }}
                      title={
                        p
                          ? `${p.name}${p.on_leave_until ? ` · On leave until ${p.on_leave_until}` : ""} · Right-click to place into best empty XI role`
                          : `Empty substitute slot S${bi + 1}`
                      }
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
                        <div className="v4t-pos-cell">
                          <button
                            type="button"
                            className="v4t-pos-tag tone-sub"
                            disabled={!editable || disabled}
                            onClick={(e) => {
                              e.stopPropagation();
                              setBenchPickPlayer(null);
                              setBenchPickSlot(pickOpen ? null : bi);
                            }}
                            title="Click to pick or replace substitute"
                          >
                            S{bi + 1}
                          </button>
                          {selectedSlot !== null && p && editable && !disabled && !unavail && (
                            <button
                              type="button"
                              className="v4t-swap-icon"
                              aria-label={`Swap ${p.name} into selected slot`}
                              title={`Swap ${p.name} into selected slot`}
                              onClick={(e) => {
                                e.stopPropagation();
                                onSetSlot(selectedSlot, p.id);
                                setSelectedSlot(null);
                              }}
                            >
                              ⇄
                            </button>
                          )}
                        </div>
                      </td>
                      <td className="is-center">
                        {targetSuit ? (
                          <span className={`v4t-fit-num tier-${targetSuit.tier}`} title={targetSuit.reason}>
                            {targetSuit.score}%
                          </span>
                        ) : (
                          <span className="v4t-muted">—</span>
                        )}
                      </td>
                      <td>
                        {pickOpen ? (
                          <select
                            className="v4t-select v4t-inline-select"
                            autoFocus
                            value={pid ?? ""}
                            onClick={(e) => e.stopPropagation()}
                            onBlur={() => setBenchPickSlot(null)}
                            onChange={(e) => {
                              const val = e.target.value;
                              setBenchPickSlot(null);
                              onSetBench(bi, val === "" ? null : Number(val));
                            }}
                          >
                            <option value="">— Empty bench slot —</option>
                            {p && <option value={p.id}>{p.name} ({p.position})</option>}
                            {unselectedSquad
                              .filter((u) => u.injury_days === 0 && u.suspended === 0 && !u.on_leave_until)
                              .map((u) => (
                                <option key={u.id} value={u.id}>
                                  {u.name} ({u.position}, {u.ability})
                                </option>
                              ))}
                          </select>
                        ) : p ? (
                          <div
                            className="v4t-player-cell"
                            draggable={editable && !disabled}
                            onDragStart={(e) => {
                              setDragSrc({ kind: "player", id: p.id });
                              e.dataTransfer.setData("text/fsw-player", String(p.id));
                              e.dataTransfer.effectAllowed = "move";
                            }}
                            onDragEnd={clearDragState}
                          >
                            <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                            <div className="v4t-player-info">
                              <button
                                type="button"
                                className="v4t-player-link"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  if (selectedSlot !== null && editable && !disabled && !unavail) {
                                    onSetSlot(selectedSlot, p.id);
                                    setSelectedSlot(null);
                                  } else {
                                    onPlayer?.(p.id);
                                  }
                                }}
                              >
                                {p.name}
                              </button>
                              <span className="v4t-player-pos">
                                {posList}
                                {p.on_leave_until && (
                                  <span className="v4t-leave-pill" title={`On leave until ${p.on_leave_until}`}>
                                    On leave
                                  </span>
                                )}
                              </span>
                            </div>
                          </div>
                        ) : (
                          <button
                            type="button"
                            className="v4t-pick-empty"
                            disabled={!editable || disabled}
                            onClick={(e) => {
                              e.stopPropagation();
                              setBenchPickSlot(bi);
                            }}
                          >
                            + Pick sub
                          </button>
                        )}
                      </td>
                      <td>{p ? <StarMeter rating={p.ability} size={10} /> : <span className="v4t-muted">—</span>}</td>
                      <td className="is-center">{p && <ConditionRing condition={p.condition} />}</td>
                      <td className="is-center">{p && <FreshnessBadge freshness={p.freshness} />}</td>
                    </tr>
                  );
                })}

                {/* SECTION 3: RESERVES / UNSELECTED */}
                {sortedUnselectedSquad.length > 0 && (
                  <tr className="v4t-sec-row">
                    <td colSpan={6}>
                      <div className="v4t-sec-inner">
                        <span>Reserves &amp; Unselected</span>
                        <span>{sortedUnselectedSquad.length}</span>
                      </div>
                    </td>
                  </tr>
                )}

                {sortedUnselectedSquad.map((p) => {
                  const posList = [p.position, ...p.other_positions].join(", ");
                  const unavail = p.injury_days > 0 || p.suspended > 0 || Boolean(p.on_leave_until);
                  const picking = benchPickPlayer === p.id;
                  const firstEmptyBench = Array.from({ length: BENCH_SIZE }, (_, i) => i).find(
                    (i) => bench[i] == null,
                  );
                  const targetSuit = targetSlotObj
                    ? evaluateSlotSuitability(p, targetSlotObj, targetRoleId, view.role_ratings)
                    : null;

                  return (
                    <tr
                      key={`res-${p.id}`}
                      data-testid={`v4t-res-row-${p.id}`}
                      className={`v4t-row is-res ${unavail ? "is-unavail" : ""} ${
                        targetSuit && targetSuit.score >= 80 ? "is-recommended" : ""
                      }`}
                      onClick={() => {
                        if (selectedSlot !== null && editable && !disabled && !unavail) {
                          onSetSlot(selectedSlot, p.id);
                          setSelectedSlot(null);
                        }
                      }}
                      onContextMenu={(e) => handleRightClickCandidate(p, e)}
                      title={`${p.name}${p.on_leave_until ? ` · On leave until ${p.on_leave_until}` : ""} · Right-click to place into best empty XI role`}
                    >
                      <td>
                        <div className="v4t-pos-cell">
                          {selectedSlot !== null && editable && !disabled && !unavail ? (
                            <button
                              type="button"
                              className="v4t-swap-icon"
                              aria-label={`Assign ${p.name} to selected slot`}
                              title={`Assign ${p.name} to selected slot`}
                              onClick={(e) => {
                                e.stopPropagation();
                                onSetSlot(selectedSlot, p.id);
                                setSelectedSlot(null);
                              }}
                            >
                              ⇄
                            </button>
                          ) : editable && !disabled && !unavail ? (
                            <button
                              type="button"
                              className="v4t-sub-btn"
                              onClick={(e) => {
                                e.stopPropagation();
                                setBenchPickSlot(null);
                                if (firstEmptyBench !== undefined) {
                                  onSetBench(firstEmptyBench, p.id);
                                } else {
                                  setBenchPickPlayer(picking ? null : p.id);
                                }
                              }}
                            >
                              {picking ? "×" : "+ Sub"}
                            </button>
                          ) : (
                            <span className="v4t-muted">{p.on_leave_until ? "Leave" : unavail ? "Out" : "—"}</span>
                          )}
                        </div>
                      </td>
                      <td className="is-center">
                        {targetSuit ? (
                          <span className={`v4t-fit-num tier-${targetSuit.tier}`} title={targetSuit.reason}>
                            {targetSuit.score}%
                          </span>
                        ) : (
                          <span className="v4t-muted">—</span>
                        )}
                      </td>
                      <td colSpan={picking ? 4 : 1}>
                        {picking ? (
                          <div className="v4t-bench-picker" onClick={(e) => e.stopPropagation()}>
                            <span>Bench:</span>
                            {Array.from({ length: BENCH_SIZE }, (_, bi) => {
                              const bp = bench[bi] != null ? byId.get(bench[bi]!) : undefined;
                              return (
                                <button
                                  key={bi}
                                  type="button"
                                  className="v4t-bench-pill"
                                  onClick={() => {
                                    onSetBench(bi, p.id);
                                    setBenchPickPlayer(null);
                                  }}
                                >
                                  S{bi + 1}
                                  {bp ? ` (${bp.name.split(" ").slice(-1)[0]})` : ""}
                                </button>
                              );
                            })}
                          </div>
                        ) : (
                          <div
                            className="v4t-player-cell"
                            draggable={editable && !disabled && !unavail}
                            onDragStart={(e) => {
                              setDragSrc({ kind: "player", id: p.id });
                              e.dataTransfer.setData("text/fsw-player", String(p.id));
                              e.dataTransfer.effectAllowed = "move";
                            }}
                            onDragEnd={clearDragState}
                          >
                            <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                            <div className="v4t-player-info">
                              <button
                                type="button"
                                className="v4t-player-link"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  if (selectedSlot !== null && editable && !disabled && !unavail) {
                                    onSetSlot(selectedSlot, p.id);
                                    setSelectedSlot(null);
                                  } else {
                                    onPlayer?.(p.id);
                                  }
                                }}
                              >
                                {p.name}
                              </button>
                              <span className="v4t-player-pos">
                                {posList}
                                {p.injury_days > 0 ? ` · Inj ${p.injury_days}d` : p.suspended > 0 ? " · Susp" : ""}
                                {p.on_leave_until && (
                                  <span className="v4t-leave-pill" title={`On leave until ${p.on_leave_until}`}>
                                    On leave
                                  </span>
                                )}
                              </span>
                            </div>
                          </div>
                        )}
                      </td>
                      {!picking && (
                        <>
                          <td>
                            <StarMeter rating={p.ability} size={10} />
                          </td>
                          <td className="is-center">
                            <ConditionRing condition={p.condition} />
                          </td>
                          <td className="is-center">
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

      {/* ==================== 3. ROLE & SWAP POPOVERS ==================== */}
      {popover && popover.mode === "role" && view.slots[popover.slot] && (
        <RolePopoverV3
          slotIndex={popover.slot}
          slot={view.slots[popover.slot]}
          oopSlot={view.oop_slots[popover.slot] ?? view.slots[popover.slot]}
          player={lineup[popover.slot] != null ? byId.get(lineup[popover.slot]!) : undefined}
          plan={tactic.plans[popover.slot]}
          catalogue={catalogue}
          view={view}
          teamInstructions={tactic.instructions}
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
