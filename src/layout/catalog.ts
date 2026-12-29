import type { ColSpan, CustomPageConfig, PageModuleConfig } from "./types";

export type ScreenCategory = "office" | "team" | "youth" | "matches" | "analytics" | "transfers" | "club" | "social" | "world" | "developer";

export interface BuiltInScreenDef {
  key: string;
  label: string;
  category: ScreenCategory;
  icon: string;
  tip: string;
  kind: "screen" | "core-page" | "analytics";
  /** True for wide/dense full screens where putting two side-by-side is usually crowded. */
  large?: boolean;
}

export type ModuleCategory = "widgets" | "analytics" | "core-pages" | "screens";

export interface ModuleDef {
  key: string;
  label: string;
  category: ModuleCategory;
  group: string;
  icon: string;
  tip: string;
  defaultSpan: ColSpan;
  /** True for big full-screen modules so the builder can show a gentle badge. */
  large?: boolean;
  defaultHideHeader?: boolean;
  defaultOpts?: Record<string, unknown>;
}

/**
 * Complete catalog of built-in career screens, analytics sections, and Rust core pages.
 * Used in both in-career and standalone Dev Studio so menus and pages can always be designed.
 */
export const BUILTIN_SCREENS: BuiltInScreenDef[] = [
  // Office
  { key: "home", label: "Home", category: "office", icon: "home", tip: "Today's desk: next match, priority inbox, compact agenda and club pulse", kind: "screen", large: true },
  { key: "location", label: "Location", category: "office", icon: "location", tip: "Where you are right now, club venues, today's meetings and who is here with you", kind: "screen", large: true },
  { key: "schedule", label: "Diary & Schedule", category: "office", icon: "schedule", tip: "Two-week planner, booked meetings and daily routines", kind: "screen", large: true },
  { key: "inbox", label: "Inbox", category: "office", icon: "inbox", tip: "Every message, decision and deadline in one place", kind: "screen", large: true },
  { key: "contacts", label: "Contacts", category: "office", icon: "contacts", tip: "Talk to players, staff, agents, board or press", kind: "screen", large: true },
  { key: "profile", label: "My Profile", category: "office", icon: "profile", tip: "Bio, reputation, career history, trophies, relationships and contract", kind: "screen", large: true },
  { key: "holiday", label: "Holiday", category: "office", icon: "calendar", tip: "Go on holiday and leave staff in charge, or simulate forward in Spectator Mode", kind: "screen", large: true },
  { key: "job", label: "My Job", category: "office", icon: "job", tip: "Decisions waiting for you in your role", kind: "screen" },
  { key: "page:jobs", label: "Job Centre", category: "office", icon: "page:jobs", tip: "Vacancies, job applications and career moves", kind: "core-page" },

  // Team
  { key: "team_overview", label: "Team Overview", category: "team", icon: "team_overview", tip: "Team broadcast overview: readiness, tactical familiarity, cohesion, sharpness, injuries and dressing-room pulse", kind: "screen", large: true },
  { key: "squad", label: "First Team Squad", category: "team", icon: "squad", tip: "Players, fitness, stats and contracts", kind: "screen", large: true },
  { key: "page:medical", label: "Medical Centre", category: "team", icon: "page:medical", tip: "Injuries, physio workload, treatment and return dates", kind: "core-page" },
  { key: "states", label: "Player States", category: "team", icon: "states", tip: "Performance Dynamics: who is lifted or down right now and why", kind: "screen", large: true },
  { key: "page:registration", label: "Registration", category: "team", icon: "page:registration", tip: "Squad registration, homegrown quotas and work permits", kind: "core-page" },
  { key: "page:captaincy", label: "Captaincy & Leaders", category: "team", icon: "staff", tip: "Club captain, vice-captain and set-piece takers", kind: "core-page" },
  { key: "page:discipline", label: "Discipline", category: "team", icon: "page:fairplay", tip: "Code of conduct, fines and disciplinary actions", kind: "core-page" },
  { key: "tactics", label: "Tactics", category: "team", icon: "tactics", tip: "Formation, player roles and team instructions", kind: "screen", large: true },
  { key: "page:style", label: "Style & Identity", category: "team", icon: "tactics", tip: "Club playing style and tactical identity", kind: "core-page" },
  { key: "page:roles", label: "Role Library", category: "team", icon: "tactics", tip: "Tactical role definitions and player fits", kind: "core-page" },
  { key: "page:prep", label: "Match Prep", category: "team", icon: "fixtures", tip: "Pre-match preparation, drills and opponent focus", kind: "core-page" },
  { key: "training", label: "Squad Schedule", category: "team", icon: "training", tip: "Weekly 1-hour squad training & meeting timetable, workload and development", kind: "screen", large: true },
  { key: "page:develop", label: "Development", category: "team", icon: "training", tip: "Individual player development and preferred moves", kind: "core-page" },
  { key: "dynamics", label: "Dynamics", category: "team", icon: "dynamics", tip: "Dressing-room hierarchy, morale, social groups, mentoring and promises", kind: "screen", large: true },

  // Academy
  { key: "academy_overview", label: "Academy Overview", category: "youth", icon: "academy_overview", tip: "Academy summary: youth squad, U21/Reserves, U18s, owned abroad academies and next intake", kind: "screen", large: true },
  { key: "academy", label: "Youth Academy", category: "youth", icon: "academy", tip: "Youth squad, academy coaches, facilities and yearly intake", kind: "screen", large: true },
  { key: "page:u21", label: "U21 / Reserves", category: "youth", icon: "squad", tip: "U21 / Reserves league table, results and senior player availability", kind: "core-page" },
  { key: "page:u18", label: "U18 Squad", category: "youth", icon: "academy", tip: "U18 League table, results, player stats, scholarships and pro contracts", kind: "core-page" },
  { key: "page:youth_comps", label: "Youth Competitions", category: "youth", icon: "cups", tip: "National Youth Cup, Continental Youth League, youth caps and honours", kind: "core-page" },

  // Competitions
  { key: "competitions_overview", label: "Competitions Overview", category: "matches", icon: "competitions_overview", tip: "Summary of competitions your club is involved in, recent/upcoming fixtures and leaders", kind: "screen", large: true },
  { key: "fixtures", label: "Fixtures", category: "matches", icon: "fixtures", tip: "Your matches this season and league rounds", kind: "screen", large: true },
  { key: "calendar", label: "Calendar", category: "matches", icon: "calendar", tip: "Monthly calendar, key dates and reminders", kind: "screen", large: true },
  { key: "page:matchday", label: "Matchday Hub", category: "matches", icon: "fixtures", tip: "Next match preview, mind games and matchday notes", kind: "core-page" },
  { key: "page:preseason", label: "Pre-Season", category: "matches", icon: "page:preseason", tip: "Pre-season camp, friendlies and tour schedule", kind: "core-page" },
  { key: "saved", label: "Saved Replays", category: "matches", icon: "saved", tip: "Saved full matches to rewatch in 2D with stats", kind: "screen" },
  { key: "competitions", label: "Competitions", category: "matches", icon: "competitions", tip: "All Club and National Team competitions with full pages", kind: "screen", large: true },
  { key: "tables", label: "League Tables", category: "matches", icon: "tables", tip: "League tables, top scorers and competition stats", kind: "screen", large: true },
  { key: "cups", label: "Cups & Continental", category: "matches", icon: "cups", tip: "Domestic cup draws and continental league/knockout brackets", kind: "screen", large: true },
  { key: "comp_analysis", label: "Competition Analysis", category: "matches", icon: "comp_analysis", tip: "Opta-style Player, Club and Nation stats across competitions", kind: "screen", large: true },
  { key: "page:referees", label: "Referees", category: "matches", icon: "staff", tip: "Match officials, tendencies and records", kind: "core-page" },

  // Analytics / Data Hub
  { key: "data_overview", label: "Data Overview", category: "analytics", icon: "data_overview", tip: "Data & analytics broadcast overview: xG pulse, live charts, opposition brief, insights and alerts", kind: "screen", large: true },
  { key: "an:dash", label: "Analytics Dashboard", category: "analytics", icon: "an:dash", tip: "Ask the analyst, latest match, pinned panels and alerts", kind: "analytics", large: true },
  { key: "an:match", label: "Match Analysis", category: "analytics", icon: "an:match", tip: "xG timeline, momentum, shot map, pass network and heat maps", kind: "analytics", large: true },
  { key: "an:player", label: "Player Analysis", category: "analytics", icon: "an:player", tip: "Radar, percentiles, form, role fit and workload risk", kind: "analytics", large: true },
  { key: "an:team", label: "Team Analysis", category: "analytics", icon: "an:team", tip: "Style fingerprint, tactic record, pairs and xG table", kind: "analytics", large: true },
  { key: "an:opposition", label: "Opposition Report", category: "analytics", icon: "an:opposition", tip: "Opponent shape, weaknesses, tendencies and head-to-head", kind: "analytics", large: true },
  { key: "an:club", label: "Club & Squad Analytics", category: "analytics", icon: "an:club", tip: "Age vs ability, wage efficiency, transfer ROI and pipeline", kind: "analytics", large: true },
  { key: "an:fsw", label: "FSW Insights", category: "analytics", icon: "an:fsw", tip: "Performance Dynamics states vs results, morale and talk impact", kind: "analytics", large: true },
  { key: "stats", label: "Stat Finder", category: "analytics", icon: "stats", tip: "Notable records, custom question builder and full match log", kind: "screen", large: true },
  { key: "page:analytics", label: "Season Review", category: "analytics", icon: "page:analytics", tip: "Season analytics review and monthly awards", kind: "core-page" },

  // Transfers
  { key: "transfers_overview", label: "Transfers Overview", category: "transfers", icon: "transfers_overview", tip: "Transfers & Scouting overview: budgets, shortlist, active scout assignments and live deals", kind: "screen", large: true },
  { key: "transfers", label: "Transfer Market", category: "transfers", icon: "transfers", tip: "Buy, sell and loan players", kind: "screen", large: true },
  { key: "page:deals", label: "Deal Room", category: "transfers", icon: "transfers", tip: "Active negotiations, wanted list, trials and clauses", kind: "core-page" },
  { key: "page:contracts", label: "Contracts", category: "transfers", icon: "note", tip: "Squad wages, renewals, expiry dates and agents", kind: "core-page" },
  { key: "page:loans", label: "Loan Army", category: "transfers", icon: "page:loans", tip: "Players loaned out, minutes played and recall options", kind: "core-page" },
  { key: "recruitment", label: "Scouting", category: "transfers", icon: "recruitment", tip: "Scouting network, assignments, reports and shortlist", kind: "screen", large: true },

  // Club
  { key: "club_overview", label: "Club Overview", category: "club", icon: "club_overview", tip: "Club summary: club info, finances, staff headcount, facilities and board vision", kind: "screen", large: true },
  { key: "board", label: "Board", category: "club", icon: "board", tip: "Board confidence, objectives, budget requests and job security", kind: "screen", large: true },
  { key: "info", label: "Club Info", category: "club", icon: "info", tip: "Club facts, stadium, colours, crest and key people", kind: "screen" },
  { key: "page:vision", label: "Club Vision", category: "club", icon: "star", tip: "Long-term plan, board philosophy and multi-year aims", kind: "core-page" },
  { key: "page:clubhouse", label: "Clubhouse", category: "club", icon: "club", tip: "Supporters, affiliates, ownership and naming rights", kind: "core-page" },
  { key: "history", label: "History", category: "club", icon: "history", tip: "Past seasons and trophy cabinet", kind: "screen" },
  { key: "club", label: "Finances & Sponsors", category: "club", icon: "club", tip: "Budgets, sponsors, commercial income and tickets", kind: "screen", large: true },
  { key: "page:finances", label: "Financial Statements", category: "club", icon: "club", tip: "Income, spending, debt, TV revenue and projections", kind: "core-page" },
  { key: "page:fairplay", label: "Fair Play (FFP)", category: "club", icon: "page:fairplay", tip: "Financial Fair Play compliance and spending limits", kind: "core-page" },
  { key: "staff", label: "Staff", category: "club", icon: "staff", tip: "Backroom team, specialists, contracts and hiring", kind: "screen", large: true },
  { key: "duties", label: "Responsibilities", category: "club", icon: "staff", tip: "Delegate jobs to staff, spending limits and squad plan", kind: "screen", large: true },
  { key: "page:staffroom", label: "Staffroom", category: "club", icon: "staff", tip: "Coaching courses, licences and backroom briefings", kind: "core-page" },
  { key: "facilities", label: "Facilities", category: "club", icon: "facilities", tip: "Stadium, pitch, training ground, statues and academies", kind: "screen", large: true },

  // Social
  { key: "social_overview", label: "Social Overview", category: "social", icon: "social_overview", tip: "Social & Media overview: breaking news, Kickfeed highlights, Grapevine and Press Room", kind: "screen", large: true },
  { key: "news", label: "News", category: "social", icon: "news", tip: "Match reports, transfer stories, rumours and headlines", kind: "screen", large: true },
  { key: "kickfeed", label: "Kickfeed", category: "social", icon: "kickfeed", tip: "Football social network: players, fans, insiders and polls", kind: "screen", large: true },
  { key: "page:grapevine", label: "Grapevine", category: "social", icon: "page:grapevine", tip: "Dressing-room gossip, nights out and around the club", kind: "core-page" },

  // World
  { key: "world_overview", label: "World Overview", category: "world", icon: "world_overview", tip: "World football overview: other nations' leagues, continental & World Cup tournaments and other competitions", kind: "screen", large: true },
  { key: "page:international", label: "International", category: "world", icon: "group:world", tip: "National teams, world rankings and tournaments", kind: "core-page" },
  { key: "page:world", label: "World Hub", category: "world", icon: "group:world", tip: "Club Elo, coefficients, competition rules, nations and glossary", kind: "core-page" },
  { key: "page:awards", label: "Awards", category: "world", icon: "cups", tip: "Player of the season, Team of the season and honours", kind: "core-page" },
  { key: "companies", label: "Companies", category: "world", icon: "companies", tip: "Sponsor companies, kit makers and commercial partners", kind: "screen" },
  { key: "people", label: "Who Knows What", category: "world", icon: "people", tip: "What people around the game know and think", kind: "screen" },
  { key: "page:speed", label: "Game Speed", category: "world", icon: "bolt", tip: "Simulation speed, detail level and archival settings", kind: "core-page" },
  { key: "editor", label: "Database Editor", category: "world", icon: "editor", tip: "Edit clubs, players, kits, crests, cities and the world database", kind: "screen", large: true },

  // Developer
  { key: "devstudio", label: "Developer Studio", category: "developer", icon: "devstudio", tip: "Inspect and tune simulation parameters, layouts, presets and test bench", kind: "screen", large: true },
];

export const SCREEN_BY_KEY: Record<string, BuiltInScreenDef> = Object.fromEntries(
  BUILTIN_SCREENS.map((s) => [s.key, s]),
);

/** Compact dashboard widgets built specifically to compose clean custom pages. */
export const WIDGET_MODULES: ModuleDef[] = [
  {
    key: "widget:greeting",
    label: "Greeting & Desk Header",
    category: "widgets",
    group: "Office",
    icon: "home",
    tip: "Greeting banner with date, club, league rank and live diary location shortcut",
    defaultSpan: 12,
    defaultHideHeader: true,
  },
  {
    key: "widget:next_match",
    label: "Next Match",
    category: "widgets",
    group: "Matches",
    icon: "fixtures",
    tip: "Upcoming fixture card with crests, venue, kick-off time and Tactics / Match Prep links",
    defaultSpan: 6,
    defaultHideHeader: true,
  },
  {
    key: "widget:actions",
    label: "Needs Your Attention",
    category: "widgets",
    group: "Office",
    icon: "bolt",
    tip: "Priority action checklist: waiting press conferences, live meetings and inbox decisions",
    defaultSpan: 6,
    defaultHideHeader: true,
  },
  {
    key: "widget:inbox_priority",
    label: "Priority Inbox",
    category: "widgets",
    group: "Office",
    icon: "inbox",
    tip: "Compact feed of unread messages with one-click jump to Inbox",
    defaultSpan: 6,
    defaultHideHeader: true,
    defaultOpts: { limit: 5 },
  },
  {
    key: "widget:diary_today",
    label: "Today's Diary",
    category: "widgets",
    group: "Office",
    icon: "schedule",
    tip: "Current location, people nearby and upcoming scheduled meetings today",
    defaultSpan: 6,
    defaultHideHeader: true,
    defaultOpts: { limit: 4 },
  },
  {
    key: "widget:league_mini",
    label: "League Table Snapshot",
    category: "widgets",
    group: "Matches",
    icon: "tables",
    tip: "Compact standings snippet around your club or top of the table",
    defaultSpan: 6,
    defaultHideHeader: true,
    defaultOpts: { rows: 6, around: true },
  },
  {
    key: "widget:club_pulse",
    label: "Club Pulse (Board & Finances)",
    category: "widgets",
    group: "Club",
    icon: "board",
    tip: "Board confidence meter, league target, club balance and recent 5-match form",
    defaultSpan: 6,
    defaultHideHeader: true,
  },
  {
    key: "widget:recent_form",
    label: "Recent Matches & Form",
    category: "widgets",
    group: "Matches",
    icon: "history",
    tip: "Recent results list with W/D/L badges and clickable match detail links",
    defaultSpan: 6,
    defaultHideHeader: true,
    defaultOpts: { limit: 5 },
  },
  {
    key: "widget:open_chats",
    label: "Open Chats",
    category: "widgets",
    group: "Office",
    icon: "contacts",
    tip: "Quick list of currently open conversations with players, staff or press",
    defaultSpan: 4,
    defaultHideHeader: true,
  },
  {
    key: "widget:quick_links",
    label: "Quick Shortcuts",
    category: "widgets",
    group: "Utilities",
    icon: "bookmark",
    tip: "Customizable button strip to jump to your favorite screens or custom pages",
    defaultSpan: 6,
    defaultHideHeader: true,
    defaultOpts: {
      links: [
        { target: "squad", label: "Squad" },
        { target: "tactics", label: "Tactics" },
        { target: "training", label: "Squad Schedule" },
        { target: "transfers", label: "Transfers" },
      ],
    },
  },
  {
    key: "widget:notes",
    label: "Notes / Section Card",
    category: "widgets",
    group: "Utilities",
    icon: "note",
    tip: "Custom heading, checklist or notes card to organize any page",
    defaultSpan: 6,
    defaultHideHeader: true,
    defaultOpts: {
      heading: "Manager Notes",
      body: "Track matchday plans, transfer targets, or tactical reminders here.",
      tone: "default",
    },
  },
];

/** Live Data Hub / Analytics modules. */
export const ANALYTICS_MODULES: ModuleDef[] = [
  {
    key: "analytics:summary",
    label: "Analytics Summary",
    category: "analytics",
    group: "Data Hub",
    icon: "an:dash",
    tip: "Latest match summary & headline metric tiles from the Data Hub",
    defaultSpan: 12,
    defaultHideHeader: true,
  },
  {
    key: "analytics:pins",
    label: "Pinned Analytics Charts",
    category: "analytics",
    group: "Data Hub",
    icon: "an:match",
    tip: "All charts you pinned across the Analytics screens, updated after every match",
    defaultSpan: 12,
    defaultHideHeader: true,
  },
  {
    key: "analytics:alerts",
    label: "Analyst Alerts Watch",
    category: "analytics",
    group: "Data Hub",
    icon: "an:fsw",
    tip: "Active post-match alert watches for form drops, xG dips and workload",
    defaultSpan: 6,
    defaultHideHeader: true,
  },
  {
    key: "analytics:ask",
    label: "Ask the Analyst",
    category: "analytics",
    group: "Data Hub",
    icon: "stats",
    tip: "Natural-language analyst question box with instant charts and answers",
    defaultSpan: 12,
    defaultHideHeader: true,
  },
];

/** Rust-driven core pages embeddable as modules. */
export const CORE_PAGE_MODULES: ModuleDef[] = BUILTIN_SCREENS.filter((s) => s.kind === "core-page").map((s) => ({
  key: s.key, // already starts with `page:`
  label: s.label,
  category: "core-pages" as const,
  group: capitalize(s.category),
  icon: s.icon,
  tip: s.tip,
  defaultSpan: 12,
}));

/** Full React career screens embeddable as modules (excluding DevStudio/Editor/Home recursion). */
export const SCREEN_MODULES: ModuleDef[] = BUILTIN_SCREENS.filter(
  (s) => (s.kind === "screen" || s.kind === "analytics") && s.key !== "home" && s.key !== "devstudio" && s.key !== "editor",
).map((s) => ({
  key: `screen:${s.key}`,
  label: s.label,
  category: "screens" as const,
  group: capitalize(s.category),
  icon: s.icon,
  tip: s.tip,
  defaultSpan: 12,
  large: s.large ?? true,
}));

export const ALL_MODULES: ModuleDef[] = [
  ...WIDGET_MODULES,
  ...ANALYTICS_MODULES,
  ...CORE_PAGE_MODULES,
  ...SCREEN_MODULES,
];

export const MODULE_BY_KEY: Record<string, ModuleDef> = Object.fromEntries(
  ALL_MODULES.map((m) => [m.key, m]),
);

function capitalize(s: string) {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Generate a unique short ID for menus, sub-menus, items, pages, tabs, or modules. */
export function makeId(prefix: string): string {
  const rand = Math.random().toString(36).slice(2, 7);
  return `${prefix}_${Date.now().toString(36).slice(-4)}${rand}`;
}

export function slugify(text: string): string {
  const s = text
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return s || `page-${Math.random().toString(36).slice(2, 6)}`;
}

export function createModuleInstance(moduleKey: string, overrides?: Partial<PageModuleConfig>): PageModuleConfig {
  const def = MODULE_BY_KEY[moduleKey];
  return {
    id: makeId("mod"),
    moduleKey,
    colSpan: overrides?.colSpan ?? def?.defaultSpan ?? 6,
    title: overrides?.title,
    hideHeader: overrides?.hideHeader ?? def?.defaultHideHeader ?? false,
    compact: overrides?.compact ?? false,
    maxHeight: overrides?.maxHeight ?? null,
    opts: overrides?.opts ?? (def?.defaultOpts ? JSON.parse(JSON.stringify(def.defaultOpts)) : undefined),
  };
}

export interface PageTemplate {
  id: string;
  name: string;
  description: string;
  build: (id: string, title: string) => CustomPageConfig;
}

export const PAGE_TEMPLATES: PageTemplate[] = [
  {
    id: "blank",
    name: "Blank Canvas",
    description: "Empty page ready for any widgets or modules you pick.",
    build: (id, title) => ({
      id,
      title,
      subtitle: "",
      icon: "grid",
      tip: `Custom page: ${title}`,
      gap: "md",
      tabs: [{ id: makeId("tab"), label: "Overview", modules: [] }],
    }),
  },
  {
    id: "matchday",
    name: "Matchday Command",
    description: "Next match, action items, mini league table, recent form and quick links.",
    build: (id, title) => ({
      id,
      title,
      subtitle: "Everything you need leading into kickoff.",
      icon: "fixtures",
      tip: `Custom page: ${title}`,
      gap: "md",
      tabs: [
        {
          id: makeId("tab"),
          label: "Overview",
          modules: [
            createModuleInstance("widget:next_match", { colSpan: 6 }),
            createModuleInstance("widget:actions", { colSpan: 6 }),
            createModuleInstance("widget:league_mini", { colSpan: 6, opts: { rows: 6, around: true } }),
            createModuleInstance("widget:recent_form", { colSpan: 6, opts: { limit: 5 } }),
            createModuleInstance("widget:quick_links", {
              colSpan: 12,
              opts: {
                links: [
                  { target: "tactics", label: "Tactics" },
                  { target: "page:prep", label: "Match Prep" },
                  { target: "page:medical", label: "Medical" },
                  { target: "an:opposition", label: "Opposition Report" },
                ],
              },
            }),
          ],
        },
      ],
    }),
  },
  {
    id: "desk",
    name: "2-Column Executive Desk",
    description: "Priority inbox, today's diary, club pulse and league snapshot.",
    build: (id, title) => ({
      id,
      title,
      subtitle: "Daily manager briefing.",
      icon: "home",
      tip: `Custom page: ${title}`,
      gap: "md",
      tabs: [
        {
          id: makeId("tab"),
          label: "Briefing",
          modules: [
            createModuleInstance("widget:inbox_priority", { colSpan: 6, opts: { limit: 6 } }),
            createModuleInstance("widget:club_pulse", { colSpan: 6 }),
            createModuleInstance("widget:diary_today", { colSpan: 6, opts: { limit: 5 } }),
            createModuleInstance("widget:league_mini", { colSpan: 6, opts: { rows: 6, around: true } }),
          ],
        },
      ],
    }),
  },
  {
    id: "analytics",
    name: "Data Hub Command",
    description: "Ask the analyst, summary tiles, pinned charts and alerts.",
    build: (id, title) => ({
      id,
      title,
      subtitle: "Live data and match intelligence.",
      icon: "an:dash",
      tip: `Custom page: ${title}`,
      gap: "md",
      tabs: [
        {
          id: makeId("tab"),
          label: "Dashboard",
          modules: [
            createModuleInstance("analytics:ask", { colSpan: 12 }),
            createModuleInstance("analytics:summary", { colSpan: 12 }),
            createModuleInstance("analytics:alerts", { colSpan: 6 }),
            createModuleInstance("widget:recent_form", { colSpan: 6 }),
            createModuleInstance("analytics:pins", { colSpan: 12 }),
          ],
        },
      ],
    }),
  },
  {
    id: "tabbed",
    name: "Multi-Tab Workspace",
    description: "Two clean tabs (Overview + Detail) to keep big modules cleanly separated.",
    build: (id, title) => ({
      id,
      title,
      subtitle: "Organized into clean tabs.",
      icon: "layers",
      tip: `Custom page: ${title}`,
      gap: "md",
      tabs: [
        {
          id: makeId("tab"),
          label: "Overview",
          modules: [
            createModuleInstance("widget:next_match", { colSpan: 6 }),
            createModuleInstance("widget:club_pulse", { colSpan: 6 }),
            createModuleInstance("widget:notes", { colSpan: 12 }),
          ],
        },
        {
          id: makeId("tab"),
          label: "Details",
          modules: [createModuleInstance("page:medical", { colSpan: 12 })],
        },
      ],
    }),
  },
];
