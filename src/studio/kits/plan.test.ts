import { describe, expect, test } from "bun:test";
import { KIT_PATTERNS, type KitPattern } from "../../components/kitDesign";
import { begin, change, copyDesign, detail, madeUp, opened, PATTERNS, redo, shuffled, styled, undo, unsaved, warnings, wearers, type KitFull, type KitSet } from "./plan";

const kit = (primary: string, secondary: string, pattern: KitPattern = "plain", details: KitFull["details"] = {}): KitFull => ({ primary, secondary, pattern, shorts: secondary, socks: primary, details, designed: true });
const set = (own: Partial<KitSet> = {}): KitSet => ({ home: kit("#c8102e", "#ffffff"), away: kit("#ffffff", "#1b2b55"), third: kit("#1b263b", "#f1c40f"), keeper: kit("#f1c40f", "#111111"), ...own });
const kinds = (s: KitSet, which: keyof KitSet = "home") => warnings(s, which).map((w) => w.kind);

describe("the parts of a kit", () => {
  test("every pattern can be picked, and contrast sleeves are sleeves now", () => {
    expect(PATTERNS.map(([p]) => p).sort()).toEqual(KIT_PATTERNS.filter((p) => p !== "contrast_sleeves").sort());
    expect(opened(kit("#c8102e", "#ffffff", "contrast_sleeves"))).toMatchObject({ pattern: "plain", details: { sleeves: "trim" } });
    expect(opened(kit("#c8102e", "#ffffff", "contrast_sleeves", { pattern_colour: "#000000" })).details).toEqual({ sleeves: "#000000" });
  });
  test("what is as usual is not written down", () => {
    const polo = detail(kit("#c8102e", "#ffffff"), "collar", "polo");
    expect(polo.details).toEqual({ collar: "polo" });
    expect(detail(polo, "collar", "crew").details).toEqual({});
  });
  test("a second colour that would be lost gives way", () => {
    // White shorts with a white detail colour.
    expect(styled(kit("#c8102e", "#ffffff"), "shorts", "hem").details).toEqual({ shorts_style: "hem", shorts_trim: "main" });
    expect(styled(kit("#ffffff", "#ffffff"), "shorts", "hem").details?.shorts_trim).toBe("#111824");
  });
  test("a copied design keeps the colours of the kit it goes to", () => {
    const to = copyDesign(kit("#c8102e", "#ffffff", "sash", { collar: "polo" }), { ...kit("#1b263b", "#f1c40f"), designed: false });
    expect(to).toMatchObject({ primary: "#1b263b", pattern: "sash", details: { collar: "polo" }, designed: true });
  });
  test("a club without players still has somebody in each kit", () => {
    const men = wearers({ players: [], keeper: null });
    expect(men.keeper.player.natural_position).toBe("GK");
    expect(new Set(Object.values(men).map((m) => m.player.id)).size).toBe(4);
  });
});

describe("the checks", () => {
  test("nothing is wrong with four different kits", () => {
    for (const which of ["home", "away", "third", "keeper"] as const) expect(kinds(set(), which)).toEqual([]);
  });
  test("two shirts of nearly one colour", () => {
    const s = set({ away: kit("#d01530", "#ffffff") });
    expect(kinds(s)).toEqual(["clash"]);
    expect(warnings(s, "home")[0].text).toContain("away");
    expect(kinds(set({ keeper: kit("#c8102e", "#ffffff") }))).toEqual(["keeper"]);
    expect(kinds(set({ keeper: kit("#c8102e", "#ffffff") }), "keeper")).toEqual(["keeper"]);
  });
  test("a kit that the game makes up fits the others by itself", () => {
    const like = { ...kit("#c8102e", "#ffffff"), designed: false },
      s = set({ third: like, keeper: like });
    for (const which of ["home", "third", "keeper"] as const) expect(kinds(s, which)).toEqual([]);
    const fresh = set({ home: kit("#000000", "#ffffff") });
    expect(madeUp({ ...s, keeper: kit("#7c3aed", "#ffffff") }, fresh)).toEqual({ ...s, third: fresh.third, keeper: kit("#7c3aed", "#ffffff") });
  });
  test("a shirt as green as the pitch", () => {
    expect(kinds(set({ home: kit("#3f8f3f", "#ffffff") }))).toContain("grass");
  });
  test("a number that can't be read, and its fix", () => {
    const s = set({ home: kit("#c8102e", "#ffffff", "plain", { number_colour: "#d01530", number_edge: "none" }) }),
      [wrong] = warnings(s, "home");
    expect(wrong.kind).toBe("number");
    expect(kinds({ ...s, home: wrong.fix!.kit })).toEqual([]);
  });
  test("every pattern in every usual pair of colours has a readable number", () => {
    const pairs = [["#c8102e", "#ffffff"], ["#ffffff", "#000000"], ["#1b2b55", "#7fb2e5"], ["#f1c40f", "#0b6b3a"], ["#000000", "#c8102e"], ["#6a1b2d", "#9bd3f0"]];
    for (const [a, b] of pairs) for (const p of KIT_PATTERNS) expect([p, a, b, kinds(set({ home: kit(a, b, p) })).includes("number")]).toEqual([p, a, b, false]);
  });
  test("a pattern in the colour of the shirt", () => {
    const s = set({ home: kit("#c8102e", "#ffffff", "hoops", { pattern_colour: "main" }) }),
      wrong = warnings(s, "home").find((w) => w.kind === "pattern")!;
    expect(kinds({ ...s, home: wrong.fix!.kit })).toEqual([]);
  });
});

describe("new ideas", () => {
  test("keep the colours and the sponsor, and can be read", () => {
    let seed = 7;
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    let now = kit("#c8102e", "#ffffff", "plain", { sponsor_place: "high", crest_place: "centre" });
    const seen = new Set<string>();
    for (let i = 0; i < 300; i++) {
      const next = shuffled(now, random);
      expect(next).toMatchObject({ primary: "#c8102e", secondary: "#ffffff", shorts: "#ffffff", details: { sponsor_place: "high", crest_place: "centre" } });
      expect(kinds(set({ home: next }))).toEqual([]);
      seen.add(next.pattern);
      now = next;
    }
    expect(seen.size).toBe(PATTERNS.length);
  });
});

describe("the way back", () => {
  const red = set(),
    blue = set({ home: kit("#1d4ed8", "#ffffff") }),
    navy = set({ home: kit("#1b2b55", "#ffffff") });
  test("undo and redo", () => {
    const h = change(change(begin(red), blue, "home primary", 0), navy, "home secondary", 10);
    expect(undo(h).now).toBe(blue);
    expect(undo(undo(h)).now).toBe(red);
    expect(undo(undo(undo(h))).now).toBe(red);
    expect(redo(undo(h)).now).toBe(navy);
    expect(change(undo(h), red, "home socks", 20).next).toEqual([]);
  });
  test("a colour that is being dragged is one change", () => {
    const h = change(change(begin(red), blue, "home primary", 0), navy, "home primary", 300);
    expect(undo(h).now).toBe(red);
    expect(undo(change(h, blue, "home primary", 5000)).now).toBe(navy);
  });
  test("after undo, the same colour is a change of its own", () => {
    const h = undo(change(change(begin(red), blue, "home socks", 0), navy, "home primary", 10));
    expect(undo(change(h, red, "home primary", 50)).now).toBe(blue);
  });
  test("what is saved", () => {
    expect(unsaved(red, blue)).toBe(true);
    expect(unsaved(red, structuredClone(red))).toBe(false);
  });
});
