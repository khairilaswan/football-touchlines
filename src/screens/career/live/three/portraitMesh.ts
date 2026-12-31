import * as T from "three";

type Attributes = Record<string, T.BufferAttribute>;

// The closest level rounds the face and eyeballs with shared edge midpoints.
// Only rigid skull edges qualify. This leaves the neck weights untouched,
// and triangles across the boundary split along the same edges.
export function portraitMesh(attributes: Attributes, morphs: T.BufferAttribute[], body: number[], faceCount: number) {
  const { position: p, normal, face, part, skinWeight, skinIndex } = attributes;
  const n = p.count;
  const edges = new Map<number, number>();
  const pairs: [number, number][] = [];
  const rows: [number, number][] = [];
  const refined: number[] = [];
  function eligible(i: number) {
    return (part.getX(i) === 0 || part.getX(i) === 5) && skinIndex.getX(i) === 2 && skinWeight.getX(i) === 1 &&
      p.getY(i) > .558 && p.getZ(i) > .045;
  }
  function edge(i: number, j: number) {
    if (!eligible(i) || !eligible(j)) return -1;
    const key = Math.min(i, j) * n + Math.max(i, j);
    const known = edges.get(key);
    if (known !== undefined) return known;
    const index = n + pairs.length;
    edges.set(key, index);
    pairs.push([i, j]);
    return index;
  }
  // Rotate a partially refined triangle so the split edge comes first.
  // All children retain their parent's winding.
  function split(a: number, b: number, c: number, ab: number, bc: number, ca: number) {
    if (ab < 0 && bc < 0 && ca < 0) refined.push(a, b, c);
    else if (ab >= 0 && bc >= 0 && ca >= 0) refined.push(a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca);
    else if (ab >= 0 && bc < 0 && ca < 0) refined.push(a, ab, c, ab, b, c);
    else split(b, c, a, bc, ca, ab);
  }
  for (let i = 0; i < body.length; i += 3) {
    const a = body[i], b = body[i + 1], c = body[i + 2];
    split(a, b, c, edge(a, b), edge(b, c), edge(c, a));
  }
  const firstBeard = pairs.length;
  const faceRows = pairs.map(([a, b]) => {
    const x = face.getX(a), y = face.getX(b);
    return x === y ? x : faceCount + rows.push([x, y]);
  });
  // Each taper is rooted at a real vertex and inherits its expression,
  // normal and morphs. Reuse its table row, including for inserted vertices.
  for (let i = 0; i < n + firstBeard; i++) {
    const pair: [number, number] = i < n ? [i, i] : pairs[i - n];
    const [a, b] = pair;
    if (part.getX(a) !== 0 || p.getY(a) < .551 || p.getY(a) > .65 || p.getZ(a) < .052) continue;
    if (attributes.detail.getZ(a) + attributes.detail.getZ(b) < .1 && p.getZ(a) < .144) continue;
    const row = i < n ? face.getX(i) : faceRows[i - n];
    const start = n + pairs.length;
    refined.push(start, start + 1, start + 2);
    pairs.push(pair, pair, pair);
    faceRows.push(row, row, row);
  }
  function extend(src: T.BufferAttribute) {
    const { array, itemSize: size, normalized } = src;
    const ArrayType = array.constructor as T.TypedArrayConstructor;
    const data = new ArrayType((n + pairs.length) * size);
    data.set(array);
    const dst = new T.BufferAttribute(data, size, normalized);
    dst.name = src.name;
    for (let j = 0; j < pairs.length; j++) {
      const [a, b] = pairs[j];
      if (src === part && j >= firstBeard) {
        dst.setX(n + j, 18);
        continue;
      }
      if (src === attributes.uv && j >= firstBeard) {
        // The two sides of the root and one tip. No additional attribute.
        const k = j - firstBeard;
        dst.setXY(n + j, k % 3, (Math.floor(k / 3) * .618034) % 1);
        continue;
      }
      if (src === face) {
        dst.setX(n + j, faceRows[j]);
        continue;
      }
      for (let k = 0; k < size; k++) {
        const va = array[a * size + k], vb = array[b * size + k];
        const avg = (va + vb) * .5;
        data[(n + j) * size + k] = array instanceof Float32Array ? avg : Math.round(avg);
      }
    }
    return dst;
  }
  // Allocate the larger geometry only if a close camera actually needs it.
  function build() {
    const out: Attributes = {};
    for (const [key, attr] of Object.entries(attributes)) out[key] = extend(attr);
    const a = new T.Vector3(), b = new T.Vector3(), na = new T.Vector3(), nb = new T.Vector3();
    for (let j = 0; j < pairs.length; j++) {
      const [i, k] = pairs[j];
      a.fromBufferAttribute(p, i);
      b.fromBufferAttribute(p, k);
      na.fromBufferAttribute(normal, i);
      nb.fromBufferAttribute(normal, k);
      // Midpoint of the cubic interpolant with endpoint tangent planes.
      // Limit the offset at hard creases around the nostrils and lips.
      const chord = b.sub(a);
      const h = T.MathUtils.clamp((chord.dot(nb) - chord.dot(na)) / 8, -.00038, .00038);
      na.add(nb).normalize();
      a.addScaledVector(chord, .5).addScaledVector(na, h);
      out.position.setXYZ(n + j, a.x, a.y, a.z);
      out.normal.setXYZ(n + j, na.x, na.y, na.z);
    }
    return { attributes: out, morphs: morphs.map(extend), body: refined };
  }
  return { rows, build };
}
