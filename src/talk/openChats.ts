import { useSyncExternalStore } from "react";
import type { TalkKind } from "../types";

/** A conversation the player has left open, so it can be picked up again. */
export interface OpenChat {
  id: number;
  name: string;
  kind: TalkKind;
}

// Chats live in the career's talk state; this only remembers which ones the
// player walked away from during this session, so they can be resumed.
let chats: OpenChat[] = [];
const listeners = new Set<() => void>();

function emit() {
  for (const l of listeners) l();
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
