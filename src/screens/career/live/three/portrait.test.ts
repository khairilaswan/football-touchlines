import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import type { MatchLook } from "../../../../types";
import { FACE_ROW, parseAthlete, type AthleteMeta } from "./athleteModel";
import { blinkAt, fixate } from "./eyes";
import { facialHair } from "./facialHair";
import { identity } from "./identity";
import { portrait, ranges } from "./portrait";

const dir = new URL("./maps/athlete/", import.meta.url);
const meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta;
const file = readFileSync(new URL("athlete.bin", dir));
const model = parseAthlete(meta, file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength));

test("the same player's anatomy survives a new hairstyle and a return from the bench", () => {
  const look = { face_seed: 23572, hair_style: "Quiff", hair_colour: "Black", brow_colour: "Brown" } as MatchLook;
  const a = identity(21, undefined, look, meta);
  const b = identity(21, undefined, { ...look, hair_style: "Shaved", dyed_hair_colour: "Grey" }, meta);
  assert.deepEqual(a.head, b.head);
  assert.equal(a.brows, b.brows);
  assert.notEqual(a.hair, b.hair);
  assert.notDeepEqual(a.head, identity(22, undefined, look, meta).head);
  assert.deepEqual(identity(97).head, identity(97).head);
  assert.equal(facialHair(a).grooming.y, 0);
  const length = (beard_length: string) => facialHair(identity(21, undefined, { ...look, facial_hair: "beard", beard_length })).grooming.y;
  assert.ok(length("long") > length("medium") && length("medium") > length("short"));
});

test("generated players cover all procedural variation ranges independently", () => {
  const heads = Array.from({ length: 4096 }, (_, i) => portrait(i, {}));
  for (const name of Object.keys(ranges) as (keyof typeof ranges)[]) {
    assert.equal(new Set(heads.map((p) => p[name])).size, ranges[name], name);
  }
  for (const head of heads) {
    assert.ok(Math.abs(head.spacing.x) <= .0025 && Math.abs(head.planes.z) <= .006);
    assert.ok(head.profile.toArray().every(Number.isFinite));
  }
});

test("gaze leads a turn within the eyelids and blinks replay exactly on a seek", () => {
  const focus = new T.Vector2();
  assert.ok(fixate(focus, 1, 3, -.64, .5).x < 0 && focus.y > 0);
  assert.ok(fixate(focus, 1, 3, .64, -.5).x > 0 && focus.y < 0);
  assert.ok(fixate(focus, 12, 3, 100, 100).length() < .006);
  const samples = Array.from({ length: 900 }, (_, i) => blinkAt(i / 60, 1.2));
  assert.ok(samples.some((n) => n > .95) && samples.filter((n) => n === 0).length > 800);
  assert.ok(samples.every((n) => n >= 0 && n <= 1));
  for (let i = 899; i >= 0; i--) assert.equal(blinkAt(i / 60, 1.2), samples[i]);
});

test("only portrait geometry adds facial subdivisions and beard tapers, shared across kits", () => {
  const close = model.geometry(-1, 0), wide = model.geometry(0, 0);
  const { part, position, face, skinWeight, uv } = close.attributes;
  assert.equal(model.geometry(-1, 2).attributes.position, position);
  assert.equal(wide.attributes.position.count, meta.count);
  assert.ok(position.count > meta.count && position.count < 65536);
  assert.ok(close.index!.array.every((i) => i < position.count));
  for (const a of close.morphAttributes.position!) assert.equal(a.count, position.count);
  const limit = model.faces.image.height * FACE_ROW / meta.faces.names.length;
  let hairs = 0, inserted = 0;
  for (let i = meta.count; i < position.count; i++) {
    assert.ok(face.getX(i) <= limit);
    assert.ok(Math.abs(skinWeight.getX(i) + skinWeight.getY(i) + skinWeight.getZ(i) + skinWeight.getW(i) - 1) < .001);
    if (part.getX(i) === 18) {
      assert.equal(uv.getX(i), hairs % 3);
      assert.equal(face.getX(i), face.getX(i - hairs % 3));
      hairs++;
    } else if (face.getX(i) > meta.faces.count) inserted++;
  }
  assert.ok(inserted > 1000 && hairs > 900 && hairs % 3 === 0);
  assert.equal(model.scalp(9).attributes.tuft.getY(0), -2);
  const closeHair = model.scalp(18);
  assert.ok(closeHair.attributes.tuft.array.some((v) => v === 1));
  assert.equal(closeHair.attributes.tuft.count, closeHair.attributes.position.count);
});
