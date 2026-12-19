import test from "node:test";
import assert from "node:assert/strict";
import {
  computeLocationParallax,
  consumePendingLocationNotice,
  filterHereGroups,
  formatVenueCardDetail,
  getPlaceSceneMeta,
  groupHerePeople,
  partitionPlaces,
  publishLocationNotice,
  resolveAwayMatchdaySquadPlace,
  resolveCoachActivityLabel,
  resolveOwnerVisitPlace,
  subscribeLocationNotice,
} from "./locationHelpers";
import type { PersonHere, PlaceInfo } from "./types";

test("getPlaceSceneMeta maps every venue to its backdrop and outdoor flag", () => {
  assert.equal(getPlaceSceneMeta("training_ground").img, "/v2/training.jpg");
  assert.equal(getPlaceSceneMeta("training_ground").outdoor, true);
  assert.equal(getPlaceSceneMeta("academy").img, "/v2/academy.jpg");
  assert.equal(getPlaceSceneMeta("boardroom").img, "/v2/boardroom.jpg");
  assert.equal(getPlaceSceneMeta("press_room").img, "/v2/press.jpg");
  assert.equal(getPlaceSceneMeta("stadium").outdoor, true);
});

test("computeLocationParallax clamps normalized coordinates and honors reduced motion", () => {
  assert.deepEqual(computeLocationParallax(0.5, -0.5, false, 16, 10), { x: -8, y: 5 });
  assert.deepEqual(computeLocationParallax(5, -5, false, 16, 10), { x: -8, y: 5 });
  assert.deepEqual(computeLocationParallax(0.3, 0.2, true, 16, 10), { x: 0, y: 0 });
});

test("partitionPlaces separates core venues from quiet situational venues while promoting active event rooms", () => {
  const places: PlaceInfo[] = [
    { place: "training_ground", title: "Training ground", blurb: "", people: 4, minutes: 0, here_town: true, situational: false, active_event: "Team meeting at 14:00", status_hint: null },
    { place: "academy", title: "Youth academy", blurb: "", people: 29, minutes: 5, here_town: true, situational: false, active_event: null, status_hint: null },
    { place: "boardroom", title: "Boardroom", blurb: "", people: 0, minutes: 20, here_town: true, situational: true, active_event: null, status_hint: "Only active for board meetings" },
    { place: "press_room", title: "Press room", blurb: "", people: 0, minutes: 20, here_town: true, situational: true, active_event: "Pre-match presser at 12:00", status_hint: null },
    { place: "stadium", title: "Stadium", blurb: "", people: 0, minutes: 20, here_town: true, situational: true, active_event: null, status_hint: "Matchday venue" },
  ];

  const { corePlaces, quietVenues } = partitionPlaces(places, "training_ground");
  assert.deepEqual(
    corePlaces.map((p) => p.place),
    ["training_ground", "academy", "press_room"],
  );
  assert.deepEqual(
    quietVenues.map((p) => p.place),
    ["boardroom", "stadium"],
  );
});

test("groupHerePeople and filterHereGroups group by order and filter cleanly", () => {
  const people: PersonHere[] = [
    { who: { kind: "player", id: 1 }, name: "Emiliano Martínez", role: "Goalkeeper", short_role: "GK", group: "First-Team Squad", group_order: 3, doing: "Warm-up", injured: false, walk_in: false, spoken: false },
    { who: { kind: "staff", id: 2 }, name: "Jamie Stansfield", role: "Lead Analyst", short_role: "Analyst", group: "Manager's Office & Analysis", group_order: 1, doing: "Cutting video clips", injured: false, walk_in: false, spoken: false },
    { who: { kind: "staff", id: 3 }, name: "Sebastián Parrilla", role: "Assistant Manager", short_role: "Asst Mgr", group: "Manager's Office & Analysis", group_order: 1, doing: "Setting up cones", injured: false, walk_in: false, spoken: false },
  ];

  const groups = groupHerePeople(people);
  assert.deepEqual(
    groups.map((g) => g.group),
    ["Manager's Office & Analysis", "First-Team Squad"],
  );
  assert.equal(groups[0].people.length, 2);

  const filtered = filterHereGroups(groups, "all", "video");
  assert.equal(filtered.length, 1);
  assert.equal(filtered[0].people[0].name, "Jamie Stansfield");
});

test("formatVenueCardDetail keeps headcounts visible on current venue cards", () => {
  const hotel: PlaceInfo = {
    place: "hotel",
    title: "Hotel",
    blurb: "Team hotel",
    people: 42,
    minutes: 20,
    here_town: true,
    situational: false,
    active_event: null,
    status_hint: null,
  };
  const quietStadium: PlaceInfo = {
    place: "stadium",
    title: "Stadium",
    blurb: "Away ground",
    people: 0,
    minutes: 20,
    here_town: true,
    situational: true,
    active_event: "Matchday · KO 15:00",
    status_hint: "Squad arrives around 13:00",
  };

  assert.equal(formatVenueCardDetail(hotel, true, false), "42 people here with you");
  assert.equal(formatVenueCardDetail(hotel, false, false), "42 people");
  assert.equal(formatVenueCardDetail(quietStadium, true, false), "Squad arrives around 13:00");
  assert.equal(formatVenueCardDetail(quietStadium, false, false), "Squad arrives around 13:00");
  assert.equal(formatVenueCardDetail({ ...quietStadium, status_hint: null }, true, false), "Quiet here");
  assert.equal(formatVenueCardDetail({ ...quietStadium, status_hint: null }, false, false), "Quiet");
});

test("resolveAwayMatchdaySquadPlace puts the travelling squad in exactly one place at a time", () => {
  // 09:40 on a 15:00 away matchday -> squad is still at the team hotel (not stadium).
  assert.equal(
    resolveAwayMatchdaySquadPlace({
      matchTodayInAwayTown: true,
      matchFinished: false,
      atMatch: false,
      kickoffMinute: 15 * 60,
      currentMinute: 9 * 60 + 40,
      awayMatchTomorrow: false,
    }),
    "hotel",
  );

  // 13:00 (2h before 15:00 KO) -> squad moves to stadium (hotel becomes empty).
  assert.equal(
    resolveAwayMatchdaySquadPlace({
      matchTodayInAwayTown: true,
      matchFinished: false,
      atMatch: false,
      kickoffMinute: 15 * 60,
      currentMinute: 13 * 60,
      awayMatchTomorrow: false,
    }),
    "stadium",
  );

  // Post-match (17:30 after 15:00 KO finished) -> squad returns to hotel.
  assert.equal(
    resolveAwayMatchdaySquadPlace({
      matchTodayInAwayTown: true,
      matchFinished: true,
      atMatch: false,
      kickoffMinute: 15 * 60,
      currentMinute: 17 * 60 + 30,
      awayMatchTomorrow: false,
    }),
    "hotel",
  );

  // Night before away match -> squad is at the hotel.
  assert.equal(
    resolveAwayMatchdaySquadPlace({
      matchTodayInAwayTown: false,
      matchFinished: false,
      atMatch: false,
      kickoffMinute: 15 * 60,
      currentMinute: 19 * 60,
      awayMatchTomorrow: true,
    }),
    "hotel",
  );
});

test("location notice bus delivers live to mounted panels and queues when unmounted", () => {
  // Mounted subscriber receives immediately without leaving a stale queued notice.
  const received: string[] = [];
  const unsub = subscribeLocationNotice((p) => received.push(p.message));
  publishLocationNotice("You head to the stadium (20 min). It is 10:20.");
  assert.deepEqual(received, ["You head to the stadium (20 min). It is 10:20."]);
  assert.equal(consumePendingLocationNotice(), null);
  unsub();

  // When no panel is mounted (switching from another tab), notice is queued for mount.
  publishLocationNotice("You head to the hotel (20 min). It is 10:40.");
  const consumed = consumePendingLocationNotice();
  assert.equal(consumed?.message, "You head to the hotel (20 min). It is 10:40.");
  assert.equal(consumePendingLocationNotice(), null);
});

test("resolveOwnerVisitPlace moves owner to club office on rest days and only watches training during active sessions", () => {
  // Rest day at 10:00 -> owner goes to club office, NEVER training ground.
  const restDay = resolveOwnerVisitPlace({
    isRestDay: true,
    isMatchDay: false,
    minute: 10 * 60,
    activeTrainingBlocks: [],
    interference: 90,
    wantsTrainingVisit: true,
  });
  assert.equal(restDay.place, "office");
  assert.equal(restDay.doing, "Visiting the club office");

  // Training day outside active session (08:30 before 10:00-12:00 training) -> club office.
  const tooEarly = resolveOwnerVisitPlace({
    isRestDay: false,
    isMatchDay: false,
    minute: 8 * 60 + 30,
    activeTrainingBlocks: [[10 * 60, 12 * 60]],
    interference: 90,
    wantsTrainingVisit: true,
  });
  assert.equal(tooEarly.place, "office");

  // Training day inside active morning block (10:00) -> watches training until 12:00.
  const duringSession = resolveOwnerVisitPlace({
    isRestDay: false,
    isMatchDay: false,
    minute: 10 * 60,
    activeTrainingBlocks: [[10 * 60, 12 * 60]],
    interference: 90,
    wantsTrainingVisit: true,
  });
  assert.equal(duringSession.place, "training_ground");
  assert.equal(duringSession.doing, "Watching training closely");
  assert.equal(duringSession.until, 12 * 60);
});

test("resolveCoachActivityLabel shows rest-day planning instead of running recovery session on rest days", () => {
  assert.equal(
    resolveCoachActivityLabel({ isRestDay: true, role: "assistant", activeSessionName: "Recovery" }),
    "Planning upcoming sessions (rest day)",
  );
  assert.equal(
    resolveCoachActivityLabel({ isRestDay: true, role: "coach", activeSessionName: "Recovery" }),
    "Reviewing footage & planning sessions (rest day)",
  );
  assert.equal(
    resolveCoachActivityLabel({ isRestDay: false, role: "coach", activeSessionName: "Recovery" }),
    "Running recovery session",
  );
});
