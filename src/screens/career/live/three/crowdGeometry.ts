import * as T from "three";
import { bone, otherSide } from "./crowdRig";

// UVs for the front of the head in crowd.webp. Pixels from the top left,
// followed by a skin swatch for the ears, neck and hands.
export const portraits = [
  [55, 38, 77, 89, 0xe1b297], [260, 45, 80, 86, 0xcd9274], [439, 39, 78, 92, 0xe2b596],
  [633, 32, 72, 91, 0xbe9079], [826, 24, 75, 101, 0x8f6046], [1009, 37, 83, 91, 0xd6a58a],
  [1208, 38, 88, 89, 0xe7b393], [1389, 40, 84, 84, 0xc39678], [46, 371, 83, 94, 0x9c694d],
  [265, 379, 74, 94, 0xd29d86], [435, 375, 86, 89, 0xe6b899], [630, 374, 77, 100, 0xc89981],
  [830, 373, 72, 93, 0xe2b49c], [1013, 378, 78, 87, 0x80553e], [1208, 385, 78, 75, 0xe2b49b],
  [1412, 402, 74, 89, 0xd6a286], [52, 716, 84, 98, 0xd8a989], [245, 717, 81, 91, 0xaf8061],
  [460, 719, 83, 91, 0xd6ab91], [628, 717, 85, 92, 0xe4c2a7], [814, 716, 77, 88, 0xd2a589],
  [1007, 714, 81, 90, 0xcf9780], [1193, 713, 86, 90, 0x805138], [1397, 713, 81, 96, 0xcb977a],
] as const;

// Replace the permanently shouting faces with the optional MakeHuman
// portraits. The same column also supplies that fan's animated expression.
export const expressions = new Map([
  [0, [0, 72, 49, 68, 0xd89f7c]], [1, [1, 57, 56, 78, 0x855338]],
  [2, [2, 83, 49, 62, 0xefbb99]], [4, [3, 62, 52, 75, 0xe1ae8d]],
  [9, [4, 66, 52, 72, 0xc59878]], [11, [5, 66, 56, 74, 0x904e35]],
  [12, [6, 78, 53, 68, 0xd7a686]], [15, [7, 53, 54, 76, 0x895136]],
  [18, [9, 57, 53, 78, 0xe9b395]], [21, [10, 70, 55, 72, 0xe0ad90]],
  [23, [11, 62, 54, 73, 0xd8a482]],
]);

const surface = { shirt: 0, face: 1, skin: 2, sleeve: 3, cuff: 4, jeans: 5, shoe: 6, collar: 7, scarf: 8, hair: 9, palm: 10, forearm: 11 };

/** Two meshes share the same joints, lengths, outfit and portrait. At a
 * distance, thin strips between joints take the place of rounded sleeves. */
export function spectatorGeometry(detailed = true) {
  const positions: number[] = [], tags: number[] = [], uv: number[] = [], indices: number[] = [];
  function dot(joint: number, fabric: number, x: number, y: number, z: number, u: number, v: number) {
    positions.push(x, y, z);
    tags.push(joint, fabric);
    uv.push(u, v);
  }

  // Rings of a tailored cross section. A negative fabric number encodes
  // a camera-facing strip around the bone for distant spectators.
  type Ring = [height: number, width: number, depth: number, forward?: number, across?: number];
  function tube(joint: number, fabric: number, sides: number, rings: Ring[]) {
    const ribbon = !detailed && joint >= bone.upper;
    if (ribbon) sides = 2;
    for (let r = 0; r < rings.length; r++) {
      const base = positions.length / 3;
      const [y, w, d, forward = 0, across = 0] = rings[r];
      const v = (y - rings[0][0]) / (rings[rings.length - 1][0] - rings[0][0]);
      for (let j = 0; j < sides; j++) {
        const angle = (j + 0.5) * 2 * Math.PI / sides;
        const u = Math.sin(angle);
        dot(joint, ribbon ? -fabric : fabric, across + w * u, y, forward + d * Math.cos(angle), 0.5 + u * 0.5, v);
        const a = base + j, b = base + (j + 1) % sides;
        if (r && (!ribbon || j === 1)) indices.push(a - sides, b - sides, a, a, b - sides, b);
        if (!ribbon && j > 0 && j < sides - 1) {
          if (r === 0) indices.push(base, b, a);
          if (r === rings.length - 1) indices.push(base, a, b);
        }
      }
    }
  }

  tube(bone.body, surface.shirt, detailed ? 12 : 4, detailed ? [
    [-0.035, 0.186, 0.121], [0.008, 0.198, 0.132], [0.07, 0.187, 0.129],
    [0.155, 0.192, 0.133, 0.006], [0.245, 0.181, 0.128], [0.374, 0.205, 0.143],
    [0.455, 0.215, 0.123], [0.505, 0.201, 0.105], [0.547, 0.114, 0.093], [0.554, 0.078, 0.076],
  ] : [[-0.04, 0.259, 0.153], [0.442, 0.28, 0.167], [0.555, 0.175, 0.103]]);
  if (detailed) {
    tube(bone.body, surface.skin, 8, [[0.517, 0.078, 0.078], [0.66, 0.065, 0.069, 0.03]]);
    tube(bone.body, surface.collar, 10, [[0.511, 0.116, 0.104], [0.553, 0.11, 0.093], [0.571, 0.087, 0.09]]);
    tube(bone.body, surface.scarf, 10, [[0.485, 0.14, 0.13], [0.541, 0.148, 0.145], [0.605, 0.119, 0.112]]);
    for (const side of [-1, 1]) {
      tube(bone.body, surface.scarf, 5, [
        [0.128 + 0.051 * side, 0.052, 0.015, 0.162, side * 0.094],
        [0.21 + 0.035 * side, 0.055, 0.014, 0.145, side * 0.083],
        [0.36, 0.056, 0.014, 0.154, side * 0.075], [0.515, 0.051, 0.024, 0.116, side * 0.065],
      ]);
    }
  } else {
    tube(bone.body, surface.skin, 3, [[0.508, 0.087, 0.071], [0.653, 0.083, 0.081, 0.022]]);
  }

  // Wrap the portrait around the skull, with depth at the cheeks, nose
  // and chin. The alpha channel keeps hairlines, hats and ears intact.
  const profile: Ring[] = detailed ? [
    [-0.005, 0.03, 0.037, 0.046], [0.026, 0.065, 0.076, 0.023], [0.066, 0.079, 0.094, 0.012],
    [0.098, 0.089, 0.099, 0.006], [0.136, 0.094, 0.099, 0.002], [0.176, 0.094, 0.102, -0.002],
    [0.21, 0.081, 0.087, -0.004], [0.237, 0.053, 0.058, -0.005], [0.246, 0.001, 0.001],
  ] : [[-0.01, 0.067, 0.042, 0.048], [0.144, 0.099, 0.068, 0.033], [0.248, 0.068, 0.039, 0.019]];
  for (let face = 0; face < (detailed ? 2 : 1); face++) {
    const columns = detailed ? (face ? 6 : 10) : 2;
    for (let r = 0; r < profile.length; r++) {
      const [height, w, d, forward = 0] = profile[r];
      for (let c = 0; c <= columns; c++) {
        const a = Math.PI * (c / columns - 0.5 + face);
        const x = w * Math.sin(a);
        const nose = !face && c === columns / 2 && r === 3 ? 0.021 : 0;
        const i = positions.length / 3;
        dot(bone.head, face ? surface.hair : surface.face, x, height, forward + d * Math.cos(a) + nose,
          0.5 + x / 0.203, (height + 0.01) / 0.26);
        if (c && r) indices.push(i - columns - 2, i - columns - 1, i, i - columns - 2, i, i - 1);
      }
    }
  }

  for (const side of [-1, 1]) {
    const offset = side < 0 ? 0 : otherSide;
    tube(bone.upper + offset, surface.sleeve, 7, detailed ? [
      [-0.057, 0.034, 0.038], [-0.018, 0.077, 0.076], [0.042, 0.084, 0.085],
      [0.152, 0.073, 0.071], [0.262, 0.065, 0.065], [0.32, 0.054, 0.049],
    ] : [[-0.035, 0.075, 0], [0.326, 0.059, 0]]);
    tube(bone.lower + offset, surface.forearm, 7, detailed ? [
      [-0.045, 0.037, 0.035], [0.01, 0.066, 0.066], [0.105, 0.061, 0.062], [0.247, 0.042, 0.045],
    ] : [[-0.02, 0.061, 0], [0.265, 0.035, 0]]);
    if (detailed) {
      tube(bone.lower + offset, surface.cuff, 7, [[0.217, 0.049, 0.049], [0.265, 0.039, 0.043]]);
      tube(bone.hand + offset, surface.palm, 5, [[0.006, 0.022, 0.019, 0.019], [0.047, 0.019, 0.019, 0.049], [0.077, 0.01, 0.01, 0.05, -side * 0.013]]);
      for (let finger = 0; finger < 4; finger++) {
        const base = 0.032 - 0.021 * finger, tip = [0.144, 0.15, 0.14, 0.121][finger];
        tube(bone.hand + offset, surface.palm, 5, [
          [0.065, 0.016, 0.014, base], [tip - 0.016, 0.012, 0.011, base, -side * 0.009],
          [tip, 0.007, 0.006, base, -side * 0.015],
        ]);
      }
    }
    tube(bone.hand + offset, surface.palm, 7, detailed ? [
      [-0.018, 0.031, 0.032], [0.034, 0.032, 0.045], [0.079, 0.024, 0.044], [0.091, 0.013, 0.036],
    ] : [[-0.01, 0.043, 0], [0.121, 0.035, 0]]);
    tube(bone.thigh + offset, surface.jeans, 7, detailed ? [
      [-0.061, 0.089, 0.091], [0.074, 0.097, 0.108], [0.335, 0.075, 0.077], [0.444, 0.071, 0.071],
    ] : [[-0.04, 0.109, 0], [0.427, 0.078, 0]]);
    tube(bone.shin + offset, surface.jeans, 6, detailed ? [
      [-0.041, 0.067, 0.068], [0.114, 0.077, 0.077], [0.392, 0.057, 0.055],
    ] : [[-0.026, 0.079, 0], [0.41, 0.06, 0]]);
    if (detailed) tube(bone.boot + offset, surface.shoe, 7, [
      [-0.067, 0.068, 0.137, 0.055], [-0.019, 0.068, 0.137, 0.055], [0.056, 0.059, 0.077, 0.009],
    ]);
  }

  const geo = new T.BufferGeometry();
  geo.setAttribute("position", new T.Float32BufferAttribute(positions, 3));
  geo.setAttribute("part", new T.Int8BufferAttribute(tags, 2));
  geo.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}
