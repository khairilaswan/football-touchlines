import * as T from "three";
import type { Collar } from "../../../../components/kitDesign";
import { anatomyAttributes } from "./anatomy";
import { turningCentres } from "./skinning";

// The athlete comes with a crew neck. The other collars are cut out of it and
// sewn on here: a V is clipped from the shirt, a patch of chest goes in behind
// it, and a knitted band, a stand or the leaves of a polo shirt follow the
// neckline. Everything is made once, in the bind pose, and hangs on the bones
// and the body shapes of the shirt around it.

type Attributes = Record<string, T.BufferAttribute>;
export type Sewn = Exclude<Collar, "crew" | "v_insert">;

/** How deep a neckline is cut: the height of its point, and the x at which it meets the neck seam. */
const CUTS: Partial<Record<Sewn, { point: number; side: number }>> = {
  v_neck: { point: 0.431, side: 0.0702 },
  polo: { point: 0.446, side: 0.0201 },
};
/** What a collar is cut and sewn from, wherever it comes up. */
const SHIRT = 1;
/** A flat spot of the kit's shared picture, where the crew neck lies too. */
const FLAT = 0.0035;

interface Mix {
  from: number[];
  share: number[];
}
interface Point {
  at: T.Vector3;
  normal: T.Vector3;
  mix: Mix;
}
interface Vertex extends Point {
  part: number;
  uv: [number, number];
  /** As in the asset: distance from an edge, sleeve, beard, and how much light the folds take. */
  detail: [number, number, number, number];
}

const v3 = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z);

export function collars(attributes: Attributes, morphs: T.BufferAttribute[], levels: number[][], config: readonly (readonly number[])[]) {
  const { position: P, normal: N, uv: U, part, detail: D } = attributes;
  const base = P.count;
  const at = (i: number) => v3().fromBufferAttribute(P, i);
  const way = (i: number) => v3().fromBufferAttribute(N, i).normalize();
  const near = (i: number) => part.getX(i) === SHIRT && D.getY(i) < 0.5 && P.getY(i) > 0.33 && Math.abs(P.getX(i)) < 0.2;
  const ring = (i: number) => near(i) && P.getY(i) > 0.47 && U.getX(i) < FLAT && U.getY(i) < FLAT;

  // -------------------------------------------------------- the shirt itself
  const cloth: [number, number, number][] = [];
  for (let t = 0; t < levels[0].length; t += 3) {
    const tri = levels[0].slice(t, t + 3) as [number, number, number];
    if (tri.every(near) && !tri.some(ring)) cloth.push(tri);
  }
  const blend = (from: number[], share: number[]): Point => {
    const p = v3(),
      n = v3();
    from.forEach((i, k) => {
      p.addScaledVector(at(i), share[k]);
      n.addScaledVector(way(i), share[k]);
    });
    return { at: p, normal: n.normalize(), mix: { from, share } };
  };
  const triangle = new T.Triangle(),
    spot = v3(),
    share = v3();
  /** The nearest place on the shirt. */
  const stick = (p: T.Vector3): Point => {
    let best = Infinity,
      found: Point | undefined;
    for (const tri of cloth) {
      triangle.set(at(tri[0]), at(tri[1]), at(tri[2]));
      const d = triangle.closestPointToPoint(p, spot).distanceToSquared(p);
      if (d >= best) continue;
      best = d;
      triangle.getBarycoord(spot, share);
      found = blend(tri, share.toArray());
    }
    return found!;
  };
  /** The front of the shirt at this x and y. */
  const front = (x: number, y: number): Point => {
    let high = -Infinity,
      found: Point | undefined;
    const q = v3(x, y, 0);
    for (const tri of cloth) {
      const [a, b, c] = tri.map((i) => at(i).setZ(0));
      if (!T.Triangle.getBarycoord(q, a, b, c, share)) continue;
      const s = share.toArray();
      if (s.some((w) => w < -1e-4)) continue;
      const point = blend(tri, s);
      if (point.at.z > high) [high, found] = [point.at.z, point];
    }
    return found ?? stick(v3(x, y, 0.1));
  };

  // The seam of the neck.
  const weld = (i: number) => [P.getX(i), P.getY(i), P.getZ(i)].map((v) => Math.round(v * 5000)).join();
  const edges = new Map<string, { count: number; i: number }>();
  for (const tri of cloth) {
    for (let k = 0; k < 3; k++) {
      const key = [weld(tri[k]), weld(tri[(k + 1) % 3])].sort().join("|");
      const edge = edges.get(key);
      if (edge) edge.count++;
      else edges.set(key, { count: 1, i: tri[k] });
    }
  }
  const loop: Point[] = [];
  const seen = new Set<string>();
  for (const { count, i } of edges.values()) {
    if (count !== 1 || P.getY(i) < 0.48 || Math.abs(P.getX(i)) > 0.1 || seen.has(weld(i))) continue;
    seen.add(weld(i));
    loop.push(blend([i], [1]));
  }

  const vertices: Vertex[] = [];
  const add = (p: Point, more: Partial<Vertex> = {}) =>
    base + vertices.push({ part: SHIRT, uv: [0.003, 0.003], detail: [0.078, 0, 0, 0], ...p, ...more }) - 1;
  const moved = (p: Point, by: T.Vector3, normal = p.normal): Point => ({ at: p.at.clone().add(by), normal: normal.clone(), mix: p.mix });
  const between = (a: Point, b: Point, t: number): Point => {
    const from = [...a.mix.from, ...b.mix.from],
      share = [...a.mix.share.map((w) => w * (1 - t)), ...b.mix.share.map((w) => w * t)];
    return { at: a.at.clone().lerp(b.at, t), normal: a.normal.clone().lerp(b.normal, t).normalize(), mix: { from, share } };
  };

  // ---------------------------------------------------------------- the path
  /** A place along the neckline: `up` leads on from the cloth into the opening, and `out` away from the body. */
  interface Step extends Point {
    up: T.Vector3;
    out: T.Vector3;
    /** 1 in the V, 0 round the neck. */
    flat: number;
    /** How far along the V, from 0 at its point to 1 where it meets the seam. */
    along: number;
  }
  /** Round the whole neckline, from the point of the V (or the middle of the front) to there again. */
  const neckline = (cut?: { point: number; side: number }): Step[] => {
    const halves: Step[][] = [1, -1].map((side) => {
      // From the middle of the front to the middle of the back.
      const angle = ({ at }: Point) => {
        const a = Math.atan2(side * at.x, at.z - 0.02);
        return a < -1 ? a + 2 * Math.PI : a;
      };
      const half = loop.filter((p) => side * p.at.x > -0.002).sort((a, b) => angle(a) - angle(b));
      const seam = half.slice(cut ? half.findIndex((p) => side * p.at.x > cut.side - 0.002) : 0);
      // A spline through the seam, which has few corners for a neck.
      const fine: Point[] = [];
      const curve = new T.CatmullRomCurve3(seam.map((p) => p.at));
      for (let i = 0; i < seam.length - 1; i++) {
        for (const t of [0, 0.5]) {
          const p = between(seam[i], seam[i + 1], t);
          p.at.copy(curve.getPoint((i + t) / (seam.length - 1)));
          fine.push(p);
        }
      }
      fine.push(seam[seam.length - 1]);
      const end = fine[0].at;
      const slope: Point[] = [];
      if (cut) for (let i = 0; i < 10; i++) slope.push(front((end.x * i) / 10, cut.point + ((end.y - cut.point) * i) / 10));
      const points = [...slope, ...fine];
      const steps = points.map((p, i): Step => {
        const a = points[Math.max(0, i - 1)].at,
          b = points[Math.min(points.length - 1, i + 1)].at;
        const tangent = b.clone().sub(a).normalize();
        const facing = (p.at.z - 0.02) / Math.hypot(p.at.x, p.at.z - 0.02);
        const inward = v3(-p.at.x, 0, 0.02 - p.at.z).normalize();
        const standing = v3(0, 1, 0).addScaledVector(inward, 0.28 - 0.32 * facing).normalize();
        const flat = i < slope.length ? 1 : 0;
        const up = flat ? p.normal.clone().cross(tangent).multiplyScalar(side) : standing;
        if (up.y < 0) up.negate();
        up.addScaledVector(tangent, -up.dot(tangent)).normalize();
        const out = tangent.clone().cross(up).normalize();
        if (out.dot(inward) > 0) out.negate();
        return { ...p, up, out, flat, along: slope.length ? Math.min(1, i / slope.length) : 1 };
      });
      // No sudden twist where the V meets the seam.
      for (let pass = 0; cut && pass < 3; pass++) {
        const old = steps.map(({ up, out }) => ({ up: up.clone(), out: out.clone() }));
        for (let i = Math.max(1, slope.length - 4); i < Math.min(steps.length - 1, slope.length + 5); i++) {
          steps[i].up.add(old[i - 1].up).add(old[i + 1].up).normalize();
          steps[i].out.add(old[i - 1].out).add(old[i + 1].out).normalize();
        }
      }
      return steps;
    });
    const [left, right] = halves;
    // Both halves end at the middle of the back. The cuff of the V needs its point twice.
    return [...left, ...right.reverse().slice(1)];
  };

  /** Cloth from step to step, through the same places across at each of them. */
  const sheet = (rows: Point[][], dark: (k: number) => number = () => 0) => {
    const index: number[] = [];
    const made = rows.map((row, i) =>
      row.map((p, k) => {
        const along = (rows[Math.min(rows.length - 1, i + 1)][k].at.clone()).sub(rows[Math.max(0, i - 1)][k].at),
          across = row[Math.min(row.length - 1, k + 1)].at.clone().sub(row[Math.max(0, k - 1)].at);
        const normal = along.cross(across);
        // Both sides of a V meet in the middle, and the shader moves cloth along its normals.
        if (Math.abs(p.at.x) < 1e-5) normal.x = 0;
        return add({ ...p, normal: normal.lengthSq() > 1e-16 ? normal.normalize() : p.normal }, { detail: [0.078, 0, 0, dark(k)] });
      }),
    );
    for (let i = 0; i + 1 < made.length; i++) {
      for (let k = 0; k + 1 < made[i].length; k++) {
        const [a, b, c, d] = [made[i][k], made[i][k + 1], made[i + 1][k], made[i + 1][k + 1]];
        index.push(a, c, d, a, d, b);
      }
    }
    return index;
  };

  /** A knitted band along the neckline. `profile` goes across it: how far into the opening, and how far off the cloth. */
  const band = (steps: Step[], width: (s: Step) => number, profile: [number, number][], dark?: (k: number) => number) => {
    const point = steps[0].flat ? steps[0] : undefined;
    // Straight up over the cloth, and how far the V opens from there.
    const rise = v3(0, 1, 0);
    if (point) rise.addScaledVector(point.normal, -point.normal.y).normalize();
    const turn = point ? Math.acos(T.MathUtils.clamp(steps[1].at.clone().sub(point.at).normalize().dot(rise), -1, 1)) : 1;
    return sheet(
      steps.map((s, i) => {
        // The inner edge of a V is a V too, with its point higher up.
        const side = i < steps.length / 2 ? 1 : -1;
        const tangent = steps[Math.min(steps.length - 1, i + 1)].at.clone().sub(steps[Math.max(0, i - 1)].at).normalize().multiplyScalar(side);
        const ahead = s.flat ? (1 - s.along) / Math.tan(turn) : 0;
        return profile.map(([across, high]) => {
          const d = across > 0 ? across * width(s) : across;
          const by = s.up.clone().multiplyScalar(d).addScaledVector(s.out, high);
          if (s.flat && s.along === 0) by.copy(rise).multiplyScalar(d / Math.sin(turn)).addScaledVector(s.normal, high);
          else if (d > 0) by.addScaledVector(tangent, d * ahead);
          return moved(s, by);
        });
      }),
      dark,
    );
  };

  // ------------------------------------------------- skin behind the opening
  /** It hangs on the lower edge of the neck, which is not the same at every level. */
  const skin = (cut: { point: number; side: number }, level: number) => {
    // The shirt of a distant player has few corners, and skin just under it would come through.
    const close = level < 2;
    const own = new Map<string, { count: number; i: number }>();
    for (let t = 0; t < levels[level].length; t += 3) {
      const tri = levels[level].slice(t, t + 3);
      if (tri.some((i) => part.getX(i) !== 0 || P.getY(i) < 0.4 || P.getY(i) > 0.6 || P.getZ(i) < 0.02)) continue;
      for (let k = 0; k < 3; k++) {
        const key = [weld(tri[k]), weld(tri[(k + 1) % 3])].sort().join("|");
        const edge = own.get(key);
        if (edge) edge.count++;
        else own.set(key, { count: 1, i: tri[k] });
      }
    }
    const known = new Set<string>();
    const rim = [...own.values()]
      .filter(({ count, i }) => count === 1 && P.getY(i) < 0.53 && Math.abs(P.getX(i)) < cut.side + (close ? 0.012 : 0.001) && !known.has(weld(i)) && known.add(weld(i)))
      .map(({ i }) => i)
      .sort((a, b) => P.getX(a) - P.getX(b));
    const ROWS = close ? 9 : 4;
    const { point, side } = cut;
    const rise = (loop.find((p) => p.at.x > side - 0.002)!.at.y - point) / side;
    const grid = rim.map((i) => {
      const top = at(i),
        n = way(i),
        x = top.x;
      const low = Math.min(top.y - 0.006, point + rise * Math.abs(x) - (close ? 0.016 : 0.008));
      const deep = front(x, top.y).at.z - top.z;
      return Array.from({ length: ROWS }, (_, r) => {
        const t = r / (ROWS - 1);
        const y = T.MathUtils.lerp(top.y, low, t);
        const surface = front(x, y);
        // The hollow between the collarbones.
        const notch = 0.0035 * Math.exp(-((x / 0.012) ** 2) - ((y - 0.481) / 0.011) ** 2) * Math.min(1, t * 6);
        const p = r ? v3(x, y, surface.at.z - T.MathUtils.lerp(deep, close ? 0.0085 : 0.012, Math.min(1, t * 1.6)) - notch) : top;
        const normal = n.clone().lerp(surface.normal, Math.min(1, t * 2.2)).normalize();
        return add(
          { at: p, normal, mix: r ? between(blend([i], [1]), surface, Math.min(1, t * 2)).mix : { from: [i], share: [1] } },
          {
            part: 0,
            uv: [U.getX(i), U.getY(i) + (y - top.y) * 1.45],
            detail: [D.getX(i), D.getY(i), r ? 0 : D.getZ(i), D.getW(i)],
          },
        );
      });
    });
    const index: number[] = [];
    for (let i = 0; i + 1 < grid.length; i++) {
      for (let k = 0; k + 1 < ROWS; k++) {
        const [a, b, c, d] = [grid[i][k], grid[i + 1][k], grid[i][k + 1], grid[i + 1][k + 1]];
        index.push(a, c, d, a, d, b);
      }
    }
    return index;
  };

  // ------------------------------------------------------------ cut and sewn
  /** The cloth round the neck of a level, without the crew neck and without the V. */
  const clip = (body: number[], cut?: { point: number; side: number }) => {
    const out: number[] = [];
    const rise = cut ? (loop.find((p) => p.at.x > cut.side - 0.002)!.at.y - cut.point) / cut.side : 0;
    const made = new Map<string, number>();
    const corner = (tri: number[], share: number[]) => {
      const whole = share.findIndex((w) => w > 1 - 1e-5);
      if (whole >= 0) return tri[whole];
      const key = tri.map((i, k) => (share[k] > 1e-5 ? i + ":" + share[k].toFixed(4) : "")).sort().join();
      let i = made.get(key);
      if (i === undefined) {
        const p = blend(tri, share);
        const u: [number, number] = [0, 0],
          d: [number, number, number, number] = [0, 0, 0, 0];
        tri.forEach((from, k) => {
          u[0] += U.getX(from) * share[k];
          u[1] += U.getY(from) * share[k];
          for (let c = 0; c < 4; c++) d[c] += D.getComponent(from, c) * share[k];
        });
        made.set(key, (i = add(p, { uv: u, detail: d })));
      }
      return i;
    };
    for (let t = 0; t < body.length; t += 3) {
      const tri = body.slice(t, t + 3);
      if (!tri.every(near) || tri.some(ring)) continue;
      const inside = (x: number, y: number) => (cut ? y - cut.point - rise * Math.abs(x) : -1);
      // A corner each on both sides can still have the V between them, so ask for one line that it lies behind.
      const clear = (behind: (x: number, y: number, z: number) => boolean) => tri.every((i) => behind(P.getX(i), P.getY(i), P.getZ(i)));
      if (
        !cut ||
        clear((_x, _y, z) => z < 0.03) ||
        clear((x) => x >= cut.side - 1e-4) ||
        clear((x) => x <= 1e-4 - cut.side) ||
        clear((x, y) => y <= cut.point + rise * x + 1e-6) ||
        clear((x, y) => y <= cut.point - rise * x + 1e-6)
      ) {
        out.push(...tri);
        continue;
      }
      // Halves of the triangle on either side of a line, as shares of its corners.
      type Poly = number[][];
      const place = (share: number[]) => share.reduce((p, w, k) => [p[0] + w * P.getX(tri[k]), p[1] + w * P.getY(tri[k])], [0, 0]);
      const halve = (poly: Poly, side: (x: number, y: number) => number): [Poly, Poly] => {
        const below: Poly = [],
          above: Poly = [];
        poly.forEach((a, k) => {
          const b = poly[(k + 1) % poly.length];
          const [fa, fb] = [side(...(place(a) as [number, number])), side(...(place(b) as [number, number]))];
          if (fa <= 0) below.push(a);
          if (fa >= 0) above.push(a);
          if (fa * fb < 0) {
            const s = fa / (fa - fb);
            const m = a.map((w, c) => w + s * (b[c] - w));
            below.push(m);
            above.push(m);
          }
        });
        return [below, above];
      };
      const keep = (poly: Poly) => {
        for (let k = 1; k + 1 < poly.length; k++) {
          const ids = [poly[0], poly[k], poly[k + 1]].map((share) => corner(tri, share));
          if (new Set(ids).size === 3) out.push(...ids);
        }
      };
      const whole: Poly = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
      const [within, beyond] = halve(whole, (x) => x - cut.side);
      keep(beyond);
      const [left, inner] = halve(within, (x) => x + cut.side);
      keep(left);
      for (const half of halve(inner, (x) => x)) keep(halve(half, (x, y) => inside(x, y))[0]);
    }
    return out;
  };

  const thin = (steps: Step[], every: number) => steps.filter((s, i) => i % every === 0 || i === steps.length - 1 || (s.flat && !s.along));
  const BAND: [number, number][] = [[-0.0022, 0.0002], [-0.001, 0.0017], [0.15, 0.0026], [0.8, 0.0026], [1, 0.0013], [1.0001, -0.0011], [0.7, -0.0024]];
  const FAR: [number, number][] = [[-0.003, 0.0008], [0.1, 0.0032], [1, 0.0026], [1.0001, -0.002]];
  /** What is sewn on, close up and for a player further away. */
  const make = {
    v_neck() {
      const steps = neckline(CUTS.v_neck);
      const width = (s: Step) => 0.0135 + 0.003 * (1 - s.flat);
      return [band(steps, width, BAND, (k) => (k > 5 ? 0.35 : 0)), band(thin(steps, 3), width, FAR)];
    },
    stand() {
      const steps = neckline();
      // The two ends meet under the chin with their corners cut off.
      const width = (s: Step) => 0.03 - 0.011 * Math.exp(-((s.at.x / 0.011) ** 2)) * Number(s.at.z > 0);
      const high: [number, number][] = [[-0.0025, 0.0003], [-0.0012, 0.0019], [0.1, 0.0026], [0.5, 0.0024], [0.94, 0.0024], [1, 0.0012], [1.0001, -0.0008], [0.5, -0.0014], [0.1, -0.0014]];
      return [band(steps, width, high), band(thin(steps, 3), width, [[-0.003, 0.0008], [0.1, 0.0032], [1, 0.0026], [1.0001, -0.0016]])];
    },
    polo() {
      const cut = CUTS.polo!;
      const steps = neckline(cut);
      const neck = steps.filter((s) => !s.flat);
      const width = () => 0.0075;
      const leaf = (list: Step[], rows: number) =>
        sheet(
          list.map((s) => {
            const side = Math.sign(s.at.x) || 1;
            // 1 at the front of a leaf, 0 from the shoulder on.
            const tip = 1 - T.MathUtils.smoothstep(Math.abs(s.at.x) + (s.at.z < 0.03 ? 1 : 0), cut.side, 0.058);
            const sharp = tip ** 1.6;
            const long = T.MathUtils.lerp(0.037 + 0.008 * Number(s.at.z > 0) * T.MathUtils.smoothstep(s.at.z, 0, 0.05), 0.062, sharp);
            const away = s.up.clone().negate();
            away.addScaledVector(v3(side, 0, 0), 0.52 * sharp).normalize();
            const fold = [[0.001, 0.001], [0.0185, 0.0006], [0.0215, 0.0024], [0.0195, 0.0054], [0.009, 0.0072]].map(([up, out]) =>
              moved(s, s.up.clone().multiplyScalar(up).addScaledVector(s.out, out)),
            );
            // Down over the shoulder, a little off the cloth, in short steps that follow it round.
            let p = s.at.clone(),
              last = away.clone();
            const down = Array.from({ length: rows }, (_, k) => {
              const goal = p.clone().addScaledVector(last, long / rows);
              const q = stick(goal);
              last.copy(q.at).sub(p).normalize();
              p = q.at.clone();
              const high = T.MathUtils.lerp(0.0066, 0.003, (k + 1) / rows);
              return moved(q, q.normal.clone().multiplyScalar(high));
            });
            const edge = stick(p);
            return [...fold, ...down, moved(edge, edge.normal.clone().multiplyScalar(0.0006).addScaledVector(last, -0.001))].reverse();
          }),
          (k) => (k === 0 ? 0.12 : k === rows + 5 ? 0.3 : 0),
        );
      const few = neck.filter((_, i) => i % 2 === 0 || i === neck.length - 1);
      return [[...band(steps, width, BAND), ...leaf(neck, 5)], [...band(thin(steps, 3), width, FAR), ...leaf(few, 2)]];
    },
  } satisfies Record<Sewn, () => number[][]>;

  // All collars share one set of vertices, so two teams cost no more than one.
  const recut = {} as Record<Sewn, number[][]>;
  for (const kind of ["v_neck", "polo", "stand"] as const) {
    const [fine, coarse] = make[kind]();
    const cut = CUTS[kind];
    recut[kind] = levels.map((body, level) => [...clip(body, cut), ...(level < 2 ? fine : coarse), ...(cut ? skin(cut, level) : [])]);
  }

  // ------------------------------------------------------- the longer buffers
  const more = vertices.length;
  const grown = (src: T.BufferAttribute, write: (v: Vertex, put: (k: number, value: number) => void) => void) => {
    const { array, itemSize: size, normalized } = src;
    const own = new (array.constructor as T.TypedArrayConstructor)(more * size);
    vertices.forEach((v, j) => write(v, (k, value) => (own[j * size + k] = value)));
    return { own: new T.BufferAttribute(own, size, normalized), name: src.name };
  };
  /** Bones and their shares, out of everything that a vertex is made of. */
  const bones = vertices.map(({ mix }) => {
    // Skin that goes on from the neck must stay with it to the last bit.
    if (mix.from.length === 1) return [0, 1, 2, 3].map((k) => [attributes.skinIndex, attributes.skinWeight].map(({ array }) => array[mix.from[0] * 4 + k]));
    const sum = new Map<number, number>();
    mix.from.forEach((i, k) => {
      for (let c = 0; c < 4; c++) {
        const w = attributes.skinWeight.array[i * 4 + c] * mix.share[k];
        if (w > 0) sum.set(attributes.skinIndex.array[i * 4 + c], (sum.get(attributes.skinIndex.array[i * 4 + c]) ?? 0) + w);
      }
    });
    const four = [...sum].sort((a, b) => b[1] - a[1]).slice(0, 4);
    const total = four.reduce((n, [, w]) => n + w, 0);
    const weights = four.map(([, w]) => Math.floor((w / total) * 255));
    weights[0] += 255 - weights.reduce((a, b) => a + b, 0);
    return four.map(([bone], k) => [bone, weights[k]]);
  });
  const mixed = (src: ArrayLike<number>, size: number) => (v: Vertex, put: (k: number, value: number) => void) => {
    for (let k = 0; k < size; k++) put(k, v.mix.from.reduce((n, i, c) => n + src[i * size + k] * v.mix.share[c], 0));
  };
  let j = 0;
  const own: Attributes = {
    position: grown(P, (v, put) => v.at.toArray().forEach((c, k) => put(k, c))).own,
    normal: grown(N, (v, put) => v.normal.toArray().forEach((c, k) => put(k, Math.round(c * 127)))).own,
    uv: grown(U, (v, put) => v.uv.forEach((c, k) => put(k, c))).own,
    skinIndex: grown(attributes.skinIndex, (_, put) => bones[j++].forEach(([bone], k) => put(k, bone))).own,
    skinWeight: grown(attributes.skinWeight, () => {}).own,
    part: grown(part, (v, put) => put(0, v.part)).own,
    detail: grown(D, (v, put) => v.detail.forEach((c, k) => put(k, Math.round(c * 255)))).own,
    // The cloth bunches with a raised arm like the cloth next to it.
    face: grown(attributes.face, (v, put) => put(0, attributes.face.array[v.mix.from[v.mix.share.indexOf(Math.max(...v.mix.share))]])).own,
  };
  bones.forEach((four, i) => four.forEach(([, w], k) => ((own.skinWeight.array as Uint8Array)[i * 4 + k] = w)));
  anatomyAttributes(own);
  own.centre = turningCentres(config, own.position.array, own.skinIndex.array, own.skinWeight.array, more);
  const join = (a: T.BufferAttribute, b: T.BufferAttribute) => {
    const data = new (a.array.constructor as T.TypedArrayConstructor)(a.array.length + b.array.length);
    data.set(a.array);
    data.set(b.array, a.array.length);
    const all = new T.BufferAttribute(data, a.itemSize, a.normalized);
    all.name = a.name;
    return all;
  };
  return {
    attributes: Object.fromEntries(Object.entries(attributes).map(([name, a]) => [name, join(a, own[name])])) as Attributes,
    morphs: morphs.map((m) => join(m, grown(m, mixed(m.array, 3)).own)),
    /** What every collar leaves as it is, per level. */
    rest: levels.map((body) => body.filter((_, i) => !body.slice(i - (i % 3), i - (i % 3) + 3).every(near))),
    /** What is round the neck, per collar and level. */
    necks: recut,
  };
}
