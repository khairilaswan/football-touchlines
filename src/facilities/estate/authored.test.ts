import { afterAll, beforeAll, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import * as T from "three";
import { loadStadiumModel } from "../../screens/career/live/three/stadiumModel";
import type { LiveStart, Stadium } from "../../types";
import type { FacilitiesView } from "../types";
import { Structure } from "./architecture";
import { around, authored, measure } from "./authored";
import { budgets } from "./budget";
import { landscape } from "./landscape";
import { palette } from "./materials";
import { Parts } from "./parts";
import { peopleOf } from "./people";
import { clubOf, estatePlan, redesigned, type Identity, type Plan } from "./plan";
import { plotFor, ways, type GroundModel } from "./spread";
import { reshapes, type Bowl } from "./stadium";
import { forecourt, lanesOf, roadsOf } from "./streets";

const names = ["Stamford Bridge", "Old Trafford", "Anfield", "Etihad Stadium", "Emirates Stadium", "Nou Camp", "Santiago Bernabéu", "Allianz Stadium", "San Siro", "Allianz Arena", "Signal Iduna Park", "Parc des Princes", "Metropolitano", "Tottenham Hotspur Stadium", "St James' Park", "Elland Road", "Hill Dickinson Stadium"];
const { document, fetch } = globalThis;
const asked: string[] = [],
  painted: string[] = [];

/** A model file without its pictures, which only a browser can read. */
function plain(file: Buffer) {
  const size = file.readUInt32LE(12),
    json = JSON.parse(file.subarray(20, 20 + size).toString("utf8"));
  for (const key of ["images", "textures", "samplers"]) delete json[key];
  json.materials = json.materials.map(({ name }: { name: string }) => ({ name, emissiveFactor: [1, 1, 1] }));
  for (const key of ["extensionsUsed", "extensionsRequired"]) json[key] = json[key]?.filter((e: string) => e.startsWith("KHR_mesh"));
  let text = JSON.stringify(json);
  while (text.length % 4) text += " ";
  const head = Buffer.from(file.subarray(0, 20)),
    rest = file.subarray(20 + size),
    body = Buffer.from(text);
  head.writeUInt32LE(20 + body.length + rest.length, 8);
  head.writeUInt32LE(body.length, 12);
  return Buffer.concat([head, body, rest]);
}

const models = new Map<string, GroundModel>();
beforeAll(async () => {
  const write = (text: string) => void painted.push(text.toUpperCase());
  const pen: object = new Proxy({}, { get: (_, key) => (key === "fillText" ? write : () => pen), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
  globalThis.fetch = (async (url: string) => {
    asked.push(url);
    const file = readFileSync("assets" + url.split("?")[0]);
    return new Response(url.includes(".glb") ? plain(file) : file);
  }) as unknown as typeof fetch;
  for (const name of names) models.set(name, (await measure(ground(name), "low", new AbortController().signal))!);
});
afterAll(() => void Object.assign(globalThis, { document, fetch }));

const ground = (name: string) => ({ id: 1, name, pitch_length_m: 105, pitch_width_m: 68, capacity: 50000 }) as unknown as Stadium;
const kinds = ["stadium", "pitch", "training_ground", "training_equipment", "medical_centre", "gym"];
kinds.push("locker_room", "office", "canteen", "club_shop", "team_bus", "guest_house");
function viewOf(name: string, bowl?: { design: Bowl; closed: boolean[]; rebuilt?: boolean }) {
  const facilities = kinds.map((kind) => ({ kind, name: kind, level: 3, condition: 80 }));
  const estate = bowl && { club_id: 7, bowl, state: { layout: { items: [], land: [], placements: {} }, works: null }, rules: rules() };
  return { club: "United", stadium: ground(name), training_ground: "", situations: [], facilities, estate } as unknown as FacilitiesView;
}
/** The main grounds and one of the reserved strips, as in estate.rs. */
const rules = () => ({
  home: { x: 0, z: 0, width: 396, depth: 200 },
  annex: {},
  reserved: [{ x: 0, z: 0, width: 12, depth: 200 }],
  lots: {},
  features: {},
});
const design = (): Bowl => ({
  ...{ style: "arena", corners: [true, true, true, true], screens: 2, towers: false, tunnel: true, dugouts: true, digital: true },
  sides: ["South", "East", "North", "West"].map((name) => ({
    ...{ name, capacity: 12000, cover: 100, tiers: 2, colour: "#112242", hospitality: true },
  })),
});
/** Each ground at a club on either side of the boulevard, with its own plan and that of the same club without a model. */
function eachPlan(check: (plan: Plan, before: Plan, label: string) => void, only = names) {
  for (const name of only) {
    const model = models.get(name)!,
      sides = new Set<number>();
    for (let id = 1; sides.size < 2; id++) {
      const plan = estatePlan(viewOf(name), { id } as Identity, "home", undefined, model);
      if (sides.has(plan.side)) continue;
      sides.add(plan.side);
      check(plan, estatePlan(viewOf(name), { id } as Identity), `${name} ${plan.side}`);
    }
  }
}
const lot = (plan: Plan, kind: string) => plan.lots.find((p) => p.row.kind === kind)!;
const walls = ({ x, z, width, depth }: { x: number; z: number; width: number; depth: number }) => [
  ...[x - width / 2, x + width / 2, z - depth / 2, z + depth / 2],
];

test("places on the plain map come back from the drawing, and nothing moves without added land", () => {
  for (const out of [1, -1] as const) {
    const near = ways({ out, x: 0, z: 0 }),
      far = ways({ out, x: 80, z: 70 });
    for (const x of [-318, -210, -198, -103, 0, 76, 198, 210, 318])
      for (const z of [-280, -111, -100, 0, 53, 115]) {
        expect([near.X(x), near.Z(z), near.plain(x, z)]).toEqual([x, z, { x, z }]);
        expect(far.plain(far.X(x), far.Z(z))).toEqual({ x, z });
      }
    // On the added land there is no place that the career knows.
    const lost = far.plain(out * 240, -140);
    expect([Math.abs(lost.x) > 198, lost.z < -100]).toEqual([true, true]);
  }
  expect(added([-90, 90, -70, 70])).toEqual([0, 0]);
});
const added = (reach: GroundModel["reach"]) => {
  const { x, z } = plotFor(1, reach).spread;
  return [x, z];
};

test("a bigger plot takes the whole building at its real size, and other buildings stay where they are", () => {
  eachPlan((plan, before, label) => {
    const stadium = lot(plan, "stadium"),
      [left, right, back, front] = walls(stadium),
      [l, r, b, f] = plan.model!.reach;
    expect([label, stadium.width, stadium.depth]).toEqual([label, r - l, f - b]);
    expect(Math.abs(plan.pitch.x + l - left) + Math.abs(plan.pitch.z + b - back)).toBeLessThan(0.01);
    // It keeps clear of the boulevard, the outer road, the road behind it and the forecourt.
    const [inner, outer] = plan.side > 0 ? [-right, -left] : [left, right];
    expect([label, inner > 6.5, outer < 210 + plan.spread.x - 6.5, back > -111 - plan.spread.z + 6.5, front <= 47.01]).toEqual([
      label,
      true,
      true,
      true,
      true,
    ]);
    for (const row of plan.lots)
      if (row.row.kind !== "stadium" && row.row.kind !== "pitch") {
        expect({ ...row }).toEqual({ ...lot(before, row.row.kind) });
        const [a, c, d, e] = walls(row);
        expect([label, row.row.kind, a < right && c > left && d < front && e > back]).toEqual([label, row.row.kind, false]);
      }
  });
  // Stamford Bridge is the only one that fits without more land.
  expect([...models.values()].map((m) => added(m.reach).some(Boolean))).toEqual([
    false,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
  ]);
});

test.each(names)("no road, house, tree or visitor is inside %s", (name) => {
  eachPlan((plan, _, label) => {
    const [left, right, back, front] = walls(lot(plan, "stadium"));
    const inside = (x: number, z: number, margin = 0) => x > left - margin && x < right + margin && z > back - margin && z < front + margin;
    for (const road of roadsOf(plan))
      for (let u = road.from; u <= road.to; u += 2) {
        const [x, z] = road.axis === "x" ? [u, road.at] : [road.at, u];
        expect([label, road.at, inside(x, z, road.half + road.walk)]).toEqual([label, road.at, false]);
      }
    const scene = new T.Scene(),
      trees = landscape(scene, plan, palette(budgets.low, () => {}), new Parts(scene).group, () => {});
    expect([label, trees.filter((t) => inside(t.x, t.z)).length]).toEqual([label, 0]);
    expect(trees.length).toBeGreaterThan(300);
    for (const lane of lanesOf(plan, trees)) expect(lane[lane.length - 1].length()).toBeGreaterThan(800);
    expect(peopleOf(plan, 2, forecourt).visitors.filter((p) => inside(p.x, p.z)).length).toBe(0);
  }, [name]);
});

test("the ground is open above a sunk pitch or under a raised one, and closed everywhere else", () => {
  for (const name of ["Etihad Stadium", "Anfield", "Nou Camp", "Santiago Bernabéu", "Allianz Stadium", "San Siro", "Allianz Arena", "Signal Iduna Park", "Parc des Princes", "Metropolitano", "Tottenham Hotspur Stadium", "St James' Park", "Elland Road", "Hill Dickinson Stadium"]) {
    const model = models.get(name)!,
      scene = new T.Scene(),
      plan = estatePlan(viewOf(name), { id: 3 } as Identity, "home", undefined, model);
    landscape(scene, plan, palette(budgets.low, () => {}), new Parts(scene).group, () => {});
    scene.updateMatrixWorld(true);
    const land = scene.children.filter(
      (o): o is T.Mesh => o instanceof T.Mesh && !(o instanceof T.InstancedMesh) && o.geometry.attributes.position.count >= 101 * 101,
    );
    expect(land.length).toBeGreaterThan(0);
    const covered = (x: number, z: number) =>
      new T.Raycaster(new T.Vector3(plan.pitch.x + x, 200, plan.pitch.z + z), new T.Vector3(0, -1, 0)).intersectObjects(land).length > 0;
    const [l, w] = model.well;
    expect([name, covered(0, 0), covered(l - 1, w - 1)]).toEqual([name, !model.street, !model.street]);
    expect([covered(l + 1, 0), covered(-l - 1, 0), covered(0, -w - 1), covered(120, 90)]).toEqual([true, true, true, true]);
  }
});

test("a rebuilt ground loses its model but keeps its plot", () => {
  const model = models.get("Anfield")!,
    before = estatePlan(viewOf("Anfield", { design: design(), closed: [] }), null, "home", undefined, model);
  expect(before.model).toBe(model);
  const next = design();
  next.sides[1].capacity += 500;
  const plan = (view: FacilitiesView) => estatePlan(view, null, "home", undefined, model);
  const after = plan(redesigned(viewOf("Anfield", { design: design(), closed: [] }), next));
  expect(after.model).toBeUndefined();
  expect(after.spread).toEqual(before.spread);
  expect(after.pitch).toEqual({ ...before.pitch, y: 0 });
  expect(clubOf(after)).not.toHaveProperty("spread");
  // The stands fit on the plot of the model.
  const [a, b, c, d] = walls(lot(after, "stadium")),
    [l, r] = [after.pitch.x + 95, after.pitch.x - 95];
  expect([a, b, d - c]).toEqual([r, l, 154]);
  // Another colour changes no wall. Once rebuilt, the old design does not bring the model back.
  const paint = design();
  paint.sides[0].colour = "#ff0000";
  expect(plan(redesigned(viewOf("Anfield", { design: design(), closed: [] }), paint)).model).toBe(model);
  expect(plan(redesigned(viewOf("Anfield", { design: next, closed: [], rebuilt: true }), design())).model).toBeUndefined();
  // The training site has no stadium and no added land.
  expect(estatePlan(viewOf("Anfield"), null, "training", undefined, model).spread).toMatchObject({ x: 0, z: 0 });
});

test("only the building itself counts as other stands", () => {
  const change = (edit: (b: Bowl) => void) => {
    const b = design();
    edit(b);
    return reshapes(design(), b);
  };
  expect([
    change(() => {}),
    change((b) => (b.sides[0].name = "The Kop")),
    change((b) => (b.sides[0].colour = "#ff0000")),
    change((b) => void (b.screens = 4)),
    change((b) => void (b.towers = !b.towers)),
  ]).toEqual([false, false, false, false, false]);
  expect([
    change((b) => void (b.style = "heritage")),
    change((b) => void (b.corners[2] = false)),
    change((b) => void (b.sides[1].capacity -= 1)),
    change((b) => void (b.sides[1].tiers = 3)),
    change((b) => void (b.sides[1].cover = 50)),
    change((b) => void (b.sides[1].hospitality = false)),
  ]).toEqual([true, true, true, true, true, true]);
});

test("the match leaves the model of a rebuilt ground alone", async () => {
  const match = (rebuilt: boolean) => ({ stadium: "Anfield", visuals: { bowl: { design: design(), closed: [], rebuilt } } }) as unknown as LiveStart;
  const { signal } = new AbortController();
  asked.length = 0;
  expect(await loadStadiumModel(match(true), 105, 68, "low", signal)).toBeUndefined();
  expect(asked).toEqual([]);
  expect((await loadStadiumModel(match(false), 105, 68, "low", signal))?.slug).toBe("anfield");
});

test("the estate stands the model on its plot, without the surroundings it came with", async () => {
  for (const name of names) {
    const model = (await measure(ground(name), "low", new AbortController().signal))!,
      plan = estatePlan(viewOf(name), { id: 3 } as Identity, "home", undefined, model),
      plot = lot(plan, "stadium"),
      s = new Structure(palette(budgets.low, () => {}));
    expect(model).toEqual(models.get(name)!);
    expect(authored(s, plot, clubOf(plan), budgets.low)).toBe(true);
    const parts: string[] = [];
    s.root.traverse((o) => parts.push(o.name));
    expect(parts).not.toContain("Site_Exterior_Context");
    s.finish(new T.Scene());
    s.root.position.set(plot.x, 0, plot.z);
    s.root.updateMatrixWorld(true);
    // Above the street the walls fill the plot and stay on it.
    const { min, max } = new T.Box3().setFromObject(s.root);
    expect([name, max.y > 20, max.y < 90]).toEqual([name, true, true]);
    const [a, b, c, d] = walls(plot);
    expect([name, min.x < a + 1, max.x > b - 1, min.z < c + 1, max.z > d - 1]).toEqual([name, true, true, true, true]);
  }
  // A model that is no longer in memory is not another club's ground.
  const other = estatePlan(viewOf("Anfield"), { id: 3 } as Identity, "home", undefined, models.get("Anfield"));
  expect(authored(new Structure(palette(budgets.low, () => {})), lot(other, "stadium"), clubOf(other), budgets.low)).toBe(false);
});

test("no club or stadium is named on a ground that leaves names out", async () => {
  for (const [name, named] of [
    ["Anfield", true],
    ["Nou Camp", false],
    ["Santiago Bernabéu", false],
  ] as const) {
    const model = (await measure(ground(name), "low", new AbortController().signal))!,
      plan = estatePlan(viewOf(name), { id: 3 } as Identity, "home", undefined, model);
    painted.length = 0;
    expect(authored(new Structure(palette(budgets.low, () => {})), lot(plan, "stadium"), clubOf(plan), budgets.low)).toBe(true);
    expect(painted.length).toBeGreaterThan(3);
    const seen = (word: string) => painted.some((text) => text.includes(word));
    expect([name, seen("UNITED"), seen(name.toUpperCase())]).toEqual([name, named, named]);
  }
});

test("paving goes around a hole without gaps", () => {
  const area = (parts: { width: number; depth: number }[]) => parts.reduce((n, a) => n + a.width * a.depth, 0);
  expect(area(around([-50, 50], [-40, 40]))).toBe(8000);
  expect(area(around([-50, 50], [-40, 40], { x: [-20, 20], z: [-10, 10] }))).toBe(7200);
});

test("a ground without a model of its own is no error", async () => {
  globalThis.fetch = (async () => new Response("", { status: 404 })) as unknown as typeof fetch;
  expect(await measure(ground("The Meadow"), "low", new AbortController().signal)).toBeUndefined();
});
