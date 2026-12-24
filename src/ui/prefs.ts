import { useEffect, useState } from "react";
import {
  DISPLAY_MODE_OPTIONS,
  UI_ZOOM_OPTIONS,
  type DisplayMode,
  type UiZoomMode,
  isDisplayMode,
  isUiZoomMode,
} from "./displayScale";
import { setDisplayPrefs } from "./displayController";

export { DISPLAY_MODE_OPTIONS, UI_ZOOM_OPTIONS, type DisplayMode, type UiZoomMode };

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

export type UiVersion = "v1" | "v2" | "v3" | "v4";
export type V2LayoutId = "telemetry" | "bento" | "broadcast" | "sidebar";
export type V2ColorId = "floodlight" | "midnight" | "royal" | "claret" | "contrast";
export type V3LayoutId = "portal" | "telemetry" | "bento" | "broadcast" | "sidebar";
export type V3ScalingMode = "default" | "detailed" | "condensed";
export type V3AccentId = "magenta" | "emerald" | "cobalt" | "gold" | "contrast";
export type V3HeaderStyle = "club" | "obsidian";
export type V4LayoutId = "portal" | "telemetry" | "bento" | "sidebar";
export type V4ColorId =
  | "prime-volt"
  | "ucl-electric"
  | "derby-inferno"
  | "pitch-emerald"
  | "copa-sunset"
  | "platinum-studio";
export type AttrScale = "100" | "20";

/** Format a 0–100 attribute according to the user's preferred scale (0–100 or 0–20 FM style: 1-5=1, 6-10=2, ..., 96-100=20). */
export function formatAttr(value: number, scale?: AttrScale): number {
  const s = scale ?? loadPrefs().attrScale;
  if (s !== "20") return Math.round(value);
  const v = Math.round(value);
  if (v <= 0) return 0;
  return Math.min(20, Math.ceil(v / 5));
}

/** Theme V3 Home layouts (Modern 4-column Portal + all 4 interactive Location Parallax POV layouts). */
export const V3_LAYOUTS: { id: V3LayoutId; name: string; description: string }[] = [
  {
    id: "portal",
    name: "Modern Portal",
    description: "4-column obsidian bento dashboard with Messages, News, Fixture Schedule, League Table, Player Stats and Telemetry Rail.",
  },
  {
    id: "telemetry",
    name: "Location Parallax POV",
    description: "Full-bleed photorealistic multi-location Manager POV stage with mouse parallax, diegetic hotspots, Who's Here bar and travel rail.",
  },
  {
    id: "bento",
    name: "Parallax POV + Bento Rail",
    description: "Interactive photorealistic Location Parallax stage paired with structured V3 obsidian cards for Next Match, Priority Inbox and League Snapshot.",
  },
  {
    id: "broadcast",
    name: "Broadcast Parallax Deck",
    description: "Cinematic widescreen Location Parallax viewport with smoked obsidian glass chrome, slanted matchday pills and compact lower-third dock.",
  },
  {
    id: "sidebar",
    name: "Sidebar Parallax POV",
    description: "Left-hand obsidian navigation sidebar paired with the full interactive Location Parallax POV stage and V3 club header.",
  },
];

/** Theme V3 scaling / information density modes. */
export const V3_SCALINGS: { id: V3ScalingMode; name: string; description: string }[] = [
  { id: "default", name: "Default", description: "Balanced spacing and typography across portal tiles, tables and cards." },
  { id: "detailed", name: "Detailed", description: "Slightly tighter density with expanded stats and multi-column telemetry." },
  { id: "condensed", name: "Condensed", description: "Maximum data density for wide screens and power-manager workflows." },
];

/** Theme V3 curated accent palettes. */
export const V3_ACCENTS: { id: V3AccentId; name: string; swatch: [string, string, string] }[] = [
  { id: "magenta", name: "Neon Magenta", swatch: ["#110f1d", "#e51982", "#9b3bf5"] },
  { id: "emerald", name: "Touchline Emerald", swatch: ["#0c1514", "#10b981", "#38bdf8"] },
  { id: "cobalt", name: "Broadcast Cobalt", swatch: ["#0d1120", "#3b82f6", "#a855f7"] },
  { id: "gold", name: "Championship Gold", swatch: ["#141114", "#f59e0b", "#e11d48"] },
  { id: "contrast", name: "High Contrast", swatch: ["#000000", "#ffd400", "#00ff9d"] },
];

/** Theme V3 top navigation bar finishes. */
export const V3_HEADER_STYLES: { id: V3HeaderStyle; name: string; description: string }[] = [
  { id: "club", name: "Club Colours", description: "Primary navigation bar tinted dynamically in your club's kit colour." },
  { id: "obsidian", name: "Obsidian Slate", description: "Neutral deep dark top navigation bar with subtle accent highlights." },
];

/** Theme V4 (Super Sunday Broadcast) layouts — 4 layouts inspired by V3 architecture. */
export const V4_LAYOUTS: { id: V4LayoutId; name: string; description: string }[] = [
  {
    id: "portal",
    name: "Broadcast Portal",
    description:
      "4-column glossy frosted-glass bento dashboard with 3D extruded scorebug, Messages, News, Fixture Schedule, League Table and Telemetry Rail.",
  },
  {
    id: "telemetry",
    name: "Location Parallax POV",
    description:
      "Full-bleed photorealistic multi-location Manager POV stage framed with smoked broadcast glass HUD, floodlight glows and travel rail.",
  },
  {
    id: "bento",
    name: "Broadcast POV + Bento Rail",
    description:
      "Interactive Location Parallax stage paired with translucent glossy glass V4 cards for Next Match, Priority Inbox and League Snapshot.",
  },
  {
    id: "sidebar",
    name: "Sidebar Broadcast POV",
    description:
      "Left-hand frosted carbon-glass sidebar paired with the full interactive Location Parallax POV stage and Super Sunday club header.",
  },
];

/** Theme V4 (Super Sunday Broadcast) 6 curated colorful studio packs. */
export const V4_COLORS: { id: V4ColorId; name: string; tagline: string; swatch: [string, string, string] }[] = [
  {
    id: "prime-volt",
    name: "Prime Volt",
    tagline: "Acid Volt, Electric Cyan & Live Crimson stadium beams",
    swatch: ["#090e1c", "#d4ff00", "#00e5ff"],
  },
  {
    id: "ucl-electric",
    name: "UCL Electric",
    tagline: "Starball Cyan, Electric Cobalt & Neon Magenta glass",
    swatch: ["#090f24", "#00e5ff", "#ec4899"],
  },
  {
    id: "derby-inferno",
    name: "Derby Inferno",
    tagline: "Championship Gold, Flare Crimson & Stadium Amber floodlights",
    swatch: ["#160b12", "#facc15", "#ff2e4c"],
  },
  {
    id: "pitch-emerald",
    name: "Pitch Emerald",
    tagline: "Floodlight Emerald, Broadcast Turquoise & Trophy Lime glow",
    swatch: ["#071514", "#10f5a0", "#06b6d4"],
  },
  {
    id: "copa-sunset",
    name: "Copa Sunset",
    tagline: "Solar Tangerine, Carnival Fuchsia & Warm Gold studio sheen",
    swatch: ["#170d16", "#ff6b2c", "#f43f8e"],
  },
  {
    id: "platinum-studio",
    name: "Platinum Studio",
    tagline: "Titanium Ice, Arctic Blue & Champagne Brass chrome",
    swatch: ["#0d121d", "#e2f1ff", "#38bdf8"],
  },
];

/** Theme V4 top navigation bar finishes. */
export const V4_HEADER_STYLES: { id: V3HeaderStyle; name: string; description: string }[] = [
  { id: "club", name: "Club Colours Gloss", description: "Translucent glossy top bar tinted dynamically in your club's kit colour." },
  { id: "obsidian", name: "Broadcast Glass", description: "Smoked carbon-glass top bar lit by the active V4 studio colour pack." },
];

/** Attribute colour preview scale shown in Theme V3 / V4 Options. */
export const V3_ATTR_PREVIEW: { value: number; bg: string; color: string }[] = [
  { value: 1, bg: "#7f1d1d", color: "#fecaca" },
  { value: 4, bg: "#9a3412", color: "#fed7aa" },
  { value: 7, bg: "#374151", color: "#d1d5db" },
  { value: 10, bg: "#4b5563", color: "#f3f4f6" },
  { value: 12, bg: "#854d0e", color: "#fef08a" },
  { value: 15, bg: "#3f6212", color: "#d9f99d" },
  { value: 18, bg: "#15803d", color: "#dcfce7" },
  { value: 20, bg: "#16a34a", color: "#ffffff" },
];

/** Theme V2 layouts (all preserve the interactive multi-location Manager POV). */
export const V2_LAYOUTS: { id: V2LayoutId; name: string; description: string }[] = [
  {
    id: "telemetry",
    name: "Floodlight Telemetry",
    description: "Full-bleed photorealistic POV stage with crisp obsidian glass HUD, bottom-left Who's Here bar, and telemetry rail.",
  },
  {
    id: "bento",
    name: "Executive Bento",
    description: "Interactive POV room paired with structured dark bento cards for Next Match, Priority Inbox, Diary and Club Pulse.",
  },
  {
    id: "broadcast",
    name: "Broadcast Deck",
    description: "Cinematic widescreen POV viewport with floating smoked-glass chrome, slanted matchday pill, and compact lower-third dock.",
  },
  {
    id: "sidebar",
    name: "Sidebar POV",
    description: "Classic left-hand navigation menu paired with the full interactive Theme V2 Manager POV stage and dark telemetry chrome.",
  },
];

/** Theme V2 color palettes (5 curated palettes usable with every V2 layout). */
export const V2_COLORS: { id: V2ColorId; name: string; swatch: [string, string, string] }[] = [
  { id: "floodlight", name: "Floodlight Mint", swatch: ["#090d0c", "#34d399", "#f59e0b"] },
  { id: "midnight", name: "Midnight Cyan", swatch: ["#070d19", "#38bdf8", "#2ee89a"] },
  { id: "royal", name: "Royal Amethyst", swatch: ["#0e0a1f", "#a78bfa", "#f472b6"] },
  { id: "claret", name: "Claret Gold", swatch: ["#160b0f", "#fb7185", "#fbbf24"] },
  { id: "contrast", name: "High Contrast", swatch: ["#000000", "#ffd400", "#00ff9d"] },
];

export interface DevThemeDefaults {
  uiVersion: UiVersion;
  theme: string;
  layout: string;
  v2Layout: V2LayoutId;
  v2Color: V2ColorId;
  v3Layout: V3LayoutId;
  v3Scaling: V3ScalingMode;
  v3Accent: V3AccentId;
  v3Header: V3HeaderStyle;
  v4Layout: V4LayoutId;
  v4Color: V4ColorId;
  v4Scaling: V3ScalingMode;
  v4Header: V3HeaderStyle;
}

export interface Prefs {
  /** Theme generation: "v1" (classic), "v2" (Floodlight POV), "v3" (Modern Portal), or "v4" (Super Sunday Broadcast). */
  uiVersion: UiVersion;
  /** V1 colour theme. */
  theme: string;
  /** V1 shell layout. */
  layout: string;
  /** V2 layout variant (4 layouts, all keeping the POV mechanism). */
  v2Layout: V2LayoutId;
  /** V2 colour scheme (5 palettes). */
  v2Color: V2ColorId;
  /** V3 Home layout (Modern Portal or Location Parallax POV variants). */
  v3Layout: V3LayoutId;
  /** V3 density / scaling mode (Default, Detailed, Condensed). */
  v3Scaling: V3ScalingMode;
  /** V3 accent palette. */
  v3Accent: V3AccentId;
  /** V3 primary top bar finish (Club Colours or Obsidian Slate). */
  v3Header: V3HeaderStyle;
  /** V4 Broadcast Home layout (4 layouts: Portal, Telemetry POV, Bento POV, Sidebar POV). */
  v4Layout: V4LayoutId;
  /** V4 Broadcast Studio colour pack (6 colorful studio packs). */
  v4Color: V4ColorId;
  /** V4 density / scaling mode (Default, Detailed, Condensed). */
  v4Scaling: V3ScalingMode;
  /** V4 primary top bar finish (Club Colours Gloss or Broadcast Glass). */
  v4Header: V3HeaderStyle;
  /** Attribute display scale: "100" (0-100) or "20" (0-20 FM style). */
  attrScale: AttrScale;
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
  /** Default state of the "Quick replies & suggestions" drawer inside conversations. */
  chatQuickReplies: "collapsed" | "expanded";
  /** Game-style proportional interface zoom ("auto" scales smoothly below 1580x880, or fixed 75%–125%). */
  uiZoom: UiZoomMode;
  /** Desktop window mode ("maximized" default, "fullscreen" via F11, or "windowed"). */
  displayMode: DisplayMode;
  /** Show exact PDS percentage effects & midweek boosted attribute numbers (off by default: qualitative midweek, readiness on matchday). */
  pdsNumbers: boolean;
  /** Show each club player's daily schedule (training, personal activities, and travel timing) on their profile (off by default). */
  showNpcSchedule: boolean;
  /** Colours for good and bad: "standard" or "red-green" (blues and oranges, safe for red-green colour blindness). */
  colourVision: ColourVision;
}

export type ColourVision = "standard" | "red-green";

export type MotionPref = "system" | "full" | "reduce";

const KEY = "fsw.prefs";
const DEV_DEFAULTS_KEY = "fsw.dev.themeDefaults";

function systemDark() {
  return typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: dark)").matches;
}

export function builtinThemeDefaults(): DevThemeDefaults {
  return {
    uiVersion: "v4",
    theme: systemDark() ? "floodlight" : "pitch",
    layout: "classic",
    v2Layout: "telemetry",
    v2Color: "floodlight",
    v3Layout: "portal",
    v3Scaling: "default",
    v3Accent: "magenta",
    v3Header: "club",
    v4Layout: "portal",
    v4Color: "prime-volt",
    v4Scaling: "default",
    v4Header: "obsidian",
  };
}

export function sanitizeDevThemeDefaults(raw: Partial<DevThemeDefaults>, base = builtinThemeDefaults()): DevThemeDefaults {
  const d = { ...base, ...raw } as DevThemeDefaults;
  if (d.uiVersion !== "v1" && d.uiVersion !== "v2" && d.uiVersion !== "v3" && d.uiVersion !== "v4") {
    d.uiVersion = base.uiVersion;
  }
  if (!THEMES.some((t) => t.id === d.theme)) d.theme = base.theme;
  if (!LAYOUTS.some((l) => l.id === d.layout)) d.layout = base.layout;
  if (!V2_LAYOUTS.some((l) => l.id === d.v2Layout)) d.v2Layout = base.v2Layout;
  if (!V2_COLORS.some((c) => c.id === d.v2Color)) d.v2Color = base.v2Color;
  if (!V3_LAYOUTS.some((l) => l.id === d.v3Layout)) d.v3Layout = base.v3Layout;
  if (!V3_SCALINGS.some((s) => s.id === d.v3Scaling)) d.v3Scaling = base.v3Scaling;
  if (!V3_ACCENTS.some((a) => a.id === d.v3Accent)) d.v3Accent = base.v3Accent;
  if (!V3_HEADER_STYLES.some((h) => h.id === d.v3Header)) d.v3Header = base.v3Header;
  if (!V4_LAYOUTS.some((l) => l.id === d.v4Layout)) d.v4Layout = base.v4Layout;
  if (!V4_COLORS.some((c) => c.id === d.v4Color)) d.v4Color = base.v4Color;
  if (!V3_SCALINGS.some((s) => s.id === d.v4Scaling)) d.v4Scaling = base.v4Scaling;
  if (!V4_HEADER_STYLES.some((h) => h.id === d.v4Header)) d.v4Header = base.v4Header;
  return d;
}

export function loadDevThemeDefaults(): DevThemeDefaults {
  const base = builtinThemeDefaults();
  try {
    const raw = typeof localStorage !== "undefined" ? localStorage.getItem(DEV_DEFAULTS_KEY) : null;
    if (!raw) return base;
    return sanitizeDevThemeDefaults(JSON.parse(raw) as Partial<DevThemeDefaults>, base);
  } catch {
    return base;
  }
}

export function saveDevThemeDefaults(d: DevThemeDefaults) {
  localStorage.setItem(DEV_DEFAULTS_KEY, JSON.stringify(d));
}

export function resolveEffectiveLayout(p: Pick<Prefs, "uiVersion" | "v4Layout" | "v3Layout" | "v2Layout" | "layout">): string {
  if (p.uiVersion === "v4") return p.v4Layout === "sidebar" ? "classic" : "topbar";
  if (p.uiVersion === "v3") return p.v3Layout === "sidebar" ? "classic" : "topbar";
  if (p.uiVersion === "v2") return p.v2Layout === "sidebar" ? "classic" : "topbar";
  return p.layout;
}

export function sanitizePrefs(raw: Partial<Prefs>, fallback: Prefs): Prefs {
  const p = { ...fallback, ...raw } as Prefs;
  if (p.uiVersion !== "v1" && p.uiVersion !== "v2" && p.uiVersion !== "v3" && p.uiVersion !== "v4") {
    p.uiVersion = fallback.uiVersion;
  }
  if (!THEMES.some((t) => t.id === p.theme)) p.theme = fallback.theme;
  if (!LAYOUTS.some((l) => l.id === p.layout)) p.layout = fallback.layout;
  if (!V2_LAYOUTS.some((l) => l.id === p.v2Layout)) p.v2Layout = fallback.v2Layout;
  if (!V2_COLORS.some((c) => c.id === p.v2Color)) p.v2Color = fallback.v2Color;
  if (!V3_LAYOUTS.some((l) => l.id === p.v3Layout)) p.v3Layout = fallback.v3Layout;
  if (!V3_SCALINGS.some((s) => s.id === p.v3Scaling)) p.v3Scaling = fallback.v3Scaling;
  if (!V3_ACCENTS.some((a) => a.id === p.v3Accent)) p.v3Accent = fallback.v3Accent;
  if (!V3_HEADER_STYLES.some((h) => h.id === p.v3Header)) p.v3Header = fallback.v3Header;
  if (!V4_LAYOUTS.some((l) => l.id === p.v4Layout)) p.v4Layout = fallback.v4Layout;
  if (!V4_COLORS.some((c) => c.id === p.v4Color)) p.v4Color = fallback.v4Color;
  if (!V3_SCALINGS.some((s) => s.id === p.v4Scaling)) p.v4Scaling = fallback.v4Scaling;
  if (!V4_HEADER_STYLES.some((h) => h.id === p.v4Header)) p.v4Header = fallback.v4Header;
  if (p.attrScale !== "100" && p.attrScale !== "20") p.attrScale = "100";
  if (p.menu !== "simple" && p.menu !== "full") p.menu = "simple";
  if (!Array.isArray(p.pins)) p.pins = [];
  p.pins = p.pins.filter((k) => typeof k === "string").slice(0, 12);
  if (!["system", "full", "reduce"].includes(p.motion)) p.motion = "system";
  if (p.chatQuickReplies !== "collapsed" && p.chatQuickReplies !== "expanded") p.chatQuickReplies = "collapsed";
  if (!isUiZoomMode(p.uiZoom)) p.uiZoom = fallback.uiZoom;
  if (!isDisplayMode(p.displayMode)) p.displayMode = fallback.displayMode;
  p.pdsNumbers = Boolean(p.pdsNumbers);
  p.showNpcSchedule = Boolean(p.showNpcSchedule);
  if (p.colourVision !== "standard" && p.colourVision !== "red-green") p.colourVision = "standard";
  return p;
}

export function loadPrefs(): Prefs {
  const dev = loadDevThemeDefaults();
  const fallback: Prefs = {
    uiVersion: dev.uiVersion,
    theme: dev.theme,
    layout: dev.layout,
    v2Layout: dev.v2Layout,
    v2Color: dev.v2Color,
    v3Layout: dev.v3Layout,
    v3Scaling: dev.v3Scaling,
    v3Accent: dev.v3Accent,
    v3Header: dev.v3Header,
    v4Layout: dev.v4Layout,
    v4Color: dev.v4Color,
    v4Scaling: dev.v4Scaling,
    v4Header: dev.v4Header,
    attrScale: "100",
    tips: true,
    undo: true,
    confirmMove: true,
    confirmWalkOut: true,
    devStudio: true,
    menu: "simple",
    pins: [],
    motion: "system",
    chatQuickReplies: "collapsed",
    uiZoom: "auto",
    displayMode: "maximized",
    pdsNumbers: false,
    showNpcSchedule: false,
    colourVision: "standard",
  };
  try {
    const raw = typeof localStorage !== "undefined" ? localStorage.getItem(KEY) : null;
    if (!raw) return fallback;
    return sanitizePrefs(JSON.parse(raw) as Partial<Prefs>, fallback);
  } catch {
    return fallback;
  }
}

export function applyPrefs(p: Prefs) {
  const root = document.documentElement;
  root.dataset.uiVersion = p.uiVersion;
  root.dataset.v2Layout = p.v2Layout;
  root.dataset.v2Color = p.v2Color;
  root.dataset.v3Layout = p.v3Layout;
  root.dataset.v3Scaling = p.v3Scaling;
  root.dataset.v3Accent = p.v3Accent;
  root.dataset.v3Header = p.v3Header;
  root.dataset.v4Layout = p.v4Layout;
  root.dataset.v4Color = p.v4Color;
  root.dataset.v4Scaling = p.v4Scaling;
  root.dataset.v4Header = p.v4Header;
  root.dataset.theme = p.theme;
  root.dataset.layout = resolveEffectiveLayout(p);
  root.dataset.tips = p.tips ? "on" : "off";
  root.dataset.colourVision = p.colourVision;
  root.style.colorScheme =
    p.uiVersion === "v2" || p.uiVersion === "v3" || p.uiVersion === "v4"
      ? "dark"
      : THEMES.find((t) => t.id === p.theme)?.dark
        ? "dark"
        : "light";
  current = p;
  root.dataset.motion = motionOff(p) ? "reduce" : "full";
  setDisplayPrefs(p.uiZoom, p.displayMode, { applyWindowMode: true });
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

export function resetThemeToDevDefaults() {
  const cur = loadPrefs();
  const dev = loadDevThemeDefaults();
  savePrefs({
    ...cur,
    uiVersion: dev.uiVersion,
    theme: dev.theme,
    layout: dev.layout,
    v2Layout: dev.v2Layout,
    v2Color: dev.v2Color,
    v3Layout: dev.v3Layout,
    v3Scaling: dev.v3Scaling,
    v3Accent: dev.v3Accent,
    v3Header: dev.v3Header,
    v4Layout: dev.v4Layout,
    v4Color: dev.v4Color,
    v4Scaling: dev.v4Scaling,
    v4Header: dev.v4Header,
  });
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
