import { expect, test } from "bun:test";
import { listenerKey, suggestions } from "./listeners";

test("substitutes keep their conversation but staff and officials get separate threads", () => {
  const player = listenerKey({ kind: "player", id: 7 });
  expect(listenerKey({ kind: "sub", id: 7 })).toBe(player);
  expect(listenerKey({ kind: "staff", id: 7 })).not.toBe(player);
  expect(listenerKey({ kind: "player", id: 8 })).not.toBe(player);
  expect(listenerKey({ kind: "referee" })).not.toBe(listenerKey({ kind: "fourth_official" }));
  expect(suggestions.staff).not.toContain("Go warm up");
  expect(suggestions.sub).toContain("Go warm up");
});
