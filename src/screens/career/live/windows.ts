/**
 * The match screen's windows: which panels show, where (as tabs in the left
 * column, stacked in the right column, or hidden), in what order, and each
 * window's own options. Saved in localStorage "fsw.match.windows".
 */

export type WinId = "commentary" | "events" | "stats" | "ratings" | "table" | "team" | "opposition" | "scores" | "momentum" | "touchline" | "venue";
export type Place = "left" | "right" | "off";

export interface WinOpts {
  /** Stats: rows to show (labels); empty = all. */
  rows?: string[];
  /** Stats: show goals, cards and changes under the bars. */
  facts?: boolean;
  /** Players: whose players. */
  side?: "both" | "mine" | "theirs";
  /** League table: the whole table, or the places around your club. */
  around?: boolean;
  /** Scores: every match today, or only your competition. */
  mine?: boolean;
  /** Team windows: columns. */
  energy?: boolean;
  rating?: boolean;
  role?: boolean;
  /** Momentum: minutes to look back over. */
  span?: number;
}

export interface WinPref {
  id: WinId;
  place: Place;
  opts: WinOpts;
}

export interface WinInfo {
  id: WinId;
  /** Tab or panel title. */
  label: string;
  /** Short tab name. */
  short: string;
  tip: string;
  place: Place;
  opts: WinOpts;
}

export const STAT_ROWS = ["Possession", "Shots", "On target", "Expected goals", "Passes completed", "Pass accuracy", "Tackles", "Fouls", "Corners", "Cards"];

export const WINDOWS: WinInfo[] = [
  { id: "commentary", label: "Live commentary", short: "Live", tip: "Text commentary: everything, or key moments only", place: "left", opts: {} },
  { id: "events", label: "Events", short: "Events", tip: "Goals, cards, injuries and changes, with replays", place: "left", opts: {} },
  { id: "stats", label: "Match stats", short: "Stats", tip: "Possession, shots, xG, passing and more, side by side", place: "left", opts: { rows: [], facts: true } },
  { id: "ratings", label: "Player ratings", short: "Players", tip: "Every player's rating and energy, heat maps and orders", place: "left", opts: { side: "both" } },
  { id: "table", label: "Live league table", short: "Table", tip: "The league table as it stands, with today's scores", place: "left", opts: { around: false } },
  { id: "team", label: "Your team", short: "Team", tip: "Your players on the pitch: role, energy and rating", place: "right", opts: { energy: true, rating: true, role: true } },
  { id: "opposition", label: "Their team", short: "Them", tip: "The other side's players on the pitch", place: "off", opts: { energy: true, rating: true, role: false } },
  { id: "scores", label: "Scores elsewhere", short: "Scores", tip: "Other matches today, goal by goal", place: "right", opts: { mine: false } },
  { id: "momentum", label: "Momentum", short: "Momentum", tip: "Who has been on top lately: shots, xG, possession and corners over the last few minutes", place: "off", opts: { span: 10 } },
  { id: "touchline", label: "Touchline record", short: "Dugout", tip: "Your warnings and cards today, and what happened around the dugout", place: "off", opts: {} },
  { id: "venue", label: "Venue and conditions", short: "Venue", tip: "Stadium, competition, weather, pitch and the referee", place: "right", opts: {} },
];

export const info = (id: WinId) => WINDOWS.find((w) => w.id === id)!;

const KEY = "fsw.match.windows";

const defaults = (): WinPref[] => WINDOWS.map((w) => ({ id: w.id, place: w.place, opts: { ...w.opts } }));

/** Ready-made layouts. */
export const PRESETS: [string, string, () => WinPref[]][] = [
  ["Default", "Commentary and stats on the left; your team, scores and the venue on the right", defaults],
  [
    "Focus",
    "Just the commentary, and the biggest pitch",
    () => order(defaults(), { commentary: "left" }),
  ],
  [
    "Data",
    "Stats, players and momentum on the left; your team, the table around you and scores on the right",
    () => order(defaults(), { commentary: "left", stats: "left", momentum: "left", ratings: "left", team: "right", table: "right", scores: "right" }, { table: { around: true } }),
  ],
  [
    "Touchline",
    "Commentary, events and your touchline record; both teams and scores on the right",
    () => order(defaults(), { commentary: "left", events: "left", touchline: "left", team: "right", opposition: "right", scores: "right" }),
  ],
  [
    "Race",
    "The live table and scores up front, for the run-in",
    () => order(defaults(), { table: "left", commentary: "left", scores: "right", team: "right", venue: "right" }, { scores: { mine: true } }),
  ],
];

/** Puts the named windows first, in that order and place; the rest off. */
function order(base: WinPref[], places: Partial<Record<WinId, Place>>, opts: Partial<Record<WinId, WinOpts>> = {}): WinPref[] {
  const named = Object.keys(places) as WinId[];
  const first = named.map((id) => {
    const b = base.find((w) => w.id === id)!;
    return { ...b, place: places[id]!, opts: { ...b.opts, ...(opts[id] ?? {}) } };
  });
  const rest = base.filter((w) => !named.includes(w.id)).map((w) => ({ ...w, place: "off" as Place }));
  return [...first, ...rest];
}

/** The saved layout, mended: unknown windows dropped, new ones added at their default place. */
export function loadWindows(): WinPref[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "null");
    if (!Array.isArray(v)) return defaults();
    const seen = new Set<WinId>();
    const out: WinPref[] = [];
    for (const x of v) {
      const w = WINDOWS.find((i) => i.id === x?.id);
      if (!w || seen.has(w.id)) continue;
      seen.add(w.id);
      const place: Place = x.place === "left" || x.place === "right" || x.place === "off" ? x.place : w.place;
      out.push({ id: w.id, place, opts: { ...w.opts, ...(typeof x.opts === "object" && x.opts ? x.opts : {}) } });
    }
    for (const w of WINDOWS) if (!seen.has(w.id)) out.push({ id: w.id, place: w.place, opts: { ...w.opts } });
    return out;
  } catch {
    return defaults();
  }
}

export function saveWindows(w: WinPref[]) {
  localStorage.setItem(KEY, JSON.stringify(w));
}

export function resetWindows(): WinPref[] {
  return defaults();
}
