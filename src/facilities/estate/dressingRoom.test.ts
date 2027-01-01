import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import type { FacilitiesView } from "../types";
import { budgets } from "./budget";
import { dressingRoom, furnish } from "./dressingRoom";
import { surfaces } from "./layers";
import { places } from "./locker";
import { palette } from "./materials";
import { estatePlan, type Identity } from "./plan";
import { roomLight } from "./roomLight";

const { document } = globalThis;
beforeAll(() => {
  const pen = new Proxy({}, { get: () => () => ({}), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterAll(() => void Object.assign(globalThis, { document }));

const high = palette(budgets.high, () => {}),
  low = palette(budgets.low, () => {});
function planOf(level: number, condition = 90) {
  const facilities = [{ kind: "locker_room", name: "Dressing rooms", level, condition }];
  const view = { club: "United", stadium: null, training_ground: "", situations: [], facilities } as unknown as FacilitiesView;
  return estatePlan(view, { id: 12 } as Identity, "home");
}
/** Surface and wear of every box. */
function boxes(scene: T.Scene) {
  const all: { surface: string; wear: number }[] = [];
  scene.traverse((o) => {
    const finish = o instanceof T.InstancedMesh && (o.geometry.attributes.finish as T.BufferAttribute | undefined);
    if (finish) for (let i = 0; i < finish.count; i++) all.push({ surface: surfaces[finish.getX(i)], wear: finish.getY(i) });
  });
  return all;
}

test("the shirts 1 to 18 hang in their places", () => {
  const stands = places(5.93, 4.43);
  expect(stands.map((stand) => stand.number)).toEqual(Array.from({ length: 18 }, (_, i) => i + 1));
  for (const surface of [high, low]) {
    const { scene } = furnish(planOf(5), surface),
      printed: T.Mesh[] = [];
    scene.traverse((o) => o instanceof T.Mesh && o.geometry.attributes.print && printed.push(o));
    expect(printed.length).toBe(1);
    const { position, print } = printed[0].geometry.attributes,
      found = new Map<number, T.Box3>();
    for (let i = 0; i < print.count; i++) {
      const cell = print.getZ(i);
      if (cell < 0) continue;
      if (!found.has(cell)) found.set(cell, new T.Box3());
      found.get(cell)!.expandByPoint(new T.Vector3().fromBufferAttribute(position, i));
    }
    expect([...found.keys()].sort((a, b) => a - b)).toEqual(stands.map((_, i) => i));
    for (const { number, x, z } of stands) {
      const middle = found.get(number - 1)!.getCenter(new T.Vector3());
      // Half the width of a place
      expect(Math.hypot(middle.x - x, middle.z - z)).toBeLessThan(0.6);
    }
  }
});

test("whoever sits in the room wears his shirt, and the free places keep theirs", () => {
  const taken = new Set([1, 2, 3, 10]);
  const cells = (level: number, seated: ReadonlySet<number>) => {
    const team = { primary: "#034694", secondary: "#ffffff", numbers: Array(18).fill("7"), taken: seated, people: new T.Group() };
    const { scene, shade } = furnish(planOf(level), high, team),
      hanging = new Set<number>();
    scene.traverse((o) => {
      if (!(o instanceof T.Mesh) || !o.geometry.attributes.print) return;
      const { position, print } = o.geometry.attributes;
      // The plates hang above the shirts.
      for (let i = 0; i < print.count; i++) if (print.getZ(i) >= 0 && position.getY(i) < 2.4) hanging.add(print.getZ(i) + 1);
    });
    return { hanging, shade: shade.geometry.attributes.position?.count ?? 0 };
  };
  const some = cells(4, taken);
  expect([...some.hanging].sort((a, b) => a - b)).toEqual(Array.from({ length: 18 }, (_, i) => i + 1).filter((n) => !taken.has(n)));
  // A full room of the plainest kind has neither shirts nor plates left to draw.
  const full = cells(1, new Set(Array.from({ length: 18 }, (_, i) => i + 1)));
  expect(full.hanging.size).toBe(0);
  expect(full.shade).toBe(0);
});

test("a better room has timber and lit lockers, and a worn one shows it", () => {
  const count = (level: number, surface: string) => boxes(furnish(planOf(level), high).scene).filter((b) => b.surface === surface).length;
  const lamps = (level: number) => boxes(furnish(planOf(level), high).scene).filter((b) => b.wear < 0).length;
  expect(count(3, "timber")).toBeGreaterThan(count(1, "timber") + 60);
  expect(count(5, "timber")).toBeGreaterThan(count(3, "timber"));
  expect(lamps(3) - lamps(2)).toBe(18);
  const worst = (condition: number) => Math.max(...boxes(furnish(planOf(1, condition), high).scene).map((b) => b.wear));
  expect(worst(90)).toBe(0);
  expect(worst(30)).toBeGreaterThan(0.5);
});

test("nothing sticks out of the walls", () => {
  for (let level = 1; level <= 5; level++)
    for (const surface of [high, low]) {
      const { scene } = furnish(planOf(level), surface);
      scene.updateMatrixWorld(true);
      const { min, max } = new T.Box3().setFromObject(scene, true);
      expect([-min.x, max.x, -min.z, max.z].every((v, i) => v <= (i < 2 ? 6.09 : 4.59))).toBe(true);
      // The room for the eye stays free: see `walk.enter`.
      const inTheWay: number[] = [];
      scene.traverse((o) => {
        if (!(o instanceof T.InstancedMesh) || !o.geometry.attributes.finish) return;
        const place = new T.Matrix4(),
          at = new T.Vector3();
        for (let i = 0; i < o.count; i++) {
          o.getMatrixAt(i, place);
          at.setFromMatrixPosition(place);
          if (Math.abs(at.x) < 4.4 && at.z > -2.82 && at.z < 3.38 && at.y > 0.1 && at.y < 3) inTheWay.push(at.y);
        }
      });
      expect(inTheWay).toEqual([]);
    }
});

test("the room frees what it made for its light", async () => {
  const open = new Set<T.WebGLRenderTarget>();
  let target: T.WebGLRenderTarget | null = null;
  const renderer = {
    autoClear: true,
    getRenderTarget: () => target,
    setRenderTarget(next: T.WebGLRenderTarget | null) {
      target = next;
      if (!next || open.has(next)) return;
      open.add(next);
      next.addEventListener("dispose", () => open.delete(next));
    },
    render() {},
    compile: () => new Set(),
  };
  const room = await dressingRoom(renderer as unknown as T.WebGLRenderer, planOf(5), low, budgets.low, () => true);
  expect(target).toBe(null);
  expect(renderer.autoClear).toBe(true);
  // The shadow maps are gone by now. Only the light itself stays.
  expect(open.size).toBe(1);
  room.dispose();
  expect(open.size).toBe(0);
});

test("the light of a room and the material that it falls on have no macro in common", () => {
  // A second definition with another value stops the shader, and the room stays black.
  const { lit } = roomLight({} as T.WebGLRenderer, budgets.high, new T.Vector3(8, 3, 6)),
    { solid, box } = palette(budgets.high, () => {});
  for (const material of [solid, box]) {
    const m = lit(material);
    const { uniforms, vertexShader, fragmentShader } = T.ShaderLib.standard;
    const shader = { uniforms: { ...uniforms }, vertexShader, fragmentShader } as unknown as T.WebGLProgramParametersWithUniforms;
    m.onBeforeCompile(shader, {} as T.WebGLRenderer);
    const names = (code: string) => [...code.matchAll(/^\s*#define (\w+)/gm)].map((found) => found[1]),
      own = names(shader.fragmentShader).filter((name) => !names(fragmentShader).includes(name));
    expect(own.length).toBeGreaterThan(0);
    expect(own.filter((name, i) => own.indexOf(name) !== i || name in m.defines!)).toEqual([]);
  }
});
