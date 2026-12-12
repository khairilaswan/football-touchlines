import * as T from "three";
import { Blocks, panel, randomStream, texture } from "./surfaces";
import type { LiveStart, PlayedMatch } from "../../../../types";

type Venue = Pick<PlayedMatch, "home" | "away" | "stadium" | "visuals"> & Pick<LiveStart, "attendance" | "away_attendance">;

// Each cell depicts one supporter, with the same person cheering in the
// lower half. Rows 0 and 1 wear home and travelling colours respectively.
function supporters(home: string, away: string) {
  const rng = randomStream(444);
  return texture(1024, 1024, (g) => {
    for (let row = 0; row < 4; row++)
      for (let i = 0; i < 16; i++) {
        const team = row === 1 ? away : home;
        const choices = [team, team, team, team, "#d1d5da", "#60636b", "#24293a", "#111a25", "#31446a", "#82553b", "#ffffff", "#424f55"];
        const shirt = choices[Math.floor(rng() * choices.length)];
        const skin = ["#743e26", "#ad653f", "#e0a676", "#d48759", "#edbf99"][Math.floor(rng() * 5)];
        const hair = ["#201810", "#462816", "#191519", "#97724b", "#cec3b8"][Math.floor(rng() * 5)];
        const dx = 3 * rng() - 1.5;
        const scarf = rng() < 0.45;
        for (let jump = 0; jump < 2; jump++) {
          g.save();
          g.translate(64 * i, 128 * (row + 4 * jump));
          const oval = (x: number, y: number, w: number, h: number, fill: string) => {
            g.beginPath();
            g.ellipse(x, y, w, h, 0, 0, Math.PI * 2);
            g.fillStyle = fill;
            g.fill();
          };
          const box = (x: number, y: number, w: number, h: number, c: string) => {
            g.fillStyle = c;
            g.fillRect(x, y, w, h);
          };
          if (row > 1) {
            const base = row === 2 ? home : away;
            box(9, 68, 46, 57, base);
            box(9, 68, 46, 57, "#0a13258c");
            box(9, 69, 46, 4, "#ffffff20");
            box(9, 110, 46, 10, "#10142780");
          } else {
            g.translate(dx, -10 * jump);
            const jacket = g.createLinearGradient(12, 0, 50, 0);
            jacket.addColorStop(0, "#171821");
            jacket.addColorStop(0.32, shirt);
            jacket.addColorStop(0.76, shirt);
            jacket.addColorStop(1, "#131820");
            g.fillStyle = jacket;
            g.beginPath();
            g.roundRect(14, 57, 36, 49, 11);
            g.fill();
            for (const sign of [-1, 1]) {
              const hand = jump ? 26 : 92;
              g.lineCap = "round";
              g.strokeStyle = shirt;
              g.lineWidth = 10;
              g.beginPath();
              g.moveTo(32 + sign * 13, 64);
              g.lineTo(32 + sign * 23, jump ? 46 : 84);
              g.lineTo(32 + sign * (jump ? 21 : 10), hand);
              g.stroke();
              oval(32 + sign * (jump ? 21 : 10), hand, 4, 5, skin);
              oval(32 + sign * 10, 110, 8, 16, "#1c2231");
              box(32 + sign * 10 - 6, 109, 12, 18, "#151723");
            }
            if (scarf) {
              const y = jump ? 19 : 60;
              box(10, y, 44, 8, team);
              for (let x = 11; x < 54; x += 9) box(x, y, 3, 8, "#efeddf");
            }
            oval(32, 48, 9, 12, skin);
            oval(32, 42, 10, 7, hair);
            box(24, 50, 5, 2, "#422b25");
            box(35, 50, 5, 2, "#422b25");
            box(29, 55, 6, 2, "#633329");
            const shadow = g.createLinearGradient(0, 41, 0, 128);
            shadow.addColorStop(0, "#01050d00");
            shadow.addColorStop(1, "#01050dad");
            g.globalCompositeOperation = "source-atop";
            g.fillStyle = shadow;
            g.fillRect(0, 35, 62, 92);
            g.globalCompositeOperation = "source-over";
          }
          g.restore();
        }
      }
  });
}

function crowd(scene: T.Scene, venue: Venue, people: T.Matrix4[], attributes: number[]) {
  const clock = { value: 0 },
    cheer = { value: -1 },
    energy = { value: 0 };
  const geo = new T.PlaneGeometry(1, 1).translate(0, 0.5, 0);
  geo.setAttribute("seat", new T.InstancedBufferAttribute(new Float32Array(attributes), 4));
  const mat = new T.MeshBasicMaterial({ map: supporters(venue.home.kit_primary, venue.away.kit_primary), alphaTest: 0.35, side: T.DoubleSide });
  mat.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, { clock, cheer, energy });
    shader.vertexShader =
      "attribute vec4 seat; uniform float clock, cheer, energy;\n" +
      shader.vertexShader
        .replace(
          "#include <uv_vertex>",
          `#include <uv_vertex>
        float phase = seat.z * 71.;
        float activeFan = 1. - step(1.5, seat.y);
        float celebration = (1. - step(.5,abs(cheer-seat.y))) * energy;
        float wave = sin(clock * 2.3 + phase);
        float up = activeFan * step(.925, seat.z + celebration + wave*.07);
        vMapUv = (vec2(seat.x,7.-seat.y-up*4.) + uv*.965 + .0175) / vec2(16.,8.);`,
        )
        .replace(
          "#include <begin_vertex>",
          `#include <begin_vertex>
        transformed.x += activeFan * .055 * wave * uv.y;
        transformed.y += activeFan * (.025 * wave + up * (.075 + .12 * abs(sin(clock*5.+phase)))) * uv.y;`,
        );
  };
  const mesh = new T.InstancedMesh(geo, mat, people.length);
  const tint = new T.Color();
  people.forEach((m, i) => {
    mesh.setMatrixAt(i, m);
    const v = attributes[i * 4 + 3];
    mesh.setColorAt(i, tint.setRGB(v * 0.96, v * 0.98, v * 1.06));
  });
  scene.add(mesh);
  return (time: number, team: number, goalAge: number) => {
    clock.value = time;
    cheer.value = team;
    energy.value = T.MathUtils.clamp((6 - goalAge) * 0.38, 0, 1);
  };
}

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
export function buildStands(scene: T.Scene, venue: Venue, L: number, W: number, night: boolean) {
  const { home, away, stadium, attendance, away_attendance } = venue;
  const random = randomStream(home.club_id + 29);
  const structure = new Blocks(),
    details = new Blocks();
  const seats: T.Matrix4[] = [],
    attrs: number[] = [];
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
  const awayStart = bays.findIndex((b) => b.yaw === Math.PI / 2);
  bays.forEach(({ x, z, yaw, width, curve }, i) => {
    const c = Math.cos(yaw),
      s = Math.sin(yaw);
    const pos = (u: number, y: number, d: number): [number, number, number] => [x + c * u + s * (radius + d), y, z - s * u + c * (radius + d)];
    const span = (d: number) => (curve ? 2 * (radius + d) * Math.tan(Math.PI / 20) : width);
    function block(u: number, y: number, d: number, w: number, h: number, depth: number, colour: string, roll = 0, pitch = 0) {
      structure.add(...pos(u, y, d), w, h, depth, colour, yaw, roll, pitch);
    }
    const visitors = (i - awayStart + bays.length) % bays.length < Math.round(bays.length * awayShare);
    block(0, 0.58, -0.45, span(0) + 0.05, 1.36, 1.1, "#202938");
    block(0, 1.29, -1, span(-1) + 0.06, 0.09, 0.11, "#b8bdc1");
    let roofY = 0,
      back = 0;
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
          if (row % 4 === 0) block(-w / 2 + 1.26, y + 0.43, d, 0.045, 0.84, 0.045, "#b4bcc3");
          block(-w / 2 + 1.26, y + 0.85, d, 0.05, 0.05, 1, "#abb4bf", 0, -Math.atan(rise / 0.8));
        }
        if (tunnel && row === 4) {
          block(-w / 2 + 2.58, y + 1.24, d, 2.5, 2.5, 0.15, "#060c15");
          block(-w / 2 + 2.58, y + 2.55, d, 2.75, 0.2, 0.22, "#abb6b9");
          block(-w / 2 + 2.58, y + 2.29, d - 0.11, 0.78, 0.25, 0.025, "#23b488");
        }
        const start = aisle ? (tunnel ? 4 : 1.48) : 0.14;
        for (let u = -w / 2 + start + 0.26; u < w / 2 - 0.18; u += 0.56) {
          const matrix = new T.Matrix4().makeRotationY(yaw + Math.PI);
          matrix.scale(new T.Vector3(0.78, 1.73 + random() * 0.28, 1));
          matrix.setPosition(...pos(u + (random() - 0.5) * 0.09, y, d + (random() - 0.5) * 0.13));
          seats.push(matrix);
          const empty = random() > occupancy;
          const shade = (0.4 + random() * 0.6) * (1 - (0.5 * row) / rows) * (night ? 0.8 : 1);
          attrs.push(Math.floor(random() * 16), (visitors ? 1 : 0) + (empty ? 2 : 0), random(), shade);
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
        panel(scene, ribbons[visitors ? 3 : i % 3], span(back - 1.6), 1.32, ...pos(0, high + 2.75, back - 1.6), yaw + Math.PI);
        block(0, high + 3.54, back - 1.56, span(back - 1.56), 0.08, 0.12, "#d1dae3");
      }
    }
    // Roof sheets, lighting gantry and triangular steel bracing.
    const roofFraction = (venue.visuals?.covered_pct ?? 100) / 100;
    const lip = back - (back - (upper ? 5 : 1)) * roofFraction;
    const run = back + 2 - lip;
    block(0, roofY, lip + run / 2, span(back + 2) + 0.25, 0.26, run, "#343f50");
    block(0, roofY - 2.75, back, 0.31, 5.5, 0.35, "#637486");
    block(0, roofY - 0.56, lip, span(lip) + 0.13, 1.25, 0.37, "#152132");
    block(0, roofY + 0.15, lip, span(lip) + 0.13, 0.18, 0.43, "#98a9b7");
    block(0, roofY - 1.29, lip, span(lip) + 0.13, 0.14, 0.41, "#758395");
    for (let k = 0; k < 8; k++) {
      const stride = run / 8,
        depth = lip + (k + 0.5) * stride;
      block(0, roofY - 1.12, depth, 0.16, 0.14, Math.hypot(stride, 2), "#81909e", 0, (k % 2 ? 1 : -1) * Math.atan2(2, stride));
      block(0, roofY - 2.12, depth, 0.18, 0.17, stride + 0.04, "#8a98a6");
      block(0, roofY - 0.2, depth, span(depth) + 0.1, 0.16, 0.21, "#657386");
    }
    panel(scene, lamp, span(lip) * 0.78, 0.8, ...pos(0, roofY - 0.55, lip - 0.21), yaw + Math.PI);
    if (!curve || span(-3.55) > 2) {
      const board = -3.55;
      block(0, 0.48, board, span(board), 0.99, 0.24, "#15171e");
      if (!curve) panel(scene, ads[i % 4], width - 0.03, 0.9, ...pos(0, 0.51, board - 0.17), yaw + Math.PI);
    }
  });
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
  structure.build(scene);
  return crowd(scene, venue, seats, attrs);
}
