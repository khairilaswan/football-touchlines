import * as T from "three";
import { shade } from "../../components/art";
import { maps } from "../../screens/career/live/three/art";
import { contactShadows } from "../../screens/career/live/three/contactShadows";
import { daylight } from "../../screens/career/live/three/daylight";
import { gradeFor } from "../../screens/career/live/three/lens";
import { lights } from "../../screens/career/live/three/lighting";
import { grass, turfMaterial } from "../../screens/career/live/three/pitch";
import type { Budget } from "../../screens/career/live/three/quality";
import { randomStream, texture } from "../../screens/career/live/three/surfaces";
import { release } from "../../screens/career/live/dressing/room";

// Where a kit is looked at: a photo studio, and the pitch of a match by day
// and under the lamps, lit exactly as the match lights it.

export type Light = "studio" | "day" | "night";

export interface Place {
  scene: T.Scene;
  /** Where the man in the middle stands. He looks along +z. */
  at: T.Vector3;
  grade: ReturnType<typeof gradeFor>;
  glow: number;
  /** A shallow lens, which leaves the stands in a blur. */
  shallow: boolean;
  /** Before each picture: the soft shadows at the boots. */
  settle(): void;
  dispose(): void;
}
type Shadows = Parameters<typeof contactShadows>;
/** No sun and no lamps: only the soft shadow right under a boot. */
const indoors = { sun: 0, lamps: 0, direction: new T.Vector3(0, 1, 0), places: [] } as unknown as Shadows[4];

/** What a photographer hangs around a model: two tall soft boxes, one above, and grey all around. */
function softBoxes() {
  const w = 128,
    h = 64,
    pixels = new Uint16Array(w * h * 4),
    box = (v: number, at: number, half: number) => 1 - T.MathUtils.smoothstep(Math.abs(v - at), half * 0.7, half);
  for (let row = 0; row < h; row++)
    for (let col = 0; col < w; col++) {
      // Towards +z is a quarter of the way round.
      const round = (col + 0.5) / w,
        up = ((row + 0.5) / h - 0.5) * 2,
        light = 0.2 + 0.24 * (up + 1) + 5.4 * box(round, 0.12, 0.05) * box(up, 0.2, 0.42) + 3.4 * box(round, 0.4, 0.045) * box(up, 0.15, 0.45) + 2.6 * box(up, 0.86, 0.16);
      const k = (row * w + col) * 4;
      pixels[k] = T.DataUtils.toHalfFloat(light * 1.01);
      pixels[k + 1] = T.DataUtils.toHalfFloat(light);
      pixels[k + 2] = T.DataUtils.toHalfFloat(light * 1.015);
      pixels[k + 3] = T.DataUtils.toHalfFloat(1);
    }
  const map = new T.DataTexture(pixels, w, h, T.RGBAFormat, T.HalfFloatType);
  map.mapping = T.EquirectangularReflectionMapping;
  map.magFilter = map.minFilter = T.LinearFilter;
  map.colorSpace = T.LinearSRGBColorSpace;
  map.needsUpdate = true;
  return map;
}

/** A floor that bends up into the wall, so that there is no corner to see. */
function backdrop() {
  const way: [z: number, y: number][] = [[9, 0]];
  for (let i = 0; i <= 20; i++) {
    const a = (i / 20) * (Math.PI / 2);
    way.push([-2.6 - 3.4 * Math.sin(a), 3.4 * (1 - Math.cos(a))]);
  }
  way.push([-6, 11]);
  const wide = 48,
    across = 24,
    flat = new T.PlaneGeometry(1, 1, across, way.length - 1),
    { position } = flat.attributes,
    colours = new Float32Array(position.count * 3),
    near = new T.Color("#a3a9b2").convertSRGBToLinear(),
    far = new T.Color("#4c525c").convertSRGBToLinear(),
    mixed = new T.Color();
  for (let i = 0; i < position.count; i++) {
    const row = Math.floor(i / (across + 1)),
      x = ((i % (across + 1)) / across - 0.5) * wide,
      [z, y] = way[row];
    position.setXYZ(i, x, y, z);
    // Brightest behind his shoulders.
    mixed.copy(near).lerp(far, T.MathUtils.smoothstep(Math.hypot(x * 0.8, (y - 1.4) * 1.15, Math.max(0, z) * 0.7), 0.6, 8));
    colours.set([mixed.r, mixed.g, mixed.b], i * 3);
  }
  flat.setAttribute("color", new T.BufferAttribute(colours, 3));
  flat.computeVertexNormals();
  return flat;
}

export function photoStudio(q: Budget, men: T.SkinnedMesh[]): Place {
  const scene = new T.Scene(),
    floor = new T.Mesh(backdrop(), new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.94, envMapIntensity: 0.35, side: T.DoubleSide }));
  floor.receiveShadow = true;
  const lamp = (colour: number, power: number, x: number, y: number, z: number) => {
    const light = new T.DirectionalLight(colour, power);
    light.position.set(x, y, z);
    scene.add(light, light.target);
    return light;
  };
  const key = lamp(0xfff5ea, 2.5, -2, 4.4, 4);
  lamp(0xe3ecff, 1.05, 2.6, 1.5, 3.4);
  // Two from behind draw a bright line along the shoulders and the sleeves.
  lamp(0xffffff, 1.5, 3.2, 3, -3.4);
  lamp(0xffffff, 1.2, -3.4, 2.6, -3.2);
  if (q.shadow) {
    key.castShadow = true;
    key.shadow.mapSize.setScalar(Math.min(2048, q.shadow));
    Object.assign(key.shadow.camera, { left: -2.9, right: 2.9, top: 2.3, bottom: -2.3, near: 1, far: 13 });
    key.shadow.camera.updateProjectionMatrix();
    key.shadow.bias = -0.0003;
    key.shadow.normalBias = 0.008;
    key.shadow.radius = 5;
  }
  scene.add(floor, new T.HemisphereLight(0xeef3fb, 0x8a8d92, q.detail ? 0.45 : 1.3));
  scene.background = new T.Color("#4c525c");
  const around = q.detail ? softBoxes() : null;
  scene.environment = around;
  scene.environmentIntensity = 0.62;
  return {
    ...{ scene, at: new T.Vector3(), glow: 0.02, shallow: false },
    grade: { exposure: 1, saturation: 1, lift: [0, 0, 0], gain: [1, 1, 1] },
    settle: contactShadows(scene, men, [], [], indoors, true),
    dispose() {
      around?.dispose();
      release(scene);
    },
  };
}

/** The far stand as the lens of a close shot sees it: colours, no faces. */
function farStand(home: string, second: string, night: boolean) {
  const [w, h, tall] = [1536, 288, 17],
    m = h / tall,
    random = randomStream(611),
    skins = ["#c99a7c", "#8d5b3e", "#e0b596", "#5b3a29", "#d3a587"],
    coats = ["#1d222b", "#2b313c", "#454c58", "#7c828b", "#e6e4de", "#263a5e", "#5b2c2f"],
    any = <V>(list: V[]) => list[Math.floor(random() * list.length)];
  const sharp = texture(w, h, (g) => {
    const y = (metres: number) => h - metres * m;
    g.fillStyle = night ? "#0b0f16" : "#39414c";
    g.fillRect(0, 0, w, h);
    // Boards along the pitch, in the colours of the club.
    for (let i = 0; i < 16; i++) {
      const colour = i % 2 ? home : second;
      g.fillStyle = colour;
      g.fillRect((i * w) / 16, y(1), w / 16, m);
      g.fillStyle = i % 2 ? second : home;
      g.fillRect(((i + 0.22) * w) / 16, y(0.66), (w / 16) * 0.56, 0.3 * m);
    }
    g.fillStyle = night ? "#232a33" : "#8b9199";
    g.fillRect(0, y(1.9), w, 0.9 * m);
    // Two decks full of people, row by row from the back.
    for (const [from, to] of [
      [8.4, 13.2],
      [1.9, 7.6],
    ]) {
      for (let row = to; row > from; row -= 0.42)
        for (let x = random() * 6; x < w; x += 0.56 * m) {
          if (random() < 0.05) continue;
          const at = x + (random() - 0.5) * 3,
            dim = 0.72 + 0.28 * ((to - row) / (to - from)) - random() * 0.16;
          g.globalAlpha = dim;
          g.fillStyle = random() < 0.42 ? home : random() < 0.3 ? second : any(coats);
          g.fillRect(at - 0.24 * m, y(row - 0.1), 0.48 * m, 0.56 * m);
          g.fillStyle = any(skins);
          g.beginPath();
          g.arc(at, y(row + 0.02), 0.125 * m, 0, 7);
          g.fill();
        }
      g.globalAlpha = 1;
      g.fillStyle = night ? "#3a4350" : "#a7adb4";
      g.fillRect(0, y(to + 0.75), w, 0.2 * m);
    }
    // The roof, and its lamps.
    const roof = g.createLinearGradient(0, y(tall), 0, y(13.6));
    roof.addColorStop(0, night ? "#1b222c" : "#c6ccd3");
    roof.addColorStop(0.35, night ? "#0a0e14" : "#59616c");
    roof.addColorStop(1, night ? "#151b24" : "#2c333c");
    g.fillStyle = roof;
    g.fillRect(0, 0, w, y(13.6));
    if (night) {
      g.fillStyle = "#ffffff";
      for (let x = 20; x < w; x += 46) g.fillRect(x, y(15.5), 22, 0.28 * m);
    }
  });
  // So few pixels that they blur into each other, also where the lens does not do that.
  const soft = texture(w / 4, h / 4, (g) => {
    g.imageSmoothingQuality = "high";
    g.drawImage(sharp.image as HTMLCanvasElement, 0, 0, w / 4, h / 4);
  });
  sharp.dispose();
  return soft;
}

/** One man on the pitch of a match, by day or under the lamps. */
export async function matchPlace(renderer: T.WebGLRenderer, q: Budget, night: boolean, men: T.SkinnedMesh[], club: [string, string], signal: AbortSignal): Promise<Place> {
  const [L, W] = [105, 68],
    scene = new T.Scene(),
    // On the edge of the centre circle, closer to the far side than to the near one.
    at = new T.Vector3(L / 2 + 1.4, 0, 21);
  const [blades] = await maps(renderer, signal, ["turf"]);
  if (signal.aborted) {
    blades.dispose();
    signal.throwIfAborted();
  }
  blades.colorSpace = T.NoColorSpace;
  blades.wrapS = blades.wrapT = T.MirroredRepeatWrapping;
  blades.anisotropy = [2, 4, 8, 16][q.detail];
  const match = { visuals: { kickoff: night ? 1215 : 900, date: "2026-10-17", floodlights: night ? "on" : "off" } } as Parameters<typeof daylight>[0],
    sun = lights(scene, L, W, daylight(match, "clear"), "clear", q, renderer);
  // The first picture already has all its shadows around him.
  sun(night ? 1230 : 915, at.x, at.z, { x: at.x, z: at.z, half: 6 });
  const clean = new T.DataTexture(new Uint8Array([0, 0, 0, 255]), 1, 1);
  clean.needsUpdate = true;
  const paint = grass(L, W, "clear", 96, false, Math.min(2048, q.turf)),
    lawn = turfMaterial(paint, { value: blades }, clean, L, W, "clear", undefined, [0, 0, 10, 16][q.detail]);
  if (!q.detail) lawn.color.setRGB(0.92, 1.14, 1.5);
  const turf = new T.Mesh(new T.PlaneGeometry(L + 16, W + 16), lawn);
  turf.rotation.x = -Math.PI / 2;
  turf.position.set(L / 2, 0, W / 2);
  turf.receiveShadow = true;
  const crowd = farStand(shade(club[0], night ? -0.1 : 0), club[1], night);
  crowd.colorSpace = T.SRGBColorSpace;
  // Bent around him, so that it fills the picture from every height of the camera.
  const radius = 31,
    bend = 2.5,
    stand = new T.Mesh(
      new T.CylinderGeometry(radius, radius, 17, 48, 1, true, Math.PI - bend / 2, bend).scale(-1, 1, 1),
      new T.MeshBasicMaterial({ map: crowd, side: T.DoubleSide, fog: false, color: new T.Color().setScalar(night ? 0.5 : 0.78) }),
    );
  stand.position.set(at.x, 8.5, at.z);
  scene.add(turf, stand);
  return {
    ...{ scene, at, grade: gradeFor(night, "clear"), glow: night ? 0.05 : 0.03, shallow: true },
    settle: contactShadows(scene, men, [], [], sun.state, !!q.shadow),
    dispose() {
      scene.environment?.dispose();
      for (const map of [blades, clean]) map.dispose();
      release(scene);
    },
  };
}
