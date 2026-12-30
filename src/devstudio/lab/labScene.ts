// Match Lab scene & atmosphere state (time, stadium, crowd, surface, visual overrides)
// plus pure adapters that turn Match Lab's live/replay state into the LiveStart payload
// expected by the 3D match engine (`useMatchView` / `createStadium`).
import type { Bowl, BowlView, Stand } from "../../facilities/estate/stadium";
import type { LiveStart, MatchMove, MatchPlayer, MatchTrack, MatchVisuals, TeamSheet } from "../../types";
import type { LabConditions, LabView, ReplayView, SlotPlayer, Step, WatchStart, Weather } from "./labTypes";

export type FloodlightMode = "auto" | "on" | "off";
export type PitchSurface = "grass" | "hybrid" | "artificial";
export type AtmosphereLevel = "quiet" | "normal" | "electric" | "cauldron";
export type StadiumKind = "club" | "preset" | "pack" | "custom";

export interface LabClubVenue {
  name: string;
  capacity: number;
  coveredPct: number;
  bowl?: BowlView;
  stadiumAsset?: string;
  stadiumId?: number;
  stadiumSourceIds?: Record<string, string>;
  stadiumTown?: string;
  surface?: PitchSurface;
  place?: { nation: string; latitude: number; longitude: number };
}

export interface PlacePreset {
  id: string;
  label: string;
  nation: string;
  latitude: number;
  longitude: number;
}

export interface StadiumPreset {
  id: string;
  label: string;
  capacity: number;
  coveredPct: number;
  style: Bowl["style"];
  bowl: Bowl;
}

export interface LabSceneSettings {
  /** Local kick-off time in minutes after midnight (0..1439). */
  kickoff: number;
  /** Match date (YYYY-MM-DD) used for sun elevation, dusk and moon phase. */
  date: string;
  /** Location preset id for latitude/longitude & timezone. */
  placeId: string;
  /** Floodlights override: auto uses sun altitude + weather, on/off forces lamps. */
  floodlights: FloodlightMode;
  /** Whether stadium comes from a built-in procedural preset, a 3D pack, or custom sliders. */
  stadiumKind: StadiumKind;
  stadiumPresetId: string;
  /** Slug for an installed 3D stadium bundle when stadiumKind === "pack". */
  stadiumAsset: string;
  stadiumName: string;
  /** Custom capacity used when stadiumKind === "custom" (also synced from presets). */
  capacity: number;
  coveredPct: number;
  bowlStyle: Bowl["style"];
  surface: PitchSurface;
  /** Crowd fill percentage (0..100). */
  crowdFillPct: number;
  /** Share of attending crowd that are away fans (0..50%). */
  awaySharePct: number;
  atmosphere: AtmosphereLevel;
  derby: boolean;
  /** Visual-only weather override for live hot-swap without restarting the match. */
  weatherOverride: "match" | Weather;
  /** Optional kit colour overrides for testing kit clash & visuals. */
  kitOverrideHome: string;
  kitOverrideAway: string;
}

export const PLACE_PRESETS: PlacePreset[] = [
  { id: "london", label: "London (51.5°N)", nation: "ENG", latitude: 51.5, longitude: -0.12 },
  { id: "madrid", label: "Madrid (40.4°N)", nation: "ESP", latitude: 40.4, longitude: -3.7 },
  { id: "munich", label: "Munich (48.1°N)", nation: "GER", latitude: 48.1, longitude: 11.58 },
  { id: "milan", label: "Milan (45.5°N)", nation: "ITA", latitude: 45.5, longitude: 9.19 },
  { id: "stockholm", label: "Stockholm (59.3°N)", nation: "SWE", latitude: 59.33, longitude: 18.07 },
  { id: "rio", label: "Rio de Janeiro (22.9°S)", nation: "BRA", latitude: -22.9, longitude: -43.2 },
  { id: "tokyo", label: "Tokyo (35.7°N)", nation: "JPN", latitude: 35.68, longitude: 139.77 },
];

export const KICKOFF_PRESETS: { label: string; minutes: number }[] = [
  { label: "12:30", minutes: 12 * 60 + 30 },
  { label: "15:00", minutes: 15 * 60 },
  { label: "17:30", minutes: 17 * 60 + 30 },
  { label: "19:45", minutes: 19 * 60 + 45 },
  { label: "20:45", minutes: 20 * 60 + 45 },
];

export const DATE_PRESETS: { label: string; date: string }[] = [
  { label: "Summer (Jun 21)", date: "2026-06-21" },
  { label: "Autumn (Oct 18)", date: "2026-10-18" },
  { label: "Winter (Dec 19)", date: "2026-12-19" },
  { label: "Spring (Apr 11)", date: "2026-04-11" },
];

function makeStand(name: string, capacity: number, tiers: number, cover: number, hospitality: boolean): Stand {
  return { name, capacity, tiers, cover, colour: "#1e293b", hospitality };
}

export function buildProceduralBowl(capacity: number, coveredPct: number, style: Bowl["style"]): Bowl {
  const safeCap = Math.max(500, Math.min(110_000, Math.round(capacity)));
  const cover = Math.max(0, Math.min(100, Math.round(coveredPct)));
  const tiers = safeCap >= 55_000 ? 3 : safeCap >= 18_000 ? 2 : 1;
  const sideCap = Math.round(safeCap * 0.31);
  const endCap = Math.max(120, Math.round((safeCap - sideCap * 2) / 2));
  const cornersClosed = style === "arena" || (style === "contemporary" && safeCap >= 24_000);
  const sideCover = cover;
  const endCover = cover >= 65 ? cover : cover >= 25 ? Math.max(0, cover - 20) : 0;
  const mainHosp = safeCap >= 10_000;
  const sideHosp = safeCap >= 32_000;

  return {
    sides: [
      makeStand("South Stand", sideCap, tiers, sideCover, mainHosp),
      makeStand("East End", endCap, Math.max(1, tiers - (safeCap < 28_000 ? 1 : 0)), endCover, false),
      makeStand("North Stand", sideCap, tiers, sideCover, sideHosp),
      makeStand("West End", endCap, Math.max(1, tiers - (safeCap < 28_000 ? 1 : 0)), endCover, false),
    ],
    style,
    corners: [cornersClosed, cornersClosed, cornersClosed, cornersClosed],
    screens: safeCap >= 30_000 ? 2 : safeCap >= 12_000 ? 1 : 0,
    towers: style === "heritage" || safeCap < 26_000,
    tunnel: safeCap >= 8_000,
    dugouts: true,
    digital: safeCap >= 18_000,
  };
}

export const STADIUM_PRESETS: StadiumPreset[] = [
  {
    id: "non-league",
    label: "Non-League Ground (3,500)",
    capacity: 3500,
    coveredPct: 25,
    style: "heritage",
    bowl: buildProceduralBowl(3500, 25, "heritage"),
  },
  {
    id: "compact",
    label: "Compact Ground (14,000)",
    capacity: 14000,
    coveredPct: 75,
    style: "heritage",
    bowl: buildProceduralBowl(14000, 75, "heritage"),
  },
  {
    id: "open-heritage",
    label: "Open Terrace Heritage (22,000)",
    capacity: 22000,
    coveredPct: 45,
    style: "heritage",
    bowl: buildProceduralBowl(22000, 45, "heritage"),
  },
  {
    id: "classic",
    label: "Classic Stadium (34,000)",
    capacity: 34000,
    coveredPct: 92,
    style: "contemporary",
    bowl: buildProceduralBowl(34000, 92, "contemporary"),
  },
  {
    id: "premier",
    label: "Premier Bowl (52,000)",
    capacity: 52000,
    coveredPct: 100,
    style: "contemporary",
    bowl: buildProceduralBowl(52000, 100, "contemporary"),
  },
  {
    id: "mega-arena",
    label: "Mega Arena (78,000)",
    capacity: 78000,
    coveredPct: 100,
    style: "arena",
    bowl: buildProceduralBowl(78000, 100, "arena"),
  },
];

export const LAB_SCENE_STORAGE_KEY = "fsw.lab.scene.v1";

export function defaultLabScene(today?: string): LabSceneSettings {
  return {
    kickoff: 15 * 60,
    date: today && /^\d{4}-\d{2}-\d{2}$/.test(today) ? today : "2026-10-18",
    placeId: "london",
    floodlights: "auto",
    stadiumKind: "club",
    stadiumPresetId: "classic",
    stadiumAsset: "",
    stadiumName: "Classic Stadium",
    capacity: 34000,
    coveredPct: 92,
    bowlStyle: "contemporary",
    surface: "hybrid",
    crowdFillPct: 88,
    awaySharePct: 10,
    atmosphere: "normal",
    derby: false,
    weatherOverride: "match",
    kitOverrideHome: "",
    kitOverrideAway: "",
  };
}

export function loadLabScene(today?: string): LabSceneSettings {
  const base = defaultLabScene(today);
  try {
    if (typeof localStorage === "undefined") return base;
    const raw = localStorage.getItem(LAB_SCENE_STORAGE_KEY);
    if (!raw) return base;
    const parsed = JSON.parse(raw) as Partial<LabSceneSettings>;
    if (!parsed || typeof parsed !== "object") return base;
    return {
      ...base,
      ...parsed,
      kickoff: clampInt(parsed.kickoff ?? base.kickoff, 0, 1439),
      capacity: clampInt(parsed.capacity ?? base.capacity, 500, 110_000),
      coveredPct: clampInt(parsed.coveredPct ?? base.coveredPct, 0, 100),
      crowdFillPct: clampInt(parsed.crowdFillPct ?? base.crowdFillPct, 0, 100),
      awaySharePct: clampInt(parsed.awaySharePct ?? base.awaySharePct, 0, 50),
    };
  } catch {
    return base;
  }
}

export function saveLabScene(scene: LabSceneSettings): void {
  try {
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(LAB_SCENE_STORAGE_KEY, JSON.stringify(scene));
    }
  } catch {
    /* ignore storage quota errors */
  }
}

export function clampInt(v: number, min: number, max: number): number {
  if (!Number.isFinite(v)) return min;
  return Math.max(min, Math.min(max, Math.round(v)));
}

export function formatKickoffTime(minutes: number): string {
  const m = ((Math.round(minutes) % 1440) + 1440) % 1440;
  const hh = Math.floor(m / 60);
  const mm = m % 60;
  return `${String(hh).padStart(2, "0")}:${String(mm).padStart(2, "0")}`;
}

export function clubVenueFromVisuals(stadium?: string | null, visuals?: MatchVisuals | null): LabClubVenue | null {
  const cleanName = stadium?.trim() || "";
  if (!cleanName && !visuals?.bowl && !visuals?.stadium_asset) return null;
  return {
    name: cleanName || "Home Club Ground",
    capacity: clampInt(visuals?.capacity ?? 34000, 500, 110_000),
    coveredPct: clampInt(visuals?.covered_pct ?? 90, 0, 100),
    bowl: visuals?.bowl,
    stadiumAsset: visuals?.stadium_asset,
    stadiumId: visuals?.stadium_id,
    stadiumSourceIds: visuals?.stadium_source_ids,
    stadiumTown: visuals?.stadium_town,
    surface: visuals?.surface,
    place: visuals?.place,
  };
}

export function resolveStadiumSpec(
  scene: LabSceneSettings,
  clubVenue?: LabClubVenue | null,
): {
  name: string;
  capacity: number;
  coveredPct: number;
  bowl: BowlView;
  asset?: string;
  stadiumId?: number;
  stadiumSourceIds?: Record<string, string>;
  stadiumTown?: string;
} {
  if (scene.stadiumKind === "club" && clubVenue) {
    return {
      name: clubVenue.name,
      capacity: clubVenue.capacity,
      coveredPct: clubVenue.coveredPct,
      bowl: clubVenue.bowl ?? {
        design: buildProceduralBowl(clubVenue.capacity, clubVenue.coveredPct, scene.bowlStyle),
        closed: [false, false, false, false],
      },
      asset: clubVenue.stadiumAsset,
      stadiumId: clubVenue.stadiumId,
      stadiumSourceIds: clubVenue.stadiumSourceIds,
      stadiumTown: clubVenue.stadiumTown,
    };
  }
  if (scene.stadiumKind === "preset" || scene.stadiumKind === "club") {
    const preset = STADIUM_PRESETS.find((p) => p.id === scene.stadiumPresetId) ?? STADIUM_PRESETS[3];
    return {
      name: preset.label.replace(/\s*\([^)]*\)$/, ""),
      capacity: preset.capacity,
      coveredPct: preset.coveredPct,
      bowl: { design: preset.bowl, closed: [false, false, false, false] },
    };
  }
  if (scene.stadiumKind === "pack" && scene.stadiumAsset.trim()) {
    const cap = clampInt(scene.capacity, 500, 110_000);
    const cov = clampInt(scene.coveredPct, 0, 100);
    return {
      name: scene.stadiumName.trim() || scene.stadiumAsset.replace(/-/g, " "),
      capacity: cap,
      coveredPct: cov,
      bowl: { design: buildProceduralBowl(cap, cov, scene.bowlStyle), closed: [false, false, false, false] },
      asset: scene.stadiumAsset.trim(),
    };
  }
  const cap = clampInt(scene.capacity, 500, 110_000);
  const cov = clampInt(scene.coveredPct, 0, 100);
  return {
    name: scene.stadiumName.trim() || "Match Lab Ground",
    capacity: cap,
    coveredPct: cov,
    bowl: { design: buildProceduralBowl(cap, cov, scene.bowlStyle), closed: [false, false, false, false] },
  };
}

export function computeCrowdCounts(capacity: number, fillPct: number, awaySharePct: number): {
  attendance: number;
  awayAttendance: number;
  homeAttendance: number;
} {
  const safeCap = Math.max(0, Math.round(capacity));
  const clampedFill = Math.max(0, Math.min(100, fillPct));
  const attendance = Math.round((safeCap * clampedFill) / 100);
  const clampedAway = Math.max(0, Math.min(50, awaySharePct));
  const awayAttendance = Math.min(attendance, Math.round((attendance * clampedAway) / 100));
  return {
    attendance,
    awayAttendance,
    homeAttendance: Math.max(0, attendance - awayAttendance),
  };
}

export function fillPctFromAttendance(attendance: number, capacity: number): number {
  if (!(capacity > 0)) return 0;
  return clampInt((attendance / capacity) * 100, 0, 100);
}

/** Step a playback frame by `delta`, clamped into `[0, maxFrame]`. */
export function stepFrame(current: number, delta: number, maxFrame: number): number {
  const ceiling = Math.max(0, Math.floor(maxFrame));
  return Math.max(0, Math.min(ceiling, Math.round(current + delta)));
}

/** High speeds (16x+ or Fastest) skip 3D rendering while playing so simulation stays responsive. */
export function shouldAutoFallbackTo2D(speed: number | "fastest", playing: boolean): boolean {
  if (!playing) return false;
  return speed === "fastest" || speed >= 16;
}

/** Build a stable key that changes only when 3D scene geometry/lighting/crowd needs rebuilding. */
export function sceneRebuildKey(
  scene: LabSceneSettings,
  effectiveWeather: Weather,
  pitchLen: number,
  pitchWid: number,
  clubVenue?: LabClubVenue | null,
): string {
  const clubKey =
    scene.stadiumKind === "club" && clubVenue
      ? `${clubVenue.name}:${clubVenue.capacity}:${clubVenue.stadiumId ?? ""}:${clubVenue.stadiumAsset ?? ""}`
      : "";
  return [
    scene.kickoff,
    scene.date,
    scene.placeId,
    scene.floodlights,
    scene.stadiumKind,
    scene.stadiumPresetId,
    scene.stadiumAsset,
    scene.stadiumName,
    scene.capacity,
    scene.coveredPct,
    scene.bowlStyle,
    scene.surface,
    scene.crowdFillPct,
    scene.awaySharePct,
    scene.atmosphere,
    scene.derby ? 1 : 0,
    effectiveWeather,
    scene.kitOverrideHome,
    scene.kitOverrideAway,
    pitchLen,
    pitchWid,
    clubKey,
  ].join("|");
}

function shortClubCode(name: string, fallback: string): string {
  const clean = name.replace(/[^A-Za-z0-9 ]/g, "").trim();
  if (!clean) return fallback;
  const parts = clean.split(/\s+/);
  if (parts.length >= 2) {
    return (parts[0][0] + parts[1].slice(0, 2)).toUpperCase();
  }
  return clean.slice(0, 3).toUpperCase();
}

function toMatchPlayer(p: SlotPlayer, heightById?: Map<number, number>): MatchPlayer {
  return {
    id: p.id,
    name: p.name || p.short || `Player ${p.number}`,
    number: p.number,
    natural_position: p.position,
    attributes: {},
    condition: 96,
    injury_proneness: 12,
    height_cm: heightById?.get(p.id) ?? (p.position === "GK" ? 191 : 180),
  };
}

function buildTeamSheet(
  team: 0 | 1,
  name: string,
  shortName: string,
  kit: [string, string],
  slotIds: number[],
  roster: SlotPlayer[],
  heightById?: Map<number, number>,
): TeamSheet {
  const byId = new Map(roster.filter((p) => p.team === team).map((p) => [p.id, p]));
  const starters: MatchPlayer[] = [];
  const used = new Set<number>();
  for (let i = 0; i < 11; i++) {
    const id = slotIds[team * 11 + i];
    const found = id != null ? byId.get(id) : undefined;
    if (found) {
      used.add(found.id);
      starters.push(toMatchPlayer(found, heightById));
    } else {
      const syntheticId = id ?? (team === 0 ? 1000 + i : 2000 + i);
      used.add(syntheticId);
      starters.push({
        id: syntheticId,
        name: `${shortName} #${i + 1}`,
        number: i + 1,
        natural_position: i === 0 ? "GK" : "CM",
        attributes: {},
        condition: 95,
        injury_proneness: 12,
        height_cm: i === 0 ? 191 : 180,
      });
    }
  }
  const bench = roster
    .filter((p) => p.team === team && !used.has(p.id))
    .slice(0, 9)
    .map((p) => toMatchPlayer(p, heightById));

  return {
    club_id: team + 1,
    name,
    short_name: shortName,
    kit_primary: kit[0] || (team === 0 ? "#c81e1e" : "#1d4ed8"),
    kit_secondary: kit[1] || "#ffffff",
    formation: "4-3-3",
    instructions: {} as TeamSheet["instructions"],
    slots: [],
    starters,
    bench,
    plans: [],
    takers: {} as TeamSheet["takers"],
    manager_name: team === 0 ? `${shortName} Coach` : `${shortName} Manager`,
  };
}

export interface BuildLabLiveMatchInput {
  names: [string, string];
  shortNames?: [string, string];
  kits: [[string, string], [string, string]];
  pitch: [number, number];
  fps: number;
  frameLen: number;
  slots: number[];
  roster: SlotPlayer[];
  conditions?: Pick<LabConditions, "weather" | "pitch" | "temperature" | "home_advantage">;
  scene: LabSceneSettings;
  lab?: LabView | null;
  baseStadium?: string | null;
  baseVisuals?: MatchVisuals | null;
}

/**
 * Adapts Match Lab's live or replay match metadata + LabSceneSettings into a full
 * `LiveStart` payload accepted by `useMatchView` and `createStadium`.
 */
export function buildLabLiveMatch(input: BuildLabLiveMatchInput): LiveStart {
  const { names, kits, pitch, fps, frameLen, slots, roster, conditions, scene, lab } = input;
  const baseVisuals = input.baseVisuals ?? lab?.visuals ?? null;
  const baseStadium = input.baseStadium ?? lab?.stadium ?? null;
  const clubVenue = clubVenueFromVisuals(baseStadium, baseVisuals);
  const place = PLACE_PRESETS.find((p) => p.id === scene.placeId) ?? PLACE_PRESETS[0];
  const venue = resolveStadiumSpec(scene, clubVenue);
  const crowd = computeCrowdCounts(venue.capacity, scene.crowdFillPct, scene.awaySharePct);
  const effectiveWeather: Weather = scene.weatherOverride === "match" ? (conditions?.weather ?? "clear") : scene.weatherOverride;

  const heightById = new Map<number, number>();
  if (lab) {
    for (const side of lab.sides) {
      if (!side) continue;
      for (const p of side.players) {
        if (p.height_cm) heightById.set(p.id, p.height_cm);
      }
    }
  }
  if (baseVisuals?.looks) {
    for (const [idStr, look] of Object.entries(baseVisuals.looks)) {
      const id = Number(idStr);
      if (look.height_cm && !heightById.has(id)) heightById.set(id, look.height_cm);
    }
  }

  const homeKit: [string, string] = [scene.kitOverrideHome || kits[0][0], kits[0][1]];
  const awayKit: [string, string] = [scene.kitOverrideAway || kits[1][0], kits[1][1]];
  const homeShort = input.shortNames?.[0] || lab?.sides[0]?.short_name || shortClubCode(names[0], "HOM");
  const awayShort = input.shortNames?.[1] || lab?.sides[1]?.short_name || shortClubCode(names[1], "AWY");

  const home = buildTeamSheet(0, names[0], homeShort, homeKit, slots, roster, heightById);
  const away = buildTeamSheet(1, names[1], awayShort, awayKit, slots, roster, heightById);
  const slotPlayers = slots.length >= 22 ? slots.slice(0, 22) : [...home.starters.map((p) => p.id), ...away.starters.map((p) => p.id)];

  return {
    fixture_id: 1,
    competition_id: 1,
    competition: "Match Lab",
    league: true,
    home,
    away,
    side: 0,
    controls: false,
    stadium: venue.name,
    attendance: crowd.attendance,
    away_attendance: crowd.awayAttendance,
    weather: effectiveWeather,
    atmosphere: scene.atmosphere,
    conditions: {
      pitch: conditions?.pitch ?? 78,
      temperature: conditions?.temperature ?? 15,
      weather: effectiveWeather,
    } as LiveStart["conditions"],
    fps,
    frame_len: Math.max(47, frameLen),
    pitch_length: pitch[0],
    pitch_width: pitch[1],
    slot_players: slotPlayers,
    others: [],
    snapshot: {} as LiveStart["snapshot"],
    visuals: {
      capacity: venue.capacity,
      covered_pct: venue.coveredPct,
      surface: scene.surface,
      kickoff: scene.kickoff,
      date: scene.date,
      place: {
        nation: place.nation,
        latitude: place.latitude,
        longitude: place.longitude,
      },
      supporter_nations: baseVisuals?.supporter_nations ?? [place.nation, place.nation],
      bowl: venue.bowl,
      stadium_id: venue.stadiumId,
      stadium_asset: venue.asset,
      stadium_source_ids: venue.stadiumSourceIds,
      stadium_town: venue.stadiumTown,
      brands: baseVisuals?.brands,
      bench_staff: baseVisuals?.bench_staff,
      derby: scene.derby || Boolean(baseVisuals?.derby),
      floodlights: scene.floodlights,
      looks: baseVisuals?.looks ?? {},
    },
  };
}

export function buildLabLiveMatchFromWatch(start: WatchStart, lab: LabView, scene: LabSceneSettings): LiveStart {
  return buildLabLiveMatch({
    names: start.names,
    kits: start.kits,
    pitch: start.pitch,
    fps: start.fps,
    frameLen: start.frame_len,
    slots: start.slots,
    roster: start.players,
    conditions: lab.setup.conditions,
    scene,
    lab,
    baseStadium: start.stadium ?? lab.stadium,
    baseVisuals: start.visuals ?? lab.visuals,
  });
}

export function buildLabLiveMatchFromReplay(view: ReplayView, scene: LabSceneSettings, lab?: LabView | null): LiveStart | null {
  if (!view.replay) return null;
  return buildLabLiveMatch({
    names: view.names,
    kits: view.kits,
    pitch: [view.replay.pitch_length, view.replay.pitch_width],
    fps: view.replay.fps,
    frameLen: view.replay.frame_len,
    slots: view.replay.slot_players.length ? view.replay.slot_players : view.slots,
    roster: view.roster,
    conditions: lab?.setup.conditions,
    scene,
    lab,
    baseStadium: view.stadium ?? lab?.stadium,
    baseVisuals: view.visuals ?? lab?.visuals,
  });
}

function growI16(buf: Int16Array, used: number, need: number): Int16Array {
  if (buf.length >= need) return buf;
  const next = new Int16Array(Math.max(need, Math.ceil(buf.length * 1.5), 4096));
  if (used > 0) next.set(buf.subarray(0, used));
  return next;
}

function growU8(buf: Uint8Array, used: number, need: number): Uint8Array {
  if (buf.length >= need) return buf;
  const next = new Uint8Array(Math.max(need, Math.ceil(buf.length * 1.5), 4096));
  if (used > 0) next.set(buf.subarray(0, used));
  return next;
}

export type TrackStepChunk = Pick<
  Step,
  "frames" | "frame_numbers" | "first_frame" | "frame_count" | "fine" | "ball_state" | "motion" | "condition" | "moves" | "scans"
>;

/**
 * Contiguous, append-only Match Lab track stream indexed from global frame `0`.
 * Keeps `offset === 0` so `sampleMatch()` / `stadium.ts` always receive a monotonically
 * advancing `viewFrame`, preventing frozen 3D bodies and `"Warming up"` FPS stalls.
 * Accumulates full Career-grade `MatchTrack` channels (`fine`, `ball_state`, `motion`,
 * `condition`, `moves`, `scans`) while contiguous `Frames::All` steps arrive, and
 * gracefully fills gaps if the user fast-forwards through thinned (`64×+`) or `Fastest` modes.
 */
export class LabTrackStream {
  readonly stride: number;
  private framesBuf: Int16Array = new Int16Array(0);
  private frameCount = 0;
  private lastFrame: Int16Array | null = null;

  private dense = true;
  private fineBuf: Int16Array = new Int16Array(0);
  private fineLen = 0;
  private ballStateBuf: Uint8Array = new Uint8Array(0);
  private ballStateLen = 0;
  private motionBuf: Uint8Array = new Uint8Array(0);
  private motionLen = 0;
  private conditionBuf: Uint8Array = new Uint8Array(0);
  private conditionLen = 0;
  private movesList: MatchMove[] = [];
  private scansList: [number, number, number][] = [];

  constructor(stride: number) {
    this.stride = Math.max(47, stride);
  }

  get length(): number {
    return this.frameCount;
  }

  get maxFrame(): number {
    return Math.max(0, this.frameCount - 1);
  }

  get isDense(): boolean {
    return this.dense;
  }

  get view(): Int16Array {
    return this.framesBuf.subarray(0, this.frameCount * this.stride);
  }

  pushStep(step: TrackStepChunk): boolean {
    const nums = step.frame_numbers;
    const count = nums.length;
    if (count === 0) {
      if (step.frame_count > 0) this.dense = false;
      return false;
    }

    const stride = this.stride;
    const expectedStart = this.frameCount;
    const isContiguous =
      nums[0] === expectedStart &&
      nums[count - 1] === expectedStart + count - 1 &&
      step.frames.length >= count * stride;

    if (this.dense && isContiguous) {
      const need = (this.frameCount + count) * stride;
      this.framesBuf = growI16(this.framesBuf, this.frameCount * stride, need);
      this.framesBuf.set(step.frames.length === count * stride ? step.frames : step.frames.slice(0, count * stride), this.frameCount * stride);
      if (!this.lastFrame) this.lastFrame = new Int16Array(stride);
      this.lastFrame.set(this.framesBuf.subarray((this.frameCount + count - 1) * stride, (this.frameCount + count) * stride));

      // Lockstep optional dense MatchTrack channels.
      if (step.fine && step.fine.length === count * 141 && this.fineLen === expectedStart * 141) {
        this.fineBuf = growI16(this.fineBuf, this.fineLen, this.fineLen + step.fine.length);
        this.fineBuf.set(step.fine, this.fineLen);
        this.fineLen += step.fine.length;
      } else if (this.fineLen > 0) {
        this.dense = false;
      }

      if (step.ball_state && step.ball_state.length === count && this.ballStateLen === expectedStart) {
        this.ballStateBuf = growU8(this.ballStateBuf, this.ballStateLen, this.ballStateLen + count);
        this.ballStateBuf.set(step.ball_state, this.ballStateLen);
        this.ballStateLen += count;
      } else if (this.ballStateLen > 0) {
        this.dense = false;
      }

      if (step.motion && step.motion.length === count * 66 && this.motionLen === expectedStart * 66) {
        this.motionBuf = growU8(this.motionBuf, this.motionLen, this.motionLen + step.motion.length);
        this.motionBuf.set(step.motion, this.motionLen);
        this.motionLen += step.motion.length;
      } else if (this.motionLen > 0) {
        this.dense = false;
      }

      if (step.condition && step.condition.length > 0) {
        this.conditionBuf = growU8(this.conditionBuf, this.conditionLen, this.conditionLen + step.condition.length);
        this.conditionBuf.set(step.condition, this.conditionLen);
        this.conditionLen += step.condition.length;
      }

      if (step.moves && step.moves.length > 0) {
        for (const m of step.moves) this.movesList.push(m);
      }
      if (step.scans && step.scans.length > 0) {
        for (const sc of step.scans) this.scansList.push(sc);
      }

      this.frameCount += count;
      return true;
    }

    // Sparse/thinned frames or post-Fastest jump: preserve contiguous global indexing
    // from frame 0 by holding the last known positions across skipped frames.
    this.dense = false;
    const maxIncoming = nums[count - 1];
    if (maxIncoming + 1 > this.frameCount) {
      this.framesBuf = growI16(this.framesBuf, this.frameCount * stride, (maxIncoming + 1) * stride);
    }
    if (!this.lastFrame) this.lastFrame = new Int16Array(stride);

    let changed = false;
    for (let i = 0; i < count; i++) {
      const fNum = nums[i];
      if (fNum < 0) continue;
      const srcBase = i * stride;
      if (srcBase + stride > step.frames.length) break;

      if (this.frameCount === 0 && fNum > 0) {
        // Seed missing leading frames with the first observed frame rather than zeros.
        for (let k = 0; k < stride; k++) this.lastFrame[k] = step.frames[srcBase + k];
      }
      if (fNum > this.frameCount) {
        for (let g = this.frameCount; g < fNum; g++) {
          this.framesBuf.set(this.lastFrame, g * stride);
        }
      }
      const dstBase = fNum * stride;
      for (let k = 0; k < stride; k++) {
        const v = step.frames[srcBase + k];
        this.framesBuf[dstBase + k] = v;
        this.lastFrame[k] = v;
      }
      if (fNum + 1 > this.frameCount) this.frameCount = fNum + 1;
      changed = true;
    }
    return changed;
  }

  toTrack(): Partial<MatchTrack> | undefined {
    if (!this.dense || this.frameCount === 0) return undefined;
    const out: Partial<MatchTrack> = {};
    let any = false;
    if (this.fineLen === this.frameCount * 141) {
      out.fine = this.fineBuf.subarray(0, this.fineLen);
      any = true;
    }
    if (this.ballStateLen === this.frameCount) {
      out.ball_state = this.ballStateBuf.subarray(0, this.ballStateLen);
      any = true;
    }
    if (this.motionLen === this.frameCount * 66) {
      out.motion = this.motionBuf.subarray(0, this.motionLen);
      any = true;
    }
    if (this.conditionLen > 0) {
      out.condition = this.conditionBuf.subarray(0, this.conditionLen);
      any = true;
    }
    if (this.movesList.length > 0) {
      out.moves = this.movesList;
      any = true;
    }
    if (this.scansList.length > 0) {
      out.scans = this.scansList;
      any = true;
    }
    return any ? out : undefined;
  }

  frameAt(index: number): number[] | null {
    if (this.frameCount === 0) return null;
    const f = Math.max(0, Math.min(this.frameCount - 1, Math.floor(index)));
    return Array.from(this.framesBuf.subarray(f * this.stride, (f + 1) * this.stride));
  }

  trailAt(index: number, lookback = 30, step = 2): number[][] {
    if (this.frameCount === 0) return [];
    const end = Math.max(0, Math.min(this.frameCount - 1, Math.floor(index)));
    const start = Math.max(0, end - lookback);
    const out: number[][] = [];
    for (let k = start; k <= end; k += step) {
      out.push(Array.from(this.framesBuf.subarray(k * this.stride, (k + 1) * this.stride)));
    }
    return out;
  }
}

/**
 * Extracts a compact contiguous window around `targetFrame` from a sparse
 * `Map<frameNumber, number[]>` buffer. Kept exported for backwards compatibility;
 * live Match Lab playback uses `LabTrackStream` for monotonic global `viewFrame`.
 */
export function buildTrackWindow(
  buffer: Map<number, number[]>,
  order: number[],
  targetFrame: number,
  frameLen: number,
  radius = 35,
): { data: Int16Array; offset: number; localFrame: number } | null {
  if (!order.length || frameLen < 47) return null;
  const maxFrame = order[order.length - 1];
  const clamped = Math.max(0, Math.min(maxFrame, targetFrame));
  const start = Math.max(0, Math.floor(clamped) - radius);
  const end = Math.min(maxFrame, Math.ceil(clamped) + radius);
  const count = end - start + 1;
  const data = new Int16Array(count * frameLen);

  // Locate nearest received frame at or before `start` via binary search.
  let idx = 0;
  let lo = 0;
  let hi = order.length - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (order[mid] <= start) {
      idx = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }

  let curFrame = buffer.get(order[idx]) ?? buffer.get(order[0]);
  if (!curFrame) return null;

  for (let i = 0; i < count; i++) {
    const fNum = start + i;
    while (idx + 1 < order.length && order[idx + 1] <= fNum) {
      idx++;
      const next = buffer.get(order[idx]);
      if (next) curFrame = next;
    }
    const base = i * frameLen;
    for (let k = 0; k < frameLen && k < curFrame.length; k++) {
      data[base + k] = curFrame[k];
    }
  }

  return { data, offset: start, localFrame: clamped - start };
}
