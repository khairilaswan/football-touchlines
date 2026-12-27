import type { AgendaView } from "./types";

export interface StepNoteMeta {
  /** Diary entry id linked to this toast, if any (e.g. press conference or meeting). */
  entryId: number | null;
  /** Conversation id opened for this event, if any. */
  convId: number | null;
  /** ISO date (YYYY-MM-DD) when this notice was emitted. */
  date: string | null;
  /** True when this toast announces a scheduled/waiting event rather than a generic status note. */
  isEventNotice: boolean;
}

export function createStepNoteMeta(opts?: Partial<StepNoteMeta>): StepNoteMeta {
  return {
    entryId: opts?.entryId ?? null,
    convId: opts?.convId ?? null,
    date: opts?.date ?? null,
    isEventNotice: opts?.isEventNotice ?? false,
  };
}

/**
 * Returns true when an event-linked bottom-right toast should be automatically dismissed
 * because its event has finished, been cancelled/missed, moved off today's schedule, or the day rolled over.
 */
export function shouldClearStepNoteForAgenda(
  meta: StepNoteMeta | null,
  view: Pick<AgendaView, "now" | "today" | "recent" | "ongoing"> | null,
): boolean {
  if (!meta || !view) return false;
  if (!meta.isEventNotice && meta.entryId === null && meta.convId === null) return false;

  // Day rolled over: any prior day's event notice is stale.
  if (meta.date && view.now.date && meta.date !== view.now.date) {
    return true;
  }

  // If tied to a specific diary entry, check its live lifecycle state.
  if (meta.entryId !== null) {
    if (view.ongoing && view.ongoing.entry === meta.entryId) {
      return false;
    }

    const todayMatch = view.today.find((e) => e.id === meta.entryId);
    if (todayMatch) {
      return todayMatch.status !== "planned";
    }

    const recentMatch = view.recent.find((e) => e.id === meta.entryId);
    if (recentMatch) {
      return true;
    }

    // Entry is no longer in today's list or ongoing -> it's over.
    if (meta.isEventNotice) {
      return true;
    }
  }

  // If tied to a conversation id without an entryId, dismiss if that entry is finished.
  if (meta.convId !== null) {
    if (view.ongoing && view.ongoing.conv === meta.convId) {
      return false;
    }
    const convMatch =
      view.today.find((e) => e.conv === meta.convId) ??
      view.recent.find((e) => e.conv === meta.convId);
    if (convMatch && convMatch.status !== "planned") {
      return true;
    }
  }

  return false;
}

/**
 * Returns true when closing a conversation modal should dismiss the current bottom-right toast.
 */
export function shouldClearStepNoteOnConversationClose(
  meta: StepNoteMeta | null,
  closedConvId: number,
  changed: boolean,
): boolean {
  if (!meta) return false;
  if (meta.convId !== null && meta.convId === closedConvId) return true;
  if (changed && meta.isEventNotice) return true;
  return false;
}

/**
 * Returns true when the player directly opens, hands over, skips, or cancels an entry
 * that currently owns the bottom-right "waiting" toast.
 */
export function shouldClearStepNoteForEntryAction(
  meta: StepNoteMeta | null,
  entryId: number,
): boolean {
  if (!meta) return false;
  return meta.entryId !== null && meta.entryId === entryId;
}

/**
 * Duration in milliseconds before a passive bottom-right notification auto-dismisses.
 * Returns null when there is no message or when the toast contains interactive action buttons
 * (e.g., someone knocking at your door) that require a user choice.
 */
export function stepNoteAutoDismissMs(
  message: string | null,
  hasInteractiveActions: boolean,
): number | null {
  if (!message || hasInteractiveActions) return null;
  if (/warning:/i.test(message)) return 5000;
  return 4000;
}
