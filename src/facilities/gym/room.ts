import * as T from "three";
import { texture } from "../../screens/career/live/three/surfaces";
import { ground, type Club } from "../../talk/press3d/board";
import { Structure, type Point } from "../estate/architecture";
import type { EstateBudget } from "../estate/budget";
import { contact } from "../estate/dressingRoom";
import type { Palette } from "../estate/materials";
import { casts, roomLight, type Glow } from "../estate/roomLight";
import { fittings, tubWater } from "./machines";
import { flat, type GymPlan } from "./plan";

// The gym of the club: floor, walls, lamps, the water, and everything that
// stands still. It uses the surfaces and the light of the club's estate.

const tone = (colour: T.ColorRepresentation, power = 1) => new T.Color(colour).multiplyScalar(power);
/** The rim of the recovery pool, and its water. */
const rim = 1.02,
  water = 0.9;

/** One line of the screen on the wall. */
export interface Reading {
  name: string;
  /** 0 to 1 */
  fitness: number;
}
export interface Look {
  club: Club;
  /** Share of wear, 0 to 1. */
  worn: number;
  /** The least rested players, for the screen. */
  readings: Reading[];
}

/** The name of the club in large letters, with its crest before it. */
function banner({ club }: Look, main: string, pixels: number, wide: number, high: number) {
  return texture(pixels, Math.round((pixels * high) / wide), (g) => {
    const [w, h] = [g.canvas.width, g.canvas.height];
    g.fillStyle = main;
    g.fillRect(0, 0, w, h);
    g.save();
    // Broad stripes that lean like the letters
    g.fillStyle = club.secondary;
    g.globalAlpha = 0.16;
    for (const [x, t] of [[0.66, 0.05], [0.73, 0.022], [0.8, 0.09]]) {
      g.beginPath();
      g.moveTo(w * x, h);
      g.lineTo(w * x + h * 0.5, 0);
      g.lineTo(w * (x + t) + h * 0.5, 0);
      g.lineTo(w * (x + t), h);
      g.fill();
    }
    g.restore();
    const crest = club.brand?.crest;
    let left = h * 0.3;
    if (crest) {
      const size = h * 0.72,
        k = Math.min(size / crest.width, size / crest.height);
      g.drawImage(crest, left + (size - crest.width * k) / 2, (h - crest.height * k) / 2, crest.width * k, crest.height * k);
      left += size + h * 0.22;
    }
    g.fillStyle = "#f4f4ef";
    g.textBaseline = "middle";
    g.font = `italic 800 ${h * 0.46}px sans-serif`;
    g.fillText(club.name.toUpperCase(), left, h * 0.53, w - left - h * 0.3);
  });
}

/** What the screen on the wall shows: who is how fit today. */
function screen({ readings, club }: Look, main: string) {
  return texture(1024, 576, (g) => {
    g.fillStyle = "#0b1119";
    g.fillRect(0, 0, 1024, 576);
    g.fillStyle = main;
    g.fillRect(0, 0, 1024, 78);
    g.fillStyle = "#fff";
    g.textBaseline = "middle";
    g.font = "bold 38px sans-serif";
    g.fillText("Fitness today", 34, 41, 520);
    g.textAlign = "right";
    g.font = "28px sans-serif";
    g.fillText(club.name, 990, 41, 420);
    readings.slice(0, 7).forEach(({ name, fitness }, i) => {
      const y = 122 + i * 66;
      g.fillStyle = i % 2 ? "#101a26" : "#0e1620";
      g.fillRect(20, y - 30, 984, 60);
      g.textAlign = "left";
      g.fillStyle = "#e8edf2";
      g.font = "30px sans-serif";
      g.fillText(name, 40, y + 1, 380);
      g.fillStyle = "#223142";
      g.fillRect(440, y - 11, 430, 22);
      g.fillStyle = fitness > 0.85 ? "#45b36b" : fitness > 0.65 ? "#e0a526" : "#d9534a";
      g.fillRect(440, y - 11, 430 * fitness, 22);
      g.textAlign = "right";
      g.fillStyle = "#e8edf2";
      g.font = "bold 30px sans-serif";
      g.fillText(Math.round(fitness * 100) + "%", 980, y + 1);
    });
  });
}

/** Tiles of pressed rubber crumbs, dark with a few light ones and a few of the club's colour. */
function tiles(base: T.ColorRepresentation, tint: T.ColorRepresentation) {
  const m = new T.MeshStandardMaterial({ color: base, roughness: 0.74, metalness: 0 });
  m.onBeforeCompile = (shader) => {
    shader.uniforms.crumbTint = { value: tone(tint) };
    shader.vertexShader = "varying vec2 vTile;\n" + shader.vertexShader.replace("#include <begin_vertex>", "#include <begin_vertex>\nvTile=position.xz;");
    shader.fragmentShader =
      `uniform vec3 crumbTint; varying vec2 vTile;
      vec2 crumbs(vec2 p, float size, float share, float seed) {
        vec2 at = p/size, cell = floor(at);
        vec3 h = fract(sin(vec3(dot(cell,vec2(127.1,311.7)),dot(cell,vec2(269.5,183.3)),dot(cell,vec2(41.3,289.1)))+seed)*43758.5453);
        float soft = max(fwidth(at.x),fwidth(at.y)), d = length(fract(at)-.3-.4*h.xy);
        float one = step(h.z,share)*smoothstep(.3+soft,.3-soft,d);
        // Far away they melt into one tone.
        return vec2(mix(one,share*.28,smoothstep(.25,.8,soft)),h.x);
      }
      ` +
      shader.fragmentShader
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
          vec2 light_ = crumbs(vTile,.011,.13,0.), club_ = crumbs(vTile+7.3,.014,.07,3.7);
          vec2 tile_ = floor(vTile), edge_ = .5-abs(fract(vTile)-.5);
          diffuseColor.rgb *= .94+.12*fract(sin(dot(tile_,vec2(12.9,78.2)))*437.5);
          diffuseColor.rgb = mix(diffuseColor.rgb,vec3(.2+.16*light_.y),light_.x);
          diffuseColor.rgb = mix(diffuseColor.rgb,crumbTint,club_.x);
          vec2 wide_ = max(vec2(.0016),fwidth(vTile)*.7);
          vec2 seam_ = (1.-smoothstep(wide_*.5,wide_*1.5,edge_))*.0016/wide_;
          float gap_ = max(seam_.x,seam_.y);
          diffuseColor.rgb *= 1.-.6*gap_;`,
        )
        .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor += .2*gap_-.1*light_.x;");
  };
  m.customProgramCacheKey = () => "gym-tiles";
  return m;
}

/** Water that moves a little. `time` is in seconds. */
function waves(time: { value: number }) {
  const m = new T.MeshStandardMaterial({ color: 0x1f97a8, roughness: 0.06, metalness: 0, transparent: true, opacity: 0.8 });
  m.onBeforeCompile = (shader) => {
    shader.uniforms.tide = time;
    shader.vertexShader = "varying vec2 vPool;\n" + shader.vertexShader.replace("#include <begin_vertex>", "#include <begin_vertex>\nvPool=position.xz;");
    shader.fragmentShader =
      "uniform float tide; varying vec2 vPool;\n" +
      shader.fragmentShader.replace(
        "#include <normal_fragment_maps>",
        `vec2 slope = vec2(0.);
        for(int i=0;i<5;i++){
          float k = float(i), a = k*2.1+.4;
          vec2 way = vec2(cos(a),sin(a));
          slope += way*cos(dot(vPool,way)*(4.+k*3.1)+tide*(1.1+k*.37)+k*1.7)*(.034-.004*k);
        }
        normal = normalize(normal+(viewMatrix*vec4(slope.x,0.,slope.y,0.)).xyz);`,
      );
  };
  m.customProgramCacheKey = () => "gym-water";
  return m;
}

/** The room without anybody in it, and without its light. */
function furnish(plan: GymPlan, look: Look, palette: Palette, pixels: number, metal: T.Material) {
  const { level } = plan,
    { w: W, d: D, h: H } = plan.size,
    fine = level >= 3,
    best = level >= 4,
    main = ground(look.club);
  const power = { value: new T.Vector3(0, 0, 1) },
    nothing = new T.DataTexture(new Uint8Array(4), 1, 1);
  nothing.needsUpdate = true;
  const surfaces = { ...palette, ...palette.indoors({ coatRooms: power, printMap: { value: nothing }, printTone: { value: tone(0xffffff) } }) },
    s = new Structure(surfaces, 0.03 + 0.3 * look.worn);
  const { box: b, use, pipe } = s;
  const lamps: Glow[] = [],
    feet: Parameters<typeof contact>[0] = [];
  const prints: T.Texture[] = [];
  function print(map: T.Texture, geometry: T.BufferGeometry, rough = 0.62) {
    prints.push(map);
    s.root.add(new T.Mesh(geometry, new T.MeshStandardMaterial({ map, roughness: rough, metalness: 0 })));
  }

  // ---------------------------------------------------------- floor and walls
  s.root.add(new T.Mesh(new T.PlaneGeometry(2 * W, 2 * D).rotateX(-Math.PI / 2), tiles(fine ? 0x2a2c2f : 0x45494b, main)));
  const upper = best ? 0xa6acb0 : fine ? 0xb9bab4 : 0xc9c5b6,
    dark = best ? 0x2a2f35 : 0x4a5258;
  s.noShadow(() => {
    use(fine ? "render" : "brick");
    for (const e of [-1, 1]) {
      b(0, H / 2, e * (D + 0.075), 2 * W + 0.3, H, 0.15, upper);
      b(e * (W + 0.075), H / 2, 0, 0.15, H, 2 * D + 0.3, upper);
    }
    use("paint");
    // A band of the club's colour all round, at the height of the shoulders
    const [low, tall] = fine ? [0.55, 1.1] : [0.5, 1.0];
    for (const e of [-1, 1]) {
      b(0, low, e * (D - 0.006), 2 * W, tall, 0.012, dark);
      b(e * (W - 0.006), low, 0, 0.012, tall, 2 * D, dark);
      b(0, low + tall / 2 + 0.04, e * (D - 0.008), 2 * W, 0.08, 0.016, main);
      b(e * (W - 0.008), low + tall / 2 + 0.04, 0, 0.016, 0.08, 2 * D, main);
    }
    use("rubber");
    for (const e of [-1, 1]) {
      b(0, 0.06, e * (D - 0.016), 2 * W, 0.12, 0.016, 0x17191b);
      b(e * (W - 0.016), 0.06, 0, 0.016, 0.12, 2 * D, 0x17191b);
    }
  });
  for (const f of plan.fixtures) {
    if (f.kind === "turf")
      s.noShadow(() => {
        const [wide, long] = f.size;
        use("fabric");
        b(f.x, 0.0015, f.z, wide, 0.005, long, tone(main, 0.85));
        use("paint");
        for (let z = 0.4; z < long - 0.2; z += 0.75) b(f.x, 0.0045, f.z - long / 2 + z, Math.round(z / 0.75) % 4 ? wide * 0.3 : wide * 0.76, 0.001, 0.045, 0xe7e7e0);
      });
    if (f.kind === "platform")
      s.noShadow(() => {
        use("timber");
        b(f.x, 0.001, f.z, 1.15, 0.006, 1.9, 0xa47b4f);
        use("rubber");
        for (const e of [-1, 1]) b(f.x + e * 0.94, 0.001, f.z, 0.7, 0.006, 1.9, 0x1b1c1e);
        use("steel");
        for (const e of [-1, 1]) b(f.x + e * 1.3, 0.002, f.z, 0.03, 0.01, 1.96, 0x8d9296);
      });
  }

  // ---------------------------------------------------------- ceiling and lamps
  const rows = best ? 4 : 3,
    cols = Math.round(W / 2.1);
  s.noShadow(() => {
    use(best ? "paint" : "render");
    b(0, H + 0.1, 0, 2 * W + 0.3, 0.2, 2 * D + 0.3, best ? 0x4b5055 : 0xcfcdc4);
  });
  if (best) {
    use("steel");
    for (let i = 0; i < 5; i++) b(0, H - 0.1, (i - 2) * (D / 2.2), 2 * W, 0.18, 0.09, 0x5d6266);
    s.noShadow(() => pipe([-W, H - 0.34, D * 0.42], [W, H - 0.34, D * 0.42], 0.17, 0x9aa0a3));
  }
  const hang = best ? H - 0.42 : H - 0.03,
    long = best ? 1.9 : 1.25,
    wide = best ? 0.14 : 0.3;
  for (let i = 0; i < cols; i++)
    for (let j = 0; j < rows; j++) {
      const [x, z] = [((i + 0.5) / cols - 0.5) * 2 * W, ((j + 0.5) / rows - 0.5) * 2 * D];
      s.noShadow(() => {
        use("paint");
        b(x, hang + 0.03, z, long + 0.04, 0.05, wide + 0.04, best ? 0x1b1d20 : 0xe9e8e2);
        s.lamp(0.9, x, hang, z, long, 0.016, wide, 0xfff4e6);
        if (best) for (const e of [-1, 1]) pipe([x + e * long * 0.4, hang + 0.05, z], [x + e * long * 0.4, H, z], 0.004, 0x1b1d20);
      });
      for (const k of [-0.25, 0.25]) {
        const area = (long * wide) / 2;
        lamps.push({ at: new T.Vector3(x + k * long, hang - 0.014, z), way: new T.Vector3(0, -1, 0), area, tone: tone(0xfff4e6, ((4.9 * W * D) / (cols * rows) / 2 / area) * (H / 3) ** 0.7 * (best ? 0.95 : 0.62)) });
      }
    }
  // Daylight through a band of frosted glass, high up on the left and above the racks
  const panes = (from: number, to: number, place: (u: number, y: number, off: number) => Point, way: Point, turn: boolean) => {
    const n = Math.round((to - from) / 1.5),
      size = (to - from) / n,
      high = best ? 0.85 : 0.6,
      y = H - 0.32 - high / 2 - (best ? 0.25 : 0);
    for (let i = 0; i < n; i++) {
      const u = from + (i + 0.5) * size;
      s.noShadow(() => {
        const [fx, fy, fz] = place(u, y, 0.012);
        use("paint");
        b(fx, fy, fz, turn ? 0.03 : size, high + 0.1, turn ? size : 0.03, 0x2b2f33);
        const [x, yy, z] = place(u, y, 0.024);
        s.lamp(0.75, x, yy, z, turn ? 0.02 : size - 0.08, high, turn ? size - 0.08 : 0.02, 0xdfeaff);
      });
      lamps.push({ at: new T.Vector3(...place(u, y, 0.06)), way: new T.Vector3(...way), area: (size - 0.08) * high, tone: tone(0xdbe7ff, 1.5) });
    }
  };
  if (fine) panes(1.6 - D, D - 0.6, (u, y, off) => [off - W, y, u], [1, 0, 0], true);

  // ---------------------------------------------------------- walls with something on them
  const sign = { w: Math.min(W * 1.1, 8), h: fine ? 0.92 : 0.62 },
    left = -W + sign.w / 2 + 0.5,
    signY = fine ? H - 0.35 - sign.h / 2 - (best ? 0.25 : 0) : H - 0.28 - sign.h / 2;
  print(banner(look, main, pixels, sign.w, sign.h), new T.PlaneGeometry(sign.w, sign.h).translate(left, signY, -D + 0.014), 0.7);
  if (fine && look.readings.length) {
    const size = best ? 2.3 : 1.7,
      at = { x: left + sign.w / 2 + 0.55 + size / 2, y: signY - 0.08 };
    use("paint");
    b(at.x, at.y, -D + 0.035, size + 0.07, size * 0.5625 + 0.07, 0.06, 0x0e1013);
    const map = screen(look, main);
    prints.push(map);
    const mesh = new T.Mesh(new T.PlaneGeometry(size, size * 0.5625).translate(at.x, at.y, -D + 0.067), new T.MeshBasicMaterial({ map, color: 0xc8c8c8 }));
    s.root.add(mesh);
  }
  // The door on the right, near the one who looks in
  s.noShadow(() => {
    const z = D - 1.1;
    use("paint");
    b(W - 0.02, 1.07, z, 0.05, 2.18, 1.12, 0x24282c);
    b(W - 0.035, 1.05, z, 0.04, 2.08, 0.98, tone(main, 0.9));
    use("steel");
    b(W - 0.058, 1.05, z - 0.38, 0.008, 0.4, 0.04, 0xb9bfc2);
  });

  // ---------------------------------------------------------- water
  const tide = { value: 0 },
    wet: T.Mesh[] = [],
    sea = waves(tide);
  const pool = plan.fixtures.find((f) => f.kind === "pool");
  if (pool) {
    const { x, z, size: [pw, pd] } = pool,
      wall = 0.16;
    use("tile");
    const tile = 0xbfd9dc;
    b(x, rim / 2, z + pd / 2 - wall / 2, pw, rim, wall, tile);
    b(x, rim / 2, z - pd / 2 + wall / 2, pw, rim, wall, tile);
    for (const e of [-1, 1]) b(x + e * (pw / 2 - wall / 2), rim / 2, z, wall, rim, pd - 2 * wall, tile);
    b(x, 0.35, z, pw - 2 * wall, 0.03, pd - 2 * wall, 0x69b3bd);
    s.noShadow(() => {
      // Lanes of darker tiles, and lights under the water
      for (let i = 1; i < 4; i++) b(x - pw / 2 + (i * pw) / 4, 0.368, z, 0.09, 0.006, pd - 0.6, 0x2b6d86);
      for (let i = 0; i < 4; i++) s.lamp(0.8, x + (i - 1.5) * (pw / 4.4), 0.62, z - pd / 2 + wall + 0.006, 0.16, 0.08, 0.012, 0xbff4ff);
      use("concrete");
      for (const e of [-1, 1]) {
        b(x, rim + 0.015, z + e * (pd / 2 - 0.1), pw + 0.06, 0.03, 0.26, 0xd9dcda);
        b(x + e * (pw / 2 - 0.1), rim + 0.015, z, 0.26, 0.03, pd - 0.3, 0xd9dcda);
      }
    });
    for (let i = 0; i < 4; i++) lamps.push({ at: new T.Vector3(x + (i - 1.5) * (pw / 4.4), rim + 0.06, z), way: new T.Vector3(0, 1, 0), area: (pw * pd) / 5, tone: tone(0x5fc9d8, 0.55) });
    const sheet = new T.Mesh(new T.PlaneGeometry(pw - 2 * wall, pd - 2 * wall).rotateX(-Math.PI / 2), sea);
    sheet.position.set(x, water, z);
    wet.push(sheet);
    // Steps up to it on the left, with a rail, and rails where somebody climbs in
    const step = x - pw / 2 - 0.3;
    use("timber");
    for (const [i, y] of [0.25, 0.5, 0.75].entries()) b(step - 0.28 * (2 - i) + 0.12, y / 2, z + pd / 2 - 0.55, 0.3, y, 0.85, 0x6b5240);
    use("steel");
    const chrome = 0xc9cdd0;
    for (const e of [-1, 1]) {
      const at = z + pd / 2 - 0.55 + e * 0.42;
      pipe([step - 0.5, 0, at], [step - 0.5, 1.05, at], 0.02, chrome);
      pipe([step - 0.5, 1.05, at], [x - pw / 2 + 0.05, 1.85, at], 0.02, chrome);
      pipe([x - pw / 2 + 0.05, 1.85, at], [x - pw / 2 + 0.45, 1.7, at], 0.02, chrome);
      pipe([x - pw / 2 + 0.45, 1.7, at], [x - pw / 2 + 0.45, 0.6, at], 0.02, chrome);
    }
    feet.push([x, z + pd / 2 + 0.05, pw + 0.2, 0.5]);
  }
  for (const f of plan.fixtures)
    if (f.kind === "tub") {
      const disc = new T.Mesh(new T.CircleGeometry(tubWater.radius + 0.02, 40).rotateX(-Math.PI / 2), sea);
      disc.position.set(f.x, tubWater.height, f.z);
      wet.push(disc);
    }

  // ---------------------------------------------------------- the machines, towels and balls
  const scene = new T.Scene();
  s.finish(scene);
  wet.forEach((m) => scene.add(m));
  const still = new T.Mesh(fittings(plan.fixtures, { frame: best ? 0x1d2024 : fine ? 0x30363c : 0x6c7378, main }, ["rack", "bench", "bike", "rower", "tower", "dumbbells", "table", "mat", "tub", "sled", "boxes"]), metal);
  still.castShadow = true;
  scene.add(still);
  for (const { kind, x, z, yaw, size: [fw, fd] } of plan.fixtures) {
    if (kind === "pool" || flat.includes(kind)) continue;
    const side = Math.abs(Math.sin(yaw)) > 0.5;
    feet.push([x, z, (side ? fd : fw) * 1.02, (side ? fw : fd) * 1.02]);
  }
  scene.traverse((o) => o instanceof T.Mesh && o.castShadow && o.layers.enable(casts));
  const under = contact(feet);
  (under.material as T.MeshBasicMaterial).opacity = 0.45;
  scene.add(under);
  return { scene, lamps, power: power.value, nothing, prints, tide, upper, dark };
}

/** How the room looks through a camera. */
const grade = { exposure: 1.66, saturation: 1.03, lift: [0.001, 0.002, 0.004], gain: [1, 1, 1.015] };

/**
 * The gym with its light. `people` and what they move get its light too, but are not there while it is worked out.
 * `metal` is
 * for the machines. The caller releases the scene, and `dispose` frees the rest.
 */
export async function gymRoom(renderer: T.WebGLRenderer, plan: GymPlan, look: Look, palette: Palette, budget: EstateBudget, people: T.Object3D, metal: T.Material, wanted: () => boolean) {
  const { scene, lamps, power, nothing, prints, tide, upper, dark } = furnish(plan, look, palette, budget.maps >= 1024 ? 2048 : 1024, metal),
    { w: W, d: D, h: H } = plan.size,
    light = roomLight(renderer, budget, new T.Vector3(2 * W, H, 2 * D), {
      box: new T.Box3(new T.Vector3(-W, 0, -D), new T.Vector3(W, H, D)),
      eye: new T.Vector3(0, 1.7, 0.6),
    });
  scene.add(people);
  const materials = new Set<T.Material>();
  scene.traverse((o) => o instanceof T.Mesh && materials.add(o.material));
  for (const material of materials) if (material instanceof T.MeshStandardMaterial) light.lit(material);

  const faces: Glow[] = [];
  const face = (at: Point, way: Point, area: number, colour: T.ColorRepresentation) => faces.push({ at: new T.Vector3(...at), way: new T.Vector3(...way), area, tone: tone(colour) });
  const [nx, nz] = [4, 3],
    [sx, sz] = [(2 * W) / nx, (2 * D) / nz];
  for (let i = 0; i < nx; i++)
    for (let j = 0; j < nz; j++) {
      const [x, z] = [(i + 0.5) * sx - W, (j + 0.5) * sz - D];
      face([x, 0.3, z], [0, 1, 0], sx * sz, 0x4b4e51);
      face([x, H - 0.45, z], [0, -1, 0], sx * sz, plan.level >= 4 ? 0x50555a : 0xc8c6bd);
    }
  const wall = new T.Color(upper).lerp(new T.Color(dark), 0.35);
  for (let i = 0; i < nx; i++) for (const e of [-1, 1]) face([(i + 0.5) * sx - W, H / 2, e * (D - 0.2)], [0, 0, -e], sx * H, wall);
  for (let j = 0; j < nz; j++) for (const e of [-1, 1]) face([e * (W - 0.2), H / 2, (j + 0.5) * sz - D], [-e, 0, 0], sz * H, wall);

  await light.compiled(scene);
  if (wanted()) {
    light.light(scene, lamps, faces, H - 0.5);
    // In the reflections the lamps are as strong as they are. To the eye they are only white.
    power.z = 16;
    people.visible = false;
    light.mirror(scene);
    people.visible = true;
    power.z = 1.3;
    await light.compiled(scene);
  }
  return {
    scene,
    grade,
    /** Moves the water. */
    tide(seconds: number) {
      tide.value = seconds;
    },
    dispose() {
      nothing.dispose();
      prints.forEach((map) => map.dispose());
      light.dispose();
    },
  };
}
