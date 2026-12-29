import type {
  EmailBlock,
  EmailChecklistItem,
  EmailDocument,
  EmailFixtureItem,
  EmailInlineAction,
  EmailMasthead,
  EmailRosterPerson,
  EmailTableRow,
  EmailTone,
  EmailTrainingPlayerRating,
  EmailTrainingReviewBlock,
  EmailTrainingSessionSlice,
  InboxCategory,
  InboxItem,
} from "./types";
import { extractScoutReportPlayerName } from "./inboxOptimistic";

const MONTHS_SHORT = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/** Formats an ISO date (YYYY-MM-DD) into a readable label like "Sat 4 Jul" or "Tue 22 Sep 2026". */
export function formatHumanDate(iso: string, withYear = false): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!m) return iso;
  const year = Number(m[1]);
  const month = Number(m[2]) - 1;
  const day = Number(m[3]);
  if (month < 0 || month > 11 || day < 1 || day > 31) return iso;
  const d = new Date(Date.UTC(year, month, day));
  const dow = DAYS_SHORT[d.getUTCDay()] ?? "";
  const mon = MONTHS_SHORT[d.getUTCMonth()] ?? "";
  return withYear ? `${dow} ${day} ${mon} ${year}` : `${dow} ${day} ${mon}`;
}

/** Replaces raw YYYY-MM-DD timestamps inside prose with readable dates. */
export function humanizeDatesInText(text: string, withYear = false): string {
  return text.replace(/\b(20\d{2}-\d{2}-\d{2})\b/g, (iso) => formatHumanDate(iso, withYear));
}

/** Parses money strings like "£13k", "£220", "£4.5m", "£12M", "€38m" into numeric value. */
export function parseMoneyAmount(raw: string): number {
  const cleaned = raw.replace(/,/g, "").trim();
  const m = /^[£$€]?\s*(\d+(?:\.\d+)?)\s*([kmb])?/i.exec(cleaned);
  if (!m) return 0;
  const base = parseFloat(m[1]);
  const unit = (m[2] ?? "").toLowerCase();
  if (unit === "b") return Math.round(base * 1_000_000_000);
  if (unit === "m") return Math.round(base * 1_000_000);
  if (unit === "k") return Math.round(base * 1_000);
  return Math.round(base);
}

/** Formats a numeric pound figure into a compact string (£874k, £16.8k, £220, £1.4m). */
export function formatCompactMoney(amount: number, currency = "£"): string {
  const abs = Math.abs(amount);
  const sign = amount < 0 ? "-" : "";
  if (abs >= 1_000_000) {
    const v = abs / 1_000_000;
    return `${sign}${currency}${v >= 10 ? v.toFixed(1).replace(/\.0$/, "") : v.toFixed(2).replace(/\.?0+$/, "")}m`;
  }
  if (abs >= 1_000) {
    const v = abs / 1_000;
    return `${sign}${currency}${v >= 100 ? Math.round(v) : v.toFixed(1).replace(/\.0$/, "")}k`;
  }
  return `${sign}${currency}${Math.round(abs)}`;
}

function daysBetweenIso(a: string, b: string): number | null {
  const ma = /^(\d{4})-(\d{2})-(\d{2})$/.exec(a);
  const mb = /^(\d{4})-(\d{2})-(\d{2})$/.exec(b);
  if (!ma || !mb) return null;
  const ta = Date.UTC(Number(ma[1]), Number(ma[2]) - 1, Number(ma[3]));
  const tb = Date.UTC(Number(mb[1]), Number(mb[2]) - 1, Number(mb[3]));
  return Math.round((tb - ta) / 86_400_000);
}

function detectEuroLevel(text: string): number | undefined {
  const t = text.toLowerCase();
  // The other continents' cups share names with the European ones.
  if (/\b(afc|caf|concacaf|conmebol|leagues cup|club world cup)\b/.test(t)) return undefined;
  if (t.includes("super cup") || t.includes("supereuro cup")) return 4;
  if (t.includes("champions league") || t.includes("supereuro league") || t.includes("champions cup")) return 1;
  if (t.includes("europa league") || t.includes("premieuro league")) return 2;
  if (t.includes("conference league") || t.includes("segundoeuro league")) return 3;
  return undefined;
}

const CATEGORY_KICKER: Record<InboxCategory, string> = {
  board: "Boardroom Directive",
  staff: "Backroom Operations",
  squad: "Squad & Medical",
  transfers: "Transfer Desk",
  scouting: "Scouting & Analysis",
  money: "Commercial & Finance",
  media: "Press & Broadcast",
  matches: "Competition Office",
  diary: "Schedule & Diary",
  other: "Club Dispatch",
};

/** Infers sender masthead styling, archetype, and role subtitle from an inbox item. */
export function inferMasthead(item: InboxItem): EmailMasthead {
  const fromRaw = item.from.trim();
  const f = fromRaw.toLowerCase();
  const s = item.subject.toLowerCase();
  const euroLevel = detectEuroLevel(`${item.subject} ${item.body}`);

  // Handle "Name · Role" format already present in some messages.
  const splitDot = fromRaw.split(/\s*·\s*/);
  const baseName = splitDot[0] || fromRaw;
  const explicitRole = splitDot[1];

  if (euroLevel !== undefined || f.includes("competitions") || f.includes("league office")) {
    return {
      archetype: "competition",
      senderName: baseName,
      senderRole: explicitRole ?? "Competition Governance",
      kicker: euroLevel ? "European Qualification" : "Competition Notice",
      tone: euroLevel ? "euro" : "accent",
      euroLevel,
    };
  }

  if (item.category === "board" || f === "board" || f.includes("board of directors") || f.includes("owner")) {
    return {
      archetype: "board",
      senderName: baseName,
      senderRole: explicitRole ?? "Executive Boardroom",
      kicker: "Boardroom Directive",
      tone: "board",
    };
  }

  if (f.includes("medical") || f.includes("physio") || f.includes("doctor") || s.includes("injur")) {
    return {
      archetype: "medical",
      senderName: baseName,
      senderRole: explicitRole ?? "Sports Medicine",
      kicker: "Medical Assessment",
      tone: s.includes("injur") ? "danger" : "warning",
    };
  }

  if (item.category === "media" || f.includes("press") || f.includes("media") || f.includes("editor")) {
    return {
      archetype: "media",
      senderName: baseName,
      senderRole: explicitRole ?? "Communications & Press",
      kicker: item.kind === "decision" ? "Press Room Waiting" : "Media Briefing",
      tone: "media",
    };
  }

  if (item.category === "transfers" || f.includes("loan manager") || f.includes("director of football") || f.includes("sporting director")) {
    return {
      archetype: "transfers",
      senderName: baseName,
      senderRole: explicitRole ?? (f.includes("loan") ? "Loan Pathways" : "Football Operations"),
      kicker: item.kind === "decision" ? "Transfer Decision" : "Transfer Desk",
      tone: item.kind === "decision" ? "accent" : "neutral",
    };
  }

  if (item.category === "scouting" || f.includes("scout") || s.includes("opposition report") || s.includes("report:")) {
    return {
      archetype: "scouting",
      senderName: baseName,
      senderRole: explicitRole ?? "Opposition & Recruitment Analysis",
      kicker: s.includes("opposition") ? "Opposition Dossier" : "Technical Brief",
      tone: "accent",
    };
  }

  if (item.category === "money" || f.includes("commercial") || s.includes("pay rises") || s.includes("sponsor")) {
    return {
      archetype: "money",
      senderName: baseName,
      senderRole: explicitRole ?? "Finance & Commercial",
      kicker: "Financial Bulletin",
      tone: "positive",
    };
  }

  if (item.category === "diary" || f.includes("diary") || f.includes("calendar")) {
    return {
      archetype: "diary",
      senderName: baseName,
      senderRole: explicitRole ?? "Manager Schedule",
      kicker: item.kind === "deadline" ? "Upcoming Commitment" : "Daily Agenda",
      tone: item.urgent ? "warning" : "neutral",
    };
  }

  if (f.includes("secretary")) {
    return {
      archetype: "club",
      senderName: baseName,
      senderRole: explicitRole ?? "Club Administration",
      kicker: "Club Administration",
      tone: "neutral",
    };
  }

  if (f.includes("assistant") || f.includes("coach") || f.includes("youth")) {
    return {
      archetype: "staff",
      senderName: baseName,
      senderRole: explicitRole ?? "Coaching Staff",
      kicker: CATEGORY_KICKER[item.category],
      tone: "neutral",
    };
  }

  return {
    archetype: item.category === "squad" ? "staff" : "club",
    senderName: baseName,
    senderRole: explicitRole ?? CATEGORY_KICKER[item.category],
    kicker: item.kind === "decision" ? "Decision Required" : CATEGORY_KICKER[item.category],
    tone: item.urgent ? "warning" : "neutral",
  };
}

/** Replaces generic "Go there" with a specific, domain-authentic button label. */
export function inferContextualActionLabel(item: InboxItem): string {
  if (item.action && item.action.trim().toLowerCase() !== "go there") {
    return item.action;
  }
  const s = item.subject.toLowerCase();
  if (s === "players out on loan" || s.includes("loan")) return "Open Loan Hub";
  if (s.includes("pay rises") || s.includes("wage") || s.includes("contract")) return "Review Squad Wages";
  if (s.includes("backroom staff") || s.includes("staff")) return "Assign Staff Responsibilities";
  if (s.includes("pre-season") || s.includes("friendlies")) return "Manage Pre-season";
  if (s.includes("champions league") || s.includes("europa") || s.includes("conference") || s.includes("supereuro")) {
    return "Open Competition";
  }
  if (s.includes("season objectives") || s.includes("welcome") || s === "the board") return "Open Boardroom";
  if (s.includes("opposition report") || s.includes("scouting") || s.includes("game plan")) return "Open Tactical Plan";
  if (s.includes("injur") || s.includes("medical")) return "Open Medical Room";
  if (s.includes("bid for") || s.includes("counter-offer") || s.includes("transfer")) return "Open Transfer Desk";
  if (s.includes("sponsor")) return "Open Commercial";
  if (s.includes("meeting") || s.includes("diary")) return "Open Schedule";

  const byScreen: Record<string, string> = {
    club: "Open Club Hub",
    staff: "Open Staff Room",
    squad: "Open Squad",
    transfers: "Open Transfers",
    recruitment: "Open Scouting",
    news: "Open Newsroom",
    fixtures: "View Fixtures",
    schedule: "Open Schedule",
    calendar: "Open Calendar",
    facilities: "Open Facilities",
    tactics: "Open Tactics",
    contacts: "Open Contacts",
  };
  return (item.screen && byScreen[item.screen]) || "Open Screen";
}

/** Extracts Phase 3 interactive inline actions directly from decision keys. */
export function parseInlineActions(item: InboxItem): EmailInlineAction[] {
  if (item.inline_actions && item.inline_actions.length > 0) {
    return item.inline_actions;
  }

  const bidMatch = /^bid(\d+)$/.exec(item.key);
  if (bidMatch) {
    const dealId = Number(bidMatch[1]);
    return [
      {
        id: `accept-bid-${dealId}`,
        label: "Accept Bid",
        intent: "primary",
        tip: "Accept this transfer offer immediately",
        command: { kind: "answer_bid", dealId, answer: "accept" },
      },
      {
        id: `reject-bid-${dealId}`,
        label: "Reject Bid",
        intent: "danger",
        tip: "Turn down this transfer offer",
        command: { kind: "answer_bid", dealId, answer: "reject" },
      },
    ];
  }

  const counterMatch = /^counter(\d+)$/.exec(item.key);
  if (counterMatch) {
    const dealId = Number(counterMatch[1]);
    return [
      {
        id: `accept-counter-${dealId}`,
        label: "Accept Counter-Offer",
        intent: "primary",
        tip: "Agree to the selling club's counter-offer",
        command: { kind: "accept_counter", dealId },
      },
      {
        id: `withdraw-deal-${dealId}`,
        label: "Walk Away",
        intent: "danger",
        tip: "Withdraw from negotiations",
        command: { kind: "withdraw_deal", dealId },
      },
    ];
  }

  const dutyMatch = /^duty(\d+)$/.exec(item.key);
  if (dutyMatch) {
    const proposalId = Number(dutyMatch[1]);
    return [
      {
        id: `approve-duty-${proposalId}`,
        label: "Approve Proposal",
        intent: "primary",
        tip: "Sign off on this staff recommendation",
        command: { kind: "duty_decision", proposalId, approve: true },
      },
      {
        id: `decline-duty-${proposalId}`,
        label: "Decline",
        intent: "danger",
        tip: "Turn down this staff recommendation",
        command: { kind: "duty_decision", proposalId, approve: false },
      },
    ];
  }

  const sponsorMatch = /^sponsor(\d+)$/.exec(item.key);
  if (sponsorMatch) {
    const offerId = Number(sponsorMatch[1]);
    return [
      {
        id: `accept-sponsor-${offerId}`,
        label: "Accept Sponsor",
        intent: "primary",
        tip: "Sign this commercial sponsorship deal",
        command: { kind: "sponsor_decision", offerId, accept: true },
      },
      {
        id: `reject-sponsor-${offerId}`,
        label: "Decline Offer",
        intent: "danger",
        tip: "Reject this commercial offer",
        command: { kind: "sponsor_decision", offerId, accept: false },
      },
    ];
  }

  const facilityMatch = /^facility(\d+)$/.exec(item.key);
  if (facilityMatch) {
    const situationId = Number(facilityMatch[1]);
    return [
      {
        id: `fix-facility-${situationId}`,
        label: "Fix Properly",
        intent: "primary",
        tip: "Authorise full repair work",
        command: { kind: "facility_answer", situationId, answer: "fix" },
      },
      {
        id: `patch-facility-${situationId}`,
        label: "Patch Up",
        intent: "secondary",
        tip: "Apply a cheaper temporary fix",
        command: { kind: "facility_answer", situationId, answer: "patch" },
      },
      {
        id: `leave-facility-${situationId}`,
        label: "Leave It",
        intent: "danger",
        tip: "Do nothing for now",
        command: { kind: "facility_answer", situationId, answer: "leave" },
      },
    ];
  }

  if (item.key === "press") {
    return [
      {
        id: "send-assistant-press",
        label: "Send Assistant",
        intent: "secondary",
        tip: "Delegate this press conference to your assistant manager",
        command: { kind: "send_assistant_press" },
      },
    ];
  }

  const trSquadMatch = /\[TRAINING_REVIEW\][\s\S]*?squad_key:\s*(first_team|u21|u18)/i.exec(item.body);
  if (trSquadMatch) {
    const squad = trSquadMatch[1].toLowerCase() as "first_team" | "u21" | "u18";
    const squadLabel = squad === "first_team" ? "First Team" : squad === "u21" ? "U21s" : "U18s";
    return [
      {
        id: `toggle-training-emails-${squad}`,
        label: `Toggle ${squadLabel} Training Emails`,
        intent: "secondary",
        tip: `Mute or re-enable weekly Training Week In Review emails for ${squadLabel}`,
        command: { kind: "toggle_training_emails", squad },
      },
    ];
  }

  return [];
}

// ---------------------------------------------------------------------------
// Specialized Template Parsers (Phase 1)
// ---------------------------------------------------------------------------

/** 1. "Players out on loan" — turns wall-of-text into KPI strip + smart callout + sortable DataTable. */
function parseLoansTemplate(item: InboxItem): EmailBlock[] | null {
  if (item.subject.toLowerCase() !== "players out on loan") return null;

  // Format: "Name (Club): X games, Y goals[, average rating Z]. Verdict."
  const re = /([^.]+?)\s*\(([^)]+)\):\s*(\d+)\s+games?,\s*(\d+)\s+goals?(?:,\s*average rating\s*([0-9.]+))?\.\s*([^.]+)\./g;
  const rows: EmailTableRow[] = [];
  let totalApps = 0;
  let totalGoals = 0;
  let regularCount = 0;
  let strugglingCount = 0;
  let earlyCount = 0;

  let m: RegExpExecArray | null;
  let idx = 0;
  while ((m = re.exec(item.body)) !== null) {
    const player = m[1].trim();
    const club = m[2].trim();
    const apps = Number(m[3]);
    const goals = Number(m[4]);
    const ratingVal = m[5] ? parseFloat(m[5]) : null;
    const verdict = m[6].trim();
    const vl = verdict.toLowerCase();

    totalApps += apps;
    totalGoals += goals;

    let statusTone: EmailTone = "neutral";
    let statusRank = 2;
    if (vl.includes("too early")) {
      earlyCount += 1;
      statusTone = "neutral";
      statusRank = 3;
    } else if (vl.includes("hardly") || vl.includes("struggl") || vl.includes("not playing") || vl.includes("unused") || vl.includes("bench")) {
      strugglingCount += 1;
      statusTone = "danger";
      statusRank = 0;
    } else if (vl.includes("flying") || vl.includes("key") || vl.includes("star") || vl.includes("thriving") || (ratingVal !== null && ratingVal >= 7.2)) {
      regularCount += 1;
      statusTone = "positive";
      statusRank = 1;
    } else {
      regularCount += 1;
      statusTone = "accent";
      statusRank = 1;
    }

    rows.push({
      id: `loan-${idx++}`,
      cells: {
        player,
        club,
        apps: String(apps),
        goals: String(goals),
        rating: ratingVal !== null ? ratingVal.toFixed(2) : "—",
        status: verdict,
      },
      sortValues: {
        player,
        club,
        apps,
        goals,
        rating: ratingVal ?? -1,
        status: statusRank,
      },
      statusTone,
      statusColumn: "status",
    });
  }

  if (rows.length === 0) return null;

  const allEarly = earlyCount === rows.length && totalApps === 0;
  const blocks: EmailBlock[] = [
    {
      type: "kpi_strip",
      items: [
        { label: "Out on Loan", value: String(rows.length), tone: "accent" },
        { label: "Playing Regularly", value: String(regularCount), tone: regularCount > 0 ? "positive" : "neutral" },
        { label: "Needs Attention", value: String(strugglingCount), tone: strugglingCount > 0 ? "danger" : "neutral" },
        {
          label: allEarly ? "Season Status" : "Combined Output",
          value: allEarly ? "Pre-season" : `${totalApps} apps · ${totalGoals} G`,
          tone: "neutral",
        },
      ],
    },
  ];

  if (allEarly) {
    blocks.push({
      type: "callout",
      title: "Early-season loan tracker",
      text: `All ${rows.length} loanees are yet to make a competitive appearance. Match ratings and playing-time verdicts will populate once host leagues kick off.`,
      tone: "neutral",
    });
  }

  const visibleCount = Math.min(10, rows.length);
  blocks.push({
    type: "data_table",
    title: "Loan Army Roster",
    columns: [
      { key: "player", label: "Player", richText: true },
      { key: "club", label: "Loan Club", richText: true },
      { key: "apps", label: "Apps", align: "right", numeric: true },
      { key: "goals", label: "Goals", align: "right", numeric: true },
      { key: "rating", label: "Avg", align: "right", numeric: true },
      { key: "status", label: "Assessment", align: "right" },
    ],
    rows,
    initialVisible: visibleCount,
    overflowSummary: rows.length > visibleCount ? `${rows.length - visibleCount} more players on loan` : undefined,
    defaultSortKey: allEarly ? "player" : "apps",
    defaultSortDir: allEarly ? "asc" : "desc",
  });

  return blocks;
}

/** 2. "Yearly pay rises" — KPI impact strip + table sorted by largest weekly £ delta. */
function parsePayRisesTemplate(item: InboxItem): EmailBlock[] | null {
  if (item.subject.toLowerCase() !== "yearly pay rises") return null;

  const lines = item.body
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);

  // Format: "Kendry Páez gets his 30% yearly rise: now £13k/wk."
  const re = /^(.+?)\s+gets\s+(?:his|her|their)\s+(\d+(?:\.\d+)?)%\s+yearly rise:\s*now\s+([£$€][^/\s]+)\/wk\.?$/i;
  const parsed: {
    name: string;
    pct: number;
    newWage: number;
    oldWage: number;
    delta: number;
    newWageRaw: string;
    currency: string;
  }[] = [];

  for (const line of lines) {
    const m = re.exec(line);
    if (!m) continue;
    const name = m[1].trim();
    const pct = parseFloat(m[2]);
    const newWageRaw = m[3].trim();
    const currency = /^[£$€]/.exec(newWageRaw)?.[0] ?? "£";
    const newWage = parseMoneyAmount(newWageRaw);
    const oldWage = pct > 0 ? Math.round(newWage / (1 + pct / 100)) : newWage;
    const delta = Math.max(0, newWage - oldWage);
    parsed.push({ name, pct, newWage, oldWage, delta, newWageRaw, currency });
  }

  if (parsed.length === 0) return null;

  parsed.sort((a, b) => b.delta - a.delta || b.newWage - a.newWage);

  const currency = parsed[0].currency;
  const totalWeeklyDelta = parsed.reduce((acc, r) => acc + r.delta, 0);
  const totalAnnualDelta = totalWeeklyDelta * 52;
  const biggestJump = parsed.reduce((best, r) => (r.pct > best.pct ? r : best), parsed[0]);

  const rows: EmailTableRow[] = parsed.map((r, idx) => ({
    id: `rise-${idx}`,
    cells: {
      player: r.name,
      pct: `+${r.pct}%`,
      oldWage: `${formatCompactMoney(r.oldWage, currency)}/wk`,
      newWage: `${r.newWageRaw}/wk`,
      delta: `+${formatCompactMoney(r.delta, currency)}/wk`,
    },
    sortValues: {
      player: r.name,
      pct: r.pct,
      oldWage: r.oldWage,
      newWage: r.newWage,
      delta: r.delta,
    },
    statusTone: r.pct >= 15 ? "warning" : "neutral",
    statusColumn: "pct",
  }));

  const initialVisible = 8;
  const remaining = parsed.slice(initialVisible);
  const remainingDelta = remaining.reduce((acc, r) => acc + r.delta, 0);

  return [
    {
      type: "kpi_strip",
      items: [
        { label: "Affected Players", value: String(parsed.length), tone: "neutral" },
        { label: "Added Weekly Cost", value: `+${formatCompactMoney(totalWeeklyDelta, currency)}/wk`, tone: "warning" },
        { label: "Annual Wage Impact", value: `+${formatCompactMoney(totalAnnualDelta, currency)}/yr`, tone: "danger" },
        {
          label: "Biggest Percentage Jump",
          value: `+${biggestJump.pct}%`,
          sub: biggestJump.name,
          tone: "accent",
        },
      ],
    },
    {
      type: "data_table",
      title: "Contract Escalations (Sorted by Weekly Cost Impact)",
      columns: [
        { key: "player", label: "Player", richText: true },
        { key: "pct", label: "Rise", align: "right", numeric: true },
        { key: "oldWage", label: "Previous", align: "right", numeric: true },
        { key: "newWage", label: "New Wage", align: "right", numeric: true },
        { key: "delta", label: "Delta", align: "right", numeric: true },
      ],
      rows,
      initialVisible,
      overflowSummary:
        remaining.length > 0
          ? `${remaining.length} more players (+${formatCompactMoney(remainingDelta, currency)}/wk combined)`
          : undefined,
      defaultSortKey: "delta",
      defaultSortDir: "desc",
    },
  ];
}

function classifyStaffDepartment(role: string): string {
  const r = role.toLowerCase();
  if (r.includes("director") || r.includes("chairman") || r.includes("secretary") || r.includes("board")) {
    return "Executive & Football Leadership";
  }
  if (r.includes("scout") || r.includes("recruitment") || r.includes("loan")) {
    return "Recruitment & Pathways";
  }
  if (r.includes("physio") || r.includes("sports science") || r.includes("sports scientist") || r.includes("doctor") || r.includes("medical")) {
    return "Medical & Sports Science";
  }
  if (r.includes("analyst") || r.includes("data")) {
    return "Performance Analysis";
  }
  return "Coaching & Youth";
}

const MINOR_WORDS = new Set(["of", "the", "and", "in", "for", "to", "on", "at"]);

function titleCaseRole(role: string): string {
  return role
    .trim()
    .split(/\s+/)
    .map((w, idx) => {
      if (!w) return w;
      const lower = w.toLowerCase();
      if (idx > 0 && MINOR_WORDS.has(lower)) return lower;
      return w[0].toUpperCase() + w.slice(1);
    })
    .join(" ");
}

/** 3. "New backroom staff" — KPI summary + department-grouped RosterGrid. */
function parseBackroomStaffTemplate(item: InboxItem): EmailBlock[] | null {
  if (item.subject.toLowerCase() !== "new backroom staff") return null;

  // Format: "We have filled the empty jobs a club of our size should have: Name (role, £12k a week), .... You can see them..."
  const colonIdx = item.body.indexOf(":");
  if (colonIdx < 0) return null;
  const tail = item.body.slice(colonIdx + 1);
  const re = /([^,().]+?)\s*\(([^,()]+),\s*([£$€][^)]+?)\s+a week\)/gi;
  const people: EmailRosterPerson[] = [];
  let totalWeekly = 0;
  let currency = "£";

  let m: RegExpExecArray | null;
  while ((m = re.exec(tail)) !== null) {
    const name = m[1].replace(/^[\s,.;]+/, "").trim();
    const role = titleCaseRole(m[2]);
    const wageRaw = m[3].trim();
    currency = /^[£$€]/.exec(wageRaw)?.[0] ?? currency;
    totalWeekly += parseMoneyAmount(wageRaw);
    people.push({
      name,
      role,
      meta: `${wageRaw}/wk`,
      department: classifyStaffDepartment(role),
    });
  }

  if (people.length === 0) return null;

  const departments = new Set(people.map((p) => p.department));

  return [
    {
      type: "kpi_strip",
      items: [
        { label: "New Appointments", value: String(people.length), tone: "accent" },
        { label: "Departments Filled", value: String(departments.size), tone: "positive" },
        { label: "Combined Weekly Wage", value: `${formatCompactMoney(totalWeekly, currency)}/wk`, tone: "neutral" },
        { label: "Annual Payroll", value: `${formatCompactMoney(totalWeekly * 52, currency)}/yr`, tone: "neutral" },
      ],
    },
    {
      type: "roster_grid",
      title: "Backroom Appointments by Department",
      people,
      groupByDepartment: true,
    },
    {
      type: "prose",
      paragraphs: ["Review the new staff members and delegate department responsibilities on the Staff screen."],
    },
  ];
}

/** 4. "Pre-season friendlies arranged" — FixtureStrip cards with human dates & rest gaps. */
function parseFriendliesTemplate(item: InboxItem): EmailBlock[] | null {
  if (!item.subject.toLowerCase().includes("pre-season friendlies")) return null;

  // Format: "I have arranged these friendlies: Burnley (2026-07-04), Sunderland (2026-07-11), .... You can change them..."
  const colonIdx = item.body.indexOf(":");
  const listSection = colonIdx >= 0 ? item.body.slice(colonIdx + 1) : item.body;
  const re = /([^,.()]+?)\s*\((20\d{2}-\d{2}-\d{2})\)/g;
  const fixtures: EmailFixtureItem[] = [];

  let m: RegExpExecArray | null;
  let idx = 0;
  let prevIso: string | null = null;
  while ((m = re.exec(listSection)) !== null) {
    const opponent = m[1].replace(/^[\s,.;]+/, "").trim();
    const isoDate = m[2];
    const gap = prevIso ? daysBetweenIso(prevIso, isoDate) : null;
    fixtures.push({
      opponent,
      isoDate,
      dateLabel: formatHumanDate(isoDate, false),
      venue: idx % 2 === 0 ? "Home" : "Away",
      gapLabel: gap !== null && gap > 0 ? `+${gap}d rest` : idx === 0 ? "Opener" : undefined,
    });
    prevIso = isoDate;
    idx += 1;
  }

  if (fixtures.length === 0) return null;

  return [
    {
      type: "prose",
      paragraphs: [
        `Your assistant has scheduled ${fixtures.length} pre-season warm-up ${fixtures.length === 1 ? "match" : "matches"} to build match sharpness ahead of the new campaign.`,
      ],
    },
    {
      type: "fixture_strip",
      title: "Scheduled Warm-Up Programme",
      fixtures,
    },
    {
      type: "callout",
      text: "You can cancel, reschedule, or add fixtures at any time from the Pre-season screen.",
      tone: "neutral",
    },
  ];
}

/** 5. European competition qualification ("UEFA Champions League place", etc.). */
function parseEuroQualificationTemplate(item: InboxItem): EmailBlock[] | null {
  const euroLevel = detectEuroLevel(`${item.subject} ${item.body}`);
  if (!euroLevel || (!item.subject.toLowerCase().includes("place") && !item.body.toLowerCase().includes("league phase"))) {
    return null;
  }

  const clubMatch = /^(.+?)\s+are in the\s+(.+?)\s+this season/i.exec(item.body);
  const clubName = clubMatch?.[1]?.trim() ?? "The club";
  const compName = clubMatch?.[2]?.trim() ?? item.subject.replace(/\s+place$/i, "").trim();

  const kickoffMatch = /(20\d{2}-\d{2}-\d{2})/.exec(item.body);
  const kickoffLabel = kickoffMatch ? formatHumanDate(kickoffMatch[1], true) : "Autumn";

  const finalMatch = /final is at (?:the )?([^.]+)\./i.exec(item.body);
  const finalVenue = finalMatch?.[1]?.trim() ?? "TBC";

  const isDirectLeaguePhase = item.body.toLowerCase().includes("straight into the league phase");
  const entryStage = isDirectLeaguePhase
    ? "League Phase (Automatic)"
    : /start in the ([^.]+?) on/i.exec(item.body)?.[1]?.replace(/^\w/, (c) => c.toUpperCase()) ?? "Qualifying";

  const matchesCount = item.body.toLowerCase().includes("six matches") ? "6 Fixtures" : "8 Fixtures";

  const blocks: EmailBlock[] = [
    {
      type: "hero",
      kicker: `European Campaign · ${item.date.slice(0, 4)}/${String((Number(item.date.slice(0, 4)) + 1) % 100).padStart(2, "0")}`,
      title: `${clubName} Enter the ${compName}`,
      subtitle: isDirectLeaguePhase
        ? "Direct qualification into the 36-club League Phase confirmed."
        : `Entering continental competition via ${entryStage}.`,
      tone: "euro",
      euroLevel,
      clubLabel: clubName,
    },
    {
      type: "kpi_strip",
      items: [
        { label: "Entry Stage", value: entryStage, tone: "euro" },
        { label: "League Phase", value: matchesCount, tone: "accent" },
        { label: "Campaign Kick-off", value: kickoffLabel, tone: "neutral" },
        { label: "Final Venue", value: finalVenue, tone: "board" },
      ],
    },
  ];

  if (item.body.toLowerCase().includes("36-club")) {
    blocks.push({
      type: "progression_bar",
      title: "36-Club League Phase Qualification Structure",
      zones: [
        { range: "1st – 8th", outcome: "Direct to Round of 16", tone: "positive", flex: 8 },
        { range: "9th – 24th", outcome: "Knockout Play-offs", tone: "accent", flex: 16 },
        { range: "25th – 36th", outcome: "Eliminated", tone: "danger", flex: 12 },
      ],
    });
  }

  return blocks;
}

/** 6. Board: Season Objectives / Welcome / The Board. */
function parseBoardTemplate(item: InboxItem): EmailBlock[] | null {
  const s = item.subject.toLowerCase();

  if (s === "season objectives") {
    const lines = item.body.split("\n").map((l) => l.trim()).filter(Boolean);
    const intro = lines.filter((l) => !l.startsWith("- "));
    const items: EmailChecklistItem[] = lines
      .filter((l) => l.startsWith("- "))
      .map((l) => {
        const clean = l.slice(2).trim();
        const pm = /\(([^)]+)\)$/.exec(clean);
        const priority = pm?.[1]?.trim();
        const text = pm ? clean.slice(0, pm.index).trim() : clean;
        const pl = (priority ?? "").toLowerCase();
        const tone: EmailTone = pl.includes("must") || pl.includes("critical")
          ? "danger"
          : pl.includes("important")
            ? "warning"
            : "neutral";
        return { text, priority, tone };
      });

    if (items.length === 0) return null;

    const mustCount = items.filter((i) => i.tone === "danger").length;
    return [
      {
        type: "hero",
        kicker: "Boardroom Mandate",
        title: "Season Objectives Set",
        subtitle: humanizeDatesInText(intro.join(" ")),
        tone: "board",
      },
      {
        type: "kpi_strip",
        items: [
          { label: "Total Objectives", value: String(items.length), tone: "board" },
          { label: "Must Achieve", value: String(mustCount), tone: mustCount > 0 ? "danger" : "neutral" },
          { label: "Supporting Goals", value: String(items.length - mustCount), tone: "neutral" },
        ],
      },
      {
        type: "checklist",
        title: "Board Expectations",
        items,
      },
    ];
  }

  if (s === "the board" && item.body.includes(":")) {
    const colon = item.body.indexOf(":");
    const period = item.body.indexOf(".", colon);
    if (period > colon) {
      const namesPart = item.body.slice(colon + 1, period);
      const rest = item.body.slice(period + 1).trim();
      const people: EmailRosterPerson[] = namesPart
        .split(",")
        .map((chunk) => chunk.trim())
        .filter(Boolean)
        .map((chunk) => {
          const rm = /^(.+?)\s*\(([^)]+)\)$/.exec(chunk);
          return {
            name: rm ? rm[1].trim() : chunk,
            role: rm ? titleCaseRole(rm[2]) : "Board Director",
            department: "Board of Directors",
          };
        });
      if (people.length >= 2) {
        return [
          {
            type: "hero",
            kicker: "Club Governance",
            title: "Board of Directors Confirmed",
            subtitle: humanizeDatesInText(rest),
            tone: "board",
          },
          {
            type: "roster_grid",
            title: "Executive Seats",
            people,
            groupByDepartment: false,
          },
        ];
      }
    }
  }

  if (s === "welcome" && item.category === "board") {
    return [
      {
        type: "hero",
        kicker: "Managerial Appointment",
        title: "Welcome to the Club",
        subtitle: humanizeDatesInText(item.body),
        tone: "board",
      },
    ];
  }

  return null;
}

/** 7. Transfers: Incoming Bid, Counter-Offer, Personal Terms, Sponsor Offer. */
function parseDealTemplate(item: InboxItem): EmailBlock[] | null {
  const s = item.subject;
  const sl = s.toLowerCase();

  // Incoming transfer bid: "Club have bid £42m for Player. Note..."
  if (sl.startsWith("bid for ") || sl.startsWith("improved bid for ") || sl.startsWith("release clause")) {
    const player = s.replace(/^(?:improved\s+)?bid for\s+|^release clause[^:]*:\s*/i, "").trim();
    const feeMatch = /(?:bid|met|triggered|offered|of)\s+([£$€][\d.,]+[kmb]?)/i.exec(item.body);
    const fee = feeMatch?.[1] ?? "Undisclosed";
    const dueLabel = item.due ? formatHumanDate(item.due, false) : "Window deadline";
    const firstPara = item.body.split("\n")[0]?.trim() ?? item.body;
    return [
      {
        type: "deal_summary",
        dealKind: sl.includes("release clause") ? "clause" : "bid",
        headline: sl.includes("release clause") ? "Release Clause Triggered" : "Incoming Transfer Offer",
        subjectEntity: player,
        counterparty: item.from,
        primaryMetricLabel: "Offered Fee",
        primaryMetricValue: fee,
        secondaryMetrics: [
          { label: "Buying Club", value: item.from },
          { label: "Decision Window", value: item.days_left !== null ? (item.days_left <= 0 ? "Today" : `${item.days_left}d left`) : dueLabel, tone: item.urgent ? "danger" : "neutral" },
        ],
        note: humanizeDatesInText(firstPara),
      },
    ];
  }

  // Counter-offer: "Club want £50m for Player (you offered £38m). Note"
  if (sl.startsWith("counter-offer for ")) {
    const player = s.replace(/^counter-offer for\s+/i, "").trim();
    const wantMatch = /want\s+([£$€][\d.,]+[kmb]?)/i.exec(item.body);
    const offeredMatch = /offered\s+([£$€][\d.,]+[kmb]?)/i.exec(item.body);
    return [
      {
        type: "deal_summary",
        dealKind: "counter",
        headline: "Selling Club Counter-Offer",
        subjectEntity: player,
        counterparty: item.from,
        primaryMetricLabel: "Counter Valuation",
        primaryMetricValue: wantMatch?.[1] ?? "Revised Fee",
        secondaryMetrics: [
          { label: "Your Previous Bid", value: offeredMatch?.[1] ?? "—" },
          { label: "Selling Club", value: item.from },
        ],
        note: humanizeDatesInText(item.body),
      },
    ];
  }

  // Sponsor offer: "A front-of-shirt offer worth £24m a year for 3 seasons."
  if (sl.startsWith("sponsor offer:")) {
    const slot = s.replace(/^sponsor offer:\s*/i, "").trim();
    const annualMatch = /worth\s+([£$€][\d.,]+[kmb]?)/i.exec(item.body);
    const yearsMatch = /for\s+(\d+)\s+seasons?/i.exec(item.body);
    const annualRaw = annualMatch?.[1] ?? "—";
    const years = yearsMatch ? Number(yearsMatch[1]) : 1;
    const totalVal = annualMatch ? formatCompactMoney(parseMoneyAmount(annualRaw) * years) : "—";
    return [
      {
        type: "deal_summary",
        dealKind: "sponsor",
        headline: `Commercial Offer · ${slot}`,
        subjectEntity: slot,
        counterparty: item.from,
        primaryMetricLabel: "Annual Value",
        primaryMetricValue: `${annualRaw}/yr`,
        secondaryMetrics: [
          { label: "Term Length", value: `${years} ${years === 1 ? "Season" : "Seasons"}` },
          { label: "Total Contract", value: totalVal, tone: "positive" },
          { label: "Expires", value: item.due ? formatHumanDate(item.due, false) : "Soon", tone: item.urgent ? "warning" : "neutral" },
        ],
        note: humanizeDatesInText(item.body),
      },
    ];
  }

  return null;
}

/** 8. Medical & Injury Reports. */
function parseMedicalTemplate(item: InboxItem): EmailBlock[] | null {
  const sl = item.subject.toLowerCase();
  if (!sl.endsWith(" injured") && !sl.includes("new injuries") && !sl.endsWith(" suspended")) return null;

  const daysMatch = /out for about\s+(\d+)\s+days?/i.exec(item.body);
  const whatMatch = /picked up\s+(.+?)\s+(?:in the friendly\s+)?and will be out/i.exec(item.body);
  const player = item.subject.replace(/\s+(?:injured|suspended)$/i, "").trim();

  if (sl.endsWith(" injured") && daysMatch) {
    const days = Number(daysMatch[1]);
    const severity: EmailTone = days >= 28 ? "danger" : days >= 10 ? "warning" : "accent";
    const durationLabel = days >= 14 ? `${Math.round(days / 7)} weeks (~${days}d)` : `${days} days`;
    return [
      {
        type: "kpi_strip",
        items: [
          { label: "Player", value: player, tone: "neutral" },
          { label: "Diagnosis", value: whatMatch ? titleCaseRole(whatMatch[1]) : "Knock / Strain", tone: severity },
          { label: "Estimated Layoff", value: durationLabel, tone: severity },
        ],
      },
      {
        type: "prose",
        paragraphs: [humanizeDatesInText(item.body)],
      },
    ];
  }

  return null;
}

/** 9. Opposition & Scouting Reports. */
function parseOppositionReportTemplate(item: InboxItem): EmailBlock[] | null {
  const sl = item.subject.toLowerCase();
  if (!sl.startsWith("opposition report:")) return null;

  const opp = item.subject.replace(/^opposition report:\s*/i, "").trim();
  const dangerMatch = /(?:one to stop is|best player is)\s+([^:.(]+)(?:\s*\(([^)]+)\))?(?::\s*([^.]+))?/i.exec(item.body);
  const paperMatch = /(On paper[^.]+\.)/i.exec(item.body);

  const kpis: { label: string; value: string; sub?: string; tone?: EmailTone }[] = [
    { label: "Opponent", value: opp, tone: "accent" },
  ];
  if (dangerMatch) {
    kpis.push({
      label: "Key Threat",
      value: dangerMatch[1].trim(),
      sub: (dangerMatch[3] ?? dangerMatch[2] ?? "").trim() || undefined,
      tone: "danger",
    });
  }
  if (paperMatch) {
    const verdict = paperMatch[1].toLowerCase().includes("stronger than us")
      ? "Underdogs · Stay Compact"
      : paperMatch[1].toLowerCase().includes("we are the stronger")
        ? "Favourites · Expect Low Block"
        : "Even Matchup";
    kpis.push({ label: "Strength Assessment", value: verdict, tone: "neutral" });
  }

  const sentences = item.body
    .split(/(?<=[.!?])\s+/)
    .map((x) => humanizeDatesInText(x.trim()))
    .filter(Boolean);

  return [
    {
      type: "hero",
      kicker: "Pre-Match Opposition Dossier",
      title: `Scouting Brief: ${opp}`,
      subtitle: `Prepared by ${item.from}`,
      tone: "accent",
    },
    { type: "kpi_strip", items: kpis },
    {
      type: "checklist",
      title: "Tactical Notes",
      items: sentences.map((s) => ({ text: s, tone: "neutral" })),
    },
  ];
}

/** 10. Player Scouting Report Ready ("Report: Triston Rowe"). */
function parseScoutReportTemplate(item: InboxItem): EmailBlock[] | null {
  const playerName = extractScoutReportPlayerName(item);
  if (!playerName || !/^report:/i.test(item.subject.trim())) return null;

  const verdictMatch = /\bverdict:\s*(sign|consider|monitor|avoid)\b/i.exec(item.body);
  const verdict = verdictMatch ? verdictMatch[1].toUpperCase() : null;
  const verdictTone: EmailTone =
    verdict === "SIGN"
      ? "positive"
      : verdict === "CONSIDER"
        ? "accent"
        : verdict === "AVOID"
          ? "danger"
          : "neutral";

  const clubMatch = /\(([^()]+)\)\s+is ready/i.exec(item.body);
  const clubName = clubMatch ? clubMatch[1].trim() : null;

  const kpis: { label: string; value: string; tone?: EmailTone }[] = [
    { label: "Player", value: playerName, tone: "accent" },
  ];
  if (clubName) {
    kpis.push({ label: "Club", value: clubName, tone: "neutral" });
  }
  if (verdict) {
    kpis.push({ label: "Verdict", value: verdict, tone: verdictTone });
  }
  kpis.push({ label: "Filed By", value: item.from, tone: "neutral" });

  return [
    {
      type: "hero",
      kicker: "Scouting Report Ready",
      title: playerName,
      subtitle: humanizeDatesInText(item.body),
      tone: verdictTone === "neutral" ? "accent" : verdictTone,
    },
    { type: "kpi_strip", items: kpis },
  ];
}

const TRAINING_SESSION_COLORS: Record<string, string> = {
  General: "#64748b",
  "Match Preparation": "#6366f1",
  "Set Pieces": "#0284c7",
  Physical: "#06b6d4",
  "Match Focus": "#7c3aed",
  Tactical: "#3b82f6",
  Defending: "#22c55e",
  Attacking: "#f59e0b",
  Technical: "#14b8a6",
};

function parseTrainingPlayerList(raw: string | undefined): EmailTrainingPlayerRating[] {
  if (!raw || raw.trim().toLowerCase() === "none") return [];
  const out: EmailTrainingPlayerRating[] = [];
  for (const entry of raw.split(";")) {
    const parts = entry.split("|").map((s) => s.trim());
    if (parts.length >= 3) {
      const idNum = Number(parts[0]);
      const name = parts[1];
      const rating = Number(parts[2]);
      const delta = parts[3] ? Number(parts[3]) : 0;
      if (name && Number.isFinite(rating)) {
        out.push({
          id: Number.isFinite(idNum) && idNum > 0 ? idNum : null,
          name,
          rating,
          delta: Number.isFinite(delta) ? delta : 0,
        });
      }
    }
  }
  return out;
}

/** 11. "Training Week In Review - ..." — FM24-style weekly squad training summary card. */
export function parseTrainingReviewTemplate(item: InboxItem): EmailBlock[] | null {
  const m = /\[TRAINING_REVIEW\]([\s\S]*?)\[\/TRAINING_REVIEW\]/.exec(item.body);
  if (!m) return null;

  const intro = item.body.slice(0, m.index).trim() || "I have compiled a report on this week's training.";
  const fields: Record<string, string> = {};
  for (const line of m[1].split("\n")) {
    const idx = line.indexOf(":");
    if (idx <= 0) continue;
    const k = line.slice(0, idx).trim().toLowerCase();
    const v = line.slice(idx + 1).trim();
    fields[k] = v;
  }

  const rawSquadKey = (fields.squad_key || "first_team").toLowerCase();
  const squadKey: "first_team" | "u21" | "u18" =
    rawSquadKey === "u21" || rawSquadKey === "u18" ? rawSquadKey : "first_team";
  const squadTitle =
    fields.squad_title ||
    item.subject.replace(/^Training Week In Review\s*[-–—]\s*/i, "").trim() ||
    "First Team";

  const sessions: EmailTrainingSessionSlice[] = [];
  for (const part of (fields.sessions || "").split(",")) {
    const eq = part.indexOf("=");
    if (eq <= 0) continue;
    const label = part.slice(0, eq).trim();
    const count = Number(part.slice(eq + 1).trim());
    if (label && Number.isFinite(count) && count > 0) {
      sessions.push({
        label,
        count,
        color: TRAINING_SESSION_COLORS[label] ?? "#38bdf8",
      });
    }
  }

  const rawLevel = (fields.intensity_level || "Medium").toLowerCase();
  const intensityLevel: "Low" | "Medium" | "High" =
    rawLevel === "low" ? "Low" : rawLevel === "high" ? "High" : "Medium";
  const intensityScore = Number(fields.intensity_score) || (intensityLevel === "Low" ? 35 : intensityLevel === "High" ? 82 : 58);
  const avgRating = Number(fields.avg_rating) || 7.25;
  const familiarityPct = Number(fields.familiarity_pct) || 70;
  const familiaritySessions = Number(fields.familiarity_sessions) || 0;

  const parseCsvNone = (raw: string | undefined): string[] => {
    if (!raw || raw.trim().toLowerCase() === "none") return [];
    return raw.split(",").map((s) => s.trim()).filter(Boolean);
  };

  const block: EmailTrainingReviewBlock = {
    type: "training_review",
    squadKey,
    squadTitle,
    intro,
    sessions,
    intensityLevel,
    intensityScore: Math.max(0, Math.min(100, intensityScore)),
    intensityNote: fields.intensity_note || "",
    avgRating,
    performanceNote: fields.performance_note || "",
    best: parseTrainingPlayerList(fields.best),
    worst: parseTrainingPlayerList(fields.worst),
    familiarityPct: Math.max(0, Math.min(100, familiarityPct)),
    familiaritySessions,
    familiarityNote: fields.familiarity_note || "",
    gains: parseCsvNone(fields.gains),
    injuries: parseCsvNone(fields.injuries),
  };

  return [block];
}

// ---------------------------------------------------------------------------
// Phase 2: Universal Smart Fallback Formatter (for all other ~200 emails)
// ---------------------------------------------------------------------------

function parseUniversalFallback(item: InboxItem): EmailBlock[] {
  const rawLines = item.body
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);

  const blocks: EmailBlock[] = [];
  let proseBuf: string[] = [];
  let bulletBuf: EmailChecklistItem[] = [];

  const flushProse = () => {
    if (proseBuf.length > 0) {
      blocks.push({ type: "prose", paragraphs: proseBuf.map((p) => humanizeDatesInText(p)) });
      proseBuf = [];
    }
  };
  const flushBullets = () => {
    if (bulletBuf.length > 0) {
      blocks.push({ type: "checklist", items: bulletBuf });
      bulletBuf = [];
    }
  };

  for (const line of rawLines) {
    if (/^[-•*]\s+/.test(line)) {
      flushProse();
      const text = humanizeDatesInText(line.replace(/^[-•*]\s+/, "").trim());
      bulletBuf.push({ text, tone: "neutral" });
    } else {
      flushBullets();
      proseBuf.push(line);
    }
  }
  flushProse();
  flushBullets();

  // For deadlines/meetings, add a clean scheduling KPI strip above the body.
  if (item.kind === "deadline" && item.due) {
    const countdown =
      item.days_left === null
        ? "Scheduled"
        : item.days_left <= 0
          ? "Today"
          : item.days_left === 1
            ? "Tomorrow"
            : `In ${item.days_left} days`;
    blocks.unshift({
      type: "kpi_strip",
      items: [
        { label: "Scheduled Date", value: formatHumanDate(item.due, true), tone: "neutral" },
        { label: "Countdown", value: countdown, tone: item.urgent ? "warning" : "accent" },
      ],
    });
  }

  // For press conferences waiting on answer, highlight urgency.
  if (item.key === "press") {
    blocks.unshift({
      type: "callout",
      title: "Media Waiting in Press Room",
      text: "Your answers shape dressing-room morale and board perception. You can attend directly or send your assistant manager.",
      tone: "media",
    });
  }

  return blocks.length > 0 ? blocks : [{ type: "prose", paragraphs: [humanizeDatesInText(item.body)] }];
}

/**
 * Builds the complete composable EmailDocument for any InboxItem.
 * Uses native `item.blocks` when provided by Rust, otherwise runs the deterministic
 * template synthesizers + Phase 2 universal fallback.
 */
export function buildEmailDocument(item: InboxItem): EmailDocument {
  const masthead = item.masthead ?? inferMasthead(item);
  const inlineActions = parseInlineActions(item);
  const primaryCtaLabel = inferContextualActionLabel(item);
  const subject = humanizeDatesInText(item.subject);
  const isDutyProposal = /^duty\d+$/.test(item.key);
  // Staff proposals already have Approve Proposal + Decline inline, so hide the redundant "Approve or turn down" button.
  const hidePrimaryScreenCta = isDutyProposal;

  if (item.blocks && item.blocks.length > 0) {
    return { masthead, subject, blocks: item.blocks, primaryCtaLabel, hidePrimaryScreenCta, inlineActions, templateId: "native" };
  }

  const matchers: [string, (i: InboxItem) => EmailBlock[] | null][] = [
    ["training_review", parseTrainingReviewTemplate],
    ["loans", parseLoansTemplate],
    ["pay_rises", parsePayRisesTemplate],
    ["backroom_staff", parseBackroomStaffTemplate],
    ["friendlies", parseFriendliesTemplate],
    ["euro_qualification", parseEuroQualificationTemplate],
    ["board", parseBoardTemplate],
    ["deal", parseDealTemplate],
    ["medical", parseMedicalTemplate],
    ["opposition", parseOppositionReportTemplate],
    ["scout_report", parseScoutReportTemplate],
  ];

  for (const [templateId, fn] of matchers) {
    const blocks = fn(item);
    if (blocks && blocks.length > 0) {
      return {
        masthead,
        subject,
        blocks,
        primaryCtaLabel,
        hidePrimaryScreenCta: hidePrimaryScreenCta || templateId === "training_review",
        inlineActions,
        templateId,
      };
    }
  }

  return {
    masthead,
    subject,
    blocks: parseUniversalFallback(item),
    primaryCtaLabel,
    hidePrimaryScreenCta,
    inlineActions,
    templateId: "universal",
  };
}
