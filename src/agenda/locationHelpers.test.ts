import test from "node:test";
import assert from "node:assert/strict";
import {
  computeLocationParallax,
  filterHereGroups,
  getPlaceSceneMeta,
  groupHerePeople,
  partitionPlaces,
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
