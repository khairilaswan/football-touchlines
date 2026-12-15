import { useSyncExternalStore } from "react";
import type { TalkKind, TalkSummary } from "../types";

/** A conversation the player has left open, so it can be picked up again. */
export interface OpenChat {
  id: number;
  name: string;
  kind: TalkKind;
  method?: TalkSummary["method"];
  place?: TalkSummary["place"];
}

// Chats live in the career's talk state; this mirrors which non-press talks are
// still open (hydrated on load and updated as the player parks or finishes them).
let chats: OpenChat[] = [];
const listeners = new Set<() => void>();

function emit() {
  for (const l of listeners) l();
}

/** Hydrates open non-press conversations from the career save so parked chats survive reloads. */
export function syncOpenChats(list: TalkSummary[]) {
  chats = list
    .filter((t) => t.open && t.kind.kind !== "press")
    .map((t) => ({ id: t.id, name: t.with_name, kind: t.kind, method: t.method, place: t.place }));
  emit();
}

/** The player left a conversation that is still going. */
export function parkChat(chat: OpenChat) {
  chats = [chat, ...chats.filter((c) => c.id !== chat.id)];
  emit();
}

/** The conversation is over (finished, refused for good, or ended by them). */
export function endChat(id: number) {
  if (!chats.some((c) => c.id === id)) return;
  chats = chats.filter((c) => c.id !== id);
  emit();
}

export function clearChats() {
  if (chats.length === 0) return;
  chats = [];
  emit();
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/** The chats still open, most recently left first. */
export function useOpenChats(): OpenChat[] {
  return useSyncExternalStore(subscribe, () => chats);
}
