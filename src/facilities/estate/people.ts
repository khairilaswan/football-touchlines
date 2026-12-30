import * as T from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { athleteGeometry, skeleton } from "../../screens/career/live/three/athlete";
import { swatch } from "../../screens/career/live/three/details";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { flock, shadowsOf } from "./architecture";
import { surfaces, type Surface } from "./layers";
import { coat, type Palette } from "./materials";
import type { Plan } from "./plan";

// People stand still, so the body of the match is posed once and then only
// coloured. They are nobody in particular.

type Tone = "skin" | "hair" | "top" | "trim" | "legs" | "shoes" | "bag" | "scarf" | "ink";
/** What each part of the body wears. The numbers are the swatches of `athleteGeometry`. */
const wornOn: [Tone, number[]][] = [
  ["skin", [0, 9, 13, 14]],
  ["hair", [1]],
  ["top", [2, 8, 12]],
  ["trim", [3]],
  ["legs", [4]],
  ["shoes", [5, 6, 7, 10]],
];
const tones: Tone[] = ["skin", "hair", "top", "trim", "legs", "shoes", "bag", "scarf", "ink"];
const cloth: Record<Tone, Surface> = {
  ...{ skin: "paint", hair: "fabric", top: "fabric", trim: "fabric", legs: "fabric", shoes: "rubber" },
  ...{ bag: "fabric", scarf: "fabric", ink: "paint" },
};

/** Joint angles in radians. For limbs the first number is the right side. Forward is negative at hip, shoulder and elbow. */
interface Pose {
  hip: [number, number];
  knee: [number, number];
  shoulder: [number, number];
  /** Arms away from the body, and turned in across the chest. */
  spread?: [number, number];
  turn?: [number, number];
  elbow: [number, number];
  lean?: number;
  /** Weight on one leg: the pelvis tips to that side. */
  tip?: number;
  head?: [number, number];
}
const poses = {
  relaxed: { hip: [-0.05, 0.03], knee: [0.12, 0], shoulder: [0.04, 0.02], elbow: [-0.28, -0.22], tip: 0.05, head: [0.05, 0.3] },
  pockets: {
    hip: [0.02, -0.06],
    knee: [0, 0.14],
    shoulder: [0.3, 0.3],
    spread: [0.2, 0.2],
    elbow: [-0.85, -0.85],
    tip: -0.04,
    head: [0.02, -0.25],
  },
  phone: { hip: [0, -0.04], knee: [0, 0.1], shoulder: [-0.35, 0.05], turn: [0.3, 0], elbow: [-1.75, -0.25], head: [0.42, -0.1] },
  folded: { hip: [0.02, -0.02], knee: [0, 0.04], shoulder: [-0.5, -0.55], turn: [0.95, 0.95], elbow: [-1.5, -1.55], head: [0, 0.15] },
  stride: { hip: [-0.42, 0.34], knee: [0.08, 0.32], shoulder: [0.36, -0.34], elbow: [-0.25, -0.5], lean: 0.05 },
  step: { hip: [0.2, -0.3], knee: [0.62, 0.05], shoulder: [-0.2, 0.24], elbow: [-0.42, -0.3], lean: 0.04, head: [0.05, 0.2] },
  ready: {
    hip: [-0.42, -0.38],
    knee: [0.66, 0.62],
    shoulder: [-0.1, -0.05],
    spread: [0.3, 0.3],
    elbow: [-0.7, -0.75],
    lean: 0.2,
    head: [-0.15, 0],
  },
  run: { hip: [-0.95, 0.42], knee: [1.05, 0.75], shoulder: [0.65, -0.75], elbow: [-1.35, -1.3], lean: 0.16 },
  hands: {
    hip: [-0.03, 0.03],
    knee: [0.05, 0],
    shoulder: [0.42, 0.42],
    spread: [0.62, 0.62],
    turn: [0.2, 0.2],
    elbow: [-1.35, -1.35],
    head: [0, -0.2],
  },
  // For the statues.
  wave: { hip: [-0.12, 0.08], knee: [0.12, 0], shoulder: [-2.5, 0.05], spread: [0.75, 0.2], elbow: [-0.75, -0.35], head: [-0.22, 0.1] },
  proud: {
    hip: [-0.55, 0.05],
    knee: [0.72, 0],
    shoulder: [0.35, 0.35],
    spread: [0.55, 0.5],
    turn: [0.2, 0.1],
    elbow: [-1.3, -1.25],
    head: [-0.12, 0.25],
  },
} satisfies Record<string, Pose>;
type PoseName = keyof typeof poses;

interface Figure {
  geometry: T.BufferGeometry;
  /** For each vertex the index of its tone, and how much light gets there past the rest of the body. */
  worn: Uint8Array;
  open: number[];
}
const figures = new Map<string, Figure>();
const bodies = new Map<string, T.BufferGeometry>();

/** Armpits, the neck and the inside of the legs are darker, because other parts of the body hide the sky from them. */
function openness(position: Float32Array, normal: ArrayLike<number>, index: ArrayLike<number>) {
  const area = new Float32Array(position.length / 3),
    [a, b, c] = [0, 1, 2].map(() => new T.Vector3());
  for (let i = 0; i < index.length; i += 3) {
    [a, b, c].forEach((v, k) => v.fromArray(position, index[i + k] * 3));
    const third = b.sub(a).cross(c.sub(a)).length() / 6;
    for (let k = 0; k < 3; k++) area[index[i + k]] += third;
  }
  return Array.from(area, (_, i) => {
    const at = i * 3;
    let hidden = 0;
    // Each third point stands for its neighbours too.
    for (let j = i % 3; j < area.length; j += 3) {
      const from = j * 3,
        x = position[from] - position[at],
        y = position[from + 1] - position[at + 1],
        z = position[from + 2] - position[at + 2],
        here = x * normal[at] + y * normal[at + 1] + z * normal[at + 2],
        there = x * normal[from] + y * normal[from + 1] + z * normal[from + 2],
        square = x * x + y * y + z * z;
      if (here > 0 && there < 0) hidden -= (here * there * area[j] * 3) / (square * (Math.PI * square + area[j] * 3));
    }
    return Math.max(0.35, 1 - hidden);
  });
}

/** One pose of one build, with the feet on y = 0. */
function figure(name: PoseName, build: number, kit: boolean, fine: boolean): Figure {
  const key = [name, build, kit, fine].join();
  const known = figures.get(key);
  if (known) return known;
  const pose: Pose = poses[name],
    level = fine ? 2 : 3,
    bodyKey = level + "/" + kit;
  const body = bodies.get(bodyKey) ?? athleteGeometry(level, !kit);
  bodies.set(bodyKey, body);
  const rig = skeleton(),
    b = rig.bones,
    mesh = new T.SkinnedMesh(body);
  mesh.add(b[0]);
  mesh.bind(rig);
  const { morphTargetDictionary: morph, morphTargetInfluences: weight } = mesh;
  const [mass, shoulders, length] = [
    [0.2, 0.2, 0],
    [1, 0.4, 0],
    [-0.7, -1, 1],
  ][build];
  weight![morph!.mass] = mass;
  weight![morph!.shoulders] = shoulders;
  weight![morph!.length] = length;
  const { lean = 0, tip = 0, head = [0, 0], spread = [0.08, 0.08], turn = [0, 0] } = pose;
  b[0].rotation.z = tip;
  b[1].rotation.set(lean, 0, -tip * 1.4);
  b[2].rotation.set(head[0] - lean, head[1], 0);
  b[2].scale.setScalar(0.9);
  // The tie of long hair, hidden for all others.
  b[22].scale.setScalar(build === 2 ? 1 : 0.01);
  b[0].rotation.order = "YXZ";
  for (const [i, first, side] of [
    [0, 3, -1],
    [1, 9, 1],
  ]) {
    b[first].rotation.set(pose.hip[i], 0, 0.035 * side - tip, "ZXY");
    b[first + 1].rotation.x = pose.knee[i];
    // The sole stays level where the leg carries weight.
    b[first + 2].rotation.x = -(pose.hip[i] + pose.knee[i]) * (pose.hip[i] > 0.2 ? 0.45 : 0.9);
    b[first + 3].rotation.set(pose.shoulder[i], -turn[i] * side, spread[i] * side, "ZXY");
    b[first + 4].rotation.set(pose.elbow[i], 0, 0);
  }
  b[0].updateMatrixWorld(true);
  rig.update();

  const parts: T.BufferGeometry[] = [],
    worn: number[] = [];
  const count = body.attributes.position.count,
    position = new Float32Array(count * 3),
    at = new T.Vector3();
  for (let i = 0; i < count; i++) {
    mesh.getVertexPosition(i, at);
    // A bone is at the hip in its own space, so points are in metres above the pelvis already.
    at.toArray(position, i * 3);
    worn.push(toneAt(body.attributes.uv.getX(i) * 768, (1 - body.attributes.uv.getY(i)) * 768));
  }
  const skin = new T.BufferGeometry();
  skin.setAttribute("position", new T.BufferAttribute(position, 3));
  skin.setIndex(body.index!.clone());
  skin.computeVertexNormals();
  parts.push(skin);
  const open = openness(position, skin.attributes.normal.array, body.index!.array);
  const add = (geometry: T.BufferGeometry, tone: Tone, bone: T.Bone) => {
    geometry.applyMatrix4(bone.matrixWorld);
    parts.push(geometry);
    for (let i = 0; i < geometry.attributes.position.count; i++) worn.push(tones.indexOf(tone));
  };
  if (fine) {
    for (const e of [-1, 1]) {
      add(new T.SphereGeometry(1, 6, 4).scale(0.0125, 0.0065, 0.006).translate(e * 0.033, 0.014, 0.0945), "ink", b[2]);
      add(new T.BoxGeometry(0.031, 0.006, 0.008).rotateZ(-e * 0.1).translate(e * 0.034, 0.034, 0.0985), "hair", b[2]);
    }
    add(new T.BoxGeometry(0.038, 0.005, 0.006).translate(0, -0.062, 0.1), "ink", b[2]);
  }
  let low = Infinity;
  for (const part of parts) {
    part.computeBoundingBox();
    low = Math.min(low, part.boundingBox!.min.y);
  }
  for (const part of parts) {
    part.translate(0, -low, 0);
    const place = part.attributes.position;
    part.setAttribute(
      "uv",
      new T.Float32BufferAttribute(
        Array.from({ length: place.count * 2 }, (_, i) => (i % 2 ? place.getY(i >> 1) : place.getX(i >> 1) + place.getZ(i >> 1))),
        2,
      ),
    );
    coat(part, "fabric", 0xffffff);
  }
  const made = { geometry: mergeGeometries(parts), worn: Uint8Array.from(worn), open };
  figures.set(key, made);
  return made;
}

function toneAt(u: number, v: number) {
  let tone: Tone = "top";
  // The face lies to the left of the swatches, below the prints of the shirt.
  if (v > 446) {
    if (u < 300) tone = "skin";
    else {
      const [x, y] = swatch(0),
        paint = Math.round((u - x) / 100) + 4 * Math.round((v - y) / 79);
      tone = wornOn.find(([, paints]) => paints.includes(paint))?.[0] ?? "skin";
    }
  }
  return tones.indexOf(tone);
}

interface Person {
  x: number;
  y: number;
  z: number;
  yaw: number;
  pose: PoseName;
  build: number;
  scale: number;
  kit: boolean;
  colours: Partial<Record<Tone, T.ColorRepresentation>>;
}

/** The shadows of people, in one draw, from light bodies. In the maps of a view from the air a person is smaller than a texel. */
export function shade(parent: T.Object3D, palette: Palette, people: Person[]) {
  const mesh = new T.InstancedMesh(group(people, false), palette.solid, 1);
  mesh.setMatrixAt(0, new T.Matrix4());
  shadowsOf(mesh, 0, 600);
  parent.add(mesh);
}

/** Put people in place. Those near to the eye get better bodies. */
export function crowd(parent: T.Object3D, palette: Palette, people: Person[]) {
  if (!people.length) return;
  const members = people.map((p) => ({ x: p.x, z: p.z, light: group([p], false) }));
  shade(parent, palette, people);
  if (!palette.near) return flock(parent, palette, members, 0, () => {});
  const bodies: T.BufferGeometry[] = [group([people[0]], true)],
    full = new T.Mesh(bodies[0].clone(), palette.solid);
  full.visible = false;
  full.receiveShadow = true;
  parent.add(full);
  flock(parent, palette, members, palette.near * 0.35, (near) => {
    full.visible = near.length > 0;
    if (!near.length) return;
    full.geometry.dispose();
    full.geometry = mergeGeometries(near.map((i) => (bodies[i] ??= group([people[i]], true))));
  });
}

/** The figures of `people`, coloured and in place. */
export function group(people: Person[], fine: boolean, metal?: T.ColorRepresentation) {
  const tone = new T.Color(),
    place = new T.Matrix4(),
    spin = new T.Quaternion(),
    up = new T.Vector3(0, 1, 0);
  return mergeGeometries(
    people.map(({ x, y, z, yaw, pose, build, scale, kit, colours }) => {
      const { geometry, worn, open } = figure(pose, build, kit, fine),
        own = geometry.clone(),
        { color, finish } = own.attributes;
      const looks = tones.map((name) => tone.set(metal ?? colours[name] ?? 0x15181b).toArray());
      worn.forEach((k, i) => {
        const [r, g, b] = looks[k].map((v) => v * (open[i] ?? 1));
        color.setXYZ(i, r, g, b);
        finish.setXY(i, surfaces.indexOf(metal ? "steel" : cloth[tones[k]]), metal ? 0.12 : 0);
      });
      return own.applyMatrix4(place.compose(new T.Vector3(x, y, z), spin.setFromAxisAngle(up, yaw), new T.Vector3(scale, scale, scale)));
    }),
  );
}

const skins = [0xb98a6b, 0x7e4e36, 0xd9a988, 0x553322, 0xc89a78, 0xe0b395],
  hairs = [0x2b1f18, 0x15120f, 0x4e3524, 0x7a5a35, 0x8c8983, 0x3a2a1e];
const jackets = [0x23303f, 0x3f4a3a, 0x6b2f2c, 0x8b8f92, 0x1d2023, 0x8a6f4e, 0x35506e, 0xc3b79f, 0x4a3b52],
  trousers = [0x232c3c, 0x2f3a4d, 0x1c1e21, 0x5a5447, 0x3d4248],
  shoes = [0x17181a, 0x3b2a20, 0xd5d5d0, 0x4d5358];

/** Who walks the grounds: visitors in front of the stadium, and players on the training ground. The same club always has the same people. */
export function peopleOf(plan: Plan, detail: number, forecourt: number): { visitors: Person[]; players: Person[] } {
  const random = randomStream(plan.seed),
    luck = randomStream(plan.seed + 23);
  luck();
  const pick = <V>(list: readonly V[]) => list[Math.floor(luck() * list.length)];
  const ground = plan.lots.find((p) => p.row.kind === "stadium"),
    training = plan.lots.find((p) => p.row.kind === "training_ground" && p.row.level);
  const count = plan.matchday ? 36 + detail * 26 : 4 + detail * 2;
  const visitors = Array.from({ length: ground ? count : 0 }, (_, i): Person => {
    const x = ground!.x + (random() - 0.5) * 120,
      // Between the stands and the road through the grounds.
      z = 49 + random() * 5,
      walking = luck() < (plan.matchday ? 0.65 : 0.55),
      fan = plan.matchday ? luck() < 0.6 : i % 4 === 0,
      build = Math.floor(luck() * 3);
    const top = fan ? plan.primary : pick(jackets);
    return {
      ...{ x, y: forecourt, z, build, kit: false },
      // Walkers follow the path or go to the gates. The others look at the ground, or at somebody.
      yaw: walking
        ? (luck() < 0.6 ? (luck() < 0.5 ? 1 : -1) * (Math.PI / 2) : Math.PI) + (luck() - 0.5) * 0.7
        : Math.PI + (luck() - 0.5) * 4,
      pose: walking ? pick(["stride", "step"] as const) : pick(["relaxed", "pockets", "phone", "folded"] as const),
      scale: (build === 2 ? 0.92 : 0.975) + luck() * 0.07,
      colours: {
        skin: pick(skins),
        hair: pick(hairs),
        top,
        trim: fan ? plan.secondary : top,
        legs: pick(trousers),
        shoes: pick(shoes),
      },
    };
  });
  const players = Array.from({ length: training && !plan.matchday ? 10 : 0 }, (_, i): Person => {
    const x = training!.x + random() * 36 - 18,
      z = training!.z + random() * 27 - 13,
      coachs = i > 7;
    return {
      ...{ x, y: 0.24, z, build: i % 2, kit: !coachs },
      yaw: luck() * Math.PI * 2,
      pose: coachs ? pick(["folded", "hands"] as const) : pick(["ready", "run", "run", "hands", "relaxed"] as const),
      scale: 0.98 + luck() * 0.06,
      colours: {
        ...{ skin: pick(skins), hair: pick(hairs), top: plan.primary, trim: plan.secondary },
        ...{ legs: coachs ? 0x1b2027 : plan.secondary, shoes: pick([0x17181a, 0xe8e8e2, 0xd9552b, 0xc8d64a]) },
      },
    };
  });
  return { visitors, players };
}
