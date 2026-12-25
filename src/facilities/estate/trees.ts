import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import type { EstateBudget } from "./budget";
import { middle, paintLeaves, type Sheet } from "./leaves";
import type { Palette } from "./materials";
import { Foliage, growth, growTree, sizeOf, species, type Species } from "./treeShapes";

// Trees and hedges. The nearest trees are drawn with all their leaves. With
// distance, leaf cards shrink away while the others grow, until a tree looks
// like the light one that replaces it. So nobody sees the change.

/** A tree of the plan. `r` sets its size, as the radius of the round crowns did in earlier versions. */
export interface TreeSpot {
  x: number;
  z: number;
  /** Ground level. */
  y?: number;
  r: number;
  kind: Species;
}
const slim = (kind: Species) => (kind === "poplar" ? 1.3 : 1);
const treeHeight = ({ r, kind }: TreeSpot) => (2.3 + 2.28 * r) * slim(kind);

/** Where an eye measures the distance to a tree. The shader uses the same point. */
const middleHeight = 4;
/** No tree needs all its leaves beyond this distance. */
const reach = 110;

/** Which trees get all their leaves, and the distances between which leaves shrink away. */
export function nearest(spots: { x: number; y?: number; z: number }[], eye: T.Vector3, count: number) {
  const order = spots
    .map(({ x, y = 0, z }, i) => ({ i, d: Math.hypot(x - eye.x, y + middleHeight - eye.y, z - eye.z) }))
    .sort((a, b) => a.d - b.d);
  const last = Math.min(reach, order[count]?.d ?? reach),
    full = order.slice(0, count).filter(({ d }) => d < last);
  // The eye may move by `step` before the trees are sorted again. No light tree may come near enough by then to miss leaves.
  // Without full trees the order never matters again.
  const step = count ? Math.max(0.6, last * 0.06) : Infinity;
  return { order: order.map(({ i }) => i), full: full.length, from: (last - step) * 0.66, to: last - step, step };
}

const vertexHead = `
attribute vec2 leaf; // openness (below 0: wood), movement
attribute vec4 card; // way from the point that stays, place in the order of cards
uniform vec4 crownLod; // from, to, share of cards that stay, their growth
uniform vec2 sway; // time, strength in metres
varying vec4 vLeaf;
`;
const vertexBody = `
#include <begin_vertex>
vec3 root = vec3(0.);
#ifdef USE_INSTANCING
  root = instanceMatrix[3].xyz;
  float plain = smoothstep(crownLod.x,crownLod.y,distance(cameraPosition,root+vec3(0.,${middleHeight}.,0.)));
  transformed += card.xyz*((card.w<crownLod.z ? mix(1.,crownLod.w,plain) : 1.-plain)-1.);
#endif
if(sway.y>0. && leaf.x>=0.){
  // The whole crown leans, limbs follow later, and every spray trembles on its own.
  vec3 at = root+transformed;
  float gust = sin(sway.x*.7+at.x*.05+at.z*.04)*.6+.4*sin(sway.x*1.9+at.y*.35+root.x);
  float twig = floor(card.w*977.)*.37+at.y;
  transformed += sway.y*leaf.y*(vec3(.8,-.12,.45)*gust*smoothstep(0.,8.,position.y)
    +vec3(sin(sway.x*4.3+twig),sin(sway.x*5.1+twig*1.7),cos(sway.x*3.7+twig*1.3))*.22);
}
`;
const vertexLeaf = `
// Sun gets this many metres into a crown. The dark core of a hedge keeps it out.
#ifdef USE_INSTANCING
  float reach = .45;
#else
  float reach = 0.;
#endif
vLeaf = vec4(leaf.x,leaf.x<0. ? color : vec3(reach));
`;
const fragmentColour = `
if(vLeaf.x<0.) diffuseColor.rgb = vLeaf.yzw;
else {
  vec4 spray = texture2D(map,vMapUv);
  diffuseColor.rgb *= spray.rgb*${(1 / middle).toFixed(4)};
  // A card seen from its edge would show as a line. Its leaves turn away before that.
  vec3 flat3 = cross(dFdx(vViewPosition),dFdy(vViewPosition));
  float facing2 = abs(dot(flat3,vViewPosition))/max(1e-9,length(flat3)*length(vViewPosition));
  diffuseColor.a = spray.a*mix(.45,1.,smoothstep(.06,.34,facing2));
  // Far away nobody sees through the gaps between leaves, because other leaves lie behind.
  diffuseColor.a *= 1.+1.1*smoothstep(.02,.14,length(fwidth(vMapUv))*4.);
}
`;
const fragmentNormal = `
// The light sees the round crown, not the card, and the tilt of each leaf.
vec3 normal = normalize(vNormal);
vec3 nonPerturbedNormal = normal;
#ifdef SLOPES
if(vLeaf.x>=0.){
  vec2 tilt = texture2D(slopeMap,vMapUv).rg*2.-1.;
  vec3 px = dFdx(-vViewPosition), py = dFdy(-vViewPosition);
  vec2 ux = dFdx(vMapUv), uy = dFdy(vMapUv);
  vec3 face = normalize(cross(px,py)), ax = cross(py,face), ay = cross(face,px);
  vec3 along = ax*ux.x+ay*uy.x, rise = ax*ux.y+ay*uy.y;
  float unit = inversesqrt(max(max(dot(along,along),dot(rise,rise)),1e-20));
  normal = normalize(normal+(along*tilt.x+rise*tilt.y)*unit*.62);
}
#endif
`;
const fragmentLight = `
#include <lights_fragment_begin>
#if NUM_DIR_LIGHTS > 0
if(vLeaf.x>=0.){
  // Sun through the leaves: most when you look towards it.
  vec3 way = directionalLights[0].direction;
  float towards = pow(saturate(dot(-geometryViewDir,way)),2.5), behind = saturate(.35-dot(geometryNormal,way));
  vec3 through = diffuseColor.rgb*vec3(1.2,1.15,.6);
  reflectedLight.directDiffuse += directLight.color*through*(behind*.5+towards*.55)*vLeaf.x;
}
#endif
`;
const fragmentOpen = `
if(vLeaf.x>=0.){
  // Light of the sky comes through the leaves too, down to who stands below. A hedge also gets light from the ground beside it.
  reflectedLight.indirectDiffuse *= vLeaf.x*((vLeaf.y<.1 ? 1.5 : 1.15)+.95*saturate(-facing.y));
  // A leaf that turns away from the eye would shine like a mirror in the formula.
  float glance = smoothstep(0.,.5,dot(geometryNormal,geometryViewDir));
  reflectedLight.indirectSpecular *= vLeaf.x*vLeaf.x*.7*glance;
  reflectedLight.directDiffuse *= .45+.55*vLeaf.x;
  reflectedLight.directSpecular *= .3*glance;
}
`;

function pictures({ width, height, levels }: Sheet) {
  const texture = (part: "colour" | "slope", format: T.PixelFormat) => {
    const map = new T.DataTexture(levels[0][part], width, height, format);
    map.mipmaps = levels.map((level, k) => ({ data: level[part], width: width >> k, height: Math.max(1, height >> k) })) as never;
    map.minFilter = T.LinearMipmapLinearFilter;
    map.magFilter = T.LinearFilter;
    map.anisotropy = 4;
    map.needsUpdate = true;
    return map;
  };
  const colour = texture("colour", T.RGBAFormat);
  colour.colorSpace = T.SRGBColorSpace;
  return { colour, slope: texture("slope", T.RGFormat) };
}

// The painted pixels outlive a viewer, like those of the surfaces.
const painted = new Map<number, Promise<Sheet>>();
/** The sheet of leaf clusters. A scanned one belongs here: same places, `middle` as the mean of each, `solid` in the corner. */
function leafSheet(size: number) {
  if (!painted.has(size))
    painted.set(
      size,
      new Promise((resolve, reject) => {
        const worker = new Worker(new URL("./generator.worker.ts", import.meta.url), { type: "module" });
        worker.onmessage = (e: MessageEvent<Sheet>) => {
          resolve(e.data);
          worker.terminate();
        };
        worker.onerror = () => {
          reject(new Error("Leaf pictures unavailable"));
          worker.terminate();
        };
        worker.postMessage({ leaves: size });
      }),
    );
  return painted.get(size)!;
}
let rough: Sheet | undefined;

export type Greenery = ReturnType<typeof greenery>;

/** Leaf material and movement of one viewer. It lives until the viewer closes, so a scene must not dispose it. */
export function greenery(budget: EstateBudget, changed: () => void) {
  // Small pictures are painted at once, so that no tree is ever bare or square.
  let maps = pictures((rough ??= paintLeaves(32))),
    disposed = false;
  const uniforms = {
    slopeMap: { value: maps.slope },
    crownLod: { value: new T.Vector4(0, 1, budget.cards, growth(budget.cards)) },
    sway: { value: new T.Vector2() },
  };
  const material = new T.MeshStandardMaterial({
    ...{ map: maps.colour, alphaTest: 0.5, side: T.DoubleSide, vertexColors: true, roughness: 0.66 },
    alphaToCoverage: budget.cascades > 1,
  });
  Object.assign(material, { defines: { STANDARD: "", LEAFY: "(vLeaf.x<0. ? .45 : vLeaf.y)", ...(budget.maps && { SLOPES: "" }) } });
  material.userData.shared = true;
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader =
      vertexHead +
      shader.vertexShader
        .replace("#include <begin_vertex>", vertexBody)
        .replace("#include <color_vertex>", "#include <color_vertex>\n" + vertexLeaf);
    shader.fragmentShader =
      "varying vec4 vLeaf;\nuniform sampler2D slopeMap;\n" +
      shader.fragmentShader
        .replace("#include <map_fragment>", "")
        .replace("#include <color_fragment>", "#include <color_fragment>\n" + fragmentColour)
        .replace("#include <normal_fragment_begin>", fragmentNormal)
        .replace("#include <lights_fragment_begin>", fragmentLight)
        .replace("#include <aomap_fragment>", fragmentOpen);
  };
  const size = budget.leaves;
  leafSheet(size).then(
    (next) => {
      if (disposed) return;
      maps.colour.dispose();
      maps.slope.dispose();
      maps = pictures(next);
      material.map = maps.colour;
      uniforms.slopeMap.value = maps.slope;
      changed();
    },
    (error) => {
      painted.delete(size);
      console.warn("Using small leaf pictures", error);
    },
  );
  return {
    material,
    lod: uniforms.crownLod.value,
    /** Time and strength of the wind. A strength of 0 stands still. */
    sway: uniforms.sway.value,
    dispose() {
      disposed = true;
      material.dispose();
      maps.colour.dispose();
      maps.slope.dispose();
    },
  };
}

/** Linear colour of the leaves in summer. A leaf reflects less light than one expects. */
const greens: Record<Species, [number, number, number]> = {
  lime: [0.09, 0.155, 0.038],
  plane: [0.085, 0.139, 0.035],
  oak: [0.074, 0.12, 0.032],
  birch: [0.1, 0.152, 0.049],
  poplar: [0.078, 0.13, 0.041],
  pine: [0.05, 0.086, 0.04],
};

/** Plant all trees of a site. `follow` keeps the leaves where the eye is. */
export function plant(site: T.Object3D, spots: TreeSpot[], budget: EstateBudget, palette: Palette, green: Greenery) {
  const sphere = new T.Sphere(),
    frustum = new T.Frustum(),
    view = new T.Matrix4();
  const groups = species.flatMap((kind) => {
    // Low gets by with a third of the trees on the hills around.
    const own = spots.filter((spot, i) => spot.kind === kind && (budget.trees || spot.y === undefined || i % 3 === 0));
    if (!own.length) return [];
    const shape = growTree(kind, budget.cards),
      { height, radius } = sizeOf(kind);
    const looks = own.map((spot) => {
      const random = randomStream(Math.round(spot.x * 7321 + spot.z * 637) >>> 0);
      const tall = treeHeight(spot) / height,
        wide = ((spot.r * 2.28) / (height / slim(kind) - 2.3)) * (0.93 + random() * 0.16),
        light = 0.82 + random() * 0.36,
        [r, g, b] = greens[kind];
      return {
        spot,
        matrix: new T.Matrix4()
          .makeRotationY(random() * Math.PI * 2)
          .scale(new T.Vector3(wide, tall, wide))
          .setPosition(spot.x, spot.y ?? 0, spot.z),
        colour: new T.Color(r * light * (0.86 + random() * 0.3), g * light, b * light * (0.85 + random() * 0.3)),
        height: treeHeight(spot),
        radius: Math.max(radius * wide, treeHeight(spot) / 2) * 1.1,
      };
    });
    const mesh = (geometry: T.BufferGeometry, material: T.Material, count: number) => {
      // The arrays are shared by all viewers, but not the geometry: closing a view frees it.
      const own = new T.BufferGeometry();
      own.setIndex(geometry.index);
      for (const [name, data] of Object.entries(geometry.attributes)) own.setAttribute(name, data);
      const instances = new T.InstancedMesh(own, material, count);
      if (material === green.material) instances.instanceColor = new T.InstancedBufferAttribute(new Float32Array(count * 3), 3);
      instances.frustumCulled = false;
      instances.count = 0;
      site.add(instances);
      return instances;
    };
    const few = Math.min(own.length, budget.trees);
    const far = mesh(shape.far, green.material, own.length),
      full = few ? [mesh(shape.leaves, green.material, few), mesh(shape.wood, palette.solid, few)] : [];
    const meshes = { far, full };
    if (budget.cascades) {
      // Light trees throw all shadows. This mesh is drawn into the shadow maps only: elsewhere it has no instances.
      const shade = mesh(shape.far, green.material, own.length);
      let sorted = looks;
      shade.castShadow = true;
      shade.onBeforeShadow = (_renderer, _object, _camera, sun) => {
        frustum.setFromProjectionMatrix(view.multiplyMatrices(sun.projectionMatrix, sun.matrixWorldInverse));
        // Nearest first, so a small map needs only the start of the list.
        let last = sorted.length;
        for (; last > 0; last--) {
          const { spot, height, radius } = sorted[last - 1];
          sphere.center.set(spot.x, height / 2, spot.z);
          sphere.radius = radius;
          if (frustum.intersectsSphere(sphere)) break;
        }
        shade.count = last;
      };
      shade.onAfterShadow = () => (shade.count = 0);
      return [
        {
          looks,
          ...meshes,
          sort(next: typeof looks) {
            // The shadow maps end before the hills of the country around, where trees have a height of their own.
            sorted = next.filter(({ spot }) => spot.y === undefined);
            sorted.forEach(({ matrix }, i) => shade.setMatrixAt(i, matrix));
            shade.instanceMatrix.needsUpdate = true;
          },
        },
      ];
    }
    return [{ looks, ...meshes, sort() {} }];
  });
  const all = groups.flatMap((group) => group.looks.map((look) => ({ group, look })));
  const places = all.map(({ look }) => look.spot),
    eye = new T.Vector3(Infinity, 0, 0);
  let step = 0;
  return {
    follow(camera: T.Vector3) {
      if (eye.distanceTo(camera) < step) return;
      eye.copy(camera);
      const near = nearest(places, eye, budget.trees);
      step = near.step;
      green.lod.setX(near.from).setY(near.to);
      const lists = new Map(groups.map((group) => [group, [[], []] as [typeof group.looks, typeof group.looks]]));
      near.order.forEach((i, place) => lists.get(all[i].group)![place < near.full ? 0 : 1].push(all[i].look));
      for (const [group, [full, light]] of lists) {
        for (const [mesh, looks] of [[group.far, light] as const, ...group.full.map((mesh) => [mesh, full] as const)]) {
          mesh.count = looks.length;
          looks.forEach(({ matrix, colour }, i) => {
            mesh.setMatrixAt(i, matrix);
            if (mesh.instanceColor) mesh.setColorAt(i, colour);
          });
          mesh.instanceMatrix.needsUpdate = true;
          if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
        }
        group.sort([...full, ...light]);
      }
    },
  };
}

/** A clipped hedge or the plants of a tub, in the coordinates of the object that carries it. */
export interface Hedge {
  x: number;
  y: number;
  z: number;
  width: number;
  height: number;
  depth: number;
  colour: T.ColorRepresentation;
}

/** All hedges of a site in one mesh: sprays of small leaves that stand out of dark boxes. */
export function hedgerows(site: T.Object3D, budget: EstateBudget, green: Greenery) {
  const leaves = new Foliage(),
    dense = budget.cards < 0.1 ? 0.45 : 1;
  site.updateMatrixWorld();
  site.traverse((o) => {
    for (const hedge of (o.userData.hedges ?? []) as Hedge[]) grow(hedge, o.matrixWorld);
  });
  if (!leaves.index.length) return;
  const mesh = new T.Mesh(leaves.build(), green.material);
  site.add(mesh);

  function grow({ x, y, z, width, height, depth, colour }: Hedge, place: T.Matrix4) {
    const random = randomStream(Math.round(x * 911 + z * 3571 + width * 77) >>> 0),
      around = (w: number) => (random() - 0.5) * 2 * w;
    // Garden hedges stand far from every path. They get fewer and larger sprays.
    const size = (width > 12 ? 0.74 : 0.46) / Math.sqrt(dense),
      half = new T.Vector3(width, height, depth).divideScalar(2),
      turn = new T.Matrix3().setFromMatrix4(place),
      tint = new T.Color();
    for (const axis of [0, 1, 2])
      for (const side of axis === 1 ? [1] : [-1, 1]) {
        const [a, b] = [0, 1, 2].filter((k) => k !== axis),
          area = 4 * half.getComponent(a) * half.getComponent(b);
        // One spray per cell of a grid, so that no gap shows the core.
        const rows = Math.max(1, Math.round((2 * half.getComponent(b)) / (size * 0.56))),
          columns = Math.max(1, Math.ceil(((area / (size * size)) * 3.8) / rows));
        // On top most shoots stand up. Flat ones would vanish for an eye just above the hedge.
        const loose = axis === 1 ? 1.3 : 0.55;
        for (let i = 0; i < rows * columns; i++) {
          const at = new T.Vector3(),
            face = new T.Vector3().setComponent(axis, side);
          const inner = (k: number, cell: number, cells: number) =>
            at.setComponent(k, (((cell + 0.5 + around(0.4)) / cells) * 2 - 1) * Math.max(0.02, half.getComponent(k) - size * 0.22));
          inner(a, i % columns, columns);
          inner(b, Math.floor(i / columns), rows);
          const deep = random();
          at.setComponent(axis, side * (half.getComponent(axis) - deep * 0.14));
          // Rounded shoulders: what is near an edge faces outwards on both sides.
          const shade = at.clone().divide(half).multiplyScalar(0.75).add(face).applyMatrix3(turn).normalize();
          const normal = face
            .clone()
            .add(new T.Vector3(around(loose), around(loose) + 0.15, around(loose)))
            .applyMatrix3(turn)
            .normalize();
          const level = at.y / height + 0.5,
            light = (0.82 + random() * 0.36) * (1 - 0.35 * deep);
          tint.set(colour).multiplyScalar(light);
          tint.r *= 0.9 + random() * 0.35;
          leaves.cluster({
            centre: at.add(new T.Vector3(x, y, z)).applyMatrix4(place),
            normal,
            rise: new T.Vector3(around(0.8), 1, around(0.8)),
            size: size * (0.8 + random() * 0.4),
            leaves: "hedge",
            shade: () => shade,
            tint,
            open: T.MathUtils.lerp(0.7, 1, T.MathUtils.smoothstep(level, 0, 0.8)),
            sway: 0.12,
            flip: random() < 0.5,
          });
        }
      }
  }
}
