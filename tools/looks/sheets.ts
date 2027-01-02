// Draws the small pictures of the appearance editor again, for after a change
// of a list in src/components/looks.ts or of the 3D model. Run `npx vite`, open
// /tools/looks/sheets.html (?only=beards for one sheet) and save the links.
import { BEARDS, FRAME_SHAPES, HAIR_GROUPS, OUTFITS } from "../../src/components/looks";
import { ACROSS } from "../../src/studio/looks/pictures";
import { IDEAS, type Mood, type Sex, type Shot } from "../../src/studio/looks/plan";
import { mountLook } from "../../src/studio/looks/stage";
import { clothesOf } from "../../src/talk/press3d/plan";
import { loadWardrobe } from "../../src/talk/press3d/wardrobe";
import type { MatchLook } from "../../src/types";

const SIZE = 160;
interface Tile {
  look: Partial<MatchLook>;
  shot?: Shot;
  /** Turned on by this much from where the shot looks from. */
  turn?: number;
  /** Closer, towards a height in the picture from -0.5 to 0.5. */
  close?: [factor: number, up: number];
  mood?: Mood;
}
const DARK = OUTFITS.find(([name]) => name === "Jumper")![1];
const face = (sex: Sex): MatchLook => ({
  ...{ skin_tone: 3, hair_style: "Short crop", hair_colour: "Dark brown", build: "athletic", facial_hair: "clean_shaven", outfit: DARK },
  ...(sex === "man" ? { face_seed: 20 } : { skin_tone: 2, face_seed: 5, jaw_width: 18, face_width: 35, brow_thickness: 30, lip_fullness: 60 }),
});
const TIED = /tied|pony|bun|knot|plait|Half up|Cornrow|Mullet/i;
const hair = HAIR_GROUPS.flatMap(([group, styles]) =>
  styles.map(
    (hair_style): Tile => ({
      look: { hair_style, ...(group.startsWith("Curls") && { skin_tone: 5, hair_colour: "Black" }) },
      turn: TIED.test(hair_style) ? 1.15 : group === "Fades" || group === "Very short" ? 0.75 : 0.4,
      // Long hair needs room below, and short hair a close look.
      close: group === "Long" || TIED.test(hair_style) || /Bob|Shag|Locs|Dread|Braids/i.test(hair_style) ? [0.9, -0.2] : [0.7, 0.16],
    }),
  ),
);
const sheets: Record<string, [Sex, Tile[]]> = {
  "hair-man": ["man", hair],
  "hair-woman": ["woman", hair],
  beards: ["man", BEARDS.map(([, look]) => ({ look: { ...look, hair_style: "Crew cut" }, turn: 0.2, close: [0.62, -0.42] }))],
  frames: ["man", FRAME_SHAPES.map(([frames]) => ({ look: { eyewear: "glasses", frames, hair_style: "Crew cut" }, turn: 0.08, close: [0.5, 0.06] }))],
  "ideas-man": ["man", IDEAS.man.map(([, look]) => ({ look, shot: "bust", close: [0.62, 0.32] }))],
  "ideas-woman": ["woman", IDEAS.woman.map(([, look]) => ({ look, turn: TIED.test(look.hair_style!) ? 0.85 : 0, shot: "bust", close: [0.62, 0.32], mood: "smile" }))],
};

const only = new URLSearchParams(location.search).get("only"),
  frame = document.getElementById("one")!,
  art = await loadWardrobe(new AbortController().signal);
for (const [name, [sex, tiles]] of Object.entries(sheets)) {
  if (only && only !== name) continue;
  const canvas = document.createElement("canvas"),
    sheet = document.createElement("canvas"),
    look = (own: Partial<MatchLook>) => ({ ...face(sex), ...own }),
    person = (own: MatchLook) => ({ seed: 7, sex, ...clothesOf(own.outfit ?? DARK) });
  frame.replaceChildren(canvas);
  Object.assign(sheet, { width: SIZE * ACROSS, height: SIZE * Math.ceil(tiles.length / ACROSS) });
  const g = sheet.getContext("2d")!,
    away = new AbortController(),
    stage = mountLook(canvas, { quality: "high", look: look({}), model: { kind: "person", art, person: person(look({})) } }, { slow() {}, lost: () => console.error("lost") }, away.signal);
  tiles.forEach(({ look: own, shot = "face", turn = 0, close, mood = "calm" }, i) => {
    const next = look(own),
      box = canvas.getBoundingClientRect();
    stage.wear(next, person(next));
    stage.look(shot);
    stage.turn(turn);
    stage.feel(mood);
    if (close) canvas.dispatchEvent(new WheelEvent("wheel", { deltaY: Math.log(close[0]) / 0.0011, clientX: box.left, clientY: box.top + box.height * (0.5 - close[1]) }));
    stage.still(40);
    g.drawImage(canvas, (i % ACROSS) * SIZE, Math.floor(i / ACROSS) * SIZE, SIZE, SIZE);
  });
  away.abort();
  const link = document.createElement("a"),
    image = new Image();
  link.href = image.src = sheet.toDataURL("image/webp", 0.84);
  link.download = `${name}.webp`;
  link.textContent = `${name}.webp`;
  document.body.append(link, image);
}
Object.assign(window, { ready: true });
