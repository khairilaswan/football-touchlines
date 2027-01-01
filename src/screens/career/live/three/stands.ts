import type { Pulse } from "./atmosphere";
import * as T from "three";
import { Blocks, Panels, randomStream, texture } from "./surfaces";
import { dugouts } from "./dugout";
import { hybridCrowd, seatHeight, seats, type Seats } from "./supporters";
import { greeting, wavedFlags } from "./flags";
import type { Angle } from "./cameras";
import { unlike } from "./crowdPoses";
import type { Budget } from "./quality";
import { advert, paintAdvert, perimeter, stamp, type Mark, type TeamBrand } from "./brand";
import { ARCH, carve, coveredTunnel, FRONT, tunnelMouth, tunnelWalls, type Exit } from "./tunnel";
import { bank, seatMaterial, skylight, step, type StandFinish } from "./standSurfaces";
import type { LiveStart, PlayedMatch } from "../../../../types";

type Team = Pick<PlayedMatch["home"], "club_id" | "name" | "short_name" | "kit_primary" | "kit_secondary">;
type Venue = {
  home: Team;
  away: Team;
  stadium: string;
  visuals?: Pick<NonNullable<PlayedMatch["visuals"]>, "bowl" | "covered_pct" | "capacity">;
} & Pick<LiveStart, "attendance" | "away_attendance">;
import type { Bowl, Stand } from "../../../../facilities/estate/stadium";

/** Metres from the first row to the back wall that fit one side of the
 * estate's stadium plot, which measures 190 by 154. The long sides leave
 * space for the turnstiles in front of the statues. */
export const room = (L: number, W: number, side: number) =>
  T.MathUtils.clamp(side % 2 ? (190 - L) / 2 - 12 : (154 - W) / 2 - 16, 20, 30);

/** Fit the decks of one side into `space` metres. An upper deck starts
 * behind the lower one where there is room, and hangs over its back rows
 * where there is not. */
export function decks(side: Stand, metres: number, space = 20) {
  const perTier = side.capacity / side.tiers;
  const density = perTier / ((metres + 18) * 1.6);
  // Compress the largest seating banks without increasing the plot depth.
  // A roof needs six rows: the fan camera sits in the fifth.
  const rows = Math.min(23, Math.max(side.cover ? 6 : 4, Math.round(density <= 11 ? density : 11 + Math.sqrt(density - 11) * 1.44)));
  const step = Math.min(rows * 0.8 + 0.6, (space - rows * 0.8) / Math.max(1, side.tiers - 1));
  const levels = [{ rows, depth: 0, base: 1.2, rise: 0.365 }];
  while (levels.length < side.tiers) {
    const { depth, base, rise } = levels[levels.length - 1];
    // Head room above the row that the new deck starts over.
    levels.push({ rows, depth: depth + step, base: base + (step / 0.8) * rise + 3.5, rise: 0.48 });
  }
  return levels;
}

/** Radius of the first row in a corner. */
const radius = 13;
/** Rows of a ground without a design. */
const automatic = (size: number) => [
  size < 12000 ? Math.max(7, Math.round(size / 720)) : 21,
  size < 16500 ? 0 : T.MathUtils.clamp(Math.round((size - 14000) / 925), 8, 38),
];

/** The section through one side: its decks, and the height of its roof or back wall. */
function section(stand: Stand, side: number, L: number, W: number) {
  const levels = decks(stand, side % 2 ? W : L, room(L, W, side)),
    last = levels[levels.length - 1];
  return { levels, ...above(levels, stand.cover > 0, stand.hospitality), back: last.depth + last.rows * 0.8, cover: stand.cover };
}
function above(levels: ReturnType<typeof decks>, roofed: boolean, boxes = false) {
  const { base, rows, rise } = levels[levels.length - 1];
  const small = levels.length === 1 && rows < 8,
    // Boxes need a tall wall behind the last row, and so does a roof.
    tall = roofed || boxes,
    clearance = tall ? (small && !boxes ? 3.7 : 5) : 1.4;
  return { small, tall, clearance, roofY: base + rows * rise + clearance };
}

/** Where the light comes from in the four corners: the top of a floodlight
 * tower, or the edge of the roof on a ground that has none. */
export function masts(design: Bowl | undefined, size: number, L: number, W: number) {
  const [lower, upper] = automatic(size);
  return [
    [1, 1],
    [1, -1],
    [-1, -1],
    [-1, 1],
  ].map(([ex, ez], corner): [x: number, y: number, z: number] => {
    // Clear of the front row in an open corner, and behind the seats of a closed one.
    const stand = design?.corners[corner] ? section(design.sides[corner], corner, L, W) : undefined;
    const towers = !design || design.towers;
    const reach = stand && towers ? stand.back + 3 : 1;
    const out = (radius + reach) * Math.SQRT1_2 - 4,
      roof = stand?.roofY ?? 0;
    const y = towers ? Math.max(12 + lower * 0.365 + upper * 0.49, roof + 6) : Math.max(12, roof - 0.6);
    return [L / 2 + ex * (L / 2 + out), y, W / 2 + ez * (W / 2 + out)];
  });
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
export function buildStands(
  scene: T.Scene,
  venue: Venue,
  L: number,
  W: number,
  night: boolean,
  image: T.Texture | null,
  budget: Budget,
  fans?: T.Texture,
  finish?: StandFinish,
  brands?: [TeamBrand, TeamBrand],
) {
  const { home, away, stadium, attendance, away_attendance } = venue;
  const random = randomStream(home.club_id + 29);
  const structure = new Blocks(),
    details = new Blocks(),
    banks = new Blocks();
  const distant = seats(),
    nearby: Seats[] = [];
  const boards = new Panels(),
    canopies = new Blocks(),
    steel = new Blocks();
  const fine: T.InstancedMesh[] = [];
  const quality = image ? budget.detail : Math.min(1, budget.detail);
  const bowl = venue.visuals?.bowl,
    design = bowl?.design;
  const palette =
    design?.style === "heritage"
      ? [0x894a39, 0x4e3830, 0x757c80]
      : design?.style === "arena"
        ? [0x43556a, 0x98aabb, 0xb3bec5]
        : [0xb5babc, 0x515c65, 0x738394];
  const sections = design?.sides.map((stand, side) => section(stand, side, L, W));
  const names = design?.sides.map((a) => sign(a.name, a.colour, contrast(a.colour)));
  const seatPaint = new T.Color();
  // Seat arrangements stay stable when an animation or visual detail
  // changes, and never use the simulation's random stream.
  const seatNoise = randomStream(home.club_id + 1701);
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
      const crest = brands?.[team === home ? 0 : 1].crest;
      if (crest) stamp(g, crest, x - 66, 149, 82, 98, [team.kit_primary]);
      g.fillText(team.short_name.toUpperCase(), crest ? x + 42 : x, 149, crest ? 132 : 211);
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
  // Clubs without sponsors, and matches recorded before brands were kept, show the club and the ground.
  const adverts = perimeter([home, away], brands, !bowl);
  const ads = adverts.length
    ? adverts.map((mark) => advert(mark, !design || design.digital))
    : design && !design.digital
      ? [ribbons[0], ribbons[1], ribbons[2], ribbons[0]]
      : [
          sign("TOUCHLINES", "#182455", "#c2fc51", true),
          sign("FOOTBALL SIMWORLD", "#f2f9ff", "#1b2e60", true),
          sign("MATCHDAY", "#6932bf", "#fcf7ff", true),
          sign(home.short_name, "#003940", "#f6ffff", true),
        ];
  const badge: Mark = { name: home.name, colours: [home.kit_primary, home.kit_secondary], picture: brands?.[0].crest, club: true };
  /** A board that the tunnel cuts short shows its advertiser once. */
  const short = (i: number, metres: number) =>
    texture(Math.round((metres / 0.9) * 96), 96, (g) =>
      paintAdvert(g, Math.round((metres / 0.9) * 96), 96, adverts.length ? adverts[i % adverts.length] : badge, !design || design.digital, 1),
    );
  const lamp = texture(320, 64, (g) => {
    g.fillStyle = "#18212c";
    g.fillRect(0, 0, 320, 64);
    for (let x = 16; x < 320; x += 32)
      for (let y = 16; y < 64; y += 32) {
        const lens = g.createRadialGradient(x, y, 3, x, y, 15);
        lens.addColorStop(0, night ? "#ffffff" : "#e4edf2");
        lens.addColorStop(0.58, night ? "#e5f2ff" : "#98a6b1");
        lens.addColorStop(0.86, night ? "#7c8892" : "#647384");
        lens.addColorStop(1, "#283442");
        g.fillStyle = lens;
        g.fillRect(x - 15, y - 15, 30, 30);
      }
  });
  lamp.name = "floodlights";
  // Distinct housings and gaps under the roof, still a single instanced draw.
  function lampRow(length: number, height: number, x: number, y: number, z: number, yaw: number) {
    const count = Math.max(1, Math.round(length / 7.5));
    const spacing = length / count;
    for (let i = 0; i < count; i++) {
      const u = (i + 0.5 - count / 2) * spacing;
      boards.add(lamp, Math.min(5, spacing * 0.68), height, x + u * Math.cos(yaw), y, z - u * Math.sin(yaw), yaw);
    }
  }
  const capacity = venue.visuals?.capacity;
  const size = capacity ?? attendance ?? 32000;
  const [lower, upper] = automatic(size);
  const approxSeats = (2 * (L + W - 16) + 2 * Math.PI * (radius + (lower + upper) * 0.4)) * (lower + upper) * 1.48;
  const occupancy = attendance == null ? 0.92 : Math.min(1, attendance / Math.max(1, capacity ?? approxSeats));
  const awayShare = away_attendance != null && attendance ? away_attendance / attendance : 0.11;
  const bays: { x: number; z: number; yaw: number; width: number; curve: boolean; side: number; index: number }[] = [];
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
      bays.push({ x: x + c * t, z: z - s * t, yaw, width: length / count, curve: false, side: i, index: j });
    }
    if (!design || design.corners[i])
      for (let j = 0; j < 5; j++)
        bays.push({
          x: x + (c * length) / 2,
          z: z - (s * length) / 2,
          yaw: yaw + ((j + 0.5) * Math.PI) / 10,
          width: 0,
          curve: true,
          side: i,
          index: j,
        });
  }
  // The players' way out, in the middle of the main stand.
  const level = sections?.[0].levels[0] ?? { rows: lower, rise: 0.365, base: 1.2 };
  const mouth = tunnelMouth(level);
  const flags: { cloth: T.Mesh; team: number }[] = [];
  const awayStart = bays.findIndex((b) => b.yaw === Math.PI / 2);
  bays.forEach(({ x, z, yaw, width, curve, side, index }, i) => {
    const stand = design?.sides[side];
    const closed = bowl?.closed[side] && index % 2 === 0;
    const centre = !curve && index === Math.floor(Math.ceil(((side % 2 ? W : L) - 8) / 12) / 2);
    const last = Math.ceil(((side % 2 ? W : L) - 8) / 12) - 1;
    // Where this bay meets another side that has a different section.
    const before = (side + 3) % 4,
      joint = curve ? (index === 4 ? 1 : 0) : index === 0 && design?.corners[before] ? -1 : 0;
    const beside = joint ? sections?.[joint > 0 ? (side + 1) % 4 : before] : undefined,
      own = sections?.[side];
    const uneven = beside && own && (beside.back !== own.back || beside.roofY !== own.roofY) ? joint : 0;
    const endWall = design && !curve ? (index === 0 && !design.corners[before] ? -1 : index === last && !design.corners[side] ? 1 : uneven) : uneven;
    const c = Math.cos(yaw),
      s = Math.sin(yaw);
    const pos = (u: number, y: number, d: number): [number, number, number] => [
      x + c * u + s * (radius + d),
      y,
      z - s * u + c * (radius + d),
    ];
    const span = (d: number) => (curve ? 2 * (radius + d) * Math.tan(Math.PI / 20) : width);
    // Where this bay meets the tunnel: the middle of the opening, in the bay's own metres.
    const middle = L / 2 - x,
      gap = side === 0 && !curve && Math.abs(middle) < width / 2 + 3 ? middle : undefined;
    /** A box as it stands, or what the tunnel leaves of it. */
    const parts = (u: number, y: number, d: number, w: number, h: number) =>
      gap === undefined ? [{ u, y, w, h }] : carve(mouth, u - gap, y, d, w, h).map((p) => ({ ...p, u: p.u + gap }));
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
      const whole = roll || pitch;
      // Sloping rails go as a whole: they are narrow, and end at the opening.
      if (whole && gap !== undefined && !parts(u, y, d, 0.1, 0.1).some((p) => p.w > 0.09)) return;
      for (const p of whole ? [{ u, y, w, h }] : parts(u, y, d, w, h)) structure.add(...pos(p.u, p.y, d), p.w, p.h, depth, colour, yaw, roll, pitch);
    }
    const fans = seats(),
      fittings = new Blocks();
    nearby.push(fans);
    const visitors = (i - awayStart + bays.length) % bays.length < Math.round(bays.length * awayShare);
    if (image && !closed && !curve && occupancy > 0.08 && quality > 0 && (i % 3 === 0 || (i === awayStart && visitors))) {
      const team = visitors ? away : home;
      block(-1, 2.49, -1.14, 0.032, 2.24, 0.032, "#cdd5d8");
      // Bands with crisp edges: the rows of the cloth end where the colours change.
      const plane = new T.PlaneGeometry(1.86, 1.11, 12, 5).translate(0.93, 0, 0),
        rows = [0.555, 0.42, 0.26, -0.26, -0.42, -0.555];
      for (let j = 0; j < plane.attributes.position.count; j++) plane.attributes.position.setY(j, rows[Math.floor(j / 13)]);
      const fabric = plane.toNonIndexed();
      plane.dispose();
      const stripes = new Float32Array(fabric.attributes.position.count * 3);
      const edge = new T.Color(team.kit_secondary),
        main = new T.Color(team.kit_primary);
      for (let j = 0; j < fabric.attributes.position.count; j++) (Math.floor(j / 72) % 2 ? edge : main).toArray(stripes, j * 3);
      fabric.setAttribute("color", new T.BufferAttribute(stripes, 3));
      const cloth = new T.Mesh(fabric, new T.MeshLambertMaterial({ vertexColors: true, side: T.DoubleSide }));
      cloth.position.set(...pos(-1, 3.04, -1.15));
      cloth.rotation.y = yaw;
      scene.add(cloth);
      flags.push({ cloth, team: Number(visitors) });
    }
    structure.light = 1;
    block(0, 0.58, -0.45, span(0) + 0.05, 1.36, 1.1, design?.style === "heritage" ? 0x894a39 : 0xb5babc);
    block(0, 1.3, -0.96, span(-1) + 0.06, 0.12, 0.22, stand?.colour ?? homeColour);
    for (let k = -1; k <= 1; k++) block(k * span(0) * 0.4, 1.52, -0.89, 0.045, 0.54, 0.05, "#9ba1a5");
    block(0, 1.78, -0.89, span(-0.89) + 0.07, 0.04, 0.05, "#b5b7b5");
    let back = 0;
    const cover = stand?.cover ?? venue.visuals?.covered_pct ?? 100,
      roofFraction = cover / 100;
    const levels = own?.levels ?? [
          { rows: lower, rise: 0.365, base: 1.2, depth: 0 },
          ...(upper ? [{ rows: upper, rise: 0.49, base: lower * 0.365 + 5, depth: lower * 0.8 + 1 }] : []),
        ];
    const { small, tall, clearance, roofY } = own ?? above(levels, roofFraction > 0);
    // A low open terrace backs onto a grass bank instead of a wall.
    const banked = stand && small && !tall && !bowl?.closed[side] && side > 0;
    const seatColour = seatPaint
      .set(stand?.colour ?? (visitors ? away.kit_primary : homeColour))
      .multiplyScalar(0.77)
      .getHex();
    for (const [tier, { rows, rise, base, depth }] of levels.entries()) {
      const next = levels[tier + 1];
      for (let row = 0; row < rows; row++) {
        const d = depth + row * 0.8;
        const y = base + row * rise;
        const w = span(d);
        // How deep this row sits under a roof or under the deck above.
        const shelter = Math.max(roofFraction * T.MathUtils.smoothstep(row / rows, 0.04, 0.97), next && d > next.depth ? 0.9 : 0);
        if (image) structure.light = (1 - shelter * 0.62) * (night ? 0.72 : 1) * (finish?.wet && shelter < 0.5 ? 0.68 : 1);
        block(0, y - 0.24, d, w + 0.17, 0.48, 0.81, step[row % 2]);
        if (endWall) {
          // Taper the gable with the rake. Carry each tier into the frame
          // below it without filling the open sightlines of the lower deck.
          const edge = endWall * (w / 2 + 0.09);
          const bottom = tier && d < back ? base - 1.25 : 0;
          block(edge, (y + bottom) / 2, d, 0.21, y - bottom + 0.17, 0.83, palette[0]);
          block(edge, y + 0.27, d, 0.27, 0.41, 0.83, palette[1]);
          if (row % 5 === 0) block(edge + endWall * 0.18, y * 0.5, d, 0.27, y, 0.26, palette[1]);
        }
        const aisle = !curve || i % 2 === 0;
        const tunnel = aisle && !small && row >= 4 && row <= 9 && !(gap !== undefined && Math.abs(-w / 2 + 2.58 - gap) < 4.1);
        if (aisle) {
          block(-w / 2 + 0.64, y + 0.025, d, 1.22, 0.07, 0.8, "#69717a");
          block(-w / 2 + 0.64, y + 0.057, d - 0.35, 1.21, 0.015, 0.09, "#d8b864");
          if (quality && row % 4 === 0) block(-w / 2 + 1.26, y + 0.43, d, 0.045, 0.84, 0.045, "#b4bcc3");
          if (quality) block(-w / 2 + 1.26, y + 0.85, d, 0.05, 0.05, 1, "#abb4bf", 0, -Math.atan(rise / 0.8));
        }
        if (tunnel && row === 4) {
          // A concrete way through to the concourse, darker the further in.
          block(-w / 2 + 2.58, y + 1.24, d + 0.62, 2.5, 2.5, 0.15, "#060c15");
          block(-w / 2 + 2.58, y + 2.56, d + 1.95, 2.9, 0.22, 4.5, "#b8b5a9");
          for (const edge of [-1, 1]) block(-w / 2 + 2.58 + edge * 1.36, y + 1.3, d + 1.95, 0.18, 2.6, 4.3, "#b5babc");
          block(-w / 2 + 2.58, y + 2.29, d - 0.11, 0.78, 0.25, 0.025, "#23b488");
          for (const edge of [-1, 1]) {
            block(-w / 2 + 2.58 + edge * 1.28, y + 1.22, d - 0.19, 0.15, 2.45, 0.45, "#434f61");
            block(-w / 2 + 2.58 + edge * 0.99, y + 0.54, d - 0.29, 0.048, 1.12, 0.048, "#e5b043");
          }
        }
        const start = aisle ? (tunnel ? 4 : 1.48) : 0.14;
        // A bank at distance, individual moulded backs and hinges in the
        // front rows. Empty places must still read as seats from pitch level.
        const close = tier === 0 && row < budget.rows;
        if (w > start + 0.14) {
          banks.light = structure.light;
          for (const p of parts((start - 0.14) / 2, y + 0.34, d + 0.22, w - start - 0.14, close && quality >= 2 ? 0.24 : 0.39))
            banks.add(...pos(p.u, p.y, d + 0.22), p.w, p.h, 0.085, seatColour, yaw);
        }
        if (closed) {
          if (row % 3 === 0) block(0, y + 0.72, d, span(d), 0.14, 0.22, 0xee9c19);
          continue;
        }
        if (!image) continue;
        let previousFan = -1;
        for (let u = -w / 2 + start + 0.26; u < w / 2 - 0.18; u += 0.56) {
          if (gap !== undefined && (parts(u, y + 0.6, d, 0.6, 0.6)[0]?.w ?? 0) < 0.59) continue;
          const scale = new T.Vector3(0.565 + random() * 0.075, 0.97 + random() * 0.17, 1);
          const across = u + (random() - 0.5) * 0.09, turn = (random() - 0.5) * 0.16;
          const matrix = new T.Matrix4().makeRotationY(yaw + Math.PI + turn).scale(scale);
          matrix.setPosition(...pos(across, y + seatHeight(scale.y), d + (random() - 0.5) * 0.13));

          const empty = random() > occupancy;
          const shade = (0.68 + random() * 0.43) * (1 - shelter * 0.49) * (night ? 0.71 : 1);
          if (empty) {
            if (close && quality === 1) block(u, y + 0.6, d + 0.12, 0.46, 0.48, 0.08, seatColour);
          } else {
            const group = close ? fans : distant;
            group.matrices.push(matrix);
            const fan = unlike(Math.floor(random() * 24), previousFan, seatNoise);
            previousFan = fan;
            group.data.push(fan, visitors ? 1 : 0, random(), shade);
            // Use the steps to the tunnel or the rear of an open stand.
            const outlet = aisle && !small && rows > 5 && !(gap !== undefined && Math.abs(-w / 2 + 2.58 - gap) < 4.1);
            group.routes!.push({ across: across + w / 2 - (aisle ? 0.67 : -0.44),
              steps: (outlet ? 4 : rows) - row, rise, turn, tunnel: outlet });
          }
          if (close) {
            fittings.add(...pos(u, y + 0.39, d), 0.46, 0.075, 0.36, empty ? seatColour : 0x222636, yaw);
            if (quality >= 2) {
              const enamel = seatPaint.set(seatColour).multiplyScalar(0.82 + seatNoise() * 0.34).getHex();
              fittings.add(...pos(u, y + 0.58, d + 0.19), 0.48, 0.43, 0.076, enamel, yaw, 0, 0.12);
              if (empty) {
                fittings.add(...pos(u, y + 0.81, d + 0.211), 0.43, 0.048, 0.081, enamel, yaw);
                fittings.add(...pos(u, y + 0.24, d + 0.125), 0.09, 0.45, 0.11, 0x434c55, yaw);
              }
            }
          }
        }
      }
      back = depth + rows * 0.8;
      const high = base + rows * rise;
      structure.light = image && roofFraction && night ? 0.72 : 1;
      if (next) {
        // The wall behind this deck reaches the underside of the next one, or
        // its first row. Columns carry the overhang.
        const under = next.base + (Math.max(0, back - next.depth) / 0.8) * next.rise - 0.45;
        const front = next.depth - 0.52,
          wall = Math.max(back, front + 0.3),
          column = Math.min(back - 0.3, next.depth + 0.3);
        block(0, (high + under) / 2 - 0.3, wall, span(wall) + 0.25, under - high + 0.7, 0.5, "#32404f");
        const foot = base + ((column - depth) / 0.8) * rise,
          head = next.base - 0.9;
        for (let k = 0; k < 5; k++) block((k / 5 - 0.4) * span(column), (foot + head) / 2, column, 0.26, head - foot, 0.26, 0x4a525a);
        // The parapet of the next deck carries the name of the stand.
        block(0, next.base - 0.18, front, span(front) + 0.08, 1.5, 0.3, "#111c29");
        boards.add(names?.[side] ?? ribbons[visitors ? 3 : i % 3], span(front - 0.17), 1.2, ...pos(0, next.base - 0.2, front - 0.17), yaw + Math.PI);
        block(0, next.base + 0.61, front, span(front) + 0.04, 0.08, 0.36, "#d1dae3");
      } else {
        if (!banked) block(0, (high + roofY) / 2 - 0.7, back, span(back) + 0.25, clearance, 0.6, "#2b353f");
      }
    }
    // Front edge of the roof, seen from the first row.
    const lip = back - (back - (levels.length > 1 ? 3 : 1)) * roofFraction;
    // A taller stand shows a gable above the roof of its lower neighbour.
    if (uneven && beside && Math.min(cover, beside.cover) > 0 && roofY - beside.roofY > 0.3) {
      const drop = Math.min(clearance, roofY - beside.roofY + 0.2);
      block(uneven * (span(back / 2) / 2 + 0.06), roofY - drop / 2, (lip + back + 1) / 2, 0.16, drop, back + 1 - lip, palette[2]);
    }
    const trim = fittings.build(scene, true);
    if (trim) {
      trim.receiveShadow = quality >= 2;
      trim.computeBoundingSphere();
      fine.push(trim);
    }
    if (banked) {
      const top = roofY - clearance,
        run = top * 1.9,
        w = span(back);
      block(0, top / 2 - 0.1, back + run / 2, w + 0.1, 0.24, Math.hypot(top, run), bank, 0, Math.atan2(top, run));
      // Earth below the slope closes its ends.
      for (let k = 0; k < 7; k++) block(0, ((k + 0.5) * top) / 8 - 0.1, back + (run * (7 - k)) / 16, w, top / 8, (run * (7 - k)) / 8, bank);
      for (const y of [0.55, 1.05]) block(0, top + y, back + 0.1, w, 0.05, 0.05, "#b8bdc1");
      for (const f of [-0.33, 0, 0.33]) block(f * w, top + 0.5, back + 0.1, 0.06, 1.1, 0.06, "#9ba1a5");
    } else if (stand) {
      const w = span(back);
      const doors = roofY > 6;
      block(0, roofY / 2 - 0.65, back + 0.48, w + 0.12, roofY - 1.3, 0.72, palette[0]);
      block(0, roofY - 1.1, back + 0.91, w + 0.1, 1.9, 0.27, palette[1]);
      if (doors) {
        block(0, 1.7, back + 0.92, w * 0.66, 3.4, 0.26, 0x1d2b3a);
        block(0, 3.57, back + 1.21, w * 0.78, 0.23, 1.23, stand.colour);
      }
      for (const f of [-0.44, -0.22, 0, 0.22, 0.44]) block(w * f, roofY * 0.49, back + 1.08, 0.24, roofY * 0.94, 0.31, palette[1]);
      // Recessed concourse windows and sill bands break up tall elevations.
      for (let y = 6.5; y < roofY - 4.7; y += 4.6) {
        block(0, y, back + 0.96, w, 1.76, 0.16, design?.style === "arena" ? 0x7a9eac : 0x384c58);
        block(0, y - 0.97, back + 1, w, 0.16, 0.48, 0xb8b5a9);
      }
      for (const f of doors ? [-0.25, 0, 0.25] : []) {
        block(w * f, 1.62, back + 1.14, 0.085, 3.24, 0.13, 0xa7b0b7);
        block(w * f + 0.4, 2.9, back + 1.15, 0.63, 0.14, 0.06, 0x78dfbe);
      }
      if (centre && doors) boards.add(ribbons[1], width * 1.95, 2, ...pos(0, roofY - 1.9, back + 1.36), yaw);
      if (stand.hospitality) {
        block(0, roofY - 3, back + 1.08, w, 2.46, 0.42, 0x30495b);
        block(0, roofY - 3, back - 0.44, w, 2.36, 0.24, 0x203847);
        for (let j = -2; j <= 2; j++) block((w * j) / 5, roofY - 3, back - 0.59, 0.11, 2.32, 0.12, 0x92b8cc);
        block(0, roofY - 4.26, back - 0.88, w, 0.17, 1.64, 0xe9dcc0);
      }
      if (centre) {
        if (roofY > 8.2) boards.add(names![side], width * 1.6, 1.6, ...pos(0, 5.04, back + 1.52), yaw);
        if (side) boards.add(names![side], width * 0.98, 0.93, ...pos(0, 0.67, -1.03), yaw + Math.PI);
      }
      if (closed) {
        for (const e of [-1, 1]) block(e * span(0) * 0.4, roofY * 0.45, -1.05, 0.17, roofY * 0.9, 0.23, 0xafb4b5);
        for (let y = 2; y < roofY - 1; y += 2.5) {
          block(0, y, -1.16, span(0), 0.17, 0.43, 0x6d767d);
          block(0, y + 1, -1.19, span(0) * 0.83, 0.17, 0.15, 0xb8bfc1, Math.atan2(2, span(0) * 0.8));
        }
        for (let k = -4; k <= 4; k++) block((k * span(0)) / 9, 1.2, -1.45, span(0) / 9, 2.4, 0.18, k % 2 ? 0x303744 : 0xffac26);
      }
    }
    // A video board hangs clear of the seating in the central end bays.
    if (
      (design?.screens ?? 2) >= (side === 1 ? 1 : 2) &&
      !curve &&
      Math.abs(Math.sin(yaw)) > 0.99 &&
      Math.abs(z - W / 2) < width * 0.51 &&
      z <= W / 2 + 0.01
    ) {
      // Without a roof it stands on two posts behind the last row.
      const y = roofFraction > 0 ? roofY - 2.52 : roofY + 2.6,
        d = roofFraction > 0 ? back - 0.7 : back + 0.2;
      if (!roofFraction) for (const e of [-3.4, 3.4]) block(e, y / 2, d + 0.3, 0.36, y, 0.36, "#637486");
      block(0, y, d, 9.84, 3.43, 0.38, "#080f17");
      boards.add(screen, 9.6, 3.2, ...pos(0, y, d - 0.22), yaw + Math.PI);
    }
    // Roof sheets, lighting gantry and triangular steel bracing.
    if (roofFraction > 0) {
      // The frame of a small roof is lighter and leaves room for heads.
      const hang = small ? 0.5 : 1;
      const run = back + 2 - lip;
      // Taper the corner canopies so the inner edges follow the radius.
      if (stand) {
        for (let j = -2; j <= 2; j++) block(j * span(lip) * 0.19, roofY + 0.17, lip + run / 2, 0.09, 0.11, run, palette[1]);
      }
      const slices = curve ? 4 : 1;
      // Clear panels along the front edge let light through to the turf.
      const clear = stand ? Math.min(3.4, run * 0.24) : 0;
      if (clear)
        for (let k = 0; k < (curve ? 2 : 1); k++) {
          const part = clear / (curve ? 2 : 1),
            d = lip + (k + 0.5) * part;
          details.add(...pos(0, roofY + 0.04, d), span(d + part / 2) + 0.16, 0.08, part + 0.02, skylight, yaw);
        }
      for (let k = 0; k < slices; k++) {
        const sheet = run - clear,
          d = lip + clear + ((k + 0.5) * sheet) / slices;
        canopies.add(
          ...pos(0, roofY, d),
          span(d + sheet / (2 * slices)) + 0.18,
          0.26,
          sheet / slices + 0.05,
          design ? palette[2] : "#435068",
          yaw,
        );
      }
      block(0, roofY - 2.75 * hang, back, 0.31, 5.5 * hang, 0.35, "#637486");
      block(0, roofY - 0.56 * hang, lip, span(lip) + 0.13, 1.25 * hang, 0.37, "#152132");
      block(0, roofY + 0.15, lip, span(lip) + 0.13, 0.18, 0.43, "#98a9b7");
      block(0, roofY - 1.29 * hang, lip, span(lip) + 0.13, 0.14, 0.41, "#758395");
      const struts = [0, 4, 8, 12][quality];
      for (let k = 0; k < struts; k++) {
        const stride = run / struts,
          depth = lip + (k + 0.5) * stride;
        block(0, roofY - 1.12 * hang, depth, 0.16, 0.14, Math.hypot(stride, 2 * hang), "#81909e", 0, (k % 2 ? 1 : -1) * Math.atan2(2 * hang, stride));
        block(0, roofY - 2.12 * hang, depth, 0.18, 0.17, stride + 0.04, "#8a98a6");
        block(0, roofY - 0.2, depth, span(depth) + 0.1, 0.16, 0.21, "#657386");
      }
      if (quality >= 1 && !small) {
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
      if (!design || !design.towers) lampRow(span(lip) * 0.78, 0.8, ...pos(0, roofY - 0.55, lip - 0.21), yaw + Math.PI);
    } else if (design && !design.towers) {
      block(0, roofY + 1.6, back + 0.3, 0.3, 4.4, 0.3, "#637486");
      lampRow(span(back) * 0.75, 0.9, ...pos(0, roofY + 3.4, back), yaw + Math.PI);
    }
    if (!curve || span(-3.55) > 2) {
      const board = -3.55;
      block(0, 0.48, board, span(board), 0.99, 0.24, "#15171e");
      if (gap !== undefined) {
        for (const p of parts(0, 0.51, board, width - 0.03, 0.9)) if (p.w > 0.4) boards.add(short(i, p.w), p.w, p.h, ...pos(p.u, p.y, board - 0.17), yaw + Math.PI);
      } else if (!curve) boards.add(ads[i % ads.length], width - 0.03, 0.9, ...pos(0, 0.51, board - 0.17), yaw + Math.PI);
    }
  });
  // Open grounds use freestanding corner towers. Larger bowls carry
  // additional lamps above the roof on lattice columns.
  if (!design || design.towers)
    for (const [x, y, z] of masts(design, size, L, W)) {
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
  const lit = new Blocks();
  const club = { name: home.name, colours: [homeColour, home.kit_secondary] as [string, string], crest: brands?.[0].crest };
  structure.light = image ? (night ? 0.72 : 1) : 1;
  tunnelWalls(mouth, level, L, W, structure, details, lit, club);
  if (design ? design.tunnel : size >= 8000) coveredTunnel(scene, L, W + FRONT + ARCH, W + FRONT + mouth.front - 0.2, club, quality, night);
  lit.build(scene);
  if (image || !design || design.dugouts) dugouts(scene, L, W, [home, away], quality, !design || design.dugouts);
  // Old brick has seen more weather than a new arena. Only an old ground rusts.
  const old = design?.style === "heritage",
    wear = old ? 0.34 : design?.style === "arena" ? 0.05 : 0.1;
  const trimmings = details.build(scene, true);
  finish?.dress(trimmings, wear);
  // Under the lamps no roof throws a shadow, so the stands need not look for one.
  const shaded = quality >= 1 && !night;
  const terraces = structure.build(scene, true);
  finish?.dress(terraces, wear);
  const seating = banks.build(scene, true);
  if (seating) {
    if (image) {
      (seating.material as T.Material).dispose();
      seating.material = seatMaterial();
    }
    seating.receiveShadow = shaded;
  }
  if (terraces) terraces.receiveShadow = shaded;
  boards.build(scene, night && quality > 0 ? lamp : undefined);
  const roof = canopies.build(scene, true);
  finish?.dress(roof, 0);
  if (roof) roof.castShadow = !night && budget.shadow > 0;
  const frame = steel.build(scene, true);
  finish?.dress(frame, old ? wear : 0);
  if (!image) {
    scoreboard(0, "0–0");
    return Object.assign(() => 0, { exit: { arch: FRONT + ARCH, door: FRONT + mouth.end } });
  }
  const animate = hybridCrowd(scene, distant, nearby, image, home.kit_primary, away.kit_primary, budget, fans);
  const wave = wavedFlags(scene, [distant, ...nearby], [home, away], brands, L, W, quality, night);
  const draw = (
    time: number,
    team: number,
    age: number,
    camera: T.PerspectiveCamera,
    height: number,
    minute: number,
    score: string,
    pulse: Pulse,
    angle?: Angle,
  ) => {
    scoreboard(minute, score);
    const welcome = greeting(angle);
    wave(time, welcome, pulse);
    const focal = 0.5 * height * camera.projectionMatrix.elements[5];
    for (const mesh of fine) {
      const bounds = mesh.boundingSphere!;
      const distance = camera.position.distanceTo(bounds.center) - bounds.radius;
      mesh.visible = distance < focal / [Infinity, 21, 14, 9][quality];
    }
    for (const { cloth, team } of flags) {
      const { position: p, normal: n } = cloth.geometry.attributes;
      const amp = pulse.reaction === team ? 0.14 + 0.16 * pulse.energy : 0.14;
      const phase = time * 4.1 + cloth.position.x;
      cloth.rotation.z = 0.065 * Math.sin(phase);
      for (let j = 0; j < p.count; j++) {
        const x = p.getX(j),
          fold = phase - 4.55 * x + p.getY(j) * 1.1,
          turn = amp * x * Math.cos(fold);
        p.setZ(j, x * amp * Math.sin(fold));
        // The bands have edges of their own, so the light comes from the wave and not from the faces.
        const across = 4.55 * turn - amp * Math.sin(fold),
          up = -1.1 * turn,
          size = 1 / Math.hypot(across, up, 1);
        n.setXYZ(j, across * size, up * size, size);
      }
      p.needsUpdate = n.needsUpdate = true;
    }
    return animate(time, team, age, camera, height, pulse, welcome);
  };
  return Object.assign(draw, { exit: { arch: FRONT + ARCH, door: FRONT + mouth.end } satisfies Exit });
}
