import { useEffect, useState } from "react";

/** Colour themes. Each sets the CSS variables in styles.css ([data-theme]). */
export const THEMES: { id: string; name: string; dark: boolean; swatch: [string, string, string] }[] = [
  { id: "pitch", name: "Pitch", dark: false, swatch: ["#f6f7f5", "#1f7a4a", "#17201a"] },
  { id: "floodlight", name: "Floodlight", dark: true, swatch: ["#101512", "#3fb070", "#e6ece7"] },
  { id: "slate", name: "Slate", dark: false, swatch: ["#f3f5f8", "#3b5b8c", "#1b2430"] },
  { id: "midnight", name: "Midnight", dark: true, swatch: ["#0d1422", "#4f8cff", "#e3eaf6"] },
  { id: "claret", name: "Claret", dark: true, swatch: ["#1a0f13", "#c4415f", "#f2e6ea"] },
  { id: "royal", name: "Royal", dark: true, swatch: ["#15112a", "#8b6cf0", "#ece8fb"] },
  { id: "sand", name: "Sand", dark: false, swatch: ["#f7f2e8", "#b5651d", "#2b2117"] },
  { id: "terrace", name: "Terrace", dark: false, swatch: ["#eef2f1", "#0e7c86", "#14232a"] },
  { id: "carbon", name: "Carbon", dark: true, swatch: ["#121212", "#f2b632", "#f1f1f1"] },
  { id: "contrast", name: "High contrast", dark: true, swatch: ["#000000", "#ffd400", "#ffffff"] },
];

/** Screen layouts ([data-layout] in styles.css). */
export const LAYOUTS: { id: string; name: string; description: string }[] = [
  { id: "classic", name: "Manager", description: "Menu down the left, a header in club colours with each screen's tabs." },
  { id: "topbar", name: "Top bar", description: "Menu across the top, full width for screens." },
  { id: "compact", name: "Compact", description: "Icon rail and a slim header to fit more on screen." },
  { id: "mirror", name: "Mirror", description: "The manager layout with the menu on the right." },
  { id: "comfort", name: "Comfort", description: "Larger text and more space between rows." },
];

export interface Prefs {
  theme: string;
  layout: string;
  /** Show hover help on settings and stats. */
  tips: boolean;
  /** Offer Undo for a few seconds after leaving a screen. */
  undo: boolean;
  /** Ask before going to another place. */
  confirmMove: boolean;
  /** Ask before walking out of a talk face to face or a meeting. */
  confirmWalkOut: boolean;
  /** Show the Developer Studio in the menu (World > More > Developer Studio). */
  devStudio: boolean;
  /** Simple: one menu group open at a time, rarer pages under More. Full: every page always listed. */
  menu: "simple" | "full";
  /** Screens pinned to the top of the menu, in order (menu keys such as "squad" or "page:medical"). */
  pins: string[];
  /**
   * Animations: "system" follows the computer's "reduce motion" setting,
   * "full" always animates, "reduce" turns slides, count-ups and flashes off.
   */
  motion: MotionPref;
}

export type MotionPref = "system" | "full" | "reduce";

const KEY = "fsw.prefs";

function systemDark() {
  return typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: dark)").matches;
}

export function loadPrefs(): Prefs {
  const fallback: Prefs = { theme: systemDark() ? "floodlight" : "pitch", layout: "classic", tips: true, undo: true, confirmMove: true, confirmWalkOut: true, devStudio: true, menu: "simple", pins: [], motion: "system" };
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return fallback;
    const p = { ...fallback, ...JSON.parse(raw) } as Prefs;
    if (!THEMES.some((t) => t.id === p.theme)) p.theme = fallback.theme;
    if (!LAYOUTS.some((l) => l.id === p.layout)) p.layout = "classic";
    if (p.menu !== "simple" && p.menu !== "full") p.menu = "simple";
    if (!Array.isArray(p.pins)) p.pins = [];
    p.pins = p.pins.filter((k) => typeof k === "string").slice(0, 12);
    if (!["system", "full", "reduce"].includes(p.motion)) p.motion = "system";
    return p;
  } catch {
    return fallback;
  }
}

export function applyPrefs(p: Prefs) {
  const root = document.documentElement;
  root.dataset.theme = p.theme;
  root.dataset.layout = p.layout;
  root.dataset.tips = p.tips ? "on" : "off";
  root.style.colorScheme = THEMES.find((t) => t.id === p.theme)?.dark ? "dark" : "light";
  current = p;
  root.dataset.motion = motionOff(p) ? "reduce" : "full";
}

let current: Prefs | null = null;

function systemReduce() {
  return typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}

function motionOff(p: Prefs) {
  return p.motion === "reduce" || (p.motion === "system" && systemReduce());
}

/** True when animations are off (the Reduce motion option, or the computer's setting). */
export function motionReduced(): boolean {
  if (typeof document === "undefined") return true;
  return document.documentElement.dataset.motion === "reduce";
}

// The computer's setting can change while the game is open.
if (typeof window !== "undefined") {
  window.matchMedia?.("(prefers-reduced-motion: reduce)").addEventListener?.("change", () => {
    if (current) applyPrefs(current);
  });
}

const listeners = new Set<(p: Prefs) => void>();

export function savePrefs(p: Prefs) {
  localStorage.setItem(KEY, JSON.stringify(p));
  applyPrefs(p);
  listeners.forEach((l) => l(p));
}

export function usePrefs(): [Prefs, (p: Prefs) => void] {
  const [prefs, setPrefs] = useState(loadPrefs);
  useEffect(() => {
    listeners.add(setPrefs);
    return () => {
      listeners.delete(setPrefs);
    };
  }, []);
  return [prefs, savePrefs];
}
