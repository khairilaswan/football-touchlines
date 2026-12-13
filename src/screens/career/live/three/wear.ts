import * as T from "three";
import type { MatchFrame } from "../matchFrame";
import { periodIndexAt } from "../../../../talk/filmHelpers";

// Traffic depends on the match clock. Seeking backwards rebuilds the
// visible prefix and respects the original orientation of each half.
export function trafficMap(L: number, W: number) {
  const w = 192,
    h = 128,
    pixels = new Uint8Array(w * h);
  const map = new T.DataTexture(pixels, w, h, T.RedFormat);
  map.minFilter = map.magFilter = T.LinearFilter;
  map.needsUpdate = true;
  let next = 0;
  function advance(f: Pick<MatchFrame, "at" | "periods" | "fps" | "f0">) {
    const step = Math.max(1, Math.round(f.fps * 3));
    if (f.f0 < next - step) {
      pixels.fill(0);
      next = 0;
    }
    if (next > f.f0) return;
    for (; next <= f.f0; next += step) {
      const swap = periodIndexAt(f.periods, next) % 2 === 1;
      for (let k = 3; k < 47; k += 2) {
        const x = f.at(next, k) * 0.1,
          z = f.at(next, k + 1) * 0.1;
        if (x < 0 || x > L || z < 0 || z > W) continue;
        const u = Math.floor((((swap ? L - x : x) + 8) * w) / (L + 16));
        const v = Math.floor((((swap ? z : W - z) + 8) * h) / (W + 16));
        for (let j = -1; j <= 1; j++)
          for (let i = -1; i <= 1; i++) {
            const idx = u + i + (v + j) * w;
            pixels[idx] = Math.min(255, pixels[idx] + (i === 0 && j === 0 ? 11 : i * j === 0 ? 5 : 2));
          }
      }
    }
    map.needsUpdate = true;
  }
  return { map, advance };
}

// Reconstruct particles from match time so pausing never spawns more spray.
export function groundSpray(scene: T.Scene, wet: boolean, snow: boolean, enabled: boolean) {
  if (!enabled) return () => {};
  const geo = new T.BufferGeometry();
  const coords = new T.BufferAttribute(new Float32Array(44 * 6 * 3), 3).setUsage(T.DynamicDrawUsage);
  geo.setAttribute("position", coords);
  const dust = new T.Points(
    geo,
    new T.PointsMaterial({
      color: snow ? 0xf0f5ff : wet ? 0xccefff : 0x59422b,
      size: wet ? 0.028 : 0.038,
      transparent: true,
      opacity: wet ? 0.58 : 0.85,
      depthWrite: false,
    }),
  );
  dust.frustumCulled = false;
  scene.add(dust);
  const foot = new T.Vector3();
  return (f: MatchFrame, boots: T.Bone[]) => {
    let n = 0;
    for (let i = 0; i < 44; i++) {
      const player = f.coords[i >> 1];
      if (!player || player.speed < (wet ? 2.4 : 5.6)) continue;
      foot.set(0, -0.078, 0.055);
      boots[i].localToWorld(foot);
      if (foot.y > 0.09) continue;
      for (let j = 0; j < (wet ? 6 : 3); j++) {
        const t = (f.viewFrame / f.fps + 0.031 * j + i * 0.1) % 0.24,
          a = i * 3.1 + j * 2.4;
        coords.setXYZ(
          n++,
          foot.x + t * (Math.sin(a) - 0.18 * player.vx),
          0.016 + t * (1.25 + 0.11 * j - 4.905 * t),
          foot.z + t * (Math.cos(a) - 0.18 * player.vy),
        );
      }
    }
    dust.visible = n > 0;
    geo.setDrawRange(0, n);
    coords.needsUpdate = true;
  };
}
