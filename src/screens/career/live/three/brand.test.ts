import { afterAll, beforeAll, beforeEach, expect, test } from "bun:test";
import type { TeamSheet } from "../../../../types";
import type { Outfit } from "./athleteSurface";
import { CHEST, FRONT, lines, paintAdvert, paintFront, perimeter, places, readable, shirtFronts, SLEEVE, stamp, type Mark, type Picture, type TeamBrand } from "./brand";
import { teamOutfits } from "./players";

// A canvas that notes what is drawn. A picture is one flat colour.
const { document, Path2D } = globalThis;
type Call = { name: string; args: unknown[]; fill: unknown };
let calls: Call[] = [];
const flat = (rgb: number[], width = 200, height = 100) => ({ width, height, rgb }) as unknown as Picture;
beforeAll(() => {
  Object.assign(globalThis, {
    Path2D: class {},
    document: {
      createElement: () => {
        let seen: number[] = [];
        const own: Record<string, unknown> = {
          drawImage: (picture: { rgb?: number[] }, ...args: unknown[]) => {
            seen = picture.rgb ?? seen;
            calls.push({ name: "drawImage", args: [picture, ...args], fill: own.fillStyle });
          },
          getImageData: (_x: number, _y: number, w: number, h: number) => ({
            data: Uint8ClampedArray.from({ length: w * h * 4 }, (_, i) => (i % 4 === 3 ? 255 : seen[i % 4])),
          }),
          measureText: (text: string) => ({ width: text.length * parseFloat(/([\d.]+)px/.exec(String(own.font))![1]) * 0.62 }),
        };
        const pen = new Proxy(own, {
          get: (t, k: string) => t[k] ?? ((...args: unknown[]) => void calls.push({ name: k, args, fill: t.fillStyle })),
        });
        return { width: 0, height: 0, getContext: () => pen };
      },
    },
  });
});
afterAll(() => {
  Object.assign(globalThis, { document, Path2D });
});
beforeEach(() => {
  calls = [];
});
const pen = () => globalThis.document.createElement("canvas").getContext("2d")!;
const mark = (name: string, picture?: Picture): Mark => ({ name, colours: ["#123456", "#ffffff"], picture });
const brand = (n: string): TeamBrand => ({
  maker: mark("Maker " + n),
  shirt: mark("Shirt " + n),
  sleeve: mark("Sleeve " + n),
  training: mark("Training " + n),
  partner: mark("Partner " + n),
});
const red: Outfit = {
  shirt: "#c8102e", trim: "#ffffff", pattern: "plain", shorts: "#ffffff", socks: "#c8102e", crest: 3, keeper: false, official: false,
};
const texts = () => calls.filter((c) => c.name === "fillText").map((c) => String(c.args[0]));

test("a shirt carries its maker, sponsor and sleeve badge where the studio puts them", () => {
  paintFront(pen(), 1024, brand("A"), red);
  const at = Object.fromEntries(calls.filter((c) => c.name === "fillText").map((c) => [c.args[0], c.args.slice(1)])) as Record<string, number[]>;
  expect(Object.keys(at)).toEqual(["MAKER A", "SHIRT A", "SLEEVE A"]);
  // The maker faces the crest across the chest, and the sponsor lies below both.
  expect(at["MAKER A"][0]).toBeLessThan(512);
  expect(at["SHIRT A"][0]).toBe(512);
  expect(at["SHIRT A"][1]).toBeGreaterThan(at["MAKER A"][1]);
  // The badge has the strip below the chest for itself.
  const chest = (1024 * CHEST.height) / CHEST.width;
  expect(at["SHIRT A"][1]).toBeLessThan(chest);
  expect(at["SLEEVE A"][1]).toBeGreaterThan(chest);
  expect(CHEST.height + SLEEVE.height).toBeCloseTo(FRONT.height);
});

test("training tops carry the training sponsor and no sleeve badge", () => {
  paintFront(pen(), 512, brand("A"), { ...red, tracksuit: true }, true);
  expect(texts()).toEqual(["MAKER A", "TRAINING A"]);
});

test("stripes and hoops get a plain panel in the shirt colour behind the lettering", () => {
  paintFront(pen(), 512, brand("A"), { ...red, pattern: "stripes" });
  expect(calls.filter((c) => c.name === "roundRect")).toHaveLength(2);
  expect(calls.find((c) => c.name === "roundRect")!.fill).toBe(red.shirt);
  calls = [];
  paintFront(pen(), 512, brand("A"), red);
  expect(calls.some((c) => c.name === "roundRect")).toBe(false);
});

test("every place and size of the sponsor stays on the chest and off the crest", () => {
  for (const crestPlace of ["left", "centre"] as const)
    for (const sponsorPlace of ["high", "middle", "low"] as const)
      for (const sponsorSize of ["small", "regular", "large"] as const) {
        const { crest, sponsor } = places({ crestPlace, sponsorPlace, sponsorSize });
        expect(sponsor.y - sponsor.height / 2).toBeGreaterThanOrEqual(CHEST.bottom);
        expect(sponsor.y + sponsor.height / 2).toBeLessThanOrEqual(crest.y - 0.038);
        expect(crest.y + 0.039).toBeLessThanOrEqual(CHEST.bottom + CHEST.height);
        expect(sponsor.width).toBeLessThanOrEqual(CHEST.width);
      }
});

test("a sponsor can have one colour for all its letters", () => {
  paintFront(pen(), 512, brand("A"), { ...red, details: { sponsor_colour: "#ffe100" } });
  expect(calls.find((c) => c.args[0] === "SHIRT A" && c.name === "fillText")!.fill).toBe("#ffe100");
});

test("a logo that would melt into the shirt gets an outline", () => {
  stamp(pen(), flat([200, 20, 50]), 50, 50, 80, 40, ["#c8102e"]);
  const outlined = calls.filter((c) => c.name === "drawImage").length;
  calls = [];
  stamp(pen(), flat([10, 30, 90]), 50, 50, 80, 40, ["#c8102e"]);
  expect(outlined - calls.filter((c) => c.name === "drawImage").length).toBeGreaterThan(8);
});

test("lettering always reads on its backdrop", () => {
  expect(readable("#ffffff", "#c8102e")).toBe("#ffffff");
  expect(readable("#f5f0e0", "#ffffff")).toBe("#111824");
  expect(readable(undefined, "#101010")).toBe("#faf9f2");
});

test("long names break into two even lines", () => {
  expect(lines("Qubix")).toEqual(["QUBIX"]);
  expect(lines("Northgate Building Society")).toEqual(["NORTHGATE", "BUILDING SOCIETY"]);
  expect(lines("Moss & Sons Solicitors")).toEqual(["MOSS & SONS", "SOLICITORS"]);
});

test("players in the same kit share one picture", () => {
  const sheet = (kit_primary: string) => ({ kit_primary, kit_secondary: "#ffffff" }) as TeamSheet;
  const [home, away] = teamOutfits(sheet("#c8102e"), sheet("#1b3d8f"));
  const fronts = shirtFronts([brand("A"), brand("B")], 2);
  expect(fronts.of(0, home.outfield)).toBe(fronts.of(0, { ...home.outfield }));
  expect(new Set([fronts.of(0, home.outfield), fronts.of(0, home.keeper), fronts.of(1, away.outfield), fronts.of(0, home.outfield, true)]).size).toBe(4);
  fronts.dispose();
});

test("the boards show the home club and its sponsors, and both clubs' on neutral ground", () => {
  const club = (name: string) => ({ name, kit_primary: "#c8102e", kit_secondary: "#ffffff" });
  const both: [TeamBrand, TeamBrand] = [brand("A"), { ...brand("B"), partner: mark("Partner A") }];
  const names = (neutral: boolean) => perimeter([club("Home"), club("Away")], both, neutral).map((m) => m.name);
  expect(names(false)).toEqual(["Shirt A", "Home", "Maker A", "Partner A", "Sleeve A", "Training A"]);
  expect(names(true)).toEqual(["Shirt A", "Home", "Shirt B", "Maker A", "Maker B", "Partner A", "Away"]);
  // One sponsor would fill the whole pitch side, and old replays have none.
  expect(perimeter([club("Home"), club("Away")], [{ shirt: mark("Alone") }, {}])).toEqual([]);
  expect(perimeter([club("Home"), club("Away")], undefined)).toEqual([]);
});

test("a board repeats its advertiser, and a wide logo needs no name beside it", () => {
  paintAdvert(pen(), 1280, 96, mark("Qubix", flat([200, 20, 50], 100, 100)), false);
  expect(texts()).toEqual(["QUBIX", "QUBIX"]);
  calls = [];
  paintAdvert(pen(), 1280, 96, mark("Kestrel", flat([200, 20, 50], 300, 100)), false);
  expect(texts()).toEqual([]);
  // A logo in the brand's own colour moves to white.
  calls = [];
  paintAdvert(pen(), 1280, 96, mark("Qubix", flat([0x12, 0x34, 0x56], 100, 100)), false);
  expect(calls.find((c) => c.name === "fillRect")!.fill).toBe("#ffffff");
});
