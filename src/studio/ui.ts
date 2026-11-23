import { useEffect, useState } from "react";
import type { Target } from "./types";
import { targetKey } from "./types";

/**
 * The studio tucked away in the corner. A minimised studio stays mounted,
 * so it comes back exactly as it was: tab, picture, words and all.
 */
export interface Minimised {
  key: string;
  target: Target;
  name: string;
}

let current: Minimised | null = null;
const subs = new Set<(m: Minimised | null) => void>();

export function setMinimised(target: Target | null, name = "") {
  current = target ? { key: targetKey(target), target, name } : null;
  subs.forEach((f) => f(current));
}

export function minimised(): Minimised | null {
  return current;
}

export function useStudioMinimised(): Minimised | null {
  const [m, setM] = useState(current);
  useEffect(() => {
    subs.add(setM);
    setM(current);
    return () => {
      subs.delete(setM);
    };
  }, []);
  return m;
}

/** Whether the corner card is shrunk to its badge (kept between games). */
const CARD_KEY = "fsw-studio-card-mini";
export function cardMini(): boolean {
  try {
    return localStorage.getItem(CARD_KEY) === "1";
  } catch {
    return false;
  }
}
export function setCardMini(on: boolean) {
  try {
    localStorage.setItem(CARD_KEY, on ? "1" : "0");
  } catch {
    /* private mode: just this session */
  }
}
