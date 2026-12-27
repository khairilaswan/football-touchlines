import assert from "node:assert/strict";
import test from "node:test";
import { BOOTS, DESIGN, kitChoice, PLAIN, SOCKS, type KitChoice } from "./kitChoices";
import type { MatchPlayer, Position } from "../../../../types";

const player = (natural_position: Position, flair = 50) => ({ natural_position, attributes: { flair } }) as unknown as MatchPlayer;
const squad = (position: Position, flair?: number, n = 3000) => Array.from({ length: n }, (_, i) => kitChoice(i + 1, player(position, flair)));
const share = (choices: KitChoice[], of: (c: KitChoice) => boolean) => choices.filter(of).length / choices.length;

test("a player wears the kit the same way in every match", () => {
  for (const id of [1, 77, 4096, 987654]) assert.deepEqual(kitChoice(id, player("CM")), kitChoice(id, player("CM")));
  assert.doesNotThrow(() => kitChoice(12));
  assert.doesNotThrow(() => kitChoice(12, { natural_position: "ST", attributes: {} }));
});

test("most players keep to the usual kit, and a few stand out", () => {
  const all = squad("CM");
  const usual = share(all, (c) => c.socks === SOCKS.regular);
  assert.ok(usual > 0.68 && usual < 0.84, `${usual} wear normal socks`);
  for (const socks of [SOCKS.high, SOCKS.low]) assert.ok(share(all, (c) => c.socks === socks) > 0.08);
  for (const garment of ["shirt", "shorts"] as const) {
    assert.ok(all.every((c) => c[garment] >= -0.8 && c[garment] <= 1));
    const middle = share(all, (c) => Math.abs(c[garment]) <= 0.2);
    assert.ok(middle > 0.4 && middle < 0.65, `${middle} wear the usual ${garment}`);
    assert.ok(share(all, (c) => c[garment] > 0.45) > 0.18);
  }
  for (const design of Object.values(DESIGN)) assert.ok(Math.abs(share(all, (c) => c.design === design) - 0.25) < 0.05);
  assert.ok(new Set(all.map((c) => c.colours.join())).size >= 12);
});

test("teammates with running ids don't come out alike", () => {
  const all = squad("CM");
  const twins = all.filter((c, i) => i && c.design === all[i - 1].design && c.colours === all[i - 1].colours).length / all.length;
  assert.ok(twins < 0.05, `${twins} share their neighbour's boots`);
});

test("wingers with flair push their socks down more often, and keepers never do", () => {
  const low = (c: KitChoice) => c.socks === SOCKS.low;
  assert.ok(share(squad("LW", 90), low) > 2 * share(squad("CB", 40), low));
  assert.equal(share(squad("GK", 90), low), 0);
});

test("laces and collars go with the design, and officials wear plain black boots", () => {
  for (const c of squad("ST")) {
    assert.equal(c.boots === BOOTS.laceless, c.design === DESIGN.hairlines);
    assert.equal(c.boots === BOOTS.collared, c.design === DESIGN.blocks);
  }
  assert.deepEqual([PLAIN.shirt, PLAIN.shorts, PLAIN.socks, PLAIN.boots, PLAIN.design], [0, 0, 0, 0, 0]);
});
