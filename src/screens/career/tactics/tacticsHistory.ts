import type { Tactic } from "../../../types";

export const MAX_TACTICS_HISTORY = 40;

export interface TacticsHistoryEntry {
  tactic: Tactic;
  label: string;
}

export interface TacticsHistoryState {
  past: TacticsHistoryEntry[];
  future: TacticsHistoryEntry[];
}

export const EMPTY_TACTICS_HISTORY: TacticsHistoryState = {
  past: [],
  future: [],
};

function cloneTactic(tactic: Tactic): Tactic {
  return JSON.parse(JSON.stringify(tactic)) as Tactic;
}

export function tacticsEqual(a: Tactic, b: Tactic): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/**
 * Record `prevTactic` onto the undo stack before applying `nextTactic`.
 * No-op edits are ignored; any real edit clears the redo stack.
 */
export function pushTacticsHistory(
  state: TacticsHistoryState,
  prevTactic: Tactic,
  nextTactic: Tactic,
  label: string,
  maxEntries: number = MAX_TACTICS_HISTORY,
): TacticsHistoryState {
  if (tacticsEqual(prevTactic, nextTactic)) return state;
  const entry: TacticsHistoryEntry = {
    tactic: cloneTactic(prevTactic),
    label,
  };
  const nextPast = [...state.past, entry];
  const trimmedPast =
    nextPast.length > maxEntries ? nextPast.slice(nextPast.length - maxEntries) : nextPast;
  return {
    past: trimmedPast,
    future: [],
  };
}

/**
 * Pop the most recent undo snapshot and push `currentTactic` onto the redo stack.
 */
export function popTacticsUndo(
  state: TacticsHistoryState,
  currentTactic: Tactic,
  maxEntries: number = MAX_TACTICS_HISTORY,
): { nextTactic: Tactic; label: string; state: TacticsHistoryState } | null {
  if (state.past.length === 0) return null;
  const target = state.past[state.past.length - 1];
  const nextPast = state.past.slice(0, -1);
  const nextFuture = [
    ...state.future,
    { tactic: cloneTactic(currentTactic), label: target.label },
  ];
  const trimmedFuture =
    nextFuture.length > maxEntries
      ? nextFuture.slice(nextFuture.length - maxEntries)
      : nextFuture;
  return {
    nextTactic: cloneTactic(target.tactic),
    label: target.label,
    state: {
      past: nextPast,
      future: trimmedFuture,
    },
  };
}

/**
 * Pop the most recent redo snapshot and push `currentTactic` back onto the undo stack.
 */
export function popTacticsRedo(
  state: TacticsHistoryState,
  currentTactic: Tactic,
  maxEntries: number = MAX_TACTICS_HISTORY,
): { nextTactic: Tactic; label: string; state: TacticsHistoryState } | null {
  if (state.future.length === 0) return null;
  const target = state.future[state.future.length - 1];
  const nextFuture = state.future.slice(0, -1);
  const nextPast = [
    ...state.past,
    { tactic: cloneTactic(currentTactic), label: target.label },
  ];
  const trimmedPast =
    nextPast.length > maxEntries ? nextPast.slice(nextPast.length - maxEntries) : nextPast;
  return {
    nextTactic: cloneTactic(target.tactic),
    label: target.label,
    state: {
      past: trimmedPast,
      future: nextFuture,
    },
  };
}

export function peekUndoLabel(state: TacticsHistoryState): string | null {
  return state.past.length > 0 ? state.past[state.past.length - 1].label : null;
}

export function peekRedoLabel(state: TacticsHistoryState): string | null {
  return state.future.length > 0 ? state.future[state.future.length - 1].label : null;
}
