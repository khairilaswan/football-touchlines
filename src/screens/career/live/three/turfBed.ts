import { MathUtils } from "three";
import { randomStream } from "./surfaces";

const { clamp, lerp, smoothstep } = MathUtils;

// Lay the outside three passes of the mower along the six-yard and
// eighteen-yard lines. Split the remaining distance evenly at halfway.
export function mowingDirection(x: number, length: number) {
  const edge = Math.min(x, length - x);
  if (edge < 0) return 0;
  const lane = edge < 16.5 ? edge / 5.5 : 3 + (edge - 16.5) * 12 / (length - 33);
  const sign = Math.min(8, Math.floor(lane)) % 2 ? -1 : 1;
  return (x < length / 2 ? sign : -sign) * (1 - 0.12 * Math.abs(Math.sin(2 * Math.PI * lane)));
}

// Smooth variation on a seeded grid in metres, independent of texture
// resolution, camera and playback time. Sample only when preparing the pitch.
function variation() {
  const random = randomStream(4685);
  const grid = Float32Array.from({ length: 256 * 256 }, () => random());
  const at = (x: number, z: number) => grid[(x & 255) + ((z & 255) << 8)];
  return (x: number, z: number) => {
    const i = Math.floor(x), j = Math.floor(z);
    const u = smoothstep(x - i, 0, 1), v = smoothstep(z - j, 0, 1);
    return lerp(lerp(at(i, j), at(i + 1, j), u), lerp(at(i, j + 1), at(i + 1, j + 1), u), v);
  };
}

export function turfBed(L: number, W: number, weather: string, condition: number, surface?: string) {
  const synthetic = surface === "artificial", hybrid = surface === "hybrid";
  const snow = weather === "snow", wet = weather === "rain";
  const damage = (1 - clamp(condition, 0, 100) / 100) * (synthetic ? 0 : hybrid ? 0.56 : 1);
  const noise = variation();
  const height = snow ? 0 : synthetic ? 0.57 : (wet ? 0.82 : 1) * (hybrid ? 0.94 : 1);
  const colour = snow ? "#d1dbd0" : synthetic ? "#36734a" : weather === "hot" ? "#687d36"
    : wet ? "#3d6730" : hybrid ? "#416f34" : "#497333";

  // Short stud marks and torn clumps, painted before the chalk. Concentrate
  // them in the six-yard areas without stamping the same patch at both ends.
  function divots(g: CanvasRenderingContext2D) {
    if (damage === 0 || snow) return;
    const random = randomStream(1749);
    g.save();
    for (let i = 0; i < 3400 * damage; i++) {
      const box = i % 3 === 0;
      const end = random() < 0.5 ? 0 : L;
      const x = box ? end + (end ? -1 : 1) * (0.15 + random() ** 2 * 6) : random() * L;
      const z = box ? W / 2 + (random() - random()) * 9 : random() * W;
      const angle = random() * Math.PI, length = 0.025 + random() ** 2 * 0.14;
      g.globalAlpha = (0.15 + random() * 0.52) * (box ? 1 : 0.76);
      for (let k = 0; k < 3; k++) {
        g.fillStyle = k === 0 ? "#917039" : wet ? "#261f11" : "#47331e";
        g.beginPath();
        g.ellipse(x + random() * 0.06, z + random() * 0.05, length * (1 - 0.3 * k), 0.014 + random() * 0.032, angle, 0, 2 * Math.PI);
        g.fill();
      }
    }
    g.restore();
  }

  // Store the permanent bed alongside the dynamic traffic in a single
  // filtered texture. G is bare soil, B is water and A is signed blade lean.
  function paint(data: Uint8Array, width: number, rows: number) {
    for (let i = 0; i < width; i++) {
      const x = (i + 0.5) * (L + 16) / width - 8;
      const end = Math.min(x, L - x);
      const cut = synthetic || snow ? 0 : mowingDirection(x, L);
      for (let j = 0; j < rows; j++) {
        const z = (1 - (j + 0.5) / rows) * (W + 16) - 8;
        const across = z - W / 2;
        const inside = smoothstep(Math.min(end, z, W - z), -0.7, 0.25);
        const broad = noise(x * 0.22, z * 0.27);
        const tuft = noise(2.3 * x + 13, 2.3 * z);
        const patch = broad * 0.36 + noise(x * 0.75, z * 0.81) * 0.34 + tuft * 0.30;
        // Keepers turn in front of goal. The spots, centre and touchlines
        // receive distinct narrower patterns of wear.
        const goal = Math.exp(-(((end - 1.25) / 2.7) ** 2 + (across / 4.6) ** 2));
        const spot = Math.exp(-(((end - 11) / 0.94) ** 2 + (across / 0.84) ** 2));
        const centre = Math.exp(-(((x - L / 2) / 3.9) ** 2 + (across / 3) ** 2));
        const touch = Math.exp(-((Math.min(z, W - z) / 1.2) ** 2));
        const stress = 1.18 * goal + 0.94 * spot + 0.62 * centre + 0.24 * touch;
        const wear = damage * inside * (0.18 + stress) * (0.32 + 1.6 * smoothstep(patch, 0.32, 0.77));
        const pool = wet ? smoothstep(patch + 0.12 * wear, synthetic ? 0.64 : 0.53, 0.84) : 0;
        const k = 4 * (i + j * width);
        data[k + 1] = Math.round(255 * Math.min(1, wear));
        data[k + 2] = Math.round(255 * pool);
        // The last cut leaves a stronger impression than the cross cut.
        const cross = synthetic || snow ? 0 : Math.floor(12 * z / W) % 2 ? -1 : 1;
        data[k + 3] = Math.round(128 + 127 * (0.74 * cut + 0.26 * cross) * inside * (0.86 + 0.14 * broad));
      }
    }
  }
  return { colour, height, paint, divots };
}

export type TurfBed = ReturnType<typeof turfBed>;
