import test from "node:test";
import assert from "node:assert/strict";
import {
  buildEmailDocument,
  formatCompactMoney,
  formatHumanDate,
  humanizeDatesInText,
  parseMoneyAmount,
} from "./emailParser";
import type { InboxItem } from "./types";

function makeItem(overrides: Partial<InboxItem>): InboxItem {
  return {
    key: "m1",
    kind: "message",
    category: "other",
    date: "2026-07-01",
    due: null,
    days_left: null,
    from: "Club secretary",
    subject: "Test",
    body: "Hello.",
    read: false,
    flagged: false,
    archived: false,
    urgent: false,
    screen: "club",
    action: null,
    message_id: 1,
    ...overrides,
  };
}

test("formatHumanDate and humanizeDatesInText replace raw ISO dates", () => {
  assert.equal(formatHumanDate("2026-07-04", false), "Sat 4 Jul");
  assert.equal(formatHumanDate("2026-09-22", true), "Tue 22 Sep 2026");
  assert.equal(
    humanizeDatesInText("Eight matches from 2026-09-22 after 2026-07-04."),
    "Eight matches from Tue 22 Sep after Sat 4 Jul.",
  );
});

test("parseMoneyAmount and formatCompactMoney handle k/m/raw pounds", () => {
  assert.equal(parseMoneyAmount("£13k"), 13_000);
  assert.equal(parseMoneyAmount("£220"), 220);
  assert.equal(parseMoneyAmount("£4.5m"), 4_500_000);
  assert.equal(formatCompactMoney(16_800), "£16.8k");
  assert.equal(formatCompactMoney(874_000), "£874k");
  assert.equal(formatCompactMoney(1_450_000), "£1.45m");
});

test("Players out on loan template builds KPI strip, pre-season callout, and DataTable", () => {
  const item = makeItem({
    category: "transfers",
    from: "Loan manager",
    subject: "Players out on loan",
    body:
      "Alejandro Garnacho (Aston Villa): 0 games, 0 goals. Too early to say. " +
      "Shumaira Mheuka (Celtic): 0 games, 0 goals. Too early to say. " +
      "Axel Disasi (Crystal Palace): 0 games, 0 goals. Too early to say.",
  });
  const doc = buildEmailDocument(item);
  assert.equal(doc.templateId, "loans");
  assert.equal(doc.primaryCtaLabel, "Open Loan Hub");
  assert.equal(doc.blocks[0].type, "kpi_strip");
  assert.equal(doc.blocks[1].type, "callout");
  assert.equal(doc.blocks[2].type, "data_table");
  if (doc.blocks[2].type === "data_table") {
    assert.equal(doc.blocks[2].rows.length, 3);
    assert.equal(doc.blocks[2].rows[0].cells.player, "Alejandro Garnacho");
    assert.equal(doc.blocks[2].rows[0].cells.club, "Aston Villa");
  }
});

test("Yearly pay rises template computes total weekly/annual cost and sorts by delta", () => {
  const item = makeItem({
    category: "money",
    from: "Club secretary",
    subject: "Yearly pay rises",
    body: [
      "Ibrahim Rabbaj gets his 5% yearly rise: now £3k/wk.",
      "Kendry Páez gets his 30% yearly rise: now £13k/wk.",
      "Dário Essugo gets his 5% yearly rise: now £47k/wk.",
    ].join("\n"),
  });
  const doc = buildEmailDocument(item);
  assert.equal(doc.templateId, "pay_rises");
  assert.equal(doc.primaryCtaLabel, "Review Squad Wages");
  assert.equal(doc.blocks[0].type, "kpi_strip");
  assert.equal(doc.blocks[1].type, "data_table");
  if (doc.blocks[1].type === "data_table") {
    // Kendry Páez (+£3k/wk) should sort ahead of Dário Essugo (+£2.24k/wk) and Ibrahim Rabbaj (+£143/wk)
    assert.equal(doc.blocks[1].rows[0].cells.player, "Kendry Páez");
    assert.equal(doc.blocks[1].rows[0].cells.pct, "+30%");
    assert.equal(doc.blocks[1].rows[1].cells.player, "Dário Essugo");
  }
});

test("New backroom staff template groups hires by department and sums wages", () => {
  const item = makeItem({
    category: "staff",
    from: "Club secretary",
    subject: "New backroom staff",
    body:
      "We have filled the empty jobs a club of our size should have: " +
      "Dan Ingham (chief scout, £12k a week), " +
      "Callum Chadwick (head physio, £13k a week), " +
      "Reece Sadler (director of football, £28k a week). " +
      "You can see them, and hand them responsibilities, on the Staff screen.",
  });
  const doc = buildEmailDocument(item);
  assert.equal(doc.templateId, "backroom_staff");
  assert.equal(doc.primaryCtaLabel, "Assign Staff Responsibilities");
  assert.equal(doc.blocks[0].type, "kpi_strip");
  assert.equal(doc.blocks[1].type, "roster_grid");
  if (doc.blocks[1].type === "roster_grid") {
    assert.equal(doc.blocks[1].people.length, 3);
    assert.equal(doc.blocks[1].people[0].department, "Recruitment & Pathways");
    assert.equal(doc.blocks[1].people[1].department, "Medical & Sports Science");
    assert.equal(doc.blocks[1].people[2].department, "Executive & Football Leadership");
  }
});

test("Pre-season friendlies template parses FixtureStrip with human dates and rest gaps", () => {
  const item = makeItem({
    category: "staff",
    from: "Assistant manager",
    subject: "Pre-season friendlies arranged",
    body:
      "I have arranged these friendlies: Burnley (2026-07-04), Sunderland (2026-07-11), Nottingham Forest (2026-07-18), Atlético Mineiro (2026-07-25). You can change them on the Pre-season screen.",
  });
  const doc = buildEmailDocument(item);
  assert.equal(doc.templateId, "friendlies");
  assert.equal(doc.primaryCtaLabel, "Manage Pre-season");
  const strip = doc.blocks.find((b) => b.type === "fixture_strip");
  assert.ok(strip && strip.type === "fixture_strip");
  assert.equal(strip.fixtures.length, 4);
  assert.equal(strip.fixtures[0].opponent, "Burnley");
  assert.equal(strip.fixtures[0].dateLabel, "Sat 4 Jul");
  assert.equal(strip.fixtures[1].gapLabel, "+7d rest");
  assert.equal(strip.fixtures[3].opponent, "Atlético Mineiro");
});

test("UEFA Champions League place builds Euro HeroBanner, KPIs, and 3-zone progression bar", () => {
  const item = makeItem({
    category: "matches",
    from: "Competitions",
    subject: "UEFA Champions League place",
    body:
      "Chelsea are in the UEFA Champions League this season and go straight into the league phase, eight matches from 2026-09-22. The top eight of the 36-club league phase reach the round of 16; 9th to 24th play the knockout play-offs. The final is at the Estádio Nacional.",
  });
  const doc = buildEmailDocument(item);
  assert.equal(doc.templateId, "euro_qualification");
  assert.equal(doc.masthead.euroLevel, 1);
  assert.equal(doc.blocks[0].type, "hero");
  assert.equal(doc.blocks[1].type, "kpi_strip");
  assert.equal(doc.blocks[2].type, "progression_bar");
  if (doc.blocks[1].type === "kpi_strip") {
    assert.equal(doc.blocks[1].items[2].value, "Tue 22 Sep 2026");
    assert.equal(doc.blocks[1].items[3].value, "Estádio Nacional");
  }
});

test("Board Season objectives parses checklist priorities", () => {
  const item = makeItem({
    category: "board",
    from: "Board",
    subject: "Season objectives",
    body:
      "Todd Boehly and the board have set your objectives for the 2026–27 season:\n" +
      "- Finish in the top 4 of the Premier League (Must achieve)\n" +
      "- Reach the FA Cup Semi-Final (Important)\n" +
      "- Give 12 appearances to U21 players (Nice to have)",
  });
  const doc = buildEmailDocument(item);
  assert.equal(doc.templateId, "board");
  const list = doc.blocks.find((b) => b.type === "checklist");
  assert.ok(list && list.type === "checklist");
  assert.equal(list.items.length, 3);
  assert.equal(list.items[0].priority, "Must achieve");
  assert.equal(list.items[0].tone, "danger");
});

test("Phase 3 inline actions extract cleanly for bids, duties, sponsors, facilities, and press", () => {
  const bid = buildEmailDocument(
    makeItem({
      key: "bid42",
      kind: "decision",
      category: "transfers",
      from: "Real Madrid",
      subject: "Bid for Cole Palmer",
      body: "Real Madrid have bid £85m for Cole Palmer. Cash up front.\n\nAccept, refuse or ask for more on the Transfers screen.",
      screen: "transfers",
      action: "Answer the bid",
    }),
  );
  assert.equal(bid.templateId, "deal");
  assert.equal(bid.inlineActions.length, 2);
  assert.deepEqual(bid.inlineActions[0].command, { kind: "answer_bid", dealId: 42, answer: "accept" });
  assert.deepEqual(bid.inlineActions[1].command, { kind: "answer_bid", dealId: 42, answer: "reject" });

  const duty = buildEmailDocument(makeItem({ key: "duty7", kind: "decision", category: "staff" }));
  assert.equal(duty.inlineActions.length, 2);
  assert.deepEqual(duty.inlineActions[0].command, { kind: "duty_decision", proposalId: 7, approve: true });

  const sponsor = buildEmailDocument(
    makeItem({
      key: "sponsor3",
      kind: "decision",
      category: "money",
      from: "Commercial department",
      subject: "Sponsor offer: Front of Shirt",
      body: "A front of shirt offer worth £24m a year for 3 seasons.",
    }),
  );
  assert.equal(sponsor.templateId, "deal");
  assert.deepEqual(sponsor.inlineActions[0].command, { kind: "sponsor_decision", offerId: 3, accept: true });

  const press = buildEmailDocument(makeItem({ key: "press", kind: "decision", category: "media" }));
  assert.deepEqual(press.inlineActions[0].command, { kind: "send_assistant_press" });
});

test("Scout report template builds hero and KPI strip for player report emails", () => {
  const item = makeItem({
    category: "scouting",
    from: "Chief scout",
    subject: "Report: Triston Rowe",
    body: "The report on Triston Rowe (Aston Villa) is ready. Verdict: SIGN. Open his scout report to see the full assessment.",
    screen: "recruitment",
    action: "Open Scouting",
    player_id: 777,
  });
  const doc = buildEmailDocument(item);
  assert.equal(doc.templateId, "scout_report");
  assert.equal(doc.blocks[0].type, "hero");
  const kpi = doc.blocks.find((b) => b.type === "kpi_strip");
  assert.ok(kpi && kpi.type === "kpi_strip");
  assert.equal(kpi.items[0].value, "Triston Rowe");
  assert.equal(kpi.items[1].value, "Aston Villa");
  assert.equal(kpi.items[2].value, "SIGN");
});
