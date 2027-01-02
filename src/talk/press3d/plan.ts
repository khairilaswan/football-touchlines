import type { LookOutfit, MatchLook, PressGuest, Reporter, Turn } from "../../types";
import { sameWho } from "../chatHelpers";
import { randomStream } from "../../screens/career/live/three/surfaces";
import type { Chair, Job, Reaction } from "./guest";
import type { Person } from "./person";

// Who comes to the press conference, where they sit, what they wear and how
// they take it. No drawing in here. The reporters are those of the game, the
// others fill the room and never say a word.

// ------------------------------------------------------------------ places

/** From the middle to the walls, and height of the ceiling. The manager sits at +z and looks to -z. */
export const ROOM = { w: 4.25, d: 5.2, h: 3.05 };
/** The stage under the table begins here. */
export const STAGE = { z: 2.72, height: 0.18 };
/** Its top, above the stage. */
export const TABLE = { z: 3.55, width: 3.4, depth: 0.7, height: 0.74 };
export const SEAT = 0.455;
const atTable = (x: number): Chair => ({ x, z: TABLE.z + 0.66, floor: STAGE.height, seat: SEAT, yaw: Math.PI });
export const MANAGER = atTable(-0.42);
/** Beside the manager, when somebody from the club comes along. The press officer then moves to the end of the table. */
export const GUEST = atTable(0.56);
export const officerAt = (guest: boolean) => atTable(guest ? 1.4 : 0.68);

/** All chairs of the press, row by row from the front. Nobody sits right behind somebody else. */
export const CHAIRS: Chair[] = [0, 1, 2, 3].flatMap((row) => {
  const n = 6 + (row % 2);
  return Array.from({ length: n }, (_, i) => ({ x: (i - (n - 1) / 2) * 0.69, z: 1.42 - row * 0.94, floor: 0, seat: SEAT, yaw: 0 }));
});
const chair = (row: number, i: number) => row * 6 + Math.floor(row / 2) + i;
/** The places of the reporters of the game: seen from the top table, no head hides another. */
const FRONT = [chair(0, 1), chair(0, 3), chair(1, 2), chair(0, 4), chair(1, 3), chair(0, 0)];
/** The places that fill up next. */
const NEXT = [
  ...[chair(0, 2), chair(2, 3), chair(2, 1), chair(1, 5), chair(3, 5), chair(2, 5), chair(3, 2), chair(1, 6)],
  ...[chair(3, 0), chair(2, 2), chair(3, 4), chair(1, 1), chair(2, 4), chair(3, 1), chair(3, 3)],
];
/** Low stools beside the rows, for the photographers. */
const STOOLS: Chair[] = [
  { x: 2.72, z: -0.35, floor: 0, seat: 0.42, yaw: -0.62 },
  { x: -2.72, z: -0.75, floor: 0, seat: 0.42, yaw: 0.44 },
  { x: -2.9, z: 0.75, floor: 0, seat: 0.42, yaw: 0.62 },
];

// ------------------------------------------------------------------ people

/** The game keeps no gender for its reporters. With one of these first names it is a woman who comes. */
const WOMEN = new Set(
  (
    "Abigail Alice Alison Amanda Amelia Amy Ana Andrea Angela Anna Anne Annie Beatriz Beth Camila Carla Carmen Carol Caroline Catherine Charlotte Chiara Chloe Claire Clara " +
    "Daniela Debbie Deborah Diana Donna Eleanor Elena Elisa Elizabeth Ella Emily Emma Eva Eve Fiona Florence Francesca Gabby Gabriela Georgia Gemma Giulia Grace Hannah Hayley Heather Helen Helena " +
    "Ines Ingrid Isabel Isabella Isabelle Isla Jacqui Jane Jennifer Jenny Jessica Jill Joanna Julia Julie Karen Kate Katherine Katie Kelly Kirsty Laura Lauren Leah Linda Lisa Lola Louise Lucia Lucy " +
    "Maria Marie Marina Martina Mary Megan Melissa Mia Michelle Monica Natalie Nicole Nina Olivia Patricia Paula Phoebe Poppy Rachel Rebecca Rosa Rose Ruth Sally Samantha Sandra Sara Sarah Silvia Sofia " +
    "Sophia Sophie Stephanie Susan Suzanne Suzy Tamara Teresa Tina Valentina Vanessa Vicki Victoria Yasmin Zoe"
  ).split(" "),
);
export const isWoman = (name: string) => WOMEN.has(name.trim().split(/\s+/)[0]);

export type Random = () => number;
const pick = <V>(r: Random, list: readonly V[]) => list[Math.floor(r() * list.length) % list.length];
export const mix = (seed: number, k: number) => Math.imul(seed ^ Math.imul(k + 1, 0x9e3779b1), 0x85ebca6b) >>> 0;

const HAIR = { light: ["Brown", "Dark brown", "Light brown", "Blond", "Brown", "Dark brown", "Light brown", "Black", "Blond", "Dark brown", "Auburn"], dark: ["Black", "Dark brown", "Jet black"] };
// Mostly loose hair: tied back it looks short from the front.
const HERS = ["Long wavy", "Curtains", "Long wavy", "Curtains", "Long wavy", "Ponytail"],
  HIS = ["Side parting", "Short crop", "Crew cut", "Curly top", "Buzz cut", "Textured crop", "Side parting", "Receding", "Clean bald", "Messy fringe"];

/** Somebody whom the game does not know. */
export function stranger(r: Random): { sex: Person["sex"]; look: Partial<MatchLook> } {
  const sex = r() < 0.45 ? "woman" : "man",
    skin_tone = pick(r, [1, 2, 2, 3, 3, 4, 5, 6]),
    dark = skin_tone >= 5;
  const hair_style = sex === "woman" ? (dark && r() < 0.6 ? pick(r, ["Braids", "Afro"]) : pick(r, HERS)) : dark ? pick(r, ["Buzz cut", "Short crop", "Clean bald", "Afro"]) : pick(r, HIS);
  const look: Partial<MatchLook> = { skin_tone, hair_style, hair_colour: pick(r, dark ? HAIR.dark : HAIR.light), face_seed: Math.floor(r() * 1e9) };
  if (sex === "man") {
    if (r() < 0.28) look.greying = 30 + 50 * r();
    look.facial_hair = pick(r, ["none", "none", "stubble", "stubble", "beard", "goatee"]);
  }
  return { sex, look };
}

export const SHIRTS: Person["top"][] = [
  { kind: "shirt", weave: "cotton", colour: "#dfe8f2", second: "#5d82b4", pattern: "stripes" },
  { kind: "shirt", weave: "cotton", colour: "#a9c1dc" },
  { kind: "shirt", weave: "cotton", colour: "#ecebe4" },
  { kind: "shirt", weave: "cotton", colour: "#dcd6c8", second: "#7f4a3f", pattern: "check" },
  { kind: "shirt", weave: "cotton", colour: "#c9d3d2", second: "#3d5a66", pattern: "check" },
  { kind: "shirt", weave: "denim", colour: "#5b7592" },
  { kind: "shirt", weave: "cotton", colour: "#39434f" },
];
export const KNITS = ["#3b4653", "#7a3138", "#56634f", "#a79a84", "#2b3038", "#8f6f45", "#6b7d8e"].map((colour): Person["top"] => ({ kind: "jumper", weave: "knit", colour }));
const ZIPS = ["#27303b", "#4b5a52", "#6d7277"].map((colour): Person["top"] => ({ kind: "zip", weave: "jersey", colour }));
const HOODS = [
  ["#8a8f94", "#5e6368"],
  ["#2c3137", "#2c3137"],
  ["#5b6f63", "#45564c"],
].map(([colour, second]): Person["top"] => ({ kind: "hoodie", weave: "jersey", colour, second, pattern: "marl" }));
export const JACKETS = [
  ["#262e3b", "#eeece6"],
  ["#4a4640", "#dfe6ee"],
  ["#23262b", "#a9b9cb"],
  ["#5c5a55", "#f0efe9"],
].map(([colour, under]): Person["top"] => ({ kind: "jacket", weave: "wool", colour, under }));
export const TROUSERS: Person["trousers"][] = [
  { weave: "denim", colour: "#2f3c50" },
  { weave: "denim", colour: "#3d4d63" },
  { weave: "chino", colour: "#33373d" },
  { weave: "chino", colour: "#6f6552" },
  { weave: "denim", colour: "#22262d" },
];
export const SHOES: Person["shoes"][] = [
  ["#e4e4df", "#d8d8d2", "#f0f0ec"],
  ["#2c2320", "#2c2320", "#17130f"],
  ["#23262a", "#23262a", "#e9e9e4"],
  ["#5a4230", "#5a4230", "#2a2019"],
];

const WEAVES = { jacket: "wool", shirt: "cotton", jumper: "knit", zip: "jersey", hoodie: "jersey" } as const;
/** The clothes that were picked for somebody in the appearance editor. */
export function clothesOf({ top, colour, pattern, second, under, tie, trousers, trousers_colour, shoes }: LookOutfit): Pick<Person, "top" | "trousers" | "shoes" | "socks"> {
  const light = Number.parseInt(shoes.slice(3, 5), 16) > 130;
  return {
    top: { kind: top, weave: WEAVES[top], colour, pattern: pattern ?? "plain", second: second ?? undefined, under: under ?? undefined, tie: tie ?? undefined },
    trousers: { weave: trousers, colour: trousers_colour },
    shoes: [shoes, shoes, light ? "#f0f0ec" : "#17130f"],
    socks: "#1d2024",
  };
}

/** A list in an order of its own, again and again, so that no two people next to each other wear the same. */
function deck<V>(r: Random, list: readonly V[]) {
  const left = list.map((v) => [r(), v] as const).sort((a, b) => a[0] - b[0]);
  return () => {
    const next = left.shift()!;
    left.push(next);
    return next[1];
  };
}
/** Everyday clothes for a whole room. Television dresses up, and the fan sites do not. */
export function dresser(r: Random) {
  const shirt = deck(r, SHIRTS),
    knit = deck(r, KNITS),
    zip = deck(r, ZIPS),
    hood = deck(r, HOODS),
    jacket = deck(r, JACKETS),
    trousers = deck(r, TROUSERS),
    shoes = deck(r, SHOES);
  const usual = deck(r, [shirt, knit, shirt, zip, knit, shirt, hood]);
  return (medium = ""): Pick<Person, "top" | "trousers" | "shoes" | "socks"> => {
    const own = /fan|online|web|blog/i.test(medium),
      smart = /tv|television/i.test(medium) ? 0.8 : own ? 0 : 0.17;
    const top = r() < smart ? jacket() : own && r() < 0.5 ? hood() : usual()();
    return { top, trousers: trousers(), shoes: shoes(), socks: "#23262b" };
  };
}
export const frames = (r: Random, share: number) => (r() < share ? pick(r, ["#17181a", "#17181a", "#4a2f20", "#6b6f73"]) : undefined);

export interface Attendee {
  chair: Chair;
  job: Job;
  person: Person;
  /** Index in `presser.reporters`, for those who are in the game. */
  reporter?: number;
}

/** How a reporter takes it down. */
const tools = (medium: string, luck: number): Job =>
  /tv|television|radio/i.test(medium) ? (luck < 0.6 ? "phone" : "notes") : /fan|online|web|blog/i.test(medium) ? (luck < 0.55 ? "laptop" : "phone") : luck < 0.6 ? "laptop" : "notes";

/** How many come besides the reporters of the game. */
export const crowd = (reputation: number) => Math.round(Math.max(0, Math.min(1, (reputation - 38) / 50)) * 9 + 4);
export const photographers = (reputation: number) => 1 + Number(reputation > 58) + Number(reputation > 78);
export const televisions = (reputation: number) => Math.max(0, Math.min(3, Math.ceil((reputation - 45) / 14)));

/**
 * Everybody in the seats of the press. `face` is how the game draws a reporter elsewhere, and `most` is for how many
 * strangers this PC has the time.
 */
export function attendance(
  reporters: Pick<Reporter, "id" | "name" | "medium">[],
  face: (id: number) => Partial<MatchLook>,
  { reputation, seed, most = 99 }: { reputation: number; seed: number; most?: number },
): Attendee[] {
  const clothes = dresser(randomStream(mix(seed, 22)));
  const out = reporters.slice(0, FRONT.length).map(({ id, name, medium }, i): Attendee => {
    const r = randomStream(mix(id, 11)),
      sex = isWoman(name) ? "woman" : "man";
    const look = { ...face(id) };
    if (sex === "woman" && !/long|pony|tied|braid|curtain|afro/i.test(look.hair_style ?? "")) look.hair_style = (look.skin_tone ?? 1) >= 5 ? pick(r, ["Braids", "Afro"]) : pick(r, HERS);
    return { chair: CHAIRS[FRONT[i]], job: tools(medium, r()), reporter: i, person: { seed: mix(id, 12), sex, look, ...clothes(medium), glasses: frames(r, 0.35) } };
  });
  const r = randomStream(mix(seed, 21)),
    more = Math.min(most, crowd(reputation)),
    lenses = Math.min(photographers(reputation), Math.ceil(more / 3));
  for (let i = 0; i < more; i++) {
    const shoots = i < lenses,
      { sex, look } = stranger(r),
      u = r();
    const job: Job = shoots ? "camera" : u < 0.46 ? "laptop" : u < 0.66 ? "notes" : u < 0.84 ? "phone" : "listen";
    const place = shoots ? STOOLS[i] : CHAIRS[NEXT[i - lenses]];
    if (!place) break;
    const worn = clothes();
    // Glasses would sit in the camera.
    out.push({ chair: place, job, person: { seed: mix(seed, 30 + i), sex, look, ...worn, glasses: shoots ? undefined : frames(r, 0.3) } });
  }
  return out;
}

/** The press officer, who stays the same for a club. */
export function officer(club: number): Person {
  const r = randomStream(mix(club, 41)),
    { sex, look } = stranger(r);
  return { seed: mix(club, 42), sex, look, top: JACKETS[0], trousers: TROUSERS[2], shoes: SHOES[1], socks: "#1d2024", glasses: frames(r, 0.5) };
}

// ------------------------------------------------------------------ mood

const ramp = (v: number, from: number, to: number) => {
  const t = Math.max(0, Math.min(1, (v - from) / (to - from)));
  return t * t * (3 - 2 * t);
};
/** From the -10 to 10 of the game to 0 (relaxed) to 1 (hostile). */
export const tension = (heat: number) => ramp(heat, -3, 8);
/** From the warmth of a reporter to -1 (cannot stand you) to 1 (a friend). */
export const fondness = (warmth: number) => Math.max(-1, Math.min(1, warmth / 6));

export type Cue = { kind: Reaction; share: number; strength: number };
/** What the line that describes the room looks like, see `room_line` in press.rs. */
const LINES: [RegExp, Cue[]][] = [
  [/laugh|smiles|relaxes|grins/i, [{ kind: "laugh", share: 0.75, strength: 0.9 }]],
  [/cameras flash/i, [{ kind: "flash", share: 1, strength: 1 }]],
  [/silence|gasps|winces/i, [{ kind: "jolt", share: 1, strength: 1 }, { kind: "scribble", share: 0.9, strength: 1 }, { kind: "flash", share: 1, strength: 1 }]],
  [/scribble|underline|every pen|keyboards|online in minutes/i, [{ kind: "scribble", share: 0.85, strength: 1 }]],
  [/murmur|glances|buzzes|mutters|sceptical/i, [{ kind: "mutter", share: 0.6, strength: 0.9 }]],
  [/groan/i, [{ kind: "shake", share: 0.6, strength: 1 }]],
  [/look up|attention|follow-up/i, [{ kind: "jolt", share: 0.8, strength: 0.6 }]],
  [/heads nod/i, [{ kind: "nod", share: 0.75, strength: 1 }]],
];
export const roomCues = (line: string): Cue[] => LINES.flatMap(([words, cues]) => (words.test(line) ? cues : []));

/** How the room takes an answer: by what the game says about it, or else by how much it warmed up or cooled down. */
export function takes(lines: string[], heat: number): Cue[] {
  const told = lines.flatMap(roomCues);
  if (told.length) return told;
  if (heat >= 2) return [{ kind: "mutter", share: 0.45, strength: 0.8 }, { kind: "scribble", share: 0.5, strength: 1 }, { kind: "flash", share: 0.6, strength: 0.8 }];
  if (heat <= -1) return [{ kind: "nod", share: 0.5, strength: 0.8 }, { kind: "scribble", share: 0.35, strength: 0.8 }];
  return [{ kind: "scribble", share: 0.55, strength: 0.8 }, { kind: "nod", share: 0.15, strength: 0.6 }];
}

/** The lines that the game wrote about the room since turn `from`. */
export const aboutRoom = (turns: Pick<Turn, "user" | "tone" | "text" | "speaker">[], from: number) =>
  turns.slice(from).flatMap((t) => (!t.user && t.tone === "room" && !t.speaker ? [t.text] : []));

/** Seconds that somebody needs for these words. */
export const spoken = (text: string) => Math.max(1.6, Math.min(14, text.trim().split(/\s+/).length / 2.7));

/** One of the reporters by number, or somebody at the table. */
export type Voice = number | "manager" | "guest";
/** Who says a line: a reporter, the manager, whoever sits beside the manager, or nobody when the game describes the room. */
export function whoSays(turn: Pick<Turn, "user" | "tone" | "speaker" | "speaker_who">, reporters: Pick<Reporter, "id" | "name">[], floor: number | null, guest?: Pick<PressGuest, "who"> | null): Voice | null {
  if (turn.user) return "manager";
  const who = turn.speaker_who,
    name = turn.speaker?.split(" · ")[0].trim();
  if (who && guest && sameWho(who, guest.who)) return "guest";
  const at = reporters.findIndex((r) => (who?.kind === "journalist" ? who.id === r.id : r.name === name));
  if (at >= 0) return at;
  return who || name || turn.tone === "room" ? null : floor;
}

export interface Beat {
  who: Voice;
  /** Seconds from now, and how long it takes. */
  at: number;
  seconds: number;
}
/** New lines one after the other, and when the room has heard the manager. `heard` when the manager has spoken already. */
export function beats(
  turns: Parameters<typeof whoSays>[0][] & Pick<Turn, "text">[],
  reporters: Pick<Reporter, "id" | "name">[],
  floor: number | null,
  heard: boolean,
  guest?: Parameters<typeof whoSays>[3],
) {
  const out: Beat[] = [];
  let at = 0.15,
    landed = 0.15;
  for (const turn of turns) {
    const who = whoSays(turn, reporters, floor, guest);
    if (who === null || (who === "manager" && heard)) continue;
    // Nobody waits for a long answer that is on the screen already.
    const seconds = who === "manager" ? Math.min(5, spoken(turn.text)) : spoken(turn.text);
    if (who !== "manager") at += 1;
    out.push({ who, at, seconds });
    at += seconds + 0.3;
    // The room reacts to the last word from the table.
    if (who === "manager" || who === "guest") landed = at - 0.3;
  }
  return { beats: out, landed };
}

// ------------------------------------------------------------------ view

export type PressView = "room" | "text";
export type Seat = "mine" | "press";
export const PRESS_VIEW = "fsw.press.view";
export const savedPressView = (value: string | null = localStorage.getItem(PRESS_VIEW)): PressView | null => (value === "room" || value === "text" ? value : null);
export const savePressView = (view: PressView, key = PRESS_VIEW) => localStorage.setItem(key, view);
/** The room unless the player chose the text, or this PC has no graphics card or too little memory for it. */
export const openingPressView = (saved: PressView | null, software: boolean, short: boolean): PressView => saved ?? (software || short ? "text" : "room");
