import * as T from "three";
import { details, swatch } from "./details";
import type { Identity } from "./identity";
import { texture } from "./surfaces";
import type { MatchPlayer } from "../../../../types";

const { sin, cos, PI, exp } = Math;
const { smoothstep } = T.MathUtils;
// Atlas coordinates in pixels. Each uniform contains front and back prints,
// a frontal face projection and the swatches for the remaining surfaces.
const size = 768;
export function uniform(resolution = size) {
  const map = texture(resolution, resolution, () => {});
  const g = (map.image as HTMLCanvasElement).getContext("2d")!;
  g.scale(resolution / size, resolution / size);
  function dress(
    person: MatchPlayer | undefined,
    faces: HTMLImageElement,
    profile: Identity,
    shirt: string,
    trim: string,
    shorts: string,
    keeper: boolean,
  ) {
    const { face, skin, hair, boot } = profile;
    const c = new T.Color(shirt);
    const ink = c.r * 0.3 + c.g * 0.59 + c.b * 0.11 > 0.44 ? "#111824" : "#faf9f2";
    g.fillStyle = shirt;
    g.fillRect(0, 0, size, size);
    // The outer seams, shoulder inserts and ribs bend with the fabric.
    for (let k = 0; k < 2; k++) {
      g.save();
      g.translate(k * 384, 0);
      for (const s of [-1, 1]) {
        g.save();
        g.translate(192, 0);
        g.scale(s, 1);
        g.fillStyle = trim;
        g.beginPath();
        g.moveTo(60, 3);
        g.lineTo(190, 44);
        g.lineTo(190, 70);
        g.lineTo(60, 12);
        g.fill();
        g.fillRect(176, 94, 6, 344);
        g.fillStyle = "#110e1826";
        g.fillRect(156, 110, 17, 330);
        g.restore();
      }
      const shade = g.createLinearGradient(0, 0, 384, 0);
      shade.addColorStop(0, "#0908168a");
      shade.addColorStop(0.24, "#0f102000");
      shade.addColorStop(0.76, "#10152300");
      shade.addColorStop(1, "#1011228a");
      g.fillStyle = shade;
      g.fillRect(0, 0, 384, 440);
      g.fillStyle = ink;
      g.textAlign = "center";
      if (k === 1 && person) {
        g.font = "bold 36px sans-serif";
        g.fillText(person.name.split(" ").pop()!.toUpperCase(), 192, 109, 240);
        g.font = "900 246px sans-serif";
        g.fillText(String(person.number), 192, 331, 232);
      } else if (k === 0) {
        g.beginPath();
        g.moveTo(244, 105);
        g.lineTo(280, 105);
        g.lineTo(277, 136);
        g.lineTo(262, 146);
        g.lineTo(247, 136);
        g.fill();
        g.fillStyle = trim;
        g.fillRect(250, 110, 24, 18);
        g.fillStyle = shirt;
        g.fillRect(258, 110, 7, 26);
        g.fillStyle = ink;
        for (let j = 0; j < 3; j++) g.fillRect(101 + j * 9, 122 - j * 4, 6, 6 + 4 * j);
        if (person) {
          g.font = "900 34px sans-serif";
          g.fillText("TOUCHLINES", 192, 210, 234);
          g.fillRect(133, 218, 118, 2);
        }
      }
      g.fillStyle = "#0b0c180b";
      for (let y = 2; y < 438; y += 4) g.fillRect(0, y, 384, 1);
      g.restore();
    }
    const w = faces.width / 4,
      h = faces.height / 2;
    g.drawImage(faces, (face % 4) * w, Math.floor(face / 4) * h, w, h, 0, 448, 300, 300);
    // Ears, neck and limbs take half their tone from the painted cheeks,
    // so the face does not read as a mask on a paler head.
    const body = "#" + new T.Color(skin).lerp(cheeks(faces, face, w, h), 0.5).getHexString();
    [
      body,
      hair,
      shirt,
      trim,
      shorts,
      boot,
      "#111622",
      "#e4e6e6",
      keeper ? shirt : body,
      keeper ? "#ecf0ea" : body,
      keeper ? boot : "#434646",
      ink,
      keeper ? shirt : body,
      body,
      body,
    ].forEach((color, i) => {
      const [x, y] = swatch(i);
      g.fillStyle = color;
      g.fillRect(x - 49, y - 38, 98, 76);
    });
    details(g, profile, keeper, trim);
    map.needsUpdate = true;
  }
  return { map, dress };
}

// The mean colour of both cheeks of one face in the atlas, read once.
const cheekTones = new Map<string, T.Color>();
function cheeks(faces: HTMLImageElement, face: number, w: number, h: number) {
  const key = faces.src + "#" + face;
  let tone = cheekTones.get(key);
  if (!tone) {
    const canvas = document.createElement("canvas");
    canvas.width = 24;
    canvas.height = 18;
    const g = canvas.getContext("2d", { willReadFrequently: true })!;
    const left = (face % 4) * w,
      top = Math.floor(face / 4) * h;
    // A 12 by 18 patch on each cheek of the 300 px face.
    for (const [i, x] of [90, 198].entries()) g.drawImage(faces, left + (x * w) / 300, top + (166 * h) / 300, (12 * w) / 300, (18 * h) / 300, i * 12, 0, 12, 18);
    const d = g.getImageData(0, 0, 24, 18).data,
      sum = [0, 0, 0];
    for (let i = 0; i < d.length; i += 4) for (let c = 0; c < 3; c++) sum[c] += d[i + c];
    const n = (d.length / 4) * 255;
    tone = new T.Color().setRGB(sum[0] / n, sum[1] / n, sum[2] / n, T.SRGBColorSpace);
    cheekTones.set(key, tone);
  }
  return tone;
}

type Section = [height: number, width: number, depth: number, offset?: number, occlusion?: number, lateral?: number];
const front = 12,
  back = 13,
  face = 14;
const config = [
  [-1, 0, 0, 0],
  [0, 0, 0.03, 0],
  [17, 0, 0.107, 0.01],
];
for (const s of [-1, 1]) {
  const b = config.length;
  config.push(
    [0, s * 0.092, -0.018, 0],
    [b, 0, -0.435, 0],
    [b + 1, 0, -0.435, 0],
    [s < 0 ? 18 : 19, s * 0.107, 0.005, 0],
    [b + 3, 0, -0.301, 0],
    [b + 4, 0, -0.253, 0],
  );
}
config.push(
  [2, 0, 0, 0],
  [1, 0, 0.28, 0],
  [16, 0, 0.293, 0.008],
  [16, -0.092, 0.166, 0],
  [16, 0.092, 0.166, 0],
  [5, 0, -0.055, 0.107],
  [11, 0, -0.055, 0.107],
  [2, 0, 0.064, -0.097],
);
const bonesByName = [
  "pelvis",
  "spine",
  "head",
  ...["right", "left"].flatMap((side) => ["thigh", "shin", "foot", "arm", "forearm", "hand"].map((part) => side + "_" + part)),
  "hair",
  "chest",
  "neck",
  "right_clavicle",
  "left_clavicle",
  "right_toes",
  "left_toes",
  "tie",
];
export function skeleton() {
  const bones = config.map(() => new T.Bone());
  config.forEach(([parent, x, y, z], i) => {
    bones[i].name = bonesByName[i];
    bones[i].position.set(x, y, z);
    if (parent >= 0) bones[parent].add(bones[i]);
  });
  bones[0].updateMatrixWorld(true);
  return new T.Skeleton(bones);
}

// Build once in the bind pose. Skinning blends contiguous rings across the
// knees, elbows and waist. Local axes are +Y up and +Z towards the ball.
// Shape-preserving cubic interpolation between the original cross sections.
function refine(rings: Section[], steps: number) {
  const out: Section[] = [];
  const value = (i: number, k: number) => rings[i][k] ?? (k === 4 ? 1 : 0);
  const tangent = (i: number, k: number) => {
    if (!i || i === rings.length - 1) return 0;
    const a = value(i, k) - value(i - 1, k),
      b = value(i + 1, k) - value(i, k);
    return a * b > 0 ? (2 * a * b) / (a + b) : 0;
  };
  for (let i = 0; i < rings.length - 1; i++) {
    for (let j = 0; j < steps; j++) {
      const t = j / steps;
      out.push(
        Array.from(
          { length: 6 },
          (_, k) =>
            T.MathUtils.lerp(value(i, k), value(i + 1, k), t * t * (3 - 2 * t)) +
            t * (1 - t) * ((1 - t) * tangent(i, k) - t * tangent(i + 1, k)),
        ) as Section,
      );
    }
  }
  out.push(rings[rings.length - 1]);
  return out;
}
export function athleteGeometry(level = 0, tracksuit = false) {
  const pos: number[] = [],
    uv: number[] = [],
    index: number[] = [],
    colours: number[] = [],
    regions: number[] = [],
    joints: number[] = [],
    weights: number[] = [];
  const origin = config.map((_, i) => {
    const point = new T.Vector3();
    while (i >= 0) {
      const [parent, x, y, z] = config[i];
      point.x += x;
      point.y += y;
      point.z += z;
      i = parent;
    }
    return point;
  });
  const targets: Record<keyof Identity["morphs"], number[]> = {
    mass: [],
    muscle: [],
    shoulders: [],
    cheeks: [],
    jaw: [],
    nose: [],
    features: [],
    ears: [],
    curls: [],
    length: [],
    recess: [],
    crest: [],
    sweep: [],
    lips: [],
  };
  function loft(
    bone: number,
    paint: number,
    rings: Section[],
    n = 12,
    dx = 0,
    dy = 0,
    dz = 0,
    blend?: [number, number, number],
    cloth = 0,
    along: "y" | "z" = "y",
    square = 2,
  ) {
    // Preserve the bind skeleton and morph order at every level. Remove
    // unseen studs and finger joints, then thin out rings along long limbs.
    // Rings always run up the bone (or towards the toe) so that the
    // triangles face outwards.
    rings = [...rings].sort((p, q) => p[0] - q[0]);
    const foot = bone === 5 || bone === 11;
    if (tracksuit && (bone === 3 || bone === 9 || bone === 4 || bone === 10)) {
      // A single continuous trouser leg bends across the knee.
      if (paint !== 0) return;
      rings = [
        [-0.875, 0.057, 0.067, 0, 0.69],
        [-0.851, 0.063, 0.068],
        [-0.826, 0.061, 0.067],
        [-0.797, 0.065, 0.071],
        [-0.67, 0.072, 0.08, -0.008],
        [-0.53, 0.069, 0.084],
        [-0.46, 0.072, 0.086, 0.004],
        [-0.419, 0.074, 0.086, 0.009],
        [-0.381, 0.076, 0.084],
        [-0.31, 0.087, 0.098],
        [-0.224, 0.096, 0.108],
        [-0.103, 0.101, 0.119, -0.006],
        [-0.024, 0.093, 0.104, -0.012],
        [0.024, 0.073, 0.081, -0.012],
      ];
      paint = 4;
      cloth = 0.64;
    }
    if (level >= 2) {
      if (foot && (dx !== 0 || paint === 7)) return;
      if (paint === 9 && dy !== 0) return;
      if (level >= 3 && bone === 2 && paint === 0) return;
      n = Math.max(5, Math.round(n * (level === 2 ? 0.77 : 0.39)));
      if (rings.length > 5) {
        const step = level === 2 ? 2 : 3;
        rings = rings.filter((_, i) => i === 0 || i === rings.length - 1 || i % step === 1);
      }
    } else {
      const steps = level < 0 ? 4 : level === 0 ? 3 : 2;
      n = Math.round(n * (level < 0 ? 3.18 : level === 0 ? 1.95 : 1.1));
      if (rings.length > 3) rings = refine(rings, steps);
    }
    const split = paint === front || paint === back;
    const cols = split ? n + 1 : n;
    const base = pos.length / 3;
    const center = origin[bone];
    for (let j = 0; j < rings.length; j++) {
      const [y, w, d, z = 0, ao = 1, lateral = 0] = rings[j];
      for (let i = 0; i < cols; i++) {
        const a = split ? PI * (i / n - 0.5) + (paint === back ? PI : 0) : (i * 2 * PI) / n;
        const thigh = (bone === 3 || bone === 9) && paint === 0;
        const shin = bone === 4 || bone === 10;
        const arm = (bone === 6 || bone === 12) && paint === 8;
        const shape = thigh
          ? 0.0045 * cos(3 * a) * exp(-(((y + 0.31) / 0.1) ** 2))
          : shin
            ? -0.005 * cos(a) * exp(-(((y + 0.16) / 0.077) ** 2))
            : arm
              ? 0.003 * cos(2 * a) * exp(-(((y + 0.391) / 0.081) ** 2))
              : 0;
        const wave = shape + cloth * (0.0035 * sin(a * 9 + y * 22) + 0.0028 * sin(7 * a - y * 31) + 0.0014 * cos(17 * a + y * 18));
        let x = sin(a) * (w + wave),
          depth = cos(a) * (d + wave) + z,
          height = y;
        if (square !== 2 && along === "y") {
          // A boxier section, so a seat can cover both hips.
          const e = 2 / square;
          x = Math.sign(sin(a)) * Math.abs(sin(a)) ** e * (w + wave);
          depth = Math.sign(cos(a)) * Math.abs(cos(a)) ** e * (d + wave) + z;
        }
        if (along === "z") {
          // Rings advance towards the toe with a superelliptic cross
          // section. Mirroring x keeps the winding facing outwards.
          const e = 2 / square,
            sx = sin(a),
            cy = cos(a);
          x = -Math.sign(sx) * Math.abs(sx) ** e * w;
          height = Math.max(Math.sign(cy) * Math.abs(cy) ** e * d + z, z - d * 0.9);
          depth = y;
        }
        let [u, v] = swatch(paint);
        let shade = ao * (1 + wave * 14);
        if (split) {
          u = (paint === front ? 192 : 576) + sin(a) * (paint === front ? 183 : -183);
          // The print ends above the face and swatch rows at v 445.
          v = 8 + (1 - (y + 0.078) / 0.627) * 428;
          height += 0.005 * sin(4 * a + 11 * y) * cloth;
        } else if (paint === face) {
          // The face is sculpted in profile. Blend into the ears and
          // occiput using the sides of the cheeks at the temple.
          const bump = (cx: number, cy: number, rx: number, ry: number) => exp(-(((Math.abs(x) - cx) / rx) ** 2 + ((y - cy) / ry) ** 2));
          const frontWeight = smoothstep(cos(a), 0.1, 0.65);
          depth +=
            frontWeight *
            (0.022 * bump(0, -0.018, 0.014, 0.031) -
              0.007 * bump(0.031, 0.012, 0.018, 0.014) +
              0.005 * bump(0.035, -0.026, 0.03, 0.021) +
              0.003 * bump(0, -0.057, 0.031, 0.012));
          depth +=
            frontWeight *
            (0.0034 * bump(0.034, 0.032, 0.026, 0.009) +
              0.003 * bump(0.011, -0.027, 0.006, 0.006) +
              0.0028 * bump(0.009, -0.062, 0.018, 0.004) -
              0.002 * bump(0.026, -0.057, 0.006, 0.006) +
              0.0037 * bump(0, -0.089, 0.025, 0.011));
          const faceX = 150 + (490 * x) / 0.445;
          u = T.MathUtils.lerp(150 + Math.sign(x || 1) * 129, faceX, frontWeight);
          v = 448 + T.MathUtils.lerp(151, 146 - y * 1120, frontWeight);
          shade *= 0.86 + 0.2 * frontWeight;
        } else if (bone === 15) {
          [u, v] = swatch(1);
          u += 42 * sin(a);
          v += 28 - 395 * y;
          const edge = 1 - smoothstep(y, 0.0, 0.105);
          height += edge * (0.052 * Math.max(0, cos(a)) - 0.05 * Math.max(0, -cos(a)) + 0.004 * sin(a * 9));
          height += 0.0025 * cos(13 * a + 41 * y) + 0.007 * sin(a + 1) * smoothstep(y, 0.05, 0.12);
          shade *= 1 + 0.14 * sin(a * 22 + y * 15);
        }
        if (paint === 8 || paint === 9 || (paint === 0 && bone !== 2)) {
          const leg = bone === 3 || bone === 9;
          const arm = paint === 8;
          [u, v] = swatch(leg ? (bone === 3 ? 13 : 14) : arm && bone === 12 ? 12 : paint);
          u += 34 * sin(a + 0.42);
          v += T.MathUtils.clamp(
            arm ? (-y - 0.36) * 148 : leg ? (-y - 0.39) * 190 : paint === 9 ? (-dy - y - 0.06) * 365 : bone === 1 ? (0.59 - y) * 360 : 0,
            -31,
            31,
          );
        }
        // Relative deltas in bind space. Each identity reuses the same buffers.
        const body = bone === 0 || (bone === 1 && paint !== 0);
        const limb = bone === 3 || bone === 9 || bone === 4 || bone === 10 || bone === 6 || bone === 12;
        const bulk = body ? 0.104 : limb ? 0.069 : 0;
        const tone = bone === 1 ? 0.065 * smoothstep(y, 0.2, 0.38) : limb ? 0.134 : 0;
        const shoulder = bone === 1 ? 0.115 * smoothstep(y, 0.23, 0.42) : 0;
        targets.mass.push(x * bulk, 0, depth * bulk * 1.26);
        targets.muscle.push(x * tone, 0, depth * tone);
        targets.shoulders.push(x * shoulder, 0, 0);
        const facial = Number(paint === face);
        const near = (y0: number, width: number) => facial * exp(-(((y - y0) / width) ** 2));
        const nose = near(-0.021, 0.029) * Math.max(0, cos(a)) ** 32;
        const jaw = near(-0.085, 0.043);
        targets.cheeks.push(x * 0.13 * near(-0.015, 0.09), 0, 0);
        targets.jaw.push(x * 0.21 * jaw, 0, 0.008 * jaw);
        targets.nose.push(x * 0.82 * nose, 0, 0.014 * nose);
        targets.features.push(0, 0.006 * near(0.015, 0.02), 0.009 * (near(-0.02, 0.016) - near(0.012, 0.014)) * Math.max(0, cos(a)));
        targets.ears.push(bone === 2 && !facial ? dx * 0.106 : 0, bone === 2 && !facial ? y * 0.34 : 0, 0);
        const curl = bone === 15 ? 0.0065 * Math.sin(12 * a + 98 * y) * Math.cos(7 * a - 120 * y) : 0;
        targets.curls.push(curl * sin(a), curl, curl * cos(a));
        const fringe = bone === 15 ? (1 - smoothstep(y, 0.0, 0.087)) * smoothstep(-cos(a), -0.5, 0.23) : 0;
        targets.length.push(x * 0.16 * fringe, -fringe * 0.182, -fringe * 0.024);
        const ridge = bone === 15 ? smoothstep(y, 0.025, 0.12) : 0;
        targets.crest.push(-x * 0.35 * ridge, 0.028 * ridge * Math.cos(2 * a), 0);
        const quiff = bone === 15 ? Math.max(0, cos(a)) * smoothstep(y, 0.006, 0.072) : 0;
        targets.sweep.push(0, 0.023 * quiff, -0.017 * quiff);
        targets.recess.push(0, bone === 15 ? 0.046 * (1 - smoothstep(y, 0.0, 0.088)) * Math.max(0, cos(a)) : 0, 0);
        targets.lips.push(0, 0, 0.008 * near(-0.056, 0.013) * Math.max(0, cos(a)) ** 9);
        pos.push(x + lateral + dx + center.x, height + dy + center.y, depth + dz + center.z);
        uv.push(u / size, 1 - v / size);
        colours.push(shade, shade, shade);
        const fabric = split || paint === 2 || paint === 3 || paint === 4;
        const skin = paint === 0 || paint === face || paint === 8;
        const loose = split ? smoothstep(y, -0.045, 0.06) * (1 - smoothstep(y, 0.11, 0.42)) : 0;
        regions.push(fabric ? 255 : 0, skin ? 255 : 0, foot || paint === 9 ? 255 : 0, Math.round(255 * loose));
        let primary = bone,
          secondary = blend?.[0] ?? bone;
        // A falling range hands the lower rings to the child bone; a rising
        // one hands the upper rings to the parent.
        let weight = blend ? (blend[1] < blend[2] ? 1 - smoothstep(y, blend[1], blend[2]) : smoothstep(y, blend[2], blend[1])) : 0;
        if (bone === 1 && y >= 0.225) {
          secondary = 16;
          weight = smoothstep(y, 0.225, 0.42);
          if (paint === 0) {
            primary = 16;
            secondary = 17;
            weight = smoothstep(y, 0.518, 0.62);
          }
        } else if (bone === 5 || bone === 11) {
          secondary = bone === 5 ? 20 : 21;
          weight = smoothstep(depth + dz, 0.085, 0.155);
        }
        joints.push(primary, secondary, 0, 0);
        weights.push(1 - weight, weight, 0, 0);
        if (j && i < n) {
          const a = base + (j - 1) * cols + i,
            b = base + (j - 1) * cols + ((i + 1) % cols);
          index.push(a, b, a + cols, a + cols, b, b + cols);
        }
      }
    }
    if (!split)
      for (let i = 1; i < n - 1; i++) {
        const b = base + (rings.length - 1) * cols;
        index.push(base, base + i + 1, base + i, b, b + i, b + i + 1);
      }
  }
  function oval(b: number, paint: number, x: number, y: number, z: number, w: number, h: number, d: number) {
    loft(
      b,
      paint,
      [
        [-h, w * 0.35, d * 0.35],
        [-h * 0.58, w * 0.86, d * 0.86],
        [0, w, d],
        [h * 0.58, w * 0.87, d * 0.87],
        [h, w * 0.27, d * 0.27],
      ],
      8,
      x,
      y,
      z,
    );
  }
  // An athletic V: a loose hem over the shorts, a narrower waist, a full
  // chest and a sloped trapezius that hands the shoulder over to the sleeve.
  for (const side of [front, back]) {
    loft(
      1,
      side,
      [
        [-0.078, 0.184, 0.127, 0, 0.62],
        [-0.062, 0.187, 0.129, 0, 0.82],
        [-0.035, 0.182, 0.125],
        [0.01, 0.171, 0.117],
        [0.07, 0.164, 0.112],
        [0.13, 0.164, 0.112],
        [0.19, 0.171, 0.116],
        [0.25, 0.182, 0.122, 0.002],
        [0.305, 0.191, 0.128, 0.005],
        [0.35, 0.195, 0.129, 0.006],
        [0.392, 0.197, 0.123, 0.004],
        [0.43, 0.2, 0.113, 0.002],
        [0.46, 0.2, 0.104],
        [0.484, 0.192, 0.094],
        [0.502, 0.171, 0.086],
        [0.517, 0.14, 0.079],
        [0.53, 0.108, 0.074],
        [0.541, 0.088, 0.071],
        [0.549, 0.076, 0.069, 0, 0.74],
      ],
      14,
      0,
      0,
      0,
      [0, -0.035, 0.225],
      0.45,
    );
  }
  // Ribbed collar band.
  loft(
    1,
    3,
    [
      [0.532, 0.104, 0.085],
      [0.543, 0.096, 0.081],
      [0.555, 0.086, 0.077],
    ],
    20,
  );
  // A thick neck that flares into the trapezius under the collar.
  loft(
    1,
    0,
    [
      [0.5, 0.09, 0.074, 0, 0.62],
      [0.535, 0.074, 0.066, 0.004, 0.68],
      [0.575, 0.066, 0.062, 0.008, 0.62],
      [0.62, 0.064, 0.064, 0.011, 0.66],
      [0.662, 0.062, 0.066, 0.009, 0.7],
    ],
    14,
  );
  loft(
    2,
    face,
    [
      [-0.117, 0.024, 0.029, 0.066, 0.6],
      [-0.109, 0.046, 0.045, 0.05, 0.8],
      [-0.095, 0.058, 0.065, 0.029],
      [-0.078, 0.067, 0.081, 0.013],
      [-0.056, 0.07, 0.09, 0.006],
      [-0.032, 0.076, 0.098, 0.001],
      [-0.018, 0.078, 0.1, 0],
      [-0.004, 0.079, 0.101, -0.001],
      [0.012, 0.078, 0.101, -0.003],
      [0.027, 0.078, 0.104, -0.003],
      [0.048, 0.08, 0.102, -0.005],
      [0.071, 0.077, 0.097, -0.007],
      [0.093, 0.065, 0.082, -0.008],
      [0.111, 0.047, 0.059, -0.009],
      [0.122, 0.019, 0.026, -0.009],
    ],
    36,
  );
  loft(
    15,
    1,
    [
      [0.003, 0.073, 0.093, -0.006, 0.62],
      [0.03, 0.082, 0.105, -0.004],
      [0.048, 0.085, 0.108, -0.004],
      [0.066, 0.084, 0.104, -0.006],
      [0.086, 0.081, 0.099, -0.008],
      [0.11, 0.07, 0.088, -0.006],
      [0.13, 0.048, 0.058],
      [0.136, 0.018, 0.026],
    ],
    36,
  );
  // Shorts: a seat from the waistband to the crotch, then two loose legs
  // whose tops stay with the pelvis when a thigh swings through.
  loft(
    0,
    4,
    [
      [-0.104, 0.05, 0.04, -0.008, 0.5],
      [-0.086, 0.13, 0.064, -0.01, 0.6],
      [-0.062, 0.178, 0.104, -0.012, 0.72],
      [-0.032, 0.172, 0.113, -0.01],
      [0.0, 0.155, 0.1, -0.008],
      [0.024, 0.145, 0.095, -0.005, 0.72],
    ],
    18,
    0,
    0,
    0,
    undefined,
    0.5,
    "y",
    2.5,
  );
  for (const [side, i] of [
    [-1, 3],
    [1, 9],
  ]) {
    oval(2, 0, 0.079 * side, -0.012, 0.003, 0.012, 0.028, 0.017);
    loft(
      i,
      4,
      [
        [-0.262, 0.104, 0.111, 0.007, 0.74],
        [-0.25, 0.106, 0.114, 0.007],
        [-0.19, 0.106, 0.116, 0.002, 1, -0.006 * side],
        [-0.13, 0.107, 0.12, -0.005, 1, -0.014 * side],
        [-0.075, 0.108, 0.121, -0.01, 1, -0.022 * side],
        [-0.03, 0.105, 0.106, -0.004, 1, -0.028 * side],
        [0.012, 0.09, 0.09, -0.004, 0.7, -0.03 * side],
        [0.04, 0.066, 0.066, -0.004, 0.6, -0.026 * side],
      ],
      14,
      0,
      0,
      0,
      [0, 0.0, -0.17],
      0.6,
    );
    loft(
      i,
      2,
      [
        [-0.265, 0.105, 0.112, 0.007],
        [-0.251, 0.108, 0.116, 0.007],
      ],
      14,
    );
    // Quads over the knee, then the shin takes over below it.
    loft(
      i,
      0,
      [
        [-0.54, 0.05, 0.056],
        [-0.5, 0.054, 0.06],
        [-0.465, 0.058, 0.064, 0.004],
        [-0.43, 0.061, 0.068, 0.008],
        [-0.39, 0.067, 0.073, 0.004],
        [-0.34, 0.077, 0.082, 0, 0.96],
        [-0.29, 0.085, 0.09, 0, 0.9],
        [-0.245, 0.089, 0.095, 0, 0.7],
        [-0.19, 0.093, 0.101, 0, 0.5],
      ],
      14,
      0,
      0,
      0,
      [i + 1, -0.483, -0.389],
    );
    // Socks over shin pads and a full calf.
    loft(
      i + 1,
      2,
      [
        [-0.462, 0.037, 0.041],
        [-0.43, 0.04, 0.045],
        [-0.4, 0.039, 0.045, -0.002],
        [-0.36, 0.041, 0.047, -0.002],
        [-0.3, 0.045, 0.053, -0.004],
        [-0.24, 0.054, 0.064, -0.009],
        [-0.18, 0.06, 0.071, -0.011],
        [-0.13, 0.061, 0.072, -0.01],
        [-0.095, 0.058, 0.066, -0.004, 0.86],
        [-0.07, 0.057, 0.064],
      ],
      12,
    );
    loft(
      i + 1,
      3,
      [
        [-0.105, 0.0595, 0.0685, -0.004],
        [-0.085, 0.0595, 0.0675, -0.002],
        [-0.072, 0.058, 0.065],
      ],
      12,
    );
    // A low boot lofted heel to toe: flat sole, raised heel counter, a
    // sloping instep and a rounded toe.
    loft(
      i + 2,
      5,
      [
        [-0.052, 0.022, 0.03, -0.042, 0.7],
        [-0.045, 0.036, 0.047, -0.033],
        [-0.028, 0.043, 0.058, -0.025],
        [0, 0.0455, 0.06, -0.022],
        [0.04, 0.047, 0.054, -0.028],
        [0.08, 0.049, 0.045, -0.037],
        [0.12, 0.051, 0.037, -0.045],
        [0.155, 0.048, 0.031, -0.05],
        [0.18, 0.04, 0.027, -0.054],
        [0.196, 0.027, 0.022, -0.057, 0.8],
        [0.203, 0.012, 0.013, -0.062],
      ],
      14,
      0,
      0,
      0,
      undefined,
      0,
      "z",
      2.7,
    );
    loft(
      i + 2,
      7,
      [
        [-0.051, 0.029, 0.006, -0.08],
        [-0.04, 0.04, 0.007, -0.081],
        [0, 0.047, 0.007, -0.081],
        [0.08, 0.052, 0.007, -0.082],
        [0.125, 0.054, 0.007, -0.082],
        [0.17, 0.047, 0.007, -0.081],
        [0.195, 0.031, 0.007, -0.08],
        [0.206, 0.012, 0.006, -0.079],
      ],
      12,
      0,
      0,
      0,
      undefined,
      0,
      "z",
      3.2,
    );
    for (const sign of [-1, 1])
      for (const z of [-0.026, 0.105, 0.152])
        loft(
          i + 2,
          6,
          [
            [-0.096, 0.008, 0.009],
            [-0.084, 0.011, 0.011],
          ],
          5,
          0.026 * sign,
          0,
          z,
        );
    const arm = i + 3;
    // A shoulder cap that sits under the slope of the shirt, a straight
    // sleeve with a little flare at the hem, then a band of trim.
    loft(
      arm,
      2,
      [
        [0.007, 0.024, 0.028, 0, 0.9],
        [0.001, 0.043, 0.048],
        [-0.011, 0.055, 0.06],
        [-0.03, 0.061, 0.065],
        [-0.045, 0.062, 0.066],
        [-0.085, 0.061, 0.064],
        [-0.125, 0.0605, 0.063],
        [-0.158, 0.063, 0.065, 0, 0.88],
        [-0.172, 0.064, 0.066, 0, 0.8],
      ],
      14,
      0,
      0,
      0,
      undefined,
      0.5,
    );
    loft(
      arm,
      3,
      [
        [-0.162, 0.0635, 0.0655],
        [-0.176, 0.0645, 0.0665],
      ],
      14,
    );
    loft(
      arm,
      8,
      [
        [-0.56, 0.026, 0.028],
        [-0.52, 0.029, 0.032],
        [-0.46, 0.039, 0.042],
        [-0.4, 0.047, 0.05],
        [-0.355, 0.047, 0.05],
        [-0.315, 0.041, 0.047, -0.003],
        [-0.28, 0.043, 0.047],
        [-0.23, 0.053, 0.056, 0.002],
        [-0.19, 0.058, 0.061],
        [-0.15, 0.057, 0.06, 0, 0.76],
        [-0.09, 0.053, 0.056],
      ],
      12,
      0,
      0,
      0,
      [arm + 1, -0.34, -0.267],
    );
    // A relaxed hand: broad palm, the fingers drawn together and a thumb.
    const hand = arm + 2;
    loft(
      hand,
      9,
      [
        [0.006, 0.02, 0.028, 0.002, 0.8],
        [-0.02, 0.022, 0.036, 0.004],
        [-0.05, 0.022, 0.044, 0.006],
        [-0.078, 0.021, 0.045, 0.004],
        [-0.105, 0.0175, 0.041, 0, 1, -0.003 * side],
        [-0.13, 0.0145, 0.035, -0.004, 1, -0.009 * side],
        [-0.148, 0.01, 0.025, -0.008, 0.9, -0.016 * side],
        [-0.156, 0.004, 0.012, -0.01, 0.85, -0.02 * side],
      ],
      10,
    );
    oval(hand, 9, -0.018 * side, -0.056, 0.04, 0.0135, 0.032, 0.0145);
    for (let j = 0; j < 4; j++) oval(hand, 9, -0.004 * side, -0.118 + 0.005 * Math.abs(j - 1.5), -0.027 + j * 0.018, 0.0135, 0.038, 0.0115);
  }
  oval(22, 1, 0, 0, -0.014, 0.042, 0.043, 0.045);
  // All positions and deltas are local metres. Half precision keeps
  // sub-millimetre resolution on a human-sized mesh.
  const half = (values: number[], width: number) => new T.Float16BufferAttribute(values.map(T.DataUtils.toHalfFloat), width);
  const geo = new T.BufferGeometry();
  geo.morphTargetsRelative = true;
  geo.morphAttributes.position = Object.entries(targets).map(([name, delta]) => {
    const attribute = half(delta, 3);
    attribute.name = name;
    return attribute;
  });
  geo.setAttribute("position", half(pos, 3));
  geo.setAttribute(
    "uv",
    new T.Uint16BufferAttribute(
      uv.map((v) => Math.round(v * 65535)),
      2,
      true,
    ),
  );
  geo.setAttribute("color", half(colours, 3));
  geo.setAttribute("region", new T.Uint8BufferAttribute(regions, 4, true));
  geo.setAttribute("skinIndex", new T.Uint8BufferAttribute(joints, 4));
  geo.setAttribute(
    "skinWeight",
    new T.Uint8BufferAttribute(
      weights.map((v, i) => (i % 4 === 1 ? 255 - Math.round(weights[i - 1] * 255) : Math.round(v * 255))),
      4,
      true,
    ),
  );
  geo.setIndex(index);
  geo.computeVertexNormals();
  const normals = geo.attributes.normal.array;
  geo.setAttribute(
    "normal",
    new T.Int8BufferAttribute(
      Array.from(normals, (v) => Math.round(127 * v)),
      3,
      true,
    ),
  );
  return geo;
}
