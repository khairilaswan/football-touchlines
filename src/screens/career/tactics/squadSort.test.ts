import test from "node:test";
import assert from "node:assert/strict";
import { nextSortState, positionRank, sortReserveRows, sortTacticsGroup, type SortableSquadItem } from "./squadSort";
import type { SquadRow } from "../../../types";

test("nextSortState cycles inactive -> default -> opposite -> reset", () => {
  const s1 = nextSortState(null, "ability");
  assert.deepEqual(s1, { key: "ability", dir: "desc" });
  const s2 = nextSortState(s1, "ability");
  assert.deepEqual(s2, { key: "ability", dir: "asc" });
  const s3 = nextSortState(s2, "ability");
  assert.equal(s3, null);

  // Switching columns starts with that column's default direction
  const s4 = nextSortState(s1, "player");
  assert.deepEqual(s4, { key: "player", dir: "asc" });
});

test("positionRank orders outfield attackers through defenders to GK", () => {
  assert.ok(positionRank("ST") < positionRank("LW"));
  assert.ok(positionRank("CM") < positionRank("CB"));
  assert.ok(positionRank("RB") < positionRank("GK"));
  assert.equal(positionRank(null), 99);
});

test("sortTacticsGroup sorts independently by all columns and pins empty slots to the bottom", () => {
  const items: SortableSquadItem<string>[] = [
    {
      item: "slot-gk",
      naturalOrder: 0,
      hasPlayer: true,
      slotRank: 9,
      slotLabel: "GK",
      ability: 84,
      playerName: "Emiliano Martinez",
      position: "GK",
      condition: 0.92,
      freshness: "jaded",
    },
    {
      item: "slot-empty",
      naturalOrder: 1,
      hasPlayer: false,
      slotRank: 5,
      slotLabel: "DM",
      ability: -1,
      playerName: "",
      position: null,
      condition: -1,
      freshness: null,
    },
    {
      item: "slot-st",
      naturalOrder: 2,
      hasPlayer: true,
      slotRank: 0,
      slotLabel: "ST",
      ability: 88,
      playerName: "Cole Palmer",
      position: "ST",
      condition: 0.78,
      freshness: "fresh",
    },
    {
      item: "slot-cb",
      naturalOrder: 3,
      hasPlayer: true,
      slotRank: 7,
      slotLabel: "CB",
      ability: 81,
      playerName: "Levi Colwill",
      position: "CB",
      condition: 0.96,
      freshness: "tiring",
    },
  ];

  // Natural order when sort is null
  assert.deepEqual(sortTacticsGroup(items, null), ["slot-gk", "slot-empty", "slot-st", "slot-cb"]);

  // Ability descending pins empty slot last
  assert.deepEqual(sortTacticsGroup(items, { key: "ability", dir: "desc" }), [
    "slot-st",
    "slot-gk",
    "slot-cb",
    "slot-empty",
  ]);

  // Ability ascending still pins empty slot last
  assert.deepEqual(sortTacticsGroup(items, { key: "ability", dir: "asc" }), [
    "slot-cb",
    "slot-gk",
    "slot-st",
    "slot-empty",
  ]);

  // Player name ascending
  assert.deepEqual(sortTacticsGroup(items, { key: "player", dir: "asc" }), [
    "slot-st",
    "slot-gk",
    "slot-cb",
    "slot-empty",
  ]);

  // Condition descending
  assert.deepEqual(sortTacticsGroup(items, { key: "con", dir: "desc" }), [
    "slot-cb",
    "slot-gk",
    "slot-st",
    "slot-empty",
  ]);

  // Sharpness (freshness) descending: fresh -> tiring -> jaded -> empty
  assert.deepEqual(sortTacticsGroup(items, { key: "shp", dir: "desc" }), [
    "slot-st",
    "slot-cb",
    "slot-gk",
    "slot-empty",
  ]);

  // Position ascending (ST -> CB -> GK -> empty)
  assert.deepEqual(sortTacticsGroup(items, { key: "position", dir: "asc" }), [
    "slot-st",
    "slot-cb",
    "slot-gk",
    "slot-empty",
  ]);

  // POS/ROLE ascending keeps slot order including empty DM slot
  assert.deepEqual(sortTacticsGroup(items, { key: "pos_role", dir: "asc" }), [
    "slot-st",
    "slot-empty",
    "slot-cb",
    "slot-gk",
  ]);
});

test("sortReserveRows sorts reserve SquadRow arrays independently", () => {
  const reserves = [
    { id: 1, name: "Pedro Neto", position: "RW", ability: 82, condition: 0.9, freshness: "jaded" },
    { id: 2, name: "Jorrel Hato", position: "CB", ability: 79, condition: 0.98, freshness: "tiring" },
    { id: 3, name: "Joao Pedro", position: "ST", ability: 84, condition: 0.82, freshness: "fresh" },
  ] as unknown as SquadRow[];

  assert.deepEqual(
    sortReserveRows(reserves, { key: "ability", dir: "desc" }).map((p) => p.id),
    [3, 1, 2],
  );
  assert.deepEqual(
    sortReserveRows(reserves, { key: "con", dir: "desc" }).map((p) => p.id),
    [2, 1, 3],
  );
});
