export type LabRoomId = "office" | "training_ground";
export type LabTimeOfDay = "morning" | "afternoon" | "night";
export type LabWeather = "clear" | "rain";
export type LabViewMode = "split" | "pure" | "hybrid";
export type LabFormationKey = "4-2-3-1" | "4-3-3" | "3-4-2-1";

export interface LabClubTheme {
  id: string;
  name: string;
  shortCode: string;
  stadium: string;
  nextOpponent: string;
  nextKickoff: string;
  primary: string;
  secondary: string;
  accent: string;
  trustPct: number;
  unreadInbox: number;
  kickfeedBuzz: number;
  leaguePos: number;
  squadFitness: number;
  knocks: number;
  /** Recent league position history (1 = top, 20 = bottom) for sparkline. */
  posTrend: number[];
  form: ("W" | "D" | "L")[];
}

export interface FormationNode {
  role: string;
  /** Normalized 0..100 across pitch width/height (top = attack, bottom = GK). */
  x: number;
  y: number;
}

export interface FormationSpec {
  label: LabFormationKey;
  nodes: FormationNode[];
  /** Index pairs into `nodes` representing animated tactical passing lanes. */
  lanes: [number, number][];
}

export interface SceneActionEvent {
  room: LabRoomId;
  approach: "pure" | "hybrid";
  hotspotId: string;
  title: string;
  destination: string;
  detail: string;
}

export interface TimePalette {
  id: LabTimeOfDay;
  label: string;
  clock: string;
  skyTop: string;
  skyMid: string;
  skyBottom: string;
  sunOpacity: number;
  starsOpacity: number;
  floodlightsOn: boolean;
  deskLampOn: boolean;
  hybridOverlayTint: string;
  hybridOverlayOpacity: number;
}

export const CLUB_THEMES: LabClubTheme[] = [
  {
    id: "chelsea",
    name: "Chelsea",
    shortCode: "CHE",
    stadium: "Stamford Bridge",
    nextOpponent: "Burnley (H)",
    nextKickoff: "Sat 15:00",
    primary: "#034694",
    secondary: "#ffffff",
    accent: "#38bdf8",
    trustPct: 68,
    unreadInbox: 6,
    kickfeedBuzz: 14,
    leaguePos: 4,
    squadFitness: 94,
    knocks: 2,
    posTrend: [7, 6, 5, 5, 4, 4],
    form: ["W", "W", "D", "W", "W"],
  },
  {
    id: "liverpool",
    name: "Liverpool",
    shortCode: "LIV",
    stadium: "Anfield",
    nextOpponent: "Aston Villa (A)",
    nextKickoff: "Sun 16:30",
    primary: "#c8102e",
    secondary: "#f6eb61",
    accent: "#f87171",
    trustPct: 84,
    unreadInbox: 4,
    kickfeedBuzz: 22,
    leaguePos: 2,
    squadFitness: 97,
    knocks: 1,
    posTrend: [4, 3, 2, 2, 1, 2],
    form: ["W", "W", "W", "D", "W"],
  },
  {
    id: "dortmund",
    name: "Borussia Dortmund",
    shortCode: "BVB",
    stadium: "Signal Iduna Park",
    nextOpponent: "RB Leipzig (H)",
    nextKickoff: "Sat 18:30",
    primary: "#eab308",
    secondary: "#111827",
    accent: "#fde047",
    trustPct: 76,
    unreadInbox: 9,
    kickfeedBuzz: 18,
    leaguePos: 3,
    squadFitness: 91,
    knocks: 3,
    posTrend: [6, 5, 4, 3, 3, 3],
    form: ["W", "D", "W", "W", "L"],
  },
  {
    id: "arsenal",
    name: "Arsenal",
    shortCode: "ARS",
    stadium: "Emirates Stadium",
    nextOpponent: "Tottenham (H)",
    nextKickoff: "Sun 14:00",
    primary: "#ef0107",
    secondary: "#ffffff",
    accent: "#fbbf24",
    trustPct: 88,
    unreadInbox: 5,
    kickfeedBuzz: 31,
    leaguePos: 1,
    squadFitness: 96,
    knocks: 0,
    posTrend: [2, 2, 1, 1, 1, 1],
    form: ["W", "W", "W", "W", "D"],
  },
];

export const FORMATIONS: Record<LabFormationKey, FormationSpec> = {
  "4-2-3-1": {
    label: "4-2-3-1",
    nodes: [
      { role: "GK", x: 50, y: 90 },
      { role: "LB", x: 16, y: 73 },
      { role: "CB", x: 38, y: 76 },
      { role: "CB", x: 62, y: 76 },
      { role: "RB", x: 84, y: 73 },
      { role: "DM", x: 36, y: 57 },
      { role: "DM", x: 64, y: 57 },
      { role: "LW", x: 18, y: 36 },
      { role: "AM", x: 50, y: 38 },
      { role: "RW", x: 82, y: 36 },
      { role: "ST", x: 50, y: 17 },
    ],
    lanes: [
      [2, 5],
      [5, 8],
      [8, 9],
      [9, 10],
      [6, 7],
      [7, 10],
    ],
  },
  "4-3-3": {
    label: "4-3-3",
    nodes: [
      { role: "GK", x: 50, y: 90 },
      { role: "LB", x: 16, y: 73 },
      { role: "CB", x: 38, y: 76 },
      { role: "CB", x: 62, y: 76 },
      { role: "RB", x: 84, y: 73 },
      { role: "CM", x: 28, y: 53 },
      { role: "DM", x: 50, y: 60 },
      { role: "CM", x: 72, y: 53 },
      { role: "LW", x: 20, y: 24 },
      { role: "ST", x: 50, y: 16 },
      { role: "RW", x: 80, y: 24 },
    ],
    lanes: [
      [6, 5],
      [6, 7],
      [5, 8],
      [7, 10],
      [8, 9],
      [10, 9],
    ],
  },
  "3-4-2-1": {
    label: "3-4-2-1",
    nodes: [
      { role: "GK", x: 50, y: 90 },
      { role: "CB", x: 24, y: 76 },
      { role: "CB", x: 50, y: 78 },
      { role: "CB", x: 76, y: 76 },
      { role: "LWB", x: 14, y: 52 },
      { role: "CM", x: 38, y: 56 },
      { role: "CM", x: 62, y: 56 },
      { role: "RWB", x: 86, y: 52 },
      { role: "AM", x: 34, y: 33 },
      { role: "AM", x: 66, y: 33 },
      { role: "ST", x: 50, y: 16 },
    ],
    lanes: [
      [2, 5],
      [5, 8],
      [6, 7],
      [7, 9],
      [8, 10],
      [9, 10],
    ],
  },
};

export const TIME_PALETTES: Record<LabTimeOfDay, TimePalette> = {
  morning: {
    id: "morning",
    label: "Morning",
    clock: "08:30",
    skyTop: "#1d5fa3",
    skyMid: "#5b9bd5",
    skyBottom: "#c9e2f5",
    sunOpacity: 0.92,
    starsOpacity: 0,
    floodlightsOn: false,
    deskLampOn: false,
    hybridOverlayTint: "#dbeafe",
    hybridOverlayOpacity: 0.16,
  },
  afternoon: {
    id: "afternoon",
    label: "Afternoon",
    clock: "15:15",
    skyTop: "#1e3a6d",
    skyMid: "#c26d47",
    skyBottom: "#f5b971",
    sunOpacity: 0.72,
    starsOpacity: 0.12,
    floodlightsOn: false,
    deskLampOn: false,
    hybridOverlayTint: "#f59e0b",
    hybridOverlayOpacity: 0.14,
  },
  night: {
    id: "night",
    label: "Night",
    clock: "20:30",
    skyTop: "#050b18",
    skyMid: "#0d1b34",
    skyBottom: "#172d4d",
    sunOpacity: 0,
    starsOpacity: 0.88,
    floodlightsOn: true,
    deskLampOn: true,
    hybridOverlayTint: "#060e20",
    hybridOverlayOpacity: 0.32,
  },
};

export function getClubTheme(id: string): LabClubTheme {
  return CLUB_THEMES.find((c) => c.id === id) ?? CLUB_THEMES[0];
}

export function getTimePalette(time: LabTimeOfDay): TimePalette {
  return TIME_PALETTES[time];
}

export function getFormationSpec(key: LabFormationKey): FormationSpec {
  return FORMATIONS[key];
}

export function isFloodlit(time: LabTimeOfDay): boolean {
  return TIME_PALETTES[time].floodlightsOn;
}

export function sparklinePoints(trend: number[], x0: number, y0: number, w: number, h: number): string {
  if (trend.length === 0) return "";
  const minPos = 1;
  const maxPos = 12;
  return trend
    .map((pos, idx) => {
      const t = trend.length === 1 ? 0.5 : idx / (trend.length - 1);
      const clamped = Math.min(maxPos, Math.max(minPos, pos));
      const norm = (clamped - minPos) / (maxPos - minPos);
      const x = x0 + t * w;
      const y = y0 + norm * h;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}
