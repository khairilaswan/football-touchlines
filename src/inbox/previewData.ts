import type { EmailInlineAction, InboxCategory, InboxChange, InboxItem, InboxView } from "./types";

const CATEGORY_TITLES: Record<InboxCategory, string> = {
  board: "Board",
  staff: "Staff",
  squad: "Squad and medical",
  transfers: "Transfers and contracts",
  scouting: "Scouting",
  money: "Money and sponsors",
  media: "Media",
  matches: "Matches and competitions",
  diary: "Diary and meetings",
  other: "Other",
};

function recalcCounts(today: string, items: InboxItem[]): InboxView {
  const live = items.filter((i) => !i.archived);
  const categoryOrder: InboxCategory[] = [
    "board",
    "staff",
    "squad",
    "transfers",
    "scouting",
    "money",
    "media",
    "matches",
    "diary",
    "other",
  ];
  const categories = categoryOrder
    .map((category) => ({
      category,
      title: CATEGORY_TITLES[category],
      count: live.filter((i) => i.category === category).length,
    }))
    .filter((c) => c.count > 0);

  return {
    today,
    items,
    unread: live.filter((i) => !i.read).length,
    decisions: live.filter((i) => i.kind === "decision").length,
    deadlines: live.filter((i) => i.kind === "deadline").length,
    flagged: live.filter((i) => i.flagged).length,
    archived: items.filter((i) => i.archived).length,
    categories,
  };
}

/** Realistic showcase inbox containing the exact real-game templates + interactive Phase 3 decisions. */
export function createPreviewInboxView(): InboxView {
  const today = "2026-07-02";
  const items: InboxItem[] = [
    {
      key: "bid42",
      kind: "decision",
      category: "transfers",
      date: "2026-07-02",
      due: "2026-07-05",
      days_left: 3,
      from: "Real Madrid",
      subject: "Bid for Cole Palmer",
      body:
        "Real Madrid have bid £85m for Cole Palmer. Cash up front with no deferred instalments.\n\nAccept, refuse or ask for more on the Transfers screen.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "transfers",
      action: "Negotiate in Transfers",
      message_id: null,
    },
    {
      key: "duty7",
      kind: "decision",
      category: "staff",
      date: "2026-07-02",
      due: "2026-07-03",
      days_left: 1,
      from: "Reece Sadler · Director of Football",
      subject: "For your approval: Loan move for Shumaira Mheuka to Celtic",
      body:
        "Celtic have agreed to cover 100% of wages with a guaranteed First-Team Regular playing-time clause and a January recall option.",
      read: false,
      flagged: false,
      archived: false,
      urgent: true,
      screen: "staff",
      action: "Review in Staff",
      message_id: null,
    },
    {
      key: "sponsor3",
      kind: "decision",
      category: "money",
      date: "2026-07-02",
      due: "2026-07-09",
      days_left: 7,
      from: "Commercial department",
      subject: "Sponsor offer: Front of Shirt",
      body: "A front of shirt offer worth £42m a year for 3 seasons. Includes Champions League qualification bonuses.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "club",
      action: "Open Commercial",
      message_id: null,
    },
    {
      key: "press",
      kind: "decision",
      category: "media",
      date: "2026-07-02",
      due: "2026-07-02",
      days_left: 0,
      from: "Press office",
      subject: "Post-match press conference — vs Sunderland",
      body:
        "Reporters are waiting in the press room after the Sunderland match. What you say reaches the dressing room and the board. Leaving without answering expires at midnight.",
      read: false,
      flagged: false,
      archived: false,
      urgent: true,
      screen: "home",
      action: "Face the press",
      message_id: null,
    },
    {
      key: "m101",
      kind: "message",
      category: "transfers",
      date: "2026-07-01",
      due: null,
      days_left: null,
      from: "Loan manager",
      subject: "Players out on loan",
      body:
        "Alejandro Garnacho (Aston Villa): 0 games, 0 goals. Too early to say. " +
        "Shumaira Mheuka (Celtic): 0 games, 0 goals. Too early to say. " +
        "Axel Disasi (Crystal Palace): 0 games, 0 goals. Too early to say. " +
        "Dastan Satpayev (Burnley): 0 games, 0 goals. Too early to say. " +
        "Ryan Kavuma-McQueen (Portsmouth): 0 games, 0 goals. Too early to say. " +
        "Caleb Wiley (Preston North End): 0 games, 0 goals. Too early to say. " +
        "Ollie Harrison (AFC Wimbledon): 0 games, 0 goals. Too early to say. " +
        "Dujuan Richards (AFC Wimbledon): 0 games, 0 goals. Too early to say. " +
        "Ishé Samuels-Smith (Notts County): 0 games, 0 goals. Too early to say. " +
        "Reggie Walsh (Wigan Athletic): 0 games, 0 goals. Too early to say. " +
        "Charlie Binns (Bristol Rovers): 0 games, 0 goals. Too early to say. " +
        "Kiano Dyer (Chesterfield): 0 games, 0 goals. Too early to say. " +
        "Kaiden Wilson (Rochdale): 0 games, 0 goals. Too early to say. " +
        "Robert Sánchez (Como): 0 games, 0 goals. Too early to say. " +
        "Benoît Badiashile (Napoli): 0 games, 0 goals. Too early to say. " +
        "Mamadou Sarr (Real Sociedad): 0 games, 0 goals. Too early to say. " +
        "Filip Jörgensen (RC Strasbourg): 0 games, 0 goals. Too early to say. " +
        "Mykhaylo Mudryk (Tottenham Hotspur): 0 games, 0 goals. Too early to say.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "transfers",
      action: null,
      message_id: 101,
    },
    {
      key: "m101b",
      kind: "message",
      category: "scouting",
      date: "2026-07-02",
      due: null,
      days_left: null,
      from: "Chief scout",
      subject: "Report: Triston Rowe",
      body:
        "The report on Triston Rowe (Aston Villa) is ready. Verdict: SIGN. Open his scout report to see the full assessment.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "recruitment",
      action: "Open Scouting",
      message_id: 111,
      player_id: 777,
    },
    {
      key: "m102",
      kind: "message",
      category: "money",
      date: "2026-07-01",
      due: null,
      days_left: null,
      from: "Club secretary",
      subject: "Yearly pay rises",
      body: [
        "Kendry Páez gets his 30% yearly rise: now £13k/wk.",
        "Ibrahim Rabbaj gets his 5% yearly rise: now £3k/wk.",
        "Freddy Bernal gets his 5% yearly rise: now £3k/wk.",
        "Leo Cardoso gets his 5% yearly rise: now £5k/wk.",
        "Kian Best gets his 5% yearly rise: now £4k/wk.",
        "Denner gets his 5% yearly rise: now £5k/wk.",
        "Ollie Harrison gets his 5% yearly rise: now £8k/wk.",
        "Kaiden Wilson gets his 5% yearly rise: now £8k/wk.",
        "Reuben Lopata-White gets his 10% yearly rise: now £220/wk.",
        "Ted Curd gets his 5% yearly rise: now £7k/wk.",
        "Max Merrick gets his 5% yearly rise: now £9k/wk.",
        "Dário Essugo gets his 5% yearly rise: now £47k/wk.",
        "Sam Graham gets his 5% yearly rise: now £210/wk.",
        "Ronnie Stutter gets his 5% yearly rise: now £7k/wk.",
        "Kobe Barbour gets his 5% yearly rise: now £4k/wk.",
      ].join("\n"),
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "squad",
      action: null,
      message_id: 102,
    },
    {
      key: "m103",
      kind: "message",
      category: "staff",
      date: "2026-07-01",
      due: null,
      days_left: null,
      from: "Club secretary",
      subject: "New backroom staff",
      body:
        "We have filled the empty jobs a club of our size should have: " +
        "Dan Ingham (chief scout, £12k a week), " +
        "Godwin Eze (sports scientist, £7k a week), " +
        "Max Barrett (sports scientist, £8k a week), " +
        "Callum Chadwick (head physio, £13k a week), " +
        "Ryan McDougall (head of youth development, £14k a week), " +
        "Reece Sadler (director of football, £28k a week), " +
        "Jordan Mellor (head performance analyst, £15k a week), " +
        "Alfie Ingham (recruitment analyst, £10k a week), " +
        "Cian Fahy (recruitment analyst, £10k a week), " +
        "Mason Yates (loan manager, £13k a week), " +
        "Freddie Nembhard (set-piece coach, £11k a week), " +
        "Dev Dhillon (head of sports science, £15k a week), " +
        "Kyle Samuels (technical director, £30k a week). " +
        "You can see them, and hand them responsibilities, on the Staff screen.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "staff",
      action: null,
      message_id: 103,
    },
    {
      key: "m104",
      kind: "message",
      category: "staff",
      date: "2026-07-01",
      due: null,
      days_left: null,
      from: "Assistant manager",
      subject: "Pre-season friendlies arranged",
      body:
        "I have arranged these friendlies: Burnley (2026-07-04), Sunderland (2026-07-11), Nottingham Forest (2026-07-18), Atlético Mineiro (2026-07-25). You can change them on the Pre-season screen.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "fixtures",
      action: null,
      message_id: 104,
    },
    {
      key: "m105",
      kind: "message",
      category: "matches",
      date: "2026-07-01",
      due: null,
      days_left: null,
      from: "Competitions",
      subject: "UEFA Champions League place",
      body:
        "Chelsea are in the UEFA Champions League this season and go straight into the league phase, eight matches from 2026-09-22. The top eight of the 36-club league phase reach the round of 16; 9th to 24th play the knockout play-offs. The final is at the Estádio Nacional.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "competitions",
      action: null,
      message_id: 105,
    },
    {
      key: "m106",
      kind: "message",
      category: "board",
      date: "2026-07-01",
      due: null,
      days_left: null,
      from: "Board",
      subject: "Season objectives",
      body:
        "The chairman and the board have set your objectives for the 2026–27 season:\n" +
        "- Qualify for the UEFA Champions League via Top 4 (Must achieve)\n" +
        "- Reach the UEFA Champions League Quarter-Final (Important)\n" +
        "- Keep weekly squad wages within the approved budget (Important)\n" +
        "- Give 12 senior appearances to U21 academy graduates (Nice to have)",
      read: true,
      flagged: true,
      archived: false,
      urgent: false,
      screen: "club",
      action: null,
      message_id: 106,
    },
    {
      key: "m107",
      kind: "message",
      category: "scouting",
      date: "2026-07-02",
      due: null,
      days_left: null,
      from: "Woody Dewar",
      subject: "Opposition report: Burnley",
      body:
        "Burnley press aggressively in midfield and look for early diagonals behind full-backs. The one to stop is Lyle Foster: 14 goals this season. On paper we are the stronger side; they will likely sit deep and wait for mistakes.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "tactics",
      action: null,
      message_id: 107,
    },
    {
      key: "m108",
      kind: "message",
      category: "squad",
      date: "2026-07-02",
      due: null,
      days_left: null,
      from: "Medical team",
      subject: "Reece James injured",
      body: "Reece James picked up a tight hamstring in training and will be out for about 14 days.",
      read: false,
      flagged: false,
      archived: false,
      urgent: false,
      screen: "squad",
      action: null,
      message_id: 108,
    },
    {
      key: "event-2026-07-03-0",
      kind: "deadline",
      category: "diary",
      date: "2026-07-02",
      due: "2026-07-03",
      days_left: 1,
      from: "Your diary",
      subject: "Pre-match staff briefing",
      body:
        "Scheduled for 09:00 before the Burnley friendly on 2026-07-04.\n- Review squad sharpness and minutes caps\n- Finalise set-piece takers for pre-season",
      read: true,
      flagged: false,
      archived: false,
      urgent: true,
      screen: "schedule",
      action: "Open Schedule",
      message_id: null,
    },
  ];

  return recalcCounts(today, items);
}

/** Applies standard inbox mutations (read, flag, archive, send_assistant_press) to the preview view. */
export function applyPreviewInboxChange(view: InboxView, change: InboxChange): InboxView {
  let items = view.items.map((item) => ({ ...item }));
  switch (change.kind) {
    case "read":
      items = items.map((i) => (i.message_id === change.id ? { ...i, read: change.read } : i));
      break;
    case "flag":
      items = items.map((i) =>
        i.message_id === change.id ? { ...i, flagged: change.flagged, archived: change.flagged ? false : i.archived } : i,
      );
      break;
    case "archive":
      items = items.map((i) =>
        i.message_id === change.id
          ? { ...i, archived: change.archived, read: change.archived ? true : i.read, flagged: change.archived ? false : i.flagged }
          : i,
      );
      break;
    case "read_all":
      items = items.map((i) => ({ ...i, read: true }));
      break;
    case "archive_read":
      items = items.map((i) => (i.read && !i.flagged && i.message_id !== null ? { ...i, archived: true } : i));
      break;
    case "send_assistant_press": {
      items = items.filter((i) => i.key !== "press");
      const nextId = Math.max(200, ...items.map((i) => i.message_id ?? 0)) + 1;
      items.unshift({
        key: `m${nextId}`,
        kind: "message",
        category: "media",
        date: view.today,
        due: null,
        days_left: null,
        from: "Assistant manager",
        subject: "Press conference handled",
        body: "I stepped in with the press for you and kept everything calm and on message.",
        read: false,
        flagged: false,
        archived: false,
        urgent: false,
        screen: "news",
        action: null,
        message_id: nextId,
      });
      break;
    }
  }
  return recalcCounts(view.today, items);
}

/** Applies a Phase 3 inline decision inside preview mode so browser testing works end-to-end. */
export function applyPreviewInlineAction(
  view: InboxView,
  action: EmailInlineAction,
  item: InboxItem,
): { view: InboxView; message: string } {
  if (action.command.kind === "send_assistant_press") {
    return {
      view: applyPreviewInboxChange(view, { kind: "send_assistant_press" }),
      message: "Assistant manager sent to handle the press conference.",
    };
  }

  const remaining = view.items.filter((x) => x.key !== item.key);
  let feedback = "Decision recorded.";
  switch (action.command.kind) {
    case "answer_bid":
      feedback = action.command.answer === "accept" ? `Accepted transfer bid (${item.subject}).` : `Rejected transfer bid (${item.subject}).`;
      break;
    case "accept_counter":
      feedback = `Accepted counter-offer (${item.subject}).`;
      break;
    case "withdraw_deal":
      feedback = `Withdrew from deal (${item.subject}).`;
      break;
    case "duty_decision":
      feedback = action.command.approve ? "Approved staff recommendation." : "Declined staff recommendation.";
      break;
    case "sponsor_decision":
      feedback = action.command.accept ? "Commercial sponsorship signed." : "Commercial offer declined.";
      break;
    case "facility_answer":
      feedback = `Facilities decision submitted (${action.command.answer}).`;
      break;
  }

  return { view: recalcCounts(view.today, remaining), message: feedback };
}
