import { createModuleInstance, makeId } from "./catalog";
import {
  LAYOUT_SCHEMA_VERSION,
  type ColSpan,
  type CustomPageConfig,
  type CustomPageTabConfig,
  type LayoutConfig,
  type LayoutPreset,
  type MenuEntryConfig,
  type MenuGroupConfig,
  type MenuItemConfig,
  type PageModuleConfig,
  type ShellConfig,
} from "./types";

export const DEFAULT_SHELL: ShellConfig = {
  layoutMode: "inherit",
  sidebarWidth: 216,
  menuMode: "inherit",
  showClubBrand: true,
  showSearch: true,
  showPins: true,
  showSidebarStats: true,
  showSidebarTools: true,
  showMenuModeSwitch: true,
  showHeaderHistory: true,
  showHeaderSubtitle: true,
  showHeaderSave: true,
  showHeaderDate: true,
  showLocationBar: true,
  contentDensity: "normal",
  contentMaxWidth: null,
  cardRadius: 6,
  accentOverride: "",
  sidebarBgOverride: "",
};

function item(
  id: string,
  target: string,
  label: string,
  icon: string,
  tip: string,
  subtabs?: { target: string; label?: string }[],
): MenuItemConfig {
  return {
    kind: "item",
    id,
    target,
    label,
    icon,
    tip,
    subtabs: subtabs && subtabs.length > 0 ? subtabs : undefined,
  };
}

/** Exact replica of the stock 8-pillar career menu from nav.ts. */
export function createDefaultMenus(): MenuGroupConfig[] {
  return [
    {
      id: "office",
      label: "Portal",
      icon: "home",
      tip: "Current location desk, daily schedule & meetings, inbox, contacts and your career",
      items: [
        item("office-home", "home", "Home", "home", "Today's desk: next match, priority actions, inbox highlights, compact agenda and club pulse"),
        item("office-location", "location", "Location", "location", "Where you are right now, club venues, today's meetings and who is here with you"),
        item("office-schedule", "schedule", "Diary & Schedule", "schedule", "Two-week planner, booked meetings and daily routines"),
        item("office-inbox", "inbox", "Inbox", "inbox", "Every message, decision and deadline in one place"),
        item("office-people", "contacts", "People & Talk", "contacts", "Talk to players, staff, agents, board or press"),
        item(
          "office-career",
          "job",
          "My Career",
          "profile",
          "Your manager profile, holiday, role decisions and the Job Centre",
          [
            { target: "job", label: "My Job" },
            { target: "profile", label: "Profile" },
            { target: "holiday", label: "Holiday" },
            { target: "page:jobs", label: "Job Centre" },
          ],
        ),
      ],
    },
    {
      id: "team",
      label: "Team",
      icon: "squad",
      tip: "First-team overview, squad, tactics, training and dressing room dynamics",
      items: [
        item("team-overview", "team_overview", "Overview", "team_overview", "Team broadcast overview: readiness, tactical familiarity, cohesion, sharpness, injuries and dressing-room pulse"),
        item(
          "team-squad",
          "squad",
          "Squad",
          "squad",
          "First-team squad, medical room, player states, registration, captaincy and discipline",
          [
            { target: "squad", label: "First Team" },
            { target: "page:medical", label: "Medical" },
            { target: "states", label: "Player States" },
            { target: "page:registration", label: "Registration" },
            { target: "page:captaincy", label: "Captaincy" },
            { target: "page:discipline", label: "Discipline" },
          ],
        ),
        item(
          "team-tactics",
          "tactics",
          "Tactics",
          "tactics",
          "Formation, player roles, playing style and pre-match preparation",
          [
            { target: "tactics", label: "Pitch & Shape" },
            { target: "page:style", label: "Style & Identity" },
            { target: "page:roles", label: "Role Library" },
            { target: "page:prep", label: "Match Prep" },
          ],
        ),
        item(
          "team-training",
          "training",
          "Squad Schedule",
          "training",
          "Weekly 1-hour squad training & meeting timetable, workload and individual player development",
          [
            { target: "training", label: "Weekly Timetable" },
            { target: "page:develop", label: "Development" },
          ],
        ),
        item("team-dynamics", "dynamics", "Dynamics", "dynamics", "Dressing-room hierarchy, morale, social groups, mentoring, promises and Free Will pulse"),
      ],
    },
    {
      id: "youth",
      label: "Academy",
      icon: "academy",
      tip: "Academy overview, youth squad, U21/Reserves, U18 squad, owned abroad academies and youth competitions",
      items: [
        item("youth-overview", "academy_overview", "Overview", "academy_overview", "Academy broadcast overview: youth pipeline, U21/Reserves, U18s, owned abroad academies and next intake"),
        item("youth-academy", "academy", "Youth Academy", "academy", "Youth squad, academy coaches, facilities and yearly intake"),
        item("youth-u21", "page:u21", "U21 / Reserves", "squad", "U21 / Reserves league table, results and senior player availability"),
        item("youth-u18", "page:u18", "U18 Squad", "academy", "U18 League table, results, player stats, scholarships and pro contracts"),
        item("youth-comps", "page:youth_comps", "Youth Competitions", "cups", "National Youth Cup, Continental Youth League, youth caps and honours"),
      ],
    },
    {
      id: "matches",
      label: "Competitions",
      icon: "competitions",
      tip: "Club competitions overview, fixtures & calendar, tables, cups and analysis",
      items: [
        item("matches-overview", "competitions_overview", "Overview", "competitions_overview", "Club competitions overview: active league & cup campaigns, fixture run, leaders and Data snapshot"),
        item(
          "matches-fixtures",
          "fixtures",
          "Fixtures & Calendar",
          "fixtures",
          "Season fixtures, monthly calendar, matchday hub, pre-season and saved replays",
          [
            { target: "fixtures", label: "Fixtures" },
            { target: "calendar", label: "Calendar" },
            { target: "page:matchday", label: "Matchday" },
            { target: "page:preseason", label: "Pre-Season" },
            { target: "saved", label: "Saved Replays" },
          ],
        ),
        item(
          "matches-competitions",
          "competitions",
          "Competitions",
          "competitions",
          "All Club & National competitions, league tables, cups, analysis and referees",
          [
            { target: "competitions", label: "All Competitions" },
            { target: "tables", label: "League Tables" },
            { target: "cups", label: "Cups & Continental" },
            { target: "comp_analysis", label: "Analysis" },
            { target: "page:referees", label: "Referees" },
          ],
        ),
      ],
    },
    {
      id: "analytics",
      label: "Data",
      icon: "an:dash",
      tip: "Data overview, match/player/team/opposition analytics, FSW Insights, Stat Finder and alerts",
      items: [
        item("data-overview", "data_overview", "Overview", "data_overview", "Data & analytics broadcast overview: xG pulse, live charts, next opposition brief, insights and alerts"),
        item(
          "data-match-team",
          "an:match",
          "Match & Team",
          "an:team",
          "Match xG timelines, shot maps, pass networks, tactical style fingerprint and opposition reports",
          [
            { target: "an:match", label: "Match" },
            { target: "an:team", label: "Team" },
            { target: "an:opposition", label: "Opposition" },
          ],
        ),
        item(
          "data-player-squad",
          "an:player",
          "Player & Squad",
          "an:player",
          "Player radars & percentiles, club/squad efficiency, transfer ROI and FSW Insights",
          [
            { target: "an:player", label: "Player" },
            { target: "an:club", label: "Club & Squad" },
            { target: "an:fsw", label: "FSW Insights" },
          ],
        ),
        item(
          "data-statfinder",
          "stats",
          "Stat Finder",
          "stats",
          "Notable records, custom question builder, match log and season analytics review",
          [
            { target: "stats", label: "Stat Finder" },
            { target: "page:analytics", label: "Season Review" },
          ],
        ),
        item("data-dashboard", "an:dash", "Dashboard", "an:dash", "Ask the analyst in plain words, manage automated alerts and arrange pinned panels"),
      ],
    },
    {
      id: "transfers",
      label: "Transfers",
      icon: "transfers",
      tip: "Transfer & scouting overview, market & bids, deal room, contracts and loans",
      items: [
        item("transfers-overview", "transfers_overview", "Overview", "transfers_overview", "Transfers & Scouting overview: budgets, shortlist, active scout assignments, live deals and recruitment KPIs"),
        item(
          "transfers-main",
          "transfers",
          "Transfers",
          "transfers",
          "Transfer market, active deal room, squad contracts and loan army",
          [
            { target: "transfers", label: "Market & Bids" },
            { target: "page:deals", label: "Deal Room" },
            { target: "page:contracts", label: "Contracts" },
            { target: "page:loans", label: "Loans" },
          ],
        ),
        item("transfers-scouting", "recruitment", "Scouting", "recruitment", "Scouting network, assignments, reports, shortlist and recruitment meeting"),
      ],
    },
    {
      id: "club",
      label: "Club",
      icon: "club",
      tip: "Club overview, board & club info, finances & FFP, staff responsibilities and facilities",
      items: [
        item("club-overview", "club_overview", "Overview", "club_overview", "Club overview: club profile, finances, staff headcount, facilities health and board vision"),
        item(
          "club-board",
          "board",
          "Club & Board",
          "board",
          "Board confidence, objectives, club overview, long-term vision, clubhouse and history",
          [
            { target: "board", label: "Board" },
            { target: "info", label: "Club Info" },
            { target: "page:vision", label: "Vision" },
            { target: "page:clubhouse", label: "Clubhouse" },
            { target: "history", label: "History" },
          ],
        ),
        item(
          "club-finances",
          "club",
          "Finances",
          "club",
          "Budgets, sponsors, commercial income, financial statements and Fair Play",
          [
            { target: "club", label: "Overview & Sponsors" },
            { target: "page:finances", label: "Finances" },
            { target: "page:fairplay", label: "Fair Play" },
          ],
        ),
        item(
          "club-staff",
          "staff",
          "Staff",
          "staff",
          "Backroom team, staff responsibilities/delegation and coaching courses",
          [
            { target: "staff", label: "Staff List" },
            { target: "duties", label: "Responsibilities" },
            { target: "page:staffroom", label: "Staffroom" },
          ],
        ),
        item("club-facilities", "facilities", "Facilities", "facilities", "Stadium, pitch, training ground, statues, foreign academies and upgrades"),
      ],
    },
    {
      id: "social",
      label: "Social",
      icon: "group:social",
      tip: "Social overview, News, Kickfeed, Grapevine and Press Room",
      items: [
        item("social-overview", "social_overview", "Overview", "social_overview", "Social & Media overview: breaking news, Kickfeed highlights, fan sentiment, Grapevine and Press Room"),
        item("social-news", "news", "News", "news", "Match reports, transfer stories, rumours and headlines"),
        item("social-kickfeed", "kickfeed", "Kickfeed", "kickfeed", "Football social network: players, fans, insiders, polls and your posts"),
        item("social-grapevine", "page:grapevine", "Grapevine", "page:grapevine", "Dressing-room chatter, whispers and behind-the-scenes rumours around the club"),
      ],
    },
    {
      id: "world",
      label: "World",
      icon: "group:world",
      tip: "World overview, other nations' competitions, continental & World Cup tournaments, awards and tools",
      items: [
        item("world-overview", "world_overview", "Overview", "world_overview", "World football overview: other nations' competitions, continental & World Cup tournaments and other competitions"),
        item("world-international", "page:international", "International", "cups", "International competitions, World Cup, continental championships and national teams"),
        item(
          "world-hub",
          "page:world",
          "World & Awards",
          "group:world",
          "World Hub (go on holiday, rules & nations), awards, sponsor companies and simulation speed",
          [
            { target: "page:world", label: "World Hub" },
            { target: "page:awards", label: "Awards" },
            { target: "companies", label: "Companies" },
            { target: "people", label: "Who Knows What" },
            { target: "page:speed", label: "Game Speed" },
          ],
        ),
        item(
          "world-editor",
          "editor",
          "Editor",
          "editor",
          "Edit clubs, players, kits, crests, cities and the world database",
          [
            { target: "editor", label: "Database Editor" },
            { target: "devstudio", label: "Developer Studio" },
          ],
        ),
      ],
    },
  ];
}

/** Editable copy of the 3-zone "Today's Desk" Home screen. */
export function createDefaultHomePage(): CustomPageConfig {
  return {
    id: "home",
    title: "Home",
    subtitle: "Today's Desk",
    icon: "home",
    tip: "Customizable manager home desk",
    gap: "md",
    tabs: [
      {
        id: "home-main",
        label: "Today's Desk",
        modules: [
          { ...createModuleInstance("widget:greeting", { colSpan: 12 }), id: "home-greeting" },
          { ...createModuleInstance("widget:next_match", { colSpan: 6 }), id: "home-next-match" },
          { ...createModuleInstance("widget:actions", { colSpan: 6 }), id: "home-actions" },
          { ...createModuleInstance("widget:inbox_priority", { colSpan: 6, opts: { limit: 4 } }), id: "home-inbox" },
          { ...createModuleInstance("widget:league_mini", { colSpan: 6, opts: { rows: 5, around: true } }), id: "home-table" },
          { ...createModuleInstance("widget:diary_today", { colSpan: 6, opts: { limit: 3 } }), id: "home-diary" },
          { ...createModuleInstance("widget:club_pulse", { colSpan: 6 }), id: "home-pulse" },
          { ...createModuleInstance("widget:open_chats", { colSpan: 6 }), id: "home-chats" },
        ],
      },
    ],
  };
}

export function createDefaultLayout(): LayoutConfig {
  return {
    version: LAYOUT_SCHEMA_VERSION,
    name: "Game Default",
    menus: createDefaultMenus(),
    pages: {
      home: createDefaultHomePage(),
    },
    customizeHome: false,
    shell: { ...DEFAULT_SHELL },
  };
}

export function cloneLayout(layout: LayoutConfig): LayoutConfig {
  return JSON.parse(JSON.stringify(layout)) as LayoutConfig;
}

const VALID_SPANS: ColSpan[] = [3, 4, 6, 8, 9, 12];

function clampSpan(v: unknown): ColSpan {
  const n = Number(v);
  return (VALID_SPANS.includes(n as ColSpan) ? n : 6) as ColSpan;
}

function normalizeModule(raw: unknown): PageModuleConfig | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  if (typeof r.moduleKey !== "string" || !r.moduleKey.trim()) return null;
  return {
    id: typeof r.id === "string" && r.id ? r.id : makeId("mod"),
    moduleKey: r.moduleKey,
    colSpan: clampSpan(r.colSpan),
    title: typeof r.title === "string" && r.title.trim() ? r.title : undefined,
    hideHeader: typeof r.hideHeader === "boolean" ? r.hideHeader : false,
    compact: typeof r.compact === "boolean" ? r.compact : false,
    maxHeight: typeof r.maxHeight === "number" && r.maxHeight >= 120 ? Math.min(2000, Math.round(r.maxHeight)) : null,
    opts: r.opts && typeof r.opts === "object" && !Array.isArray(r.opts) ? (r.opts as Record<string, unknown>) : undefined,
  };
}

function normalizeTab(raw: unknown, idx: number): CustomPageTabConfig {
  const r = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {};
  const modules = Array.isArray(r.modules)
    ? r.modules.map(normalizeModule).filter((m): m is PageModuleConfig => !!m)
    : [];
  return {
    id: typeof r.id === "string" && r.id ? r.id : makeId("tab"),
    label: typeof r.label === "string" && r.label.trim() ? r.label : `Tab ${idx + 1}`,
    modules,
  };
}

function normalizePage(id: string, raw: unknown): CustomPageConfig | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const tabsRaw = Array.isArray(r.tabs) ? r.tabs : [];
  const tabs = tabsRaw.length > 0 ? tabsRaw.map(normalizeTab) : [{ id: makeId("tab"), label: "Overview", modules: [] }];
  const gap = r.gap === "sm" || r.gap === "md" || r.gap === "lg" ? r.gap : "md";
  return {
    id,
    title: typeof r.title === "string" && r.title.trim() ? r.title : id,
    subtitle: typeof r.subtitle === "string" ? r.subtitle : undefined,
    icon: typeof r.icon === "string" && r.icon ? r.icon : "grid",
    tip: typeof r.tip === "string" ? r.tip : undefined,
    gap,
    tabs,
  };
}

function normalizeMenuItem(raw: unknown): MenuItemConfig | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  if (typeof r.target !== "string" || !r.target.trim()) return null;
  const subtabs = Array.isArray(r.subtabs)
    ? r.subtabs
        .filter((s): s is Record<string, unknown> => !!s && typeof s === "object" && typeof (s as Record<string, unknown>).target === "string")
        .map((s) => ({
          target: String(s.target),
          label: typeof s.label === "string" && s.label.trim() ? s.label : undefined,
          hidden: typeof s.hidden === "boolean" ? s.hidden : undefined,
        }))
    : undefined;
  return {
    kind: "item",
    id: typeof r.id === "string" && r.id ? r.id : makeId("itm"),
    target: r.target,
    label: typeof r.label === "string" && r.label.trim() ? r.label : undefined,
    icon: typeof r.icon === "string" && r.icon ? r.icon : undefined,
    tip: typeof r.tip === "string" ? r.tip : undefined,
    hidden: typeof r.hidden === "boolean" ? r.hidden : undefined,
    subtabs: subtabs && subtabs.length > 0 ? subtabs : undefined,
  };
}

function normalizeMenuEntry(raw: unknown): MenuEntryConfig | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  if (r.kind === "submenu") {
    const items = Array.isArray(r.items)
      ? r.items.map(normalizeMenuItem).filter((i): i is MenuItemConfig => !!i)
      : [];
    return {
      kind: "submenu",
      id: typeof r.id === "string" && r.id ? r.id : makeId("sub"),
      label: typeof r.label === "string" && r.label.trim() ? r.label : "Sub-menu",
      icon: typeof r.icon === "string" && r.icon ? r.icon : "folder",
      tip: typeof r.tip === "string" ? r.tip : undefined,
      hidden: typeof r.hidden === "boolean" ? r.hidden : undefined,
      defaultOpen: typeof r.defaultOpen === "boolean" ? r.defaultOpen : false,
      items,
    };
  }
  return normalizeMenuItem(raw);
}

function normalizeMenuGroup(raw: unknown, idx: number): MenuGroupConfig | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const items = Array.isArray(r.items)
    ? r.items.map(normalizeMenuEntry).filter((e): e is MenuEntryConfig => !!e)
    : [];
  return {
    id: typeof r.id === "string" && r.id ? r.id : `group_${idx}`,
    label: typeof r.label === "string" && r.label.trim() ? r.label : `Menu ${idx + 1}`,
    icon: typeof r.icon === "string" && r.icon ? r.icon : "grid",
    tip: typeof r.tip === "string" ? r.tip : "",
    hidden: typeof r.hidden === "boolean" ? r.hidden : undefined,
    items,
  };
}

function normalizeShell(raw: unknown): ShellConfig {
  const s = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {};
  const layoutMode =
    s.layoutMode === "classic" ||
    s.layoutMode === "topbar" ||
    s.layoutMode === "compact" ||
    s.layoutMode === "mirror" ||
    s.layoutMode === "comfort"
      ? s.layoutMode
      : "inherit";
  const menuMode = s.menuMode === "simple" || s.menuMode === "full" ? s.menuMode : "inherit";
  const contentDensity =
    s.contentDensity === "compact" || s.contentDensity === "comfortable" ? s.contentDensity : "normal";
  const sidebarWidth =
    typeof s.sidebarWidth === "number" && Number.isFinite(s.sidebarWidth)
      ? Math.max(170, Math.min(340, Math.round(s.sidebarWidth)))
      : DEFAULT_SHELL.sidebarWidth;
  const cardRadius =
    typeof s.cardRadius === "number" && Number.isFinite(s.cardRadius)
      ? Math.max(0, Math.min(18, Math.round(s.cardRadius)))
      : DEFAULT_SHELL.cardRadius;
  const contentMaxWidth =
    typeof s.contentMaxWidth === "number" && Number.isFinite(s.contentMaxWidth) && s.contentMaxWidth >= 800
      ? Math.min(2400, Math.round(s.contentMaxWidth))
      : null;

  const bool = (k: keyof ShellConfig, def: boolean) => (typeof s[k] === "boolean" ? (s[k] as boolean) : def);
  const hex = (v: unknown) => (typeof v === "string" && /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(v.trim()) ? v.trim() : "");

  return {
    layoutMode,
    sidebarWidth,
    menuMode,
    showClubBrand: bool("showClubBrand", true),
    showSearch: bool("showSearch", true),
    showPins: bool("showPins", true),
    showSidebarStats: bool("showSidebarStats", true),
    showSidebarTools: bool("showSidebarTools", true),
    showMenuModeSwitch: bool("showMenuModeSwitch", true),
    showHeaderHistory: bool("showHeaderHistory", true),
    showHeaderSubtitle: bool("showHeaderSubtitle", true),
    showHeaderSave: bool("showHeaderSave", true),
    showHeaderDate: bool("showHeaderDate", true),
    showLocationBar: bool("showLocationBar", true),
    contentDensity,
    contentMaxWidth,
    cardRadius,
    accentOverride: hex(s.accentOverride),
    sidebarBgOverride: hex(s.sidebarBgOverride),
  };
}

function menuHasAnyTarget(menus: MenuGroupConfig[], targets: Set<string>): boolean {
  for (const g of menus) {
    for (const e of g.items) {
      if (e.kind === "submenu") {
        for (const it of e.items) {
          if (targets.has(it.target) || it.subtabs?.some((st) => targets.has(st.target))) return true;
        }
      } else {
        if (targets.has(e.target) || e.subtabs?.some((st) => targets.has(st.target))) return true;
      }
    }
  }
  return false;
}

/**
 * Defensively normalizes any loaded or imported JSON into a valid `LayoutConfig`.
 * Never throws and always guarantees valid menus, pages, and shell settings.
 */
export function normalizeLayout(raw: unknown): LayoutConfig {
  const def = createDefaultLayout();
  if (!raw || typeof raw !== "object") return def;
  const r = raw as Record<string, unknown>;
  const rawVersion = typeof r.version === "number" ? r.version : 1;
  let menus = Array.isArray(r.menus)
    ? r.menus.map(normalizeMenuGroup).filter((g): g is MenuGroupConfig => !!g)
    : def.menus;

  // v1 -> v2: introduce dedicated Academy & Reserves group if the layout doesn't place the new youth pages yet.
  if (rawVersion < 2 && menus.length > 0 && !menus.some((g) => g.id === "youth")) {
    const youthTargets = new Set(["page:u21", "page:u18", "page:youth_comps"]);
    if (!menuHasAnyTarget(menus, youthTargets)) {
      const defYouth = def.menus.find((g) => g.id === "youth");
      if (defYouth) {
        menus = menus.map((g) =>
          g.id === "team"
            ? {
                ...g,
                items: g.items.filter((e) => !(e.kind === "item" && e.id === "team-academy" && e.target === "academy")),
              }
            : g,
        );
        const teamIdx = menus.findIndex((g) => g.id === "team");
        const insertAt = teamIdx >= 0 ? teamIdx + 1 : Math.min(2, menus.length);
        menus.splice(insertAt, 0, defYouth);
      }
    }
  }

  // v2 -> v3: rename Academy & Matches, introduce Social pillar, and prepend category Overview pages.
  if (rawVersion < 3 && menus.length > 0) {
    const overviewByGroup: Record<string, string> = {
      team: "team_overview",
      youth: "academy_overview",
      matches: "competitions_overview",
      transfers: "transfers_overview",
      club: "club_overview",
      social: "social_overview",
      world: "world_overview",
    };

    menus = menus.map((g) => {
      let label = g.label;
      if (g.id === "youth" && label === "Academy & Reserves") label = "Academy";
      if (g.id === "matches" && label === "Matches") label = "Competitions";

      let items = g.items;
      // Remove News & Kickfeed from World when introducing dedicated Social pillar.
      if (g.id === "world" && !menus.some((x) => x.id === "social")) {
        items = items.filter((e) => !(e.kind === "item" && (e.target === "news" || e.target === "kickfeed")));
      }
      // Move Grapevine subtab out of office-people if Social pillar is being introduced.
      if (g.id === "office" && !menus.some((x) => x.id === "social")) {
        items = items.map((e) =>
          e.kind === "item" && e.id === "office-people" && e.subtabs
            ? {
                ...e,
                subtabs: e.subtabs.filter((st) => st.target !== "page:grapevine"),
              }
            : e,
        );
      }

      const ovTarget = overviewByGroup[g.id];
      if (ovTarget && !menuHasAnyTarget(menus, new Set([ovTarget]))) {
        const defGroup = def.menus.find((dg) => dg.id === g.id);
        const defOv = defGroup?.items.find((e) => e.kind === "item" && e.target === ovTarget);
        if (defOv) {
          items = [defOv, ...items];
        }
      }
      return { ...g, label, items };
    });

    if (!menus.some((g) => g.id === "social")) {
      const defSocial = def.menus.find((g) => g.id === "social");
      if (defSocial) {
        const worldIdx = menus.findIndex((g) => g.id === "world");
        const insertAt = worldIdx >= 0 ? worldIdx : menus.length;
        menus.splice(insertAt, 0, defSocial);
      }
    }
  }

  // v3 -> v4: extract Data Hub out of Competitions into dedicated Data pillar right after Competitions.
  if (rawVersion < 4 && menus.length > 0 && !menus.some((g) => g.id === "analytics")) {
    const defData = def.menus.find((g) => g.id === "analytics");
    if (defData) {
      menus = menus.map((g) =>
        g.id === "matches"
          ? {
              ...g,
              items: g.items.filter(
                (e) => !(e.kind === "item" && (e.id === "matches-datahub" || e.target === "an:dash")),
              ),
            }
          : g,
      );
      const matchesIdx = menus.findIndex((g) => g.id === "matches");
      const insertAt = matchesIdx >= 0 ? matchesIdx + 1 : Math.min(4, menus.length);
      menus.splice(insertAt, 0, defData);
    }
  }

  // v4 -> v5: add dedicated Location page next to Home inside Portal (office).
  if (rawVersion < 5 && menus.length > 0 && !menuHasAnyTarget(menus, new Set(["location"]))) {
    const defOffice = def.menus.find((g) => g.id === "office");
    const defLoc = defOffice?.items.find((e) => e.kind === "item" && e.target === "location");
    if (defLoc) {
      menus = menus.map((g) => {
        if (g.id !== "office") return g;
        const homeIdx = g.items.findIndex((e) => e.kind === "item" && e.target === "home");
        const nextItems = [...g.items];
        nextItems.splice(homeIdx >= 0 ? homeIdx + 1 : 0, 0, defLoc);
        return { ...g, items: nextItems };
      });
    }
  }

  const pages: Record<string, CustomPageConfig> = {};
  if (r.pages && typeof r.pages === "object" && !Array.isArray(r.pages)) {
    for (const [k, v] of Object.entries(r.pages as Record<string, unknown>)) {
      const p = normalizePage(k, v);
      if (p) pages[k] = p;
    }
  }
  if (!pages.home) {
    pages.home = createDefaultHomePage();
  }

  return {
    version: LAYOUT_SCHEMA_VERSION,
    name: typeof r.name === "string" ? r.name : undefined,
    menus: menus.length > 0 ? menus : def.menus,
    pages,
    customizeHome: typeof r.customizeHome === "boolean" ? r.customizeHome : false,
    shell: normalizeShell(r.shell),
  };
}

/** Curated starter presets shipping with Developer Studio. */
export function getBuiltinLayoutPresets(): LayoutPreset[] {
  // 1. Game Default
  const stock = createDefaultLayout();

  // 2. Classic Manager (expanded sidebar with flat high-frequency football-manager layout)
  const classicMenus = createDefaultMenus();
  const classic: LayoutConfig = {
    version: 1,
    name: "Classic Manager",
    menus: [
      {
        id: "core",
        label: "Core Desk",
        icon: "home",
        tip: "Daily football management essentials",
        items: [
          item("cm-home", "home", "Home", "home", "Today's manager desk"),
          item("cm-inbox", "inbox", "Inbox", "inbox", "Messages & decisions"),
          item("cm-squad", "squad", "Squad", "squad", "First team squad", [
            { target: "squad", label: "First Team" },
            { target: "page:medical", label: "Medical" },
            { target: "states", label: "Player States" },
            { target: "page:registration", label: "Registration" },
          ]),
          item("cm-tactics", "tactics", "Tactics", "tactics", "Formation & roles", [
            { target: "tactics", label: "Pitch & Shape" },
            { target: "page:style", label: "Style" },
            { target: "page:prep", label: "Match Prep" },
          ]),
          item("cm-training", "training", "Squad Schedule", "training", "Weekly squad training & meetings", [
            { target: "training", label: "Timetable" },
            { target: "page:develop", label: "Development" },
          ]),
          item("cm-dynamics", "dynamics", "Dynamics", "dynamics", "Dressing room & morale"),
          item("cm-fixtures", "fixtures", "Schedule", "fixtures", "Fixtures & calendar", [
            { target: "fixtures", label: "Fixtures" },
            { target: "calendar", label: "Calendar" },
            { target: "schedule", label: "Daily Diary" },
          ]),
          item("cm-competitions", "competitions", "Competitions", "competitions", "Tables, cups & stats", [
            { target: "competitions", label: "All Competitions" },
            { target: "tables", label: "League Tables" },
            { target: "cups", label: "Cups" },
            { target: "comp_analysis", label: "Analysis" },
          ]),
        ],
      },
      {
        id: "recruitment",
        label: "Transfers & Youth",
        icon: "transfers",
        tip: "Transfers, scouting and academy",
        items: [
          item("cm-transfers", "transfers", "Transfers", "transfers", "Market, deals, contracts & loans", [
            { target: "transfers", label: "Market" },
            { target: "page:deals", label: "Deal Room" },
            { target: "page:contracts", label: "Contracts" },
            { target: "page:loans", label: "Loans" },
          ]),
          item("cm-scouting", "recruitment", "Scouting", "recruitment", "Scouting network & reports"),
          item("cm-academy", "academy", "Academy & Reserves", "academy", "Academy, U21/Reserves, U18 squad and youth competitions", [
            { target: "academy", label: "Youth Academy" },
            { target: "page:u21", label: "U21 / Reserves" },
            { target: "page:u18", label: "U18 Squad" },
            { target: "page:youth_comps", label: "Youth Competitions" },
          ]),
        ],
      },
      {
        id: "club-ops",
        label: "Club & World",
        icon: "club",
        tip: "Board, finances, staff, analytics and world",
        items: [
          {
            kind: "submenu",
            id: "cm-sub-club",
            label: "Club Management",
            icon: "board",
            tip: "Board, finances, staff and facilities",
            defaultOpen: false,
            items: [
              item("cm-board", "board", "Board & Vision", "board", "Board & club info", [
                { target: "board", label: "Board" },
                { target: "info", label: "Club Info" },
                { target: "page:vision", label: "Vision" },
                { target: "history", label: "History" },
              ]),
              item("cm-finances", "club", "Finances", "club", "Budgets & FFP", [
                { target: "club", label: "Overview" },
                { target: "page:finances", label: "Statements" },
                { target: "page:fairplay", label: "Fair Play" },
              ]),
              item("cm-staff", "staff", "Staff & Duties", "staff", "Backroom staff", [
                { target: "staff", label: "Staff" },
                { target: "duties", label: "Responsibilities" },
                { target: "page:staffroom", label: "Staffroom" },
              ]),
              item("cm-facilities", "facilities", "Facilities", "facilities", "Stadium & training ground"),
            ],
          },
          ...classicMenus[2].items.filter((x) => x.kind === "item" && x.target === "an:dash"),
          ...classicMenus[5].items,
        ],
      },
    ],
    pages: {
      home: createDefaultHomePage(),
    },
    customizeHome: false,
    shell: { ...DEFAULT_SHELL, menuMode: "full", sidebarWidth: 224 },
  };

  // 3. Matchday Command (demonstrates custom page + sub-menu + customized Home)
  const matchdayPage: CustomPageConfig = {
    id: "matchday-command",
    title: "Matchday Command",
    subtitle: "Pre-match checklist, live standings and key shortcuts",
    icon: "bolt",
    tip: "Custom Matchday Command dashboard",
    gap: "md",
    tabs: [
      {
        id: "md-overview",
        label: "Briefing",
        modules: [
          { ...createModuleInstance("widget:next_match", { colSpan: 6 }), id: "md-next" },
          { ...createModuleInstance("widget:actions", { colSpan: 6 }), id: "md-act" },
          { ...createModuleInstance("widget:league_mini", { colSpan: 6, opts: { rows: 6, around: true } }), id: "md-tbl" },
          { ...createModuleInstance("widget:recent_form", { colSpan: 6, opts: { limit: 6 } }), id: "md-form" },
          {
            ...createModuleInstance("widget:quick_links", {
              colSpan: 12,
              opts: {
                links: [
                  { target: "tactics", label: "Pitch & Tactics" },
                  { target: "page:prep", label: "Match Prep" },
                  { target: "page:medical", label: "Injury Report" },
                  { target: "an:opposition", label: "Opposition Analysis" },
                  { target: "squad", label: "First Team" },
                ],
              },
            }),
            id: "md-links",
          },
        ],
      },
      {
        id: "md-prep",
        label: "Match Prep",
        modules: [{ ...createModuleInstance("page:prep", { colSpan: 12 }), id: "md-prep-page" }],
      },
    ],
  };
  const matchdayMenus = createDefaultMenus();
  matchdayMenus[0].items.splice(1, 0, item("office-matchday-cmd", "custom:matchday-command", "Matchday Command", "bolt", "Custom matchday briefing workspace"));
  const matchday: LayoutConfig = {
    version: 1,
    name: "Matchday Command",
    menus: matchdayMenus,
    pages: {
      home: createDefaultHomePage(),
      "matchday-command": matchdayPage,
    },
    customizeHome: true,
    shell: { ...DEFAULT_SHELL },
  };

  // 4. Data Analyst Desk
  const analystHome: CustomPageConfig = {
    id: "home",
    title: "Analyst Desk",
    subtitle: "Data-first manager home screen",
    icon: "an:dash",
    tip: "Data Analyst Home",
    gap: "md",
    tabs: [
      {
        id: "an-home-main",
        label: "Command",
        modules: [
          { ...createModuleInstance("widget:greeting", { colSpan: 12 }), id: "anh-greet" },
          { ...createModuleInstance("analytics:ask", { colSpan: 12 }), id: "anh-ask" },
          { ...createModuleInstance("widget:next_match", { colSpan: 6 }), id: "anh-next" },
          { ...createModuleInstance("widget:league_mini", { colSpan: 6, opts: { rows: 6, around: true } }), id: "anh-tbl" },
          { ...createModuleInstance("analytics:summary", { colSpan: 12 }), id: "anh-sum" },
          { ...createModuleInstance("analytics:alerts", { colSpan: 6 }), id: "anh-alerts" },
          { ...createModuleInstance("widget:inbox_priority", { colSpan: 6, opts: { limit: 5 } }), id: "anh-inbox" },
          { ...createModuleInstance("analytics:pins", { colSpan: 12 }), id: "anh-pins" },
        ],
      },
    ],
  };
  const analyst: LayoutConfig = {
    version: 1,
    name: "Data Analyst Desk",
    menus: createDefaultMenus(),
    pages: { home: analystHome },
    customizeHome: true,
    shell: { ...DEFAULT_SHELL, contentDensity: "compact" },
  };

  // 5. Compact Focus
  const compactFocus: LayoutConfig = {
    version: 1,
    name: "Compact Focus",
    menus: createDefaultMenus(),
    pages: { home: createDefaultHomePage() },
    customizeHome: false,
    shell: {
      ...DEFAULT_SHELL,
      layoutMode: "compact",
      contentDensity: "compact",
      showSidebarStats: false,
      showHeaderSubtitle: false,
    },
  };

  return [
    {
      format: 1,
      name: "Game Default (6-Pillar)",
      description: "The standard Football Simworld 6-pillar layout with stock Today's Desk Home.",
      author: "Football Simworld",
      tags: ["default", "6-pillar"],
      saved: "",
      builtin: true,
      layout: stock,
    },
    {
      format: 1,
      name: "Classic Manager",
      description: "Expanded sidebar putting Home, Inbox, Squad, Tactics, Training & Fixtures up top with a collapsible Club sub-menu.",
      author: "Football Simworld",
      tags: ["classic", "expanded", "submenu"],
      saved: "",
      builtin: true,
      layout: classic,
    },
    {
      format: 1,
      name: "Matchday Command",
      description: "Adds a custom 2-tab 'Matchday Command' page to Office and enables editable Home widgets.",
      author: "Football Simworld",
      tags: ["custom-page", "widgets"],
      saved: "",
      builtin: true,
      layout: matchday,
    },
    {
      format: 1,
      name: "Data Analyst Desk",
      description: "Replaces Home with a data-first command desk featuring Ask Analyst, Summary Tiles, Alerts & Pinned Charts.",
      author: "Football Simworld",
      tags: ["analytics", "data-hub"],
      saved: "",
      builtin: true,
      layout: analyst,
    },
    {
      format: 1,
      name: "Compact Focus",
      description: "Icon-rail sidebar and tight density to maximize horizontal screen space for tactics and tables.",
      author: "Football Simworld",
      tags: ["compact", "minimal"],
      saved: "",
      builtin: true,
      layout: compactFocus,
    },
  ];
}
