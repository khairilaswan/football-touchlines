import test from "node:test";
import assert from "node:assert/strict";
import type { Tactic } from "../../../types";
import {
  EMPTY_TACTICS_HISTORY,
  peekRedoLabel,
  peekUndoLabel,
  popTacticsRedo,
  popTacticsUndo,
  pushTacticsHistory,
} from "./tacticsHistory";

function makeTactic(formation: string, mentality = 50): Tactic {
  return {
    formation,
    oop_formation: null,
    shape: [],
    oop_shape: [],
    auto_select: false,
    lineup: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    bench: [12, 13, 14],
    plans: [],
    style: null,
    instructions: {
      mentality,
      directness: 50,
      tempo: 50,
      pressing: 50,
      line: 50,
      width: 50,
      offside_trap: false,
      counter_press: false,
      counter_attack: false,
      play_out_from_back: false,
      waste_time: false,
      advanced: {
        pass_into_space: false,
        work_into_box: false,
        low_crosses: false,
        early_crosses: false,
        shoot_on_sight: false,
        dribble_more: false,
        dribble_less: false,
        be_expressive: false,
        be_disciplined: false,
        focus_left: false,
        focus_middle: false,
        focus_right: false,
        overlap_left: false,
        overlap_right: false,
        underlap_left: false,
        underlap_right: false,
        gk_short: false,
        gk_long: false,
        gk_fast: false,
        gk_slow: false,
        hold_shape: false,
        regroup: false,
        prevent_short_gk: false,
        tight_marking: false,
        stay_on_feet: false,
        get_stuck_in: false,
        trap_outside: false,
        trap_inside: false,
        partnerships: [],
      },
    },
    set_pieces: { routines: [], takers: {} },
    opposition: [],
    match_plan: { rules: [], subs: [] },
  } as unknown as Tactic;
}

test("push, undo, and redo restore exact tactics snapshots and labels", () => {
  const t0 = makeTactic("4-2-3-1", 60);
  const t1 = makeTactic("4-3-3", 60);
  const t2 = makeTactic("4-3-3", 80);

  let h = pushTacticsHistory(EMPTY_TACTICS_HISTORY, t0, t1, "Change formation to 4-3-3");
  h = pushTacticsHistory(h, t1, t2, "Change mentality");

  assert.equal(h.past.length, 2);
  assert.equal(peekUndoLabel(h), "Change mentality");
  assert.equal(peekRedoLabel(h), null);

  const u1 = popTacticsUndo(h, t2);
  assert.ok(u1);
  assert.equal(u1.nextTactic.instructions.mentality, 60);
  assert.equal(u1.nextTactic.formation, "4-3-3");
  assert.equal(peekRedoLabel(u1.state), "Change mentality");

  const u2 = popTacticsUndo(u1.state, u1.nextTactic);
  assert.ok(u2);
  assert.equal(u2.nextTactic.formation, "4-2-3-1");
  assert.equal(u2.state.past.length, 0);
  assert.equal(u2.state.future.length, 2);

  const r1 = popTacticsRedo(u2.state, u2.nextTactic);
  assert.ok(r1);
  assert.equal(r1.nextTactic.formation, "4-3-3");
  assert.equal(r1.nextTactic.instructions.mentality, 60);
});

test("no-op commit does not pollute history and new edit clears redo stack", () => {
  const t0 = makeTactic("4-2-3-1", 60);
  const t1 = makeTactic("4-3-3", 60);
  const t2 = makeTactic("3-5-2", 70);

  const noop = pushTacticsHistory(EMPTY_TACTICS_HISTORY, t0, makeTactic("4-2-3-1", 60), "No-op");
  assert.equal(noop.past.length, 0);

  const h1 = pushTacticsHistory(EMPTY_TACTICS_HISTORY, t0, t1, "Change formation");
  const undone = popTacticsUndo(h1, t1);
  assert.ok(undone);
  assert.equal(undone.state.future.length, 1);

  const branched = pushTacticsHistory(undone.state, t0, t2, "Switch to 3-5-2");
  assert.equal(branched.future.length, 0);
  assert.equal(branched.past.length, 1);
  assert.equal(peekUndoLabel(branched), "Switch to 3-5-2");
});

test("history respects max entry cap", () => {
  let h = EMPTY_TACTICS_HISTORY;
  let cur = makeTactic("4-2-3-1", 10);
  for (let i = 1; i <= 10; i++) {
    const next = makeTactic("4-2-3-1", 10 + i);
    h = pushTacticsHistory(h, cur, next, `Step ${i}`, 5);
    cur = next;
  }
  assert.equal(h.past.length, 5);
  assert.equal(h.past[0].label, "Step 6");
  assert.equal(h.past[4].label, "Step 10");
});
