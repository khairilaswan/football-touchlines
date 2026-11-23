/**
 * Keyboard shortcuts for the career screen. One table drives both the key
 * handling and the help dialog, so they cannot drift apart.
 *
 * Screens are reached with G then a letter (G I is the inbox), as in mail
 * programs, so single letters stay free for keys inside a screen (the inbox
 * uses J, K, S, E and U). Ctrl+K is Go to (find a screen by name), Ctrl+J the assistant.
 */
import type { Tab } from "../screens/career/CareerScreen";

/** G then this letter opens the screen. */
export const GO_KEYS: [string, Tab][] = [
  ["h", "home"],
  ["i", "inbox"],
  ["o", "contacts"],
  ["v", "profile"],
  ["j", "job"],
  ["s", "squad"],
  ["t", "tactics"],
  ["r", "training"],
  ["c", "calendar"],
  ["f", "fixtures"],
  ["l", "tables"],
  ["u", "cups"],
  ["m", "transfers"],
  ["e", "recruitment"],
  ["w", "staff"],
  ["a", "academy"],
  ["k", "dynamics"],
  ["d", "states"],
  ["b", "club"],
  ["y", "history"],
  ["n", "news"],
  ["p", "people"],
  ["z", "an:dash"],
  ["x", "stats"],
];

export const goKeyFor = (tab: string) => GO_KEYS.find(([, t]) => t === tab)?.[0];

export const GENERAL_KEYS: [string, string][] = [
  ["Space", "Continue (or go to today's match)"],
  ["Ctrl+S", "Save the slot you are playing"],
  ["Ctrl+Shift+S", "Saved games: slots, loading and autosave"],
  ["Alt+← or Backspace", "Back to the screen you just left (undo)"],
  ["Alt+→", "Forward again"],
  ["G then a letter", "Go to a screen (see the list)"],
  ["Ctrl+K", "Go to: find any screen by name (or ask the assistant)"],
  ["Ctrl+J", "Open the assistant"],
  ["Ctrl+,", "Options"],
  ["Esc", "Close the window on top"],
  ["?", "This list"],
];

export const INBOX_KEYS: [string, string][] = [
  ["J / ↓", "Next item"],
  ["K / ↑", "Previous item"],
  ["Enter", "Open the screen where it is dealt with"],
  ["S", "Flag or unflag"],
  ["E", "Archive, or move back from the archive"],
  ["U", "Mark read or unread"],
  ["/", "Search"],
];

/** True when the key press is meant for a text box, not the game. */
export function typing(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}
