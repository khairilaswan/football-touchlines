/**
 * The career menu — organised into 6 clean pillars (Office, Team, Matches,
 * Transfers, Club, World) with focused top-level hubs and in-page sub-tabs
 * so players never have to hunt through 60 sidebar entries or hidden "More"
 * drawers.
 *
 * Every screen key (including sub-tabs) remains directly addressable via
 * Ctrl+K (Go to…), Inbox links, keyboard shortcuts, and the AI assistant.
 */
import type { CareerHeader } from "../../types";
import { loadPrefs } from "../../ui/prefs";
import type { Tab } from "./CareerScreen";

export interface NavSubTab {
  key: Tab;
  label: string;
  tip: string;
  badge?: string;
}

export interface NavItem {
  /** Stable config ID when driven by a custom layout. */
  id?: string;
  key: Tab;
  label: string;
  tip: string;
  icon?: string;
  badge?: string;
  /** Kept for compatibility with compact/full preference; hubs keep menus clean without hidden drawers. */
  more?: boolean;
  /** Related sub-pages rendered as clean horizontal pills at the top of the screen. */
  subtabs?: NavSubTab[];
  /** Nested collapsible sub-menu items when this entry is a sub-menu folder. */
  children?: NavItem[];
  /** Whether a sub-menu starts expanded. */
  defaultOpen?: boolean;
}

export interface NavGroup {
  key: string;
  label: string;
  /** What the group holds, for the hover help on its heading. */
  tip: string;
  /** Icon name (ui/icons.tsx). */
  icon: string;
  items: NavItem[];
}

export interface FlatScreen {
  key: Tab;
  label: string;
  where: string;
  tip: string;
  icon: string;
  badge?: string;
}

/** The 9 clean main groups, in menu order. */
export const GROUPS: { key: string; label: string; icon: string; tip: string }[] = [
  { key: "office", label: "Portal", icon: "home", tip: "Current location desk, daily schedule & meetings, inbox, contacts and your career" },
  { key: "team", label: "Team", icon: "squad", tip: "First-team overview, squad, tactics, training schedule and dressing room dynamics" },
  { key: "youth", label: "Academy", icon: "academy", tip: "Academy overview, youth squad, U21/Reserves, U18 squad, owned abroad academies and youth competitions" },
  { key: "matches", label: "Competitions", icon: "competitions", tip: "Club competitions overview, fixtures & calendar, tables, cups and analysis" },
  { key: "analytics", label: "Data", icon: "an:dash", tip: "Data overview, match/player/team/opposition analytics, FSW Insights, Stat Finder and alerts" },
  { key: "transfers", label: "Transfers", icon: "transfers", tip: "Transfer & scouting overview, market & bids, deal room, contracts and loans" },
  { key: "club", label: "Club", icon: "club", tip: "Club overview, board & club info, finances & FFP, staff and facilities" },
  { key: "social", label: "Social", icon: "group:social", tip: "Social overview, News, Kickfeed, Grapevine and Press Room" },
  { key: "world", label: "World", icon: "group:world", tip: "World overview, other nations' competitions, continental & World Cup tournaments, awards and tools" },
];

interface HubSpec {
  group: string;
  label: string;
  icon: string;
  tip: string;
  /** Ordered screen keys belonging to this hub; the first available key becomes the hub entry. */
  keys: { key: Tab; tabLabel?: string }[];
}

const HUBS: HubSpec[] = [
  // ---- 1. Portal (Office)
  {
    group: "office",
    label: "Home",
    icon: "home",
    tip: "Today's desk: next match, priority actions, inbox highlights, compact agenda and club pulse",
    keys: [{ key: "home" }],
  },
  {
    group: "office",
    label: "Location",
    icon: "location",
    tip: "Where you are right now, club venues, today's meetings and who is here with you",
    keys: [{ key: "location" }],
  },
  {
    group: "office",
    label: "Diary & Schedule",
    icon: "schedule",
    tip: "Two-week planner, booked meetings and daily routines",
    keys: [{ key: "schedule" }],
  },
  {
    group: "office",
    label: "Inbox",
    icon: "inbox",
    tip: "Every message, decision and deadline in one place",
    keys: [{ key: "inbox" }],
  },
  {
    group: "office",
    label: "People & Talk",
    icon: "contacts",
    tip: "Talk to players, staff, agents, board or press",
    keys: [{ key: "contacts", tabLabel: "Contacts" }],
  },
  {
    group: "office",
    label: "My Career",
    icon: "profile",
    tip: "Your manager profile, holiday, role decisions and the Job Centre",
    keys: [
      { key: "job", tabLabel: "My Job" },
      { key: "profile", tabLabel: "Profile" },
      { key: "holiday", tabLabel: "Holiday" },
      { key: "page:jobs", tabLabel: "Job Centre" },
    ],
  },

  // ---- 2. Team
  {
    group: "team",
    label: "Overview",
    icon: "team_overview",
    tip: "Team broadcast overview: readiness, tactical familiarity, cohesion, sharpness, injuries and dressing-room pulse",
    keys: [{ key: "team_overview" }],
  },
  {
    group: "team",
    label: "Squad",
    icon: "squad",
    tip: "First-team squad, medical room, player states, registration, captaincy and discipline",
    keys: [
      { key: "squad", tabLabel: "First Team" },
      { key: "page:medical", tabLabel: "Medical" },
      { key: "states", tabLabel: "Player States" },
      { key: "page:registration", tabLabel: "Registration" },
      { key: "page:captaincy", tabLabel: "Captaincy" },
      { key: "page:discipline", tabLabel: "Discipline" },
    ],
  },
  {
    group: "team",
    label: "Tactics",
    icon: "tactics",
    tip: "Formation, player roles, playing style and pre-match preparation",
    keys: [
      { key: "tactics", tabLabel: "Pitch & Shape" },
      { key: "page:style", tabLabel: "Style & Identity" },
      { key: "page:roles", tabLabel: "Role Library" },
      { key: "page:prep", tabLabel: "Match Prep" },
    ],
  },
  {
    group: "team",
    label: "Squad Schedule",
    icon: "training",
    tip: "Weekly 1-hour squad training & meeting timetable, manager presence, workload and player development",
    keys: [
      { key: "training", tabLabel: "Weekly Timetable" },
      { key: "page:develop", tabLabel: "Development" },
    ],
  },
  {
    group: "team",
    label: "Dynamics",
    icon: "dynamics",
    tip: "Dressing-room hierarchy, morale, social groups, mentoring, promises and Free Will pulse",
    keys: [{ key: "dynamics" }],
  },

  // ---- 3. Academy
  {
    group: "youth",
    label: "Overview",
    icon: "academy_overview",
    tip: "Academy broadcast overview: youth pipeline, U21/Reserves, U18s, owned abroad academies and next intake",
    keys: [{ key: "academy_overview" }],
  },
  {
    group: "youth",
    label: "Youth Academy",
    icon: "academy",
    tip: "Youth squad, academy coaches, facilities and yearly intake",
    keys: [{ key: "academy" }],
  },
  {
    group: "youth",
    label: "U21 / Reserves",
    icon: "squad",
    tip: "U21 / Reserves league table, recent results and senior player availability",
    keys: [{ key: "page:u21" }],
  },
  {
    group: "youth",
    label: "U18 Squad",
    icon: "academy",
    tip: "U18 League table, results, player stats, scholarships, pro contracts and match controls",
    keys: [{ key: "page:u18" }],
  },
  {
    group: "youth",
    label: "Youth Competitions",
    icon: "cups",
    tip: "National Youth Cup, Continental Youth League, youth international caps and youth honours",
    keys: [{ key: "page:youth_comps" }],
  },

  // ---- 4. Competitions
  {
    group: "matches",
    label: "Overview",
    icon: "competitions_overview",
    tip: "Club competitions overview: active league & cup campaigns, fixture run, leaders and Data Hub snapshot",
    keys: [{ key: "competitions_overview" }],
  },
  {
    group: "matches",
    label: "Fixtures & Calendar",
    icon: "fixtures",
    tip: "Season fixtures, monthly calendar, matchday hub, pre-season and saved replays",
    keys: [
      { key: "fixtures", tabLabel: "Fixtures" },
      { key: "calendar", tabLabel: "Calendar" },
      { key: "page:matchday", tabLabel: "Matchday" },
      { key: "page:preseason", tabLabel: "Pre-Season" },
      { key: "saved", tabLabel: "Saved Replays" },
    ],
  },
  {
    group: "matches",
    label: "Competitions",
    icon: "competitions",
    tip: "All Club & National competitions, league tables, cups, analysis and referees",
    keys: [
      { key: "competitions", tabLabel: "All Competitions" },
      { key: "tables", tabLabel: "League Tables" },
      { key: "cups", tabLabel: "Cups & Continental" },
      { key: "comp_analysis", tabLabel: "Analysis" },
      { key: "page:referees", tabLabel: "Referees" },
    ],
  },
  // ---- 5. Data
  {
    group: "analytics",
    label: "Overview",
    icon: "data_overview",
    tip: "Data & analytics broadcast overview: xG pulse, live charts, next opposition brief, insights and alerts",
    keys: [{ key: "data_overview" }],
  },
  {
    group: "analytics",
    label: "Match & Team",
    icon: "an:team",
    tip: "Match xG timelines, shot maps, pass networks, tactical style fingerprint and opposition reports",
    keys: [
      { key: "an:match", tabLabel: "Match" },
      { key: "an:team", tabLabel: "Team" },
      { key: "an:opposition", tabLabel: "Opposition" },
    ],
  },
  {
    group: "analytics",
    label: "Player & Squad",
    icon: "an:player",
    tip: "Player radars & percentiles, club/squad efficiency, transfer ROI and FSW Insights",
    keys: [
      { key: "an:player", tabLabel: "Player" },
      { key: "an:club", tabLabel: "Club & Squad" },
      { key: "an:fsw", tabLabel: "FSW Insights" },
    ],
  },
  {
    group: "analytics",
    label: "Stat Finder",
    icon: "stats",
    tip: "Notable records, custom question builder, match log and season analytics review",
    keys: [
      { key: "stats", tabLabel: "Stat Finder" },
      { key: "page:analytics", tabLabel: "Season Review" },
    ],
  },
  {
    group: "analytics",
    label: "Dashboard",
    icon: "an:dash",
    tip: "Ask the analyst in plain words, manage automated alerts and arrange pinned panels",
    keys: [{ key: "an:dash" }],
  },

  // ---- 6. Transfers
  {
    group: "transfers",
    label: "Overview",
    icon: "transfers_overview",
    tip: "Transfers & Scouting overview: budgets, shortlist, active scout assignments, live deals and recruitment KPIs",
    keys: [{ key: "transfers_overview" }],
  },
  {
    group: "transfers",
    label: "Transfers",
    icon: "transfers",
    tip: "Transfer market, active deal room, squad contracts and loan army",
    keys: [
      { key: "transfers", tabLabel: "Market & Bids" },
      { key: "page:deals", tabLabel: "Deal Room" },
      { key: "page:contracts", tabLabel: "Contracts" },
      { key: "page:loans", tabLabel: "Loans" },
    ],
  },
  {
    group: "transfers",
    label: "Scouting",
    icon: "recruitment",
    tip: "Scouting network, assignments, reports, shortlist and recruitment meeting",
    keys: [{ key: "recruitment" }],
  },

  // ---- 6. Club
  {
    group: "club",
    label: "Overview",
    icon: "club_overview",
    tip: "Club overview: club profile, finances, staff headcount, facilities health and board vision",
    keys: [{ key: "club_overview" }],
  },
  {
    group: "club",
    label: "Club & Board",
    icon: "board",
    tip: "Board confidence, objectives, club overview, long-term vision, clubhouse and history",
    keys: [
      { key: "board", tabLabel: "Board" },
      { key: "info", tabLabel: "Club Info" },
      { key: "page:vision", tabLabel: "Vision" },
      { key: "page:clubhouse", tabLabel: "Clubhouse" },
      { key: "history", tabLabel: "History" },
    ],
  },
  {
    group: "club",
    label: "Finances",
    icon: "club",
    tip: "Budgets, sponsors, commercial income, financial statements and Fair Play",
    keys: [
      { key: "club", tabLabel: "Overview & Sponsors" },
      { key: "page:finances", tabLabel: "Finances" },
      { key: "page:fairplay", tabLabel: "Fair Play" },
    ],
  },
  {
    group: "club",
    label: "Staff",
    icon: "staff",
    tip: "Backroom team, staff responsibilities/delegation and coaching courses",
    keys: [
      { key: "staff", tabLabel: "Staff List" },
      { key: "duties", tabLabel: "Responsibilities" },
      { key: "page:staffroom", tabLabel: "Staffroom" },
    ],
  },
  {
    group: "club",
    label: "Facilities",
    icon: "facilities",
    tip: "Stadium, pitch, training ground, statues, foreign academies and upgrades",
    keys: [{ key: "facilities" }],
  },

  // ---- 7. Social
  {
    group: "social",
    label: "Overview",
    icon: "social_overview",
    tip: "Social & Media overview: breaking news, Kickfeed highlights, fan sentiment, Grapevine and Press Room",
    keys: [{ key: "social_overview" }],
  },
  {
    group: "social",
    label: "News",
    icon: "news",
    tip: "Match reports, transfer stories, rumours and headlines",
    keys: [{ key: "news" }],
  },
  {
    group: "social",
    label: "Kickfeed",
    icon: "kickfeed",
    tip: "Football social network: players, fans, insiders, polls and your posts",
    keys: [{ key: "kickfeed" }],
  },
  {
    group: "social",
    label: "Grapevine",
    icon: "page:grapevine",
    tip: "Dressing-room chatter, whispers and behind-the-scenes rumours around the club",
    keys: [{ key: "page:grapevine" }],
  },

  // ---- 8. World
  {
    group: "world",
    label: "Overview",
    icon: "world_overview",
    tip: "World football overview: other nations' competitions, continental & World Cup tournaments and other competitions",
    keys: [{ key: "world_overview" }],
  },
  {
    group: "world",
    label: "International",
    icon: "cups",
    tip: "International competitions, World Cup, continental championships and national teams",
    keys: [{ key: "page:international" }],
  },
  {
    group: "world",
    label: "World & Awards",
    icon: "group:world",
    tip: "World Hub (go on holiday, rules & nations), awards, sponsor companies and simulation speed",
    keys: [
      { key: "page:world", tabLabel: "World Hub" },
      { key: "page:awards", tabLabel: "Awards" },
      { key: "companies", tabLabel: "Companies" },
      { key: "people", tabLabel: "Who Knows What" },
      { key: "page:speed", tabLabel: "Game Speed" },
    ],
  },
  {
    group: "world",
    label: "Editor",
    icon: "editor",
    tip: "Edit clubs, players, kits, crests, cities and the world database",
    keys: [
      { key: "editor", tabLabel: "Database Editor" },
      { key: "devstudio", tabLabel: "Developer Studio" },
    ],
  },
];

const OLD_GROUP: Record<string, string> = {
  office: "office",
  team: "team",
  youth: "youth",
  matches: "matches",
  analytics: "analytics",
  transfers: "transfers",
  club: "club",
  social: "social",
  world: "world",
  developer: "world",
};

const count = (n: number) => (n > 0 ? String(n) : undefined);

/** Every raw screen this seat may open. */
export function rawScreens(header: CareerHeader): { group: string; item: NavItem }[] {
  const person = !!header.seat.person;
  const trades = header.seat.manager || !!header.seat.director;
  const groups: { key: string; items: (NavItem | false)[] }[] = [
    {
      key: "office",
      items: [
        { key: "home", label: "Home", tip: "Today's desk: next match, priority inbox, compact agenda and club pulse" },
        !person && { key: "location", label: "Location", tip: "Where you are right now, club venues, today's meetings and who is here with you" },
        !person && { key: "schedule", label: "Diary & Schedule", tip: "Two-week planner, booked meetings and daily routines" },
        { key: "inbox", label: "Inbox", tip: "Every message, decision and deadline in one place", badge: count(header.unread + header.inbox_decisions) },
        { key: "contacts", label: "Contacts", tip: "Talk to anyone: in person, by phone, on social media or to the press" },
        !person && { key: "profile", label: "My Profile", tip: "Bio, reputation, career history, trophies, relationships and contract" },
        !person && { key: "holiday", label: "Holiday", tip: "Go on holiday and leave staff in charge, or simulate forward in Spectator Mode" },
        (person || !!header.seat.director) && { key: "job", label: "My Job", tip: "Decisions waiting for you in your role", badge: count(header.decisions) },
      ],
    },
    {
      key: "team",
      items: [
        { key: "team_overview", label: "Overview", tip: "First-team readiness, tactical familiarity, cohesion, sharpness, injuries and dressing-room pulse" },
        { key: "squad", label: "Squad", tip: "Players, fitness, stats and contracts" },
        !person && { key: "dynamics", label: "Dynamics", tip: "Dressing-room hierarchy, happiness, social groups, mentoring, promises and Free Will pulse" },
        !person && { key: "states", label: "Player states", tip: "Performance Dynamics: who is lifted or down right now and why" },
        (header.seat.manager || !person) && { key: "tactics", label: "Tactics", tip: "Formation, roles and team instructions" },
        !person && { key: "training", label: "Squad Schedule", tip: "Weekly 1-hour squad training & meeting timetable, manager presence and player development" },
      ],
    },
    {
      key: "youth",
      items: [
        !person && { key: "academy_overview", label: "Overview", tip: "Academy summary: youth squad, U21/Reserves, U18s, owned abroad academies and next intake" },
        !person && { key: "academy", label: "Youth academy", tip: "Youngsters, youth coaches, facilities and the yearly intake" },
      ],
    },
    {
      key: "matches",
      items: [
        { key: "competitions_overview", label: "Overview", tip: "Summary of competitions your club is involved in, recent/upcoming fixtures and leaders" },
        { key: "competitions", label: "Competitions", tip: "All Club (Domestic, Continental, World, Friendlies) and National Team competitions with full pages" },
        { key: "calendar", label: "Calendar", tip: "Fixtures, key dates, your schedule and reminders" },
        { key: "fixtures", label: "Fixtures", tip: "Your matches this season, or every match in any league round by round" },
        { key: "tables", label: "Tables and stats", tip: "League tables, top scorers and statistics" },
        { key: "cups", label: "Cups", tip: "Domestic cup draws and European league phase & knockout brackets" },
        { key: "comp_analysis", label: "Competition Analysis", tip: "Opta-style Player, Club and Nation stats across every league, cup and international competition" },
        { key: "saved", label: "Saved matches", tip: "Matches saved in full to rewatch in 2D with stats and ratings" },
      ],
    },
    {
      key: "analytics",
      items: [
        { key: "data_overview", label: "Overview", tip: "Data & analytics broadcast overview: xG pulse, live charts, opposition brief, insights and alerts" },
        { key: "an:dash", label: "Dashboard", tip: "Analytics home: ask the analyst in plain words, latest match, pinned panels and alerts" },
        { key: "an:match", label: "Match analysis", tip: "xG timeline, momentum, shot map, pass network, heat maps, pressing and 2D replays" },
        { key: "an:player", label: "Player analysis", tip: "Radar and percentiles, form & states, role fit, compare players and workload risk" },
        { key: "an:team", label: "Team analysis", tip: "Style fingerprint, tactic record, best pairs, score states, fatigue and xG table" },
        { key: "an:opposition", label: "Opposition", tip: "Opponent analyst report, shape, weaknesses, tendencies and head-to-head" },
        { key: "an:club", label: "Club and squad", tip: "Age vs ability, wage efficiency, transfer ROI, academy pipeline and injury analytics" },
        { key: "an:fsw", label: "FSW insights", tip: "Performance Dynamics states vs results, morale vs ratings, talk impact and fan sentiment" },
        { key: "stats", label: "Stat Finder", tip: "Notable records, custom question builder and full match log" },
      ],
    },
    {
      key: "transfers",
      items: [
        !(person && !trades) && { key: "transfers_overview", label: "Overview", tip: "Transfers & Scouting summary: budgets, shortlist, scout assignments and live deals" },
        !(person && !trades) && { key: "transfers", label: "Transfers", tip: "Buy, sell and loan players", badge: count(header.bids_waiting) },
        trades && { key: "recruitment", label: "Recruitment", tip: "Scouting network, scouts, assignments, reports, shortlist and player search" },
      ],
    },
    {
      key: "club",
      items: [
        { key: "club_overview", label: "Overview", tip: "Club summary: club info, finances, staff headcount, facilities and board vision" },
        { key: "info", label: "Info", tip: "Club facts: founded, stadium, capacity, colours, crest and key people" },
        !person && (header.seat.owner || header.seat.manager || !!header.seat.director) && {
          key: "staff",
          label: "Staff",
          tip: "Backroom team and specialists, contracts and hiring free-agent staff",
        },
        !person && (header.seat.owner || header.seat.manager || !!header.seat.director) && {
          key: "duties",
          label: "Responsibilities",
          tip: "Delegate jobs to staff, spending limits, promise tracker and 3-season squad plan",
          badge: count(header.duty_proposals),
        },
        !person && {
          key: "board",
          label: "Board",
          tip: "Board confidence, season objectives, budget requests and job security",
          badge: count(header.board_alerts),
        },
        !person && {
          key: "facilities",
          label: "Facilities",
          tip: "Stadium, pitch, training ground, statues, foreign youth academies and upgrades",
          badge: count(header.facility_alerts),
        },
        {
          key: "club",
          label: header.seat.owner ? "Club and money" : "Finances & Sponsors",
          tip: "Finances, sponsors, commercial staff and budgets",
          badge: count(header.sponsor_offers),
        },
        { key: "history", label: "History", tip: "Past seasons and trophy cabinet" },
      ],
    },
    {
      key: "social",
      items: [
        { key: "social_overview", label: "Overview", tip: "Social & Media overview: breaking news, Kickfeed pulse, Grapevine and Press Room" },
        { key: "news", label: "News", tip: "Match reports, transfers, rumours and awards", badge: count(header.news_unread) },
        { key: "kickfeed", label: "Kickfeed", tip: "Football social network: posts, polls, quotes and your account", badge: count(header.kickfeed_unread ?? 0) },
      ],
    },
    {
      key: "world",
      items: [
        { key: "world_overview", label: "Overview", tip: "World football overview: other nations' leagues, continental & World Cup tournaments and other competitions" },
        { key: "companies", label: "Companies", tip: "Sponsor companies, kit makers and commercial partners" },
        { key: "people", label: "Who knows what", tip: "What people around the game know and think" },
        { key: "editor", label: "Editor", tip: "Edit clubs, players, kits, crests, cities and the world database" },
      ],
    },
    {
      key: "developer",
      items: [
        loadPrefs().devStudio && {
          key: "devstudio",
          label: "Developer Studio",
          tip: "Inspect and tune simulation parameters live, save presets and test on the match bench",
        },
      ],
    },
  ];
  for (const p of header.pages ?? []) {
    const g = groups.find((x) => x.key === p.group) ?? groups[0];
    g.items.push({ key: `page:${p.key}`, label: p.label, tip: p.tip, badge: count(p.badge) });
  }
  if (header.out_of_work) {
    const keep = new Set<string>(["inbox", "profile", "holiday", "social_overview", "news", "kickfeed", "world_overview", "competitions_overview", "tables", "comp_analysis", "history", "page:jobs", "people"]);
    for (const g of groups) g.items = g.items.filter((i) => !!i && keep.has(i.key));
  }
  return groups.flatMap((g) => g.items.filter((i): i is NavItem => !!i).map((item) => ({ group: g.key, item })));
}

/** The 6-group clean menu for this seat, with related sub-pages folded into hub sub-tabs. */
export function navGroups(header: CareerHeader): NavGroup[] {
  const raw = rawScreens(header);
  const byKey = new Map(raw.map((r) => [r.item.key, r]));
  const consumed = new Set<Tab>();

  const out: NavGroup[] = GROUPS.map((g) => ({ ...g, items: [] }));
  const groupOf = (key: string) => out.find((g) => g.key === key) ?? out[out.length - 1];

  for (const spec of HUBS) {
    const available: NavSubTab[] = [];
    for (const entry of spec.keys) {
      const found = byKey.get(entry.key);
      if (!found) continue;
      consumed.add(entry.key);
      available.push({
        key: found.item.key,
        label: entry.tabLabel ?? found.item.label,
        tip: found.item.tip,
        badge: found.item.badge,
      });
    }
    if (available.length === 0) continue;

    const totalBadge = available.reduce((sum, s) => sum + (Number(s.badge) || 0), 0);
    const primary = available[0];
    const isSingle = available.length === 1;
    groupOf(spec.group).items.push({
      key: primary.key,
      label: isSingle && spec.keys.length > 1 ? primary.label : spec.label,
      icon: spec.icon,
      tip: isSingle ? primary.tip : spec.tip,
      badge: totalBadge > 0 ? String(Math.min(totalBadge, 99)) : undefined,
      subtabs: available.length > 1 ? available : undefined,
    });
  }

  // Safety net: any core page not listed in HUBS still appears cleanly in its group.
  for (const r of raw) {
    if (consumed.has(r.item.key)) continue;
    const targetGroup = OLD_GROUP[r.group] ?? "world";
    groupOf(targetGroup).items.push({ ...r.item, icon: r.item.key });
  }

  return out.filter((g) => g.items.length > 0);
}

/** Returns the first navigable screen key inside a nav item (descending into sub-menus). */
export function firstLeafKey(item: NavItem): Tab {
  if (item.children && item.children.length > 0) return firstLeafKey(item.children[0]);
  return item.key;
}

/** Checks whether a sidebar hub or sub-menu item owns the active tab. */
export function itemOwnsTab(item: NavItem, tab: Tab): boolean {
  if (item.children && item.children.length > 0) {
    return item.children.some((c) => itemOwnsTab(c, tab));
  }
  return item.key === tab || !!item.subtabs?.some((s) => s.key === tab);
}

/** Returns the active leaf hub item if the current tab sits inside a hub (including inside sub-menus). */
export function findHubForTab(groups: NavGroup[], tab: Tab): { group: NavGroup; item: NavItem } | null {
  const search = (items: NavItem[]): NavItem | null => {
    for (const it of items) {
      if (it.children && it.children.length > 0) {
        const hit = search(it.children);
        if (hit) return hit;
      } else if (itemOwnsTab(it, tab)) {
        return it;
      }
    }
    return null;
  };
  for (const g of groups) {
    const item = search(g.items);
    if (item) return { group: g, item };
  }
  return null;
}

/** Every reachable screen (including sub-menus and sub-tabs) for Ctrl+K, Assistant, Inbox and shortcuts. */
export function allNavScreens(groups: NavGroup[]): FlatScreen[] {
  const out: FlatScreen[] = [];
  const seen = new Set<string>();
  const push = (entry: FlatScreen) => {
    if (seen.has(entry.key)) return;
    seen.add(entry.key);
    out.push(entry);
  };
  const walk = (items: NavItem[], crumb: string) => {
    for (const it of items) {
      if (it.children && it.children.length > 0) {
        walk(it.children, `${crumb} › ${it.label}`);
      } else if (it.subtabs && it.subtabs.length > 1) {
        for (const s of it.subtabs) {
          push({
            key: s.key,
            label: s.key === it.key ? it.label : s.label,
            where: `${crumb} › ${it.label}`,
            tip: s.tip,
            icon: s.key,
            badge: s.badge,
          });
        }
      } else {
        push({
          key: it.key,
          label: it.label,
          where: crumb,
          tip: it.tip,
          icon: it.icon ?? it.key,
          badge: it.badge,
        });
      }
    }
  };
  for (const g of groups) {
    walk(g.items, g.label);
  }
  return out;
}
