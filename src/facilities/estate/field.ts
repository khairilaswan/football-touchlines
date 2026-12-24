// The country around the estate, cut into fields. The shader of the land draws
// them with the same arithmetic (`farmland` in materials.ts).

/** Distance from the middle of the estate where the fields begin, and the mean width of one. */
export const farm = { start: 370, size: 135 };

function speck(x: number, y: number) {
  const fract = (v: number) => v - Math.floor(v);
  let a = fract(x * 0.1031),
    b = fract(y * 0.1031),
    c = a;
  const d = a * (b + 33.33) + b * (c + 33.33) + c * (a + 33.33);
  a += d;
  b += d;
  c += d;
  return fract((a + b) * c);
}

/** Metres from a place to the hedge of its field, and whether a wood grows there instead of a crop. */
export function fieldAt(x: number, z: number) {
  const qx = x / farm.size,
    qz = z / farm.size,
    found: { x: number; z: number; d: number; i: number; j: number }[] = [];
  for (let j = Math.floor(qz) - 1; j <= Math.floor(qz) + 1; j++)
    for (let i = Math.floor(qx) - 1; i <= Math.floor(qx) + 1; i++) {
      const dx = i + 0.12 + 0.76 * speck(i + 3, j + 3) - qx,
        dz = j + 0.12 + 0.76 * speck(j + 17, i + 17) - qz;
      found.push({ x: dx, z: dz, d: dx * dx + dz * dz, i, j });
    }
  const [mine, next] = found.sort((a, b) => a.d - b.d);
  const rim = ((next.d - mine.d) / (2 * Math.max(0.05, Math.hypot(next.x - mine.x, next.z - mine.z)))) * farm.size;
  return { rim, wood: speck(mine.i + 29, mine.j + 29) >= 0.9 };
}
