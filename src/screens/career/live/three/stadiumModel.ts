import * as T from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import type { LiveStart, PlayedMatch, ResolvedStadium, Stadium, StadiumLookup } from "../../../../types";
import type { Pulse } from "./atmosphere";
import { paintAdvert, perimeter, type Mark, type TeamBrand } from "./brand";
import type { Angle } from "./cameras";
import { dugouts } from "./dugout";
import type { Budget, Quality } from "./quality";
import { hybridCrowd, seatHeight, seats, type Seats } from "./supporters";
import { unlike } from "./crowdPoses";
import { greeting, wavedFlags } from "./flags";
import { modelTunnel } from "./tunnel";
import { randomStream, texture } from "./surfaces";

const STADIUM_SCHEMA = "fsw.stadium.v1";
const SEATS_MAGIC = 0x53575346; // "FSWS" little-endian
const SEATS_HEADER_BYTES = 16;
const SEATS_RECORD_BYTES = 12;
const LOAD_TIMEOUT_MS = 12_000;

export interface StadiumCamerasMeta {
  broadcast?: { height_y?: number; max_z?: number };
  stadium_pan?: {
    orbit_radius: number;
    height_y: number;
    target_y: number;
    start_angle_deg: number;
    sweep_deg: number;
  };
  crowd_home?: { pos: [number, number, number]; aim: [number, number, number] };
  crowd_away?: { pos: [number, number, number]; aim: [number, number, number] };
}

/** A patch of seats or a plate on the building that spells one of the game's own names. */
export interface StadiumLettering {
  node: string;
  text: "stadium" | "stadium_first_word" | "club" | "club_code" | "club_last_word";
  colour?: string;
  /** The plate behind the words. Left out, only the letters show. */
  ground?: string;
  /** Width over height of a plate. */
  aspect?: number;
  /** For letters made of whole seats: how many along a row, and how many rows. */
  seats?: number;
  rows?: number;
  /** What follows each letter, in a block of its own. */
  between?: "diamond";
}

export interface StadiumMeta {
  schema: "fsw.stadium.v1";
  slug: string;
  version: string;
  name: string;
  aliases?: string[];
  /** Where the ground stands. Listed, it only answers to its names for a ground in one of these towns. */
  towns?: string[];
  source_ids?: Record<string, string>;
  author?: string;
  license?: string;
  assets: {
    model: string;
    lod_low?: string;
    seats?: string;
    preview?: string;
  };
  pitch: {
    length: number;
    width: number;
    clearance_x?: number;
    clearance_z?: number;
  };
  bounds?: {
    radius: number;
    roof_max_y: number;
  };
  touchline?: {
    side?: "+z" | "-z";
    dugout_x?: [number, number];
    dugout_z?: number;
    hide_procedural_dugouts?: boolean;
  };
  cutaways?: {
    groups?: Record<string, string[]>;
    rules?: Record<string, string[]>;
  };
  cameras?: StadiumCamerasMeta;
  surfaces?: {
    scoreboards?: { node: string; aspect?: number }[];
    led_boards?: { node: string; repeat_x?: number }[];
    emissive_night?: { material: string; day: number; night: number }[];
    shadow_casters?: string[];
    no_shadow_cast?: string[];
    team_recolour?: { material: string; role: "primary" | "secondary" }[];
    lettering?: StadiumLettering[];
    /** Shows no club's name or crest anywhere round the pitch, only colours and the sponsors. */
    nameless?: boolean;
  };
  lighting?: {
    floodlights?: [number, number, number][];
    roof_cast_shadow?: boolean;
  };
  seats?: {
    capacity: number;
    count: number;
    sections: number;
    away_sections?: number[];
  };
  /** How the ground stands in the Club Estate, which has streets and paving of its own. */
  estate?: {
    /** Height of the street above the pitch. */
    street?: number;
    /** Half the length and width of the part of the street that the stands cover, for a pitch below it. */
    well?: [number, number];
    /** Nodes and materials that stay out. Without a list, those of the cutaway group `exterior_site`. */
    hide?: string[];
  };
}

export interface LoadedStadiumModel {
  slug: string;
  source: string;
  meta: StadiumMeta;
  root: T.Group;
  seatsBuffer: ArrayBuffer | null;
}

export interface DecodeSeatsOptions {
  L: number;
  W: number;
  seed: number;
  occupancy: number;
  awayShare: number;
  budgetRows: number;
  night: boolean;
}

export interface DecodedSeats {
  far: Seats;
  sections: Seats[];
  totalSeats: number;
  occupiedSeats: number;
  awaySeats: number;
}

type Team = Pick<PlayedMatch["home"], "club_id" | "name" | "short_name" | "kit_primary" | "kit_secondary">;
type Venue = {
  home: Team;
  away: Team;
  stadium: string;
  visuals?: Pick<NonNullable<PlayedMatch["visuals"]>, "bowl" | "covered_pct" | "capacity">;
} & Pick<LiveStart, "attendance" | "away_attendance">;

/** ASCII-folds and slugifies a stadium name (`"Old Trafford"` -> `"old-trafford"`). */
export function slugifyStadiumName(name: string): string {
  return name
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

/** Validates an untrusted `meta.json` object against the `fsw.stadium.v1` contract. */
export function validateStadiumMeta(raw: unknown): StadiumMeta | null {
  if (!raw || typeof raw !== "object") return null;
  const obj = raw as Record<string, unknown>;
  if (obj.schema !== STADIUM_SCHEMA) return null;
  if (typeof obj.slug !== "string" || !/^[a-z0-9][a-z0-9-]{1,62}$/.test(obj.slug)) return null;
  if (typeof obj.name !== "string" || !obj.name.trim()) return null;
  const assets = obj.assets as Record<string, unknown> | undefined;
  if (!assets || typeof assets !== "object" || typeof assets.model !== "string" || !assets.model) return null;
  const pitch = obj.pitch as Record<string, unknown> | undefined;
  if (
    !pitch ||
    typeof pitch !== "object" ||
    typeof pitch.length !== "number" ||
    typeof pitch.width !== "number" ||
    !Number.isFinite(pitch.length) ||
    !Number.isFinite(pitch.width) ||
    pitch.length < 70 ||
    pitch.length > 130 ||
    pitch.width < 45 ||
    pitch.width > 100
  ) {
    return null;
  }
  return obj as unknown as StadiumMeta;
}

/**
 * Decodes an `FSWS` v1 binary seat table (`seats.bin`) directly into `hybridCrowd()`
 * buffers (`far` + per-section front-row `sections`), translating canonical bundle
 * coordinates by `(+L/2, 0, +W/2)` into match world space.
 */
export function decodeSeatsBin(buffer: ArrayBuffer, opts: DecodeSeatsOptions): DecodedSeats {
  if (buffer.byteLength < SEATS_HEADER_BYTES) {
    throw new Error(`seats.bin too small (${buffer.byteLength} bytes)`);
  }
  const view = new DataView(buffer);
  const magic = view.getUint32(0, true);
  const version = view.getUint16(4, true);
  const seatCount = view.getUint32(8, true);
  const sectionCount = view.getUint16(12, true);
  const stride = view.getUint16(14, true);

  if (magic !== SEATS_MAGIC) throw new Error(`Invalid seats.bin magic: 0x${magic.toString(16)}`);
  if (version !== 1) throw new Error(`Unsupported seats.bin version: ${version}`);
  if (stride !== SEATS_RECORD_BYTES) throw new Error(`Unexpected seats.bin stride: ${stride}`);
  const expectedBytes = SEATS_HEADER_BYTES + seatCount * SEATS_RECORD_BYTES;
  if (buffer.byteLength < expectedBytes) {
    throw new Error(`Truncated seats.bin: expected ${expectedBytes} bytes, got ${buffer.byteLength}`);
  }

  const occupancy = T.MathUtils.clamp(opts.occupancy, 0, 1);
  const awayShare = T.MathUtils.clamp(opts.awayShare, 0, 1);
  const halfL = opts.L * 0.5;
  const halfW = opts.W * 0.5;

  // First pass: count primary & overflow away capacity so cup allocations spill naturally.
  let primaryAwayCap = 0;
  let overflowAwayCap = 0;
  for (let i = 0; i < seatCount; i++) {
    const flags = view.getUint8(SEATS_HEADER_BYTES + i * SEATS_RECORD_BYTES + 10);
    if (flags & 0x10) primaryAwayCap++;
    else if (flags & 0x20) overflowAwayCap++;
  }
  const targetAwayTotal = seatCount * awayShare;
  const primaryAwayProb =
    awayShare <= 0 ? 0 : primaryAwayCap > 0 ? Math.min(1, targetAwayTotal / primaryAwayCap) : 0;
  const overflowNeeded = Math.max(0, targetAwayTotal - primaryAwayCap);
  const overflowAwayProb =
    overflowAwayCap > 0 ? T.MathUtils.clamp(overflowNeeded / overflowAwayCap, 0, 1) : 0;

  const far = seats();
  const safeSections = Math.max(1, Math.min(256, sectionCount));
  const sections: Seats[] = Array.from({ length: safeSections }, () => seats());
  const rng = randomStream(opts.seed + 29);
  const seatNoise = randomStream(opts.seed + 1701);

  let occupiedSeats = 0;
  let awaySeats = 0;
  let previousFan = -1;
  const scaleVec = new T.Vector3();

  for (let i = 0; i < seatCount; i++) {
    const off = SEATS_HEADER_BYTES + i * SEATS_RECORD_BYTES;
    const xCm = view.getInt16(off, true);
    const yCm = view.getInt16(off + 2, true);
    const zCm = view.getInt16(off + 4, true);
    const yawCdeg = view.getInt16(off + 6, true);
    const secRaw = view.getUint8(off + 8);
    const row = view.getUint8(off + 9);
    const tierFlags = view.getUint8(off + 10);
    const aoByte = view.getUint8(off + 11);

    const occRoll = rng();
    const scaleX = 0.565 + rng() * 0.075;
    const scaleY = 0.97 + rng() * 0.17;
    const jitX = (rng() - 0.5) * 0.08;
    const turn = (rng() - 0.5) * 0.16;
    const jitZ = (rng() - 0.5) * 0.08;
    const shadeNoise = rng();
    const awayRoll = rng();
    const fanRoll = rng();
    const seedVal = rng();

    if (occRoll > occupancy) continue;

    let isAway = false;
    if (tierFlags & 0x10) isAway = awayRoll < primaryAwayProb;
    else if (tierFlags & 0x20) isAway = awayRoll < overflowAwayProb;

    const yawRad = (yawCdeg / 100) * (Math.PI / 180);
    const matrix = new T.Matrix4().makeRotationY(yawRad + turn);
    matrix.scale(scaleVec.set(scaleX, scaleY, 1));
    // FSWS v1 stores the cushion 35 cm above the tread.
    matrix.setPosition(xCm / 100 + halfL + jitX, yCm / 100 - 0.35 + seatHeight(scaleY), zCm / 100 + halfW + jitZ);

    const ao = 0.25 + (aoByte / 255) * 0.75;
    const shade = (0.72 + shadeNoise * 0.36) * ao * (opts.night ? 0.72 : 1);

    const fan = unlike(Math.floor(fanRoll * 24), previousFan, seatNoise);
    previousFan = fan;

    const tier = tierFlags & 0x0f;
    const close = tier === 0 && row < opts.budgetRows;
    const target = close ? sections[secRaw < safeSections ? secRaw : 0] : far;
    target.matrices.push(matrix);
    target.data.push(fan, isAway ? 1 : 0, seedVal, shade);

    occupiedSeats++;
    if (isAway) awaySeats++;
  }

  return { far, sections, totalSeats: seatCount, occupiedSeats, awaySeats };
}

/** Resolves which cutaway groups should be hidden for the active camera angle. */
export function hiddenCutawaysForAngle(meta: StadiumMeta, angle: Angle): string[] {
  const rules = meta.cutaways?.rules;
  if (rules && Array.isArray(rules[angle])) return rules[angle];
  if (angle === "coOp" && rules && Array.isArray(rules.broadcast)) return rules.broadcast;
  if (angle === "blimp" && rules && Array.isArray(rules.aerial)) return rules.aerial;
  if (angle === "reverseBroadcast") return ["far_roof"];
  return [];
}

/** Toggles named roof/site cutaway groups on a loaded stadium scene for the active angle. */
export function applyCutaways(root: T.Object3D, meta: StadiumMeta, angle: Angle): string[] {
  const groups = meta.cutaways?.groups;
  if (!groups) return [];
  const hidden = hiddenCutawaysForAngle(meta, angle);
  const hiddenSet = new Set(hidden);
  for (const [groupKey, nodeNames] of Object.entries(groups)) {
    const visible = !hiddenSet.has(groupKey);
    for (const nodeName of nodeNames) {
      const node = root.getObjectByName(nodeName);
      if (node) node.visible = visible;
    }
  }
  return hidden;
}

/** Scales calibrated Cycles emissive materials cleanly for day vs. floodlit night matches. */
export function applyEmissiveProfile(root: T.Object3D, meta: StadiumMeta, night: boolean): void {
  const entries = meta.surfaces?.emissive_night;
  if (!entries || !entries.length) return;
  const byMat = new Map(entries.map((e) => [e.material, night ? e.night : e.day]));
  root.traverse((obj) => {
    if (!(obj instanceof T.Mesh)) return;
    const mats = Array.isArray(obj.material) ? obj.material : [obj.material];
    for (const mat of mats) {
      if (!mat || !("emissiveIntensity" in mat)) continue;
      const intensity = byMat.get(mat.name);
      if (intensity != null) (mat as T.MeshStandardMaterial).emissiveIntensity = intensity;
    }
  });
}

function isDescendantOfAny(obj: T.Object3D, names: Set<string>): boolean {
  let cur: T.Object3D | null = obj;
  while (cur) {
    if (cur.name && names.has(cur.name)) return true;
    cur = cur.parent;
  }
  return false;
}

/** Applies receiveShadow/castShadow flags respecting `no_shadow_cast` and night lighting. */
export function applyShadowFlags(root: T.Object3D, meta: StadiumMeta, night: boolean, shadowsEnabled: boolean): void {
  const noCast = new Set(meta.surfaces?.no_shadow_cast ?? []);
  const roofNodes = new Set<string>([
    ...(meta.cutaways?.groups?.near_roof ?? []),
    ...(meta.cutaways?.groups?.far_roof ?? []),
    ...(meta.cutaways?.groups?.left_roof ?? []),
    ...(meta.cutaways?.groups?.right_roof ?? []),
  ]);
  const roofCast = !night && (meta.lighting?.roof_cast_shadow ?? true);

  root.traverse((obj) => {
    if (!(obj instanceof T.Mesh)) return;
    obj.receiveShadow = shadowsEnabled;
    if (!shadowsEnabled) {
      obj.castShadow = false;
      return;
    }
    const mats = Array.isArray(obj.material) ? obj.material : [obj.material];
    const blockedByMat = mats.some((m) => m && noCast.has(m.name));
    const blockedByNode = isDescendantOfAny(obj, noCast);
    const inRoof = isDescendantOfAny(obj, roofNodes);
    obj.castShadow = !blockedByMat && !blockedByNode && (!inRoof || roofCast);
  });
}

async function fetchWithTimeout(url: string, signal: AbortSignal, timeoutMs: number): Promise<Response> {
  const controller = new AbortController();
  const onAbort = () => controller.abort(signal.reason);
  if (signal.aborted) controller.abort(signal.reason);
  else signal.addEventListener("abort", onAbort, { once: true });
  const timer = setTimeout(() => controller.abort(new Error(`Stadium asset timeout: ${url}`)), timeoutMs);
  try {
    return await fetch(url, { signal: controller.signal });
  } finally {
    clearTimeout(timer);
    signal.removeEventListener("abort", onAbort);
  }
}

async function resolveStadiumBundle(query: StadiumLookup): Promise<ResolvedStadium | null> {
  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    const { api } = await import("../../../../api");
    return await api.resolveStadiumAsset(query);
  }

  // Plain browser / dev preview fallback: probe `/stadiums/<slug>/meta.json` if served by Vite.
  const candidate = slugifyStadiumName(query.stadium_asset || query.stadium_name);
  if (!/^[a-z0-9][a-z0-9-]{1,62}$/.test(candidate)) return null;
  return {
    source: "builtin",
    slug: candidate,
    base_url: `/stadiums/${candidate}`,
    version: "dev",
  };
}

/** What to look for when the ground itself is at hand, and not a match in it. */
export const lookUp = ({ id, name, asset, source_ids, town }: Pick<Stadium, "id" | "name" | "asset" | "source_ids" | "town">): StadiumLookup => ({
  stadium_id: id ?? null,
  stadium_name: name,
  stadium_asset: asset ?? null,
  stadium_source_ids: source_ids ?? {},
  stadium_town: town ?? null,
});

/** False if the name led to a ground of the same name in another town. The app's own finder goes by the same rule. */
export function rightTown({ towns }: Pick<StadiumMeta, "towns">, query: StadiumLookup): boolean {
  if (query.stadium_asset || !towns?.length || !query.stadium_town) return true;
  const town = slugifyStadiumName(query.stadium_town);
  return towns.some((t) => slugifyStadiumName(t) === town);
}

/** Finds the authored bundle of a ground and reads its `meta.json`. Undefined if there is none that fits a pitch of `L` by `W` metres. */
export async function findStadium(query: StadiumLookup, L: number, W: number, signal: AbortSignal) {
  const resolved = await resolveStadiumBundle(query);
  signal.throwIfAborted();
  if (!resolved) return undefined;

  const qs = resolved.version ? `?v=${encodeURIComponent(resolved.version)}` : "";
  const metaResp = await fetchWithTimeout(`${resolved.base_url}/meta.json${qs}`, signal, LOAD_TIMEOUT_MS);
  if (!metaResp.ok) return undefined;
  const meta = validateStadiumMeta(await metaResp.json());
  if (!meta || !rightTown(meta, query)) return undefined;

  // Never distort structural architecture if a fixture uses radically incompatible dimensions.
  if (Math.abs(L - meta.pitch.length) > 8 || Math.abs(W - meta.pitch.width) > 8) {
    console.warn(`[stadiumModel] Skipping ${meta.slug}: pitch ${L}x${W} incompatible with ${meta.pitch.length}x${meta.pitch.width}`);
    return undefined;
  }
  return { resolved, meta, url: (file: string) => `${resolved.base_url}/${file}${qs}` };
}

/** The building of a bundle: its `model.glb`, or `lod_low.glb` on Low. */
async function readModel({ resolved, meta, url }: NonNullable<Awaited<ReturnType<typeof findStadium>>>, quality: Quality, signal: AbortSignal) {
  const modelFile = quality === "low" && meta.assets.lod_low ? meta.assets.lod_low : meta.assets.model;
  const glbResp = await fetchWithTimeout(url(modelFile), signal, LOAD_TIMEOUT_MS);
  signal.throwIfAborted();
  if (!glbResp.ok) return undefined;
  const glbBuffer = await glbResp.arrayBuffer();
  signal.throwIfAborted();

  const gltf = await new GLTFLoader().parseAsync(glbBuffer, `${resolved.base_url}/`);
  signal.throwIfAborted();
  const root = gltf.scene;
  root.name = `Stadium_${meta.slug}`;
  return root;
}

/** An authored ground without its seats table, for a view that has no crowd. */
export async function loadGround(query: StadiumLookup, L: number, W: number, quality: Quality, signal: AbortSignal) {
  const found = await findStadium(query, L, W, signal),
    root = found && (await readModel(found, quality, signal));
  return root && { meta: found.meta, root, base: found.resolved.base_url };
}

/**
 * Resolves and loads an authored 3D stadium bundle (`meta.json` + `model.glb`/`lod_low.glb`
 * + optional `seats.bin`). Returns `undefined` when no bundle matches, when loading fails, or when
 * the club has rebuilt its stands, allowing `stadium.ts` to fall back cleanly to procedural `buildStands()`.
 */
export async function loadStadiumModel(
  match: LiveStart | PlayedMatch,
  L: number,
  W: number,
  quality: Quality,
  signal: AbortSignal,
): Promise<LoadedStadiumModel | undefined> {
  const { visuals } = match;
  // The model shows the ground as it was. The Club Estate goes by the same rule.
  if (visuals?.bowl?.rebuilt) return undefined;
  const found = await findStadium(
    {
      stadium_id: visuals?.stadium_id ?? null,
      stadium_name: match.stadium ?? "",
      stadium_asset: visuals?.stadium_asset ?? null,
      stadium_source_ids: visuals?.stadium_source_ids ?? {},
      stadium_town: visuals?.stadium_town ?? null,
    },
    L,
    W,
    signal,
  );
  if (!found) return undefined;
  const { meta, resolved, url } = found;
  const [root, seatsBuffer] = await Promise.all([
    readModel(found, quality, signal),
    meta.assets.seats
      ? fetchWithTimeout(url(meta.assets.seats), signal, LOAD_TIMEOUT_MS)
          .then((r) => (r.ok ? r.arrayBuffer() : null))
          .catch(() => null)
      : Promise.resolve(null),
  ]);
  signal.throwIfAborted();
  return root && { slug: meta.slug, source: resolved.source, meta, root, seatsBuffer };
}

function contrastColour(bg: string): string {
  const c = new T.Color(bg);
  return c.r * 0.3 + c.g * 0.59 + c.b * 0.11 > 0.43 ? "#101c31" : "#ffffff";
}

/** What the boards of a nameless ground say when there are no sponsors on them. */
export const plainWords: [string, string] = ["Matchday", "Touchlines"];

export function createLedRibbonTexture(home: Pick<Team, "kit_primary">, words: [string, string]): T.CanvasTexture {
  const map = texture(1024, 96, (g) => {
    const bg = home.kit_primary || "#101b30";
    const fg = contrastColour(bg);
    g.fillStyle = bg;
    g.fillRect(0, 0, 1024, 96);
    g.fillStyle = "#0b1222";
    g.fillRect(512, 0, 512, 96);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = "900 54px sans-serif";
    g.fillStyle = fg;
    g.fillText(words[0].toUpperCase(), 256, 51, 470);
    g.fillStyle = "#c2fc51";
    g.fillText(words[1].toUpperCase(), 768, 51, 470);
    // Subtle LED pixel scanlines
    g.fillStyle = "#14142740";
    for (let y = 0; y < 96; y += 4) g.fillRect(0, y, 1024, 1);
  });
  // glTF V=0 is image top; CanvasTexture defaults to flipY=true.
  map.flipY = false;
  map.wrapS = T.RepeatWrapping;
  map.wrapT = T.ClampToEdgeWrapping;
  map.needsUpdate = true;
  return map;
}

function sponsorRibbon(adverts: Mark[]) {
  const map = texture(512 * adverts.length, 96, (g) => {
    adverts.forEach((mark, i) => {
      g.save();
      g.translate(512 * i, 0);
      paintAdvert(g, 512, 96, mark, true, 1);
      g.restore();
    });
  });
  map.flipY = false;
  map.wrapS = T.RepeatWrapping;
  return map;
}

/** Three letters for a club, as on a scoreboard: Riverton City is RCI. */
function clubCode(name: string): string {
  const [first = "", second = ""] = name.match(/[\p{L}\p{N}]+/gu) ?? [];
  return second.length > 1 ? first[0] + second.slice(0, 2) : first.slice(0, 3);
}

/** The words for a stand or a sign, always from the game's own names, so a renamed club or ground reads right. */
export function letteringWords(text: StadiumLettering["text"], home: { name: string; short_name: string }, stadium: string): string {
  const ground = stadium.trim() || home.name;
  const words = {
    stadium: ground,
    stadium_first_word: ground.split(/\s+/)[0],
    club: home.name,
    club_code: clubCode(home.short_name || home.name),
    club_last_word: home.name.trim().split(/\s+/).pop() ?? "",
  }[text];
  if (!words) return "";
  return words.trim().toUpperCase();
}

const LETTER_FONT = "900 100px Arial, Helvetica, sans-serif";

/** Draws words stretched to fill a box, whatever their length. */
function fillWords(g: CanvasRenderingContext2D, words: string, x: number, y: number, w: number, h: number, widest = Infinity) {
  g.save();
  g.font = LETTER_FONT;
  g.textAlign = "center";
  g.textBaseline = "alphabetic";
  const size = g.measureText(words);
  const high = Math.max(1, size.actualBoundingBoxAscent + size.actualBoundingBoxDescent);
  const up = h / high,
    across = Math.min(w / Math.max(1, size.width), up * widest);
  g.translate(x + w / 2, y + size.actualBoundingBoxAscent * up);
  g.scale(across, up);
  g.fillText(words, 0, 0);
  g.restore();
}

/** Letters made of whole seats, as clubs spell them: a seat is either white or left alone. */
function seatLetters(g: CanvasRenderingContext2D, words: string, seats: number, rows: number, cell: [number, number], between: boolean) {
  const [cw, ch] = cell,
    fine = 4;
  const sketch = document.createElement("canvas");
  sketch.width = seats * fine;
  sketch.height = rows * fine;
  const s = sketch.getContext("2d", { willReadFrequently: true });
  if (!s) return;
  const letters = [...words];
  // With something between them, every other place along the stand is a letter.
  const step = between ? 2 : 1;
  const share = sketch.width / (letters.length * step);
  s.fillStyle = "#fff";
  letters.forEach((letter, i) => {
    fillWords(s, letter, share * (i * step + 0.2), fine / 2, share * 0.6, sketch.height - fine, 1.5);
    if (!between) return;
    const x = share * (i * step + 1.5),
      r = sketch.height * 0.17;
    s.beginPath();
    s.moveTo(x, sketch.height / 2 - r);
    s.lineTo(x + r, sketch.height / 2);
    s.lineTo(x, sketch.height / 2 + r);
    s.lineTo(x - r, sketch.height / 2);
    s.fill();
  });
  const ink = s.getImageData(0, 0, sketch.width, sketch.height).data;
  for (let r = 0; r < rows; r++)
    for (let c = 0; c < seats; c++) {
      let sum = 0;
      for (let y = 0; y < fine; y++) for (let x = 0; x < fine; x++) sum += ink[((r * fine + y) * sketch.width + c * fine + x) * 4 + 3];
      if (sum > 127 * fine * fine) g.fillRect(c * cw + 1, r * ch + 1, cw - 2, ch * 0.78);
    }
}

/** Paints a stand's seat letters or a name plate. */
function letteringTexture(entry: StadiumLettering, words: string) {
  const { colour = "#f2f2ee", ground, seats = 0, rows = 0, aspect = 4 } = entry;
  const map =
    seats && rows
      ? texture(seats * 10, rows * 16, (g) => {
          g.fillStyle = colour;
          seatLetters(g, words, seats, rows, [10, 16], entry.between === "diamond");
        })
      : texture(1024, ground ? Math.round(1024 / aspect) : 512, (g) => {
          const { width, height } = g.canvas;
          if (ground) {
            g.fillStyle = ground;
            g.fillRect(0, 0, width, height);
          }
          g.fillStyle = colour;
          const edge = ground ? height * 0.2 : 4;
          fillWords(g, words, edge, edge, width - edge * 2, height - edge * 2, ground ? 1.15 : Infinity);
        });
  map.flipY = false;
  return map;
}

function meshMaxU(mesh: T.Mesh): number {
  const uv = mesh.geometry?.attributes?.uv;
  if (!uv) return 1;
  let maxU = 0;
  for (let i = 0; i < uv.count; i++) {
    const u = Math.abs(uv.getX(i));
    if (u > maxU) maxU = u;
  }
  return maxU;
}

/** Paints the parts of a model that carry the colours of its club. */
export function recolour(root: T.Object3D, meta: StadiumMeta, home: Pick<Team, "kit_primary" | "kit_secondary">) {
  if (!meta.surfaces?.team_recolour?.length) return;
  const tintMap = new Map(
    meta.surfaces.team_recolour.map((t) => [t.material, new T.Color(t.role === "secondary" ? home.kit_secondary : home.kit_primary)]),
  );
  root.traverse((obj) => {
    if (!(obj instanceof T.Mesh)) return;
    const mats = Array.isArray(obj.material) ? obj.material : [obj.material];
    for (const mat of mats) {
      if (mat && "color" in mat) {
        const tint = tintMap.get(mat.name);
        if (tint) (mat as T.MeshStandardMaterial).color.copy(tint);
      }
    }
  });
}

/** Binds one picture onto every declared `Hook_Scoreboard_*` mesh. */
export function showOn(root: T.Object3D, meta: StadiumMeta, screen: T.Texture) {
  if (!meta.surfaces?.scoreboards?.length) return;
  const sbMat = new T.MeshBasicMaterial({ map: screen, toneMapped: false });
  for (const entry of meta.surfaces.scoreboards) {
    root.getObjectByName(entry.node)?.traverse((child) => {
      if (child instanceof T.Mesh) {
        child.material = sbMat;
        child.castShadow = false;
      }
    });
  }
}

/** Hangs a ribbon onto every declared `Hook_LED_*` mesh. `share` is the part of its boards that fits where the club's own ribbon does. */
export function hangBoards(root: T.Object3D, meta: StadiumMeta, ribbon: T.Texture, share = 1) {
  for (const entry of meta.surfaces?.led_boards ?? []) {
    root.getObjectByName(entry.node)?.traverse((child) => {
      if (!(child instanceof T.Mesh)) return;
      const alreadyTiled = meshMaxU(child) > 1.5;
      const repeatX = (alreadyTiled ? 1 : (entry.repeat_x ?? 2)) * share;
      const tex = repeatX === 1 ? ribbon : ribbon.clone();
      if (tex !== ribbon) {
        tex.repeat.set(repeatX, 1);
        tex.needsUpdate = true;
      }
      child.material = new T.MeshBasicMaterial({ map: tex, toneMapped: false });
      child.castShadow = false;
    });
  }
}

/** Seat letters and name plates, in the game's own names. */
export function letter(root: T.Object3D, meta: StadiumMeta, home: Pick<Team, "name" | "short_name">, stadium: string, night: boolean) {
  for (const entry of meta.surfaces?.lettering ?? []) {
    const node = root.getObjectByName(entry.node);
    const words = letteringWords(entry.text, home, stadium);
    if (!node) continue;
    if (!words) {
      node.visible = false;
      continue;
    }
    const map = letteringTexture(entry, words);
    const paint = new T.MeshStandardMaterial({ map, roughness: 0.55, side: T.DoubleSide, alphaTest: entry.ground ? 0 : 0.5 });
    if (entry.ground) {
      paint.emissive.set(0xffffff);
      paint.emissiveMap = map;
      paint.emissiveIntensity = night ? 0.45 : 0;
      paint.userData.glow = [0, 0.45];
    }
    node.traverse((child) => {
      if (!(child instanceof T.Mesh)) return;
      child.material = paint;
      child.castShadow = false;
    });
  }
}

/**
 * Mounts a loaded 3D stadium shell onto the match scene, wires live scoreboards,
 * LED perimeter boards, day/night emissives, shadows, interactive dugouts, and
 * animated `hybridCrowd()` supporters.
 */
export function mountStadiumModel(
  scene: T.Scene,
  loaded: LoadedStadiumModel,
  venue: Venue,
  L: number,
  W: number,
  night: boolean,
  crowdMap: T.Texture,
  budget: Budget,
  fansSheet?: T.Texture,
  brands?: [TeamBrand, TeamBrand],
) {
  const { meta, root } = loaded;
  const { home, away, stadium, attendance, away_attendance } = venue;
  // What the dugouts, the tunnel and the flags wear. A nameless ground leaves them their colours alone.
  const nameless = !!meta.surfaces?.nameless;
  const sides = [home, away].map((team) => (nameless ? { ...team, name: "", short_name: "" } : team)) as [Team, Team];
  const badges = nameless ? undefined : brands;

  // Canonical bundle origin is pitch centre; runtime world pitch spans [0..L] x [0..W].
  root.position.set(L * 0.5, 0, W * 0.5);
  scene.add(root);

  // Calibrate day/night emissives, shadow flags, and optional team recolour hooks.
  applyEmissiveProfile(root, meta, night);
  applyShadowFlags(root, meta, night, budget.shadow > 0);

  recolour(root, meta, home);

  // Live rewind-safe scoreboard texture bound onto every declared `Hook_Scoreboard_*` mesh.
  const screen = texture(768, 256, () => {});
  screen.flipY = false;
  let lastDisplay = "";
  function updateScoreboard(minute: number, score: string) {
    const key = `${minute} ${score}`;
    if (lastDisplay === key) return;
    lastDisplay = key;
    const g = (screen.image as HTMLCanvasElement).getContext("2d");
    if (!g) return;
    g.fillStyle = "#081426";
    g.fillRect(0, 0, 768, 256);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = "bold 44px sans-serif";
    g.fillStyle = "#93ebcc";
    g.fillText(`MATCHDAY   •   ${minute}′`, 384, 48);
    g.fillStyle = "#ffffff";
    g.font = "900 108px sans-serif";
    g.fillText(score, 384, 153, 208);
    for (const [team, x, side] of [
      [home, 135, "HOME"],
      [away, 633, "AWAY"],
    ] as const) {
      g.fillStyle = team.kit_primary;
      g.fillRect(x - 115, 85, 230, 128);
      g.font = "bold 48px sans-serif";
      g.fillStyle = contrastColour(team.kit_primary);
      g.fillText(nameless ? side : team.short_name.toUpperCase(), x, 149, 211);
    }
    screen.needsUpdate = true;
  }

  showOn(root, meta, screen);
  updateScoreboard(0, "0 – 0");

  // Live club/venue LED perimeter board texture bound onto declared `Hook_LED_*` meshes.
  if (meta.surfaces?.led_boards?.length) {
    const adverts = perimeter([home, away], brands)
      .filter((mark) => !nameless || !mark.club)
      .slice(0, 4);
    const baseLedTex = adverts.length
      ? sponsorRibbon(adverts)
      : createLedRibbonTexture(home, nameless ? plainWords : [home.name, stadium || "Touchlines"]);
    // The club's own ribbon holds two boards. One with more covers as many metres for each.
    hangBoards(root, meta, baseLedTex, adverts.length ? 2 / adverts.length : 1);
  }

  letter(root, meta, home, stadium, night);

  // Keep interactive bolstered +Z dugouts so Manager POV, Dugout Seat, and subs work on every venue.
  if (!meta.touchline?.hide_procedural_dugouts) {
    dugouts(scene, L, W, sides, budget.detail, true);
  }

  const way = modelTunnel(
    scene,
    root,
    L,
    W,
    { name: sides[0].name, colours: [home.kit_primary, home.kit_secondary], crest: badges?.[0].crest },
    budget.detail,
    night,
  );

  // Populate animated home & away spectators from `seats.bin` via existing `hybridCrowd()`.
  let animateCrowd: (
    time: number,
    team: number,
    age: number,
    camera: T.PerspectiveCamera,
    height: number,
    pulse?: Pulse,
    welcome?: number,
  ) => number = () => 0;
  let wave: ReturnType<typeof wavedFlags> = () => {};

  if (loaded.seatsBuffer) {
    try {
      const capacity = venue.visuals?.capacity ?? meta.seats?.capacity ?? 45_000;
      const occupancy = attendance == null ? 0.92 : Math.min(1, attendance / Math.max(1, capacity));
      const awayShare = away_attendance != null && attendance ? away_attendance / attendance : 0.10;
      const decoded = decodeSeatsBin(loaded.seatsBuffer, {
        L,
        W,
        seed: home.club_id,
        occupancy,
        awayShare,
        budgetRows: budget.rows,
        night,
      });
      for (const group of [decoded.far, ...decoded.sections]) {
        const kept = group.matrices.map((_, i) => i).filter((i) => !way.inside(group.matrices[i].elements[12], group.matrices[i].elements[14]));
        if (kept.length === group.matrices.length) continue;
        group.data = kept.flatMap((i) => group.data.slice(i * 4, i * 4 + 4));
        group.matrices = kept.map((i) => group.matrices[i]);
      }
      if (decoded.occupiedSeats > 0) {
        animateCrowd = hybridCrowd(
          scene,
          decoded.far,
          decoded.sections,
          crowdMap,
          home.kit_primary,
          away.kit_primary,
          budget,
          fansSheet,
        );
        wave = wavedFlags(scene, [decoded.far, ...decoded.sections], sides, badges, L, W, budget.detail, night);
      }
    } catch (err) {
      console.warn(`[stadiumModel] Failed to decode seats.bin for ${meta.slug}`, err);
    }
  }

  let lastCutawayAngle: Angle | undefined;
  const draw = (
    time: number,
    team: number,
    age: number,
    camera: T.PerspectiveCamera,
    height: number,
    minute: number,
    score: string,
    pulse: Pulse,
    angle?: Angle,
  ) => {
    updateScoreboard(minute, score);
    if (angle && angle !== lastCutawayAngle) {
      lastCutawayAngle = angle;
      applyCutaways(root, meta, angle);
    }
    const welcome = greeting(angle);
    wave(time, welcome, pulse);
    return animateCrowd(time, team, age, camera, height, pulse, welcome);
  };
  return Object.assign(draw, { exit: way.exit });
}
