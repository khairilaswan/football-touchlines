import assert from "node:assert/strict";
import test from "node:test";
import { createDefaultLayout, createDefaultMenus, normalizeLayout } from "./defaults";
import { LAYOUT_SCHEMA_VERSION } from "./types";

test("createDefaultMenus defines 8 pillars with Overview first for each category", () => {
  const menus = createDefaultMenus();
  assert.deepEqual(
    menus.map((g) => [g.id, g.label]),
    [
      ["office", "Portal"],
      ["team", "Team"],
      ["youth", "Academy"],
      ["matches", "Competitions"],
      ["transfers", "Transfers"],
      ["club", "Club"],
      ["social", "Social"],
      ["world", "World"],
    ],
  );

  const firstTargets = Object.fromEntries(
    menus.map((g) => [g.id, g.items[0]?.kind === "item" ? g.items[0].target : null]),
  );
  assert.deepEqual(firstTargets, {
    office: "home",
    team: "team_overview",
    youth: "academy_overview",
    matches: "competitions_overview",
    transfers: "transfers_overview",
    club: "club_overview",
    social: "social_overview",
    world: "world_overview",
  });
});

test("normalizeLayout migrates v2 layouts to v3 with Social pillar, renamed groups, and overview pages", () => {
  const v2Layout = {
    version: 2,
    name: "Saved v2",
    menus: [
      {
        id: "office",
        label: "Portal",
        icon: "home",
        tip: "",
        items: [
          { kind: "item", id: "office-home", target: "home", label: "Home" },
          {
            kind: "item",
            id: "office-people",
            target: "contacts",
            label: "People & Talk",
            subtabs: [
              { target: "contacts", label: "Contacts" },
              { target: "page:grapevine", label: "Grapevine" },
            ],
          },
        ],
      },
      {
        id: "team",
        label: "Team",
        icon: "squad",
        tip: "",
        items: [{ kind: "item", id: "team-squad", target: "squad", label: "Squad" }],
      },
      {
        id: "youth",
        label: "Academy & Reserves",
        icon: "academy",
        tip: "",
        items: [{ kind: "item", id: "youth-academy", target: "academy", label: "Youth Academy" }],
      },
      {
        id: "matches",
        label: "Matches",
        icon: "fixtures",
        tip: "",
        items: [{ kind: "item", id: "matches-fixtures", target: "fixtures", label: "Fixtures" }],
      },
      {
        id: "transfers",
        label: "Transfers",
        icon: "transfers",
        tip: "",
        items: [{ kind: "item", id: "transfers-main", target: "transfers", label: "Transfers" }],
      },
      {
        id: "club",
        label: "Club",
        icon: "club",
        tip: "",
        items: [{ kind: "item", id: "club-board", target: "board", label: "Board" }],
      },
      {
        id: "world",
        label: "World",
        icon: "group:world",
        tip: "",
        items: [
          { kind: "item", id: "world-news", target: "news", label: "News" },
          { kind: "item", id: "world-kickfeed", target: "kickfeed", label: "Kickfeed" },
          { kind: "item", id: "world-hub", target: "page:world", label: "World & Awards" },
        ],
      },
    ],
    pages: {},
  };

  const migrated = normalizeLayout(v2Layout);
  assert.equal(migrated.version, LAYOUT_SCHEMA_VERSION);
  assert.equal(migrated.menus.find((g) => g.id === "youth")?.label, "Academy");
  assert.equal(migrated.menus.find((g) => g.id === "matches")?.label, "Competitions");

  const social = migrated.menus.find((g) => g.id === "social");
  assert.ok(social, "Social group should be inserted");
  assert.equal(social.label, "Social");
  const socialTargets = social.items.map((e) => (e.kind === "item" ? e.target : null));
  assert.deepEqual(socialTargets, ["social_overview", "news", "kickfeed", "page:grapevine"]);

  const world = migrated.menus.find((g) => g.id === "world");
  assert.ok(world);
  const worldTargets = world.items.map((e) => (e.kind === "item" ? e.target : null));
  assert.equal(worldTargets[0], "world_overview");
  assert.ok(!worldTargets.includes("news"));
  assert.ok(!worldTargets.includes("kickfeed"));

  const def = createDefaultLayout();
  assert.equal(def.version, 3);
});
