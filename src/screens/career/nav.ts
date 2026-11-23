/**
 * The career menu. Every screen is defined once in `allItems` (with the seat
 * rules for who may open it) and placed into one of the main groups by
 * `PLACE`: Home, Squad, Tactics, Matches, Analytics, Transfers, Club and World.
 * Each group lists its everyday screens first; the rest sit under the group's
 * "More" (Simple menu) or are shown in full (Full menu, Options > Look and
 * feel). Ctrl+K finds any screen by name, and any screen can be pinned to the
 * top of the menu.
 *
 * To add a section: add its key to `Tab` in CareerScreen, an icon path in
 * ui/icons.tsx, an entry in `allItems`, and a line in `PLACE` (leave it out
 * and it goes under More in the group matching its old group). Pages the core
 * describes itself (header.pages) are placed the same way by `page:<key>`.
 *
 * The AI assistant learns this menu by itself: every entry (key, label, tip
 * and where it sits) is sent with each request, so write a tip that says what
 * the screen is for. For extra ways to name a screen, add words to `SCREENS`
 * in crates/fsw-core/src/career/assistant.rs.
 */
import type { CareerHeader } from "../../types";
import { loadPrefs } from "../../ui/prefs";
import type { Tab } from "./CareerScreen";

export interface NavItem {
  key: Tab;
  label: string;
  tip: string;
  badge?: string;
  /** Listed under the group's More in the Simple menu. */
  more?: boolean;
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

/** The main groups, in menu order. */
export const GROUPS: { key: string; label: string; icon: string; tip: string }[] = [
  { key: "home", label: "Home", icon: "home", tip: "Your day, the inbox, contacts and what is going on around the club" },
  { key: "squad", label: "Squad", icon: "squad", tip: "The players: squad, dressing room, form and states, injuries, the academy, registration, captains and discipline" },
  { key: "tactics", label: "Tactics", icon: "tactics", tip: "Tactics, training, the team's playing style, roles and player development" },
  { key: "matches", label: "Matches", icon: "fixtures", tip: "The next match, fixtures and results, tables, cups, the calendar, preparation, referees and saved matches" },
  { key: "analytics", label: "Analytics", icon: "an:dash", tip: "The analyst's dashboard, match, player, team and opposition analysis, the Stat Finder and the season review" },
  { key: "transfers", label: "Transfers", icon: "transfers", tip: "Buying, selling and loans, scouting and recruitment, the deal room and contracts" },
  { key: "club", label: "Club", icon: "club", tip: "Money and finances, the board, staff and their responsibilities, facilities, club info and history" },
  { key: "world", label: "World", icon: "group:world", tip: "News, Kickfeed, awards, the world hub, who knows what, game speed and the editor" },
];

/**
 * Where each screen sits: its group, and whether it is an everyday screen
 * (shown in the Simple menu) or a rarer one (under More). The order here is
 * the order in the menu.
 */
const PLACE: [string, string, boolean][] = [
  // [key, group, more]
  ["home", "home", false],
  ["inbox", "home", false],
  ["contacts", "home", false],
  ["page:grapevine", "home", false],
  ["job", "home", false],
  ["profile", "home", true],
  ["page:jobs", "home", true],

  ["squad", "squad", false],
  ["dynamics", "squad", false],
  ["states", "squad", false],
  ["page:medical", "squad", false],
  ["academy", "squad", false],
  ["page:registration", "squad", true],
  ["page:captaincy", "squad", true],
  ["page:discipline", "squad", true],

  ["tactics", "tactics", false],
  ["training", "tactics", false],
  ["page:style", "tactics", false],
  ["page:roles", "tactics", true],
  ["page:develop", "tactics", true],

  ["page:matchday", "matches", false],
  ["competitions", "matches", false],
  ["fixtures", "matches", false],
  ["tables", "matches", false],
  ["cups", "matches", false],
  ["calendar", "matches", false],
  ["page:prep", "matches", true],
  ["page:referees", "matches", true],
  ["page:preseason", "matches", true],
  ["saved", "matches", true],

  ["an:dash", "analytics", false],
  ["an:match", "analytics", false],
  ["an:player", "analytics", false],
  ["an:team", "analytics", false],
  ["an:opposition", "analytics", false],
  ["an:club", "analytics", true],
  ["an:fsw", "analytics", true],
  ["stats", "analytics", true],
  ["page:analytics", "analytics", true],

  ["transfers", "transfers", false],
  ["recruitment", "transfers", false],
  ["page:deals", "transfers", false],
  ["page:contracts", "transfers", false],
  ["page:loans", "transfers", true],

  ["club", "club", false],
  ["page:finances", "club", false],
  ["board", "club", false],
  ["staff", "club", false],
  ["duties", "club", false],
  ["facilities", "club", false],
  ["info", "club", true],
  ["page:clubhouse", "club", true],
  ["page:vision", "club", true],
  ["page:fairplay", "club", true],
  ["page:staffroom", "club", true],
  ["history", "club", true],

  ["news", "world", false],
  ["kickfeed", "world", false],
  ["page:awards", "world", false],
  ["page:international", "world", false],
  ["page:world", "world", false],
  ["companies", "world", true],
  ["people", "world", true],
  ["page:speed", "world", true],
  ["editor", "world", true],
  ["devstudio", "world", true],
];

/** The old group names the core still uses for its pages, mapped to the new groups. */
const OLD_GROUP: Record<string, string> = { office: "home", team: "squad", matches: "matches", analytics: "analytics", club: "club", world: "world", developer: "world" };

const count = (n: number) => (n > 0 ? String(n) : undefined);

/** Every screen this seat may open, with the old group it came from. */
function allItems(header: CareerHeader): { group: string; item: NavItem }[] {
  const person = !!header.seat.person;
  const trades = header.seat.manager || !!header.seat.director;
  const groups: { key: string; label: string; items: (NavItem | false)[] }[] = [
    {
      key: "office",
      label: "Office",
      items: [
        { key: "home", label: "Home", tip: "Your day: where you are, the planner and meetings, the next match, inbox, open chats and the board" },
        { key: "inbox", label: "Inbox", tip: "Every message, decision and deadline in one place", badge: count(header.unread + header.inbox_decisions) },
        { key: "contacts", label: "Contacts", tip: "Talk to anyone: in person, by phone, through someone else, on social media or to the press" },
        !person && { key: "profile", label: "My Profile", tip: "You: bio, reputation, career history and trophies, how key people see you, your contract and money" },
        (person || !!header.seat.director) && { key: "job", label: "My job", tip: "Decisions waiting for you in your role", badge: count(header.decisions) },
      ],
    },
    {
      key: "team",
      label: "Team",
      items: [
        { key: "squad", label: "Squad", tip: "Players, fitness, stats and contracts" },
        !person && { key: "dynamics", label: "Dynamics", tip: "Dressing-room hierarchy, player happiness, social groups and promises" },
        !person && { key: "states", label: "Player states", tip: "Performance Dynamics: who is lifted or down right now and why, the states log, and what was behind standout performances" },
        (header.seat.manager || !person) && { key: "tactics", label: "Tactics", tip: "Formation, roles and team instructions" },
        !person && { key: "training", label: "Training", tip: "Weekly plan, workload and each player's development" },
        !person && { key: "academy", label: "Youth academy", tip: "Youngsters, youth coaches, facilities and the yearly intake" },
      ],
    },
    {
      key: "matches",
      label: "Matches",
      items: [
        { key: "competitions", label: "Competitions", tip: "All Club (Domestic, Continental, World, Friendlies) and National Team competitions with full dedicated pages" },
        { key: "calendar", label: "Calendar", tip: "Fixtures, key dates, your schedule and reminders" },
        { key: "fixtures", label: "Fixtures", tip: "Your matches this season, or every match in any league round by round (Whole league tab); click a score for match details, stats, line-ups and ratings, or a match to come for a preview" },
        { key: "tables", label: "Tables and stats", tip: "League tables, top scorers and statistics" },
        { key: "cups", label: "Cups", tip: "Cup draws and results, and the European competitions: Supereuro, Premieuro and Segundoeuro League (league phase table, pots, association ranking)" },
        { key: "saved", label: "Saved matches", tip: "Matches you kept in full: watch the whole 2D match again with its events, the offside line on offside replays, stats and ratings; rename or delete them. Save a match from the full-time screen" },
      ],
    },
    {
      key: "analytics",
      label: "Analytics",
      items: [
        {
          key: "an:dash",
          label: "Dashboard",
          tip: "Analytics home: ask the analyst a question in plain words and get a chart, the latest match at a glance, panels you pinned from any analytics screen, alerts (\"warn me if his form drops three games in a row\") and CSV export",
        },
        {
          key: "an:match",
          label: "Match analysis",
          tip: "One match in depth: xG timeline, momentum with your shouts and talks marked, player of the match explained, shot map, pass network, heat maps with and without the ball, pressing map and PPDA, danger zones, set-piece routines and 2D replays of the key moments",
        },
        {
          key: "an:player",
          label: "Player analysis",
          tip: "One player in depth: radar and percentile bars against the league in his position, form with his Performance Dynamics states, role fit, compare up to four players (scouted ones too), similar players, workload and injury risk, development forecast, value tracker and hidden-stat hints",
        },
        {
          key: "an:team",
          label: "Team analysis",
          tip: "The team: style fingerprint against every league club, how each tactic and formation has done, best pairs and trios, score states, goals by phase, fatigue after 70 minutes, home and away, and the xG table with the luck index",
        },
        {
          key: "an:opposition",
          label: "Opposition",
          tip: "Any opponent: the analyst's report (shape, key players, weaknesses, recent changes), their tendencies, head-to-head with patterns and the rival manager's profile",
        },
        {
          key: "an:club",
          label: "Club and squad",
          tip: "Age against ability with wages and contracts, wage efficiency per minute and per point, transfer return on every signing, the academy pipeline and injury analytics",
        },
        {
          key: "an:fsw",
          label: "FSW insights",
          tip: "What only FSW measures: Performance Dynamics states against results, mood and morale against ratings, which talks work on which personalities, and the fans' Kickfeed sentiment",
        },
        {
          key: "stats",
          label: "Stat Finder",
          tip: "Notable records found automatically (\"won every game X started\", \"never conceded in the first 15 minutes with a back five\"), a question builder with filters, each player's record with and without him, and the full match log",
        },
      ],
    },
    {
      key: "club",
      label: "Club",
      items: [
        { key: "info", label: "Info", tip: "Club facts: founded, stadium and capacity, location, colours and key people" },
        !(person && !trades) && { key: "transfers", label: "Transfers", tip: "Buy, sell and loan players", badge: count(header.bids_waiting) },
        trades && { key: "recruitment", label: "Recruitment", tip: "Scouting network, scouts, assignments, reports, the weekly recruitment meeting, shortlist, intel, player search and staff" },
        !person && (header.seat.owner || header.seat.manager || !!header.seat.director) && {
          key: "staff",
          label: "Staff",
          tip: "Backroom team and specialists (bigger clubs employ more), contracts and hiring free-agent staff",
        },
        !person && (header.seat.owner || header.seat.manager || !!header.seat.director) && {
          key: "duties",
          label: "Responsibilities",
          tip: "Hand jobs to your staff and set how far they may go alone: do it, ask first or just suggest, with spending and risk limits. Also the promise tracker, the three-season squad plan, staff trust and mistakes",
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
          tip: "Stadium, pitch, training ground and the rest: condition, upgrades, repairs and problems to deal with",
          badge: count(header.facility_alerts),
        },
        {
          key: "club",
          label: header.seat.owner ? "Club and money" : "Club",
          tip: "Finances, sponsors, commercial staff and the board",
          badge: count(header.sponsor_offers),
        },
        { key: "history", label: "History", tip: "Past seasons" },
      ],
    },
    {
      key: "world",
      label: "World",
      items: [
        { key: "news", label: "News", tip: "Match reports, transfers, rumours and awards", badge: count(header.news_unread) },
        { key: "kickfeed", label: "Kickfeed", tip: "The football social network: what players, staff, rivals, fans and journalists post, and your own account", badge: count(header.kickfeed_unread ?? 0) },
        { key: "companies", label: "Companies", tip: "Every sponsor company in the game: kit makers and other brands, how big each one is, which clubs they sponsor; edit, add or remove them" },
        { key: "people", label: "Who knows what", tip: "What people know and think" },
        { key: "editor", label: "Editor", tip: "Edit the world database" },
      ],
    },
    {
      key: "developer",
      label: "Developer",
      items: [
        loadPrefs().devStudio && {
          key: "devstudio",
          label: "Developer Studio",
          tip: "Every gameplay number the game plays by, by category: search, filter, sort and change them live; save, load, import and export presets and mods; test them on the match bench; and see what talks, tiredness and prices do in numbers",
        },
      ],
    },
  ];
  // The sections the core describes itself (see pages/PagePanel).
  for (const p of header.pages ?? []) {
    const g = groups.find((x) => x.key === p.group) ?? groups[0];
    g.items.push({ key: `page:${p.key}`, label: p.label, tip: p.tip, badge: count(p.badge) });
  }
  // Out of work: only what still makes sense without a club.
  if (header.out_of_work) {
    const keep = new Set<string>(["inbox", "profile", "news", "tables", "history", "page:jobs", "people"]);
    for (const g of groups) g.items = g.items.filter((i) => !!i && keep.has(i.key));
  }
  return groups.flatMap((g) => g.items.filter((i): i is NavItem => !!i).map((item) => ({ group: g.key, item })));
}

/** The menu for this seat, in its main groups: sections the seat cannot use are left out. */
export function navGroups(header: CareerHeader): NavGroup[] {
  const items = allItems(header);
  const place = new Map(PLACE.map(([k, g, more], i) => [k, { g, more, i }]));
  const out: NavGroup[] = GROUPS.map((g) => ({ ...g, items: [] }));
  const placed = items.map(({ group, item }, n) => {
    const p = place.get(item.key);
    return { item: { ...item, more: p ? p.more : true }, group: p ? p.g : (OLD_GROUP[group] ?? "world"), order: p ? p.i : PLACE.length + n };
  });
  placed.sort((a, b) => a.order - b.order);
  for (const p of placed) (out.find((g) => g.key === p.group) ?? out[out.length - 1]).items.push(p.item);
  // With only a few screens (out of work), More would hide half of them.
  const total = placed.length;
  return out
    .filter((g) => g.items.length > 0)
    .map((g) => (total <= 10 || g.items.every((i) => i.more) ? { ...g, items: g.items.map((i) => ({ ...i, more: false })) } : g));
}

