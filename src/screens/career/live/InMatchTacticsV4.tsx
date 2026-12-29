import { useEffect, useMemo, useRef, useState } from "react";
import type {
  Catalogue,
  Id,
  Instructions,
  KitView,
  LivePlayer,
  LiveSnapshot,
  MatchCommand,
  MatchPlayer,
  OpponentPlayer,
  Position,
  Slot,
  SlotPlan,
  TacticView,
} from "../../../types";
import { api } from "../../../api";
import { spotLabel } from "../../../ui/pitchSpots";
import { MENTALITIES, mentalityName, roleShort } from "../tactics/controls";
import { RoleArrows } from "../tactics/BoardLayers";
import { resolvePitchTokenPositions } from "../tactics/pitchLayout";
import TacticsV3Instructions from "../tactics/TacticsV3Instructions";
import { MiniJersey, RolePopoverV3 } from "../tactics/TacticsV3Popovers";
import {
  buildV4InstructionControls,
  computeV4Duty,
  computeV4FluidityWord,
  computeV4ZoneCoverage,
  estimateV4Intensity,
  getV4StyleProfile,
  intensityTier,
  lineToneForPosition,
  positionGroupForFilter,
  resetPhaseInstructions,
  type V4Phase,
} from "../tactics/tacticsV4Helpers";
import { autoAssign, energyTip, SubWord } from "./TouchlineDialog";
import {
  buildLiveBaseline,
  computeSubAllowance,
  decodeTouchlineDragText,
  encodeTouchlineDragText,
  evaluateLiveSlotFit,
  formatQueuedTouchlineSummary,
  liveShapeSignature,
  planOfLivePlayer,
  queueSubPair,
  resolveTouchlineDrop,
  swapPitchAssignment,
  type TouchlineDragSource,
  type TouchlineDropTarget,
} from "./matchUiHelpers";
import "../tactics/tactics-v4.css";
import "../tactics/roles-fm.css";
import "./in-match-tactics-v4.css";

type SquadFilter = "all" | "pitch" | "bench" | "DEF" | "MID" | "ATT";

const planOf = planOfLivePlayer;

function bodyLanguage(
  p: LivePlayer,
  team?: { mood?: number; fire?: number; focus?: number },
): { text: string; tone: "good" | "warn" | "bad" | "neutral" } {
  const st = (p.states ?? []).map((s) => s.toLowerCase());
  const effMood = (team?.mood ?? 0) + (p.mood ?? 0);
  const teamFire = team?.fire ?? 0;
  const teamFocus = team?.focus ?? 0;
  if (st.some((s) => s.includes("rattled") || s.includes("seeing_red") || s.includes("angry") || s.includes("frustrated"))) {
    return { text: "Rattled", tone: "bad" };
  }
  if (st.some((s) => s.includes("deflated") || s.includes("contagious_fear") || s.includes("nerv") || s.includes("anxious") || s.includes("burnout") || s.includes("distracted")) || effMood <= -0.15) {
    return { text: "Anxious", tone: "warn" };
  }
  if (st.some((s) => s.includes("fired") || s.includes("inspired") || s.includes("zone") || s.includes("adrenaline")) || effMood >= 0.4 || (effMood >= 0.2 && teamFire >= 0.25)) {
    return { text: "Inspired", tone: "good" };
  }
  if (teamFocus >= 0.18 && effMood >= -0.05) {
    return { text: "Focused", tone: "good" };
  }
  if (st.some((s) => s.includes("confidence") || s.includes("boost") || s.includes("determined") || s.includes("prove") || s.includes("motivated")) || effMood >= 0.12 || teamFire >= 0.2) {
    return { text: "Motivated", tone: "good" };
  }
  if (p.overdrafting || p.fitness < 0.48) {
    return { text: "Jaded", tone: "warn" };
  }
  if (p.rating >= 7.4 && p.minutes >= 15) return { text: "Confident", tone: "good" };
  if (p.rating <= 6.0 && p.minutes >= 20) return { text: "Frustrated", tone: "warn" };
  return { text: "Composed", tone: "neutral" };
}

/** Compact V4 radial condition ring + exact numeric % (matching club TacticsV4Screen). */
function LiveConditionRing({
  fitness,
  overdrafting,
  tip,
}: {
  fitness: number;
  overdrafting?: boolean;
  tip?: string;
}) {
  const pct = Math.max(0, Math.min(100, Math.round(fitness <= 1 ? fitness * 100 : fitness)));
  const tone = overdrafting || pct < 55 ? "low" : pct >= 82 ? "good" : "mid";
  const r = 7;
  const circ = 2 * Math.PI * r;
  const dash = (pct / 100) * circ;
  return (
    <span className={`v4t-con-cell tone-${tone}${overdrafting ? " is-overdraft" : ""}`} title={tip ?? `Condition: ${pct}%`}>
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

export interface InMatchTacticsV4Props {
  catalogue: Catalogue;
  snapshot: LiveSnapshot;
  side: number;
  name: (id: Id) => string;
  natural: (id: Id) => Position;
  bench: MatchPlayer[];
  subsMade?: { off: Id; on: Id; minute: string }[];
  preselectOff?: Id | null;
  focusBench?: boolean;
  teamKit?: { primary: string; secondary: string; pattern?: KitView["pattern"] };
  preMatch?: boolean;
  atBreak?: boolean;
  initialPhase?: V4Phase;
  onSnapshot: (s: LiveSnapshot) => void;
  onCommand: (c: MatchCommand) => Promise<string | null>;
  onFeedback: (msg: string) => void;
  onClose: () => void;
}

/**
 * Unified V4 Live Tactics & Substitutions Workstation.
 * Shares the exact Broadcast Portal V4 visual system with TacticsV4Screen:
 *   - Top header strip: Mentality, Formation / OOP Formation, Saved presets, Subs remaining pips, Intensity meter, Alerts
 *   - Column 1: Style Fingerprint micro-bars + direct inline segmented phase instructions (no view-flip)
 *   - Column 2: V4 dark broadcast pitch with MiniJersey tokens, Fit %, AT/SU/DE duty chips, live rating, Zones/Moves, drag-and-drop swaps & bench drops
 *   - Column 3: Unified On-Pitch XI + Substitutes Bench with radial Condition % rings, body language, live sub pairing & SubWord
 *   - Single unified bottom confirmation & close bar
 */
export default function InMatchTacticsV4({
  catalogue,
  snapshot,
  side,
  name,
  natural,
  bench,
  subsMade = [],
  preselectOff = null,
  focusBench = false,
  teamKit,
  preMatch = false,
  atBreak = false,
  initialPhase = "ip",
  onSnapshot,
  onCommand,
  onFeedback,
  onClose,
}: InMatchTacticsV4Props) {
  const onPitch = useMemo(
    () => snapshot.players.filter((p) => p.team === side && p.on_pitch),
    [snapshot.players, side],
  );
  const usedIds = useMemo(
    () => new Set(snapshot.players.filter((p) => p.team === side).map((p) => p.id)),
    [snapshot.players, side],
  );
  const freeBench = useMemo(() => bench.filter((p) => !usedIds.has(p.id)), [bench, usedIds]);
  const surname = (id: Id) => {
    const parts = name(id).trim().split(/\s+/);
    return parts.length > 1 ? parts[parts.length - 1] : name(id);
  };

  // --- Phase & view controls (V4 template) ---
  const [activePhase, setActivePhase] = useState<V4Phase>(initialPhase);
  const [showAllInstructions, setShowAllInstructions] = useState(false);
  const [showVisualTiles, setShowVisualTiles] = useState(false);
  const [showZones, setShowZones] = useState(false);
  const [showMoves, setShowMoves] = useState(false);
  const [squadFilter, setSquadFilter] = useState<SquadFilter>("all");
  const pitchLayerRef = useRef<HTMLDivElement | null>(null);
  const [pitchSize, setPitchSize] = useState<{ width: number; height: number }>({ width: 580, height: 540 });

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

  // --- Saved tactics from career ---
  const [savedNames, setSavedNames] = useState<string[]>([]);
  const [activeSaved, setActiveSaved] = useState<string | null>(null);
  const [tacticView, setTacticView] = useState<TacticView | undefined>(undefined);
  useEffect(() => {
    api
      .tacticView()
      .then((v) => {
        setSavedNames(v.saved);
        setTacticView(v);
      })
      .catch(() => setSavedNames([]));
  }, []);

  // --- Staged tactical & substitution state (atomic Undo / Confirm Changes) ---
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

  // --- Live substitutions staging ---
  const [pairs, setPairs] = useState<[Id, Id][]>([]);
  const [pickOff, setPickOff] = useState<Id | null>(preselectOff);
  const [pickOn, setPickOn] = useState<Id | null>(null);
  const [applying, setApplying] = useState(false);

  // --- Drag & drop (mirrors TacticsV4Screen mechanism for WebView2 + browser parity) ---
  const [dragSrc, setDragSrc] = useState<TouchlineDragSource | null>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [hoverOffId, setHoverOffId] = useState<Id | null>(null);
  const [hoverBenchId, setHoverBenchId] = useState<Id | null>(null);
  const [flashSlots, setFlashSlots] = useState<number[]>([]);
  const draggingRef = useRef(false);
  const flashTimerRef = useRef<number | null>(null);

  const benchHeaderRef = useRef<HTMLTableRowElement | null>(null);
  const squadScrollRef = useRef<HTMLDivElement | null>(null);

  const liveSig = useMemo(() => liveShapeSignature(onPitch), [onPitch]);

  useEffect(
    () => () => {
      if (flashTimerRef.current !== null) window.clearTimeout(flashTimerRef.current);
    },
    [],
  );

  useEffect(() => {
    if (preselectOff !== null) {
      setPickOff(preselectOff);
      setPickOn(null);
    }
  }, [preselectOff]);

  useEffect(() => {
    if (focusBench || preselectOff !== null) {
      const id = window.setTimeout(() => {
        benchHeaderRef.current?.scrollIntoView({ behavior: "smooth", block: "nearest" });
      }, 60);
      return () => window.clearTimeout(id);
    }
  }, [focusBench, preselectOff]);

  // Baseline shape and assignment come directly from live on-pitch ip_slot/oop_slot
  // so asymmetric or custom-dragged shapes never collapse back to stock formation templates.
  const liveBaseline = useMemo(
    () => buildLiveBaseline(onPitch, layoutOf(snapshot.formation[side])),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [liveSig, snapshot.formation[side]],
  );

  // Keep baseline pitch assignment aligned when live XI, slots, or formation updates
  useEffect(() => {
    setFormation(snapshot.formation[side]);
    setOopFormation("__keep");
    setAssignment(liveBaseline.assignment);
    setShapeDirty(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveBaseline]);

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
  const pitchPhase: "ip" | "oop" = activePhase === "oop" ? "oop" : "ip";
  const displaySlots: Slot[] = pitchPhase === "oop" ? oopDisplaySlots : ipDisplaySlots;

  const byPitchId = useMemo(() => new Map(onPitch.map((p) => [p.id, p])), [onPitch]);
  const byBenchId = useMemo(() => new Map(bench.map((p) => [p.id, p])), [bench]);
  const queuedByOff = useMemo(() => new Map(pairs.map(([o, n]) => [o, n])), [pairs]);
  const queuedByOn = useMemo(() => new Map(pairs.map(([o, n]) => [n, o])), [pairs]);

  const effectivePlan = (p: LivePlayer): SlotPlan => roleEdits[p.id] ?? planOf(p);
  const roleEditCount = Object.keys(roleEdits).length;
  const allowance = computeSubAllowance(snapshot.subs_used[side], snapshot.max_subs, pairs.length);
  const totalChanges = (instrDirty ? 1 : 0) + (shapeDirty ? 1 : 0) + roleEditCount + pairs.length;

  const slotPosOf = (id: Id): Position => {
    const idx = assignment.indexOf(id);
    if (idx >= 0 && displaySlots[idx]) return displaySlots[idx].position;
    return byPitchId.get(id)?.position ?? natural(id);
  };

  // --- V4 Tactical Metrics (shared with TacticsV4Screen) ---
  const styleProfile = useMemo(() => getV4StyleProfile(instr), [instr]);
  const intensity = useMemo(() => estimateV4Intensity(instr), [instr]);
  const intensityInfo = useMemo(() => intensityTier(intensity), [intensity]);
  const fluidityWord = computeV4FluidityWord(instr.creative_freedom);

  const phaseControls = useMemo(() => buildV4InstructionControls(instr, activePhase), [instr, activePhase]);
  const activeControlCount = useMemo(() => phaseControls.filter((c) => c.active).length, [phaseControls]);
  const visibleControls = useMemo(
    () => (showAllInstructions ? phaseControls : phaseControls.filter((c) => c.active)),
    [phaseControls, showAllInstructions],
  );
  const groupedVisibleControls = useMemo(() => {
    const groups: { title: string; items: typeof visibleControls }[] = [];
    for (const c of visibleControls) {
      let g = groups.find((x) => x.title === c.group);
      if (!g) {
        g = { title: c.group, items: [] };
        groups.push(g);
      }
      g.items.push(c);
    }
    return groups;
  }, [visibleControls]);

  const phaseTitle =
    activePhase === "oop" ? "Out of Possession" : activePhase === "transition" ? "In Transition" : "In Possession";
  const instrPhase: "in" | "transition" | "out" =
    activePhase === "transition" ? "transition" : activePhase === "oop" ? "out" : "in";

  // --- Pitch suitability, zones & arrows ---
  const slotFits = useMemo(
    () =>
      displaySlots.map((s, idx) => {
        const pid = assignment[idx];
        if (pid == null) return evaluateLiveSlotFit(s.position, s.position);
        const incomingId = queuedByOff.get(pid);
        const effNat = incomingId != null ? (byBenchId.get(incomingId)?.natural_position ?? natural(incomingId)) : natural(pid);
        return evaluateLiveSlotFit(effNat, s.position);
      }),
    [displaySlots, assignment, queuedByOff, byBenchId, natural],
  );

  const mismatchCount = useMemo(
    () => slotFits.filter((f) => f.tier === "mismatch").length,
    [slotFits],
  );

  const liveSlotExtraHeights = useMemo(
    () =>
      displaySlots.map((_, idx) => {
        const pid = assignment[idx];
        let extra = slotFits[idx]?.tier === "mismatch" ? 16 : 0;
        if (pid != null && queuedByOff.has(pid)) extra += 16;
        return extra;
      }),
    [displaySlots, assignment, slotFits, queuedByOff],
  );

  const resolvedPitch = useMemo(
    () =>
      resolvePitchTokenPositions(displaySlots, {
        width: pitchSize.width,
        height: pitchSize.height,
        tokenWidth: 94,
        tokenHeight: 82,
        extraHeights: liveSlotExtraHeights,
      }),
    [displaySlots, pitchSize.width, pitchSize.height, liveSlotExtraHeights],
  );

  const resolvedIpPitch = useMemo(
    () =>
      pitchPhase === "oop"
        ? resolvePitchTokenPositions(ipDisplaySlots, {
            width: pitchSize.width,
            height: pitchSize.height,
            tokenWidth: 94,
            tokenHeight: 82,
          })
        : resolvedPitch,
    [pitchPhase, ipDisplaySlots, pitchSize.width, pitchSize.height, resolvedPitch],
  );

  const zoneCells = useMemo(() => {
    const byId = new Map<number, { id: number; ability: number }>();
    const plans: SlotPlan[] = displaySlots.map((_, idx) => {
      const pid = assignment[idx];
      const lp = pid != null ? byPitchId.get(pid) : undefined;
      if (pid != null && lp) {
        // Derive an effective 55..90 rating proxy from live fitness + match rating for zone strength
        const proxyAbility = Math.round(
          Math.max(55, Math.min(92, 68 + (lp.rating - 6.5) * 8 + (lp.fitness - 0.7) * 14)),
        );
        byId.set(pid, { id: pid, ability: proxyAbility });
        return effectivePlan(lp);
      }
      return { role: "central_midfielder" as SlotPlan["role"], oop_role: null, instructions: {} as SlotPlan["instructions"] };
    });
    return computeV4ZoneCoverage(
      displaySlots,
      assignment,
      byId as unknown as Map<number, import("../../../types").SquadRow>,
      { role_ratings: {}, tactic: { plans } } as unknown as Pick<TacticView, "role_ratings" | "tactic">,
      instr,
      pitchPhase,
    );
  }, [displaySlots, assignment, byPitchId, roleEdits, instr, pitchPhase]);

  const boardRoles = useMemo(
    () =>
      displaySlots.map((_, idx) => {
        const pid = assignment[idx];
        const lp = pid != null ? byPitchId.get(pid) : undefined;
        if (!lp) return undefined;
        const pl = effectivePlan(lp);
        const rid = pitchPhase === "oop" ? (pl.oop_role ?? pl.role) : pl.role;
        return catalogue.roles.find((r) => r.role === rid);
      }),
    [displaySlots, assignment, byPitchId, roleEdits, pitchPhase, catalogue.roles],
  );

  const xiOrder = useMemo(
    () =>
      displaySlots
        .map((s, idx) => ({ s, idx }))
        .sort((a, b) => b.s.x - a.s.x || a.s.y - b.s.y)
        .map((x) => x.idx),
    [displaySlots],
  );

  const filteredXiOrder = useMemo(() => {
    if (squadFilter === "bench") return [];
    if (squadFilter === "all" || squadFilter === "pitch") return xiOrder;
    return xiOrder.filter((idx) => {
      const s = displaySlots[idx];
      return s && positionGroupForFilter(s.position) === squadFilter;
    });
  }, [xiOrder, squadFilter, displaySlots]);

  const sortedBench = useMemo(() => {
    if (squadFilter === "pitch") return [];
    const base =
      squadFilter === "all" || squadFilter === "bench"
        ? freeBench
        : freeBench.filter((p) => positionGroupForFilter(p.natural_position) === squadFilter);
    if (pickOff === null) return base;
    const targetPos = slotPosOf(pickOff);
    return [...base].sort(
      (a, b) =>
        evaluateLiveSlotFit(a.natural_position, targetPos).rank -
        evaluateLiveSlotFit(b.natural_position, targetPos).rank,
    );
  }, [freeBench, squadFilter, pickOff, assignment, displaySlots, byPitchId]);

  const benchPrepMap = useMemo(() => {
    const m = new Map<Id, { warming: boolean; briefed: boolean }>();
    for (const bp of snapshot.bench_prep ?? []) {
      if (bp.team === side) {
        m.set(bp.player, { warming: bp.warming !== null, briefed: bp.briefed !== null });
      }
    }
    return m;
  }, [snapshot.bench_prep, side]);

  // --- Mutations ---
  const triggerSlotFlash = (indices: number[]) => {
    if (flashTimerRef.current !== null) window.clearTimeout(flashTimerRef.current);
    setFlashSlots(indices);
    flashTimerRef.current = window.setTimeout(() => {
      setFlashSlots([]);
      flashTimerRef.current = null;
    }, 450);
  };

  const clearDragState = () => {
    setDragSrc(null);
    setHoverSlot(null);
    setHoverOffId(null);
    setHoverBenchId(null);
    window.setTimeout(() => {
      draggingRef.current = false;
    }, 0);
  };

  const handleSwapSlots = (a: number, b: number) => {
    if (a === b) return;
    setAssignment((prev) => swapPitchAssignment(prev, a, b));
    setShapeDirty(true);
    triggerSlotFlash([a, b]);
  };

  const handleQueueSub = (offId: Id, onId: Id) => {
    const res = queueSubPair(pairs, offId, onId, allowance.canQueueMore);
    if (!res.changed) {
      if (res.reason) onFeedback(res.reason);
      return;
    }
    setPairs(res.pairs);
    setPickOff(null);
    setPickOn(null);
    const slotIdx = assignment.indexOf(offId);
    if (slotIdx >= 0) triggerSlotFlash([slotIdx]);
  };

  const startSlotDrag = (e: React.DragEvent, idx: number, playerId: Id) => {
    if (applying) return;
    const src: TouchlineDragSource = { kind: "slot", index: idx, playerId };
    draggingRef.current = true;
    setEditingPlayer(null);
    setDragSrc(src);
    e.dataTransfer.setData("text/fsw-imtv4-slot", String(idx));
    e.dataTransfer.setData("text/fsw-imtv4-player", String(playerId));
    e.dataTransfer.setData("text/plain", encodeTouchlineDragText(src));
    e.dataTransfer.effectAllowed = "move";
  };

  const startBenchDrag = (e: React.DragEvent, benchId: Id) => {
    if (applying) return;
    const src: TouchlineDragSource = { kind: "bench", id: benchId };
    draggingRef.current = true;
    setEditingPlayer(null);
    setDragSrc(src);
    e.dataTransfer.setData("text/fsw-imtv4-bench", String(benchId));
    e.dataTransfer.setData("text/plain", encodeTouchlineDragText(src));
    e.dataTransfer.effectAllowed = "move";
  };

  const readDragSource = (e: React.DragEvent): TouchlineDragSource | null => {
    if (dragSrc) return dragSrc;
    const plain = decodeTouchlineDragText(e.dataTransfer.getData("text/plain"));
    if (plain) return plain;
    const benchRaw = e.dataTransfer.getData("text/fsw-imtv4-bench");
    if (benchRaw) {
      const id = Number(benchRaw);
      if (Number.isInteger(id)) return { kind: "bench", id };
    }
    const slotRaw = e.dataTransfer.getData("text/fsw-imtv4-slot");
    if (slotRaw) {
      const index = Number(slotRaw);
      const pidRaw = e.dataTransfer.getData("text/fsw-imtv4-player");
      const playerId = pidRaw ? Number(pidRaw) : (assignment[index] ?? -1);
      if (Number.isInteger(index) && index >= 0 && Number.isInteger(playerId) && playerId >= 0) {
        return { kind: "slot", index, playerId };
      }
    }
    return null;
  };

  const executeDrop = (e: React.DragEvent, target: TouchlineDropTarget) => {
    e.preventDefault();
    const action = resolveTouchlineDrop(readDragSource(e), target);
    if (action?.kind === "swap") {
      handleSwapSlots(action.fromIndex, action.toIndex);
    } else if (action?.kind === "sub") {
      handleQueueSub(action.offId, action.onId);
    }
    clearDragState();
  };

  const handleRemoveSub = (offId: Id) => {
    setPairs((prev) => prev.filter(([o]) => o !== offId));
  };

  const resetAll = () => {
    setInstr(snapshot.instructions[side]);
    setInstrDirty(false);
    setFormation(snapshot.formation[side]);
    setOopFormation("__keep");
    setAssignment(liveBaseline.assignment);
    setShapeDirty(false);
    setRoleEdits({});
    setPairs([]);
    setPickOff(null);
    setPickOn(null);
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
      if (pairs.length > 0) {
        const line = await onCommand({ type: "substitutions", pairs });
        if (line !== null) {
          setPairs([]);
          setPickOff(null);
          setPickOn(null);
          notes.push(line);
        }
      }
      if (notes.length > 0) onFeedback(notes.join(" · "));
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
      setActiveSaved(savedName);
      onFeedback(`Switched to ${savedName}: ${line}`);
    } catch (e) {
      onFeedback(String(e));
    } finally {
      setApplying(false);
    }
  };

  // --- RolePopoverV3 data ---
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

  const queuedSummary = formatQueuedTouchlineSummary({
    subs: pairs.length,
    shapeChanged: shapeDirty,
    roleEdits: roleEditCount,
    instrChanged: instrDirty,
  });

  return (
    <div className="v4t-root imtv4-root" data-testid="inmatch-tactics-v4">
      {/* ==================== 1. V4 TOP TACTIC & SUBS HEADER STRIP ==================== */}
      <header className="v4t-top-strip imtv4-top-strip">
        <div className="v4t-top-left">
          <label className="v4t-field">
            <span className="v4t-field-lbl">Mentality</span>
            <select
              className="v4t-select"
              value={mentalityName(instr.mentality)}
              disabled={applying}
              aria-label="Match Mentality"
              onChange={(e) => {
                const entry = MENTALITIES.find(([m]) => m === e.target.value);
                if (entry) {
                  setInstr({ ...instr, mentality: entry[1] });
                  setInstrDirty(true);
                }
              }}
            >
              {MENTALITIES.map(([label]) => (
                <option key={label} value={label}>
                  {label}
                </option>
              ))}
            </select>
          </label>

          <label className="v4t-field">
            <span className="v4t-field-lbl">{pitchPhase === "oop" ? "OOP Shape" : "Formation"}</span>
            {pitchPhase === "oop" ? (
              <select
                className="v4t-select"
                value={oopFormation}
                disabled={applying}
                aria-label="Out of possession formation"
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
                className="v4t-select"
                value={formation}
                disabled={applying}
                aria-label="In possession formation"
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

          {savedNames.length > 0 && (
            <div className="v4t-slots-group" role="group" aria-label="Saved tactic presets">
              {savedNames.slice(0, 3).map((sn, idx) => (
                <div key={sn} className={`v4t-slot-chip ${activeSaved === sn ? "is-active" : ""}`}>
                  <button
                    type="button"
                    className="v4t-slot-btn"
                    disabled={applying}
                    onClick={() => void switchToSaved(sn)}
                    title={`Switch immediately to saved tactic "${sn}"`}
                  >
                    <span className="v4t-slot-num">{idx + 1}</span>
                    <span className="v4t-slot-name">{sn}</span>
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="v4t-top-right">
          <div className="imtv4-subs-meter" title={`${allowance.remaining} of ${allowance.max} substitutions remaining`}>
            <div className="imtv4-subs-head">
              <span>Subs left</span>
              <strong>
                {allowance.remaining}/{allowance.max}
              </strong>
            </div>
            <div className="imtv4-sub-pips" aria-hidden="true">
              {Array.from({ length: allowance.max }, (_, k) => (
                <span
                  key={k}
                  className={
                    k < allowance.used
                      ? "is-used"
                      : k < allowance.used + allowance.queued
                        ? "is-queued"
                        : "is-left"
                  }
                />
              ))}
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

          <span
            className={`v4t-status-btn is-static ${mismatchCount > 0 ? "has-warn" : "is-ok"}`}
            title={
              mismatchCount > 0
                ? `${mismatchCount} player${mismatchCount === 1 ? "" : "s"} out of natural position`
                : "All players in natural or covering roles"
            }
          >
            {mismatchCount > 0 ? (
              <>
                <span aria-hidden="true">⚠</span>
                <span>{mismatchCount} out of role</span>
              </>
            ) : (
              <>
                <span aria-hidden="true">✓</span>
                <span>Balanced</span>
              </>
            )}
          </span>
        </div>
      </header>

      {/* ==================== 2. THREE-COLUMN V4 LIVE WORKSTATION ==================== */}
      <div className="v4t-grid imtv4-grid">
        {/* ---------- COLUMN 1: STYLE FINGERPRINT + INLINE INSTRUCTIONS RAIL ---------- */}
        <aside className="v4t-rail imtv4-rail" aria-label="Team Instructions">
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
              <span className="v4t-rail-count">{activeControlCount} active</span>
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
                disabled={applying || activeControlCount === 0}
                onClick={() => {
                  setInstr(resetPhaseInstructions(instr, activePhase));
                  setInstrDirty(true);
                }}
              >
                Reset
              </button>
              <button
                type="button"
                className={`v4t-rail-btn ${showVisualTiles ? "is-on" : ""}`}
                onClick={() => setShowVisualTiles((v) => !v)}
              >
                {showVisualTiles ? "Pitch" : "Tiles"}
              </button>
            </div>
          </div>

          <div className="v4t-rail-scroll">
            {groupedVisibleControls.length === 0 ? (
              <div className="v4t-rail-empty">
                <p>All {phaseTitle.toLowerCase()} instructions are balanced.</p>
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
                    <div key={ctrl.id} className={`v4t-instr-card ${ctrl.active ? "is-active" : ""}`}>
                      <div className="v4t-instr-top">
                        <span className="v4t-instr-label">{ctrl.label}</span>
                        {ctrl.kind === "step" && (
                          <strong className="v4t-instr-val">{ctrl.stepLabels[ctrl.stepIndex]}</strong>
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
                                disabled={applying}
                                className={`v4t-step-seg ${filled ? "is-filled" : ""} ${isCurrent ? "is-current" : ""}`}
                                aria-label={`${ctrl.label}: ${lbl}`}
                                aria-pressed={isCurrent}
                                title={lbl}
                                onClick={() => {
                                  setInstr(ctrl.applyStep(sIdx, instr));
                                  setInstrDirty(true);
                                }}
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
                                disabled={applying}
                                aria-pressed={isSel}
                                className={`v4t-choice-btn ${isSel ? "is-selected" : ""}`}
                                onClick={() => {
                                  setInstr(ctrl.applyChoice(opt.value, instr));
                                  setInstrDirty(true);
                                }}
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

        {/* ---------- COLUMN 2: V4 DARK BROADCAST PITCH STAGE ---------- */}
        <section className="v4t-pitch-stage imtv4-pitch-stage" aria-label="Live Tactical Pitch">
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
              <button
                type="button"
                className={`v4t-tool-btn ${showZones ? "is-on" : ""}`}
                aria-pressed={showZones}
                onClick={() => setShowZones((v) => !v)}
              >
                Zones
              </button>
              <button
                type="button"
                className={`v4t-tool-btn ${showMoves ? "is-on" : ""}`}
                aria-pressed={showMoves}
                onClick={() => setShowMoves((v) => !v)}
              >
                Moves
              </button>
            </div>
          </div>

          {showVisualTiles ? (
            <div className="v4t-tiles-stage">
              <TacticsV3Instructions
                key={instrPhase}
                value={instr}
                phase={instrPhase}
                compact
                disabled={applying}
                onChange={(next) => {
                  setInstr(next);
                  setInstrDirty(true);
                }}
                onBackToPitch={() => setShowVisualTiles(false)}
              />
            </div>
          ) : (
            <div className="v4t-pitch-frame imtv4-pitch-frame">
              <div
                className={`v4t-pitch ${pitchPhase === "oop" ? "is-oop" : ""}`}
                data-testid="imtv4-pitch"
              >
                <div className="v4t-mark half" />
                <div className="v4t-mark circle" />
                <div className="v4t-mark spot-center" />
                <div className="v4t-mark box-top" />
                <div className="v4t-mark box-top-small" />
                <div className="v4t-mark box-bot" />
                <div className="v4t-mark box-bot-small" />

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
                  <svg className="v4t-pitch-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                    {pitchPhase === "oop" &&
                      displaySlots.map((_, idx) => {
                        const from = resolvedIpPitch.positions[idx];
                        const to = resolvedPitch.positions[idx];
                        if (!from || !to) return null;
                        if (Math.hypot(to.left - from.left, to.top - from.top) < 2.2) return null;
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
                    {showMoves && (
                      <RoleArrows
                        slots={displaySlots}
                        roles={boardRoles}
                        phase={pitchPhase === "ip" ? "ball" : "def"}
                        positions={resolvedPitch.positions}
                      />
                    )}
                  </svg>

                  {displaySlots.map((s, idx) => {
                    const pid = assignment[idx] ?? null;
                    const lp = pid != null ? byPitchId.get(pid) : undefined;
                    const pos = resolvedPitch.positions[idx] ?? { left: 50, top: 50 };
                    const pl = lp ? effectivePlan(lp) : undefined;
                    const activeRoleId = pitchPhase === "oop" ? (pl?.oop_role ?? pl?.role) : pl?.role;
                    const rEntry = activeRoleId ? catalogue.roles.find((r) => r.role === activeRoleId) : undefined;
                    const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                    const duty = computeV4Duty(activeRoleId, s.position, {
                      plan: pl,
                      phase: pitchPhase,
                      roleEntry: rEntry,
                      mentality: instr.mentality,
                    });
                    const fit = slotFits[idx];
                    const isMismatch = !!lp && fit.tier === "mismatch";
                    const incomingId = pid != null ? queuedByOff.get(pid) : undefined;
                    const incomingBench = incomingId != null ? byBenchId.get(incomingId) : undefined;
                    const isSubTarget = pid != null && pickOff === pid;
                    const isDropTarget = hoverSlot === idx;
                    const isDraggingMe = dragSrc?.kind === "slot" && dragSrc.index === idx;
                    const isFlashed = flashSlots.includes(idx);
                    const hasRoleEdit = pid != null && roleEdits[pid] !== undefined;
                    const shirtNum = incomingBench ? incomingBench.number : (lp?.number ?? idx + 1);
                    const displayShort = incomingBench ? surname(incomingBench.id) : lp ? surname(lp.id) : "Empty";

                    return (
                      <div
                        key={`slot-${idx}`}
                        data-testid={`imtv4-slot-${idx}`}
                        className={`v4t-token can-drag ${isMismatch ? "is-mismatch" : ""} ${
                          isSubTarget ? "is-selected" : ""
                        } ${isDropTarget ? "is-drop-target" : ""} ${isDraggingMe ? "is-dragging" : ""} ${
                          isFlashed ? "is-flashed" : ""
                        } ${incomingBench ? "is-sub-queued" : ""}`}
                        style={{ left: `${pos.left}%`, top: `${pos.top}%` }}
                        draggable={pid != null && !applying}
                        onDragStart={(e) => {
                          if (pid != null) startSlotDrag(e, idx, pid);
                        }}
                        onDragEnd={clearDragState}
                        onDragEnter={(e) => {
                          e.preventDefault();
                          setHoverSlot(idx);
                        }}
                        onDragOver={(e) => {
                          e.preventDefault();
                          e.dataTransfer.dropEffect = "move";
                          if (hoverSlot !== idx) setHoverSlot(idx);
                        }}
                        onDragLeave={(e) => {
                          if (!e.currentTarget.contains(e.relatedTarget as Node | null) && hoverSlot === idx) {
                            setHoverSlot(null);
                          }
                        }}
                        onDrop={(e) => executeDrop(e, { kind: "slot", index: idx, playerId: pid })}
                        title={
                          lp
                            ? `${name(lp.id)} (${rEntry?.name ?? rCode}) · Fit ${fit.score}% · Drag to swap or drop onto/from bench to sub`
                            : "Empty slot"
                        }
                      >
                        <div className="v4t-jersey-wrap">
                          <MiniJersey
                            gk={s.position === "GK"}
                            number={shirtNum}
                            empty={!lp}
                            kit={
                              teamKit
                                ? {
                                    primary: teamKit.primary,
                                    secondary: teamKit.secondary,
                                    pattern: teamKit.pattern ?? "plain",
                                  }
                                : undefined
                            }
                            size={30}
                          />
                          {lp && (
                            <span className={`v4t-fit-badge tier-${fit.tier}`} title={fit.reason}>
                              {fit.score}%{isMismatch ? " !" : ""}
                            </span>
                          )}
                          {lp && !preMatch && !incomingBench && (
                            <span className="imtv4-rat-badge" title={`Match rating ${lp.rating.toFixed(1)}`}>
                              {lp.rating.toFixed(1)}
                            </span>
                          )}
                          {lp && lp.yellow > 0 && !incomingBench && (
                            <i className="imtv4-yc" title="Yellow card" aria-label="Yellow card" />
                          )}
                          {lp?.injured && !incomingBench && (
                            <i className="imtv4-inj" title="Injured" aria-label="Injured">+</i>
                          )}
                        </div>

                        {incomingBench ? (
                          <span className="imtv4-queued-tag" title={`Queued sub: ${surname(incomingBench.id)} on for ${lp ? surname(lp.id) : ""}`}>
                            ▲ Sub
                          </span>
                        ) : isMismatch ? (
                          <span className="v4t-mismatch-tag" title={fit.reason}>
                            Out of role
                          </span>
                        ) : null}

                        <div className="v4t-card-plate">
                          <button
                            type="button"
                            className={`v4t-role-btn ${hasRoleEdit ? "is-edited" : ""}`}
                            disabled={!lp}
                            aria-label={
                              duty.showBadge
                                ? `${displayShort} role ${rCode} ${duty.full}`
                                : `${displayShort} role ${rCode}`
                            }
                            onClick={(e) => {
                              e.stopPropagation();
                              if (draggingRef.current) return;
                              if (lp) setEditingPlayer(lp.id);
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
                            disabled={!lp}
                            aria-label={lp ? `Select ${name(lp.id)} to substitute` : "Empty"}
                            onClick={(e) => {
                              e.stopPropagation();
                              if (draggingRef.current) return;
                              if (!lp) return;
                              if (pickOn !== null) {
                                handleQueueSub(lp.id, pickOn);
                              } else {
                                setPickOff((cur) => (cur === lp.id ? null : lp.id));
                                benchHeaderRef.current?.scrollIntoView({ behavior: "smooth", block: "nearest" });
                              }
                            }}
                          >
                            <span className="v4t-name-txt">{displayShort}</span>
                            <span className="v4t-caret" aria-hidden="true">▾</span>
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
              <div className="imtv4-pitch-hint">
                Drag starters to swap (pitch or list) · Drag between pitch/XI and bench to sub · Click role to edit
              </div>
            </div>
          )}
        </section>

        {/* ---------- COLUMN 3: UNIFIED STARTING XI & SUBSTITUTES BENCH ---------- */}
        <aside className="v4t-squad imtv4-squad" aria-label="Matchday Squad and Substitutions">
          <div className="v4t-squad-header">
            <div className="v4t-squad-title-row">
              <div className="v4t-squad-title">
                <h3>Matchday Squad</h3>
                <span className="v4t-squad-count">
                  {onPitch.length} XI · {freeBench.length} Bench
                </span>
              </div>
            </div>

            <div className="v4t-squad-filter-row" role="group" aria-label="Filter matchday squad">
              {(
                [
                  ["all", "All"],
                  ["pitch", "XI"],
                  ["bench", `Bench (${freeBench.length})`],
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

            {pickOff !== null && (
              <div className="v4t-match-banner" role="status">
                <div className="v4t-match-copy">
                  <span>Replacing</span>
                  <strong>
                    {surname(pickOff)} ({slotPosOf(pickOff)}) — pick a sub below
                  </strong>
                </div>
                <button
                  type="button"
                  className="v4t-rail-btn"
                  aria-label="Cancel substitution selection"
                  onClick={() => setPickOff(null)}
                >
                  Cancel
                </button>
              </div>
            )}

            {pickOn !== null && pickOff === null && (
              <div className="v4t-match-banner" role="status">
                <div className="v4t-match-copy">
                  <span>Bringing on</span>
                  <strong>{surname(pickOn)} — click a starter or pitch player</strong>
                </div>
                <button
                  type="button"
                  className="v4t-rail-btn"
                  aria-label="Cancel substitute pick"
                  onClick={() => setPickOn(null)}
                >
                  Cancel
                </button>
              </div>
            )}

            {pairs.length > 0 && (
              <div className="imtv4-queued-list" aria-label="Queued substitutions">
                {pairs.map(([offId, onId]) => (
                  <div key={`${offId}-${onId}`} className="imtv4-queued-item">
                    <div className="imtv4-queued-row">
                      <span className="imtv4-q-names">
                        <span className="imtv4-q-off">▼ {surname(offId)}</span>
                        <span aria-hidden="true">→</span>
                        <span className="imtv4-q-on">▲ {surname(onId)}</span>
                      </span>
                      <button
                        type="button"
                        className="v4t-rail-btn"
                        aria-label={`Remove substitution ${surname(offId)} for ${surname(onId)}`}
                        onClick={() => handleRemoveSub(offId)}
                      >
                        ×
                      </button>
                    </div>
                    <SubWord player={onId} name={name(onId)} snapshot={snapshot} side={side} onSnapshot={onSnapshot} />
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="v4t-squad-scroll imtv4-squad-scroll" ref={squadScrollRef}>
            <table className="v4t-table imtv4-table" data-sort-mode="custom">
              <colgroup>
                <col style={{ width: "82px" }} />
                <col />
                <col style={{ width: "64px" }} />
                <col style={{ width: "40px" }} />
                <col style={{ width: "72px" }} />
              </colgroup>
              <thead>
                <tr>
                  <th>Pos / Role</th>
                  <th>Player</th>
                  <th className="is-center">Con</th>
                  <th className="is-center">{squadFilter === "bench" ? "Fit" : "Rat"}</th>
                  <th className="is-right">Action</th>
                </tr>
              </thead>
              <tbody>
                {/* SECTION 1: ON THE PITCH */}
                {filteredXiOrder.length > 0 && (
                  <tr className="v4t-sec-row">
                    <td colSpan={5}>
                      <div className="v4t-sec-inner">
                        <span>On the Pitch</span>
                        <span>{onPitch.length} / 11</span>
                      </div>
                    </td>
                  </tr>
                )}

                {filteredXiOrder.map((idx) => {
                  const s = displaySlots[idx];
                  const pid = assignment[idx] ?? null;
                  const lp = pid != null ? byPitchId.get(pid) : undefined;
                  if (!lp || !s) return null;
                  const pl = effectivePlan(lp);
                  const activeRoleId = pitchPhase === "oop" ? (pl.oop_role ?? pl.role) : pl.role;
                  const rEntry = catalogue.roles.find((r) => r.role === activeRoleId);
                  const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
                  const duty = computeV4Duty(activeRoleId, s.position, {
                    plan: pl,
                    phase: pitchPhase,
                    roleEntry: rEntry,
                    mentality: instr.mentality,
                  });
                  const bl = bodyLanguage(lp, {
                    mood: snapshot.mood?.[side],
                    fire: snapshot.fire?.[side],
                    focus: snapshot.focus?.[side],
                  });
                  const incomingId = queuedByOff.get(lp.id);
                  const isSelected = pickOff === lp.id;
                  const isDropHover = hoverOffId === lp.id;
                  const isDraggingRow = dragSrc?.kind === "slot" && dragSrc.index === idx;
                  const lineTone = lineToneForPosition(s.position);

                  return (
                    <tr
                      key={`xi-${lp.id}`}
                      data-testid={`imtv4-xi-row-${idx}`}
                      className={`v4t-sq-row is-xi ${isSelected ? "is-selected" : ""} ${
                        incomingId != null ? "is-sub-row" : ""
                      } ${isDraggingRow ? "is-dragging" : ""} ${isDropHover ? "is-drop-row" : ""}`}
                      onDragEnter={(e) => {
                        e.preventDefault();
                        setHoverOffId(lp.id);
                      }}
                      onDragOver={(e) => {
                        e.preventDefault();
                        e.dataTransfer.dropEffect = "move";
                        if (hoverOffId !== lp.id) setHoverOffId(lp.id);
                      }}
                      onDragLeave={(e) => {
                        if (!e.currentTarget.contains(e.relatedTarget as Node | null) && hoverOffId === lp.id) {
                          setHoverOffId(null);
                        }
                      }}
                      onDrop={(e) => executeDrop(e, { kind: "slot", index: idx, playerId: lp.id })}
                    >
                      <td>
                        <div className="imtv4-pos-cell">
                          <span className={`v4t-pos-pill tone-${lineTone}`}>{spotLabel(s.x, s.y, s.position)}</span>
                          <button
                            type="button"
                            className="imtv4-role-link"
                            onClick={() => setEditingPlayer(lp.id)}
                            title={`Edit ${name(lp.id)} role & player instructions`}
                          >
                            <span>{rCode}</span>
                            {duty.showBadge && (
                              <span className={`v4t-duty-mini d-${duty.tone}`} title={duty.full}>
                                {duty.code}
                              </span>
                            )}
                          </button>
                        </div>
                      </td>
                      <td>
                        <div
                          className={`imtv4-player-cell ${!applying ? "is-draggable" : ""}`}
                          data-testid={`imtv4-xi-drag-${idx}`}
                          draggable={!applying}
                          onDragStart={(e) => startSlotDrag(e, idx, lp.id)}
                          onDragEnd={clearDragState}
                          title="Drag to swap positions or drag onto a substitute to sub off"
                        >
                          <div className="imtv4-player-top">
                            <span className="imtv4-num">{lp.number}</span>
                            <button
                              type="button"
                              className="imtv4-name-link"
                              onClick={() => {
                                if (draggingRef.current) return;
                                setEditingPlayer(lp.id);
                              }}
                            >
                              {surname(lp.id)}
                            </button>
                            {lp.yellow > 0 && <span className="card-y" title="Booked" />}
                            {lp.injured && <span className="imtv4-inj-txt" title="Injured">+</span>}
                          </div>
                          <div className={`imtv4-subline tone-${bl.tone}`}>
                            {incomingId != null ? `Off → ${surname(incomingId)}` : bl.text}
                          </div>
                        </div>
                      </td>
                      <td className="is-center imtv4-con-td">
                        <LiveConditionRing
                          fitness={lp.fitness}
                          overdrafting={lp.overdrafting}
                          tip={energyTip(lp)}
                        />
                      </td>
                      <td className="is-center imtv4-rat-cell">
                        {preMatch ? "–" : lp.rating.toFixed(1)}
                      </td>
                      <td className="is-right imtv4-act-td">
                        {incomingId != null ? (
                          <button
                            type="button"
                            className="imtv4-act-btn is-queued"
                            onClick={() => handleRemoveSub(lp.id)}
                            title="Cancel queued substitution"
                          >
                            Undo
                          </button>
                        ) : pickOn !== null ? (
                          <button
                            type="button"
                            className="imtv4-act-btn is-primary"
                            onClick={() => handleQueueSub(lp.id, pickOn)}
                          >
                            Sub off
                          </button>
                        ) : (
                          <button
                            type="button"
                            className={`imtv4-act-btn ${isSelected ? "is-active" : ""}`}
                            disabled={!allowance.canQueueMore && !queuedByOff.has(lp.id)}
                            onClick={() => {
                              const next = isSelected ? null : lp.id;
                              setPickOff(next);
                              if (next !== null) {
                                if (squadFilter === "pitch") setSquadFilter("all");
                                window.setTimeout(() => {
                                  benchHeaderRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
                                }, 40);
                              }
                            }}
                          >
                            {isSelected ? "Picking…" : "Sub"}
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}

                {/* SECTION 2: SUBSTITUTES BENCH */}
                {squadFilter !== "pitch" && (
                  <tr className="v4t-sec-row" ref={benchHeaderRef}>
                    <td colSpan={5}>
                      <div className="v4t-sec-inner">
                        <span>Substitutes Bench</span>
                        <span>{sortedBench.length} available</span>
                      </div>
                    </td>
                  </tr>
                )}

                {sortedBench.map((bp) => {
                  const queuedFor = queuedByOn.get(bp.id);
                  const prep = benchPrepMap.get(bp.id);
                  const fit = pickOff !== null ? evaluateLiveSlotFit(bp.natural_position, slotPosOf(pickOff)) : null;
                  const lineTone = lineToneForPosition(bp.natural_position);
                  const isPickedOn = pickOn === bp.id;
                  const canDragBench = queuedFor == null && allowance.canQueueMore && !applying;
                  const isDraggingBench = dragSrc?.kind === "bench" && dragSrc.id === bp.id;
                  const isDropBench = hoverBenchId === bp.id;

                  return (
                    <tr
                      key={`bench-${bp.id}`}
                      data-testid={`imtv4-bench-row-${bp.id}`}
                      className={`v4t-sq-row is-bench ${queuedFor != null ? "is-sub-row" : ""} ${
                        isPickedOn ? "is-selected" : ""
                      } ${isDraggingBench ? "is-dragging" : ""} ${isDropBench ? "is-drop-row" : ""}`}
                      onDragEnter={(e) => {
                        e.preventDefault();
                        setHoverBenchId(bp.id);
                      }}
                      onDragOver={(e) => {
                        e.preventDefault();
                        e.dataTransfer.dropEffect = "move";
                        if (hoverBenchId !== bp.id) setHoverBenchId(bp.id);
                      }}
                      onDragLeave={(e) => {
                        if (!e.currentTarget.contains(e.relatedTarget as Node | null) && hoverBenchId === bp.id) {
                          setHoverBenchId(null);
                        }
                      }}
                      onDrop={(e) => executeDrop(e, { kind: "bench", id: bp.id })}
                    >
                      <td>
                        <div className="imtv4-pos-cell">
                          <span className={`v4t-pos-pill tone-${lineTone}`}>{bp.natural_position}</span>
                          <span className="imtv4-bench-tag">SUB</span>
                        </div>
                      </td>
                      <td>
                        <div
                          className={`imtv4-player-cell ${canDragBench ? "is-draggable" : ""}`}
                          data-testid={`imtv4-bench-drag-${bp.id}`}
                          draggable={canDragBench}
                          onDragStart={(e) => {
                            if (canDragBench) startBenchDrag(e, bp.id);
                          }}
                          onDragEnd={clearDragState}
                          title={
                            canDragBench
                              ? "Drag onto a pitch token or XI player to queue substitution"
                              : "Drop a starter here to substitute"
                          }
                        >
                          <div className="imtv4-player-top">
                            <span className="imtv4-num">{bp.number}</span>
                            <strong className="imtv4-bench-name">{surname(bp.id)}</strong>
                          </div>
                          <div className="imtv4-subline tone-neutral">
                            {queuedFor != null
                              ? `Queued for ${surname(queuedFor)}`
                              : prep?.warming
                                ? "Warming up"
                                : prep?.briefed
                                  ? "Briefed"
                                  : "Ready"}
                          </div>
                        </div>
                      </td>
                      <td className="is-center imtv4-con-td">
                        <LiveConditionRing fitness={bp.condition} />
                      </td>
                      <td className="is-center">
                        {fit ? (
                          <span className={`imtv4-fit-txt tier-${fit.tier}`} title={fit.reason}>
                            {fit.score}%
                          </span>
                        ) : (
                          <span className="muted">–</span>
                        )}
                      </td>
                      <td className="is-right imtv4-act-td">
                        {queuedFor != null ? (
                          <button
                            type="button"
                            className="imtv4-act-btn is-queued"
                            onClick={() => handleRemoveSub(queuedFor)}
                          >
                            Queued
                          </button>
                        ) : pickOff !== null ? (
                          <button
                            type="button"
                            className="imtv4-act-btn is-primary"
                            disabled={!allowance.canQueueMore && !queuedByOff.has(pickOff)}
                            onClick={() => handleQueueSub(pickOff, bp.id)}
                          >
                            Bring on
                          </button>
                        ) : (
                          <button
                            type="button"
                            className={`imtv4-act-btn ${isPickedOn ? "is-active" : ""}`}
                            disabled={!allowance.canQueueMore}
                            onClick={() => setPickOn((cur) => (cur === bp.id ? null : bp.id))}
                          >
                            {isPickedOn ? "Pick XI…" : "Bring on"}
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}

                {/* SECTION 3: COMPLETED SUBS */}
                {subsMade.length > 0 && squadFilter !== "pitch" && (
                  <>
                    <tr className="v4t-sec-row">
                      <td colSpan={5}>
                        <div className="v4t-sec-inner">
                          <span>Completed Substitutions</span>
                          <span>{subsMade.length}</span>
                        </div>
                      </td>
                    </tr>
                    {subsMade.map((sm, i) => (
                      <tr key={`done-${i}`} className="imtv4-done-sub-row">
                        <td className="muted">{sm.minute}</td>
                        <td colSpan={4}>
                          <span className="imtv4-q-on">▲ {surname(sm.on)}</span>
                          <span className="muted"> for </span>
                          <span className="imtv4-q-off">▼ {surname(sm.off)}</span>
                        </td>
                      </tr>
                    ))}
                  </>
                )}
              </tbody>
            </table>
          </div>
        </aside>
      </div>

      {/* ==================== 3. SINGLE UNIFIED BOTTOM ACTION BAR ==================== */}
      <footer className="imtv4-footer" data-testid="imtv4-footer">
        <div className="imtv4-footer-left">
          <button
            type="button"
            className="v4t-btn-subtle"
            disabled={totalChanges === 0 || applying}
            onClick={resetAll}
          >
            Undo all
          </button>
          <span className={`imtv4-footer-status ${totalChanges > 0 ? "has-pending" : ""}`}>
            {queuedSummary}
          </span>
        </div>

        <div className="imtv4-footer-right">
          <button type="button" className="v4t-btn-subtle" onClick={onClose}>
            {atBreak ? "Done" : "Back to match"}
          </button>
          <button
            type="button"
            className="v4t-btn-accent"
            disabled={totalChanges === 0 || applying}
            onClick={() => void confirmAll()}
          >
            {applying ? "Applying…" : totalChanges > 0 ? `Confirm Changes (${totalChanges})` : "Confirm Changes"}
          </button>
        </div>
      </footer>

      {/* ==================== PLAYER ROLE & INSTRUCTIONS POPOVER ==================== */}
      {editedLivePlayer && (
        <RolePopoverV3
          slotIndex={editedSlotIndex}
          slot={ipDisplaySlots[editedSlotIndex] ?? editedLivePlayer.ip_slot}
          oopSlot={oopDisplaySlots[editedSlotIndex] ?? editedLivePlayer.oop_slot}
          player={{ id: editedLivePlayer.id, name: name(editedLivePlayer.id) }}
          plan={effectivePlan(editedLivePlayer)}
          catalogue={catalogue}
          view={tacticView}
          teamInstructions={instr}
          disabled={applying}
          initialPhase={pitchPhase}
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
