import type { PersonHere, Place, PlaceInfo } from "./types";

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
