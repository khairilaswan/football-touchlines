import * as T from "three";
import type { Point } from "../facilities/estate/architecture";
import { chairsFor, desk, onDesk } from "./desk";
import { pitch, type Bench } from "./shapes";
import type { KindId } from "./looks";
import type { Facts } from "./types";

// What only an office has. The screens, the board and the papers show what
// the game knows today. As in `furniture.ts`, a piece faces +z.

const dark = 0x1c1d20,
  metal = 0x3a3d41,
  paper = "#f4f1e8",
  ink = "#1d242c";

/** A chair at (x, z) in the cloth of the piece, on a sled of bent steel. `yaw` 0 faces +z. */
function visitorChair(b: Bench, x: number, z: number, yaw: number) {
  b.s.turned(x, z, yaw, () => {
    const { tint, cloth } = b;
    for (const e of [-1, 1])
      b.bent(
        [[e * 0.255, 0.66, -0.2], [e * 0.265, 0.66, 0.2], [e * 0.262, 0.4, 0.235], [e * 0.255, 0.02, 0.22], [e * 0.255, 0.014, 0.05], [e * 0.255, 0.014, -0.24]],
        0.011,
        "steel",
        0xa9aeb1,
        40,
      );
    for (const v of [-0.23, 0.215]) b.s.pipe([-0.255, 0.014, v], [0.255, 0.014, v], 0.009, 0xa9aeb1);
    for (const e of [-1, 1]) b.soft([0.045, 0.022, 0.24], "rubber", dark, [e * 0.262, 0.675, 0.03], undefined, 0.01);
    b.soft([0.48, 0.07, 0.48], cloth, tint, [0, desk.seat - 0.05, 0.02], [-0.04, 0, 0], 0.03);
    b.soft([0.46, 0.46, 0.05], cloth, tint, [0, 0.7, -0.25], [-0.16, 0, 0], 0.022);
    for (const e of [-1, 1]) b.s.pipe([e * 0.2, 0.41, -0.2], [e * 0.2, 0.62, -0.26], 0.011, 0xa9aeb1);
  });
}

/** The manager's own chair: a high back on a star with castors. */
function managerChair(b: Bench, z: number) {
  const { pipe } = b.s;
  for (let i = 0; i < 5; i++) {
    const a = (i / 5) * Math.PI * 2;
    pipe([0, 0.085, z], [Math.sin(a) * 0.28, 0.06, z + Math.cos(a) * 0.28], 0.016, 0xa9aeb1);
    b.rod(0.026, 0.05, "rubber", 0x101113, [Math.sin(a) * 0.28, 0, z + Math.cos(a) * 0.28]);
  }
  b.rod(0.026, 0.32, "steel", 0x55595d, [0, 0.08, z]);
  b.soft([0.52, 0.09, 0.5], b.cloth, b.tint, [0, 0.43, z], undefined, 0.035);
  for (let i = 0; i < 5; i++) b.soft([0.5, 0.145, 0.07], b.cloth, b.tint, [0, 0.58 + i * 0.138, z - 0.25 - i * 0.022], [-0.16, 0, 0], 0.033);
  for (const e of [-1, 1]) {
    b.soft([0.06, 0.03, 0.28], "rubber", dark, [e * 0.3, 0.66, z + 0.02], undefined, 0.012);
    pipe([e * 0.26, 0.43, z], [e * 0.3, 0.65, z], 0.012, 0xa9aeb1);
  }
}

/** Text that ends with a dot when there is no room for all of it. */
function line(g: CanvasRenderingContext2D, text: string, x: number, y: number, wide: number) {
  let t = text;
  while (t.length > 3 && g.measureText(t).width > wide) t = t.slice(0, -2).trimEnd() + "…";
  g.fillText(t, x, y);
}

function mail(g: CanvasRenderingContext2D, { unread, subjects }: Pick<Facts, "unread" | "subjects">, colour: string) {
  const [w, h] = [640, 400];
  g.fillStyle = "#eef1f4";
  g.fillRect(0, 0, w, h);
  g.fillStyle = "#1b2530";
  g.fillRect(0, 0, w, 52);
  g.fillStyle = colour;
  g.fillRect(0, 48, w, 4);
  g.fillStyle = "#fff";
  g.font = "bold 24px sans-serif";
  g.fillText("Inbox", 22, 34);
  if (unread) {
    g.textAlign = "right";
    g.font = "20px sans-serif";
    g.fillText(`${unread} unread`, w - 22, 33);
    g.textAlign = "left";
  }
  const rows = subjects.slice(0, 6);
  for (let i = 0; i < 6; i++) {
    const y = 64 + i * 55;
    g.fillStyle = "#ffffff";
    g.fillRect(14, y, w - 28, 49);
    if (!rows[i]) continue;
    g.fillStyle = i < unread ? "#2c7be5" : "#c3cbd3";
    g.beginPath();
    g.arc(36, y + 25, 7, 0, 7);
    g.fill();
    g.fillStyle = ink;
    g.font = `${i < unread ? "bold " : ""}21px sans-serif`;
    line(g, rows[i], 58, y + 32, w - 90);
  }
  if (rows.length) return;
  g.fillStyle = "#5f6b77";
  g.font = "22px sans-serif";
  g.fillText("No messages", 36, 97);
}

/** The league as a screen shows it. */
function standings(g: CanvasRenderingContext2D, table: NonNullable<Facts["table"]>, colour: string) {
  const [w, h] = [960, 540],
    { rows } = table,
    mine = rows.findIndex((r) => r.mine),
    most = 8,
    from = Math.max(0, Math.min(mine - 3, rows.length - most));
  g.fillStyle = "#0c1420";
  g.fillRect(0, 0, w, h);
  g.fillStyle = colour;
  g.fillRect(0, 0, 14, 74);
  g.fillStyle = "#fff";
  g.font = "bold 36px sans-serif";
  line(g, table.name, 38, 50, 640);
  g.fillStyle = "#8fa3b8";
  g.font = "24px sans-serif";
  g.textAlign = "right";
  g.fillText("Played", 790, 48);
  g.fillText("Points", 922, 48);
  rows.slice(from, from + most).forEach((r, i) => {
    const y = 82 + i * 56;
    g.fillStyle = r.mine ? colour : i % 2 ? "#132031" : "#101a29";
    g.fillRect(14, y, w - 28, 52);
    // Club colours can be dark or bright.
    const bright = r.mine && new T.Color(colour).getHSL({ h: 0, s: 0, l: 0 }, T.SRGBColorSpace).l > 0.6;
    g.fillStyle = bright ? "#10151c" : "#f2f5f8";
    g.font = `${r.mine ? "bold " : ""}29px sans-serif`;
    g.textAlign = "right";
    g.fillText(String(r.position), 72, y + 37);
    g.fillText(String(r.played), 790, y + 37);
    g.fillText(String(r.points), 922, y + 37);
    g.textAlign = "left";
    line(g, r.club, 98, y + 37, 590);
  });
}

const nothing: Facts = { unread: 0, subjects: [], day: ["", "", ""], next: null, table: null, shape: [], formation: "" };

/** What each of these shows. It is built again when this is different. */
export const shows: Partial<Record<KindId, (facts: Facts) => unknown>> = {
  office_desk: ({ unread, subjects, day, next }) => [unread, subjects, day, next],
  whiteboard: ({ shape, formation }) => [shape, formation],
  wall_tv: ({ table }) => [table],
};

type Build = (b: Bench) => void;
export const officeBuilders: Record<"office_desk" | "whiteboard" | "wall_tv" | "filing_cabinet", Build> = {
  office_desk(b) {
    const { box, use, pipe } = b.s,
      { primary, secondary } = b.home.kit,
      facts = b.home.facts ?? nothing,
      middle = (desk.from + desk.to) / 2,
      deep = desk.to - desk.from,
      top = desk.high;
    b.soft([2, 0.04, deep], b.grain, b.wood, [0, top - 0.02, middle], undefined, 0.01);
    use(b.grain);
    // Two drawer units, and a panel between them that stops above the knees of the visitors
    for (const e of [-1, 1]) {
      box(e * 0.76, 0.37, middle, 0.42, 0.66, deep - 0.1, b.shade(b.wood, 0.92));
      b.s.noShadow(() => {
        for (const [y, h] of [[0.2, 0.3], [0.45, 0.17], [0.625, 0.15]]) box(e * 0.76, y, desk.from + 0.046, 0.4, h - 0.012, 0.012, b.wood);
      });
      b.s.near(() => {
        use("steel");
        for (const y of [0.3, 0.49, 0.655]) box(e * 0.76, y, desk.from + 0.034, 0.14, 0.01, 0.018, b.tone > 3 ? dark : 0xb08d4a);
        use(b.grain);
      });
    }
    box(0, 0.5, desk.to - 0.26, 1.1, 0.4, 0.02, b.shade(b.wood, 0.85));
    // A pad under the hands
    b.soft([0.82, 0.004, 0.4], "paint", 0x26282b, [0, top + 0.002, desk.from + 0.22], undefined, 0.002);

    // The laptop, turned a little to the manager
    b.s.turned(onDesk.inbox[0], onDesk.inbox[2], Math.PI + 0.3, () => {
      b.soft([0.34, 0.014, 0.235], "steel", 0xb4b8bb, [0, top + 0.009, 0.03], undefined, 0.006);
      b.s.near(() => {
        use("paint");
        for (let r = 0; r < 5; r++) box(0, top + 0.0168, -0.045 + r * 0.02, 0.29, 0.002, 0.015, 0x1b1d20);
        box(0, top + 0.0168, 0.098, 0.1, 0.0015, 0.06, 0x9da2a6);
      });
      b.soft([0.34, 0.222, 0.009], "steel", 0xb4b8bb, [0, top + 0.125, -0.115], [-0.24, 0, 0], 0.004);
    });
    const open = -0.24,
      yaw = Math.PI + 0.3,
      way = new T.Vector3(0, 0, 0.0056).applyEuler(new T.Euler(open, yaw, 0, "YXZ")),
      back = new T.Vector3(0, top + 0.125, -0.115).applyEuler(new T.Euler(0, yaw, 0));
    const screen: Point = [onDesk.inbox[0] + back.x + way.x, back.y + way.y, onDesk.inbox[2] + back.z + way.z];
    b.picture(640, 400, (g) => mail(g, facts, primary), [0.325, 0.203], screen, [open, yaw, 0], 0.8);
    b.shine([screen[0], screen[1], screen[2] - 0.02], [Math.sin(yaw), 0, Math.cos(yaw)], 0.06, 0xdfe9ff, 0.05);

    // The phone, face up
    const [px, , pz] = onDesk.phone;
    b.soft([0.074, 0.009, 0.152], "paint", 0x0f1114, [px, top + 0.006, pz], [0, 0.22, 0], 0.004);
    b.picture(
      148,
      304,
      (g) => {
        g.fillStyle = "#12202e";
        g.fillRect(0, 0, 148, 304);
        g.fillStyle = primary;
        g.fillRect(0, 0, 148, 42);
        for (let i = 0; i < 4; i++) {
          g.fillStyle = "#e7edf3";
          g.fillRect(12, 56 + i * 60, 124, 50);
          g.fillStyle = "#2c7be5";
          g.beginPath();
          g.arc(30, 81 + i * 60, 10, 0, 7);
          g.fill();
          g.fillStyle = "#8a96a3";
          g.fillRect(48, 70 + i * 60, 76, 6);
          g.fillRect(48, 86 + i * 60, 52, 6);
        }
      },
      [0.068, 0.142],
      [px, top + 0.0112, pz],
      [-Math.PI / 2, Math.PI + 0.22, 0],
      0.7,
    );

    // A notepad with the next match, and a pen beside it
    const [nx, , nz] = onDesk.match;
    use("paint");
    b.soft([0.21, 0.012, 0.28], "paint", 0x2a2d31, [nx, top + 0.01, nz], [0, -0.06, 0], 0.004);
    b.picture(
      420,
      560,
      (g) => {
        g.fillStyle = paper;
        g.fillRect(0, 0, 420, 560);
        g.fillStyle = primary;
        g.fillRect(0, 0, 420, 16);
        g.strokeStyle = "#c9d6e2";
        g.lineWidth = 2;
        for (let y = 120; y < 550; y += 44) {
          g.beginPath();
          g.moveTo(24, y);
          g.lineTo(396, y);
          g.stroke();
        }
        g.fillStyle = "#27405e";
        g.font = "bold 36px 'Segoe Print', 'Bradley Hand', cursive, sans-serif";
        g.fillText("Next match", 30, 76);
        g.font = "32px 'Segoe Print', 'Bradley Hand', cursive, sans-serif";
        const { next } = facts;
        // Two sides on a line each
        const words = next ? [...next.title.split(/ v /).map((t, i) => (i ? "v " + t : t)), ...next.when.split(" · ")] : ["Nothing planned"];
        words.forEach((t, i) => line(g, t, 30, 154 + i * 44, 360));
      },
      [0.19, 0.253],
      [nx, top + 0.0168, nz],
      [-Math.PI / 2, Math.PI - 0.06, 0],
    );
    b.s.near(() => b.rod(0.0045, 0.14, "paint", secondary, [nx - 0.135, top + 0.006, nz - 0.06], [Math.PI / 2, 0.5, 0]));

    // The calendar of today stands up like a tent
    const [dx, , dz] = onDesk.diary;
    const turn = Math.PI + 0.35;
    b.s.turned(dx, dz, turn, () => {
      for (const e of [-1, 1]) b.soft([0.2, 0.175, 0.005], "paint", 0x2a2d31, [0, top + 0.083, e * 0.033], [e * -0.38, 0, 0], 0.002);
    });
    const face = new T.Vector3(0, 0, 0.0365).applyAxisAngle(new T.Vector3(0, 1, 0), turn);
    b.picture(
      400,
      340,
      (g) => {
        g.fillStyle = paper;
        g.fillRect(0, 0, 400, 340);
        g.fillStyle = primary;
        g.fillRect(0, 0, 400, 76);
        g.textAlign = "center";
        g.fillStyle = new T.Color(primary).getHSL({ h: 0, s: 0, l: 0 }, T.SRGBColorSpace).l > 0.62 ? ink : "#fff";
        g.font = "bold 42px sans-serif";
        g.fillText(facts.day[0], 200, 54);
        g.fillStyle = ink;
        g.font = "bold 168px sans-serif";
        g.fillText(facts.day[1], 200, 232);
        g.font = "34px sans-serif";
        g.fillText(facts.day[2], 200, 302);
      },
      [0.19, 0.1615],
      [dx + face.x, top + 0.084, dz + face.z],
      [-0.38, turn, 0],
    );

    // A lamp, a cup and some papers
    const lamp = 0.84;
    b.turned([[0, 0], [0.075, 0], [0.072, 0.014], [0.012, 0.022], [0, 0.022]], "paint", dark, [lamp, top, 0.16]);
    b.s.near(() => pipe([lamp, top + 0.02, 0.16], [lamp + 0.03, top + 0.3, 0.2], 0.007, 0xb08d4a));
    pipe([lamp + 0.03, top + 0.3, 0.2], [lamp - 0.13, top + 0.43, 0.08], 0.007, 0xb08d4a);
    b.turned([[0.068, 0], [0.062, 0.05], [0.02, 0.085], [0, 0.088], [0, 0.08], [0.056, 0.046], [0.062, 0]], "paint", dark, [lamp - 0.14, top + 0.36, 0.07]);
    b.add(new T.SphereGeometry(0.026, 12, 8), "paint", 0xffe2b4, [lamp - 0.14, top + 0.385, 0.07], undefined, b.evening ? 1.2 : 0);
    b.shine([lamp - 0.14, top + 0.35, 0.07], [0, -1, 0], 0.9, undefined, 0.02);
    b.turned([[0, 0], [0.036, 0], [0.041, 0.09], [0.037, 0.09], [0.032, 0.008], [0, 0.008]], "paint", primary, [0.2, top, -0.02]);
    use("paint");
    for (const [i, c] of [0xeae6dc, 0xd8d2c4, 0xf1eee6].entries()) box(-0.68, top + 0.003 + i * 0.004, -0.27, 0.21, 0.004, 0.297, c, 0.1 + i * 0.07);

    managerChair(b, desk.manager);
    for (const x of chairsFor(b.visitors)) visitorChair(b, x, desk.visitors, Math.PI);
  },

  whiteboard(b) {
    const { box, use } = b.s,
      [w, h] = [1.5, 1],
      { primary } = b.home.kit,
      { shape, formation } = b.home.facts ?? nothing;
    use(b.grain);
    for (const e of [-1, 1]) {
      box(0, h / 2 + e * (h / 2 - 0.0125), 0.024, w, 0.025, 0.048, b.wood);
      box(e * (w / 2 - 0.0125), h / 2, 0.024, 0.025, h - 0.05, 0.048, b.wood);
    }
    b.soft([0.7, 0.012, 0.05], "steel", 0xa9aeb1, [0, 0.03, 0.07], undefined, 0.005);
    b.s.near(() => {
      for (const [x, c] of [[-0.2, 0xb3261e], [-0.05, 0x1f4fa0], [0.1, 0x16181a]]) b.rod(0.007, 0.12, "paint", c, [x, 0.043, 0.075], [0, 0, -Math.PI / 2]);
    });
    b.picture(
      1160,
      760,
      (g) => {
        g.fillStyle = "#1f7a52";
        g.fillRect(0, 0, 1160, 760);
        pitch(g, 40, 84, 1080, 640, "#e9ece4");
        g.fillStyle = "#f2f4ee";
        g.font = "bold 38px sans-serif";
        g.fillText(formation || b.home.club, 42, 56);
        for (const { x, y } of shape) {
          const [u, v] = [58 + x * 1040, 104 + y * 600];
          g.fillStyle = "rgba(0,0,0,.25)";
          g.beginPath();
          g.arc(u + 3, v + 5, 25, 0, 7);
          g.fill();
          g.fillStyle = primary;
          g.beginPath();
          g.arc(u, v, 24, 0, 7);
          g.fill();
          g.strokeStyle = "#fff";
          g.lineWidth = 5;
          g.stroke();
        }
      },
      [w - 0.05, h - 0.05],
      [0, h / 2, 0.04],
    );
  },

  wall_tv(b) {
    const { box, use } = b.s,
      facts = b.home.facts ?? nothing;
    use("paint");
    b.soft([1.34, 0.78, 0.035], "paint", 0x0c0d0f, [0, 0.39, 0.0425], undefined, 0.006);
    box(0, 0.39, 0.012, 0.5, 0.3, 0.025, metal);
    if (!facts.table?.rows.length) return;
    const { table } = facts;
    b.picture(960, 540, (g) => standings(g, table, b.home.kit.primary), [1.31, 0.737], [0, 0.395, 0.0605], undefined, 0.75);
    b.shine([0, 0.39, 0.09], [0, 0, 1], 0.3, 0xbfd2ee, 0.9);
  },

  filing_cabinet(b) {
    const { box, use } = b.s;
    use(b.grain);
    box(0, 0.67, -0.01, 0.46, 1.28, 0.57, b.shade(b.wood, 0.9));
    box(0, 0.02, -0.03, 0.42, 0.04, 0.5, dark);
    b.s.noShadow(() => {
      for (let i = 0; i < 4; i++) box(0, 0.195 + i * 0.315, 0.28, 0.44, 0.303, 0.016, b.wood);
    });
    b.s.near(() => {
      for (let i = 0; i < 4; i++) {
        use("steel");
        box(0, 0.25 + i * 0.315, 0.298, 0.13, 0.014, 0.022, 0xb5babc);
        use("paint");
        box(0, 0.3 + i * 0.315, 0.29, 0.09, 0.03, 0.006, 0xf1eee6);
      }
    });
    use("paint");
    [0x2c4a6b, 0xe4ddcd, 0x9c3b2e].forEach((c, i) => box(-0.04, 1.325 + i * 0.03, -0.05, 0.3 - i * 0.015, 0.028, 0.23, c, 0.1 * i));
  },
};
