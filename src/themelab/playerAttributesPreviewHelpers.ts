export type AttrLayoutVariant = "cards" | "unified";
export type AttrNumberStyle = "badges" | "clean";
export type AttrScaleMode = "20" | "100";
export type AttrTier = "elite" | "good" | "mid" | "low";
export type TrendKind = "strong-up" | "up" | "down" | "strong-down" | null;
export type PdsDisplayOption = "clean-badge" | "micro-delta";
export type PdsBoostState = "none" | "gold" | "up" | "down";

export interface PreviewPdsChip {
  id: string;
  name: string;
  good: boolean;
  summary: string;
}

export interface PreviewAttrEntry {
  key: string;
  label: string;
  /** Base value on a 1–20 FM scale. */
  val20: number;
  /**
   * Optional active PDS modifier on the 1–100 scale (e.g. +10 lifts an attribute
   * by ~+2 on 1–20; pushing effective > 100 triggers `pds-gold`).
   */
  pdsDelta100?: number;
  /** Optional PDS state name explaining the modifier in tooltips. */
  pdsSource?: string;
  trend?: TrendKind;
  tip?: string;
}

export interface PreviewRoleOption {
  id: string;
  name: string;
  suitability: number;
  stars: number;
  description: string;
  keyAttrs: string[];
  prefAttrs: string[];
}

export interface PreviewPitchNode {
  pos: string;
  label: string;
  x: number;
  y: number;
  level: "natural" | "accomplished" | "competent";
  suitability: number;
}

export interface PreviewPlayerData {
  id: string;
  shortTag: string;
  name: string;
  shirtNumber: number;
  posCode: string;
  posFull: string;
  alsoPositions?: string[];
  club: string;
  clubCode: string;
  clubPrimary: string;
  clubSecondary: string;
  nationCode: string;
  nationName: string;
  age: number;
  isGk: boolean;
  heightCm: number;
  weightKg: number;
  leftFoot: number;
  rightFoot: number;
  preferredFoot: string;
  reputation: string;
  personality: string;
  personalitySub: string;
  mediaDescription: string;
  languages: string[];
  traits: string[];
  strengths?: string[];
  weaknesses?: string[];
  pdsStates: PreviewPdsChip[];
  pitchNodes: PreviewPitchNode[];
  roles: PreviewRoleOption[];
  columns: {
    leftTitle: string;
    left: PreviewAttrEntry[];
    middleTitle: string;
    middle: PreviewAttrEntry[];
    rightTitle: string;
    right: PreviewAttrEntry[];
    rightSubTitle?: string;
    rightSub?: PreviewAttrEntry[];
  };
}

/**
 * Convert a 1–20 FM base attribute into a 1–100 raw score.
 */
export function val20To100(val20: number): number {
  const clamped = Math.max(1, Math.min(20, Math.round(val20)));
  return Math.min(99, Math.max(5, Math.round(clamped * 5 - 2)));
}

/**
 * Convert a 1–20 FM attribute into display text for either 0–20 or 0–100 scale.
 */
export function formatPreviewAttr(val20: number, scale: AttrScaleMode): string {
  const clamped = Math.max(1, Math.min(20, Math.round(val20)));
  if (scale === "20") return String(clamped);
  return String(val20To100(clamped));
}

/**
 * Format a raw 1–130 effective score (which may exceed 100 under PDS gold over-cap)
 * for either 0–20 FM or 0–100 scale.
 */
export function formatRawScore(raw100: number, scale: AttrScaleMode): string {
  if (scale === "100") return String(Math.round(raw100));
  if (raw100 > 100) {
    const over = Math.max(20, Math.round(raw100 / 5));
    return over > 20 ? `${over}` : "20+";
  }
  const v20 = Math.max(1, Math.min(20, Math.round((raw100 + 2) / 5)));
  return String(v20);
}

export interface ResolvedPdsAttr {
  displayVal: string;
  baseVal: string;
  tier: AttrTier;
  pdsState: PdsBoostState;
  deltaText: string | null;
  pdsTooltip: string | null;
}

/**
 * Resolve displayed attribute value, tier, PDS badge state (gold/up/down),
 * and micro-delta string cleanly separated from training trend arrows.
 */
export function resolvePdsAttr(
  attr: PreviewAttrEntry,
  scale: AttrScaleMode,
  showPdsLive: boolean,
): ResolvedPdsAttr {
  const base100 = val20To100(attr.val20);
  const delta100 = showPdsLive ? (attr.pdsDelta100 ?? 0) : 0;
  const eff100 = Math.max(5, base100 + delta100);

  const baseVal = formatRawScore(base100, scale);
  const displayVal = formatRawScore(eff100, scale);

  const eff20ForTier = eff100 > 100 ? 20 : Math.max(1, Math.min(20, Math.round((eff100 + 2) / 5)));
  const tier = attrTierFrom20(eff20ForTier);

  if (delta100 === 0) {
    return {
      displayVal,
      baseVal,
      tier,
      pdsState: "none",
      deltaText: null,
      pdsTooltip: null,
    };
  }

  const pdsState: PdsBoostState =
    eff100 > 100 ? "gold" : delta100 > 0 ? "up" : "down";

  let deltaNum: number;
  if (scale === "100") {
    deltaNum = Math.round(delta100);
  } else {
    const rawDiff20 = Math.round(delta100 / 5);
    deltaNum = rawDiff20 === 0 ? (delta100 > 0 ? 1 : -1) : rawDiff20;
  }
  const sign = deltaNum > 0 ? "+" : "";
  const deltaText = `${sign}${deltaNum}`;
  const stateTag = attr.pdsSource ? ` · ${attr.pdsSource}` : "";
  const capHint = pdsState === "gold" ? " (Over-cap)" : "";
  const pdsTooltip = `PDS Live: ${displayVal} (Base ${baseVal}, ${deltaText}${stateTag})${capHint}`;

  return {
    displayVal,
    baseVal,
    tier,
    pdsState,
    deltaText,
    pdsTooltip,
  };
}

/**
 * Tier thresholds aligned with FM24-style visual hierarchy:
 * 16–20 elite, 13–15 good, 10–12 mid, <=9 low.
 */
export function attrTierFrom20(val20: number): AttrTier {
  if (val20 >= 16) return "elite";
  if (val20 >= 13) return "good";
  if (val20 >= 10) return "mid";
  return "low";
}

export function trendMeta(trend?: TrendKind): { sym: string; label: string } | null {
  switch (trend) {
    case "strong-up":
      return { sym: "▲", label: "Training: rising strongly" };
    case "up":
      return { sym: "↗", label: "Training: rising" };
    case "down":
      return { sym: "↘", label: "Training: dipping" };
    case "strong-down":
      return { sym: "▼", label: "Training: declining sharply" };
    default:
      return null;
  }
}

export function resolveRoleHighlight(
  roles: PreviewRoleOption[],
  activeRoleId: string,
): { keySet: Set<string>; prefSet: Set<string>; activeRole: PreviewRoleOption | null } {
  const activeRole = roles.find((r) => r.id === activeRoleId) ?? null;
  if (!activeRole) {
    return { keySet: new Set(), prefSet: new Set(), activeRole: null };
  }
  return {
    keySet: new Set(activeRole.keyAttrs),
    prefSet: new Set(activeRole.prefAttrs),
    activeRole,
  };
}

export const PREVIEW_PLAYERS: PreviewPlayerData[] = [
  {
    id: "gk-sample",
    shortTag: "Goalkeeper (Your Screenshot)",
    name: "M. Alcaraz",
    shirtNumber: 1,
    posCode: "GK",
    posFull: "Goalkeeper",
    club: "North London FC",
    clubCode: "NLD",
    clubPrimary: "#dc2626",
    clubSecondary: "#ffffff",
    nationCode: "ENG",
    nationName: "England",
    age: 26,
    isGk: true,
    heightCm: 195,
    weightKg: 90,
    leftFoot: 36,
    rightFoot: 95,
    preferredFoot: "Right",
    reputation: "Worldwide",
    personality: "Model professional",
    personalitySub: "Driven to reach the top · Loyal to the club",
    mediaDescription: "Shot-stopping goalkeeper",
    languages: ["English"],
    traits: ["Comes off his line", "Plays short simple passes"],
    pdsStates: [
      {
        id: "in-the-zone",
        name: "In the Zone",
        good: true,
        summary: "3 straight clean sheets lifting shot-stopping & mental sharpness",
      },
      {
        id: "heavy-legs",
        name: "Heavy Legs",
        good: false,
        summary: "Congested fixture schedule slightly dipping acceleration & strength",
      },
    ],
    pitchNodes: [
      { pos: "GK", label: "Goalkeeper", x: 10, y: 50, level: "natural", suitability: 94 },
    ],
    roles: [
      {
        id: "gk",
        name: "Goalkeeper",
        suitability: 94,
        stars: 4.5,
        description: "Traditional shot-stopper focused on command of the box and safe distribution.",
        keyAttrs: ["handling", "reflexes", "positioning_gk"],
        prefAttrs: ["command", "one_on_ones", "aerial_reach", "concentration"],
      },
      {
        id: "sk",
        name: "Sweeper keeper",
        suitability: 89,
        stars: 4,
        description: "Proactively sweeps behind a high defensive line and initiates quick counter-attacks.",
        keyAttrs: ["rushing_out", "one_on_ones", "reflexes", "anticipation"],
        prefAttrs: ["passing", "first_touch", "composure", "acceleration"],
      },
      {
        id: "lhk",
        name: "Line-holding keeper",
        suitability: 84,
        stars: 4,
        description: "Stays anchored near the goal line to maximize reaction time against close finishes.",
        keyAttrs: ["reflexes", "handling", "positioning_gk", "agility"],
        prefAttrs: ["concentration", "decisions", "bravery"],
      },
      {
        id: "nnk",
        name: "No-nonsense keeper",
        suitability: 82,
        stars: 4,
        description: "Prioritizes clean clearances, aerial dominance, and zero-risk distribution.",
        keyAttrs: ["aerial_reach", "command", "kicking", "handling"],
        prefAttrs: ["bravery", "jumping", "strength"],
      },
      {
        id: "bpk",
        name: "Ball-playing keeper",
        suitability: 76,
        stars: 3.5,
        description: "Acts as an extra centre-back in build-up, splitting lines with composed passes.",
        keyAttrs: ["passing", "first_touch", "composure", "vision"],
        prefAttrs: ["decisions", "throwing", "kicking", "technique"],
      },
    ],
    columns: {
      leftTitle: "GOALKEEPING",
      left: [
        { key: "aerial_reach", label: "Aerial reach", val20: 15 },
        { key: "command", label: "Command of area", val20: 15, pdsDelta100: 10, pdsSource: "In the Zone" },
        { key: "communication", label: "Communication", val20: 13 },
        { key: "eccentricity", label: "Eccentricity", val20: 6 },
        { key: "first_touch", label: "First touch", val20: 11, trend: "up" },
        { key: "handling", label: "Handling", val20: 14, trend: "up", pdsDelta100: 10, pdsSource: "In the Zone" },
        { key: "kicking", label: "Kicking", val20: 13 },
        { key: "one_on_ones", label: "One on ones", val20: 18, pdsDelta100: 14, pdsSource: "In the Zone" },
        { key: "passing", label: "Passing", val20: 12, trend: "up" },
        { key: "punching", label: "Punching (Tendency)", val20: 7 },
        { key: "reflexes", label: "Reflexes", val20: 19, pdsDelta100: 13, pdsSource: "In the Zone" },
        { key: "rushing_out", label: "Rushing Out (Tendency)", val20: 20 },
        { key: "throwing", label: "Throwing", val20: 14 },
        { key: "positioning_gk", label: "Positioning (GK)", val20: 12 },
      ],
      middleTitle: "MENTAL",
      middle: [
        { key: "aggression", label: "Aggression", val20: 7, trend: "up" },
        { key: "anticipation", label: "Anticipation", val20: 13, pdsDelta100: 10, pdsSource: "In the Zone" },
        { key: "bravery", label: "Bravery", val20: 16, trend: "down" },
        { key: "composure", label: "Composure", val20: 14, trend: "up", pdsDelta100: 10, pdsSource: "In the Zone" },
        { key: "concentration", label: "Concentration", val20: 12, trend: "up", pdsDelta100: -10, pdsSource: "Heavy Legs" },
        { key: "decisions", label: "Decisions", val20: 13, trend: "down" },
        { key: "determination", label: "Determination", val20: 9, trend: "up" },
        { key: "flair", label: "Flair", val20: 6 },
        { key: "leadership", label: "Leadership", val20: 14, trend: "up" },
        { key: "off_ball", label: "Off ball", val20: 11 },
        { key: "positioning", label: "Positioning", val20: 12, trend: "down" },
        { key: "teamwork", label: "Teamwork", val20: 13, trend: "up" },
        { key: "vision", label: "Vision", val20: 10 },
        { key: "work_rate", label: "Work rate", val20: 13, trend: "up" },
      ],
      rightTitle: "PHYSICAL",
      right: [
        { key: "acceleration", label: "Acceleration", val20: 11, trend: "up", pdsDelta100: -10, pdsSource: "Heavy Legs" },
        { key: "agility", label: "Agility", val20: 16, trend: "up" },
        { key: "balance", label: "Balance", val20: 13 },
        { key: "jumping", label: "Jumping", val20: 12, trend: "up" },
        { key: "natural_fitness", label: "Natural fitness", val20: 13, trend: "up" },
        { key: "pace", label: "Pace", val20: 12 },
        { key: "stamina", label: "Stamina", val20: 12, trend: "up", pdsDelta100: -10, pdsSource: "Heavy Legs" },
        { key: "strength", label: "Strength", val20: 12, trend: "down", pdsDelta100: -5, pdsSource: "Heavy Legs" },
      ],
      rightSubTitle: "TECHNICAL",
      rightSub: [
        { key: "free_kicks", label: "Free kick taking", val20: 11, trend: "up" },
        { key: "penalties", label: "Penalty taking", val20: 10 },
        { key: "technique", label: "Technique", val20: 11 },
      ],
    },
  },
  {
    id: "outfield-sample",
    shortTag: "Outfield · Inside Forward",
    name: "B. Saka-Reid",
    shirtNumber: 7,
    posCode: "RW",
    posFull: "Right Winger",
    alsoPositions: ["AM", "LW"],
    club: "North London FC",
    clubCode: "NLD",
    clubPrimary: "#dc2626",
    clubSecondary: "#ffffff",
    nationCode: "ENG",
    nationName: "England",
    age: 23,
    isGk: false,
    heightCm: 178,
    weightKg: 72,
    leftFoot: 94,
    rightFoot: 62,
    preferredFoot: "Left",
    reputation: "Worldwide",
    personality: "Resolute",
    personalitySub: "Driven · High work ethic",
    mediaDescription: "Explosive inverted winger",
    languages: ["English", "French"],
    traits: ["Cuts inside from right wing", "Plays one-twos", "Curls ball"],
    strengths: ["Dribbling", "Acceleration", "Decisions"],
    weaknesses: ["Jumping", "Tackling"],
    pdsStates: [
      {
        id: "hot-streak",
        name: "Hot Streak",
        good: true,
        summary: "5 goals in 4 games supercharging dribbling, finishing & flair",
      },
      {
        id: "transfer-noise",
        name: "Media Scrutiny",
        good: false,
        summary: "Rival transfer rumours slightly affecting concentration",
      },
    ],
    pitchNodes: [
      { pos: "RW", label: "Right Winger", x: 76, y: 78, level: "natural", suitability: 95 },
      { pos: "AM", label: "Attacking Midfield", x: 70, y: 50, level: "accomplished", suitability: 84 },
      { pos: "LW", label: "Left Winger", x: 76, y: 22, level: "competent", suitability: 74 },
    ],
    roles: [
      {
        id: "if",
        name: "Inside forward",
        suitability: 95,
        stars: 4.5,
        description: "Cuts diagonally onto his stronger foot to shoot or combine inside the box.",
        keyAttrs: ["dribbling", "finishing", "first_touch", "acceleration", "off_ball"],
        prefAttrs: ["technique", "flair", "agility", "composure"],
      },
      {
        id: "iw",
        name: "Inverted winger",
        suitability: 92,
        stars: 4.5,
        description: "Creates overloads in the half-space and delivers in-swinging crosses.",
        keyAttrs: ["dribbling", "passing", "crossing", "technique", "vision"],
        prefAttrs: ["decisions", "first_touch", "acceleration", "agility"],
      },
      {
        id: "w",
        name: "Winger",
        suitability: 86,
        stars: 4,
        description: "Hugs the touchline to beat his marker on the outside and stretch defences.",
        keyAttrs: ["crossing", "dribbling", "pace", "acceleration"],
        prefAttrs: ["stamina", "off_ball", "technique"],
      },
      {
        id: "ap",
        name: "Advanced playmaker",
        suitability: 84,
        stars: 4,
        description: "Drifts centrally to dictate final-third tempo and thread key passes.",
        keyAttrs: ["passing", "vision", "decisions", "first_touch", "technique"],
        prefAttrs: ["composure", "flair", "off_ball"],
      },
    ],
    columns: {
      leftTitle: "TECHNICAL",
      left: [
        { key: "corners", label: "Corners", val20: 15 },
        { key: "crossing", label: "Crossing", val20: 16, trend: "up" },
        { key: "dribbling", label: "Dribbling", val20: 18, trend: "strong-up", pdsDelta100: 16, pdsSource: "Hot Streak" },
        { key: "finishing", label: "Finishing", val20: 15, trend: "up", pdsDelta100: 10, pdsSource: "Hot Streak" },
        { key: "first_touch", label: "First touch", val20: 17 },
        { key: "free_kicks", label: "Free kick taking", val20: 14 },
        { key: "heading", label: "Heading", val20: 8 },
        { key: "long_shots", label: "Long shots", val20: 14 },
        { key: "marking", label: "Marking", val20: 9 },
        { key: "passing", label: "Passing", val20: 16, trend: "up" },
        { key: "penalties", label: "Penalty taking", val20: 15 },
        { key: "tackling", label: "Tackling", val20: 10 },
        { key: "technique", label: "Technique", val20: 17, pdsDelta100: 10, pdsSource: "Hot Streak" },
      ],
      middleTitle: "MENTAL",
      middle: [
        { key: "aggression", label: "Aggression", val20: 11 },
        { key: "anticipation", label: "Anticipation", val20: 15, trend: "up" },
        { key: "bravery", label: "Bravery", val20: 13 },
        { key: "composure", label: "Composure", val20: 16, pdsDelta100: 10, pdsSource: "Hot Streak" },
        { key: "concentration", label: "Concentration", val20: 14, pdsDelta100: -10, pdsSource: "Media Scrutiny" },
        { key: "decisions", label: "Decisions", val20: 16, trend: "up" },
        { key: "determination", label: "Determination", val20: 17 },
        { key: "flair", label: "Flair", val20: 17, pdsDelta100: 10, pdsSource: "Hot Streak" },
        { key: "leadership", label: "Leadership", val20: 12 },
        { key: "off_ball", label: "Off ball", val20: 16, trend: "up" },
        { key: "positioning", label: "Positioning", val20: 11 },
        { key: "teamwork", label: "Teamwork", val20: 16, pdsDelta100: -5, pdsSource: "Media Scrutiny" },
        { key: "vision", label: "Vision", val20: 15, trend: "up" },
        { key: "work_rate", label: "Work rate", val20: 16 },
      ],
      rightTitle: "PHYSICAL",
      right: [
        { key: "acceleration", label: "Acceleration", val20: 18, trend: "up", pdsDelta100: 14, pdsSource: "Hot Streak" },
        { key: "agility", label: "Agility", val20: 17 },
        { key: "balance", label: "Balance", val20: 16 },
        { key: "jumping", label: "Jumping", val20: 8, trend: "down" },
        { key: "natural_fitness", label: "Natural fitness", val20: 16 },
        { key: "pace", label: "Pace", val20: 17 },
        { key: "stamina", label: "Stamina", val20: 16, trend: "up" },
        { key: "strength", label: "Strength", val20: 12 },
      ],
    },
  },
];
