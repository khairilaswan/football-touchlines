import * as T from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { maps } from "../../screens/career/live/three/art";
import { grassBlades } from "../../screens/career/live/three/blades";
import { goal, turfMaterial } from "../../screens/career/live/three/pitch";
import { randomStream } from "../../screens/career/live/three/surfaces";
import type { Structure } from "./architecture";
import { surfaces } from "./layers";
import type { Palette } from "./materials";

// Pitches with the turf of the match, and blades of grass around the feet of whoever walks.

/** Colour of the open lawn, which lies under everything else. */
export const meadow = 0x566a35;

/** Something that lies on the ground, as a box in the world. */
interface Slab {
  /** From the world into the box, whose sides are at -0.5 and 0.5. */
  inside: T.Matrix4;
  bounds: T.Box3;
  /** Absent where no grass grows. */
  lawn?: { colour: T.Color; wear: number };
}

/** What covers the ground of a site: every box that starts near the ground, and the pitches. */
export function slabs(site: T.Object3D) {
  const found: Slab[] = [],
    unit = new T.Box3(new T.Vector3(-0.5, -0.5, -0.5), new T.Vector3(0.5, 0.5, 0.5)),
    matrix = new T.Matrix4(),
    turf = surfaces.indexOf("lawn");
  site.updateMatrixWorld();
  site.traverse((o) => {
    if (o.userData.turf) {
      const [width, depth] = o.userData.turf as [number, number];
      matrix.copy(o.matrixWorld).multiply(new T.Matrix4().makeScale(width, depth, 0.01));
      found.push({ inside: matrix.clone().invert(), bounds: unit.clone().applyMatrix4(matrix) });
    }
    if (!(o instanceof T.InstancedMesh) || o.userData.reach) return;
    const finish = o.geometry.getAttribute("finish") as T.BufferAttribute | undefined;
    if (!(finish instanceof T.InstancedBufferAttribute)) return;
    for (let i = 0; i < o.count; i++) {
      o.getMatrixAt(i, matrix);
      matrix.premultiply(o.matrixWorld);
      const bounds = unit.clone().applyMatrix4(matrix);
      if (bounds.min.y > 0.5 || bounds.max.y < 0) continue;
      const slab: Slab = { inside: matrix.clone().invert(), bounds };
      if (finish.getX(i) === turf && bounds.max.y < 0.45) {
        slab.lawn = { colour: new T.Color(), wear: Math.max(0, finish.getY(i)) };
        o.getColorAt(i, slab.lawn.colour);
      }
      found.push(slab);
    }
  });
  return found;
}

/** Where grass grows around one place, on a grid: linear colour, and in the last number twice the wear in steps of 1/50 plus the height. -1 has no grass. */
export class LawnMap {
  static readonly size = 128;
  static readonly cell = 0.125;
  readonly data = new Float32Array(LawnMap.size ** 2 * 4);
  readonly corner = new T.Vector2();
  private readonly tops = new Float32Array(LawnMap.size ** 2);
  fill(x: number, z: number, ground: Slab[]) {
    const { size, cell } = LawnMap,
      { data, tops } = this,
      open = new T.Color(meadow),
      at = new T.Vector3();
    const corner = this.corner.set(Math.floor(x / cell) - size / 2, Math.floor(z / cell) - size / 2).multiplyScalar(cell);
    for (let i = 0; i < size * size; i++) data.set([open.r, open.g, open.b, 0], i * 4);
    tops.fill(0);
    for (const { inside, bounds, lawn } of ground) {
      // Leaves of grass lean over the edge of a path, but do not grow on it.
      const from = [bounds.min.x - corner.x, bounds.min.z - corner.y].map((v) => Math.max(0, Math.floor(v / cell))),
        to = [bounds.max.x - corner.x, bounds.max.z - corner.y].map((v) => Math.min(size, Math.ceil(v / cell)));
      for (let j = from[1]; j < to[1]; j++)
        for (let i = from[0]; i < to[0]; i++) {
          const k = j * size + i;
          if (bounds.max.y < tops[k]) continue;
          at.set(corner.x + (i + 0.5) * cell, (bounds.min.y + bounds.max.y) / 2, corner.y + (j + 0.5) * cell).applyMatrix4(inside);
          if (Math.abs(at.x) > 0.5 || Math.abs(at.y) > 0.5 || Math.abs(at.z) > 0.5) continue;
          tops[k] = bounds.max.y;
          if (lawn) data.set([lawn.colour.r, lawn.colour.g, lawn.colour.b, 2 * Math.round(lawn.wear * 50) + bounds.max.y], k * 4);
          else data[k * 4 + 3] = -1;
        }
    }
  }
}

const vertexHead = `
attribute vec4 rootData;
uniform sampler2D lawnMap;
uniform vec3 lawnCorner; // corner, cells per metre
uniform vec2 lawnCentre;
uniform vec2 sway; // time, strength
vec3 rootPlace;
float rootWear;
float dice(vec2 p){
  vec3 q = fract(p.xyx*.1031);
  q += dot(q,q.yzx+33.33);
  return fract((q.x+q.y)*q.z);
}
float slow(vec2 p){
  vec2 i = floor(p), f = fract(p);
  f *= f*(3.-2.*f);
  return mix(mix(dice(i),dice(i+vec2(1.,0.)),f.x),mix(dice(i+vec2(0.,1.)),dice(i+1.),f.x),f.y);
}
`;
const vertexBody = `
// Half of the tufts stand close to the feet, the others farther out. Both fields wrap around as the eye moves.
float field = fract(rootData.w*7.31)<.5 ? 5. : 12.;
vec2 rel = (fract(rootData.xy-lawnCentre/field+.5)-.5)*field, base = lawnCentre+rel;
ivec2 cell = ivec2(floor((base-lawnCorner.xy)*lawnCorner.z));
vec4 lawn = texelFetch(lawnMap,clamp(cell,ivec2(0),ivec2(${LawnMap.size - 1})),0);
float weight = lawn.a<0. ? 0. : 1.-smoothstep(.3,.49,length(rel)/field);
rootWear = floor(max(0.,lawn.a)*.5)*.02;
rootPlace = vec3(base.x,mod(max(0.,lawn.a),2.),base.y);
float lush = slow(base*.8), chance = fract(rootData.w*31.7), tall = weight*(.026+.03*rootData.w)*(.55+lush*.95+rootWear*.8)*(chance>.96 ? 1.7 : 1.);
vec2 lean = mat2(cos(rootData.z),sin(rootData.z),-sin(rootData.z),cos(rootData.z))*position.xz*(.7+.9*lush);
float gust = sin(sway.x*1.3+base.x*.5+base.y*.35)*.6+.4*sin(sway.x*3.7+base.x*1.9+rootData.z);
lean += vec2(.9,.5)*gust*sway.y*tall*position.y*3.;
vec3 transformed = rootPlace+vec3(lean.x,position.y*tall-(weight>0. ? .004 : 1.),lean.y);
// Dark at the root, light at the tip. Together they are as bright as the lawn below.
vec3 blade = lawn.rgb*(.66+position.y*.72)*(.86+.28*chance);
vColor = mix(blade,vec3(.17,.145,.065),step(.93-rootWear*.3,fract(rootData.w*113.3))*.55*position.y);
`;

/** The pitches and lawns of one viewer. */
export function lawns(renderer: T.WebGLRenderer, palette: Palette, count: number, fine: boolean, signal: AbortSignal, changed: () => void) {
  const pixel = (r: number, g: number, b: number) => {
    const texture = new T.DataTexture(Uint8Array.of(r, g, b, 255), 1, 1);
    texture.needsUpdate = true;
    return texture;
  };
  // The mean of the picture, until that is there.
  const picture = { value: pixel(64, 125, 6) as T.Texture },
    clean = pixel(0, 0, 0);
  if (fine)
    maps(renderer, signal, ["turf"]).then(
      ([turf]) => {
        if (signal.aborted) return turf.dispose();
        turf.wrapS = turf.wrapT = T.MirroredRepeatWrapping;
        turf.anisotropy = 8;
        picture.value.dispose();
        picture.value = turf;
        changed();
      },
      (error) => signal.aborted || console.warn("Using plain turf", error),
    );

  const map = new LawnMap(),
    texture = new T.DataTexture(map.data, LawnMap.size, LawnMap.size, T.RGBAFormat, T.FloatType);
  const uniforms = {
    lawnMap: { value: texture },
    lawnCorner: { value: new T.Vector3(0, 0, 1 / LawnMap.cell) },
    lawnCentre: { value: new T.Vector2() },
    sway: { value: new T.Vector2() },
  };
  const blades = count ? tufts() : undefined;
  function tufts() {
    const random = randomStream(977),
      geometry = new T.InstancedBufferGeometry();
    geometry.instanceCount = count;
    geometry.setAttribute(
      "rootData",
      new T.InstancedBufferAttribute(
        Float32Array.from({ length: count * 4 }, (_, i) => random() * (i % 4 === 2 ? 6.283 : 1)),
        4,
      ),
    );
    const points: number[] = [];
    for (let i = 0; i < 5; i++) {
      const a = i * 2.4,
        x = Math.cos(a) * 0.016 * i ** 0.5,
        z = Math.sin(a) * 0.016 * i ** 0.5,
        wide = 0.0019;
      points.push(x - Math.sin(a) * wide, 0, z + Math.cos(a) * wide, x + Math.sin(a) * wide, 0, z - Math.cos(a) * wide);
      points.push(x * 1.6 + Math.cos(a) * 0.012, 1 - i * 0.1, z * 1.6 + Math.sin(a) * 0.012);
    }
    geometry.setAttribute("position", new T.Float32BufferAttribute(points, 3));
    geometry.setAttribute(
      "normal",
      new T.Float32BufferAttribute(
        points.map((_, i) => +(i % 3 === 1)),
        3,
      ),
    );
    geometry.setAttribute("uv", new T.Float32BufferAttribute(new Float32Array((points.length / 3) * 2), 2));
    const mesh = new T.Mesh(geometry, palette.blades(vertexHead, vertexBody, uniforms));
    mesh.frustumCulled = false;
    // Only the camera of the viewer sees this layer: no blade shows in a shadow map or a mirror.
    mesh.layers.set(1);
    return mesh;
  }
  let ground: Slab[] = [],
    pitches: { root: T.Object3D; width: number; depth: number; blow: ReturnType<typeof grassBlades>; net: T.Material }[] = [];
  const spot = new T.Vector3(Infinity),
    focus = new T.Vector3(),
    local = new T.Vector3();

  return {
    /** Add a pitch of `l` by `w` metres to a plot, `paint` being its lines and stripes. */
    pitch(s: Structure, paint: T.Texture, l: number, w: number, surface?: string) {
      const material = () => {
        const turf = turfMaterial(paint, picture, clean, l, w, "clear", surface),
          inner = turf.onBeforeCompile;
        turf.onBeforeCompile = (shader, gl) => {
          inner.call(turf, shader, gl);
          // The match lights its turf with lamps of its own. Under the open sky the same paint looks too cold and bright.
          shader.fragmentShader = shader.fragmentShader.replace(
            "#include <color_fragment>",
            `#include <color_fragment>
            // Thin lines far away share their pixels with grass. Only the share of the grass gets its tint, or they would turn yellow.
            float line = clamp((diffuseColor.b-.3*diffuseColor.g)/.46,0.,1.);
            vec3 warm = vec3(1.28,.76,.5);
            diffuseColor.rgb = diffuseColor.rgb*warm+line*vec3(.74,.8,.7)*(.8-warm);`,
          );
        };
        return turf;
      };
      const plane = new T.Mesh(new T.PlaneGeometry(l + 16, w + 16), material());
      plane.rotation.x = -Math.PI / 2;
      plane.position.y = 0.24;
      plane.userData.turf = [l + 16, w + 16];
      s.root.add(plane);

      const goals = new T.Scene(),
        frames: T.BufferGeometry[] = [],
        nets: T.BufferGeometry[] = [];
      goal(goals, -l / 2, 0, -1);
      goal(goals, l / 2, 0, 1);
      goals.updateMatrixWorld();
      goals.traverse((o) => {
        if (o instanceof T.InstancedMesh)
          for (let i = 0; i < o.count; i++) {
            const place = new T.Matrix4();
            o.getMatrixAt(i, place);
            frames.push(o.geometry.clone().applyMatrix4(place));
          }
        else if (o instanceof T.Mesh) frames.push(o.geometry.clone().applyMatrix4(o.matrixWorld));
        else if (o instanceof T.LineSegments) nets.push(o.geometry);
      });
      s.solid(mergeGeometries(frames), "paint", 0xf4f5ef).position.y = 0.24;
      const net = new T.LineSegments(
        mergeGeometries(nets),
        new T.LineBasicMaterial({ color: 0xc9ced2, transparent: true, opacity: 0.3, depthWrite: false }),
      );
      net.position.y = 0.24;
      s.root.add(net);

      const root = new T.Group();
      root.position.set(-l / 2, 0.24, -w / 2);
      root.userData.blow = {
        width: l,
        depth: w,
        blow: grassBlades(root as unknown as T.Scene, material(), l, w, count, false),
        net: net.material,
      };
      root.traverse((o) => {
        o.layers.set(1);
        if (!(o instanceof T.Mesh)) return;
        const turf = o.material as T.Material,
          inner = turf.onBeforeCompile;
        turf.onBeforeCompile = (shader, gl) => {
          inner.call(turf, shader, gl);
          // The sun of the estate goes by the plain normal, which must point up on both sides of a blade too.
          shader.fragmentShader = shader.fragmentShader.replace(
            "normal *= faceDirection;",
            "normal *= faceDirection; nonPerturbedNormal = normal;",
          );
        };
      });
      s.root.add(root);
    },
    /** Look again at what lies on the ground, after a change of the site. */
    survey(site: T.Scene) {
      pitches = [];
      site.traverse((root) => root.userData.blow && pitches.push({ root, ...root.userData.blow }));
      if (!blades) return;
      ground = slabs(site);
      site.add(blades);
      spot.setX(Infinity);
    },
    /** Move the blades to where the camera looks. `sway` is the time and strength of the wind. */
    follow(camera: T.Camera, afoot: boolean, sway: T.Vector2) {
      camera.getWorldDirection(focus).setY(0).normalize();
      focus.multiplyScalar(2.6).add(camera.position);
      for (const { root, width, depth, blow, net } of pitches) {
        root.worldToLocal(local.copy(camera.position));
        // From afar the strings of a net fall into the same few pixels and would add up to a white sheet.
        net.opacity = 0.3 * Math.min(1, 45 / Math.hypot(Math.abs(local.x - width / 2) - width / 2, local.y, local.z - depth / 2));
        root.worldToLocal(local.copy(focus));
        const close = afoot && Math.abs(local.x - width / 2) < width / 2 + 14 && Math.abs(local.z - depth / 2) < depth / 2 + 14;
        blow(local.x, local.z, sway.x, close, [], []);
      }
      if (!blades) return;
      blades.visible = afoot;
      if (!afoot) return;
      uniforms.lawnCentre.value.set(focus.x, focus.z);
      uniforms.sway.value.copy(sway);
      if (spot.distanceTo(focus) < 1.5) return;
      spot.copy(focus);
      map.fill(focus.x, focus.z, ground);
      uniforms.lawnCorner.value.setX(map.corner.x).setY(map.corner.y);
      texture.needsUpdate = true;
    },
    dispose() {
      blades?.geometry.dispose();
      blades?.material.dispose();
      picture.value.dispose();
      clean.dispose();
      texture.dispose();
    },
  };
}
export type Lawns = ReturnType<typeof lawns>;
