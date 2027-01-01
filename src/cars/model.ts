import * as T from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import type { CarModel } from "./cars";
import { finishes, hallFinishes, plain } from "./finishes";
import { looks } from "./looks";
import { surface, type Finish, type Shared } from "./surface";

// Puts a car together from its file. One half of the body and one wheel are stored, and the rest is their mirror image.

/** Parts of the cabin, which get brighter for somebody who sits in it. */
const cabin = new Set(["trim", "cab", "cab_text", "pedals", "off"]);
/** What the floor mirrors: nobody sees the seats in it. */
const outer = new Set(["body", "single", "driver", "plates", "wheel"]);

/** What the file says beside its shapes. */
interface Facts {
  lightTop: number;
  shadow?: { view: number; wide: number; long: number; half: [number, number] };
  /** Where the wheels stand: to the side, up, and both axles. */
  wheels?: [number, number, number, number];
  /** The steering wheel, the dials and the pedals are modelled around a driver who sits this far to the left. */
  driver?: number;
}
interface File {
  groups: Map<string, { name: string; mesh: T.Mesh }[]>;
  facts: Facts;
  shadow?: T.DataTexture;
}

async function read(url: string, signal: AbortSignal): Promise<File> {
  const response = await fetch(url, { signal });
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  const gltf = await new GLTFLoader().parseAsync(await response.arrayBuffer(), "");
  signal.throwIfAborted();
  const groups: File["groups"] = new Map(),
    facts = gltf.scene.userData as Facts,
    { shadow } = facts;
  gltf.scene.updateMatrixWorld(true);
  gltf.scene.traverse((o) => {
    if (!(o instanceof T.Mesh)) return;
    const name = (o.material as T.Material).name,
      node = (gltf.parser.associations.get(o)?.nodes ?? gltf.parser.associations.get(o.parent!)?.nodes)!,
      group = gltf.parser.json.nodes[node].name as string;
    (o.material as T.Material).dispose();
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group)!.push({ name, mesh: o });
  });
  const file: File = { groups, facts };
  if (shadow) {
    const bytes = new Uint8Array((await gltf.parser.getDependency("bufferView", shadow.view)) as ArrayBuffer);
    file.shadow = new T.DataTexture(bytes, shadow.wide, shadow.long, T.RedFormat);
    file.shadow.minFilter = T.LinearMipmapLinearFilter;
    file.shadow.magFilter = T.LinearFilter;
    file.shadow.generateMipmaps = true;
    file.shadow.needsUpdate = true;
  }
  return file;
}

export type CarFile = File;
export const readCar = (model: CarModel, signal: AbortSignal) => read(model.file, signal);
export const readHall = read;

/** The hall, without the car. */
export function buildHall(file: File, all: Shared) {
  const group = new T.Group();
  for (const meshes of file.groups.values())
    for (const { name, mesh } of meshes) {
      const copy = new T.Mesh(mesh.geometry, surface(all, hallFinishes[name] ?? plain, { floor: name === "floor" }));
      copy.scale.copy(mesh.getWorldScale(new T.Vector3()));
      copy.name = name;
      group.add(copy);
    }
  return group;
}

/** The hall in plain colours, for the picture of it that shines in the car. */
export function plainHall(file: File) {
  const group = new T.Group();
  for (const meshes of file.groups.values())
    for (const { name, mesh } of meshes) {
      const { colour, glow = [0, 0, 0] } = hallFinishes[name] ?? plain,
        copy = new T.Mesh(
          mesh.geometry,
          new T.ShaderMaterial({
            uniforms: { tone: { value: new T.Color(...colour) }, glow: { value: new T.Color(...glow) }, lightTop: { value: file.facts.lightTop } },
            side: T.DoubleSide,
            vertexShader: `attribute vec4 _light; uniform float lightTop; uniform vec3 tone, glow; varying vec3 vSeen;
              void main(){vSeen=glow+tone*_light.rgb*_light.rgb*_light.rgb*lightTop;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
            fragmentShader: "varying vec3 vSeen; void main(){gl_FragColor=vec4(vSeen,1.);}",
          }),
        );
      copy.scale.copy(mesh.getWorldScale(new T.Vector3()));
      group.add(copy);
    }
  return group;
}

/** The whole car. `right` puts the wheel on the right. */
export function buildCar(file: File, model: CarModel, all: Shared, drawn: Record<string, T.Texture>, right: boolean) {
  const { wheels = [0, 0, 0, 0], driver = 0 } = file.facts,
    car = new T.Group(),
    made = new Map<string, T.ShaderMaterial>(),
    own = looks[model.kind]?.finishes,
    hand = right ? -1 : 1;
  const finish = (name: string, inside: boolean) => {
    const key = name + inside;
    if (!made.has(key)) {
      const look: Finish = name === "paint" ? model.paint : (own?.[name] ?? finishes[name] ?? plain);
      made.set(key, surface(all, drawn[name] ? { ...look, picture: drawn[name] } : look, { cabin: inside, shell: !inside, rear: inside && name === "mirror" ? model.cabin : undefined }));
    }
    return made.get(key)!;
  };
  function put(group: string, { name, mesh }: { name: string; mesh: T.Mesh }, side = 1, at: readonly [number, number, number] = [0, 0, 0], geometry = mesh.geometry) {
    const copy = new T.Mesh(geometry, finish(name, cabin.has(group)));
    copy.scale.copy(mesh.getWorldScale(new T.Vector3()));
    copy.scale.x *= side;
    copy.position.set(...at);
    // Windows after everything that shows through them
    copy.renderOrder = name === "glass" ? 2 : copy.material.transparent ? 1 : 0;
    copy.userData.outer = outer.has(group);
    copy.name = `${group} ${name}`;
    car.add(copy);
  }
  for (const [group, parts] of file.groups)
    for (const part of parts)
      switch (group) {
        case "body":
        case "trim":
          put(group, part);
          put(group, part, -1);
          break;
        case "wheel":
          for (const side of [1, -1]) for (const z of wheels.slice(2)) put(group, part, side, [side * wheels[0], wheels[1], z]);
          break;
        case "driver":
        case "cab":
          put(group, part, hand);
          break;
        case "off":
          put(group, part, -hand);
          break;
        // The clutch stays on the left, whichever side somebody sits on.
        case "pedals":
          put(group, part, 1, [hand * driver, 0, 0]);
          break;
        case "cab_text":
          put(group, part, 1, [0, 0, 0], right ? across(part.mesh, driver) : undefined);
          break;
        default:
          put(group, part);
      }
  return car;
}

/**
 * Words must not turn into their mirror image. So what stands before the driver moves over to the other side as it is, and a sign
 * in the middle of the car goes along with its key.
 */
export function across(mesh: T.Mesh, driver: number) {
  const geometry = mesh.geometry.clone(),
    at = geometry.getAttribute("position"),
    wide = mesh.getWorldScale(new T.Vector3()).x;
  const moves = signs(geometry, wide).map(({ min, max, points }) => {
    const middle = (min[0] + max[0]) / 2;
    return { points, by: -2 * (middle > driver / 2 ? driver : middle) };
  });
  for (const { points, by } of moves) for (const i of points) at.setX(i, at.getX(i) + by / wide);
  geometry.boundingBox = geometry.boundingSphere = null;
  return geometry;
}

interface Sign {
  min: number[];
  max: number[];
  points: number[];
}

/** The pieces of a mesh, where pieces closer than a few millimetres count as one: the strokes of a letter, the letters of a word. */
function signs(geometry: T.BufferGeometry, scale: number, near = 0.006): Sign[] {
  const at = geometry.getAttribute("position"),
    index = geometry.getIndex()!,
    leader = Int32Array.from({ length: at.count }, (_, i) => i);
  const first = (i: number) => {
    while (leader[i] !== i) i = leader[i] = leader[leader[i]];
    return i;
  };
  for (let i = 0; i < index.count; i += 3) {
    const a = first(index.getX(i));
    leader[first(index.getX(i + 1))] = a;
    leader[first(index.getX(i + 2))] = a;
  }
  const pieces = new Map<number, Sign>();
  for (let i = 0; i < at.count; i++) {
    const p = [at.getX(i) * scale, at.getY(i) * scale, at.getZ(i) * scale],
      one = pieces.get(first(i)) ?? { min: [...p], max: [...p], points: [] };
    p.forEach((v, k) => {
      one.min[k] = Math.min(one.min[k], v);
      one.max[k] = Math.max(one.max[k], v);
    });
    one.points.push(i);
    pieces.set(first(i), one);
  }
  const found: Sign[] = [];
  for (let one of pieces.values()) {
    for (let k = found.length - 1; k >= 0; k--) {
      const other = found[k];
      if (!one.min.every((v, d) => v < other.max[d] + near && other.min[d] < one.max[d] + near)) continue;
      one = { min: one.min.map((v, d) => Math.min(v, other.min[d])), max: one.max.map((v, d) => Math.max(v, other.max[d])), points: one.points.concat(other.points) };
      found.splice(k, 1);
      // It is bigger now, and may reach one that it did not before
      k = found.length;
    }
    found.push(one);
  }
  return found;
}
