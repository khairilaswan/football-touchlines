import type {
  Instructions,
  Position,
  RoleEntry,
  Slot,
  SlotFit,
  SlotPlan,
  SquadRow,
  TacticView,
  TacticalRole,
} from "../../../types";
import {
  type DutyTone,
  getActiveIpDuty,
  getActiveOopDuty,
  getAllowedOopDuties,
  getDutyDisplay,
} from "./roleDuties";

export type V4Phase = "ip" | "oop" | "transition";
export type V4DutyTone = DutyTone;
export type V4SuitabilityTier = "natural" | "accomplished" | "makeshift" | "mismatch";

export interface V4SlotSuitability {
  score: number;
  tier: V4SuitabilityTier;
  label: string;
  reason: string;
}

export interface V4DutyInfo {
  code: "AT" | "SU" | "DE" | "AU" | "ST" | "CO";
  full: string;
  tone: V4DutyTone;
  /** False on non-CB/non-SK OOP roles so Option A keeps OOP cards uncluttered. */
  showBadge: boolean;
}

export interface ComputeV4DutyOptions {
  plan?: SlotPlan;
  phase?: "ip" | "oop";
  roleEntry?: RoleEntry;
  mentality?: number;
}

export interface V4StyleProfileMetric {
  key: "directness" | "tempo" | "press" | "width";
  label: string;
  value: number;
}

export interface V4ZoneCell {
  id: string;
  row: 0 | 1 | 2; // 0 = Attacking, 1 = Midfield, 2 = Defensive
  col: 0 | 1 | 2; // 0 = Left, 1 = Centre, 2 = Right
  label: string;
  score: number; // 0..100
  count: number;
  tier: "strong" | "balanced" | "exposed";
}

export interface V4StepControl {
  kind: "step";
  id: string;
  group: string;
  label: string;
  value: number; // 0..100 in Instructions
  stepIndex: number; // 0..4
  stepLabels: [string, string, string, string, string];
  active: boolean;
  applyStep: (stepIndex: number, current: Instructions) => Instructions;
}

export interface V4ChoiceControl {
  kind: "choice";
  id: string;
  group: string;
  label: string;
  value: string;
  options: { value: string; label: string }[];
  active: boolean;
  applyChoice: (value: string, current: Instructions) => Instructions;
}

export type V4InstructionControl = V4StepControl | V4ChoiceControl;

const STEP_VALUES: [number, number, number, number, number] = [10, 30, 50, 70, 90];

export function valueToStepIndex(v: number): number {
  if (v < 20) return 0;
  if (v < 42) return 1;
  if (v < 58) return 2;
  if (v < 78) return 3;
  return 4;
}

export function stepIndexToValue(idx: number): number {
  const clamped = Math.max(0, Math.min(4, Math.round(idx)));
  return STEP_VALUES[clamped];
}

/**
 * Calibrated Tactical Intensity (15..100) reflecting real physical workload:
 * accounts for pressing, tempo, engagement, line height, transition triggers,
 * tackling, AND mentality offset so Cautious Direct Counter does not spike to redline.
 */
export function estimateV4Intensity(i: Instructions): number {
  let score = 16;
  score += i.pressing * 0.28;
  score += i.tempo * 0.22;
  score += i.engagement * 0.16;
  score += i.line_height * 0.08;

  // Mentality offset: Cautious lowers sustained pressing sprint load; Attacking raises it.
  if (i.mentality <= 25) score -= 8;
  else if (i.mentality <= 42) score -= 5;
  else if (i.mentality >= 76) score += 10;
  else if (i.mentality >= 60) score += 6;

  if (i.on_loss === "counter_press") score += 11;
  else if (i.on_loss === "regroup") score -= 6;

  if (i.on_win === "counter") score += 5;
  else if (i.on_win === "hold_shape") score -= 3;

  if (i.tackling === "get_stuck_in") score += 6;
  else if (i.tackling === "stay_on_feet") score -= 3;

  if (i.prevent_short_gk) score += 4;
  if (i.tight_marking) score += 3;
  if (i.time_wasting) score -= 5;

  return Math.max(15, Math.min(100, Math.round(score)));
}

export function intensityTier(score: number): { label: string; tone: "low" | "mid" | "high" } {
  if (score >= 82) return { label: "Extreme", tone: "high" };
  if (score >= 58) return { label: "Moderate", tone: "mid" };
  return { label: "Controlled", tone: "low" };
}

/** Shared V4 Style Fingerprint fluidity label for both pre-match and live Touchline tactics. */
export function computeV4FluidityWord(
  creativeFreedom: number,
): "Very Fluid" | "Fluid" | "Structured" | "Highly Structured" {
  if (creativeFreedom >= 65) return "Very Fluid";
  if (creativeFreedom >= 55) return "Fluid";
  if (creativeFreedom <= 35) return "Highly Structured";
  return "Structured";
}

export function computeV4Duty(
  roleId: string | null | undefined,
  pos: Position,
  opts?: ComputeV4DutyOptions,
): V4DutyInfo {
  const phase = opts?.phase ?? "ip";
  const roleTarget = opts?.roleEntry ?? roleId;

  if (phase === "oop") {
    const oopAllowed = getAllowedOopDuties(roleTarget);
    if (oopAllowed.length > 0) {
      const activeOop = getActiveOopDuty(opts?.plan, roleTarget);
      if (activeOop) {
        const disp = getDutyDisplay(activeOop, opts?.mentality);
        return { code: disp.code, full: disp.full, tone: disp.tone, showBadge: true };
      }
    }
    return { code: "DE", full: "Defend", tone: "de", showBadge: false };
  }

  if (roleTarget) {
    const activeIp = getActiveIpDuty(opts?.plan, roleTarget, pos);
    const disp = getDutyDisplay(activeIp, opts?.mentality);
    return { code: disp.code, full: disp.full, tone: disp.tone, showBadge: true };
  }

  const r = (roleId ?? "").toLowerCase();
  if (
    pos === "ST" ||
    r.includes("poacher") ||
    r.includes("advanced_forward") ||
    r.includes("inside_forward") ||
    r.includes("shadow") ||
    r.includes("raumd") ||
    r.includes("trequartista") ||
    r.includes("complete_forward") ||
    r.includes("target")
  ) {
    return { code: "AT", full: "Attack", tone: "at", showBadge: true };
  }
  if (
    pos === "GK" ||
    pos === "CB" ||
    r.includes("stopper") ||
    r.includes("anchor") ||
    r.includes("half_back") ||
    r.includes("defensive") ||
    r.includes("ball_winning") ||
    r.includes("no_nonsense") ||
    r.includes("libero")
  ) {
    return { code: "DE", full: "Defend", tone: "de", showBadge: true };
  }
  return { code: "SU", full: "Support", tone: "su", showBadge: true };
}

export function lineToneForPosition(pos: Position): "gk" | "def" | "mid" | "am" | "att" {
  if (pos === "ST") return "att";
  if (pos === "LW" || pos === "RW" || pos === "AM") return "am";
  if (pos === "CM" || pos === "DM") return "mid";
  if (pos === "LB" || pos === "CB" || pos === "RB") return "def";
  return "gk";
}

export function positionGroupForFilter(pos: Position): "GK" | "DEF" | "MID" | "ATT" {
  if (pos === "GK") return "GK";
  if (pos === "LB" || pos === "CB" || pos === "RB") return "DEF";
  if (pos === "DM" || pos === "CM" || pos === "AM") return "MID";
  return "ATT";
}

/**
 * Evaluates how well a player fits a tactical slot & role using real SquadRow,
 * role_ratings, and optional Rust SlotFit output. Never hides out-of-position issues.
 */
export function evaluateSlotSuitability(
  player: SquadRow | undefined,
  slot: Slot,
  roleId: TacticalRole | null | undefined,
  roleRatings: Record<number, Record<TacticalRole, number>> | undefined,
  fitEntry?: SlotFit,
): V4SlotSuitability {
  if (!player) {
    return {
      score: 0,
      tier: "mismatch",
      label: "Empty",
      reason: `No player assigned to ${slot.position}`,
    };
  }

  const isNatural = player.position === slot.position;
  const isSecondary = !isNatural && player.other_positions.includes(slot.position);
  const isGkMismatch = (player.position === "GK") !== (slot.position === "GK");

  const playerRoleMap = roleRatings?.[player.id];
  const roleRating = roleId ? playerRoleMap?.[roleId] : undefined;
  let peakRoleRating = player.ability;
  if (playerRoleMap) {
    const vals = Object.values(playerRoleMap);
    if (vals.length > 0) {
      peakRoleRating = Math.max(peakRoleRating, ...vals);
    }
  }

  const matchesFitCurrent =
    fitEntry?.current && fitEntry.current.id === player.id && fitEntry.current.fit > 0;
  const fitInfo = matchesFitCurrent ? fitEntry.current : undefined;
  const likesBonus = fitInfo?.likes ? 5 : fitInfo?.dislikes ? -8 : 0;

  // Calibrate suitability relative to the player's own peak ability + positional familiarity,
  // avoiding raw 0..100 role_rating scale distortions where a 68-rated natural FB looks "Makeshift".
  const effectiveRating =
    roleRating !== undefined
      ? roleRating
      : fitInfo
        ? fitInfo.fit <= 1
          ? fitInfo.fit * 100
          : fitInfo.fit
        : player.ability;
  const baseline = Math.max(45, peakRoleRating > 0 ? peakRoleRating : player.ability);
  const ratio = effectiveRating / baseline;

  let rawFit: number;
  if (isGkMismatch) {
    rawFit = 18;
  } else if (isNatural) {
    rawFit = 89 + Math.max(-9, Math.min(9, (ratio - 0.92) * 85)) + likesBonus;
  } else if (isSecondary) {
    rawFit = 77 + Math.max(-10, Math.min(9, (ratio - 0.9) * 75)) + likesBonus;
  } else {
    // Out of natural AND secondary positions — explicit penalty!
    rawFit = 48 + Math.max(-18, Math.min(12, (ratio - 0.85) * 65)) + likesBonus;
  }

  const score = Math.max(12, Math.min(99, Math.round(rawFit)));

  // Out-of-position players should never be labelled "Natural" even if raw ability is high.
  if (!isNatural && !isSecondary) {
    return {
      score: Math.min(score, isGkMismatch ? 22 : 62),
      tier: "mismatch",
      label: "Out of role",
      reason: `${player.name} is a natural ${player.position}, playing out of position at ${slot.position}`,
    };
  }

  if (score >= 82 && isNatural) {
    return {
      score,
      tier: "natural",
      label: "Natural",
      reason: `Natural ${slot.position} fit (${score}%)`,
    };
  }
  if (score >= 70) {
    return {
      score,
      tier: "accomplished",
      label: "Accomplished",
      reason: isNatural
        ? `Strong fit at ${slot.position} (${score}%)`
        : `Accomplished secondary ${slot.position} (${score}%)`,
    };
  }
  if (score >= 56) {
    return {
      score,
      tier: "makeshift",
      label: "Makeshift",
      reason: `Makeshift cover at ${slot.position} (${score}%)`,
    };
  }
  return {
    score,
    tier: "mismatch",
    label: "Out of role",
    reason: `Poor tactical fit for ${slot.position} (${score}%)`,
  };
}

export function getV4StyleProfile(i: Instructions): V4StyleProfileMetric[] {
  return [
    { key: "directness", label: "Directness", value: Math.max(5, Math.min(100, Math.round(i.directness))) },
    { key: "tempo", label: "Tempo", value: Math.max(5, Math.min(100, Math.round(i.tempo))) },
    { key: "press", label: "Pressing", value: Math.max(5, Math.min(100, Math.round((i.pressing * 0.65 + i.engagement * 0.35)))) },
    { key: "width", label: "Width", value: Math.max(5, Math.min(100, Math.round(i.width))) },
  ];
}

const ZONE_NAMES: [string, string, string][] = [
  ["Left Attack", "Central Box", "Right Attack"],
  ["Left Half", "Central Engine", "Right Half"],
  ["Left Flank Def", "Central Def", "Right Flank Def"],
];

/**
 * Computes a live 3x3 tactical zone control matrix (Attacking / Midfield / Defensive x Left / Centre / Right)
 * from real Slot coordinates (x: 0 own goal -> 1 opp goal; y: 0 left -> 1 right), lineup ratings, and instructions.
 */
export function computeV4ZoneCoverage(
  slots: Slot[],
  lineup: (number | null)[],
  byId: Map<number, SquadRow>,
  view: Pick<TacticView, "role_ratings" | "tactic">,
  instructions: Instructions,
  phase: V4Phase,
): V4ZoneCell[] {
  const accum = Array.from({ length: 9 }, () => ({ weight: 0, count: 0 }));

  const widthShift = (instructions.width - 50) / 140; // widens or narrows y
  const heightShift =
    phase === "oop"
      ? (instructions.line_height - 50) / 220
      : (instructions.mentality - 50) / 240;

  slots.forEach((slot, idx) => {
    const pid = lineup[idx] ?? null;
    const player = pid !== null ? byId.get(pid) : undefined;
    if (!player) return;

    const plan = view.tactic.plans[idx];
    const roleId = phase === "oop" ? (plan?.oop_role ?? plan?.role) : plan?.role;
    const rating = (roleId ? view.role_ratings[player.id]?.[roleId] : undefined) ?? player.ability;
    const qualityFactor = 0.65 + (Math.max(40, Math.min(100, rating)) - 40) / 100;

    // Effective pitch coords adjusted by tactical instructions
    const effX = Math.max(0.05, Math.min(0.95, slot.x + (slot.position === "GK" ? 0 : heightShift)));
    const effY = Math.max(0.05, Math.min(0.95, 0.5 + (slot.y - 0.5) * (1 + widthShift)));

    // Map x (0..1, own goal -> opp goal) to row (0 Attacking, 1 Midfield, 2 Defensive)
    const row: 0 | 1 | 2 = effX >= 0.60 ? 0 : effX >= 0.31 ? 1 : 2;
    const col: 0 | 1 | 2 = effY < 0.34 ? 0 : effY <= 0.66 ? 1 : 2;

    const primaryIdx = row * 3 + col;
    accum[primaryIdx].weight += 30 * qualityFactor;
    accum[primaryIdx].count += 1;

    // Spill partial influence into adjacent zones for realistic football presence
    for (let r = 0; r < 3; r++) {
      for (let c = 0; c < 3; c++) {
        if (r === row && c === col) continue;
        const zoneCx = r === 0 ? 0.8 : r === 1 ? 0.5 : 0.2;
        const zoneCy = c === 0 ? 0.18 : c === 1 ? 0.5 : 0.82;
        const dist = Math.hypot(effX - zoneCx, effY - zoneCy);
        if (dist < 0.36) {
          accum[r * 3 + c].weight += (0.36 - dist) * 34 * qualityFactor;
        }
      }
    }
  });

  const cells: V4ZoneCell[] = [];
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 3; c++) {
      const idx = r * 3 + c;
      const raw = Math.round(Math.max(12, Math.min(98, accum[idx].weight)));
      const tier: V4ZoneCell["tier"] = raw >= 68 ? "strong" : raw >= 44 ? "balanced" : "exposed";
      cells.push({
        id: `z-${r}-${c}`,
        row: r as 0 | 1 | 2,
        col: c as 0 | 1 | 2,
        label: ZONE_NAMES[r][c],
        score: raw,
        count: accum[idx].count,
        tier,
      });
    }
  }
  return cells;
}

export function buildV4InstructionControls(i: Instructions, phase: V4Phase): V4InstructionControl[] {
  if (phase === "ip") {
    return [
      {
        kind: "step",
        id: "directness",
        group: "Pace & Shape",
        label: "Passing Directness",
        value: i.directness,
        stepIndex: valueToStepIndex(i.directness),
        stepLabels: ["Much Shorter", "Shorter", "Mixed", "More Direct", "Much Direct"],
        active: i.directness < 42 || i.directness > 58,
        applyStep: (s, cur) => ({ ...cur, directness: stepIndexToValue(s) }),
      },
      {
        kind: "step",
        id: "tempo",
        group: "Pace & Shape",
        label: "Tempo",
        value: i.tempo,
        stepIndex: valueToStepIndex(i.tempo),
        stepLabels: ["Much Lower", "Lower", "Standard", "Higher", "Much Higher"],
        active: i.tempo < 42 || i.tempo > 58,
        applyStep: (s, cur) => ({ ...cur, tempo: stepIndexToValue(s) }),
      },
      {
        kind: "step",
        id: "width",
        group: "Pace & Shape",
        label: "Attacking Width",
        value: i.width,
        stepIndex: valueToStepIndex(i.width),
        stepLabels: ["Very Narrow", "Narrower", "Standard", "Wider", "Very Wide"],
        active: i.width < 42 || i.width > 58,
        applyStep: (s, cur) => ({ ...cur, width: stepIndexToValue(s) }),
      },
      {
        kind: "step",
        id: "creative_freedom",
        group: "Pace & Shape",
        label: "Creative Freedom",
        value: i.creative_freedom,
        stepIndex: valueToStepIndex(i.creative_freedom),
        stepLabels: ["Very Disciplined", "Disciplined", "Balanced", "Expressive", "Very Expressive"],
        active: i.creative_freedom < 42 || i.creative_freedom > 58,
        applyStep: (s, cur) => ({ ...cur, creative_freedom: stepIndexToValue(s) }),
      },
      {
        kind: "choice",
        id: "build_up",
        group: "Build-Up",
        label: "Build-Up Strategy",
        value: i.build_up,
        options: [
          { value: "play_through", label: "Play Through" },
          { value: "balanced", label: "Balanced" },
          { value: "bypass", label: "Bypass Press" },
        ],
        active: i.build_up !== "balanced",
        applyChoice: (v, cur) => ({ ...cur, build_up: v as Instructions["build_up"] }),
      },
      {
        kind: "choice",
        id: "reception",
        group: "Build-Up",
        label: "Pass Reception",
        value: i.reception,
        options: [
          { value: "feet", label: "Into Feet" },
          { value: "balanced", label: "Balanced" },
          { value: "space", label: "Into Space" },
        ],
        active: i.reception !== "balanced",
        applyChoice: (v, cur) => ({ ...cur, reception: v as Instructions["reception"] }),
      },
      {
        kind: "choice",
        id: "focus",
        group: "Build-Up",
        label: "Focus Play",
        value: i.focus,
        options: [
          { value: "mixed", label: "Mixed" },
          { value: "centre", label: "Centre" },
          { value: "flanks", label: "Flanks" },
          { value: "left", label: "Left" },
          { value: "right", label: "Right" },
        ],
        active: i.focus !== "mixed",
        applyChoice: (v, cur) => ({ ...cur, focus: v as Instructions["focus"] }),
      },
      {
        kind: "choice",
        id: "patience",
        group: "Final Third",
        label: "Final Third Patience",
        value: i.patience,
        options: [
          { value: "early_crosses", label: "Early Crosses" },
          { value: "standard", label: "Standard" },
          { value: "work_into_box", label: "Work Into Box" },
        ],
        active: i.patience !== "standard",
        applyChoice: (v, cur) => ({ ...cur, patience: v as Instructions["patience"] }),
      },
      {
        kind: "choice",
        id: "dribbling",
        group: "Final Third",
        label: "Dribbling",
        value: i.dribbling,
        options: [
          { value: "less", label: "Less" },
          { value: "standard", label: "Balanced" },
          { value: "more", label: "Run At Def" },
        ],
        active: i.dribbling !== "standard",
        applyChoice: (v, cur) => ({ ...cur, dribbling: v as Instructions["dribbling"] }),
      },
      {
        kind: "choice",
        id: "shots",
        group: "Final Third",
        label: "Shooting",
        value: i.shots,
        options: [
          { value: "less", label: "Selective" },
          { value: "standard", label: "Balanced" },
          { value: "more", label: "Shoot On Sight" },
        ],
        active: i.shots !== "standard",
        applyChoice: (v, cur) => ({ ...cur, shots: v as Instructions["shots"] }),
      },
      {
        kind: "choice",
        id: "cross_style",
        group: "Final Third",
        label: "Crossing Style",
        value: i.cross_style,
        options: [
          { value: "mixed", label: "Mixed" },
          { value: "low", label: "Low" },
          { value: "whipped", label: "Whipped" },
          { value: "floated", label: "Floated" },
        ],
        active: i.cross_style !== "mixed",
        applyChoice: (v, cur) => ({ ...cur, cross_style: v as Instructions["cross_style"] }),
      },
      {
        kind: "choice",
        id: "time_wasting",
        group: "Pace & Shape",
        label: "Time Wasting",
        value: i.time_wasting ? "on" : "off",
        options: [
          { value: "off", label: "Less Often" },
          { value: "on", label: "Waste Time" },
        ],
        active: i.time_wasting,
        applyChoice: (v, cur) => ({ ...cur, time_wasting: v === "on" }),
      },
    ];
  }

  if (phase === "oop") {
    return [
      {
        kind: "step",
        id: "engagement",
        group: "Pressing",
        label: "Line of Engagement",
        value: i.engagement,
        stepIndex: valueToStepIndex(i.engagement),
        stepLabels: ["Very Low", "Low Block", "Mid Block", "High Press", "Very High"],
        active: i.engagement < 42 || i.engagement > 58,
        applyStep: (s, cur) => ({ ...cur, engagement: stepIndexToValue(s) }),
      },
      {
        kind: "step",
        id: "pressing",
        group: "Pressing",
        label: "Trigger Press",
        value: i.pressing,
        stepIndex: valueToStepIndex(i.pressing),
        stepLabels: ["Rarely", "Less Often", "Standard", "More Often", "Relentless"],
        active: i.pressing < 42 || i.pressing > 58,
        applyStep: (s, cur) => ({ ...cur, pressing: stepIndexToValue(s) }),
      },
      {
        kind: "step",
        id: "line_height",
        group: "Defensive Line",
        label: "Defensive Line",
        value: i.line_height,
        stepIndex: valueToStepIndex(i.line_height),
        stepLabels: ["Much Deeper", "Lower", "Standard", "Higher", "Much Higher"],
        active: i.line_height < 42 || i.line_height > 58,
        applyStep: (s, cur) => ({ ...cur, line_height: stepIndexToValue(s) }),
      },
      {
        kind: "choice",
        id: "trap",
        group: "Pressing",
        label: "Pressing Trap",
        value: i.trap,
        options: [
          { value: "none", label: "Balanced" },
          { value: "inside", label: "Trap Inside" },
          { value: "outside", label: "Trap Outside" },
        ],
        active: i.trap !== "none",
        applyChoice: (v, cur) => ({ ...cur, trap: v as Instructions["trap"] }),
      },
      {
        kind: "choice",
        id: "tackling",
        group: "Defensive Line",
        label: "Tackling",
        value: i.tackling,
        options: [
          { value: "stay_on_feet", label: "Stay On Feet" },
          { value: "normal", label: "Normal" },
          { value: "get_stuck_in", label: "Get Stuck In" },
        ],
        active: i.tackling !== "normal",
        applyChoice: (v, cur) => ({ ...cur, tackling: v as Instructions["tackling"] }),
      },
      {
        kind: "choice",
        id: "prevent_short_gk",
        group: "Pressing",
        label: "Short GK Distribution",
        value: i.prevent_short_gk ? "prevent" : "allow",
        options: [
          { value: "allow", label: "Allow" },
          { value: "prevent", label: "Prevent" },
        ],
        active: i.prevent_short_gk,
        applyChoice: (v, cur) => ({ ...cur, prevent_short_gk: v === "prevent" }),
      },
      {
        kind: "choice",
        id: "tight_marking",
        group: "Defensive Line",
        label: "Tight Marking",
        value: i.tight_marking ? "on" : "off",
        options: [
          { value: "off", label: "Standard" },
          { value: "on", label: "Mark Tighter" },
        ],
        active: i.tight_marking,
        applyChoice: (v, cur) => ({ ...cur, tight_marking: v === "on" }),
      },
      {
        kind: "choice",
        id: "cross_engagement",
        group: "Defensive Line",
        label: "Cross Engagement",
        value: i.cross_engagement,
        options: [
          { value: "stop", label: "Stop Crosses" },
          { value: "balanced", label: "Balanced" },
          { value: "invite", label: "Invite" },
        ],
        active: i.cross_engagement !== "balanced",
        applyChoice: (v, cur) => ({ ...cur, cross_engagement: v as Instructions["cross_engagement"] }),
      },
    ];
  }

  // In Transition
  return [
    {
      kind: "choice",
      id: "on_win",
      group: "When Possession Won",
      label: "On Ball Recovery",
      value: i.on_win,
      options: [
        { value: "counter", label: "Counter" },
        { value: "balanced", label: "Balanced" },
        { value: "hold_shape", label: "Hold Shape" },
      ],
      active: i.on_win !== "balanced",
      applyChoice: (v, cur) => ({ ...cur, on_win: v as Instructions["on_win"] }),
    },
    {
      kind: "choice",
      id: "on_loss",
      group: "When Possession Lost",
      label: "On Turnover",
      value: i.on_loss,
      options: [
        { value: "counter_press", label: "Counter-Press" },
        { value: "balanced", label: "Balanced" },
        { value: "regroup", label: "Regroup" },
      ],
      active: i.on_loss !== "balanced",
      applyChoice: (v, cur) => ({ ...cur, on_loss: v as Instructions["on_loss"] }),
    },
    {
      kind: "choice",
      id: "gk_speed",
      group: "Goalkeeper Distribution",
      label: "Distribution Pace",
      value: i.gk_speed,
      options: [
        { value: "slow_down", label: "Slow Down" },
        { value: "balanced", label: "Balanced" },
        { value: "quickly", label: "Distribute Quickly" },
      ],
      active: i.gk_speed !== "balanced",
      applyChoice: (v, cur) => ({ ...cur, gk_speed: v as Instructions["gk_speed"] }),
    },
    {
      kind: "choice",
      id: "distribution",
      group: "Goalkeeper Distribution",
      label: "Distribution Type",
      value: i.distribution,
      options: [
        { value: "short", label: "Short" },
        { value: "mixed", label: "Mixed" },
        { value: "long", label: "Long Kicks" },
        { value: "quick_throw", label: "Quick Throws" },
      ],
      active: i.distribution !== "mixed",
      applyChoice: (v, cur) => ({ ...cur, distribution: v as Instructions["distribution"] }),
    },
    {
      kind: "choice",
      id: "gk_target",
      group: "Goalkeeper Distribution",
      label: "Distribution Target",
      value: i.gk_target,
      options: [
        { value: "any", label: "Any" },
        { value: "centre_backs", label: "CBs" },
        { value: "full_backs", label: "Full-Backs" },
        { value: "flanks", label: "Flanks" },
        { value: "target_forward", label: "Target Fwd" },
      ],
      active: i.gk_target !== "any",
      applyChoice: (v, cur) => ({ ...cur, gk_target: v as Instructions["gk_target"] }),
    },
  ];
}

export function resetPhaseInstructions(i: Instructions, phase: V4Phase): Instructions {
  if (phase === "ip") {
    return {
      ...i,
      directness: 50,
      tempo: 50,
      width: 50,
      creative_freedom: 50,
      build_up: "balanced",
      reception: "balanced",
      focus: "mixed",
      support_runs: "balanced",
      patience: "standard",
      dribbling: "standard",
      cross_style: "mixed",
      shots: "standard",
      time_wasting: false,
    };
  }
  if (phase === "oop") {
    return {
      ...i,
      engagement: 50,
      pressing: 50,
      line_height: 50,
      trap: "none",
      tackling: "normal",
      prevent_short_gk: false,
      tight_marking: false,
      cross_engagement: "balanced",
    };
  }
  return {
    ...i,
    on_win: "balanced",
    on_loss: "balanced",
    gk_speed: "balanced",
    distribution: "mixed",
    gk_target: "any",
  };
}

/**
 * Normalized condition multiplier: healthy players (>=72%) are lightly scaled so
 * a 100%-fit out-of-position CB never overrides an 86%-fit natural DM; exhausted
 * players (<72%) drop off more steeply.
 */
function conditionMultiplier(condition: number): number {
  const c = Math.max(0, Math.min(1, condition > 1 ? condition / 100 : condition));
  return c >= 0.72 ? 0.92 + 0.08 * c : 0.64 + 0.47 * c;
}

/**
 * Computes a continuous tactical selection score for assigning `player` to `slot`
 * (combining IP & OOP role ratings, sharp positional familiarity penalties, role
 * likes/dislikes, and calibrated match condition).
 */
export function computeSelectionScore(
  player: SquadRow,
  slot: Slot,
  ipRoleId: TacticalRole | null | undefined,
  oopRoleId: TacticalRole | null | undefined,
  roleRatings: Record<number, Record<TacticalRole, number>> | undefined,
  fitEntry?: SlotFit,
): number {
  const isGkSlot = slot.position === "GK";
  const isGkPlayer = player.position === "GK";
  if (isGkSlot !== isGkPlayer) {
    return -250;
  }

  const isNatural = player.position === slot.position;
  const isSecondary = !isNatural && player.other_positions.includes(slot.position);

  const ipRating = (ipRoleId ? roleRatings?.[player.id]?.[ipRoleId] : undefined) ?? player.ability;
  const oopRating = (oopRoleId ? roleRatings?.[player.id]?.[oopRoleId] : undefined) ?? ipRating;
  const blendedRoleRating = oopRoleId && oopRoleId !== ipRoleId ? ipRating * 0.72 + oopRating * 0.28 : ipRating;

  const positionalPenalty = isNatural ? 0 : isSecondary ? 5.5 : 24;

  // Check backend likes/dislikes if available in fitEntry
  let preferenceBonus = 0;
  if (fitEntry) {
    const match =
      fitEntry.current?.id === player.id
        ? fitEntry.current
        : fitEntry.best.find((b) => b.id === player.id);
    if (match?.likes) preferenceBonus = 3.5;
    else if (match?.dislikes) preferenceBonus = -5;
  }

  const availPenalty =
    player.injury_days > 0 || player.suspended > 0 || player.loaned_to || Boolean(player.on_leave_until) ? -120 : 0;
  const effectiveBase = (blendedRoleRating + preferenceBonus - positionalPenalty) * conditionMultiplier(player.condition);

  // Small natural tie-breaker so equally rated natural specialists beat versatile cover
  const naturalBonus = isNatural ? 4 : isSecondary ? 0 : -6;
  return effectiveBase + naturalBonus + availPenalty;
}

/**
 * Exact rectangular Hungarian (Kuhn-Munkres) algorithm for maximum-weight matching.
 * Given an `nRows x nCols` weight matrix (with `nRows <= nCols`), returns an array
 * of length `nRows` where `assignment[r]` is the chosen column index for row `r`.
 */
export function solveMaxWeightAssignment(weights: number[][]): number[] {
  const n = weights.length;
  if (n === 0) return [];
  const m = weights[0].length;
  if (m === 0) return Array(n).fill(-1);

  const transposed = n > m;
  const rows = transposed ? m : n;
  const cols = transposed ? n : m;

  let maxW = -Infinity;
  for (let r = 0; r < n; r++) {
    for (let c = 0; c < m; c++) {
      if (weights[r][c] > maxW) maxW = weights[r][c];
    }
  }
  if (!Number.isFinite(maxW)) maxW = 0;

  // Convert max-weight to non-negative min-cost matrix (1-indexed for Kuhn-Munkres)
  const cost: number[][] = Array.from({ length: rows + 1 }, () => Array(cols + 1).fill(0));
  for (let r = 1; r <= rows; r++) {
    for (let c = 1; c <= cols; c++) {
      const w = transposed ? weights[c - 1][r - 1] : weights[r - 1][c - 1];
      cost[r][c] = maxW - w;
    }
  }

  const u = Array(rows + 1).fill(0);
  const v = Array(cols + 1).fill(0);
  const p = Array(cols + 1).fill(0);
  const way = Array(cols + 1).fill(0);

  for (let i = 1; i <= rows; i++) {
    p[0] = i;
    let j0 = 0;
    const minv = Array(cols + 1).fill(Infinity);
    const used = Array(cols + 1).fill(false);

    do {
      used[j0] = true;
      const i0 = p[j0];
      let delta = Infinity;
      let j1 = 0;

      for (let j = 1; j <= cols; j++) {
        if (!used[j]) {
          const cur = cost[i0][j] - u[i0] - v[j];
          if (cur < minv[j]) {
            minv[j] = cur;
            way[j] = j0;
          }
          if (minv[j] < delta) {
            delta = minv[j];
            j1 = j;
          }
        }
      }

      for (let j = 0; j <= cols; j++) {
        if (used[j]) {
          u[p[j]] += delta;
          v[j] -= delta;
        } else {
          minv[j] -= delta;
        }
      }
      j0 = j1;
    } while (p[j0] !== 0);

    do {
      const j1 = way[j0];
      p[j0] = p[j1];
      j0 = j1;
    } while (j0 !== 0);
  }

  const result = Array(n).fill(-1);
  for (let j = 1; j <= cols; j++) {
    if (p[j] > 0) {
      if (transposed) {
        result[j - 1] = p[j] - 1;
      } else {
        result[p[j] - 1] = j - 1;
      }
    }
  }
  return result;
}

/**
 * Ranks candidate players by suitability & role rating for a specific pitch slot.
 */
export function scorePlayerForSlot(
  player: SquadRow,
  slot: Slot,
  roleId: TacticalRole | null | undefined,
  roleRatings: Record<number, Record<TacticalRole, number>> | undefined,
  oopRoleId?: TacticalRole | null,
  fitEntry?: SlotFit,
): number {
  return Math.round(computeSelectionScore(player, slot, roleId, oopRoleId, roleRatings, fitEntry));
}

/**
 * Computes the globally optimal XI via exact Hungarian assignment plus a balanced
 * 7-man bench (1 GK + DEF/MID/ATT cover, then best remaining players).
 */
export function computeBestLineupAndBench(
  slots: Slot[],
  plans: { role: TacticalRole; oop_role?: TacticalRole | null }[],
  squad: SquadRow[],
  roleRatings: Record<number, Record<TacticalRole, number>> | undefined,
  benchSize = 7,
  fitList?: SlotFit[],
): { lineup: (number | null)[]; bench: number[] } {
  const available = squad.filter((p) => !p.loaned_to && p.injury_days === 0 && p.suspended === 0 && !p.on_leave_until);
  const lineup: (number | null)[] = slots.map(() => null);

  if (available.length === 0 || slots.length === 0) {
    return { lineup, bench: [] };
  }

  const fitBySlot = new Map<number, SlotFit>();
  if (fitList) {
    for (const f of fitList) fitBySlot.set(f.slot, f);
  }

  // Build exact slots x available weight matrix and solve globally
  const weights: number[][] = slots.map((slot, sIdx) => {
    const plan = plans[sIdx];
    const fitEntry = fitBySlot.get(sIdx);
    return available.map((player) =>
      computeSelectionScore(player, slot, plan?.role, plan?.oop_role, roleRatings, fitEntry),
    );
  });

  const assignment = solveMaxWeightAssignment(weights);
  const used = new Set<number>();

  assignment.forEach((pIdx, sIdx) => {
    if (pIdx >= 0 && pIdx < available.length) {
      const player = available[pIdx];
      // Guardrail: never force an outfield player into GK or GK into outfield if better not assigned
      if (weights[sIdx][pIdx] > -150) {
        lineup[sIdx] = player.id;
        used.add(player.id);
      }
    }
  });

  // Balanced bench: 1 GK, plus at least 1 DEF, 1 MID, 1 ATT where available, then highest effective ability
  const remaining = available
    .filter((p) => !used.has(p.id))
    .sort((a, b) => b.ability * conditionMultiplier(b.condition) - a.ability * conditionMultiplier(a.condition));

  const bench: number[] = [];
  const takeBenchMatch = (pred: (p: SquadRow) => boolean) => {
    if (bench.length >= benchSize) return;
    const hit = remaining.find((p) => !used.has(p.id) && pred(p));
    if (hit) {
      bench.push(hit.id);
      used.add(hit.id);
    }
  };

  takeBenchMatch((p) => p.position === "GK");
  takeBenchMatch((p) => positionGroupForFilter(p.position) === "DEF");
  takeBenchMatch((p) => positionGroupForFilter(p.position) === "MID");
  takeBenchMatch((p) => positionGroupForFilter(p.position) === "ATT");

  for (const p of remaining) {
    if (bench.length >= benchSize) break;
    if (!used.has(p.id) && p.position !== "GK") {
      bench.push(p.id);
      used.add(p.id);
    }
  }
  // If bench still has space and only extra GKs remain, top up
  for (const p of remaining) {
    if (bench.length >= benchSize) break;
    if (!used.has(p.id)) {
      bench.push(p.id);
      used.add(p.id);
    }
  }

  return { lineup, bench };
}

export interface RightClickMatchResult {
  slotIndex: number;
  suitability: V4SlotSuitability;
  score: number;
}

/**
 * Right-click workflow helper (Sub or Reserve -> Best Empty XI Slot):
 * Evaluates all currently empty Starting XI slots and returns the most suitable
 * open slot for `player`, respecting GK <-> outfield guardrails and availability.
 */
export function findBestEmptySlotForPlayer(
  player: SquadRow,
  slots: Slot[],
  lineup: (number | null)[],
  plans: { role: TacticalRole; oop_role?: TacticalRole | null }[],
  roleRatings: Record<number, Record<TacticalRole, number>> | undefined,
  fitList?: SlotFit[],
): RightClickMatchResult | null {
  if (player.loaned_to || player.injury_days > 0 || player.suspended > 0 || player.on_leave_until) return null;

  const fitBySlot = new Map<number, SlotFit>();
  if (fitList) {
    for (const f of fitList) fitBySlot.set(f.slot, f);
  }

  let best: RightClickMatchResult | null = null;
  for (let idx = 0; idx < slots.length; idx++) {
    if (lineup[idx] !== null && lineup[idx] !== undefined) continue;
    const slot = slots[idx];
    // Strict GK <-> outfield guardrail
    if ((player.position === "GK") !== (slot.position === "GK")) continue;

    const plan = plans[idx];
    const fitEntry = fitBySlot.get(idx);
    const score = computeSelectionScore(player, slot, plan?.role, plan?.oop_role, roleRatings, fitEntry);
    const suitability = evaluateSlotSuitability(player, slot, plan?.role, roleRatings, fitEntry);

    if (!best || score > best.score || (score === best.score && suitability.score > best.suitability.score)) {
      best = { slotIndex: idx, suitability, score };
    }
  }
  return best;
}

export interface RightClickPlayerResult {
  player: SquadRow;
  suitability: V4SlotSuitability;
  score: number;
}

/**
 * Right-click workflow helper (Empty Pitch Slot -> Best Available Sub/Reserve):
 * Finds the best available player not currently in `lineup` (searching substitutes
 * and reserves) for `slotIndex`, respecting GK <-> outfield guardrails.
 */
export function findBestAvailablePlayerForSlot(
  slotIndex: number,
  slots: Slot[],
  lineup: (number | null)[],
  plans: { role: TacticalRole; oop_role?: TacticalRole | null }[],
  squad: SquadRow[],
  roleRatings: Record<number, Record<TacticalRole, number>> | undefined,
  fitList?: SlotFit[],
): RightClickPlayerResult | null {
  const slot = slots[slotIndex];
  if (!slot) return null;

  const inLineup = new Set<number>();
  for (const id of lineup) if (id !== null && id !== undefined) inLineup.add(id);

  const plan = plans[slotIndex];
  const fitEntry = fitList?.find((f) => f.slot === slotIndex);

  let best: RightClickPlayerResult | null = null;
  for (const player of squad) {
    if (inLineup.has(player.id)) continue;
    if (player.loaned_to || player.injury_days > 0 || player.suspended > 0 || player.on_leave_until) continue;
    // Strict GK <-> outfield guardrail
    if ((player.position === "GK") !== (slot.position === "GK")) continue;

    const score = computeSelectionScore(player, slot, plan?.role, plan?.oop_role, roleRatings, fitEntry);
    const suitability = evaluateSlotSuitability(player, slot, plan?.role, roleRatings, fitEntry);

    if (!best || score > best.score || (score === best.score && suitability.score > best.suitability.score)) {
      best = { player, suitability, score };
    }
  }
  return best;
}
