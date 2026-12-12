import * as T from "three";
import { Blocks, panel, randomStream, texture } from "./surfaces";
import type { LiveStart, PlayedMatch } from "../../../../types";

type Venue = Pick<PlayedMatch, "home" | "away" | "stadium" | "visuals"> & Pick<LiveStart, "attendance" | "away_attendance">;

// One draw call for the occupied seats. The red fabric mask in the atlas
// takes the local team's colours without tinting faces or neutral clothing.
function crowd(scene: T.Scene, venue: Venue, people: T.Matrix4[], attributes: number[], image: HTMLImageElement) {
  const clock = { value: 0 },
    cheer = { value: -1 },
    energy = { value: 0 };
  const geo = new T.PlaneGeometry(1, 1).translate(0, 0.5, 0);
  geo.setAttribute("seat", new T.InstancedBufferAttribute(new Float32Array(attributes), 4));
  const map = new T.Texture(image);
  map.colorSpace = T.SRGBColorSpace;
  map.needsUpdate = true;
  const mat = new T.MeshBasicMaterial({ map, alphaTest: 0.44, side: T.DoubleSide });
  mat.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, {
      clock,
      cheer,
      energy,
      home: { value: new T.Color(venue.home.kit_primary) },
      away: { value: new T.Color(venue.away.kit_primary) },
    });
    s.vertexShader =
      "attribute vec4 seat; uniform float clock, cheer, energy; varying vec3 fan;\n" +
      s.vertexShader
        .replace(
          "#include <uv_vertex>",
          `#include <uv_vertex>
      float phase=seat.z*79.;
      float wave=sin(clock*1.74+phase);
      float goal=(1.-step(.5,abs(cheer-seat.y)))*energy;
      float stand = smoothstep(.92,1.,seat.z + .10*wave + goal*.98);
      vec2 cell=vec2(mod(seat.x,8.),2.-floor(seat.x/8.));
      vec2 localUV=vec2(mix(uv.x,1.-uv.x,step(.5,fract(seat.z*11.))),uv.y);
      vMapUv=(cell+localUV*vec2(.942,.96)+vec2(.029,.02))/vec2(8.,3.);
      fan=vec3(seat.y,seat.w,uv.y);`,
        )
        .replace(
          "#include <begin_vertex>",
          `#include <begin_vertex>
      transformed.x+=.032*wave;
      transformed.y+=.017*wave+stand*(.12+.11*abs(sin(clock*5.+phase)));`,
        );
    s.fragmentShader =
      "varying vec3 fan; uniform vec3 home,away;\n" +
      s.fragmentShader.replace(
        "#include <map_fragment>",
        `
      #include <map_fragment>
      vec3 fabric=diffuseColor.rgb;
      float red=smoothstep(.02,.1,fabric.r-3.2*fabric.g)*smoothstep(.01,.06,fabric.r-fabric.b);
      vec3 colour=mix(home,away,fan.x);
      diffuseColor.rgb=mix(fabric,colour*(fabric.r*1.45+.012),red);
      diffuseColor.rgb*=vec3(.92,.97,1.1)*fan.y*(.24+.76*smoothstep(.08,.72,fan.z));
      diffuseColor.a*=smoothstep(.0,.16,fan.z);`,
      );
  };
  const mesh = new T.InstancedMesh(geo, mat, people.length);
  people.forEach((m, i) => mesh.setMatrixAt(i, m));
  if (people.length) scene.add(mesh);
  else {
    mesh.dispose();
    geo.dispose();
    map.dispose();
    mat.dispose();
  }
  return (time: number, team: number, age: number) => {
    clock.value = time;
    cheer.value = team;
    energy.value = T.MathUtils.smoothstep(age, 0, 0.45) * (1 - T.MathUtils.smoothstep(age, 3, 6));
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
export function buildStands(scene: T.Scene, venue: Venue, L: number, W: number, night: boolean, image: HTMLImageElement) {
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
    const pos = (u: number, y: number, d: number): [number, number, number] => [
      x + c * u + s * (radius + d),
      y,
      z - s * u + c * (radius + d),
    ];
    const span = (d: number) => (curve ? 2 * (radius + d) * Math.tan(Math.PI / 20) : width);
    function block(u: number, y: number, d: number, w: number, h: number, depth: number, colour: string, roll = 0, pitch = 0) {
      structure.add(...pos(u, y, d), w, h, depth, colour, yaw, roll, pitch);
    }
    const visitors = (i - awayStart + bays.length) % bays.length < Math.round(bays.length * awayShare);
    block(0, 0.58, -0.45, span(0) + 0.05, 1.36, 1.1, "#202938");
    block(0, 1.29, -1, span(-1) + 0.06, 0.09, 0.11, "#b8bdc1");
    for (let k = -1; k <= 1; k++) block(k * span(0) * 0.4, 1.52, -0.89, 0.045, 0.54, 0.05, "#9ba1a5");
    block(0, 1.78, -0.89, span(-0.89) + 0.07, 0.04, 0.05, "#b5b7b5");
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
          matrix.scale(new T.Vector3(0.565 + random() * 0.075, 0.97 + random() * 0.17, 1));
          matrix.setPosition(...pos(u + (random() - 0.5) * 0.09, y + 0.35 + random() * 0.15, d + (random() - 0.5) * 0.13));

          const empty = random() > occupancy;
          const shade = (0.4 + random() * 0.6) * (1 - (0.5 * row) / rows) * (night ? 0.8 : 1);
          if (empty) {
            block(u, y + 0.6, d + 0.12, 0.46, 0.48, 0.08, visitors ? away.kit_primary : homeColour);
            block(u, y + 0.38, d, 0.45, 0.08, 0.36, "#222636");
          } else {
            seats.push(matrix);
            attrs.push(Math.floor(random() * 24), visitors ? 1 : 0, random(), shade);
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
  structure.build(scene, true);
  return crowd(scene, venue, seats, attrs, image);
}
