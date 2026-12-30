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
  build(scene: T.Scene, floodlights?: T.Texture) {
    const quad = new T.PlaneGeometry();
    for (const [map, instances] of this.groups) {
      const lamp = map === floodlights;
      const material = new T.MeshBasicMaterial({ map, fog: !lamp });
      if (lamp) material.color.setRGB(6.2, 6.55, 7.1);
      const mesh = new T.InstancedMesh(quad, material, instances.length);
      instances.forEach((m, i) => mesh.setMatrixAt(i, m));
      scene.add(mesh);
      if (lamp) {
        // A single additive batch for light scattering around the lamps.
        const halo = texture(128, 64, (g) => {
          g.scale(2, 1);
          const falloff = g.createRadialGradient(32, 32, 0, 32, 32, 32);
          falloff.addColorStop(0, "#e2f3ff77");
          falloff.addColorStop(0.29, "#cde8ff32");
          falloff.addColorStop(0.65, "#b6d9ff0a");
          falloff.addColorStop(1, "#a2caff00");
          g.fillStyle = falloff;
          g.fillRect(0, 0, 64, 64);
        });
        const glow = new T.MeshBasicMaterial({
          name: "Floodlight_Halo",
          map: halo, transparent: true, depthWrite: false, blending: T.AdditiveBlending, fog: false,
        });
        const haze = new T.InstancedMesh(quad, glow, instances.length);
        const expand = new T.Matrix4().makeScale(1.96, 6.8, 1).setPosition(0, 0, 0.09);
        instances.forEach((m, i) => haze.setMatrixAt(i, m.clone().multiply(expand)));
        scene.add(haze);
      }
    }
  }
}

/** Batch structural steel, cabins, steps, seats and rails by material. */
export class Blocks {
  private transforms: T.Matrix4[] = [];
  private colours: T.Color[] = [];
  private paints: number[] = [];
  /** Light that reaches the boxes added next. It darkens them, but `userData.paints` of the mesh keeps the colour that was asked for. */
  light = 1;
  add(x: number, y: number, z: number, w: number, h: number, d: number, colour: T.ColorRepresentation, yaw = 0, roll = 0, pitch = 0) {
    const m = new T.Matrix4().makeRotationFromEuler(new T.Euler(pitch, yaw, roll, "YXZ"));
    m.scale(new T.Vector3(w, h, d));
    m.setPosition(x, y, z);
    this.transforms.push(m);
    const paint = new T.Color(colour);
    this.paints.push(paint.getHex());
    this.colours.push(paint.multiplyScalar(this.light));
  }
  build(parent: T.Object3D, lit = false) {
    if (!this.transforms.length) return;
    const mesh = new T.InstancedMesh(new T.BoxGeometry(), lit ? new T.MeshLambertMaterial() : new T.MeshBasicMaterial(), this.transforms.length);
    this.transforms.forEach((m, i) => {
      mesh.setMatrixAt(i, m);
      mesh.setColorAt(i, this.colours[i]);
    });
    mesh.userData.paints = this.paints;
    parent.add(mesh);
    return mesh;
  }
}
