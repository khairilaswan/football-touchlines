import type { AgendaView, PersonHere, Place, PlaceInfo } from "./types";

export interface PlaceSceneMeta {
  img: string;
  areaLabel: string;
  outdoor?: boolean;
}

export const PLACE_SCENE_META: Record<Place, PlaceSceneMeta> = {
  training_ground: {
    img: "/v2/training.jpg",
    areaLabel: "First-team pitches & complex",
    outdoor: true,
  },
  academy: {
    img: "/v2/academy.jpg",
    areaLabel: "Youth academy complex",
    outdoor: false,
  },
  office: {
    img: "/v2/office.jpg",
    areaLabel: "Club offices & executive floor",
    outdoor: false,
  },
  town: {
    img: "/v2/shop.jpg",
    areaLabel: "Cafes, restaurants & town centre",
    outdoor: false,
  },
  home: {
    img: "/v2/home.jpg",
    areaLabel: "Private residence",
    outdoor: false,
  },
  boardroom: {
    img: "/v2/boardroom.jpg",
    areaLabel: "Executive boardroom",
    outdoor: false,
  },
  press_room: {
    img: "/v2/press.jpg",
    areaLabel: "Media theatre & press suite",
    outdoor: false,
  },
  stadium: {
    img: "/v2/stadium.jpg",
    areaLabel: "Matchday stadium & tunnel",
    outdoor: true,
  },
  hotel: {
    img: "/v2/home.jpg",
    areaLabel: "Away team hotel",
    outdoor: false,
  },
};

export function getPlaceSceneMeta(place: Place): PlaceSceneMeta {
  return PLACE_SCENE_META[place] ?? PLACE_SCENE_META.training_ground;
}

/**
 * Computes clamped mouse-parallax translation offsets in pixels.
 * Respects reduced motion by returning zeroed offsets.
 */
export function computeLocationParallax(
  normX: number,
  normY: number,
  reducedMotion = false,
  strengthX = 16,
  strengthY = 9,
): { x: number; y: number } {
  if (reducedMotion || !Number.isFinite(normX) || !Number.isFinite(normY)) {
    return { x: 0, y: 0 };
  }
  const cx = Math.max(-0.5, Math.min(0.5, normX));
  const cy = Math.max(-0.5, Math.min(0.5, normY));
  return {
    x: Number((-cx * strengthX).toFixed(2)),
    y: Number((-cy * strengthY).toFixed(2)),
  };
}

/**
 * Splits campus places into active core places (always shown, plus any
 * situational venue that is current, occupied, or has an event today)
 * and quiet situational event venues (boardroom, press room, stadium).
 */
export function partitionPlaces(
  places: PlaceInfo[],
  currentPlace: Place,
): { corePlaces: PlaceInfo[]; quietVenues: PlaceInfo[] } {
  const corePlaces: PlaceInfo[] = [];
  const quietVenues: PlaceInfo[] = [];
  for (const info of places) {
    const isCore = !info.situational || info.place === currentPlace || info.people > 0 || !!info.active_event;
    if (isCore) corePlaces.push(info);
    else quietVenues.push(info);
  }
  return { corePlaces, quietVenues };
}

/**
 * Formats the subtitle detail shown on a Location venue card.
 * Keeps people counts visible even on the current venue card so headcounts
 * never appear to jump to another venue when the manager travels.
 */
export function formatVenueCardDetail(info: PlaceInfo, isHere: boolean, isSoon: boolean): string {
  if (isSoon) return "Coming soon";
  if (info.people > 0) {
    const countLabel = `${info.people} ${info.people === 1 ? "person" : "people"}`;
    return isHere ? `${countLabel} here with you` : countLabel;
  }
  if (info.status_hint) return info.status_hint;
  return isHere ? "Quiet here" : "Quiet";
}

/**
 * Pure mirror of the core away-trip squad presence rule:
 * ensures the travelling squad is in at most one venue ("hotel" or "stadium")
 * at any minute on an away trip, never duplicated across both.
 */
export function resolveAwayMatchdaySquadPlace(params: {
  matchTodayInAwayTown: boolean;
  matchFinished: boolean;
  atMatch: boolean;
  kickoffMinute: number;
  currentMinute: number;
  awayMatchTomorrow: boolean;
}): "hotel" | "stadium" | null {
  if (params.matchTodayInAwayTown) {
    if (params.atMatch) return "stadium";
    const arriveStadium = Math.max(0, params.kickoffMinute - 120);
    const leaveStadium = params.kickoffMinute + 150;
    if (params.matchFinished && params.currentMinute >= leaveStadium) return "hotel";
    return params.currentMinute >= arriveStadium ? "stadium" : "hotel";
  }
  if (params.awayMatchTomorrow) return "hotel";
  return null;
}

export interface LocationNoticePayload {
  message: string;
  view?: AgendaView;
  /** Show the city map as well. */
  city?: boolean;
  seq: number;
}

let pendingLocationNotice: LocationNoticePayload | null = null;
let locationNoticeSeq = 0;
const locationNoticeListeners = new Set<(payload: LocationNoticePayload) => void>();

/**
 * Publishes a travel/location notice from top-bar quick travel so LocationPanel
 * displays it immediately—whether it is already mounted or mounts right after
 * switching to the Location screen.
 */
export function publishLocationNotice(message: string, view?: AgendaView, city?: boolean): LocationNoticePayload {
  const payload: LocationNoticePayload = { message, view, city, seq: ++locationNoticeSeq };
  if (locationNoticeListeners.size > 0) {
    pendingLocationNotice = null;
    locationNoticeListeners.forEach((fn) => fn(payload));
  } else {
    pendingLocationNotice = payload;
  }
  return payload;
}

/** Reads and clears any pending travel notice when LocationPanel mounts. */
export function consumePendingLocationNotice(): LocationNoticePayload | null {
  const next = pendingLocationNotice;
  pendingLocationNotice = null;
  return next;
}

/** Subscribes to live travel notices while LocationPanel is mounted. */
export function subscribeLocationNotice(fn: (payload: LocationNoticePayload) => void): () => void {
  locationNoticeListeners.add(fn);
  return () => {
    locationNoticeListeners.delete(fn);
  };
}

export interface HereGroup {
  group: string;
  order: number;
  people: PersonHere[];
}

/** Groups people present at the current venue by department, sorted by group_order then name. */
export function groupHerePeople(here: PersonHere[]): HereGroup[] {
  const map = new Map<string, HereGroup>();
  for (const p of here) {
    const g = p.group || "Here";
    const existing = map.get(g);
    if (existing) {
      existing.people.push(p);
    } else {
      map.set(g, { group: g, order: p.group_order ?? 10, people: [p] });
    }
  }
  return [...map.values()].sort((a, b) => a.order - b.order || a.group.localeCompare(b.group));
}

/** Filters grouped people by selected zone tab and free-text query. */
export function filterHereGroups(groups: HereGroup[], selectedGroup: string, query: string): HereGroup[] {
  const q = query.trim().toLowerCase();
  return groups
    .filter((g) => selectedGroup === "all" || g.group === selectedGroup)
    .map((g) => ({
      ...g,
      people: q
        ? g.people.filter(
            (p) =>
              p.name.toLowerCase().includes(q) ||
              p.short_role.toLowerCase().includes(q) ||
              p.role.toLowerCase().includes(q) ||
              p.doing.toLowerCase().includes(q),
          )
        : g.people,
    }))
    .filter((g) => g.people.length > 0);
}

/** Filters expected squad players who are not currently on site by the Location search query. */
export function filterNotHere(people: PersonHere[] | undefined, query: string): PersonHere[] {
  if (!people || people.length === 0) return [];
  const q = query.trim().toLowerCase();
  if (!q) return people;
  return people.filter(
    (p) =>
      p.name.toLowerCase().includes(q) ||
      p.short_role.toLowerCase().includes(q) ||
      p.role.toLowerCase().includes(q) ||
      p.doing.toLowerCase().includes(q),
  );
}

/**
 * Pure mirror of the core Option A owner training-ground rule:
 * the owner only visits the training ground to watch training when a real squad
 * training block is active (with a 15-minute pre-session arrival window), never
 * on rest days or matchdays—falling back to the club office instead.
 */
export function resolveOwnerVisitPlace(params: {
  isRestDay: boolean;
  isMatchDay: boolean;
  minute: number;
  activeTrainingBlocks: [number, number][];
  interference: number;
  wantsTrainingVisit: boolean;
}): { place: "training_ground" | "office"; doing: string; until: number } {
  if (!params.isRestDay && !params.isMatchDay && params.interference >= 65 && params.wantsTrainingVisit) {
    const active = params.activeTrainingBlocks.find(
      ([start, end]) => params.minute >= Math.max(0, start - 15) && params.minute < end,
    );
    if (active) {
      return {
        place: "training_ground",
        doing: "Watching training closely",
        until: active[1],
      };
    }
  }
  return {
    place: "office",
    doing: "Visiting the club office",
    until: 17 * 60 + 30,
  };
}

/** Pure mirror of the core rest-day coaching staff activity rule. */
export function resolveCoachActivityLabel(params: {
  isRestDay: boolean;
  role: "assistant" | "set_piece" | "goalkeeper" | "coach";
  activeSessionName: string | null;
}): string {
  if (params.isRestDay) {
    switch (params.role) {
      case "set_piece":
        return "Studying opponent set pieces (rest day)";
      case "goalkeeper":
        return "Reviewing goalkeeper footage (rest day)";
      case "assistant":
        return "Planning upcoming sessions (rest day)";
      default:
        return "Reviewing footage & planning sessions (rest day)";
    }
  }
  if (params.activeSessionName) {
    const clean = params.activeSessionName.trim().toLowerCase();
    return clean.endsWith("session") ? `Running ${clean}` : `Running ${clean} session`;
  }
  return "On the training pitch";
}
