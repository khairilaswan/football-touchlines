import * as T from "three";
import { Structure, wearOf } from "./architecture";
import type { Palette } from "./materials";
import type { Plan } from "./plan";
import { texture } from "../../screens/career/live/three/surfaces";

// Loaded for the indoor stop only. Share a kit-number atlas and a single
// instanced batch for all lockers, seats, lights and fittings.
export function dressingRoom(plan: Plan, palette: Palette) {
  const plot = plan.lots.find((a) => a.row.kind === "locker_room")!,
    locker = plot.row;
  const scene = new T.Scene(),
    s = new Structure(palette, wearOf(plot)),
    { box: b, use } = s;
  const wood = locker.level >= 3 ? 0x805740 : 0xada399;
  const cladding = locker.condition < 48 ? 0x797775 : 0x253950;
  const pale = 0xe1e2dc;
  const numbers = texture(1024, 512, (ctx) => {
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.font = "bold 98px sans-serif";
    ctx.fillStyle = new T.Color(plan.primary).getHSL({ h: 0, s: 0, l: 0 }).l > 0.6 ? "#101622" : "#ffffff";
    for (let i = 0; i < 18; i++) ctx.fillText(String(i + 1), 64 + 128 * (i % 8), 64 + 128 * Math.floor(i / 8), 110);
  });
  const letters = new T.MeshBasicMaterial({ map: numbers, transparent: true, depthWrite: false });
  use("render");
  b(0, -0.12, 0, 12, 0.24, 9, 0x333d48);
  b(0, 3.56, 0, 12, 0.18, 9, pale);
  use("rubber");
  for (let i = -6; i < 6; i++) for (let j = -4; j <= 4; j++) b(i + 0.5, 0, j, 0.99, 0.015, 0.99, (i + j) % 2 === 0 ? 0x63707b : 0x606c76);
  use("paint");
  for (const e of [-1, 1]) {
    b(0, 1.75, e * 4.5, 12, 3.5, 0.14, cladding);
    b(e * 6, 1.75, 0, 0.14, 3.5, 9, cladding);
    b(0, 2.87, e * 4.38, 12, 0.07, 0.13, plan.secondary);
    b(e * 5.88, 2.87, 0, 0.13, 0.07, 9, plan.secondary);
    for (let j = -1; j <= 1; j++) {
      b(j * 3, 3.43, e * 1.9, 2.7, 0.11, 0.43, 0xffffff);
      b(j * 3, 3.37, e * 1.9, 2.5, 0.02, 0.32, 0xfffae8);
    }
  }
  for (let i = 0; i < 18; i++) {
    const angle = i < 8 ? 0 : i < 13 ? Math.PI / 2 : -Math.PI / 2;
    const x = i < 8 ? (i - 3.5) * 1.21 : i < 13 ? -5.85 : 5.85;
    const z = i < 8 ? -4.32 : (((i - 8) % 5) - 2) * 1.21;
    const cell = (u: number, y: number, d: number, w: number, h: number, depth: number, c: T.ColorRepresentation, r = 0) =>
      b(x + Math.cos(angle) * u + Math.sin(angle) * d, y, z - Math.sin(angle) * u + Math.cos(angle) * d, w, h, depth, c, angle, r);
    use("timber");
    cell(0, 1.35, 0, 1.19, 2.64, 0.13, wood);
    for (const k of [-1, 1]) {
      use("timber");
      cell(k * 0.59, 1.35, 0.29, 0.052, 2.66, 0.66, wood);
      use("fabric");
      cell(k * 0.28, 1.89, 0.31, 0.18, 0.29, 0.16, plan.primary, k * 0.55);
      cell(k * 0.33, 1.78, 0.31, 0.19, 0.035, 0.17, plan.secondary, k * 0.55);
      cell(k * 0.12, 0.106, 0.65, 0.18, 0.122, 0.33, 0x152232);
    }
    use("paint");
    cell(0, 2.58, 0.3, 1.15, 0.12, 0.7, cladding);
    use("steel");
    cell(0, 2.21, 0.23, 1.14, 0.035, 0.035, 0xc4cccd);
    cell(0, 2.11, 0.25, 0.04, 0.21, 0.04, 0x20292e);
    use("fabric");
    cell(0, 1.61, 0.31, 0.53, 0.81, 0.14, plan.primary);
    cell(0, 2, 0.37, 0.19, 0.053, 0.044, plan.secondary);
    use("timber");
    cell(0, 0.44, 0.48, 1.15, 0.12, 0.92, wood);
    use(locker.level >= 2 ? "fabric" : "timber");
    cell(0, 0.53, 0.64, 1.11, 0.13, 0.56, locker.level >= 2 ? plan.primary : wood);
    use("paint");
    cell(0, 0.92, 0.12, 1.1, 0.57, 0.065, cladding);
    cell(0, 2.62, 0.66, 1.12, 0.022, 0.04, 0xfff1cc);
    const g = new T.PlaneGeometry(0.34, 0.36),
      uv = g.getAttribute("uv");
    for (let k = 0; k < uv.count; k++) uv.setXY(k, ((i % 8) + uv.getX(k)) / 8, 1 - (Math.floor(i / 8) + 1 - uv.getY(k)) / 4);
    const panel = new T.Mesh(g, letters);
    panel.position.set(x + Math.sin(angle) * 0.391, 1.69, z + Math.cos(angle) * 0.391);
    panel.rotation.y = angle;
    s.root.add(panel);
  }
  s.sign(plan.club, 0, 3.15, -4.35, 5.6, 0.49, plan.primary);
  b(0, 1.77, 4.3, 4.1, 2.57, 0.13, 0xe8efec);
  b(0, 1.75, 4.15, 3.26, 2.07, 0.12, 0x208058);
  b(0, 1.75, 4.08, 0.032, 2, 0.01, pale);
  for (const e of [-1, 1]) {
    use("timber");
    b(3.9 * e, 1.34, 4.34, 1.7, 2.67, 0.22, wood);
    use("paint");
    b(3.9 * e, 1.74, 4.18, 1.17, 0.58, 0.07, 0x17334b);
    for (let j = 0; j < 11; j++) {
      b(
        e * (j === 0 ? 1.48 : j <= 4 ? 1.05 : j <= 7 ? 0.67 : 0.25),
        1.75 + (j === 0 ? 0 : j <= 4 ? (j - 2.5) * 0.47 : (((j - 2) % 3) - 1) * 0.57),
        4.06,
        0.094,
        0.094,
        0.05,
        e === 1 ? plan.primary : 0xf5dfbb,
      );
    }
  }
  s.finish(scene);
  scene.add(new T.HemisphereLight(0xfffafa, 0xc9d8ef, 1.9));
  for (const x of [-3, 3]) {
    const fill = new T.PointLight(0xffefd8, 12, 10);
    fill.position.set(x, 2.96, -1.44);
    scene.add(fill);
  }
  return scene;
}
