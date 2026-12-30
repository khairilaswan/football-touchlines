import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import type { TeamBrand } from "./brand";
import { presets } from "./quality";
import { mountStadiumModel, type LoadedStadiumModel } from "./stadiumModel";

const { document } = globalThis;
let words: string[] = [];
let stamped = 0;
beforeAll(() => {
  // Keeps the words that are painted and counts the pictures. The pixels do not matter here.
  const pen = new Proxy(
    {},
    {
      get: (_, key) => {
        if (key === "fillText" || key === "strokeText") return (text: string) => words.push(text);
        if (key === "drawImage") return () => stamped++;
        return () => ({ addColorStop() {}, width: 10, actualBoundingBoxAscent: 5, actualBoundingBoxDescent: 0, data: new Uint8ClampedArray(4 * 64 * 64) });
      },
      set: () => true,
    },
  );
  const make = () => ({ getContext: () => pen });
  globalThis.document = { createElement: make } as unknown as Document;
});
afterAll(() => {
  Object.assign(globalThis, { document });
});

const club = (id: number, name: string, short_name: string) => ({ club_id: id, name, short_name, kit_primary: "#8c1d2f", kit_secondary: "#ffffff" });
const home = club(7, "Riverton City", "Riverton"),
  away = club(8, "Kestrel Town", "Kestrel");
const mark = (name: string) => ({ name, colours: ["#101010", "#ffffff"] });
const team = (names: string[]): TeamBrand => ({
  crest: { width: 64, height: 64 } as unknown as TeamBrand["crest"],
  maker: mark(names[0]),
  shirt: mark(names[1]),
  partner: names[2] ? mark(names[2]) : undefined,
});

/** One fan in the stand is enough for the flags to be painted. */
function seatTable() {
  const view = new DataView(new ArrayBuffer(16 + 12));
  view.setUint32(0, 0x53575346, true);
  view.setUint16(4, 1, true);
  view.setUint32(8, 1, true);
  view.setUint16(12, 1, true);
  view.setUint16(14, 12, true);
  view.setInt16(2 + 16, 135, true);
  view.setInt16(4 + 16, 4600, true);
  return view.buffer;
}

function dress(nameless: boolean, brands: [TeamBrand, TeamBrand] | undefined) {
  words = [];
  stamped = 0;
  const root = new T.Group();
  const board = new T.Mesh(new T.PlaneGeometry(20, 1), new T.MeshStandardMaterial());
  board.name = "Hook_LED_Far";
  const screen = new T.Mesh(new T.PlaneGeometry(8, 3), new T.MeshStandardMaterial());
  screen.name = "Hook_Scoreboard_NW";
  root.add(board, screen);
  const loaded: LoadedStadiumModel = {
    slug: "test",
    source: "builtin",
    root,
    seatsBuffer: seatTable(),
    meta: {
      schema: "fsw.stadium.v1",
      slug: "test",
      version: "1",
      name: "Test",
      assets: { model: "model.glb" },
      pitch: { length: 105, width: 68 },
      surfaces: { scoreboards: [{ node: "Hook_Scoreboard_NW" }], led_boards: [{ node: "Hook_LED_Far", repeat_x: 3 }], nameless },
    },
  };
  mountStadiumModel(new T.Scene(), loaded, { home, away, stadium: "The Meadow", attendance: null, away_attendance: null } as never, 105, 68, false, new T.Texture(), presets.high, undefined, brands);
  return words.join(" | ").toUpperCase();
}

const brands: [TeamBrand, TeamBrand] = [team(["Aurex", "Qubix", "Nexora"]), team(["Kestra", "Torvik", ""])];

test("a nameless ground paints colours, sponsors and the score, but no club, crest or stadium", () => {
  for (const given of [brands, undefined]) {
    const seen = dress(true, given);
    for (const name of ["RIVERTON", "KESTREL", "MEADOW"]) expect(seen).not.toContain(name);
    expect(seen).toContain("HOME");
    expect(seen).toContain("AWAY");
    if (given) expect(seen).toContain("QUBIX");
    expect(stamped).toBe(0);
  }
});

test("every other ground still shows the clubs that play there", () => {
  const seen = dress(false, brands);
  expect(seen).toContain("RIVERTON CITY");
  expect(seen).toContain("KESTREL");
  expect(seen).toContain("QUBIX");
  expect(stamped).toBeGreaterThan(0);
  expect(dress(false, undefined)).toContain("THE MEADOW");
});
