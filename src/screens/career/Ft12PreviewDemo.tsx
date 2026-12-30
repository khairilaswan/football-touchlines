import { useEffect, useMemo, useRef, useState } from "react";
import DynamicsPanel from "../../dynamics/DynamicsPanel";
import RoutineSetup from "../../agenda/RoutineSetup";
import MeetingsBoard from "../../agenda/MeetingsBoard";
import LocationPanel, { type LocationPreviewAction } from "../../agenda/LocationPanel";
import type { AgendaView, DayStart, EntryView, Place, Preset, Routine } from "../../agenda/types";
import { PLACE_TITLE, clockOf, travelDetail } from "../../agenda/types";
import { buildManagerRoutineCards, resolvePreviewDayStart } from "../../agenda/routineHelpers";
import {
  applyLocationPreviewAction,
  createInitialLocationPreviewState,
} from "../../themelab/locationPreviewData";
import SquadDepthPanel from "./SquadDepthPanel";
import type { Position, SquadRow, TacticView } from "../../types";
import Modal from "../../ui/Modal";
import { SAMPLE_DYNAMICS_VIEW } from "./ft10PreviewData";
import PreMatchDressingRoom from "./live/PreMatchDressingRoom";
import PreMatchBroadcastOverlay from "./live/PreMatchBroadcastOverlay";
import { drawPreMatch2DCanvas } from "./live/preMatch2D";
import { BROADCAST_AUTO_DURATION, WALKOUT_TOTAL_DURATION, type PreMatchStage } from "./live/preMatchSequence";
import TouchlineDialog, { type TouchTab } from "./live/TouchlineDialog";
import { NO_TALKS, type Talks } from "./live/TeamTalk";
import {
  applyMatchdayPreviewCommand,
  createMatchdayPreviewData,
  MATCHDAY_PREVIEW_HOME_BENCH,
} from "./live/matchdayPreviewFixture";
import "./ft12Preview.css";
import "../../agenda/agenda.css";

type PreviewTab = "routine" | "meetings" | "here" | "depth" | "tables" | "matchday";

function makeSquadPlayer(
  patch: Partial<SquadRow> & { id: number; name: string; position: Position; ability: number; age: number },
): SquadRow {
  return {
    id: patch.id,
    name: patch.name,
    number: patch.number ?? patch.id,
    position: patch.position,
    other_positions: patch.other_positions ?? [],
    age: patch.age,
    ability: patch.ability,
    potential_hint: patch.potential_hint ?? "Good",
    condition: patch.condition ?? 0.94,
    freshness: patch.freshness ?? "fresh",
    injury_days: patch.injury_days ?? 0,
    suspended: patch.suspended ?? 0,
    wage: patch.wage ?? 110_000,
    contract_expires: patch.contract_expires ?? "2030-06-30",
    youth: patch.youth ?? false,
    apps: 0,
    goals: 0,
    assists: 0,
    yellows: 0,
    average_rating: null,
    value: 35_000_000,
    loan_from: patch.loan_from ?? null,
    loaned_to: patch.loaned_to ?? null,
    listed: false,
    loan_listed: false,
    leaving: false,
    release_clause: null,
  };
}

const PREVIEW_SQUAD_ROWS: SquadRow[] = [
  makeSquadPlayer({ id: 1, name: "Emiliano Martínez", position: "GK", ability: 82, age: 33, contract_expires: "2029-06-30" }),
  makeSquadPlayer({ id: 2, name: "Mike Penders", position: "GK", ability: 70, age: 20, contract_expires: "2032-06-30" }),
  makeSquadPlayer({ id: 3, name: "Freddy Bernal", position: "GK", ability: 46, age: 18, youth: true, contract_expires: "2029-06-30" }),

  makeSquadPlayer({ id: 10, name: "Wesley Fofana", position: "CB", ability: 80, age: 25, contract_expires: "2029-06-30" }),
  makeSquadPlayer({ id: 11, name: "Levi Colwill", position: "CB", other_positions: ["LB"], ability: 79, age: 23, contract_expires: "2029-06-30" }),
  makeSquadPlayer({ id: 12, name: "Maxence Lacroix", position: "CB", ability: 77, age: 26, contract_expires: "2032-06-30" }),
  makeSquadPlayer({ id: 13, name: "Jorrel Hato", position: "CB", other_positions: ["LB"], ability: 74, age: 20, contract_expires: "2032-06-30" }),
  makeSquadPlayer({ id: 14, name: "Dante Waite", position: "CB", ability: 44, age: 19, youth: true }),

  makeSquadPlayer({ id: 20, name: "Pep Chavarría", position: "LB", ability: 72, age: 28, contract_expires: "2027-06-30" }),
  makeSquadPlayer({ id: 21, name: "Yisa Alao", position: "LB", ability: 45, age: 18, youth: true }),

  makeSquadPlayer({ id: 25, name: "Reece James", position: "RB", other_positions: ["CB"], ability: 85, age: 26, contract_expires: "2032-06-30" }),
  makeSquadPlayer({ id: 26, name: "Malo Gusto", position: "RB", ability: 74, age: 23, contract_expires: "2030-06-30" }),
  makeSquadPlayer({ id: 27, name: "Lewi Richards", position: "RB", ability: 50, age: 19, youth: true }),

  makeSquadPlayer({ id: 30, name: "Moisés Caicedo", position: "DM", other_positions: ["CM"], ability: 85, age: 24, contract_expires: "2033-06-30" }),
  makeSquadPlayer({ id: 31, name: "Roméo Lavia", position: "DM", ability: 74, age: 22, injury_days: 14, contract_expires: "2030-06-30" }),
  makeSquadPlayer({ id: 32, name: "Isaac Badu", position: "DM", ability: 43, age: 18, youth: true }),

  makeSquadPlayer({ id: 35, name: "Valentín Barco", position: "CM", other_positions: ["LB"], ability: 74, age: 21, contract_expires: "2033-06-30" }),
  makeSquadPlayer({ id: 36, name: "Jordan Henderson", position: "CM", other_positions: ["DM"], ability: 71, age: 36, contract_expires: "2027-06-30" }),
  makeSquadPlayer({ id: 37, name: "Harrison McMahon", position: "CM", ability: 58, age: 20, contract_expires: "2028-06-30" }),
  makeSquadPlayer({ id: 38, name: "Reggie Watson", position: "CM", ability: 54, age: 19, youth: true }),

  makeSquadPlayer({ id: 40, name: "Cole Palmer", position: "AM", other_positions: ["RW"], ability: 87, age: 24, contract_expires: "2034-06-30" }),
  makeSquadPlayer({ id: 41, name: "Kendry Páez", position: "AM", other_positions: ["RW"], ability: 67, age: 19, contract_expires: "2033-06-30" }),
  makeSquadPlayer({ id: 42, name: "Mahdi Nicoll-Jazuli", position: "AM", ability: 52, age: 18, youth: true }),

  makeSquadPlayer({ id: 45, name: "Morgan Rogers", position: "LW", other_positions: ["AM", "ST"], ability: 79, age: 23, contract_expires: "2032-06-30" }),
  makeSquadPlayer({ id: 46, name: "Pedro Neto", position: "LW", other_positions: ["RW"], ability: 76, age: 26, contract_expires: "2032-06-30" }),
  makeSquadPlayer({ id: 47, name: "Kwamina Ampah", position: "LW", ability: 42, age: 18, youth: true }),

  makeSquadPlayer({ id: 50, name: "Estêvão", position: "RW", other_positions: ["AM"], ability: 76, age: 19, contract_expires: "2032-06-30" }),
  makeSquadPlayer({ id: 51, name: "Geovany Quenda", position: "RW", ability: 72, age: 19, loan_from: "Sporting CP", contract_expires: "2027-06-30" }),
  makeSquadPlayer({ id: 52, name: "Mathis Eboué", position: "RW", ability: 48, age: 18, youth: true }),

  makeSquadPlayer({ id: 55, name: "João Pedro", position: "ST", other_positions: ["AM"], ability: 81, age: 24, contract_expires: "2034-06-30" }),
  makeSquadPlayer({ id: 56, name: "Danny Welbeck", position: "ST", ability: 73, age: 35, contract_expires: "2027-06-30" }),
  makeSquadPlayer({ id: 57, name: "Emmanuel Emegha", position: "ST", ability: 71, age: 23, contract_expires: "2033-06-30" }),
  makeSquadPlayer({ id: 58, name: "Chizzy Ezenwata", position: "ST", ability: 50, age: 18, youth: true }),
];

const PREVIEW_TACTIC_VIEW = {
  tactic: {
    formation: "3-5-2",
  },
  slots: [
    { position: "GK" },
    { position: "CB" },
    { position: "CB" },
    { position: "CB" },
    { position: "LB" },
    { position: "RB" },
    { position: "DM" },
    { position: "CM" },
    { position: "CM" },
    { position: "ST" },
    { position: "ST" },
  ],
} as unknown as TacticView;

function makePreviewEntry(
  patch: Partial<EntryView> & Pick<EntryView, "id" | "date" | "slot" | "kind" | "title" | "place">,
): EntryView {
  return {
    id: patch.id,
    date: patch.date,
    slot: patch.slot,
    kind: patch.kind,
    invitees: patch.invitees ?? [],
    urgent: patch.urgent ?? false,
    routine: patch.routine ?? true,
    auto: patch.auto ?? false,
    status: patch.status ?? "planned",
    outcome: patch.outcome ?? null,
    alerted: false,
    club: null,
    fixture: null,
    reached: false,
    minute: patch.minute ?? null,
    at: null,
    announced: false,
    conv: null,
    warned: false,
    report: patch.report ?? null,
    title: patch.title,
    place: patch.place,
    invitee_names: patch.invitee_names ?? [],
    topics: patch.topics ?? [],
  };
}

const PREVIEW_UPCOMING_MEETINGS: EntryView[] = [
  makePreviewEntry({
    id: 101,
    date: "2026-07-03",
    slot: "morning",
    kind: "club_meeting",
    minute: 12 * 60,
    title: "Pre-match staff briefing",
    place: "office",
    invitee_names: ["Sebastián Parrilla", "Bryce Cavanagh", "Jordan Mellor", "Ben Roberts", "Callum Chadwick", "Woody Dewar", "Alberto Encinas"],
    topics: [
      ["match_prep_brief", "Burnley 4-4-1-1 press triggers", "Review compact mid-block shape and transition cues"],
      ["medical", "Matchday squad availability", "Confirm Roméo Lavia recovery timeline"],
    ],
  }),
  makePreviewEntry({
    id: 102,
    date: "2026-07-03",
    slot: "afternoon",
    kind: "press_conference",
    minute: 16 * 60,
    title: "Pre-match press conference — Burnley",
    place: "press_room",
    invitee_names: ["Jason Stansfield", "Archie Farrow", "Khairulazhan Khalili", "Claire Owen"],
    topics: [["face_press", "Face the press", "Opening home friendly expectations and captaincy decision"]],
  }),
  makePreviewEntry({
    id: 103,
    date: "2026-07-05",
    slot: "morning",
    kind: "club_meeting",
    auto: true,
    minute: 10 * 60,
    title: "Post-match staff debrief",
    place: "office",
    invitee_names: ["Sebastián Parrilla", "Jordan Mellor", "Woody Dewar", "Callum Chadwick"],
    topics: [["match_debrief", "xG & pressing debrief", "Review recovery load for starters"]],
  }),
  makePreviewEntry({
    id: 104,
    date: "2026-07-06",
    slot: "morning",
    kind: "board_meeting",
    urgent: true,
    routine: false,
    minute: 11 * 60,
    title: "Board summer transfer budget review",
    place: "boardroom",
    invitee_names: ["Reece Sadler", "Kyle Samuels", "Club Chairman"],
    topics: [["window_strategy", "Remaining £52.0M transfer budget", "Sign-off on centre-back & defensive midfield shortlist"]],
  }),
  makePreviewEntry({
    id: 105,
    date: "2026-07-08",
    slot: "afternoon",
    kind: "club_meeting",
    auto: true,
    minute: 16 * 60,
    title: "Recruitment meeting (window active)",
    place: "office",
    invitee_names: ["Reece Sadler", "Kyle Samuels", "Chief Scout"],
    topics: [["recruitment", "Window targets & loan exits", "Review U21 loan pathways"]],
  }),
  makePreviewEntry({
    id: 106,
    date: "2026-07-14",
    slot: "afternoon",
    kind: "team_meeting",
    routine: false,
    minute: 14 * 60,
    title: "Squad tactical alignment talk",
    place: "training_ground",
    invitee_names: ["Reece James", "Cole Palmer", "Moisés Caicedo", "Emiliano Martínez", "Wesley Fofana", "João Pedro", "Levi Colwill"],
    topics: [["game_plan", "3-5-2 wing-back rotations", "Align pressing triggers and season top-four target"]],
  }),
];

const PREVIEW_RECENT_MEETINGS: EntryView[] = [
  makePreviewEntry({
    id: 201,
    date: "2026-07-02",
    slot: "afternoon",
    kind: "team_meeting",
    auto: true,
    status: "done",
    outcome: "Sebastián Parrilla held it for you. The squad walks through the opponent's threats, set pieces and match plan.",
    minute: 14 * 60,
    title: "Opponent scouting & game plan",
    place: "training_ground",
    invitee_names: ["Emiliano Martínez", "Reece James", "Cole Palmer", "Moisés Caicedo", "Wesley Fofana"],
    report: {
      held: true,
      chair: "Sebastián Parrilla",
      chair_role: "Assistant manager",
      present: ["Emiliano Martínez", "Reece James", "Cole Palmer", "Moisés Caicedo", "Wesley Fofana", "Levi Colwill"],
      topic: "Burnley shape & transitions",
      points: [
        "Walked through Burnley's 4-4-1-1 mid-block and wing-back overload triggers.",
        "Assigned near-post corner markers and second-ball counter-press lanes.",
      ],
      outcome: "Squad responded positively; tactical sharpness ticked up ahead of the friendly.",
      effects: ["+2 Tactical familiarity", "+1 Squad sharpness"],
      follow_up: ["Review left wing-back rotation with Pep Chavarría before kick-off."],
    },
  }),
  makePreviewEntry({
    id: 202,
    date: "2026-07-02",
    slot: "morning",
    kind: "press_conference",
    routine: false,
    auto: true,
    status: "done",
    outcome: "Sebastián Parrilla held it for you. The usual questions, the usual answers.",
    minute: 10 * 60,
    title: "New appointment press conference — Chelsea",
    place: "press_room",
    invitee_names: ["Jason Stansfield", "Archie Farrow"],
    report: {
      held: true,
      chair: "Sebastián Parrilla",
      chair_role: "Assistant manager",
      present: ["Jason Stansfield", "Archie Farrow", "Claire Owen"],
      topic: "First-day media introduction",
      points: ["Emphasized squad cohesion, Champions League ambitions, and youth integration."],
      outcome: "Calm reception across national and local outlets.",
      effects: ["+1 Media rapport"],
      follow_up: [],
    },
  }),
];

export default function Ft12PreviewDemo({
  initialTab = "routine",
  cinemaFullscreen = false,
  onExitCinema,
}: {
  initialTab?: PreviewTab;
  cinemaFullscreen?: boolean;
  onExitCinema?: () => void;
} = {}) {
  const [tab, setTab] = useState<PreviewTab>(initialTab);
  const [toast, setToast] = useState<string | null>(null);

  // 1. Live RoutineSetup state backed by production AgendaView shape
  const [routineCards, setRoutineCards] = useState(() => buildManagerRoutineCards(true, false));
  const [dayStart, setDayStart] = useState<DayStart>({ mode: "first_event" });

  // 2. Live MeetingsBoard state
  const [upcomingMeetings, setUpcomingMeetings] = useState<EntryView[]>(PREVIEW_UPCOMING_MEETINGS);
  const [recentMeetings] = useState<EntryView[]>(PREVIEW_RECENT_MEETINGS);

  // 3. Live LocationPanel state
  const [locState, setLocState] = useState(() => createInitialLocationPreviewState());
  const [pendingTravel, setPendingTravel] = useState<{ place: Place; minutes: number } | null>(null);

  const showToast = (msg: string) => {
    setToast(msg);
  };

  const routineAgendaView = useMemo<AgendaView>(() => {
    const base = createInitialLocationPreviewState().view;
    return {
      ...base,
      routine_cards: routineCards,
      presets: [
        ["recommended", "Recommended", "Balanced pro club schedule with auto-trimmed congested weeks and assistant cover."],
        ["hands_on", "Hands-on", "Every press event, staff brief, and squad check-in run personally."],
        ["light", "Light touch", "Big-game press and monthly board/recruitment check-ins; routine ones covered."],
        ["off", "Nothing regular", "No recurring routines booked automatically. Schedule manually as needed."],
      ],
      start_place: dayStart.mode === "custom" ? dayStart.place : null,
      start_default: "training_ground",
      start_places: ["training_ground", "office", "academy", "home"],
      day_start: dayStart,
      next_day_start: resolvePreviewDayStart(dayStart, "training_ground"),
    };
  }, [routineCards, dayStart]);

  const handleSetRoutine = (updated: Routine) => {
    setRoutineCards((prev) =>
      prev.map((c) =>
        (c.routine.key ?? c.routine.kind) === (updated.key ?? updated.kind)
          ? { ...c, routine: updated }
          : c,
      ),
    );
  };

  const handleRoutinePreset = (preset: Preset) => {
    setRoutineCards((prev) =>
      prev.map((c) => {
        if (preset === "off") return { ...c, routine: { ...c.routine, on: false } };
        if (preset === "hands_on") {
          return { ...c, routine: { ...c.routine, on: true, auto: false, attendance: "always" } };
        }
        if (preset === "light") {
          const keep = c.routine.kind === "press_conference" || c.routine.kind === "board_meeting" || c.routine.key === "staff_recruitment";
          return { ...c, routine: { ...c.routine, on: keep, auto: true, attendance: "big_games" } };
        }
        return { ...c, routine: { ...c.routine, on: true, auto: true, attendance: c.routine.kind === "media_spot" ? "big_games" : "always" } };
      }),
    );
    showToast(`Applied "${preset.replace("_", " ")}" routine preset.`);
  };

  const handleLocationAction = (action: LocationPreviewAction) => {
    if (action.kind === "go") {
      const info = locState.view.places.find((p) => p.place === action.place);
      setPendingTravel({ place: action.place, minutes: info?.minutes ?? 15 });
      return;
    }
    setLocState((prev) => applyLocationPreviewAction(prev, action));
    if (action.kind === "talk") {
      showToast(`Started face-to-face conversation with ${action.person.name}.`);
    }
  };

  // 6. Matchday Pre-Match Opening Sequence & Widened Touchline V4 state
  const matchdayBase = useMemo(() => createMatchdayPreviewData(), []);
  const [matchSnap, setMatchSnap] = useState(matchdayBase.snapshot);
  const [matchTalks, setMatchTalks] = useState<Talks>(NO_TALKS);
  const [matchStage, setMatchStage] = useState<PreMatchStage>("team_news");
  const matchPreMatch = matchStage !== "live";
  const [matchMuted, setMatchMuted] = useState(false);
  const [matchElapsed, setMatchElapsed] = useState(0);
  const previewCanvasRef = useRef<HTMLCanvasElement>(null);
  const previewWrapRef = useRef<HTMLDivElement>(null);
  const [touchlineTab, setTouchlineTab] = useState<TouchTab | null>(null);
  const [matchSubsMade, setMatchSubsMade] = useState<{ off: number; on: number; minute: string }[]>([]);
  const matchAllPlayers = useMemo(
    () => [
      ...matchdayBase.start.home.starters,
      ...matchdayBase.start.home.bench,
      ...matchdayBase.start.away.starters,
    ],
    [matchdayBase],
  );
  const matchName = (id: number) => matchAllPlayers.find((p) => p.id === id)?.name ?? `#${id}`;
  const matchNatural = (id: number): Position =>
    matchAllPlayers.find((p) => p.id === id)?.natural_position ?? "CM";

  useEffect(() => {
    if (tab !== "matchday" || (matchStage !== "broadcast_lineups" && matchStage !== "walkout")) return;
    const startTime = performance.now();
    let pushedAt = startTime;
    let raf = 0;
    setMatchElapsed(0);
    const tick = (now: number) => {
      const elapsed = (now - startTime) / 1000;
      const c = previewCanvasRef.current;
      const w = previewWrapRef.current;
      if (c && w) {
        const ctx = c.getContext("2d");
        if (ctx) {
          drawPreMatch2DCanvas(
            ctx,
            c,
            { w: w.clientWidth || 960, h: w.clientHeight || 540 },
            matchdayBase.start,
            matchStage,
            elapsed,
            "broadcast",
          );
        }
      }
      if (now - pushedAt >= 100) {
        pushedAt = now;
        setMatchElapsed(elapsed);
      }
      if (matchStage === "broadcast_lineups" && elapsed >= BROADCAST_AUTO_DURATION) {
        setMatchStage("walkout");
        return;
      }
      if (matchStage === "walkout" && elapsed >= WALKOUT_TOTAL_DURATION) {
        setMatchStage("live");
        showToast("Kick-off! Live match underway.");
        return;
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [tab, matchStage, matchdayBase.start]);

  const confirmTravel = () => {
    if (!pendingTravel) return;
    const { place, minutes } = pendingTravel;
    setPendingTravel(null);
    setLocState((prev) => applyLocationPreviewAction(prev, { kind: "go", place }));
    showToast(`Arrived at ${PLACE_TITLE[place].toLowerCase()} (${minutes} min travel).`);
  };

  return (
    <div className="ft12-shell">
      {/* Compact Header & Tab Bar */}
      <header className="ft12-header">
        <div className="ft12-header-left">
          <div className="ft12-eyebrow">FT12 Shipped UI · Live Production Components</div>
          <h1 className="ft12-title">Interactive Verification Deck</h1>
        </div>
        <div className="ft12-header-right">
          <button
            type="button"
            className="secondary small"
            onClick={() => setPendingTravel({ place: "office", minutes: 20 })}
          >
            Test Travel Confirmation
          </button>
        </div>
      </header>

      <nav className="ft12-tabs" role="tablist" aria-label="FT12 screens">
        {(
          [
            ["routine", "1 · Routine Matrix"],
            ["meetings", "2 · Meetings (65/35)"],
            ["here", "3 · Location & Here With You"],
            ["depth", "4 · Squad Depth Chart"],
            ["tables", "5 · Happiness & Table Sort"],
            ["matchday", "6 · Matchday & Touchline V4"],
          ] as [PreviewTab, string][]
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className={`ft12-tab ${tab === id ? "is-active" : ""}`}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </nav>

      {/* 1. Production RoutineSetup */}
      {tab === "routine" && (
        <RoutineSetup
          view={routineAgendaView}
          onSet={handleSetRoutine}
          onPreset={handleRoutinePreset}
          onDayStart={(ds) => {
            setDayStart(ds);
            showToast(
              ds.mode === "first_event"
                ? "Day start set to first meaningful event (auto)."
                : `Day start set to ${clockOf(ds.minute)} at ${PLACE_TITLE[ds.place]}.`,
            );
          }}
        />
      )}

      {/* 2. Production MeetingsBoard (65/35 Master-Detail) */}
      {tab === "meetings" && (
        <MeetingsBoard
          todayDate="2026-07-03"
          upcoming={upcomingMeetings}
          recent={recentMeetings}
          onHold={(e) => showToast(`Opening "${e.title}" now.`)}
          onHandOver={(e) => {
            setUpcomingMeetings((prev) => prev.filter((x) => x.id !== e.id));
            showToast(`Handed "${e.title}" over to your staff.`);
          }}
          onCancel={(e) => {
            setUpcomingMeetings((prev) => prev.filter((x) => x.id !== e.id));
            showToast(`Called off "${e.title}".`);
          }}
          onAuto={(e, auto) =>
            setUpcomingMeetings((prev) => prev.map((x) => (x.id === e.id ? { ...x, auto } : x)))
          }
        />
      )}

      {/* 3. Production LocationPanel (Spotlight + 3-Col Cards + Collapsible Depts) */}
      {tab === "here" && (
        <LocationPanel
          refresh={0}
          onChange={() => {}}
          onPlayer={() => {}}
          previewView={locState.view}
          previewCandidates={locState.candidates}
          previewNotice={locState.notice}
          onPreviewAction={handleLocationAction}
          onDismissPreviewNotice={() => setLocState((prev) => ({ ...prev, notice: null }))}
        />
      )}

      {/* 4. Production SquadDepthPanel */}
      {tab === "depth" && (
        <SquadDepthPanel
          rows={PREVIEW_SQUAD_ROWS}
          today="2026-07-03"
          refresh={0}
          previewTactic={PREVIEW_TACTIC_VIEW}
        />
      )}

      {/* 5. Production DynamicsPanel (Fixed Happiness Table + Global Click-to-Sort) */}
      {tab === "tables" && (
        <DynamicsPanel
          refresh={0}
          onChange={() => {}}
          initialData={SAMPLE_DYNAMICS_VIEW}
          initialSection="happiness"
        />
      )}

      {/* 6. Production V4 Pre-Match Opening Sequence + Widened V4 TouchlineDialog */}
      {tab === "matchday" && cinemaFullscreen && (
        <div
          className={`live ${matchPreMatch ? "prematch-cinema" : "kickoff-reveal"}`}
          data-match-stage={matchStage}
          style={{ position: "fixed", inset: 0, zIndex: 90, background: "var(--bg, #070b14)" }}
        >
          {!matchPreMatch && (
            <header className="live-top">
              <div className="live-top-left">
                {onExitCinema && (
                  <button type="button" className="secondary small layout-btn" onClick={onExitCinema}>
                    ← Portal
                  </button>
                )}
                <button type="button" className="secondary small layout-btn" onClick={() => setMatchStage("team_news")}>
                  Replay Pre-Match
                </button>
              </div>
              <div className="team home">
                <span className="kit-dot" style={{ background: matchdayBase.start.home.kit_primary, borderColor: matchdayBase.start.home.kit_secondary }} />
                {matchdayBase.start.home.name}
              </div>
              <div className="score-box">
                <span className="score-big">0 – 0</span>
                <span className="clock">00:01</span>
                <span className="score-xg">xG 0.00 – 0.00</span>
              </div>
              <div className="team">
                {matchdayBase.start.away.name}
                <span className="kit-dot" style={{ background: matchdayBase.start.away.kit_primary, borderColor: matchdayBase.start.away.kit_secondary }} />
              </div>
              <div className="live-top-actions">
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => setMatchMuted((m) => !m)}
                  aria-label={matchMuted ? "Unmute match audio" : "Mute match audio"}
                >
                  {matchMuted ? "🔇" : "🔊"}
                </button>
                <button type="button" className="secondary small" onClick={() => setTouchlineTab("tactics")}>
                  Tactics &amp; Subs
                </button>
              </div>
            </header>
          )}

          <div className="live-body">
            {!matchPreMatch && (
              <div className="live-col">
                <div className="live-panel">
                  <h3>Live Commentary</h3>
                  <p className="muted small">0&apos; Kick-off! {matchdayBase.start.home.name} get us underway at {matchdayBase.start.stadium}.</p>
                </div>
              </div>
            )}

            <div className="live-centre">
              <div ref={previewWrapRef} className="canvas-wrap">
                {matchStage === "team_news" || matchStage === "dressing_room" ? (
                  <PreMatchDressingRoom
                    stage={matchStage}
                    start={matchdayBase.start}
                    snapshot={matchSnap}
                    homeFormation={matchSnap.formation[0]}
                    awayFormation={matchSnap.formation[1]}
                    name={matchName}
                    talks={matchTalks}
                    onTalk={setMatchTalks}
                    onSnapshot={setMatchSnap}
                    onSelectStage={setMatchStage}
                    onOpenTactics={() => setTouchlineTab("tactics")}
                    onProceedToPreview={() => setMatchStage("broadcast_lineups")}
                    onSkipToKickOff={() => setMatchStage("live")}
                    crowdMuted={matchMuted}
                    onToggleCrowdMute={() => setMatchMuted((m) => !m)}
                  />
                ) : matchStage === "broadcast_lineups" || matchStage === "walkout" ? (
                  <>
                    <canvas ref={previewCanvasRef} aria-label="2D Pre-match walkout preview" />
                    <PreMatchBroadcastOverlay
                      stage={matchStage}
                      start={matchdayBase.start}
                      details={null}
                      elapsedSec={matchElapsed}
                      onStartWalkout={() => setMatchStage("walkout")}
                      onSkipToKickOff={() => setMatchStage("live")}
                      crowdMuted={matchMuted}
                      onToggleCrowdMute={() => setMatchMuted((m) => !m)}
                    />
                  </>
                ) : (
                  <div className="pmd-stage" style={{ justifyContent: "center" }}>
                    <div style={{ textAlign: "center", display: "grid", gap: 10 }}>
                      <strong>00:01 — Kick-Off! Live Match Menus Revealed</strong>
                      <span className="muted small">Top scoreboard, left/right sidebars, and bottom touchline controls appeared at kick-off.</span>
                      <div style={{ display: "flex", gap: 8, justifyContent: "center" }}>
                        <button type="button" className="v4-cta-gloss small" onClick={() => setMatchStage("team_news")}>
                          Replay Full-Screen Pre-Match
                        </button>
                        {onExitCinema && (
                          <button type="button" className="secondary small" onClick={onExitCinema}>
                            Back to Portal
                          </button>
                        )}
                      </div>
                    </div>
                  </div>
                )}
              </div>

              {!matchPreMatch && (
                <div className="controls">
                  <button type="button">Pause</button>
                  <button type="button" className="secondary small active">1×</button>
                  <button type="button" className="secondary small">2×</button>
                  <button type="button" className="secondary small">4×</button>
                  <button type="button" className="secondary small" onClick={() => setTouchlineTab("tactics")}>
                    Tactics &amp; Subs
                  </button>
                  <span className="spacer" />
                  <span className="muted small">Live match controls active</span>
                </div>
              )}
            </div>

            {!matchPreMatch && (
              <div className="live-col live-right">
                <div className="live-panel live-team">
                  <h3>Your team</h3>
                  <table className="ratings">
                    <tbody>
                      {matchdayBase.start.home.starters.slice(0, 6).map((p) => (
                        <tr key={p.id}>
                          <td><span className={`pos pos-${p.natural_position}`}>{p.natural_position}</span></td>
                          <td className="num muted">{p.number}</td>
                          <td>{p.name}</td>
                          <td className="num strong">6.5</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {tab === "matchday" && !cinemaFullscreen && (
        <div style={{ display: "grid", gap: 12 }}>
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 10 }}>
            <div className="muted small">
              Stage: <strong>{matchStage}</strong> ·{" "}
              {matchPreMatch ? "Pre-match opening sequence (engine paused)" : "Live match underway."}
            </div>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <button type="button" className="secondary small" onClick={() => setMatchStage("team_news")}>
                1. Team News
              </button>
              <button type="button" className="secondary small" onClick={() => setMatchStage("dressing_room")}>
                2. Dressing Room
              </button>
              <button type="button" className="secondary small" onClick={() => setMatchStage("broadcast_lineups")}>
                3. Broadcast Lineups
              </button>
              <button type="button" className="secondary small" onClick={() => setMatchStage("walkout")}>
                4. 2D Walkout &amp; Huddle
              </button>
              <button type="button" className="small" onClick={() => setTouchlineTab("tactics")}>
                Open Touchline (V4 Tactics &amp; Subs)
              </button>
            </div>
          </div>

          {matchStage === "team_news" || matchStage === "dressing_room" ? (
            <PreMatchDressingRoom
              stage={matchStage}
              start={matchdayBase.start}
              snapshot={matchSnap}
              homeFormation={matchSnap.formation[0]}
              awayFormation={matchSnap.formation[1]}
              name={matchName}
              talks={matchTalks}
              onTalk={setMatchTalks}
              onSnapshot={setMatchSnap}
              onSelectStage={setMatchStage}
              onOpenTactics={() => setTouchlineTab("tactics")}
              onProceedToPreview={() => setMatchStage("broadcast_lineups")}
              onSkipToKickOff={() => {
                setMatchStage("live");
                showToast("Skipped straight to kick-off — match engine starts from 0:00.");
              }}
              crowdMuted={matchMuted}
              onToggleCrowdMute={() => setMatchMuted((m) => !m)}
            />
          ) : matchStage === "broadcast_lineups" || matchStage === "walkout" ? (
            <div
              ref={previewWrapRef}
              className="canvas-wrap"
              style={{ position: "relative", width: "100%", height: 560, borderRadius: 12, overflow: "hidden" }}
            >
              <canvas ref={previewCanvasRef} aria-label="2D Pre-match walkout preview" />
              <PreMatchBroadcastOverlay
                stage={matchStage}
                start={matchdayBase.start}
                details={null}
                elapsedSec={matchElapsed}
                onStartWalkout={() => setMatchStage("walkout")}
                onSkipToKickOff={() => {
                  setMatchStage("live");
                  showToast("Kick-off! Live match underway.");
                }}
                crowdMuted={matchMuted}
                onToggleCrowdMute={() => setMatchMuted((m) => !m)}
              />
            </div>
          ) : (
            <div className="pmd-stage" style={{ minHeight: 220, justifyContent: "center" }}>
              <div style={{ textAlign: "center", display: "grid", gap: 10 }}>
                <strong>00:00 — Kick-Off! Live Match Underway</strong>
                <span className="muted small">Reset to step 1 to replay the V4 pre-match opening sequence.</span>
                <div>
                  <button type="button" className="v4-cta-gloss small" onClick={() => setMatchStage("team_news")}>
                    Replay Opening Sequence
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {tab === "matchday" && touchlineTab && (
            <TouchlineDialog
              catalogue={matchdayBase.catalogue}
              snapshot={matchSnap}
              side={0}
              name={matchName}
              natural={matchNatural}
              bench={MATCHDAY_PREVIEW_HOME_BENCH}
              teamKit={{ primary: "#034694", secondary: "#ffffff" }}
              preMatch={matchPreMatch}
              initialTab={touchlineTab}
              notice={null}
              preselectOff={null}
              subsMade={matchSubsMade}
              talkPhase={matchPreMatch ? "pre_match" : null}
              atBreak={false}
              talks={matchTalks}
              onTalk={setMatchTalks}
              onSnapshot={setMatchSnap}
              onClose={() => setTouchlineTab(null)}
              onCommand={async (cmd) => {
                const res = applyMatchdayPreviewCommand(matchSnap, cmd, MATCHDAY_PREVIEW_HOME_BENCH);
                setMatchSnap(res.snapshot);
                if (cmd.type === "substitutions") {
                  setMatchSubsMade((prev) => [
                    ...prev,
                    ...cmd.pairs.map(([off, on]) => ({ off, on, minute: matchPreMatch ? "Pre" : "58'" })),
                  ]);
                }
                return res.line;
              }}
        />
      )}

      {/* Travel Confirmation Modal */}
      {pendingTravel && (
        <Modal
          title={`Go to the ${PLACE_TITLE[pendingTravel.place].toLowerCase()}?`}
          onClose={() => setPendingTravel(null)}
          footer={
            <>
              <button type="button" className="secondary" onClick={() => setPendingTravel(null)}>
                Stay here
              </button>
              <button type="button" onClick={confirmTravel}>
                Go anyway
              </button>
            </>
          }
        >
          <p className="muted" style={{ margin: 0 }}>
            {travelDetail(locState.view.now.minute, pendingTravel.minutes)}
          </p>
        </Modal>
      )}

      {/* Arrival / Action Toast lifted clear of bottom-right Phone FAB */}
      {toast && (
        <div className="step-note" role="status">
          <span className="small">{toast}</span>
          <button type="button" className="link small" onClick={() => setToast(null)}>
            Dismiss
          </button>
        </div>
      )}
    </div>
  );
}
