import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import * as T from "three";
import { carModels, hallFile, wheelOnRight } from "./cars";
import { finishes, hallFinishes } from "./finishes";
import { looks } from "./looks";
import { across } from "./model";

interface Gltf {
  nodes: { name: string; mesh: number }[];
  meshes: { primitives: { attributes: Record<string, number>; indices: number; material: number }[] }[];
  materials: { name: string }[];
  accessors: { count: number; min?: number[]; max?: number[] }[];
  scenes: { extras: { lightTop: number; shadow?: { view: number; wide: number; long: number } } }[];
  bufferViews: { byteLength: number }[];
}
function open(file: string) {
  const data = readFileSync(fileURLToPath(file)),
    length = data.readUInt32LE(12);
  return { size: data.length, json: JSON.parse(data.subarray(20, 20 + length).toString()) as Gltf };
}
const names = ({ nodes, meshes, materials }: Gltf) =>
  nodes.flatMap((n) => meshes[n.mesh].primitives.map((p) => ({ group: n.name, name: materials[p.material].name, ...p })));

for (const car of Object.values(carModels))
  describe(car.name, () => {
    const { size, json } = open(car.file),
      parts = names(json),
      own = looks[car.kind],
      drawn = ["plate", ...(own ? Object.keys(own.pictures) : ["screen", "cluster", "knob"])];

    test("every surface has a finish, and every point has its light", () => {
      expect(parts.filter((p) => p.name !== "paint" && !own?.finishes[p.name] && !finishes[p.name]).map((p) => p.name)).toEqual([]);
      for (const p of parts) {
        const { POSITION, NORMAL, _LIGHT, TEXCOORD_0 } = p.attributes;
        expect(json.accessors[NORMAL].count).toBe(json.accessors[POSITION].count);
        expect(json.accessors[_LIGHT].count).toBe(json.accessors[POSITION].count);
        // Only what shows a picture knows where it goes.
        expect([p.name, TEXCOORD_0 !== undefined]).toEqual([p.name, drawn.includes(p.name)]);
      }
      // And no picture is drawn for nothing.
      expect(drawn.filter((name) => !parts.some((p) => p.name === name))).toEqual([]);
    });

    test("the viewer knows where every group goes", () => {
      const known = ["body", "single", "driver", "plates", "wheel", "trim", "cab", "cab_text", "pedals", "off"];
      expect(json.nodes.map((n) => n.name).filter((n) => !known.includes(n))).toEqual([]);
      expect(json.nodes.map((n) => n.name)).toContain("trim");
    });

    test("it stays light enough to open at once", () => {
      expect(size).toBeLessThan(12e6);
      const triangles = (group: string) => parts.filter((p) => p.group === group).reduce((n, p) => n + json.accessors[p.indices].count / 3, 0),
        twice = ["body", "trim"];
      expect(json.nodes.reduce((n, { name }) => n + triangles(name) * (name === "wheel" ? 4 : twice.includes(name) ? 2 : 1), 0)).toBeLessThan(1_000_000);
    });

    test("the floor knows its shadow", () => {
      const { shadow } = json.scenes[0].extras;
      expect(json.bufferViews[shadow!.view].byteLength).toBe(shadow!.wide * shadow!.long);
    });

    test("every seat is in the cabin", () => {
      const [wide, roof, back] = car.cabin;
      expect(car.seats[0].id).toBe("driver");
      for (const { eye } of car.seats) {
        expect(Math.abs(eye[0])).toBeLessThan(wide);
        expect(eye[1]).toBeLessThan(roof - 0.1);
        expect(-eye[2]).toBeLessThan(back);
      }
    });
  });

test("every surface of the hall has a finish", () => {
  const { json } = open(hallFile);
  expect(names(json).filter((p) => !hallFinishes[p.name])).toEqual([]);
});

test("the wheel is on the right where people drive on the left", () => {
  const nations = JSON.parse(readFileSync(new URL("../../data/international/nations.json", import.meta.url), "utf8")) as { name: string }[] | { nations: { name: string }[] },
    all = (Array.isArray(nations) ? nations : nations.nations).map((n) => n.name);
  for (const name of ["England", "Ireland", "Japan", "Malaysia", "Australia"]) expect([name, wheelOnRight(name)]).toEqual([name, true]);
  for (const name of ["Spain", "Germany", "Brazil", "United States", ""]) expect([name, wheelOnRight(name)]).toEqual([name, false]);
  // All of them are spelled as the game spells them.
  expect(all.filter(wheelOnRight).length).toBe(38);
});

test("with the wheel on the right, signs move over and stay readable", () => {
  // Two strokes of one sign on a key left of the middle, and one sign before the driver.
  const stroke = (x: number) => [x, 0.5, 0, x + 0.004, 0.5, 0, x, 0.5, 0.008],
    geometry = new T.BufferGeometry();
  geometry.setAttribute("position", new T.Float32BufferAttribute([...stroke(0.03), ...stroke(0.037), ...stroke(0.4)], 3));
  geometry.setIndex([0, 1, 2, 3, 4, 5, 6, 7, 8]);
  const at = across(new T.Mesh(geometry), 0.38).getAttribute("position"),
    x = [0, 3, 6].map((i) => +at.getX(i).toFixed(4));
  expect(x[1] - x[0]).toBeCloseTo(0.007);
  expect((x[0] + x[1] + 0.004) / 2).toBeCloseTo(-0.0355);
  expect(x[2]).toBeCloseTo(0.4 - 2 * 0.38);
});
