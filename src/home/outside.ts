import * as T from "three";
import { buildCity } from "../city/build";
import { model, planCity, storey, type CityPlan } from "../city/layout";
import { looks, mappedSurfaces } from "../city/looks";
import { reachOf } from "../city/suburbs";
import type { CityView } from "../city/types";
import { Structure } from "../facilities/estate/architecture";
import type { EstateBudget } from "../facilities/estate/budget";
import { exterior } from "../facilities/estate/lighting";
import { palette } from "../facilities/estate/materials";
import { greenery, hedgerows, plant, type TreeSpot } from "../facilities/estate/trees";
import type { HomePlan } from "./plans";
import { lucky } from "./shapes";
import { trainingView, upstairs } from "./trainingView";
import type { HomeView } from "./types";

// What the windows show. A flat looks over the real city, the one of the city
// page, a house has a garden, and the office looks over the training pitch. It is built as a scene of its own and drawn
// once in all directions. The panes of the windows show that picture.

/** A box with the picture on its inside, around the home. Its walls stand where the hedges or the first houses are, so that the view shifts as it should. */
interface Around {
  low: T.Vector3;
  high: T.Vector3;
}

/** Height of the eye that the picture is taken from. */
const stand = 1.65;

/** The place in the home that it is taken from: just behind the widest window to the back, where people look out. */
function viewpoint({ walls, half }: HomePlan) {
  const [a, b] = walls.find((w) => w.outer === "n")!.holes.map((h) => h.span).sort((p, q) => q[1] - q[0] - p[1] + p[0])[0];
  return new T.Vector3((a + b) / 2, stand, 1.4 - half.z);
}

export function outside(renderer: T.WebGLRenderer, home: HomeView, plan: HomePlan, budget: EstateBudget, changed: () => void) {
  const scene = new T.Scene(),
    site = new T.Scene(),
    from = viewpoint(plan),
    eye = new T.Vector3(-from.x, from.y, -from.z),
    // Nobody can walk up to anything out there.
    thrift: EstateBudget = { ...budget, maps: Math.min(512, budget.maps), wind: false, near: Math.min(20, budget.near), rooms: false, trees: Math.min(24, budget.trees) } as EstateBudget;
  scene.add(site);
  let due = true;
  const again = () => {
    due = true;
    changed();
  };
  const high = typeof plan.outside === "object",
    training = plan.outside === "pitch",
    plot = high ? undefined : training ? trainingView(home, plan) : garden(home, plan),
    city = high ? planCity(home) : undefined;
  const surfaces = palette(thrift, again, city ? { kinds: mappedSurfaces, fields: reachOf(city) + 30, sand: looks[home.style].sand, scale: model } : { kinds: mappedSurfaces }),
    green = greenery(thrift, again);
  let spots: TreeSpot[],
    around: Around,
    top = 14;
  if (city && typeof plan.outside === "object") {
    ({ trees: spots } = buildCity(site, city, { venues: [] } as unknown as CityView, surfaces, thrift));
    top = city.top * model;
    const { x, y, z } = outlook(city, plan.outside.floor);
    eye.set(x, y, z).multiplyScalar(model);
    around = { low: new T.Vector3(-170, stand - y, -170), high: new T.Vector3(170, 160, 170) };
  } else {
    spots = plot!.trees;
    plot!.build(site, surfaces);
    around = plot!.around;
    if (training) {
      eye.y += upstairs;
      top = 22;
    }
  }
  const light = exterior(renderer, scene, thrift, surfaces.rooms, top),
    trees = plant(site, spots, thrift, surfaces, green);
  if (!city) hedgerows(site, [site], thrift, green);
  light.dress(site, eye);

  const side = budget.maps >= 1024 ? 1536 : budget.maps ? 1024 : 512;
  const picture = new T.WebGLCubeRenderTarget(side, { type: T.HalfFloatType, generateMipmaps: true });
  picture.texture.minFilter = T.LinearMipmapLinearFilter;
  const camera = new T.PerspectiveCamera(100, 1, 0.3, 9000),
    all = new T.CubeCamera(0.3, 9000, picture);
  camera.position.copy(eye);
  camera.lookAt(eye.x, eye.y - (city || training ? 6 : 0.2), eye.z + 40);
  all.position.copy(eye);

  // The home looks to its back, and the picture was taken towards the front of its own scene. Each ray
  // goes on behind the pane until it meets the box, and shows what the picture has in that place.
  const material = new T.ShaderMaterial({
    uniforms: { eye: { value: from }, view: { value: picture.texture }, gain: { value: 1 }, low: { value: around.low }, high: { value: around.high } },
    side: T.DoubleSide,
    vertexShader: `varying vec3 spot;
    void main(){
      vec4 place = modelMatrix*vec4(position,1.);
      spot = place.xyz;
      gl_Position = projectionMatrix*viewMatrix*place;
    }`,
    fragmentShader: `uniform samplerCube view;uniform float gain;uniform vec3 low,high,eye;varying vec3 spot;
    void main(){
      vec3 way = normalize(spot-cameraPosition), start = clamp(spot,low+.01,high-.01);
      way += vec3(equal(way,vec3(0.)))*1e-5;
      vec3 far = max((high-start)/way,(low-start)/way);
      vec3 at = start+way*min(far.x,min(far.y,far.z))-eye;
      gl_FragColor = vec4(textureCube(view,vec3(-at.x,at.y,-at.z),.35).rgb*gain,1.);
      #include <tonemapping_fragment>
      #include <colorspace_fragment>
    }`,
  });
  return {
    /** For the panes of the windows. */
    material,
    /** Take the picture again if something has changed. */
    refresh(evening: boolean) {
      if (light.sky(evening ? "Dusk" : "Day")) due = true;
      if (!due) return false;
      due = false;
      material.uniforms.gain.value = evening ? 0.62 : 0.72;
      const before = renderer.getRenderTarget();
      camera.updateMatrixWorld();
      trees.follow(eye);
      light.prepare(camera, 0);
      all.update(renderer, scene);
      renderer.setRenderTarget(before);
      return true;
    },
    dispose() {
      site.traverse((o) => {
        if (!(o instanceof T.Mesh)) return;
        o.geometry.dispose();
        if (o instanceof T.InstancedMesh) o.dispose();
        for (const m of [o.material].flat() as T.Material[]) if (!m.userData.shared) m.dispose();
      });
      for (const thing of [light, surfaces, green, picture, material]) thing.dispose();
    },
  };
}

/** Where the flat is in the city, in its metres: the place with the widest view towards +z at this height. */
export function outlook({ buildings, venues, reach }: CityPlan, floor: number) {
  const y = floor * storey + stand,
    all = [...buildings, ...Object.values(venues)].filter((b) => b.floors > 0),
    tall = all.filter((b) => (b.floors + 1) * storey > y),
    most = 160;
  let best = { x: 0, y, z: -reach.z },
    widest = -1;
  for (let x = -reach.x * 0.6; x <= reach.x * 0.6; x += 7)
    for (let z = -reach.z * 0.8; z <= 0; z += 7) {
      // The flat looks out over a street, not into a wall below its own window.
      if (all.some((b) => Math.abs(b.x - x) < b.width / 2 + 4 && Math.abs(b.z - z) < b.depth / 2 + 4)) continue;
      let sum = 0;
      for (let i = -4; i <= 4; i++) {
        const a = i * 0.24,
          [u, v] = [Math.sin(a), Math.cos(a)];
        let far = most;
        for (const b of tall) {
          // The first wall that this way meets
          const t = [((b.x - x) * u > 0 ? Math.abs(b.x - x) - b.width / 2 : -1) / Math.max(1e-4, Math.abs(u)), ((b.z - z) * v > 0 ? Math.abs(b.z - z) - b.depth / 2 : -1) / Math.max(1e-4, Math.abs(v))],
            at = Math.max(...t);
          if (at > 0 && at < far && Math.abs(x + u * at - b.x) <= b.width / 2 + 0.01 && Math.abs(z + v * at - b.z) <= b.depth / 2 + 0.01) far = at;
        }
        // A tower at some distance is a sight, one across the street is a wall.
        sum += Math.min(far, 90) + far * 0.1;
      }
      if (sum > widest) [widest, best] = [sum, { x, y, z }];
    }
  return best;
}

/** A garden behind the house, a street in front, and neighbours. +z is behind the house. */
function garden(home: HomeView, plan: HomePlan) {
  const { half } = plan,
    pool = plan.outside === "pool",
    look = looks[home.style],
    luck = lucky(home.seed),
    deep = pool ? 17 : 13,
    // The fence on both sides, the end of the garden, and the front hedge
    [side, end, front] = [half.x + (pool ? 8 : 4.5), half.z + deep, -half.z - 6],
    ground = -0.15;
  const trees: TreeSpot[] = [];
  const tree = (x: number, z: number, r: number) => trees.push({ x, z, r, y: ground, kind: look.trees[Math.floor(luck() * look.trees.length)] });
  for (let i = 0; i < (pool ? 7 : 4); i++) tree(-side + 1.5 + ((i + 0.3 + luck() * 0.4) / (pool ? 7 : 4)) * (2 * side - 3), end - 1.6 - luck() * 1.4, 1.1 + luck() * 0.7);
  for (let i = 0; i < 16; i++) tree((luck() - 0.5) * 130, end + 26 + luck() * 40, 2.6 + luck() * 1.8);
  for (const e of [-1, 1]) for (let i = 0; i < 3; i++) tree(e * (side + 16 + luck() * 8), -14 + i * 15 + luck() * 6, 2 + luck() * 1.6);
  for (let i = -2; i < 3; i++) tree(i * 13 + 5, front - 3.4, 1.9);

  function build(site: T.Scene, surfaces: ReturnType<typeof palette>) {
    const s = new Structure(surfaces, 0.08),
      { box, use, pipe } = s;
    s.noShadow(() => {
      use("lawn");
      box(0, ground - 0.1, 20, 260, 0.2, 170, look.lawn);
      use("paving");
      // A terrace behind the house, and a path to the street
      box(0, ground + 0.03, half.z + 2, 2 * half.x + 1.5, 0.1, 4, 0xb9b1a1);
      box(0, ground + 0.02, -half.z - 3, 1.5, 0.08, 6, 0xb9b1a1);
      box(0, ground, front - 1.6, 200, 0.08, 2.2, 0xaaa69b);
      use("asphalt");
      box(0, ground - 0.02, front - 6.2, 200, 0.06, 7, 0x5b5d5e);
      use("soil");
      box(0, ground + 0.02, end - 1.2, 2 * side - 1, 0.06, 2, 0x4a3a2c);
    });
    const hedge = (x: number, z: number, width: number, depth: number, height: number) => s.hedge({ x, y: ground + height / 2, z, width, height, depth, colour: 0x3a5528 });
    hedge(0, end, 2 * side, 0.9, 2.1);
    for (const e of [-1, 1]) {
      hedge(e * side, (end + half.z) / 2 - 1, 0.9, end - half.z + 4, 1.9);
      hedge(e * (side / 2 + 0.6), front, side - 1.2, 0.8, 1.1);
    }
    // Shrubs and flowers
    for (let i = 0; i < 9; i++) {
      const x = -side + 1.6 + i * ((2 * side - 3.2) / 8);
      s.hedge({ x, y: ground + 0.35, z: end - 1.4 + (luck() - 0.5) * 0.5, width: 0.9 + luck() * 0.5, height: 0.6 + luck() * 0.4, depth: 0.9, colour: [0x4d6b34, 0x6b7f3a, 0x7a4a55, 0x8a7a3a][Math.floor(luck() * 4)] });
    }
    if (pool) {
      const [x, z, w, d] = [-half.x * 0.32, half.z + 8.5, 11, 4.6];
      use("paving");
      s.noShadow(() => {
        box(x, ground + 0.03, z, w + 1.6, 0.1, d + 1.6, 0xd6cfbf);
        box(x, ground + 0.03, half.z + 4.6, 3, 0.1, 3, 0xd6cfbf);
        use("tile");
        box(x, ground + 0.07, z, w, 0.05, d, 0x3fa0b5);
        use("glass");
        box(x, ground + 0.1, z, w - 0.1, 0.03, d - 0.1, 0x59c4d6);
      });
      for (let i = 0; i < 4; i++) {
        const u = x - w / 2 + 1.4 + i * 2.7,
          v = z + d / 2 + 1.7;
        use("timber");
        box(u, ground + 0.32, v, 0.68, 0.08, 1.9, 0x8c6a47);
        for (const a of [-0.28, 0.28]) for (const c of [-0.8, 0.8]) box(u + a, ground + 0.16, v + c, 0.06, 0.32, 0.06, 0x8c6a47);
        use("fabric");
        box(u, ground + 0.4, v - 0.2, 0.62, 0.09, 1.4, 0xf0ece0);
        box(u, ground + 0.62, v + 0.72, 0.62, 0.09, 0.62, 0xf0ece0, 0, 0, -0.9);
      }
      for (const u of [x - 2.6, x + 2.8]) parasol(u, z + d / 2 + 1.7, 0xe9e2d2);
    }
    // Table and chairs on the terrace
    const tx = pool ? half.x * 0.62 : half.x * 0.45;
    use("timber");
    box(tx, ground + 0.78, half.z + 2.2, 1.7, 0.05, 0.9, 0x9a7650);
    for (const e of [-1, 1]) {
      box(tx + e * 0.7, ground + 0.42, half.z + 2.2, 0.07, 0.72, 0.7, 0x9a7650);
      for (const u of [-0.45, 0.45]) {
        box(tx + u, ground + 0.5, half.z + 2.2 + e * 0.75, 0.46, 0.05, 0.44, 0x4a4f54);
        box(tx + u, ground + 0.78, half.z + 2.2 + e * 0.96, 0.46, 0.46, 0.04, 0x4a4f54);
        for (const a of [-0.19, 0.19]) pipe([tx + u + a, ground, half.z + 2.2 + e * 0.75], [tx + u + a, ground + 0.5, half.z + 2.2 + e * 0.75], 0.015, 0x4a4f54);
      }
    }
    parasol(tx, half.z + 2.2, home.kit.primary);
    // Every manager has one of these in the garden.
    const [gx, gz] = [pool ? half.x + 3.5 : -half.x * 0.45, end - 3];
    use("steel");
    for (const e of [-1, 1]) {
      pipe([gx + e * 1.5, ground, gz], [gx + e * 1.5, ground + 1.6, gz], 0.045, 0xf4f4f0);
      pipe([gx + e * 1.5, ground + 1.6, gz], [gx + e * 1.5, ground, gz + 0.9], 0.025, 0xf4f4f0);
    }
    pipe([gx - 1.5, ground + 1.6, gz], [gx + 1.5, ground + 1.6, gz], 0.045, 0xf4f4f0);
    for (let i = 0; i <= 12; i++) pipe([gx - 1.5 + i * 0.25, ground + 1.6, gz], [gx - 1.5 + i * 0.25, ground, gz + 0.9], 0.006, 0xdfe2e2);
    for (let i = 1; i < 6; i++) pipe([gx - 1.5, ground + 1.6 - i * 0.27, gz + i * 0.15], [gx + 1.5, ground + 1.6 - i * 0.27, gz + i * 0.15], 0.006, 0xdfe2e2);
    s.shape(new T.SphereGeometry(0.11, 16, 10).translate(gx + 0.7, ground + 0.11, gz - 2.6), "paint", 0xf4f4f0, 0);

    // Neighbours beside, behind and across the street
    for (const e of [-1, 1]) for (const z of [-2, 22]) house(e * (side + 8.5), z, e > 0 ? Math.PI / 2 : -Math.PI / 2);
    for (let i = -2; i <= 2; i++) {
      house(i * 15 + 4, end + 17, 0);
      house(i * 15 - 3, front - 18, 0);
    }
    s.finish(site);

    function parasol(x: number, z: number, colour: T.ColorRepresentation) {
      pipe([x, ground, z], [x, ground + 2.5, z], 0.03, 0xe6e2d8);
      s.shape(new T.ConeGeometry(1.45, 0.5, 8, 1).translate(x, ground + 2.45, z), "fabric", colour, 0);
    }
    function house(x: number, z: number, yaw: number) {
      const bricks = luck() < look.brick,
        list = bricks ? look.bricks : look.walls,
        wall = list[Math.floor(luck() * list.length)],
        roof = look.roofs[Math.floor(luck() * look.roofs.length)],
        [w, d, h] = [8.5 + luck() * 2.5, 8, look.slope ? 5.4 : 6.2];
      s.turned(x, z, yaw, () => {
        use(bricks ? "brick" : "render");
        box(0, ground + h / 2, 0, w, h, d, wall);
        if (look.slope) {
          const rise = (d / 2) * look.slope,
            long = Math.hypot(d / 2 + 0.4, rise),
            pitch = Math.atan2(rise, d / 2);
          use("rooftile");
          for (const e of [-1, 1]) box(0, ground + h + rise / 2 - 0.05, (e * d) / 4, w + 0.5, 0.16, long, roof, 0, 0, e * pitch);
          use(bricks ? "brick" : "render");
          for (let k = 0; k < 6; k++) box(0, ground + h + (k + 0.5) * (rise / 6), 0, w - 0.05, rise / 6, d * (1 - (k + 0.5) / 6), wall);
          if (look.chimneys) box(w * 0.3, ground + h + rise, 0, 0.8, 1.6, 0.8, wall);
        } else {
          use("concrete");
          box(0, ground + h + 0.15, 0, w + 0.2, 0.3, d + 0.2, roof);
        }
        s.noShadow(() => {
          for (const e of [-1, 1])
            for (const y of [1.5, 4.1])
              for (const u of [-0.3, 0, 0.3]) {
                if (u === 0 && y < 2 && e > 0) {
                  use("paint");
                  box(0, ground + 1.05, (e * d) / 2, 1, 2.1, 0.1, look.doors[Math.floor(luck() * look.doors.length)]);
                  continue;
                }
                use("paint");
                box(u * w, ground + y, (e * d) / 2, 1.5, 1.35, 0.08, look.frames);
                use("glass");
                box(u * w, ground + y, (e * d) / 2, 1.34, 1.2, 0.12, 0x274659);
              }
        });
      });
    }
  }
  // The home sees its garden to the back, where its own z is negative.
  const around: Around = { low: new T.Vector3(-side, ground, -end), high: new T.Vector3(side, 26, -front) };
  return { trees, build, around };
}
