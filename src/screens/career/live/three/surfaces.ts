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

/** Share all boards with the same artwork in one instanced draw. */
export class Panels {
  private groups = new Map<T.Texture, T.Matrix4[]>();
  add(map: T.Texture, w: number, h: number, x: number, y: number, z: number, yaw: number) {
    const matrices = this.groups.get(map) ?? [];
    matrices.push(
      new T.Matrix4()
        .makeRotationY(yaw)
        .scale(new T.Vector3(w, h, 1))
        .setPosition(x, y, z),
    );
    this.groups.set(map, matrices);
  }
  build(scene: T.Scene) {
    const quad = new T.PlaneGeometry();
    for (const [map, instances] of this.groups) {
      const mesh = new T.InstancedMesh(quad, new T.MeshBasicMaterial({ map }), instances.length);
      instances.forEach((m, i) => mesh.setMatrixAt(i, m));
      scene.add(mesh);
    }
  }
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
    const mesh = new T.InstancedMesh(new T.BoxGeometry(), lit ? new T.MeshLambertMaterial() : new T.MeshBasicMaterial(), this.transforms.length);
    this.transforms.forEach((m, i) => {
      mesh.setMatrixAt(i, m);
      mesh.setColorAt(i, this.colours[i]);
    });
    parent.add(mesh);
    return mesh;
  }
}
