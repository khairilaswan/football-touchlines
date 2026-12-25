import * as T from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { Blocks, texture } from "./surfaces";

const pitch = 0.607;
export const reservedSeat = 5.5 * pitch;

// Sixteen seats per shelter. Leave the manager's place free, even with
// the full complement of fifteen substitutes.
export function substituteSeat(team: number, index: number, count: number) {
  const first = Math.min(15 - count, Math.floor((16 - count) / 2));
  let slot = first + index;
  if (slot >= (team ? 2 : 13)) slot++;
  return (slot - 7.5) * pitch;
}

/**
 * Returns local X offsets for seated dugout staff in seats not occupied by
 * the manager's reserved seat or any of the `subCount` substitutes.
 * Prioritises seats closest to the manager's end so coaches sit near the head coach.
 */
export function dugoutStaffSeats(team: number, subCount: number, staffCount: number): number[] {
  const clampedSubs = Math.max(0, Math.min(15, subCount));
  const reservedSlot = team ? 2 : 13;
  const occupied = new Set<number>([reservedSlot]);
  const first = Math.min(15 - clampedSubs, Math.floor((16 - clampedSubs) / 2));
  for (let i = 0; i < clampedSubs; i++) {
    let slot = first + i;
    if (slot >= reservedSlot) slot++;
    occupied.add(slot);
  }
  const free: number[] = [];
  for (let slot = 0; slot < 16; slot++) {
    if (!occupied.has(slot)) free.push(slot);
  }
  // Prefer seats closest to the manager's reserved seat (inward end of the shelter)
  free.sort((a, b) => Math.abs(a - reservedSlot) - Math.abs(b - reservedSlot) || a - b);
  return free.slice(0, Math.max(0, staffCount)).map((slot) => (slot - 7.5) * pitch);
}

interface Club {
  short_name: string;
  kit_primary: string;
  kit_secondary: string;
}

function upholstery(club: Club) {
  return texture(384, 768, (g) => {
    const base = new T.Color(0x202836);
    const leather = new T.Color(club.kit_primary).lerp(base, 0.72);
    const body = g.createLinearGradient(0, 0, 384, 0);
    for (const [at, light] of [[0, 0.35], [0.08, 1.3], [0.2, 0.57], [0.5, 0.95], [0.8, 0.57], [0.92, 1.3], [1, 0.35]])
      body.addColorStop(at, leather.clone().multiplyScalar(light).getStyle());
    g.fillStyle = body;
    g.fillRect(0, 0, 384, 768);
    g.fillStyle = "#00000042";
    for (let y = 214; y < 720; y += 7)
      for (let x = 85; x < 300; x += 7) g.fillRect(x + (y % 2) * 3, y, 2, 2);
    for (const flip of [false, true]) {
      g.save();
      if (flip) {
        g.translate(384, 0);
        g.scale(-1, 1);
      }
      g.beginPath();
      g.moveTo(66, 0);
      g.bezierCurveTo(16, 118, 83, 201, 80, 356);
      g.lineTo(64, 768);
      g.strokeStyle = "#090f18";
      g.lineWidth = 8;
      g.stroke();
      g.strokeStyle = club.kit_secondary;
      g.lineWidth = 2.5;
      g.stroke();
      g.translate(7, 0);
      g.strokeStyle = "#ffffff85";
      g.setLineDash([4, 4]);
      g.lineWidth = 1.4;
      g.stroke();
      g.restore();
    }
    g.fillStyle = "#f1f4f7";
    g.textAlign = "center";
    g.font = "italic 900 39px sans-serif";
    g.fillText(club.short_name.toUpperCase(), 192, 105, 194);
    g.fillStyle = club.kit_secondary;
    g.fillRect(151, 119, 82, 4);
  });
}

// Continuous rolled canopy with aluminium ribs, bolstered seats and a
// rubber floor. All seat backs for a team share a single mesh and map.
export function dugouts(scene: T.Scene, L: number, W: number, clubs: Club[], detail: number, sheltered: boolean) {
  const frame = new Blocks();
  const back = new RoundedBoxGeometry(0.56, 1.08, 0.16, detail >= 2 ? 3 : 1, 0.079);
  const { position, uv, normal } = back.attributes;
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i), y = position.getY(i);
    const edge = Math.abs(x) / 0.28;
    const head = T.MathUtils.smoothstep(y, 0.17, 0.49);
    position.setX(i, x * (1 - 0.22 * head));
    position.setZ(i, position.getZ(i) + y * 0.12 - edge ** 3 * 0.105);
    normal.setX(i, normal.getX(i) + Math.sign(x) * edge ** 2 * normal.getZ(i));
    uv.setXY(i, 0.5 - x / 0.56, 0.5 + y / 1.08);
  }
  back.normalizeNormals();
  const seat = new T.InstancedMesh(
    new RoundedBoxGeometry(0.566, 0.143, 0.54, 1, 0.067),
    new T.MeshStandardMaterial({ color: 0x212937, roughness: 0.68 }),
    32,
  );
  const matrix = new T.Matrix4();
  seat.receiveShadow = true;
  scene.add(seat);
  for (const [side, club] of clubs.entries()) {
    const x = L / 2 + (side ? 9.5 : -9.5);
    const chairs = new T.InstancedMesh(back, new T.MeshStandardMaterial({ map: upholstery(club), roughness: 0.59 }), 16);
    chairs.receiveShadow = true;
    scene.add(chairs);
    frame.add(x, 0.003, W + 4.36, 10, 0.006, 1.57, 0x242930);
    frame.add(x, 0.36, W + 4.42, 9.69, 0.1, 0.29, 0x111822);
    for (let i = 0; i < 16; i++) {
      const sx = x + pitch * (i - 7.5);
      chairs.setMatrixAt(i, matrix.makeTranslation(sx, 1.036, W + 4.65));
      seat.setMatrixAt(side * 16 + i, matrix.makeTranslation(sx, 0.46, W + 4.363));
      frame.add(sx, 0.18, W + 4.43, 0.091, 0.36, 0.18, 0x414852);
    }
    if (!sheltered) continue;
    const rail = 0xa2abb2;
    const path = new T.Shape();
    path.moveTo(3.63, 2.14);
    path.lineTo(4.66, 2.14);
    path.absarc(4.66, 1.65, 0.49, Math.PI / 2, 0, true);
    path.lineTo(5.15, 0.03);
    path.lineTo(5.10, 0.03);
    path.absarc(4.66, 1.65, 0.44, 0, Math.PI / 2, false);
    path.lineTo(3.63, 2.09);
    path.closePath();
    const shell = new T.Mesh(
      new T.ExtrudeGeometry(path, { depth: 10, bevelEnabled: false, curveSegments: 8 }),
      new T.MeshStandardMaterial({ color: 0x46515f, roughness: 0.4, metalness: 0.34 }),
    );
    shell.rotation.y = -Math.PI / 2;
    shell.position.set(x + 5, 0, W);
    shell.castShadow = shell.receiveShadow = detail > 0;
    scene.add(shell);
    frame.add(x, 2.054, W + 3.64, 10.05, 0.16, 0.09, club.kit_primary);
    frame.add(x, 1.971, W + 3.641, 10.05, 0.014, 0.096, rail);
    frame.add(x, 1.71, W + 5.049, 9.99, 0.073, 0.074, rail);
    for (let i = -2; i <= 2; i++) {
      const sx = x + i * 2.48;
      frame.add(sx, 0.83, W + 5.065, 0.065, 1.66, 0.075, rail);
      frame.add(sx, 2.055, W + 4.14, 0.065, 0.07, 1.04, rail);
      for (let j = 0; j < 8; j++) {
        const a = ((j + 0.5) * Math.PI) / 16;
        frame.add(sx, 1.65 + 0.405 * Math.cos(a), W + 4.66 + 0.405 * Math.sin(a), 0.065, 0.07, 0.084, rail, 0, 0, a);
      }
    }
    const glass = new T.InstancedMesh(
      new T.BoxGeometry(0.032, 1.94, 1.31),
      new T.MeshStandardMaterial({ color: 0x94b2bf, transparent: true, opacity: 0.32, roughness: 0.19, depthWrite: false }),
      2,
    );
    for (const e of [-1, 1]) {
      const sx = x + e * 4.96;
      glass.setMatrixAt((e + 1) / 2, matrix.makeTranslation(sx, 1, W + 4.35));
      frame.add(sx, 1, W + 3.69, 0.07, 2, 0.074, rail);
      frame.add(sx, 0.18, W + 4.36, 0.095, 0.33, 1.5, club.kit_primary);
    }
    scene.add(glass);
    if (detail > 0) {
      const strip = new T.Mesh(new T.BoxGeometry(9.78, 0.025, 0.06), new T.MeshBasicMaterial({ color: 0xfff4de }));
      strip.position.set(x, 2.025, W + 4.01);
      scene.add(strip);
    }
  }
  const hardware = frame.build(scene, true)!;
  hardware.receiveShadow = true;
}
