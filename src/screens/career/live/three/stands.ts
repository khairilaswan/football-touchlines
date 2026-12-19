import type { Pulse } from "./atmosphere";
import * as T from "three";
import { Blocks, Panels, randomStream, texture } from "./surfaces";
import { hybridCrowd, seats, type Seats } from "./supporters";
import type { Budget } from "./quality";
import type { LiveStart, PlayedMatch } from "../../../../types";

type Venue = Pick<PlayedMatch, "home" | "away" | "stadium" | "visuals"> & Pick<LiveStart, "attendance" | "away_attendance">;

function sign(text: string, bg: string, fg: string, led = false) {
  return texture(1024, 96, (g) => {
    g.fillStyle = bg;
    g.fillRect(0, 0, 1024, 96);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = "900 63px sans-serif";
    g.fillStyle = fg;
    g.fillText(text.toUpperCase(), 512, 52, 908);
    for (let i = 0; i < 4; i++)
      for (const s of [0, 1]) {
        g.fillRect(s * 958 + 14 + i * 11, 16, 6, 64);
      }
    if (led) {
      g.fillStyle = "#14142740";
      for (let i = 0; i < 96; i += 4) g.fillRect(0, i, 1024, 1);
    }
  });
}

/** Straight bays and radial corner bays meet at the same tangent. Distances
 * are measured from the front row, so terraces widen towards the roof. */
export function buildStands(scene: T.Scene, venue: Venue, L: number, W: number, night: boolean, image: T.Texture, budget: Budget, fans?: T.Texture) {
  const { home, away, stadium, attendance, away_attendance } = venue;
  const random = randomStream(home.club_id + 29);
  const structure = new Blocks(),
    details = new Blocks();
  const distant = seats(),
    sections: Seats[] = [];
  const boards = new Panels(),
    canopies = new Blocks(),
    steel = new Blocks();
  const fine: T.InstancedMesh[] = [];
  const quality = budget.detail;
  const seatPaint = new T.Color();
  const screen = texture(768, 256, () => {});
  let lastDisplay = "";
  function scoreboard(minute: number, score: string) {
    const value = minute + " " + score;
    if (lastDisplay === value) return;
    lastDisplay = value;
    const g = (screen.image as HTMLCanvasElement).getContext("2d")!;
    g.fillStyle = "#081426";
    g.fillRect(0, 0, 768, 256);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = "bold 44px sans-serif";
    g.fillStyle = "#93ebcc";
    g.fillText("MATCHDAY   •   " + minute + "′", 384, 48);
    g.fillStyle = "#ffffff";
    g.font = "900 108px sans-serif";
    g.fillText(score, 384, 153, 208);
    for (const [team, x] of [
      [home, 135],
      [away, 633],
    ] as const) {
      g.fillStyle = team.kit_primary;
      g.fillRect(x - 115, 85, 230, 128);
      g.font = "bold 48px sans-serif";
      g.fillStyle = contrast(team.kit_primary);
      g.fillText(team.short_name.toUpperCase(), x, 149, 211);
    }
    screen.needsUpdate = true;
  }
  const homeColour = home.kit_primary;
  function contrast(bg: string) {
    const c = new T.Color(bg);
    return c.r * 0.3 + c.g * 0.59 + c.b * 0.11 > 0.43 ? "#101c31" : "#ffffff";
  }
  const ribbons = [
    sign(home.name, homeColour, contrast(homeColour)),
    sign(stadium || home.short_name, "#101b30", "#ffffff"),
    sign(home.short_name, "#f3f5ee", "#111b30"),
    sign(away.short_name, away.kit_primary, contrast(away.kit_primary)),
  ];
  const ads = [
    sign("TOUCHLINES", "#182455", "#c2fc51", true),
    sign("FOOTBALL SIMWORLD", "#f2f9ff", "#1b2e60", true),
    sign("MATCHDAY", "#6932bf", "#fcf7ff", true),
    sign(home.short_name, "#003940", "#f6ffff", true),
  ];
  const lamp = texture(512, 64, (g) => {
    g.fillStyle = "#475567";
    g.fillRect(0, 0, 512, 64);
    for (let x = 0; x < 512; x += 16)
      for (let y = 0; y < 64; y += 16) {
        g.fillStyle = night ? "#fcffff" : "#c2cdda";
        g.fillRect(x + 1, y + 1, 14, 14);
      }
  });
  const capacity = venue.visuals?.capacity;
  const size = capacity ?? attendance ?? 32000;
  const lower = size < 12000 ? Math.max(7, Math.round(size / 720)) : 21;
  const upper = size < 16500 ? 0 : T.MathUtils.clamp(Math.round((size - 14000) / 925), 8, 38);
  const radius = 13;
  const approxSeats = (2 * (L + W - 16) + 2 * Math.PI * (radius + (lower + upper) * 0.4)) * (lower + upper) * 1.48;
  const occupancy = attendance == null ? 0.92 : Math.min(1, attendance / Math.max(1, capacity ?? approxSeats));
  const awayShare = away_attendance != null && attendance ? away_attendance / attendance : 0.11;
  const bays: { x: number; z: number; yaw: number; width: number; curve: boolean }[] = [];
  for (let i = 0; i < 4; i++) {
    const yaw = (i * Math.PI) / 2,
      c = Math.cos(yaw),
      s = Math.sin(yaw);
    const length = (i % 2 ? W : L) - 8;
    const count = Math.ceil(length / 12);
    const x = L / 2 + s * (L / 2 - 4),
      z = W / 2 + c * (W / 2 - 4);
    for (let j = 0; j < count; j++) {
      const t = length * ((j + 0.5) / count - 0.5);
      bays.push({ x: x + c * t, z: z - s * t, yaw, width: length / count, curve: false });
    }
    for (let j = 0; j < 5; j++)
      bays.push({ x: x + (c * length) / 2, z: z - (s * length) / 2, yaw: yaw + ((j + 0.5) * Math.PI) / 10, width: 0, curve: true });
  }
  const flags: { cloth: T.Mesh<T.PlaneGeometry>; team: number }[] = [];
  const awayStart = bays.findIndex((b) => b.yaw === Math.PI / 2);
  bays.forEach(({ x, z, yaw, width, curve }, i) => {
    const c = Math.cos(yaw),
      s = Math.sin(yaw);
    const pos = (u: number, y: number, d: number): [number, number, number] => [
      x + c * u + s * (radius + d),
      y,
      z - s * u + c * (radius + d),
    ];
    const span = (d: number) => (curve ? 2 * (radius + d) * Math.tan(Math.PI / 20) : width);
    function block(
      u: number,
      y: number,
      d: number,
      w: number,
      h: number,
      depth: number,
      colour: T.ColorRepresentation,
      roll = 0,
      pitch = 0,
    ) {
      structure.add(...pos(u, y, d), w, h, depth, colour, yaw, roll, pitch);
    }
    const fans = seats(),
      fittings = new Blocks();
    sections.push(fans);
    const visitors = (i - awayStart + bays.length) % bays.length < Math.round(bays.length * awayShare);
    if (!curve && occupancy > 0.08 && quality > 0 && (i % 3 === 0 || (i === awayStart && visitors))) {
      const team = visitors ? away : home;
      block(-1, 2.49, -1.14, 0.032, 2.24, 0.032, "#cdd5d8");
      const fabric = new T.PlaneGeometry(1.86, 1.11, 12, 4).translate(0.93, 0, 0);
      const stripes = new Float32Array(fabric.attributes.position.count * 3);
      const edge = new T.Color(team.kit_secondary),
        main = new T.Color(team.kit_primary);
      for (let j = 0; j < fabric.attributes.position.count; j++) {
        const y = fabric.attributes.position.getY(j);
        (Math.abs(y) > 0.26 && Math.abs(y) < 0.42 ? edge : main).toArray(stripes, j * 3);
      }
      fabric.setAttribute("color", new T.BufferAttribute(stripes, 3));
      const cloth = new T.Mesh(fabric, new T.MeshLambertMaterial({ vertexColors: true, side: T.DoubleSide }));
      cloth.position.set(...pos(-1, 3.04, -1.15));
      cloth.rotation.y = yaw;
      scene.add(cloth);
      flags.push({ cloth, team: Number(visitors) });
    }
    block(0, 0.58, -0.45, span(0) + 0.05, 1.36, 1.1, "#202938");
    block(0, 1.29, -1, span(-1) + 0.06, 0.09, 0.11, "#b8bdc1");
    for (let k = -1; k <= 1; k++) block(k * span(0) * 0.4, 1.52, -0.89, 0.045, 0.54, 0.05, "#9ba1a5");
    block(0, 1.78, -0.89, span(-0.89) + 0.07, 0.04, 0.05, "#b5b7b5");
    let roofY = 0,
      back = 0;
    const seatColour = seatPaint
      .set(visitors ? away.kit_primary : homeColour)
      .multiplyScalar(0.56)
      .getHex();
    for (let tier = 0; tier < (upper ? 2 : 1); tier++) {
      const rows = tier ? upper : lower;
      const rise = tier ? 0.49 : 0.365;
      const base = tier ? lower * 0.365 + 5 : 1.2;
      const depth = tier ? lower * 0.8 + 1 : 0;
      for (let row = 0; row < rows; row++) {
        const d = depth + row * 0.8;
        const y = base + row * rise;
        const w = span(d);
        block(0, y - 0.24, d, w + 0.17, 0.48, 0.81, row % 2 ? "#19202c" : "#1c2531");
        const aisle = !curve || i % 2 === 0;
        const tunnel = aisle && row >= 4 && row <= 9;
        if (aisle) {
          block(-w / 2 + 0.64, y + 0.025, d, 1.22, 0.07, 0.8, "#69717a");
          block(-w / 2 + 0.64, y + 0.057, d - 0.35, 1.21, 0.015, 0.09, "#d8b864");
          if (quality && row % 4 === 0) block(-w / 2 + 1.26, y + 0.43, d, 0.045, 0.84, 0.045, "#b4bcc3");
          if (quality) block(-w / 2 + 1.26, y + 0.85, d, 0.05, 0.05, 1, "#abb4bf", 0, -Math.atan(rise / 0.8));
        }
        if (tunnel && row === 4) {
          block(-w / 2 + 2.58, y + 1.24, d, 2.5, 2.5, 0.15, "#060c15");
          block(-w / 2 + 2.58, y + 2.55, d, 2.75, 0.2, 0.22, "#abb6b9");
          block(-w / 2 + 2.58, y + 2.29, d - 0.11, 0.78, 0.25, 0.025, "#23b488");
          for (const edge of [-1, 1]) {
            block(-w / 2 + 2.58 + edge * 1.28, y + 1.22, d - 0.19, 0.15, 2.45, 0.45, "#434f61");
            block(-w / 2 + 2.58 + edge * 0.99, y + 0.54, d - 0.29, 0.048, 1.12, 0.048, "#e5b043");
          }
        }
        const start = aisle ? (tunnel ? 4 : 1.48) : 0.14;
        // A single bank per row keeps the seat colour between fans at distance.
        if (w > start + 0.14) block((start - 0.14) / 2, y + 0.34, d + 0.16, w - start - 0.14, 0.39, 0.11, seatColour);
        for (let u = -w / 2 + start + 0.26; u < w / 2 - 0.18; u += 0.56) {
          const matrix = new T.Matrix4().makeRotationY(yaw + Math.PI);
          matrix.scale(new T.Vector3(0.565 + random() * 0.075, 0.97 + random() * 0.17, 1));
          matrix.setPosition(...pos(u + (random() - 0.5) * 0.09, y + 0.35 + random() * 0.15, d + (random() - 0.5) * 0.13));

          const empty = random() > occupancy;
          const shade = (0.4 + random() * 0.6) * (1 - (0.5 * row) / rows) * (night ? 0.8 : 1);
          const close = tier === 0 && row < budget.rows;
          if (empty) {
            if (close && quality === 1) block(u, y + 0.6, d + 0.12, 0.46, 0.48, 0.08, seatColour);
          } else {
            const group = close ? fans : distant;
            group.matrices.push(matrix);
            group.data.push(Math.floor(random() * 24), visitors ? 1 : 0, random(), shade);
          }
          if (close) {
            fittings.add(...pos(u, y + 0.39, d), 0.46, 0.075, 0.36, empty ? seatColour : 0x222636, yaw);
            if (quality >= 2) fittings.add(...pos(u, y + 0.6, d + 0.19), 0.46, 0.46, 0.075, seatColour, yaw, 0, 0.085);
          }
        }
      }
      back = depth + rows * 0.8;
      const high = base + rows * rise;
      roofY = high + 5;
      block(0, high + 1.8, back, span(back) + 0.25, 5, 0.6, "#151f2b");
      if (!tier && upper) {
        block(0, high + 1.2, back - 0.43, span(back), 2.36, 0.25, "#32404f");
        for (let k = 0; k < 5; k++) block((k / 5 - 0.4) * span(back), high + 1.1, back - 0.6, 0.16, 2.3, 0.15, "#101929");
        block(0, high + 2.7, back - 0.32, span(back), 1.6, 2.5, "#111c29");
        boards.add(ribbons[visitors ? 3 : i % 3], span(back - 1.6), 1.32, ...pos(0, high + 2.75, back - 1.6), yaw + Math.PI);
        block(0, high + 3.54, back - 1.56, span(back - 1.56), 0.08, 0.12, "#d1dae3");
      }
    }
    const trim = fittings.build(scene, true);
    if (trim) {
      trim.computeBoundingSphere();
      fine.push(trim);
    }
    // A video board hangs clear of the seating in the central end bays.
    if (!curve && Math.abs(Math.sin(yaw)) > 0.99 && Math.abs(z - W / 2) < width * 0.51 && z <= W / 2 + 0.01) {
      block(0, roofY - 2.52, back - 0.7, 9.84, 3.43, 0.38, "#080f17");
      boards.add(screen, 9.6, 3.2, ...pos(0, roofY - 2.52, back - 0.92), yaw + Math.PI);
    }
    // Roof sheets, lighting gantry and triangular steel bracing.
    const roofFraction = (venue.visuals?.covered_pct ?? 100) / 100;
    const lip = back - (back - (upper ? 5 : 1)) * roofFraction;
    const run = back + 2 - lip;
    // Taper the corner canopies so the inner edges follow the radius.
    const slices = curve ? 4 : 1;
    for (let k = 0; k < slices; k++) {
      const d = lip + ((k + 0.5) * run) / slices;
      canopies.add(...pos(0, roofY, d), span(d + run / (2 * slices)) + 0.18, 0.26, run / slices + 0.05, "#435068", yaw);
    }
    block(0, roofY - 2.75, back, 0.31, 5.5, 0.35, "#637486");
    block(0, roofY - 0.56, lip, span(lip) + 0.13, 1.25, 0.37, "#152132");
    block(0, roofY + 0.15, lip, span(lip) + 0.13, 0.18, 0.43, "#98a9b7");
    block(0, roofY - 1.29, lip, span(lip) + 0.13, 0.14, 0.41, "#758395");
    const struts = [0, 4, 8, 12][quality];
    for (let k = 0; k < struts; k++) {
      const stride = run / struts,
        depth = lip + (k + 0.5) * stride;
      block(0, roofY - 1.12, depth, 0.16, 0.14, Math.hypot(stride, 2), "#81909e", 0, (k % 2 ? 1 : -1) * Math.atan2(2, stride));
      block(0, roofY - 2.12, depth, 0.18, 0.17, stride + 0.04, "#8a98a6");
      block(0, roofY - 0.2, depth, span(depth) + 0.1, 0.16, 0.21, "#657386");
    }
    if (quality >= 1) {
      // Warren truss along the lip and exposed upper-level catwalk.
      const girder = span(lip) / 6;
      for (let k = 0; k < 6; k++)
        steel.add(
          ...pos((k - 2.5) * girder, roofY - 1.76, lip),
          Math.hypot(girder, 0.91),
          0.081,
          0.088,
          0x919fad,
          yaw,
          (k % 2 ? 1 : -1) * Math.atan2(0.91, girder),
        );
      steel.add(...pos(0, roofY - 2.18, lip), span(lip), 0.105, 0.12, 0x718196, yaw);
      if (quality >= 2) {
        steel.add(...pos(0, roofY - 2.23, lip + 0.33), span(lip), 0.09, 0.79, 0x384552, yaw);
        for (const fraction of [-0.42, -0.21, 0, 0.21, 0.42])
          steel.add(...pos(fraction * span(lip), roofY - 1.73, lip - 0.08), 0.04, 1.04, 0.04, 0xb2bdcb, yaw);
      }
    }
    boards.add(lamp, span(lip) * 0.78, 0.8, ...pos(0, roofY - 0.55, lip - 0.21), yaw + Math.PI);
    if (!curve || span(-3.55) > 2) {
      const board = -3.55;
      block(0, 0.48, board, span(board), 0.99, 0.24, "#15171e");
      if (!curve) boards.add(ads[i % 4], width - 0.03, 0.9, ...pos(0, 0.51, board - 0.17), yaw + Math.PI);
    }
  });
  // Open grounds use freestanding corner towers. Larger bowls carry
  // additional lamps above the roof on lattice columns.
  for (const x of [-6, L + 6])
    for (const z of [-6, W + 6]) {
      const y = 12 + lower * 0.365 + upper * 0.49;
      const yaw = Math.atan2(L / 2 - x, W / 2 - z);
      steel.add(x, y / 2, z, 0.35, y, 0.35, 0x4a546b, yaw);
      if (quality > 0) {
        for (const side of [-1, 1])
          steel.add(x + side * Math.cos(yaw) * 0.68, y / 2, z - side * Math.sin(yaw) * 0.68, 0.12, y, 0.12, 0x8191a7, yaw);
        for (let j = 0; j < y / 2 - 1; j++) steel.add(x, 2 * j + 1, z, 2.42, 0.09, 0.1, 0x8191a7, yaw, (j % 2 ? 1 : -1) * 0.97);
      }
      steel.add(x, y, z, 6.2, 3.03, 0.39, 0x151f2b, yaw);
      for (let j = -1; j <= 1; j++) boards.add(lamp, 6, 0.89, x + Math.sin(yaw) * 0.21, y + j * 0.96, z + Math.cos(yaw) * 0.21, yaw);
    }
  // Sideline shelters with bucket seats.
  for (const x of [L / 2 - 9.5, L / 2 + 9.5]) {
    details.add(x, 1.04, W + 5.12, 10, 2.08, 0.14, "#233244");
    details.add(x, 2.12, W + 4.42, 10, 0.12, 1.56, "#ced6d8");
    for (const edge of [-4.94, 4.94]) details.add(x + edge, 1.06, W + 4.42, 0.1, 2.09, 1.52, "#384859");
    for (let j = -7; j <= 7; j++) {
      details.add(x + j * 0.637, 0.48, W + 4.43, 0.55, 0.15, 0.54, "#122746");
      details.add(x + j * 0.637, 0.88, W + 4.69, 0.55, 0.85, 0.15, "#243e62");
    }
  }
  details.build(scene, true);
  structure.build(scene, true);
  boards.build(scene);
  const roof = canopies.build(scene, true)!;
  roof.castShadow = !night && quality >= 2;
  steel.build(scene, true);
  const animate = hybridCrowd(scene, distant, sections, image, home.kit_primary, away.kit_primary, budget, fans);
  return (
    time: number,
    team: number,
    age: number,
    camera: T.PerspectiveCamera,
    height: number,
    minute: number,
    score: string,
    pulse: Pulse,
  ) => {
    scoreboard(minute, score);
    const focal = 0.5 * height * camera.projectionMatrix.elements[5];
    for (const mesh of fine) {
      const bounds = mesh.boundingSphere!;
      const distance = camera.position.distanceTo(bounds.center) - bounds.radius;
      mesh.visible = distance < focal / [Infinity, 21, 14, 9][quality];
    }
    for (const { cloth, team } of flags) {
      const p = cloth.geometry.attributes.position;
      const amp = pulse.reaction === team ? 0.14 + 0.16 * pulse.energy : 0.14;
      const phase = time * 4.1 + cloth.position.x;
      cloth.rotation.z = 0.065 * Math.sin(phase);
      for (let j = 0; j < p.count; j++) {
        const x = p.getX(j);
        p.setZ(j, x * amp * Math.sin(phase - 4.55 * x + p.getY(j) * 1.1));
      }
      p.needsUpdate = true;
      cloth.geometry.computeVertexNormals();
    }
    return animate(time, team, age, camera, height, pulse);
  };
}
