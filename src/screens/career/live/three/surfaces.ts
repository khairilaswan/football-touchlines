import * as T from "three";

/** Isolated, seeded visual variation. Never consume the simulation RNG. */
export function randomStream(seed: number) {
  return () => {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
}
export function texture(w: number, h: number, paint: (g: CanvasRenderingContext2D) => void) {
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas textures unavailable");
  paint(ctx);
  const map = new T.CanvasTexture(canvas);
  map.colorSpace = T.SRGBColorSpace;
  map.anisotropy = 8;
  return map;
}

export function panel(parent: T.Object3D, map: T.Texture, w: number, h: number, x: number, y: number, z: number, yaw = 0) {
  const mesh = new T.Mesh(new T.PlaneGeometry(w, h), new T.MeshBasicMaterial({ map }));
  mesh.position.set(x, y, z);
  mesh.rotation.y = yaw;
  parent.add(mesh);
  return mesh;
}

/** Batch structural steel, cabins, steps, seats and rails by material. */
export class Blocks {
  private transforms: T.Matrix4[] = [];
  private colours: T.Color[] = [];
  add(x: number, y: number, z: number, w: number, h: number, d: number, colour: T.ColorRepresentation, yaw = 0, roll = 0, pitch = 0) {
    const m = new T.Matrix4().makeRotationFromEuler(new T.Euler(pitch, yaw, roll, "YXZ"));
    m.scale(new T.Vector3(w, h, d));
    m.setPosition(x, y, z);
    this.transforms.push(m);
    this.colours.push(new T.Color(colour));
  }
  build(parent: T.Object3D, lit = false) {
    if (!this.transforms.length) return;
    const mesh = new T.InstancedMesh(
      new T.BoxGeometry(),
      lit ? new T.MeshLambertMaterial() : new T.MeshBasicMaterial(),
      this.transforms.length,
    );
    this.transforms.forEach((m, i) => {
      mesh.setMatrixAt(i, m);
      mesh.setColorAt(i, this.colours[i]);
    });
    parent.add(mesh);
    return mesh;
  }
}

// Let Vite fingerprint the offline assets. Decode before the first render so
// a paused replay never shows empty textures or needs a second render loop.
export async function loadStadiumArt() {
  const [crowd, faces, turf] = await Promise.all(
    [
      new URL("./maps/crowd.webp", import.meta.url),
      new URL("./maps/faces.webp", import.meta.url),
      new URL("./maps/turf.webp", import.meta.url),
    ].map(async (url) => {
      const image = new Image();
      image.src = url.href;
      await image.decode();
      return image;
    }),
  );
  return { crowd, faces, turf };
}
export type StadiumArt = Awaited<ReturnType<typeof loadStadiumArt>>;
