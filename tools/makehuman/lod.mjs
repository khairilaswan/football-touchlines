// Detail levels for the athlete: simplifies each part's index list with
// meshoptimizer so every level shares one vertex buffer (and its morphs).
//
//   node lod.mjs <dir with node_modules/meshoptimizer> <in.json> <out.json>
//
// in.json: [{name, positions: [x,y,z...], indices: [...], ratios: [1, .5, ...], lock}]
// out.json: per part, one index list per ratio (empty for ratio 0).
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

const [modules, input, output] = process.argv.slice(2);
const require = createRequire(join(modules, "package.json"));
const { MeshoptSimplifier } = require("meshoptimizer");
await MeshoptSimplifier.ready;

const parts = JSON.parse(readFileSync(input, "utf8"));
const out = parts.map((part) => {
  const positions = new Float32Array(part.positions);
  const indices = new Uint32Array(part.indices);
  return part.ratios.map((ratio) => {
    if (ratio >= 1) return Array.from(indices);
    if (ratio <= 0) return [];
    const target = Math.max(3, Math.floor((indices.length * ratio) / 3) * 3);
    const flags = part.lock ? ["LockBorder"] : [];
    const [result] = MeshoptSimplifier.simplify(indices, positions, 3, target, 0.05, flags);
    return Array.from(result);
  });
});
writeFileSync(output, JSON.stringify(out));
