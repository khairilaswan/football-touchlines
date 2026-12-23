import test from "node:test";
import assert from "node:assert/strict";
import { styleOf } from "./dutyLabels";

test("locked board duties never display 'Asks you first'", () => {
  assert.deepEqual(
    styleOf({
      holder: { kind: "board" },
      kind: "decide",
      editable: false,
      seat: "owner",
      mode: "ask",
    }),
    ["Board handles it", "is-locked"],
  );

  // Even a locked setting duty owned by the board shows muted locked badge
  assert.deepEqual(
    styleOf({
      holder: { kind: "board" },
      kind: "setting",
      editable: false,
      seat: "owner",
      mode: "ask",
    }),
    ["Board handles it", "is-locked"],
  );
});

test("locked duties held by DoF or Manager show accurate seat labels", () => {
  assert.deepEqual(
    styleOf({
      holder: { kind: "staff", id: "s-1" as never },
      kind: "decide",
      editable: false,
      seat: "director",
      mode: "ask",
    }),
    ["DoF handles it", "is-locked"],
  );

  assert.deepEqual(
    styleOf({
      holder: { kind: "staff", id: "s-2" as never },
      kind: "decide",
      editable: false,
      seat: "manager",
      mode: "ask",
    }),
    ["Manager handles it", "is-locked"],
  );
});

test("report duties still show 'Reports to you' even when locked to the board", () => {
  assert.deepEqual(
    styleOf({
      holder: { kind: "board" },
      kind: "report",
      editable: false,
      seat: "owner",
      mode: "ask",
    }),
    ["Reports to you", "is-tell"],
  );
});

test("editable duties preserve their delegation mode pills and 'You'", () => {
  assert.deepEqual(
    styleOf({ holder: { kind: "me" }, kind: "decide", editable: true, seat: "manager", mode: "ask" }),
    ["You", "is-mine"],
  );
  assert.deepEqual(
    styleOf({ holder: { kind: "staff", id: "s-3" as never }, kind: "decide", editable: true, seat: "manager", mode: "ask" }),
    ["Asks you first", "is-ask"],
  );
  assert.deepEqual(
    styleOf({ holder: { kind: "staff", id: "s-3" as never }, kind: "decide", editable: true, seat: "manager", mode: "tell" }),
    ["Does it, tells you", "is-tell"],
  );
  assert.deepEqual(
    styleOf({ holder: { kind: "staff", id: "s-3" as never }, kind: "decide", editable: true, seat: "manager", mode: "suggest" }),
    ["Suggests only", "is-suggest"],
  );
  assert.deepEqual(
    styleOf({ holder: { kind: "staff", id: "s-3" as never }, kind: "decide", editable: true, seat: "manager", mode: "quiet" }),
    ["Does it quietly", "is-quiet"],
  );
  assert.deepEqual(
    styleOf({ holder: { kind: "staff", id: "s-3" as never }, kind: "live", editable: true, seat: "manager", mode: "tell" }),
    ["Runs it in matches", "is-live"],
  );
  assert.deepEqual(
    styleOf({ holder: { kind: "staff", id: "s-3" as never }, kind: "setting", editable: true, seat: "manager", mode: "tell" }),
    ["Handles it", "is-tell"],
  );
});
