import { invoke } from "@tauri-apps/api/core";
import { api, koText, niceDate, ordinal } from "../api";
import type { CareerHeader, Message, TableView, TacticView } from "../types";
import type { SpotId } from "../home/desk";
import { moveIn } from "../home/looks";
import { officeOf } from "../home/plans";
import type { Facts, HomeLook, HomeView, OfficeView } from "../home/types";

export const officeApi = {
  view: () => invoke<OfficeView>("office_view"),
  /** Keep this look. `null` brings back the first one. */
  decorate: (look: HomeLook | null) => invoke<OfficeView>("office_decorate", { look }),
};

const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
  MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** What the things in the office show. */
export function factsOf(header: Pick<CareerHeader, "date" | "club_id" | "next_fixture">, inbox: Message[], table: TableView | null, tactic: TacticView | null): Facts {
  const [y, m, d] = header.date.split("-").map(Number),
    { next_fixture: next } = header,
    list = inbox.filter((i) => !i.archived),
    // What is unread comes first.
    unread = list.filter((i) => !i.read);
  return {
    unread: unread.length,
    subjects: [...unread, ...list.filter((i) => i.read)].slice(0, 6).map((i) => i.subject),
    day: [WEEKDAYS[new Date(Date.UTC(y, m - 1, d)).getUTCDay()], String(d), `${MONTHS[m - 1]} ${y}`],
    next: next && { title: `${next.home} v ${next.away}`, when: [niceDate(next.date, false), koText(next)].filter(Boolean).join(" · ") },
    table: table?.rows.length
      ? { name: table.name, rows: table.rows.map(({ position, club, played, points, club_id }) => ({ position, club, played, points, mine: club_id === header.club_id })) }
      : null,
    shape: tactic?.slots.map(({ x, y }) => ({ x, y })) ?? [],
    formation: tactic?.tactic.formation ?? "",
  };
}
/** Each thing works without the others. Only the day has to be known. */
async function loadFacts(): Promise<Facts> {
  const header = await api.careerHeader(),
    [inbox, table, tactic] = await Promise.all([api.inbox().catch(() => []), api.leagueTable(header.competition_id).catch(() => null), api.tacticView().catch(() => null)]);
  return factsOf(header, inbox, table, tactic);
}

/** The office as a home that can be drawn. After a move to a bigger room the furniture comes along. */
export function officeHome({ level, made_for, look, ...view }: OfficeView, facts: Facts): HomeView {
  return {
    ...view,
    kind: null,
    title: "Your office",
    held: view.club,
    size: 0,
    economy: 0,
    facts,
    office: level,
    look: look && made_for !== level ? moveIn(officeOf(made_for), officeOf(level), look) : look,
  };
}
export const loadOffice = async () => officeHome(...(await Promise.all([officeApi.view(), loadFacts()])));

/** The screen that each thing opens. The door leads to the other places of the club. */
export const screenOf = (id: Exclude<SpotId, "door">, next: boolean) =>
  ({ inbox: "inbox", phone: "kickfeed", diary: "schedule", match: next ? "page:prep" : "fixtures", tactics: "tactics", table: "tables", trophies: "history" })[id] as
    "inbox" | "kickfeed" | "schedule" | "page:prep" | "fixtures" | "tactics" | "tables" | "history";

export interface Sign {
  icon: string;
  title: string;
  /** What is new there. */
  sub: string;
  badge?: number;
}
/** What the label of each thing says. */
export function signsOf({ unread, day, next, table, formation }: Facts): Record<SpotId, Sign> {
  const mine = table?.rows.find((r) => r.mine);
  return {
    inbox: { icon: "💻", title: "Inbox", sub: unread ? `${unread} unread` : "Nothing new", badge: unread || undefined },
    phone: { icon: "📱", title: "Kickfeed", sub: "Fans and rumours" },
    diary: { icon: "📅", title: "Diary", sub: day[0] ? `${day[0]} ${day[1]}` : "Your schedule" },
    match: { icon: "📝", title: "Next match", sub: next?.title ?? "Nothing planned" },
    tactics: { icon: "📋", title: "Tactics", sub: formation || "Formation and roles" },
    table: { icon: "📺", title: "League table", sub: mine ? (mine.played ? `${ordinal(mine.position)} in ${table!.name}` : table!.name) : "All tables" },
    trophies: { icon: "🏆", title: "Club history", sub: "Seasons and honours" },
    door: { icon: "🚪", title: "Leave", sub: "Other places of the club" },
  };
}

/** One choice for the office screen and for meetings: in 3D, or the photo and the plain chat. */
export const OFFICE_VIEW = "fsw.office.view";
