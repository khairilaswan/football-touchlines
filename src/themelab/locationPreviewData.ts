import type { LocationPreviewAction } from "../agenda/LocationPanel";
import type { AgendaView, Candidate, EntryView, PersonHere, Place, PlaceInfo, Report, VipArrival } from "../agenda/types";
import { PLACE_TITLE, clockOf, whoKey } from "../agenda/types";
import { resolveCoachActivityLabel, resolveOwnerVisitPlace } from "../agenda/locationHelpers";
import { isSignificantVip } from "../agenda/vipAlerts";

export interface LocationPreviewBundle {
  view: AgendaView;
  candidates: Candidate[];
  notice: string | null;
}

const TRAVEL_MINUTES: Record<Place, Record<Place, number>> = {
  training_ground: { training_ground: 0, academy: 5, office: 20, town: 15, home: 30, boardroom: 20, press_room: 20, stadium: 20, hotel: 25 },
  academy: { training_ground: 5, academy: 0, office: 20, town: 15, home: 30, boardroom: 20, press_room: 20, stadium: 20, hotel: 25 },
  office: { training_ground: 20, academy: 20, office: 0, town: 10, home: 25, boardroom: 2, press_room: 5, stadium: 5, hotel: 15 },
  town: { training_ground: 15, academy: 15, office: 10, town: 0, home: 20, boardroom: 10, press_room: 12, stadium: 12, hotel: 10 },
  home: { training_ground: 30, academy: 30, office: 25, town: 20, home: 0, boardroom: 25, press_room: 25, stadium: 25, hotel: 20 },
  boardroom: { training_ground: 20, academy: 20, office: 2, town: 10, home: 25, boardroom: 0, press_room: 5, stadium: 5, hotel: 15 },
  press_room: { training_ground: 20, academy: 20, office: 5, town: 12, home: 25, boardroom: 5, press_room: 0, stadium: 2, hotel: 15 },
  stadium: { training_ground: 20, academy: 20, office: 5, town: 12, home: 25, boardroom: 5, press_room: 2, stadium: 0, hotel: 15 },
  hotel: { training_ground: 25, academy: 25, office: 15, town: 10, home: 20, boardroom: 15, press_room: 15, stadium: 15, hotel: 0 },
};

interface RosterEntry {
  person: PersonHere;
  place: Place | null;
  offSiteLabel?: string;
}

const INITIAL_ROSTER: RosterEntry[] = [
  {
    place: "training_ground",
    person: {
      who: { kind: "staff", id: 101 },
      name: "Jamie Stansfield",
      role: "Head of Performance Analysis",
      short_role: "Lead Analyst",
      group: "Manager's office & analysis",
      group_order: 1,
      doing: "Tagging post-match pressing clips for 14:00",
      injured: false,
      walk_in: false,
      spoken: false,
    },
  },
  {
    place: "training_ground",
    person: {
      who: { kind: "staff", id: 102 },
      name: "Sebastián Parrilla",
      role: "Assistant Manager",
      short_role: "Assistant Manager",
      group: "Manager's office & analysis",
      group_order: 1,
      doing: "Setting cones for recovery rondo",
      injured: false,
      walk_in: true,
      spoken: false,
    },
  },
  {
    place: "academy",
    person: {
      who: { kind: "staff", id: 103 },
      name: "Bryce Cavanagh",
      role: "Head of Youth Development",
      short_role: "Head of Youth",
      group: "Academy coaching",
      group_order: 1,
      doing: "Reviewing U21 pressing shape",
      injured: false,
      walk_in: false,
      spoken: false,
    },
  },
  {
    place: "academy",
    person: {
      who: { kind: "player", id: 201 },
      name: "Jack Anderson",
      role: "U21 Central Midfielder",
      short_role: "CM · U21",
      group: "Youth players",
      group_order: 2,
      doing: "Light jogging after minor knock (2d)",
      injured: true,
      walk_in: false,
      spoken: false,
    },
  },
  {
    place: "academy",
    person: {
      who: { kind: "player", id: 202 },
      name: "Teddy Sharman-Lowe",
      role: "Goalkeeper",
      short_role: "GK · First Team",
      group: "Youth players",
      group_order: 2,
      doing: "Working with U21 shot-stopping unit",
      injured: false,
      walk_in: false,
      spoken: false,
    },
  },
  {
    place: null,
    offSiteLabel: "On call · Weekend",
    person: {
      who: { kind: "staff", id: 104 },
      name: "Paul Winstanley",
      role: "Director of Football",
      short_role: "Director of Football",
      group: "Club leadership",
      group_order: 1,
      doing: "Reviewing late-window loan enquiries",
      injured: false,
      walk_in: false,
      spoken: false,
    },
  },
  {
    place: null,
    offSiteLabel: "London",
    person: {
      who: { kind: "agent", id: 301 },
      name: "Marco Bianchi",
      role: "Player Agent",
      short_role: "Agent",
      group: "Contacts",
      group_order: 3,
      doing: "Available for coffee or an informal chat",
      injured: false,
      walk_in: false,
      spoken: false,
    },
  },
  {
    place: null,
    offSiteLabel: "The Chronicle",
    person: {
      who: { kind: "journalist", id: 401 },
      name: "Clara Osei",
      role: "Chief Football Writer · The Chronicle",
      short_role: "Journalist",
      group: "Media",
      group_order: 3,
      doing: "Drafting Sunday match analysis",
      injured: false,
      walk_in: false,
      spoken: false,
    },
  },
];

const EXTRA_PEOPLE_COUNT: Partial<Record<Place, number>> = {
  academy: 26,
};

const DEBRIEF_REPORT: Report = {
  chair: "Sebastián Parrilla",
  chair_role: "Assistant Manager",
  present: ["Sebastián Parrilla", "Bryce Cavanagh", "Jamie Stansfield", "Club Doctor", "Head Physio", "+7 staff"],
  topic: "Post-match staff debrief",
  points: [
    "High-press triggers worked in the first 35 minutes; legs dipped after 70'.",
    "Medical watching: Jordan Henderson (69d), João Pedro (3d), Jack Anderson (2d).",
    "Recommended lighter ball-mastery load for starters on Monday morning.",
  ],
  outcome: "Debrief closed cleanly with updated recovery groups assigned for the week.",
  effects: ["Medical availability list refreshed", "Assistant prepared clips for 14:00 video review"],
  follow_up: ["Confirm João Pedro fitness check before Tuesday's tactical walk-through."],
  held: true,
};

const PLACE_TEMPLATES: Omit<PlaceInfo, "minutes" | "people">[] = [
  {
    place: "training_ground",
    title: "Training ground",
    blurb: "Pitches, medical room, gym, and the manager's office.",
    here_town: true,
    situational: false,
    active_event: "Team meeting at 14:00",
    status_hint: null,
  },
  {
    place: "academy",
    title: "Youth academy",
    blurb: "Youth pitches, classrooms, and U21/U18 training facilities.",
    here_town: true,
    situational: false,
    active_event: null,
    status_hint: null,
  },
  {
    place: "office",
    title: "Club office",
    blurb: "Scouting desks, contract room, and recruitment operations.",
    here_town: true,
    situational: false,
    active_event: null,
    status_hint: "Closed for the weekend",
  },
  {
    place: "town",
    title: "In town",
    blurb: "Cafes, restaurants, and discreet spots for informal talks.",
    here_town: true,
    situational: false,
    active_event: null,
    status_hint: "Quiet until lunch & evening",
  },
  {
    place: "home",
    title: "Home",
    blurb: "Step away from the club to unwind or make private calls.",
    here_town: true,
    situational: false,
    active_event: null,
    status_hint: "Rest, unwind or make private calls",
  },
  {
    place: "boardroom",
    title: "Boardroom",
    blurb: "Executive suite overlooking the main stand.",
    here_town: true,
    situational: true,
    active_event: null,
    status_hint: "Only active for board meetings & matchdays",
  },
  {
    place: "press_room",
    title: "Press room",
    blurb: "Broadcast backdrops, podium, and mixed-zone briefing desk.",
    here_town: true,
    situational: true,
    active_event: null,
    status_hint: "Only active for pressers & matchdays",
  },
  {
    place: "stadium",
    title: "Stadium",
    blurb: "Home turf, dressing rooms, and matchday tunnel.",
    here_town: true,
    situational: true,
    active_event: null,
    status_hint: "Matchday venue",
  },
];

function buildPlaces(current: Place, roster: RosterEntry[], today: EntryView[]): PlaceInfo[] {
  const hasTeamMeeting = today.some((e) => e.id === 2 && e.status === "planned");
  return PLACE_TEMPLATES.map((tpl) => {
    const rosterCount = roster.filter((r) => r.place === tpl.place).length;
    const extra = EXTRA_PEOPLE_COUNT[tpl.place] ?? 0;
    return {
      ...tpl,
      active_event: tpl.place === "training_ground" && hasTeamMeeting ? "Team meeting at 14:00" : null,
      minutes: TRAVEL_MINUTES[current][tpl.place] ?? 15,
      people: rosterCount + extra,
    };
  });
}

function buildCandidates(current: Place, roster: RosterEntry[]): Candidate[] {
  return roster
    .filter((r) => r.place !== current)
    .map((r) => ({
      who: r.person.who,
      name: r.person.name,
      role: `${r.person.short_role} · ${r.place ? PLACE_TITLE[r.place] : (r.offSiteLabel ?? "Available")}`,
      default: false,
    }));
}

function slotForMinute(minute: number): "morning" | "afternoon" | "evening" {
  if (minute < 12 * 60) return "morning";
  if (minute < 18 * 60) return "afternoon";
  return "evening";
}

export interface LocationPreviewState extends LocationPreviewBundle {
  roster: RosterEntry[];
  restDay: boolean;
}

const PREVIEW_TRAINING_BLOCKS: [number, number][] = [[9 * 60 + 30, 11 * 60 + 30]];

function buildDynamicRoster(baseRoster: RosterEntry[], minute: number, restDay: boolean): RosterEntry[] {
  const entries: RosterEntry[] = baseRoster.map((r) => {
    if (r.person.who.kind === "staff" && r.person.who.id === 102) {
      const activeSession =
        !restDay && minute >= 9 * 60 + 30 && minute < 11 * 60 + 30
          ? "Morning tactical session"
          : !restDay
            ? "Recovery rondo"
            : null;
      return {
        ...r,
        person: {
          ...r.person,
          doing: resolveCoachActivityLabel({
            isRestDay: restDay,
            role: "assistant",
            activeSessionName: activeSession,
          }),
        },
      };
    }
    return r;
  });

  // Club owner arrives on campus from 09:15 onwards:
  // Option A: Training Ground ("Watching training closely") ONLY when a training session is active and not a rest day;
  // otherwise routed to the Club Office ("Visiting the club office").
  if (minute >= 9 * 60 + 15 && minute < 17 * 60 + 30) {
    const ownerVisit = resolveOwnerVisitPlace({
      isRestDay: restDay,
      isMatchDay: false,
      minute,
      activeTrainingBlocks: PREVIEW_TRAINING_BLOCKS,
      interference: 82,
      wantsTrainingVisit: true,
    });
    const ownerPerson: PersonHere = {
      who: { kind: "owner", id: 1 },
      name: "Todd Boehly",
      role: "Club owner",
      short_role: "Club owner",
      group: ownerVisit.place === "training_ground" ? "Visitors at the training ground" : "Club leadership",
      group_order: 0,
      doing: ownerVisit.doing,
      injured: false,
      walk_in: true,
      spoken: false,
    };
    const alreadyIdx = entries.findIndex((e) => e.person.who.kind === "owner" && e.person.who.id === 1);
    if (alreadyIdx >= 0) {
      entries[alreadyIdx] = {
        ...entries[alreadyIdx],
        place: ownerVisit.place,
        person: { ...ownerPerson, spoken: entries[alreadyIdx].person.spoken },
      };
    } else {
      entries.unshift({ place: ownerVisit.place, person: ownerPerson });
    }
  }
  return entries;
}

function buildVipArrivals(
  roster: RosterEntry[],
  currentPlace: Place,
  date: string,
  minute: number,
): VipArrival[] {
  const out: VipArrival[] = [];
  for (const r of roster) {
    if (!r.place) continue;
    if (!isSignificantVip(r.person.who, r.person.role, r.place)) continue;
    const samePlace = r.place === currentPlace;
    const placeTitle = PLACE_TITLE[r.place];
    const doingText = r.person.doing ? ` — ${r.person.doing.toLowerCase()}` : "";
    out.push({
      id: `${date}|${whoKey(r.person.who)}|${r.place}`,
      who: r.person.who,
      name: r.person.name,
      role: r.person.role,
      place: r.place,
      place_title: placeTitle,
      doing: r.person.doing,
      same_place: samePlace,
      headline: samePlace
        ? `${r.person.name} (${r.person.role}) is here at the ${placeTitle.toLowerCase()}${doingText}.`
        : `${r.person.name} (${r.person.role}) has arrived at the ${placeTitle.toLowerCase()}${doingText}.`,
      minute,
      clock: clockOf(minute),
      phone_sender: "Sebastián Parrilla (Assistant Manager)",
      phone_sender_who: { kind: "staff", id: 102 },
    });
  }
  return out;
}

export function createInitialLocationPreviewState(options?: { restDay?: boolean }): LocationPreviewState {
  const restDay = Boolean(options?.restDay);
  const baseRoster = INITIAL_ROSTER.map((r) => ({ ...r, person: { ...r.person } }));
  const minute = 9 * 60;
  const roster = buildDynamicRoster(baseRoster, minute, restDay);
  const today: EntryView[] = [
    {
      id: 1,
      date: "2026-08-16",
      slot: "morning",
      kind: "club_meeting",
      invitees: Array.from({ length: 12 }, (_, i) => ({ kind: "staff" as const, id: 100 + i })),
      urgent: false,
      routine: true,
      auto: true,
      status: "done",
      outcome: "Sebastián Parrilla held it for you. Post-match debrief complete. Medical watching: Jordan Henderson (69d), João Pedro (3d), Jack Anderson (2d).",
      alerted: false,
      club: null,
      fixture: null,
      reached: true,
      minute: 8 * 60,
      at: "office",
      announced: true,
      conv: null,
      warned: false,
      report: DEBRIEF_REPORT,
      title: "Post-match staff debrief",
      place: "office",
      invitee_names: ["Sebastián Parrilla", "Bryce Cavanagh", "Jamie Stansfield", "Dr. Patel", "Head Physio", "GK Coach", "Set-Piece Coach", "Loan Manager", "U21 Coach", "Sports Scientist", "Chief Scout", "Performance Lead"],
      topics: [["match_debrief", "Post-match debrief", "Review match performance and medical updates"]],
    },
    {
      id: 2,
      date: "2026-08-16",
      slot: "afternoon",
      kind: "team_meeting",
      invitees: Array.from({ length: 35 }, (_, i) => ({ kind: "player" as const, id: 200 + i })),
      urgent: false,
      routine: true,
      auto: true,
      status: "planned",
      outcome: null,
      alerted: false,
      club: null,
      fixture: null,
      reached: true,
      minute: 14 * 60,
      at: "training_ground",
      announced: true,
      conv: null,
      warned: false,
      report: null,
      title: "Post-match video review",
      place: "training_ground",
      invitee_names: [
        "Emiliano Martínez",
        "Teddy Sharman-Lowe",
        ...Array.from({ length: 33 }, (_, i) => `Squad Member ${i + 3}`),
      ],
      topics: [["match_review", "Post-match video review", "Walk the squad through key tactical clips from the last match"]],
    },
  ];

  const current: Place = "training_ground";
  const vipArrivals = buildVipArrivals(roster, current, "2026-08-16", minute);

  const view: AgendaView = {
    active: true,
    now: {
      date: "2026-08-16",
      slot: "morning",
      place: current,
      day_over: false,
      minute,
      away: null,
    },
    places: buildPlaces(current, roster, today),
    here: roster.filter((r) => r.place === current).map((r) => r.person),
    today,
    upcoming: [today[1]],
    recent: [today[0]],
    week: [],
    routines: [],
    kinds: [
      { kind: "team_meeting", title: "Team meeting", place: "training_ground", meeting: true, notice: 0 },
      { kind: "club_meeting", title: "Staff debrief", place: "office", meeting: true, notice: 0 },
    ],
    visit_factor: 1,
    visits_fortnight: 1,
    visit_warning: null,
    crisis: null,
    words: [],
    clock: clockOf(minute),
    town: "London",
    home_town: "London",
    coming_up: ["14:00", "Team meeting"],
    tonight: null,
    in_person: [],
    trip_home: null,
    ongoing: null,
    routine_cards: [],
    presets: [],
    start_place: null,
    start_default: "training_ground",
    start_places: ["training_ground", "office", "academy", "home"],
    day_start: { mode: "first_event" },
    next_day_start: { minute: 9 * 60, clock: "09:00", place: "training_ground", reason: "First training session" },
    scout_match_here: null,
    scouted_today: false,
    match_today: null,
    vip_arrivals: vipArrivals,
  };

  return {
    view,
    candidates: buildCandidates(current, roster),
    notice: null,
    roster,
    restDay,
  };
}

export function setPreviewRestDay(prev: LocationPreviewState, restDay: boolean): LocationPreviewState {
  const baseRoster = prev.roster.filter((r) => r.person.who.kind !== "owner");
  const nextRoster = buildDynamicRoster(baseRoster, prev.view.now.minute, restDay);
  const place = prev.view.now.place;
  return {
    ...prev,
    restDay,
    roster: nextRoster,
    candidates: buildCandidates(place, nextRoster),
    view: {
      ...prev.view,
      places: buildPlaces(place, nextRoster, prev.view.today),
      here: nextRoster.filter((r) => r.place === place).map((r) => r.person),
      vip_arrivals: buildVipArrivals(nextRoster, place, prev.view.now.date, prev.view.now.minute),
    },
  };
}

export function applyLocationPreviewAction(
  prev: LocationPreviewState,
  action: LocationPreviewAction,
): LocationPreviewState {
  const { view, roster } = prev;
  const n = view.now;

  if (action.kind === "go") {
    if (action.place === n.place) return prev;
    const mins = TRAVEL_MINUTES[n.place][action.place] ?? 15;
    const nextMinute = Math.min(22 * 60, n.minute + mins);
    const nextPlace = action.place;
    const nextRoster = buildDynamicRoster(roster, nextMinute, prev.restDay);
    const nextPlaces = buildPlaces(nextPlace, nextRoster, view.today);
    const nextHere = nextRoster.filter((r) => r.place === nextPlace).map((r) => r.person);
    const nextVips = buildVipArrivals(nextRoster, nextPlace, n.date, nextMinute);
    return {
      ...prev,
      roster: nextRoster,
      candidates: buildCandidates(nextPlace, nextRoster),
      notice: `Travelled to ${PLACE_TITLE[nextPlace]} (${mins} min). Clock is now ${clockOf(nextMinute)}.`,
      view: {
        ...view,
        now: {
          ...n,
          place: nextPlace,
          minute: nextMinute,
          slot: slotForMinute(nextMinute),
        },
        clock: clockOf(nextMinute),
        places: nextPlaces,
        here: nextHere,
        vip_arrivals: nextVips,
      },
    };
  }

  if (action.kind === "wait") {
    if (n.day_over || n.minute >= 23 * 60) {
      return { ...prev, notice: "The day is already over. Advance to tomorrow when ready." };
    }
    const nextPlanned = view.today
      .filter((e) => e.status === "planned" && (e.minute ?? 14 * 60) > n.minute)
      .sort((a, b) => (a.minute ?? 14 * 60) - (b.minute ?? 14 * 60))[0];
    const nextEvMin = nextPlanned ? (nextPlanned.minute ?? 14 * 60) : null;

    let target = n.minute;
    if (action.minutes === null) {
      if (nextEvMin === null) {
        return { ...prev, notice: "Nothing else is scheduled today." };
      }
      target = Math.min(23 * 60, nextEvMin);
    } else {
      const clamped = Math.max(5, Math.min(240, action.minutes));
      target = Math.min(23 * 60, n.minute + clamped);
      if (nextEvMin !== null && nextEvMin > n.minute && nextEvMin < target) {
        target = nextEvMin;
      }
    }

    const waited = Math.max(0, target - n.minute);
    const waitLabel = waited < 60 ? `${waited} min` : `${Math.floor(waited / 60)}h ${String(waited % 60).padStart(2, "0")}m`;
    const arrivedAtEvent = nextEvMin !== null && target === nextEvMin && nextPlanned;
    const notice = arrivedAtEvent
      ? `Waited ${waitLabel} until ${nextPlanned.title.toLowerCase()} at ${clockOf(target)}.`
      : `Waited ${waitLabel} at ${PLACE_TITLE[n.place].toLowerCase()}. It is now ${clockOf(target)}.`;
    const nextRoster = buildDynamicRoster(roster, target, prev.restDay);
    const nextPlaces = buildPlaces(n.place, nextRoster, view.today);
    const nextHere = nextRoster.filter((r) => r.place === n.place).map((r) => r.person);
    const nextVips = buildVipArrivals(nextRoster, n.place, n.date, target);

    return {
      ...prev,
      roster: nextRoster,
      candidates: buildCandidates(n.place, nextRoster),
      notice,
      view: {
        ...view,
        now: {
          ...n,
          minute: target,
          slot: slotForMinute(target),
          day_over: target >= 23 * 60,
        },
        clock: clockOf(target),
        places: nextPlaces,
        here: nextHere,
        vip_arrivals: nextVips,
      },
    };
  }

  if (action.kind === "attend") {
    if (n.day_over) return prev;
    const delta = n.place === "home" ? Math.max(60, 21 * 60 - n.minute) : n.place === "academy" ? 90 : 60;
    const nextMinute = Math.min(22 * 60, n.minute + delta);
    const dayOver = n.place === "home";
    const msg =
      n.place === "academy"
        ? `Watched the youth teams (${delta} min). Coaches noted your presence on the touchline.`
        : n.place === "home"
          ? "Unwound at home and wrapped up the day. Advance to tomorrow morning when ready."
          : `Watched training (${delta} min). Sharpness and tactical cohesion ticked up.`;
    return {
      ...prev,
      notice: msg,
      view: {
        ...view,
        now: {
          ...n,
          minute: nextMinute,
          slot: slotForMinute(nextMinute),
          day_over: dayOver,
        },
        clock: clockOf(nextMinute),
      },
    };
  }

  if (action.kind === "hold" || action.kind === "handOver" || action.kind === "cancel") {
    const target = view.today.find((e) => e.id === action.entryId);
    if (!target || target.status !== "planned") return prev;

    const nextToday: EntryView[] = view.today.map((e) => {
      if (e.id !== action.entryId) return e;
      if (action.kind === "hold") {
        return {
          ...e,
          status: "done",
          outcome: "You led the video review personally. Players responded well to the pressing clips.",
          report: {
            chair: "You",
            chair_role: "Manager",
            present: ["First-team squad", "Sebastián Parrilla", "Jamie Stansfield"],
            topic: e.title,
            points: ["Reviewed 4 key transition clips from yesterday's match.", "Reinforced compact midfield spacing out of possession."],
            outcome: "Squad morale steady; tactical familiarity improved.",
            effects: ["Tactical familiarity +2%", "Dressing-room focus sharpened"],
            follow_up: [],
            held: true,
          },
        };
      }
      if (action.kind === "handOver") {
        return {
          ...e,
          status: "done",
          outcome: "Sebastián Parrilla led the video review for you. Squad took the tactical notes on board.",
          report: {
            chair: "Sebastián Parrilla",
            chair_role: "Assistant Manager",
            present: ["First-team squad", "Sebastián Parrilla", "Jamie Stansfield"],
            topic: e.title,
            points: ["Covered defensive transitions and set-piece marking.", "Flagged Emiliano Martínez and centre-backs for strong vocal leadership."],
            outcome: "Completed smoothly in your absence.",
            effects: ["Assistant handled session cleanly"],
            follow_up: ["Check in with captain before next matchday."],
            held: true,
          },
        };
      }
      return {
        ...e,
        status: "cancelled",
        outcome: "Called off. Players given extra recovery time instead.",
      };
    });

    const nextMinute = action.kind === "hold" ? Math.min(22 * 60, n.minute + 45) : n.minute;
    const stillPlanned = nextToday.find((e) => e.status === "planned");
    const notice =
      action.kind === "hold"
        ? `Held ${target.title}. Clock is now ${clockOf(nextMinute)}.`
        : action.kind === "handOver"
          ? `Handed ${target.title} over to Sebastián Parrilla. You can read the report now.`
          : `Called off ${target.title}.`;

    return {
      ...prev,
      notice,
      view: {
        ...view,
        now: { ...n, minute: nextMinute, slot: slotForMinute(nextMinute) },
        clock: clockOf(nextMinute),
        today: nextToday,
        upcoming: nextToday.filter((e) => e.status === "planned"),
        places: buildPlaces(n.place, roster, nextToday),
        coming_up: stillPlanned ? [clockOf(stillPlanned.minute ?? 14 * 60), stillPlanned.title] : null,
      },
    };
  }

  if (action.kind === "summon") {
    const key = whoKey(action.who);
    const found = roster.find((r) => whoKey(r.person.who) === key);
    if (!found) return prev;
    const nextRoster = roster.map((r) =>
      whoKey(r.person.who) === key
        ? { ...r, place: action.place, person: { ...r.person, walk_in: true, doing: `Arrived at ${PLACE_TITLE[action.place]}` } }
        : r,
    );
    const nextMinute = Math.min(22 * 60, n.minute + 10);
    return {
      ...prev,
      roster: nextRoster,
      candidates: buildCandidates(n.place, nextRoster),
      notice: `${found.person.name} came over to ${PLACE_TITLE[action.place]} (10 min). Ready to talk face to face.`,
      view: {
        ...view,
        now: { ...n, minute: nextMinute, slot: slotForMinute(nextMinute) },
        clock: clockOf(nextMinute),
        places: buildPlaces(n.place, nextRoster, view.today),
        here: nextRoster.filter((r) => r.place === n.place).map((r) => r.person),
        vip_arrivals: buildVipArrivals(nextRoster, n.place, n.date, nextMinute),
      },
    };
  }

  if (action.kind === "talk") {
    const key = whoKey(action.person.who);
    const nextRoster = roster.map((r) =>
      whoKey(r.person.who) === key ? { ...r, person: { ...r.person, spoken: true } } : r,
    );
    const nextMinute = Math.min(22 * 60, n.minute + 15);
    return {
      ...prev,
      roster: nextRoster,
      candidates: buildCandidates(n.place, nextRoster),
      notice: `Had a face-to-face chat with ${action.person.name} (${action.person.short_role}). In-person talks carry extra trust.`,
      view: {
        ...view,
        now: { ...n, minute: nextMinute, slot: slotForMinute(nextMinute) },
        clock: clockOf(nextMinute),
        here: nextRoster.filter((r) => r.place === n.place).map((r) => r.person),
        vip_arrivals: buildVipArrivals(nextRoster, n.place, n.date, nextMinute),
      },
    };
  }

  return {
    ...prev,
    notice: "In the full desktop career, this opens away-club travel & live match scouting across the league.",
  };
}

export function applyPreviewContinue(
  prev: LocationPreviewState,
  mode: "smart" | "evening" | "next_day" | "matchday",
  prefs: { autoFlowRoutines: boolean; pauseAtEvening: boolean },
): LocationPreviewState {
  const { view } = prev;
  const n = view.now;
  const EVENING = 18 * 60;

  if (mode === "matchday") {
    return {
      ...prev,
      notice: "Fast-forwarded routines cleanly to Matchday. Ready for pre-match briefing.",
      view: {
        ...view,
        now: { ...n, minute: 14 * 60, slot: "afternoon", day_over: false },
        clock: "14:00",
        coming_up: ["15:00", "Matchday vs Burnley"],
      },
    };
  }

  if (mode === "next_day" || (mode === "smart" && (!prefs.pauseAtEvening || n.minute >= EVENING || n.day_over))) {
    const parts = n.date.split("-").map(Number);
    const nextDateObj = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2] + 1));
    const nextIso = nextDateObj.toISOString().slice(0, 10);
    const autoCount = view.today.filter((e) => e.status === "planned").length;
    const prefix = autoCount > 0 ? `Auto-handled ${autoCount} remaining item${autoCount > 1 ? "s" : ""}. ` : "";
    const nextToday = view.today.map((e) =>
      e.status === "planned" ? { ...e, status: "done" as const, outcome: "Completed automatically." } : e,
    );
    return {
      ...prev,
      notice: `${prefix}Good morning — ${nextIso} at 09:00.`,
      view: {
        ...view,
        now: { ...n, date: nextIso, minute: 9 * 60, slot: "morning", day_over: false },
        clock: "09:00",
        places: buildPlaces(n.place, prev.roster, nextToday),
        today: nextToday,
        upcoming: [],
        coming_up: null,
      },
    };
  }

  // Evening pause or smart stop within today
  const planned = view.today
    .filter((e) => e.status === "planned" && (e.minute ?? 14 * 60) >= n.minute)
    .sort((a, b) => (a.minute ?? 14 * 60) - (b.minute ?? 14 * 60));

  const nextPriority = prefs.autoFlowRoutines
    ? planned.find((e) => !e.routine || e.urgent || (!e.auto && (e.kind === "press_conference" || e.kind === "board_meeting" || e.kind === "team_meeting" || e.kind === "club_meeting")))
    : planned[0];

  if (mode === "smart" && nextPriority && (nextPriority.minute ?? 14 * 60) <= EVENING) {
    const targetMin = nextPriority.minute ?? 14 * 60;
    const autoDone = planned.filter((e) => e.id !== nextPriority.id && (e.minute ?? 14 * 60) < targetMin);
    const autoIds = new Set(autoDone.map((e) => e.id));
    const nextToday = view.today.map((e) =>
      autoIds.has(e.id) ? { ...e, status: "done" as const, outcome: "Handled automatically." } : e,
    );
    return {
      ...prev,
      notice: `${autoDone.length > 0 ? `Auto-handled ${autoDone.length} routine item${autoDone.length > 1 ? "s" : ""}. ` : ""}Stopped at ${nextPriority.title} (${clockOf(targetMin)}).`,
      view: {
        ...view,
        now: { ...n, minute: targetMin, slot: slotForMinute(targetMin), day_over: false },
        clock: clockOf(targetMin),
        places: buildPlaces(n.place, prev.roster, nextToday),
        today: nextToday,
        upcoming: nextToday.filter((e) => e.status === "planned"),
      },
    };
  }

  if (n.minute >= EVENING) {
    return {
      ...prev,
      notice: `It is already ${clockOf(n.minute)}. Click Next Day when you are ready for tomorrow.`,
    };
  }

  const autoCompleted = planned.filter((e) => (e.minute ?? 14 * 60) <= EVENING);
  const autoIds = new Set(autoCompleted.map((e) => e.id));
  const nextToday = view.today.map((e) =>
    autoIds.has(e.id) ? { ...e, status: "done" as const, outcome: "Handled automatically during auto-flow." } : e,
  );
  const stillLeft = nextToday.find((e) => e.status === "planned");
  return {
    ...prev,
    notice:
      autoCompleted.length > 0
        ? `Auto-handled ${autoCompleted.length} routine item${autoCompleted.length > 1 ? "s" : ""}. Evening (18:00) — free time until tomorrow.`
        : "Evening (18:00). Free time until you move to tomorrow.",
    view: {
      ...view,
      now: { ...n, minute: EVENING, slot: "evening", day_over: false },
      clock: "18:00",
      places: buildPlaces(n.place, prev.roster, nextToday),
      today: nextToday,
      upcoming: nextToday.filter((e) => e.status === "planned"),
      coming_up: stillLeft ? [clockOf(stillLeft.minute ?? 19 * 60), stillLeft.title] : null,
    },
  };
}
