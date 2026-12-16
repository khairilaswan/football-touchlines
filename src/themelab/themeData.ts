export type ThemeGroupId = "broadcast-culture" | "daylight-editorial";

export type ShowcaseThemeId =
  | "super-sunday"
  | "dynamic-club"
  | "executive-boardroom"
  | "terrace-retro"
  | "matchday-editorial"
  | "tunnel-daylight"
  | "tactical-blueprint";

export type ClubKitPattern = "pinstripes" | "sash" | "halftone";
export type AdaptiveTone = "dark" | "light";
export type TerraceMode = "newsprint" | "crt-navy";
export type BlueprintMode = "drafting-navy" | "matte-stone";
export type BroadcastPaletteMode =
  | "prime-volt"
  | "ucl-electric"
  | "derby-inferno"
  | "pitch-emerald"
  | "copa-sunset"
  | "platinum-studio";
export type FormationKey = "4-3-3" | "4-2-3-1" | "3-4-2-1";
export type MentalityKey = "controlled" | "balanced" | "high-press";
export type LabScreenTab =
  | "tactics-redesign"
  | "location"
  | "attributes"
  | "headers"
  | "portal"
  | "live-match"
  | "tactics"
  | "transfers"
  | "competitions"
  | "squad"
  | "training"
  | "compare";

export interface ThemeSpec {
  id: ShowcaseThemeId;
  group: ThemeGroupId;
  name: string;
  tagline: string;
  inspiration: string;
  modeLabel: string;
  typographyNote: string;
  surfaceNote: string;
  swatches: [string, string, string, string];
  signatureTouch: string;
}

export interface ClubKitPreset {
  id: string;
  name: string;
  shortName: string;
  code: string;
  league: string;
  stadium: string;
  primary: string;
  secondary: string;
  trim: string;
  defaultPattern: ClubKitPattern;
}

export interface DerivedClubPalette {
  bg: string;
  surface: string;
  surfaceAlt: string;
  border: string;
  text: string;
  muted: string;
  accent: string;
  accentText: string;
  headerBg: string;
  headerText: string;
  trim: string;
  trimText: string;
  contrastAccent: number;
  contrastHeader: number;
}

export interface SquadPlayer {
  id: string;
  shirt: number;
  name: string;
  pos: "GK" | "DEF" | "MID" | "FWD";
  role: string;
  age: number;
  rating: number; // 0-100
  form: number; // 1.0-10.0
  morale: "Superb" | "Good" | "Focused" | "Anxious";
  fitness: number; // 0-100
  valueM: number;
  nationality: string;
  attrs: {
    pace: number;
    passing: number;
    finishing: number;
    defending: number;
    vision: number;
    stamina: number;
  };
}

export interface LeagueRow {
  pos: number;
  clubId: string;
  club: string;
  code: string;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  gd: number;
  pts: number;
  form: ("W" | "D" | "L")[];
}

export interface InboxBrief {
  id: string;
  sender: string;
  role: string;
  time: string;
  subject: string;
  category: "Match Prep" | "Scouting" | "Board" | "Dressing Room";
  body: string;
  replies: {
    id: string;
    label: string;
    effect: string;
    moraleDelta: number;
  }[];
}

export interface PitchNode {
  playerId: string;
  slot: string;
  x: number; // 0-100 pitch width
  y: number; // 0-100 pitch height (top = attacking goal, bottom = own goal)
}

export interface SimMatchEvent {
  minute: number;
  team: "home" | "away";
  type: "Kick-off" | "Goal" | "Chance" | "Tactical" | "Full-time";
  text: string;
  homeScore: number;
  awayScore: number;
}

export const THEME_GROUPS: { id: ThemeGroupId; title: string; subtitle: string }[] = [
  {
    id: "broadcast-culture",
    title: "High-Impact Broadcast & Club Culture",
    subtitle: "Bold, energetic, unmistakable football identity",
  },
  {
    id: "daylight-editorial",
    title: "Modern Daylight & Editorial",
    subtitle: "Crisp contrast, architectural clarity, zero dark-mode fatigue",
  },
];

export const SHOWCASE_THEMES: ThemeSpec[] = [
  {
    id: "super-sunday",
    group: "broadcast-culture",
    name: "Super Sunday Broadcast",
    tagline: "Kinetic live-studio energy with Acid Volt & Live Red",
    inspiration: "Premier League / Bundesliga / UCL 2026 TV packages",
    modeLabel: "Dark Broadcast",
    typographyNote: "Barlow Condensed display + JetBrains Mono telemetry",
    surfaceNote: "Deep graphite panels, sharp 2px geometry, angled scorebugs",
    swatches: ["#0E1015", "#171B24", "#D4FF00", "#FF2A4B"],
    signatureTouch: "Angled broadcast scorebug, uppercase condensed numerals, club-strip banner",
  },
  {
    id: "dynamic-club",
    group: "broadcast-culture",
    name: "Dynamic Club Kit",
    tagline: "Adaptive light or dark theme generated live from your club’s kit",
    inspiration: "Matchday programmes & modern club brand systems",
    modeLabel: "Adaptive Light / Dark",
    typographyNote: "Plus Jakarta Sans + condensed kit numerals",
    surfaceNote: "WCAG-clamped club tinting with pinstripe, sash, or halftone kit textures",
    swatches: ["#C8102E", "#131722", "#F4F6F9", "#D4A017"],
    signatureTouch: "Switch clubs live (Arsenal, Dortmund, Napoli, Inter, Ajax, Celtic) to re-skin the entire UI",
  },
  {
    id: "executive-boardroom",
    group: "broadcast-culture",
    name: "Executive Boardroom",
    tagline: "Quiet prestige: matte charcoal, champagne brass, ivory type",
    inspiration: "Luxury horology & modern stadium hospitality suites",
    modeLabel: "Matte Luxury Dark",
    typographyNote: "Fraunces display serif + Plus Jakarta Sans + tabular mono",
    surfaceNote: "Warm charcoal matte layers, 1px champagne brass hairlines, zero neon glow",
    swatches: ["#121316", "#1A1B1F", "#D6B26E", "#F5F2EB"],
    signatureTouch: "Brushed brass hairline rules, restrained small-caps kickers, editorial poise",
  },
  {
    id: "terrace-retro",
    group: "broadcast-culture",
    name: "90s / Y2K Terrace Retro-Modern",
    tagline: "Italia ’90 colour-blocking updated with razor-sharp grid clarity",
    inspiration: "Classic matchday fanzines, Ceefax & technical retro kits",
    modeLabel: "Newsprint / CRT Navy",
    typographyNote: "Archivo ExtraBold display + digital scoreboard mono",
    surfaceNote: "Crisp 1.5px solid framing, bold primary colour blocks, tactile offset edges",
    swatches: ["#F2EFE6", "#0D1829", "#1B56E0", "#F5A623"],
    signatureTouch: "Toggle Newsprint Daylight vs CRT Pitch Navy with bold scoreboard typography",
  },
  {
    id: "matchday-editorial",
    group: "daylight-editorial",
    name: "Matchday Editorial",
    tagline: "Warm chalk broadsheet with stark ink & Signal Vermilion",
    inspiration: "The Athletic & Swiss editorial print magazines",
    modeLabel: "Editorial Light",
    typographyNote: "Fraunces editorial serif + Plus Jakarta Sans + tabular mono",
    surfaceNote: "Warm chalk canvas, hairline rules instead of heavy boxes, sharp 2px corners",
    swatches: ["#F7F5F0", "#FFFFFF", "#111214", "#E63926"],
    signatureTouch: "Newspaper column rhythm, hairline rules, vermilion matchday callouts",
  },
  {
    id: "tunnel-daylight",
    group: "daylight-editorial",
    name: "Tunnel Daylight",
    tagline: "Studio alabaster surfaces, floating white cards & bold figures",
    inspiration: "Apple Sports & Scandinavian daylight minimalism",
    modeLabel: "Studio Light",
    typographyNote: "Plus Jakarta Sans + oversized tabular numerals",
    surfaceNote: "Cool studio alabaster, pure-white elevated surfaces, cobalt & turf mint accents",
    swatches: ["#F4F6F9", "#FFFFFF", "#1D5BFF", "#0E9F6E"],
    signatureTouch: "Airy breathing room, oversized match & table figures, frosted header bar",
  },
  {
    id: "tactical-blueprint",
    group: "daylight-editorial",
    name: "Tactical Blueprint",
    tagline: "Performance-lab drafting grid with Volt Lime tactical markers",
    inspiration: "Technical sportswear & architectural pitch schematics",
    modeLabel: "Drafting Navy / Stone",
    typographyNote: "Barlow Condensed technical headers + JetBrains Mono data",
    surfaceNote: "Fine architectural pitch-grid backdrop, calibrated coordinate ticks",
    swatches: ["#0B1F3A", "#EAECEF", "#C8FF2E", "#38BDF8"],
    signatureTouch: "Toggle Drafting Navy vs Matte Stone with live pitch coordinate gridlines",
  },
];

export const CLUB_KIT_PRESETS: ClubKitPreset[] = [
  {
    id: "arsenal",
    name: "North London FC",
    shortName: "North London",
    code: "NLD",
    league: "Premier Division",
    stadium: "Ashburton Park",
    primary: "#C8102E",
    secondary: "#FFFFFF",
    trim: "#C9A23F",
    defaultPattern: "pinstripes",
  },
  {
    id: "dortmund",
    name: "Westfalen 09",
    shortName: "Westfalen",
    code: "W09",
    league: "Bundesliga",
    stadium: "Westfalen Arena",
    primary: "#FDE100",
    secondary: "#121212",
    trim: "#FDE100",
    defaultPattern: "halftone",
  },
  {
    id: "napoli",
    name: "Partenopei Azzurri",
    shortName: "Partenopei",
    code: "NAP",
    league: "Serie A",
    stadium: "Stadio Vesuvio",
    primary: "#0078D4",
    secondary: "#FFFFFF",
    trim: "#5CC8FF",
    defaultPattern: "sash",
  },
  {
    id: "inter",
    name: "Milano Nerazzurri",
    shortName: "Milano",
    code: "MIL",
    league: "Serie A",
    stadium: "San Siro",
    primary: "#0052A5",
    secondary: "#0B0E14",
    trim: "#D6B26E",
    defaultPattern: "pinstripes",
  },
  {
    id: "ajax",
    name: "Amsterdamsche FC",
    shortName: "Amsterdam",
    code: "AMS",
    league: "Eredivisie",
    stadium: "Amstel Arena",
    primary: "#D2122E",
    secondary: "#FFFFFF",
    trim: "#111827",
    defaultPattern: "sash",
  },
  {
    id: "celtic",
    name: "Glasgow Hoops",
    shortName: "Glasgow",
    code: "GLW",
    league: "Scottish Prem",
    stadium: "Parkhead East",
    primary: "#018749",
    secondary: "#FFFFFF",
    trim: "#D4AF37",
    defaultPattern: "pinstripes",
  },
];

// ---- Color math for WCAG-safe Dynamic Club Kit derivation ----

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "").trim();
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.padEnd(6, "0").slice(0, 6);
  const num = parseInt(full, 16);
  return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
}

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
  return (
    "#" +
    [clamp(r), clamp(g), clamp(b)]
      .map((v) => v.toString(16).padStart(2, "0"))
      .join("")
  );
}

export function mixHex(hexA: string, hexB: string, weightB: number): string {
  const [r1, g1, b1] = hexToRgb(hexA);
  const [r2, g2, b2] = hexToRgb(hexB);
  const w = Math.max(0, Math.min(1, weightB));
  return rgbToHex(r1 + (r2 - r1) * w, g1 + (g2 - g1) * w, b1 + (b2 - b1) * w);
}

export function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrastRatio(hexA: string, hexB: string): number {
  const l1 = relativeLuminance(hexA);
  const l2 = relativeLuminance(hexB);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

export function pickReadableText(bgHex: string, light = "#FFFFFF", dark = "#101216"): string {
  return contrastRatio(bgHex, light) >= contrastRatio(bgHex, dark) ? light : dark;
}

/**
 * Derives a complete, WCAG-checked UI palette from any club's kit colours.
 * Handles tricky bright-yellow kits (like Dortmund) without washed-out text on light mode
 * or blinding surfaces on dark mode.
 */
export function deriveClubPalette(club: ClubKitPreset, tone: AdaptiveTone): DerivedClubPalette {
  const isDark = tone === "dark";
  const bgBase = isDark ? "#0D1016" : "#F5F6F8";
  const surfaceBase = isDark ? "#151923" : "#FFFFFF";
  const surfaceAltBase = isDark ? "#1D2330" : "#ECEFF4";
  const borderBase = isDark ? "#283042" : "#D6DCE5";

  // Subtle <6% tint of club primary into neutral dark/light backgrounds so it feels cohesive
  const bg = mixHex(bgBase, club.primary, isDark ? 0.05 : 0.025);
  const surface = mixHex(surfaceBase, club.primary, isDark ? 0.04 : 0.01);
  const surfaceAlt = mixHex(surfaceAltBase, club.primary, isDark ? 0.07 : 0.04);
  const border = mixHex(borderBase, club.primary, isDark ? 0.14 : 0.12);

  const text = isDark ? "#F3F5F8" : "#11151C";
  const muted = isDark ? "#9AA5B8" : "#536073";

  // Ensure the interactive accent color stands out sharply against the surface AND hits >= 4.5:1 with its foreground text
  let accent = club.primary;
  if (!isDark && relativeLuminance(accent) > 0.45) {
    // Bright yellows (e.g. Dortmund #FDE100) get anchored to club secondary/ink for light-mode text/buttons
    accent = relativeLuminance(club.secondary) < 0.2 ? club.secondary : mixHex(club.primary, "#11151C", 0.52);
  }
  const ensureReadable = (bgColor: string, preferBrightOnDark: boolean): string => {
    let candidate = bgColor;
    for (let step = 0; step < 8; step++) {
      const fg = pickReadableText(candidate, "#FFFFFF", "#101216");
      if (contrastRatio(candidate, fg) >= 4.6) return candidate;
      // Nudge away from the dead mid-luminance zone
      candidate = mixHex(candidate, preferBrightOnDark ? "#FFFFFF" : "#0B0E14", 0.14);
    }
    return candidate;
  };
  accent = ensureReadable(accent, isDark && relativeLuminance(accent) > 0.22);

  const accentText = pickReadableText(accent, "#FFFFFF", "#101216");
  const headerBg = ensureReadable(isDark ? mixHex(club.primary, "#0B0E14", 0.35) : club.primary, false);
  const headerText = pickReadableText(headerBg, "#FFFFFF", "#101216");

  // Trim color calibrated for subtle highlights
  let trim = club.trim;
  if (!isDark && relativeLuminance(trim) > 0.55) {
    trim = mixHex(trim, "#1B1E26", 0.48);
  }
  const trimText = pickReadableText(trim, "#FFFFFF", "#101216");

  return {
    bg,
    surface,
    surfaceAlt,
    border,
    text,
    muted,
    accent,
    accentText,
    headerBg,
    headerText,
    trim,
    trimText,
    contrastAccent: Number(contrastRatio(accent, accentText).toFixed(2)),
    contrastHeader: Number(contrastRatio(headerBg, headerText).toFixed(2)),
  };
}

export function formatRating(rating100: number, scale: "100" | "20"): string {
  if (scale === "20") {
    return String(Math.max(1, Math.min(20, Math.ceil(rating100 / 5))));
  }
  return String(Math.round(rating100));
}

// ---- Deterministic Football Simulation Sample Data ----

export const SAMPLE_SQUAD: SquadPlayer[] = [
  {
    id: "p1",
    shirt: 1,
    name: "D. Raya-Mendes",
    pos: "GK",
    role: "Sweeper Keeper",
    age: 28,
    rating: 86,
    form: 7.4,
    morale: "Good",
    fitness: 97,
    valueM: 42,
    nationality: "ESP",
    attrs: { pace: 64, passing: 84, finishing: 28, defending: 87, vision: 79, stamina: 82 },
  },
  {
    id: "p2",
    shirt: 2,
    name: "W. Saliba-Kone",
    pos: "DEF",
    role: "Ball-Playing CB",
    age: 24,
    rating: 90,
    form: 7.9,
    morale: "Superb",
    fitness: 94,
    valueM: 88,
    nationality: "FRA",
    attrs: { pace: 84, passing: 81, finishing: 46, defending: 92, vision: 76, stamina: 88 },
  },
  {
    id: "p3",
    shirt: 6,
    name: "G. Magalhaes",
    pos: "DEF",
    role: "Stopper CB",
    age: 27,
    rating: 87,
    form: 7.6,
    morale: "Superb",
    fitness: 91,
    valueM: 68,
    nationality: "BRA",
    attrs: { pace: 77, passing: 74, finishing: 54, defending: 90, vision: 69, stamina: 86 },
  },
  {
    id: "p4",
    shirt: 4,
    name: "B. Whitehouse",
    pos: "DEF",
    role: "Inverted Full-Back",
    age: 27,
    rating: 85,
    form: 7.3,
    morale: "Good",
    fitness: 89,
    valueM: 58,
    nationality: "ENG",
    attrs: { pace: 81, passing: 82, finishing: 58, defending: 85, vision: 80, stamina: 90 },
  },
  {
    id: "p5",
    shirt: 12,
    name: "J. Timberlake",
    pos: "DEF",
    role: "Wing-Back",
    age: 24,
    rating: 84,
    form: 7.5,
    morale: "Superb",
    fitness: 95,
    valueM: 54,
    nationality: "NED",
    attrs: { pace: 85, passing: 83, finishing: 61, defending: 84, vision: 78, stamina: 89 },
  },
  {
    id: "p6",
    shirt: 41,
    name: "D. Rice-Hargreaves",
    pos: "MID",
    role: "Box-to-Box Anchor",
    age: 26,
    rating: 91,
    form: 8.1,
    morale: "Superb",
    fitness: 93,
    valueM: 105,
    nationality: "ENG",
    attrs: { pace: 82, passing: 86, finishing: 73, defending: 90, vision: 84, stamina: 96 },
  },
  {
    id: "p7",
    shirt: 8,
    name: "M. Odegaard",
    pos: "MID",
    role: "Advanced Playmaker",
    age: 26,
    rating: 92,
    form: 8.4,
    morale: "Superb",
    fitness: 92,
    valueM: 112,
    nationality: "NOR",
    attrs: { pace: 79, passing: 94, finishing: 82, defending: 67, vision: 95, stamina: 91 },
  },
  {
    id: "p8",
    shirt: 23,
    name: "M. Merino-Vidal",
    pos: "MID",
    role: "Mezzala",
    age: 28,
    rating: 84,
    form: 7.2,
    morale: "Focused",
    fitness: 88,
    valueM: 49,
    nationality: "ESP",
    attrs: { pace: 74, passing: 85, finishing: 76, defending: 81, vision: 84, stamina: 87 },
  },
  {
    id: "p9",
    shirt: 7,
    name: "B. Saka-Cole",
    pos: "FWD",
    role: "Inside Forward",
    age: 24,
    rating: 91,
    form: 8.3,
    morale: "Superb",
    fitness: 90,
    valueM: 124,
    nationality: "ENG",
    attrs: { pace: 91, passing: 87, finishing: 88, defending: 64, vision: 88, stamina: 90 },
  },
  {
    id: "p10",
    shirt: 9,
    name: "V. Gyokeres-Lind",
    pos: "FWD",
    role: "Pressing Striker",
    age: 26,
    rating: 88,
    form: 7.8,
    morale: "Good",
    fitness: 94,
    valueM: 92,
    nationality: "SWE",
    attrs: { pace: 88, passing: 77, finishing: 91, defending: 52, vision: 76, stamina: 92 },
  },
  {
    id: "p11",
    shirt: 11,
    name: "G. Martinelli",
    pos: "FWD",
    role: "Inverted Winger",
    age: 24,
    rating: 86,
    form: 7.4,
    morale: "Focused",
    fitness: 96,
    valueM: 76,
    nationality: "BRA",
    attrs: { pace: 94, passing: 79, finishing: 83, defending: 58, vision: 77, stamina: 91 },
  },
];

export const FORMATIONS: Record<FormationKey, PitchNode[]> = {
  "4-3-3": [
    { playerId: "p1", slot: "GK", x: 50, y: 90 },
    { playerId: "p5", slot: "LB", x: 16, y: 72 },
    { playerId: "p3", slot: "LCB", x: 38, y: 76 },
    { playerId: "p2", slot: "RCB", x: 62, y: 76 },
    { playerId: "p4", slot: "RB", x: 84, y: 72 },
    { playerId: "p6", slot: "DM", x: 50, y: 56 },
    { playerId: "p8", slot: "LCM", x: 30, y: 44 },
    { playerId: "p7", slot: "RCM", x: 70, y: 44 },
    { playerId: "p11", slot: "LW", x: 19, y: 24 },
    { playerId: "p10", slot: "ST", x: 50, y: 16 },
    { playerId: "p9", slot: "RW", x: 81, y: 24 },
  ],
  "4-2-3-1": [
    { playerId: "p1", slot: "GK", x: 50, y: 90 },
    { playerId: "p5", slot: "LB", x: 16, y: 74 },
    { playerId: "p3", slot: "LCB", x: 38, y: 77 },
    { playerId: "p2", slot: "RCB", x: 62, y: 77 },
    { playerId: "p4", slot: "RB", x: 84, y: 74 },
    { playerId: "p6", slot: "LDM", x: 38, y: 57 },
    { playerId: "p8", slot: "RDM", x: 62, y: 57 },
    { playerId: "p11", slot: "LAM", x: 20, y: 36 },
    { playerId: "p7", slot: "CAM", x: 50, y: 35 },
    { playerId: "p9", slot: "RAM", x: 80, y: 36 },
    { playerId: "p10", slot: "ST", x: 50, y: 16 },
  ],
  "3-4-2-1": [
    { playerId: "p1", slot: "GK", x: 50, y: 90 },
    { playerId: "p3", slot: "LCB", x: 26, y: 75 },
    { playerId: "p2", slot: "CB", x: 50, y: 77 },
    { playerId: "p4", slot: "RCB", x: 74, y: 75 },
    { playerId: "p5", slot: "LWB", x: 15, y: 53 },
    { playerId: "p6", slot: "LCM", x: 39, y: 54 },
    { playerId: "p8", slot: "RCM", x: 61, y: 54 },
    { playerId: "p9", slot: "RWB", x: 85, y: 53 },
    { playerId: "p11", slot: "LAM", x: 34, y: 33 },
    { playerId: "p7", slot: "RAM", x: 66, y: 33 },
    { playerId: "p10", slot: "ST", x: 50, y: 16 },
  ],
};

export const LEAGUE_TABLE: LeagueRow[] = [
  { pos: 1, clubId: "arsenal", club: "North London FC", code: "NLD", played: 28, won: 21, drawn: 5, lost: 2, gd: 41, pts: 68, form: ["W", "W", "D", "W", "W"] },
  { pos: 2, clubId: "mersey", club: "Merseyside Reds", code: "MRY", played: 28, won: 20, drawn: 6, lost: 2, gd: 36, pts: 66, form: ["W", "D", "W", "W", "W"] },
  { pos: 3, clubId: "manchester", club: "East Manchester", code: "EMC", played: 28, won: 19, drawn: 5, lost: 4, gd: 34, pts: 62, form: ["W", "L", "W", "W", "D"] },
  { pos: 4, clubId: "westlondon", club: "West London Blues", code: "WLB", played: 28, won: 16, drawn: 7, lost: 5, gd: 21, pts: 55, form: ["D", "W", "W", "L", "W"] },
  { pos: 5, clubId: "tyneside", club: "Tyneside United", code: "TYN", played: 28, won: 15, drawn: 6, lost: 7, gd: 16, pts: 51, form: ["W", "W", "L", "D", "W"] },
  { pos: 6, clubId: "birmingham", club: "Midlands Villa", code: "MVL", played: 28, won: 14, drawn: 7, lost: 7, gd: 12, pts: 49, form: ["L", "W", "D", "W", "D"] },
];

export const INBOX_BRIEFS: InboxBrief[] = [
  {
    id: "m1",
    sender: "A. Stuivenberg",
    role: "Assistant Manager",
    time: "09:15",
    subject: "Pre-match tactical brief: Merseyside high line",
    category: "Match Prep",
    body: "Merseyside Reds push their full-backs 14 metres past halfway during build-up. Switching to direct early switches toward our right channel gave us 2.1 xG in training drills.",
    replies: [
      { id: "r1", label: "Approve right-channel overload", effect: "Tactical familiarity +4% before kick-off", moraleDelta: 3 },
      { id: "r2", label: "Keep balanced possession shape", effect: "Control preserved; midfield fatigue reduced", moraleDelta: 1 },
    ],
  },
  {
    id: "m2",
    sender: "E. Gaspar",
    role: "Sporting Director",
    time: "08:40",
    subject: "Scout dossier: 19yo Lisbon deep playmaker",
    category: "Scouting",
    body: "Our Iberia scout logged 9.1 progressive passes per 90 across 14 senior appearances. Release clause sits at £38M before July.",
    replies: [
      { id: "r3", label: "Add to Priority Shortlist", effect: "Added to Summer Window A-list", moraleDelta: 2 },
      { id: "r4", label: "Request live Champions Cup report", effect: "Chief Scout assigned to Tuesday fixture", moraleDelta: 1 },
    ],
  },
  {
    id: "m3",
    sender: "M. Odegaard",
    role: "Club Captain",
    time: "Yesterday",
    subject: "Dressing room atmosphere ahead of Sunday",
    category: "Dressing Room",
    body: "The squad is locked in for Sunday under the lights. A short team talk emphasizing tempo in the first twenty minutes would fire everyone up.",
    replies: [
      { id: "r5", label: "Back captain’s high-tempo rally", effect: "First XI match sharpness & cohesion lifted", moraleDelta: 4 },
      { id: "r6", label: "Keep preparations calm and clinical", effect: "Composure raised; lowers early card risk", moraleDelta: 2 },
    ],
  },
];

export const SIM_MATCH_TIMELINE: SimMatchEvent[] = [
  { minute: 0, team: "home", type: "Kick-off", text: "Pre-match lineups confirmed. Stadium at 60,240 capacity.", homeScore: 0, awayScore: 0 },
  { minute: 14, team: "home", type: "Chance", text: "Odegaard threads a reverse pass into Saka-Cole — low strike parried wide.", homeScore: 0, awayScore: 0 },
  { minute: 29, team: "home", type: "Goal", text: "GOAL! Gyokeres-Lind lashes a near-post finish after a sweeping counter-press.", homeScore: 1, awayScore: 0 },
  { minute: 53, team: "away", type: "Goal", text: "Equaliser for Merseyside Reds from a second-phase corner routine.", homeScore: 1, awayScore: 1 },
  { minute: 74, team: "home", type: "Tactical", text: "High-press trigger switches play — opponents pinned inside their own third.", homeScore: 1, awayScore: 1 },
  { minute: 86, team: "home", type: "Goal", text: "GOAL! Rice-Hargreaves arrives late on the edge of the box and rifles into the top corner!", homeScore: 2, awayScore: 1 },
  { minute: 90, team: "home", type: "Full-time", text: "Full-time: 2–1 victory! Five points clear at the top of the table.", homeScore: 2, awayScore: 1 },
];

export function filterAndSortSquad(
  players: SquadPlayer[],
  posFilter: "ALL" | SquadPlayer["pos"],
  searchQuery: string,
  sortBy: "rating" | "form" | "age" | "valueM",
): SquadPlayer[] {
  const q = searchQuery.trim().toLowerCase();
  return players
    .filter((p) => (posFilter === "ALL" ? true : p.pos === posFilter))
    .filter((p) =>
      q.length === 0
        ? true
        : p.name.toLowerCase().includes(q) ||
          p.role.toLowerCase().includes(q) ||
          p.nationality.toLowerCase().includes(q),
    )
    .sort((a, b) => {
      if (sortBy === "age") return a.age - b.age;
      return b[sortBy] - a[sortBy];
    });
}

// =========================================================================
// EXTENDED GAME PAGES DATA (Live Match Studio, Transfers, Cups, Training)
// =========================================================================

export interface BroadcastStudioPreset {
  id: BroadcastPaletteMode;
  name: string;
  description: string;
}

export const BROADCAST_STUDIO_PRESETS: BroadcastStudioPreset[] = [
  { id: "prime-volt", name: "Prime Volt", description: "Acid Volt, Electric Cyan & Live Crimson stadium beams" },
  { id: "ucl-electric", name: "UCL Electric", description: "Starball Cobalt, Hyper Cyan & Magenta studio glass" },
  { id: "derby-inferno", name: "Derby Inferno", description: "Flare Crimson, Championship Gold & Amber floodlights" },
  { id: "pitch-emerald", name: "Pitch Emerald", description: "Floodlight Emerald, Broadcast Turquoise & Trophy Lime glow" },
  { id: "copa-sunset", name: "Copa Sunset", description: "Solar Tangerine, Carnival Fuchsia & Warm Gold sheen" },
  { id: "platinum-studio", name: "Platinum Studio", description: "Titanium Ice, Arctic Blue & Champagne Brass chrome" },
];

export interface LiveMatchTelemetry {
  minute: number;
  homeScore: number;
  awayScore: number;
  homeXg: number;
  awayXg: number;
  homePossession: number;
  homeShots: number;
  awayShots: number;
  ballX: number; // 0-100 pitch length
  ballY: number; // 0-100 pitch width
  momentum: number[]; // -10 to +10 bars
  headline: string;
  detail: string;
  isGoal?: boolean;
}

export const LIVE_MATCH_FRAMES: LiveMatchTelemetry[] = [
  {
    minute: 12,
    homeScore: 0,
    awayScore: 0,
    homeXg: 0.34,
    awayXg: 0.12,
    homePossession: 59,
    homeShots: 3,
    awayShots: 1,
    ballX: 72,
    ballY: 32,
    momentum: [3, 5, 4, 7, 6, 4],
    headline: "Sustained territorial pressure",
    detail: "Odegaard drifts into the right half-space, drawing two markers before slipping Saka-Cole into the channel.",
  },
  {
    minute: 29,
    homeScore: 1,
    awayScore: 0,
    homeXg: 1.08,
    awayXg: 0.24,
    homePossession: 61,
    homeShots: 7,
    awayShots: 2,
    ballX: 93,
    ballY: 48,
    momentum: [3, 5, 4, 7, 6, 9, 10, 8],
    headline: "GOAL — Gyokeres-Lind (29')",
    detail: "Thunderous near-post finish after a 5-second counter-press wins the ball inside the Merseyside box!",
    isGoal: true,
  },
  {
    minute: 53,
    homeScore: 1,
    awayScore: 1,
    homeXg: 1.41,
    awayXg: 0.89,
    homePossession: 54,
    homeShots: 10,
    awayShots: 6,
    ballX: 11,
    ballY: 54,
    momentum: [3, 5, 7, 10, 6, -2, -6, -8, -5],
    headline: "Equaliser — Merseyside Reds (53')",
    detail: "Second-phase corner delivery drops kindly at the far post. Visitors surge in momentum.",
    isGoal: true,
  },
  {
    minute: 71,
    homeScore: 1,
    awayScore: 1,
    homeXg: 1.88,
    awayXg: 1.04,
    homePossession: 58,
    homeShots: 14,
    awayShots: 7,
    ballX: 78,
    ballY: 66,
    momentum: [5, 7, 10, -2, -8, -3, 4, 7, 8, 6],
    headline: "Fresh legs shifting the tempo",
    detail: "Wide overloads stretch the visiting back four; crowd volume surges under the floodlights.",
  },
  {
    minute: 86,
    homeScore: 2,
    awayScore: 1,
    homeXg: 2.46,
    awayXg: 1.11,
    homePossession: 60,
    homeShots: 18,
    awayShots: 8,
    ballX: 95,
    ballY: 44,
    momentum: [5, 7, 10, -8, -3, 4, 7, 8, 9, 10],
    headline: "GOAL — Rice-Hargreaves (86')",
    detail: "Arriving late on the edge of the area, Rice-Hargreaves whips an unstoppable strike into the top corner!",
    isGoal: true,
  },
];

export interface BenchSub {
  id: string;
  shirt: number;
  name: string;
  pos: "DEF" | "MID" | "FWD";
  rating: number;
  energy: number;
  replaces: string;
}

export const MATCH_BENCH: BenchSub[] = [
  { id: "sub1", shirt: 19, name: "L. Trossard-Voss", pos: "FWD", rating: 84, energy: 100, replaces: "G. Martinelli" },
  { id: "sub2", shirt: 22, name: "E. Nwaneri", pos: "MID", rating: 81, energy: 100, replaces: "M. Merino-Vidal" },
  { id: "sub3", shirt: 33, name: "R. Calafiori", pos: "DEF", rating: 83, energy: 100, replaces: "J. Timberlake" },
];

export interface TransferTarget {
  id: string;
  name: string;
  club: string;
  nationality: string;
  age: number;
  pos: "GK" | "DEF" | "MID" | "FWD";
  role: string;
  ovr: number;
  potential: number;
  askingM: number;
  wageK: number;
  foilColor: string;
  foilSecondary: string;
  scoutGrade: string;
  keyStats: { pace: number; tech: number; mental: number; physical: number };
}

export const TRANSFER_TARGETS: TransferTarget[] = [
  {
    id: "t1",
    name: "J. Neves-Silva",
    club: "Lisbon Eagles",
    nationality: "POR",
    age: 20,
    pos: "MID",
    role: "Deep-Lying Playmaker",
    ovr: 85,
    potential: 93,
    askingM: 64,
    wageK: 135,
    foilColor: "#00E5FF",
    foilSecondary: "#2563EB",
    scoutGrade: "A+ Priority",
    keyStats: { pace: 81, tech: 90, mental: 88, physical: 82 },
  },
  {
    id: "t2",
    name: "N. Williams-Sanz",
    club: "Bilbao Lions",
    nationality: "ESP",
    age: 22,
    pos: "FWD",
    role: "Explosive Winger",
    ovr: 86,
    potential: 92,
    askingM: 58,
    wageK: 155,
    foilColor: "#FF2A5F",
    foilSecondary: "#FF9F1C",
    scoutGrade: "Release Clause",
    keyStats: { pace: 95, tech: 88, mental: 81, physical: 79 },
  },
  {
    id: "t3",
    name: "M. Guehi-Grant",
    club: "South London Eagles",
    nationality: "ENG",
    age: 24,
    pos: "DEF",
    role: "Sweeper CB",
    ovr: 84,
    potential: 89,
    askingM: 52,
    wageK: 120,
    foilColor: "#D4FF00",
    foilSecondary: "#10B981",
    scoutGrade: "Homegrown A",
    keyStats: { pace: 83, tech: 79, mental: 86, physical: 87 },
  },
];

export interface TransferEvaluation {
  status: "Accepted" | "Counter-Offer" | "Rejected";
  probability: number;
  verdict: string;
  remainingBudgetM: number;
}

export function evaluateTransferOffer(
  target: TransferTarget,
  offerM: number,
  budgetM: number,
): TransferEvaluation {
  if (offerM > budgetM) {
    return {
      status: "Rejected",
      probability: 0,
      verdict: `Exceeds available transfer budget (£${budgetM.toFixed(1)}M). Board blocked the submission.`,
      remainingBudgetM: budgetM,
    };
  }
  const ratio = offerM / target.askingM;
  if (ratio >= 1.0) {
    return {
      status: "Accepted",
      probability: Math.min(99, Math.round(88 + (ratio - 1) * 40)),
      verdict: `${target.club} accepted £${offerM}M immediately! Contract talks unlocked with player agent.`,
      remainingBudgetM: Number((budgetM - offerM).toFixed(1)),
    };
  }
  if (ratio >= 0.88) {
    const prob = Math.round(45 + ((ratio - 0.88) / 0.12) * 38);
    return {
      status: "Counter-Offer",
      probability: prob,
      verdict: `${target.club} are open to talks but want £${Math.ceil(target.askingM * 0.98)}M plus a 10% sell-on clause.`,
      remainingBudgetM: budgetM,
    };
  }
  return {
    status: "Rejected",
    probability: Math.max(5, Math.round(ratio * 35)),
    verdict: `${target.club} dismissed £${offerM}M outright — valuation sits near £${target.askingM}M.`,
    remainingBudgetM: budgetM,
  };
}

export interface CompetitionCardItem {
  id: string;
  name: string;
  shortTag: string;
  stage: string;
  status: string;
  prizeM: string;
  accentA: string;
  accentB: string;
  nextFixture: string;
  boardExpectation: string;
  bracket: { round: string; home: string; away: string; score: string }[];
}

export const COMPETITION_CARDS: CompetitionCardItem[] = [
  {
    id: "prem",
    name: "Premier Division",
    shortTag: "LEAGUE · 1ST",
    stage: "Matchweek 29 of 38",
    status: "68 pts · 2 pts clear",
    prizeM: "£176M TV & Merit",
    accentA: "#D4FF00",
    accentB: "#00E5FF",
    nextFixture: "vs Merseyside Reds (H) · Sun 16:30",
    boardExpectation: "Win the Title",
    bracket: [
      { round: "MW 29", home: "North London FC", away: "Merseyside Reds", score: "Sun 16:30" },
      { round: "MW 30", home: "Midlands Villa", away: "North London FC", score: "Sat 17:30" },
      { round: "MW 31", home: "North London FC", away: "West London Blues", score: "Sun 14:00" },
    ],
  },
  {
    id: "ucl",
    name: "European Champions Cup",
    shortTag: "QUARTER-FINAL",
    stage: "Last 8 · 1st Leg",
    status: "Unbeaten in 8 matches",
    prizeM: "£98M Pool",
    accentA: "#00E5FF",
    accentB: "#6366F1",
    nextFixture: "vs Milano Nerazzurri (A) · Wed 20:00",
    boardExpectation: "Reach Semi-Finals",
    bracket: [
      { round: "QF Leg 1", home: "Milano Nerazzurri", away: "North London FC", score: "Wed 20:00" },
      { round: "QF", home: "Madrid Blancos", away: "Westfalen 09", score: "2 – 1" },
      { round: "QF", home: "Munich Red", away: "Paris Saint-Metro", score: "1 – 1" },
    ],
  },
  {
    id: "facup",
    name: "Football Association Cup",
    shortTag: "SEMI-FINAL",
    stage: "Wembley Semi-Final",
    status: "4 wins · 1 conceded",
    prizeM: "£14M Purse",
    accentA: "#FF2A5F",
    accentB: "#F97316",
    nextFixture: "vs East Manchester (N) · Apr 18",
    boardExpectation: "Reach Final",
    bracket: [
      { round: "SF 1", home: "North London FC", away: "East Manchester", score: "Wembley" },
      { round: "SF 2", home: "Tyneside United", away: "West London Blues", score: "Wembley" },
    ],
  },
  {
    id: "leaguecup",
    name: "Carabao League Trophy",
    shortTag: "CHAMPIONS",
    stage: "Trophy Won · Feb 26",
    status: "Defeated West London 3–1",
    prizeM: "Silverware Secured",
    accentA: "#FBBF24",
    accentB: "#F59E0B",
    nextFixture: "Trophy Display in Club Museum",
    boardExpectation: "Completed",
    bracket: [
      { round: "Final", home: "North London FC", away: "West London Blues", score: "3 – 1 FT" },
      { round: "Semi", home: "North London FC", away: "Tyneside United", score: "4 – 1 Agg" },
    ],
  },
];

export type TrainingFocus = "Pressing Drills" | "Set Pieces" | "Finishing" | "Recovery";

export interface TrainingDaySlot {
  day: string;
  focus: TrainingFocus;
}

export const INITIAL_TRAINING_WEEK: TrainingDaySlot[] = [
  { day: "Mon", focus: "Recovery" },
  { day: "Tue", focus: "Pressing Drills" },
  { day: "Wed", focus: "Finishing" },
  { day: "Thu", focus: "Set Pieces" },
  { day: "Fri", focus: "Pressing Drills" },
  { day: "Sat", focus: "Recovery" },
];

export const TRAINING_FOCUS_CYCLE: TrainingFocus[] = [
  "Pressing Drills",
  "Set Pieces",
  "Finishing",
  "Recovery",
];

export interface TrainingImpactSummary {
  sharpness: number;
  fatigueRisk: number;
  tacticalGain: number;
  verdict: string;
}

export function calculateTrainingImpact(slots: TrainingDaySlot[]): TrainingImpactSummary {
  let intensity = 0;
  let tactical = 0;
  let recoveryDays = 0;

  for (const s of slots) {
    if (s.focus === "Pressing Drills") {
      intensity += 18;
      tactical += 16;
    } else if (s.focus === "Finishing") {
      intensity += 14;
      tactical += 11;
    } else if (s.focus === "Set Pieces") {
      intensity += 10;
      tactical += 15;
    } else {
      intensity -= 12;
      recoveryDays += 1;
    }
  }

  const sharpness = Math.max(68, Math.min(99, 76 + Math.round(tactical * 0.32)));
  const fatigueRisk = Math.max(8, Math.min(92, 22 + intensity));
  const tacticalGain = Math.max(1, Math.min(10, Math.round(tactical / 9)));
  const verdict =
    fatigueRisk >= 65
      ? "Heavy load — add a Recovery day before Sunday kick-off to prevent hamstring knocks."
      : recoveryDays >= 4
        ? "Light schedule — players stay fresh but tactical sharpness will plateau."
        : "Optimal matchweek balance — peak match sharpness with low injury risk.";

  return { sharpness, fatigueRisk, tacticalGain, verdict };
}

export interface KickfeedPost {
  id: string;
  author: string;
  handle: string;
  tag: "Pundit" | "Supporters" | "Press";
  time: string;
  text: string;
  likes: number;
}

export const KICKFEED_POSTS: KickfeedPost[] = [
  {
    id: "k1",
    author: "Sunday Night Studio",
    handle: "@SuperSundayLive",
    tag: "Pundit",
    time: "12m ago",
    text: "North London FC have allowed just 0.71 xGA per game across their last five outings — title-winning defensive metrics.",
    likes: 1420,
  },
  {
    id: "k2",
    author: "Ashburton Terrace",
    handle: "@NorthBankVoices",
    tag: "Supporters",
    time: "28m ago",
    text: "Floodlights on, scarves up, 60,240 packed in for Sunday 16:30. Give Gyokeres-Lind early service and we fly!",
    likes: 892,
  },
  {
    id: "k3",
    author: "Fabrizio Romano Wire",
    handle: "@TransferDesk",
    tag: "Press",
    time: "1h ago",
    text: "Understand scouts from North London FC attended Lisbon Eagles twice this month. Priority midfielder shortlist heating up.",
    likes: 3180,
  },
];
