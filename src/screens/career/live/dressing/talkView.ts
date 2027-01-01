import type { FacilitiesView, ClubInfo } from "../../../../facilities/types";
import type { Rooms } from "../../../../facilities/estate/dressingRoom";
import type { LiveStart } from "../../../../types";

// Which screen a team talk opens in, and whose dressing room it is.

export type TalkView = "room" | "text";
const key = "fsw.talk.view";

export const savedTalkView = (value: string | null = localStorage.getItem(key)): TalkView | null =>
  value === "room" || value === "text" ? value : null;
export const saveTalkView = (view: TalkView) => localStorage.setItem(key, view);

/** The room unless the player chose the text, or this PC has no graphics card or too little memory for it. */
export function openingTalkView(saved: TalkView | null, software: () => boolean, short: boolean): TalkView {
  return saved ?? (short || software() ? "text" : "room");
}

/** A guest gets a plain room in no club's colours, and his own shirts bring in the only ones. */
const VISITORS: Rooms = {
  club: "",
  primary: "#54606b",
  secondary: "#c3cacf",
  lots: [{ row: { kind: "locker_room", level: 2, condition: 82 } }],
};

/** The club's own room as it is today, when the team plays at home in its own ground. */
export function roomFor(
  { visuals, stadium, ...teams }: Pick<LiveStart, "home" | "away" | "stadium" | "visuals">,
  side: number,
  view: Pick<FacilitiesView, "club" | "stadium" | "facilities"> | null,
  info: Pick<ClubInfo, "id" | "kit"> | null,
): Rooms {
  const row = view?.facilities.find((f) => f.kind === "locker_room");
  if (side !== 0 || !row || !info || info.id !== teams.home.club_id) return VISITORS;
  // A final at another ground is no home match, whoever comes first on the sheet.
  const ground = view!.stadium;
  const same = ground?.id !== undefined && visuals?.stadium_id !== undefined ? ground.id === visuals.stadium_id : ground?.name === stadium;
  if (ground && !same) return VISITORS;
  return {
    club: view!.club,
    primary: info.kit?.primary || "#185987",
    secondary: info.kit?.secondary || "#f4f2db",
    // Even a club without a proper room has somewhere to sit.
    lots: [{ row: { kind: "locker_room", level: Math.max(1, row.level), condition: row.condition } }],
  };
}
