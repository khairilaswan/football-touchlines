import assert from "node:assert/strict";
import test from "node:test";
import { BEARDS, DYES, HAIR_GROUPS, hairColour, OUTFITS } from "../../components/looks";
import { portrait, sliders, type Line } from "../../screens/career/live/three/portrait";
import type { MatchLook } from "../../types";
import { another, beardOf, changed, coloured, cut, dressedUp, IDEAS, marked, NATURALS, partsFor, put, shaped, shaven, shuffled, someone, type Part, type Sex } from "./plan";

const base: MatchLook = { skin_tone: 3, hair_style: "Short crop", hair_colour: "Brown", build: "athletic", face_seed: 7 };
const styles = HAIR_GROUPS.flatMap(([, names]) => names);
/** The same dice each time. */
function dice(seed: number) {
  return () => ((seed = (seed * 48271) % 2147483647) / 2147483647);
}

test("each beard is known by its fields again, and a beard leaves nothing of the last one", () => {
  for (const [, before] of BEARDS) for (const [name, fields] of BEARDS) assert.equal(beardOf(shaven(shaven(base, before), fields)), name);
  assert.equal(beardOf(base), "Clean-shaven");
  // What a database of the game can hold
  for (const facial_hair of ["stubble", "goatee", "moustache", "van_dyke", "beard"]) assert.notEqual(beardOf({ facial_hair }), "Clean-shaven", facial_hair);
});

test("brows and beard take the natural colour of the hair, but no dye", () => {
  const brown = put(base, { brow_colour: "Brown", beard_colour: "Ginger" }),
    black = coloured(brown, "Black");
  assert.deepEqual([black.hair_colour, black.brow_colour, black.beard_colour], ["Black", "Black", "Ginger"]);
  const pink = coloured(black, Object.keys(DYES)[3]);
  assert.deepEqual([pink.hair_colour, pink.brow_colour], ["Black", "Black"]);
  assert.ok(pink.dyed_hair_colour && !("dyed_hair_colour" in coloured(pink, "Blond")));
  for (const name of [...Object.keys(NATURALS), ...Object.keys(DYES), "#123456", "Blonde", "Platinum", "Red"]) assert.match(hairColour(name) ?? "", /^#[0-9a-f]{6}$/i, name);
});

test("a new shape starts from its own proportions, and a haircut from its own length", () => {
  const narrow = put(base, { nose: "button", nose_width: 10, jaw_width: 90 }),
    next = shaped(narrow, "nose", "aquiline");
  assert.ok(!("nose_width" in next) && next.jaw_width === 90);
  const long = cut(put(base, { hair_length: "long", baldness: 90 }), "Quiff");
  assert.ok(!("hair_length" in long) && long.baldness === 0);
  const other = another(put(base, { eye_spacing: 10, nose_width: 3 }), () => 0.4);
  assert.ok(other.face_seed !== base.face_seed && !("eye_spacing" in other) && !("nose_width" in other) && other.hair_style === base.hair_style);
});

test("a slider shows what was chosen, and what the face has of itself before that", () => {
  for (let seed = 1; seed < 40; seed++) {
    const own = sliders(portrait(seed, base).lines);
    for (const [line, value] of Object.entries(own) as [Line, number][]) {
      assert.ok(value >= 1 && value <= 100, line);
      for (const wish of [1, 35, 100]) assert.equal(sliders(portrait(seed, { ...base, [line]: wish }).lines)[line], wish);
      // Touching the slider does not move the face.
      assert.ok(Math.abs(portrait(seed, { ...base, [line]: value }).lines[line] - portrait(seed, base).lines[line]) < 0.02 || value === 1 || value === 100, line);
    }
  }
});

test("a tattoo grows with each click and then goes", () => {
  let marks = marked(undefined, "neck");
  for (const size of [1, 2, 3]) {
    assert.deepEqual(marks, [{ place: "neck", size }]);
    marks = marked(marks, "neck");
  }
  assert.deepEqual(marks, []);
});

test("the order of the fields is no change, and an undone choice leaves nothing", () => {
  assert.ok(!changed(base, Object.fromEntries(Object.entries(base).reverse()) as unknown as MatchLook));
  assert.ok(changed(base, put(base, { freckles: 1 })));
  assert.ok(!changed(base, put(put(base, { parting: "left" }), { parting: undefined })));
});

test("ready-made looks use what the lists have, and leave the face alone", () => {
  for (const sex of ["man", "woman"] as const)
    for (const [name, idea] of IDEAS[sex]) {
      assert.ok(styles.includes(idea.hair_style!), `${name}: ${idea.hair_style}`);
      const next = dressedUp({ ...base, nose_width: 20, height_cm: 190 }, idea);
      assert.deepEqual([next.face_seed, next.nose_width, next.height_cm, next.skin_tone], [7, 20, 190, 3]);
      if (sex === "woman") assert.equal(beardOf(next), "Clean-shaven");
    }
});

test("a shuffle changes its own part and nothing else, and every result is on a list", () => {
  const hair = /^(hair|natural_hair|dyed|greying|baldness|brow_colour|beard_colour)/,
    own: Partial<Record<Part, RegExp>> = { hair, clothes: /^outfit$/, body: /^(build|height|weight)/, beard: /^(facial_hair|moustache|beard)/ };
  for (let seed = 1; seed < 60; seed++)
    for (const sex of ["man", "woman"] as Sex[]) {
      const r = dice(seed * 7919),
        who = someone(sex, r);
      assert.ok(styles.includes(who.hair_style) && who.hair_colour in NATURALS && who.face_seed! >= 0);
      assert.ok(OUTFITS.some(([, o]) => o === who.outfit));
      if (sex === "woman") assert.equal(beardOf(who), "Clean-shaven");
      for (const [part, mine] of Object.entries(own) as [Part, RegExp][]) {
        const next = shuffled(who, part, sex, r);
        for (const key of new Set([...Object.keys(who), ...Object.keys(next)]) as Set<keyof MatchLook>) if (!mine.test(key)) assert.deepEqual(next[key], who[key], `${part} changed ${key}`);
      }
    }
  assert.ok(!partsFor("woman", false).some(([part]) => part === "beard"));
  assert.ok(!partsFor("man", true).some(([part]) => part === "clothes"));
});
