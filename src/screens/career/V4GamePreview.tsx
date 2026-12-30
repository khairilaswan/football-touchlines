import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type {
  CareerHeader,
  CompetitionDetail,
  DailyBlocks,
  DayEvent,
  FinanceView,
  FixtureRow,
  LeagueStats,
  MatchDetails,
  MatchForecast,
  PlayerProfile,
  Session,
  SessionInfo,
  SquadRow,
  TableView,
  TeamIntensity,
  TrainingChange,
  TrainingRules,
  TrainingView,
} from "../../types";
import type { AgendaView, DayCell, DayStart, EntryView, Kind, PersonHere, Place, Preset, Routine, Slot, VipArrival } from "../../agenda/types";
import type { ClubPage } from "../../recruitment/types";
import type { EmailInlineAction, InboxChange, InboxItem, InboxView } from "../../inbox/types";
import InboxPanel from "../../inbox/InboxPanel";
import {
  applyPreviewInboxChange,
  applyPreviewInlineAction,
  createPreviewInboxView,
} from "../../inbox/previewData";
import type { NewsFeed } from "../../officeTypes";
import { CareerModuleProvider, type CareerModuleContextValue } from "../../layout/context";
import { ClubLink, GameNavProvider, PlayerLink } from "../../ui/GameNav";
import ChatFace from "../../ui/ChatFace";
import { resolveTurnSpeakerName } from "../../talk/chatHelpers";
import { buildVipPhoneMessage, dismissVipArrival, formatVipAlertCopy } from "../../agenda/vipAlerts";
import { stepNoteAutoDismissMs } from "../../agenda/stepNoteLifecycle";
import "../../talk/room.css";
import Modal from "../../ui/Modal";
import Tabs from "../../ui/Tabs";
import OptionsDialog from "../../ui/OptionsDialog";
import { V4_COLORS, V4_LAYOUTS, usePrefs } from "../../ui/prefs";
import {
  V4ClubBroadcastHeader,
  V4CompetitionBroadcastHeader,
  V4PlayerBroadcastHeader,
} from "../../ui/V4EntityHeaders";
import Crest from "../../components/Crest";
import PortalV4, { type PortalV4PreviewBundle } from "./PortalV4";
import PreMatch from "./PreMatch";
import { MatchDetailsContent } from "./MatchDetails";
import OverviewPitch from "./overviews/OverviewPitch";
import "./overviews/overview.css";
import HeadersPreview from "../../themelab/HeadersPreview";
import RoutineSetup from "../../agenda/RoutineSetup";
import HybridPlanner from "../../agenda/HybridPlanner";
import LocationPanel from "../../agenda/LocationPanel";
import LocationBar from "../../agenda/LocationBar";
import ContinueSplitButton from "../../agenda/ContinueSplitButton";
import {
  type ContinueMode,
  type ContinuePrefs,
  loadContinuePrefs,
  saveContinuePrefs,
} from "../../agenda/continueLogic";
import {
  applyLocationPreviewAction,
  applyPreviewContinue,
  createInitialLocationPreviewState,
  setPreviewRestDay,
} from "../../themelab/locationPreviewData";
import { squadHoursFromDayPlan } from "../../agenda/plannerHelpers";
import TrainingPanel from "./TrainingPanel";
import TacticsV4Screen from "./tactics/TacticsV4Screen";
import BottomRightStack from "../../ui/BottomRightStack";
import { useDraggablePhone } from "../../phone/useDraggablePhone";
import "../../phone/phone.css";
import {
  EMPTY_TACTICS_HISTORY,
  peekRedoLabel,
  peekUndoLabel,
  popTacticsRedo,
  popTacticsUndo,
  pushTacticsHistory,
  type TacticsHistoryState,
} from "./tactics/tacticsHistory";
import {
  V4_PREVIEW_CATALOGUE,
  V4_PREVIEW_KIT,
  V4_PREVIEW_SQUAD,
  applyPreviewTacticCommit,
  createInitialV4TacticsPreviewState,
} from "./tactics/v4TacticsPreviewFixture";
import {
  DEFAULT_DAILY_BLOCKS,
  DEFAULT_TRAINING_RULES,
  HOURLY_LOAD_MAP,
  HOURLY_PRESETS,
  HOUR_STARTS,
  PLACE_SHORT_LABEL,
  SESSION_LOAD_MAP,
  applyPresetToCards,
  buildManagerRoutineCards,
  computeMicrocycleDays,
  computePresenceSummary,
  daysBetweenIso,
  mondayFirstWeekday,
  mondayOfIso,
  patchRoutineCard,
  pickVacantMeetingMinute,
  planAssistantWeek,
  resolvePreviewDayStart,
  syncSummaryDay,
} from "../../agenda/routineHelpers";
import PlayerDayScheduleCard from "../../agenda/PlayerDayScheduleCard";
import {
  buildNpcDaySchedule,
  detectNpcTrainingClashes,
  formatClockMin,
  resolveNpcClash,
  type NpcPersonalCommitment,
} from "../../agenda/npcScheduleHelpers";
import type { Tab } from "./CareerScreen";
import { backdropForTab } from "./v4BroadcastHelpers";
import { TOPBAR_SAFETY_GAP, computeVisiblePillarCount, estimatePillarWidth } from "./v3TopBarLayout";
import JobSecurityView from "../../pages/JobSecurityView";
import DynamicsPanel from "../../dynamics/DynamicsPanel";
import YouthCompsView from "../../pages/YouthCompsView";
import YouthNavPreviewDemo from "./YouthNavPreviewDemo";
import Ft12PreviewDemo from "./Ft12PreviewDemo";
import { SAMPLE_DYNAMICS_VIEW, SAMPLE_JOB_SECURITY_VIEW, SAMPLE_YOUTH_COMPS_HUB } from "./ft10PreviewData";

const PREVIEW_SESSIONS: SessionInfo[] = [
  { session: "rest", name: "Rest", description: "No training. Players recover at the normal rate.", load: HOURLY_LOAD_MAP.rest, units: [] },
  { session: "free_easy", name: "Free & easy", description: "Midday break for lunch, hydration, physio checks and 1-on-1 chats.", load: HOURLY_LOAD_MAP.free_easy, units: [] },
  { session: "recovery", name: "Recovery", description: "Pool, stretching and massage. Restores condition faster than rest.", load: HOURLY_LOAD_MAP.recovery, units: [] },
  { session: "endurance", name: "Endurance", description: "Long runs and intervals.", load: HOURLY_LOAD_MAP.endurance, units: [] },
  { session: "power", name: "Power", description: "Gym and contact work.", load: HOURLY_LOAD_MAP.power, units: [] },
  { session: "speed", name: "Speed", description: "Sprints and agility ladders.", load: HOURLY_LOAD_MAP.speed, units: [] },
  { session: "ball_mastery", name: "Ball mastery", description: "Touch, passing and close control.", load: HOURLY_LOAD_MAP.ball_mastery, units: [] },
  { session: "finishing", name: "Finishing", description: "Shooting, heading and shot-stopping.", load: HOURLY_LOAD_MAP.finishing, units: [] },
  { session: "defending", name: "Defending", description: "Tackling, marking and positioning.", load: HOURLY_LOAD_MAP.defending, units: [] },
  { session: "attacking_play", name: "Attacking play", description: "Movement, crossing and final passes.", load: HOURLY_LOAD_MAP.attacking_play, units: [] },
  { session: "shape", name: "Team shape", description: "Walk-throughs of the team's formation.", load: HOURLY_LOAD_MAP.shape, units: [] },
  { session: "attacking_shape", name: "Attacking shape", description: "Movement and patterns in possession.", load: HOURLY_LOAD_MAP.attacking_shape, units: [] },
  { session: "defensive_shape", name: "Defensive shape", description: "Holding compact lines without the ball.", load: HOURLY_LOAD_MAP.defensive_shape, units: [] },
  { session: "pressing_drills", name: "Pressing drills", description: "Pressing triggers and coordinated traps.", load: HOURLY_LOAD_MAP.pressing_drills, units: [] },
  { session: "build_up_play", name: "Build-up play", description: "Playing cleanly out from the back.", load: HOURLY_LOAD_MAP.build_up_play, units: [] },
  { session: "transitions", name: "Transitions", description: "Counter-pressing and quick breaks on turnovers.", load: HOURLY_LOAD_MAP.transitions, units: [] },
  { session: "game_reading", name: "Game reading", description: "Video and scenario work.", load: HOURLY_LOAD_MAP.game_reading, units: [] },
  { session: "set_pieces", name: "Set pieces", description: "Corners and free kicks.", load: HOURLY_LOAD_MAP.set_pieces, units: [] },
  { session: "match_practice", name: "Practice match", description: "Eleven against eleven.", load: HOURLY_LOAD_MAP.match_practice, units: [] },
  { session: "opponent_review", name: "Opponent review", description: "Study of the next opponent.", load: HOURLY_LOAD_MAP.opponent_review, units: [] },
  { session: "team_bonding", name: "Team bonding", description: "Light social session.", load: HOURLY_LOAD_MAP.team_bonding, units: [] },
  { session: "post_match_review", name: "Post-match review", description: "Video debrief of the previous match (+1MD).", load: HOURLY_LOAD_MAP.post_match_review, units: [] },
  { session: "game_plan_meeting", name: "Game-plan meeting", description: "Opponent scouting and tactical game plan (-2/-1MD).", load: HOURLY_LOAD_MAP.game_plan_meeting, units: [] },
  { session: "squad_meeting", name: "Squad meeting", description: "Dressing-room check-in to rally morale and standards.", load: HOURLY_LOAD_MAP.squad_meeting, units: [] },
  { session: "staff_briefing", name: "Staff briefing", description: "Coaches, physios and analysts align workload and availability.", load: HOURLY_LOAD_MAP.staff_briefing, units: [] },
];

const PREVIEW_SCHEDULE_PRESETS: Record<string, Session[][]> = {
  standard: [
    ["endurance", "ball_mastery", "rest"],
    ["shape", "finishing", "rest"],
    ["speed", "defending", "team_bonding"],
    ["attacking_play", "match_practice", "rest"],
    ["game_reading", "set_pieces", "rest"],
    ["opponent_review", "shape", "rest"],
    ["recovery", "rest", "rest"],
  ],
  congested: [
    ["recovery", "game_reading", "rest"],
    ["shape", "set_pieces", "rest"],
    ["opponent_review", "recovery", "rest"],
    ["recovery", "ball_mastery", "rest"],
    ["shape", "game_reading", "rest"],
    ["opponent_review", "set_pieces", "rest"],
    ["recovery", "rest", "rest"],
  ],
  tactical: [
    ["shape", "game_reading", "rest"],
    ["defending", "shape", "rest"],
    ["endurance", "match_practice", "rest"],
    ["attacking_play", "set_pieces", "rest"],
    ["shape", "game_reading", "team_bonding"],
    ["opponent_review", "set_pieces", "rest"],
    ["recovery", "rest", "rest"],
  ],
};

const PREVIEW_START_DATE = "2026-03-14";
const PREVIEW_SEASON_END = "2026-05-31";
const PREVIEW_SEASON_DAYS = daysBetweenIso(PREVIEW_START_DATE, PREVIEW_SEASON_END) + 1;

const PREVIEW_MATCH_META: Record<string, { opponent: string; away?: boolean; kickoff?: number; neutralVenue?: string | null }> = {
  "2026-03-15": { opponent: "MRY", away: false, kickoff: 16 * 60 + 30 },
  "2026-03-21": { opponent: "AVL", away: true, kickoff: 15 * 60 },
  "2026-03-24": { opponent: "BAR", away: false, kickoff: 20 * 60 },
  "2026-03-29": { opponent: "ARS", away: true, kickoff: 16 * 60 + 30 },
  "2026-04-05": { opponent: "NEW", away: false, kickoff: 15 * 60 },
  "2026-04-11": { opponent: "EMC", away: true, kickoff: 12 * 60 + 30 },
  "2026-04-19": { opponent: "WLB", away: false, kickoff: 16 * 60, neutralVenue: "Wembley" },
  "2026-04-26": { opponent: "TOT", away: false, kickoff: 16 * 60 + 30 },
  "2026-05-03": { opponent: "BHA", away: true, kickoff: 14 * 60 },
  "2026-05-10": { opponent: "WOL", away: false, kickoff: 15 * 60 },
  "2026-05-17": { opponent: "EVE", away: true, kickoff: 15 * 60 },
  "2026-05-24": { opponent: "CHE", away: false, kickoff: 16 * 60 },
};

const PREVIEW_MATCHES: Record<string, string> = Object.fromEntries(
  Object.entries(PREVIEW_MATCH_META).map(([date, meta]) => [date, meta.opponent]),
);

const SAMPLE_FIXTURE: FixtureRow = {
  id: 901,
  date: "2026-03-15",
  competition_id: 1,
  competition: "Premier Division",
  kind: "league",
  round_name: "Matchweek 29",
  round: 29,
  home_id: 1,
  home: "North London FC",
  home_kit: { primary: "#dc2626", secondary: "#ffffff", pattern: "plain", crest: 1, code: "NLD" },
  away_id: 2,
  away: "Merseyside Reds",
  away_kit: { primary: "#b91c1c", secondary: "#facc15", pattern: "plain", crest: 2, code: "MRY" },
  neutral: false,
  venue: "Ashburton Park",
  home_goals: null,
  away_goals: null,
  penalties: null,
  extra_time: false,
  attendance: 60240,
  leg: 0,
  aggregate: null,
  kickoff: "16:30",
  kickoff_set: true,
};

const SAMPLE_PREMATCH_FORECAST: MatchForecast = {
  confidence: 100,
  days_ahead: 0,
  referee_named: true,
  conditions: {
    weather: "clear",
    weather_label: "Clear",
    temperature: 26,
    pitch: 84,
    pitch_label: "Very good",
    referee: 12,
    referee_name: "Reece Sharples",
    referee_strictness: 78,
    referee_type: "Card-happy disciplinarian",
    referee_style: { whistle: 82, advantage: 44, consistency: 74, accuracy: 76, home_bias: 50 },
    advice: ["A strict referee; tell your players to stay on their feet, especially anyone on a yellow."],
  },
};

const SAMPLE_HEADER: CareerHeader = {
  date: "2026-03-15",
  weekday: 6,
  season: 2025,
  club_id: 1,
  club: "North London FC",
  short_name: "NLD",
  kit: SAMPLE_FIXTURE.home_kit,
  seat: { manager: true, owner: false, player: false, agent: false, international: false } as unknown as CareerHeader["seat"],
  competition_id: 1,
  competition: "Premier Division",
  position: 1,
  played: 28,
  points: 68,
  expected_position: 2,
  board_confidence: 88,
  balance: 112_000_000,
  unread: 3,
  next_fixture: SAMPLE_FIXTURE,
  match_today: true,
  sacked: false,
  window_open: true,
  bids_waiting: 2,
  editor_used: false,
  press_due: false,
  seat_title: "First Team Manager",
  person_name: "Alex Mercer",
  decisions: 2,
  news_unread: 2,
  sponsor_offers: 0,
  duty_proposals: 0,
  inbox_decisions: 2,
  board_alerts: 0,
  facility_alerts: 0,
  pages: [],
  out_of_work: false,
};

const SAMPLE_TABLE: TableView = {
  competition_id: 1,
  name: "Premier Division",
  rows: [
    { position: 1, club_id: 1, club: "North London FC", played: 28, won: 21, drawn: 5, lost: 2, goals_for: 64, goals_against: 23, goal_difference: 41, points: 68, form: "WWDWW", zone: "champions" },
    { position: 2, club_id: 2, club: "Merseyside Reds", played: 28, won: 20, drawn: 6, lost: 2, goals_for: 59, goals_against: 23, goal_difference: 36, points: 66, form: "WDWWW", zone: "champions" },
    { position: 3, club_id: 3, club: "East Manchester", played: 28, won: 19, drawn: 5, lost: 4, goals_for: 61, goals_against: 27, goal_difference: 34, points: 62, form: "WLWWD", zone: "champions" },
    { position: 4, club_id: 4, club: "West London Blues", played: 28, won: 16, drawn: 6, lost: 6, goals_for: 49, goals_against: 31, goal_difference: 18, points: 54, form: "WWLWD", zone: "champions" },
    { position: 5, club_id: 5, club: "Tyneside United", played: 28, won: 15, drawn: 6, lost: 7, goals_for: 47, goals_against: 33, goal_difference: 14, points: 51, form: "DWWDL", zone: "playoff" },
    { position: 6, club_id: 6, club: "Midlands Villa", played: 28, won: 14, drawn: 7, lost: 7, goals_for: 45, goals_against: 34, goal_difference: 11, points: 49, form: "WDDWL", zone: "" },
  ],
};

const SAMPLE_CLUB_PAGE = {
  club: {
    id: 1,
    name: "North London FC",
    short_name: "NLD",
    code: "NLD",
    nickname: "The Gunners",
    town: "London",
    region: "London",
    nation: "ENG",
    founded: 1886,
    tier: 1,
    reputation: 92,
    fan_base: 148000,
    colours: ["Red", "White"],
    home_kit: { primary: "#dc2626", secondary: "#ffffff", pattern: "plain" },
    away_kit: { primary: "#0f172a", secondary: "#d4ff00", pattern: "stripes" },
    finances: { balance: 112_000_000, wage_budget_weekly: 4_200_000, transfer_budget: 84_500_000 },
    stadium_id: 1,
    rival_ids: [2, 4],
  },
  own: true,
  kit: { primary: "#dc2626", secondary: "#ffffff", pattern: "plain", crest: 1, code: "NLD" },
  away_kit: { primary: "#0f172a", secondary: "#d4ff00", pattern: "stripes", crest: 1, code: "NLD" },
  competition_id: 1,
  competition: "Premier Division",
  reputation_word: "Worldwide",
  standing: {
    competition_id: 1,
    competition: "Premier Division",
    position: 1,
    of: 20,
    played: 28,
    points: 68,
    goal_difference: 41,
    form: "WWDWW",
  },
  expected_position: 2,
  manager: [10, "Alex Mercer"],
  stadium: {
    name: "Ashburton Park",
    capacity: 60704,
    pitch_length_m: 105,
    pitch_width_m: 68,
    surface: "grass",
    covered_pct: 100,
    opened: 2006,
    town: "London",
  },
  owner: null,
  location: {
    town: "London",
    region: "London",
    country: "England",
    population_k: 9000,
    half: "South",
    neighbours: [],
  },
  rivals: [],
  finances: { balance: 112_000_000, wage_budget_weekly: 4_200_000, transfer_budget: 84_500_000 },
  finance_word: "Rich",
  wage_bill_weekly: 2_280_000,
  squad_value: 890_000_000,
  average_age: 25.4,
  squad: [
    { id: 101, name: "M. Lindholm", position: "CM", age: 26, apps: 28, goals: 8, assists: 14, ability: 90, value: 98_000_000 },
    { id: 102, name: "B. Vance", position: "RW", age: 24, apps: 27, goals: 16, assists: 11, ability: 92, value: 128_000_000 },
    { id: 103, name: "W. Salibane", position: "CB", age: 24, apps: 27, goals: 2, assists: 1, ability: 90, value: 94_000_000 },
    { id: 104, name: "D. Rayera", position: "GK", age: 29, apps: 28, goals: 0, assists: 0, ability: 87, value: 42_000_000 },
  ],
  youth: [],
  loaned_out: [],
  staff: [],
  fixtures: [],
  history: [],
  honours: [],
  moves: [],
  biggest_win: null,
  worst_defeat: null,
  can_scout: false,
  scouted_by: null,
} as unknown as ClubPage;

const SAMPLE_COMP_DETAIL: CompetitionDetail = {
  title: "Premier Division",
  subtitle: "Playable · Top Flight England",
  kind: "league",
  nation: "ENG",
  nation_name: "England",
  intl_key: null,
  competition_id: 1,
  rules: [
    ["Reputation", "195"],
    ["Format", "20 clubs · Home & Away (38 matches)"],
    ["Champions Cup", "Top 4 qualify directly"],
  ],
  table: SAMPLE_TABLE,
  cup: null,
  fixtures: [],
  intl_groups: [],
  intl_fixtures: [],
  top_scorers: [],
  top_assists: [],
  top_rated: [],
  past_winners: [{ season: 2025, winner: "East Manchester", club_id: 3, nation_code: null }],
};

const SAMPLE_LEAGUE_STATS: LeagueStats = {
  competition_id: 1,
  name: "Premier Division",
  players: [
    { player_id: 104, name: "D. Rayera", club_id: 1, club: "North London FC", position: "GK", age: 29, apps: 28, starts: 28, minutes: 2520, goals: 0, assists: 0, average_rating: 7.42, yellow: 1, red: 0, clean_sheets: 15, best: 2 },
    { player_id: 103, name: "W. Salibane", club_id: 1, club: "North London FC", position: "CB", age: 24, apps: 27, starts: 27, minutes: 2430, goals: 2, assists: 1, average_rating: 7.64, yellow: 3, red: 0, clean_sheets: 14, best: 4 },
    { player_id: 101, name: "M. Lindholm", club_id: 1, club: "North London FC", position: "CM", age: 26, apps: 26, starts: 26, minutes: 2290, goals: 8, assists: 14, average_rating: 7.75, yellow: 2, red: 0, clean_sheets: 0, best: 6 },
    { player_id: 209, name: "K. Moreau", club_id: 2, club: "Merseyside Reds", position: "ST", age: 27, apps: 28, starts: 27, minutes: 2410, goals: 24, assists: 6, average_rating: 7.68, yellow: 1, red: 0, clean_sheets: 0, best: 7 },
  ],
  teams: [],
  home: [],
  away: [],
  form: [],
};

const SAMPLE_PLAYER_PROFILE = {
  detail: {
    player: {
      id: 102,
      person: {
        first_name: "Bukayo",
        last_name: "Vance",
        birth_date: "2001-09-05",
        nationality: "ENG",
      },
      position: "RW",
      other_positions: ["LW", "AM"],
      foot: "left",
      left_foot: 96,
      right_foot: 72,
      ability: 92,
      attributes: {},
      hidden: {},
      appearance: {
        height_cm: 178,
        weight_kg: 72,
        build: "athletic",
        skin_tone: 5,
        hair_style: "Short Fade",
        hair_colour: "Black",
        face_seed: 102,
      },
      contract: {
        wage_weekly: 295_000,
        expires: "2029-06-30",
        squad_number: 7,
      },
      value: 128_000_000,
      reputation: { home: 96, current: 94, world: 91 },
    },
    age: 24,
    club: [1, "North London FC"],
    agent: "E. Walters",
    attribute_names: [],
    kit: ["#dc2626", "#ffffff"],
  },
  own: true,
  condition: 0.96,
  injury_days: 0,
  suspended: 0,
  season: [
    { competition_id: 1, competition: "Premier Division", apps: 27, starts: 26, minutes: 2310, goals: 16, assists: 11, average_rating: 7.72, yellow: 3, red: 0, clean_sheets: 0, best: 6 },
    { competition_id: 2, competition: "Champions Cup", apps: 8, starts: 8, minutes: 690, goals: 5, assists: 4, average_rating: 7.81, yellow: 1, red: 0, clean_sheets: 0, best: 2 },
  ],
  history: [],
  positions: [],
  roles: [],
  strengths: ["Dribbling", "Cutting inside", "Crossing"],
  weaknesses: ["Aerial duels"],
  personality: ["Model Professional"],
  potential_hint: "World-class",
  listed: false,
  loan_listed: false,
  knowledge: 100,
  attribute_ranges: null,
  ability_range: null,
  potential_range: null,
  traits: [],
  hidden_known: true,
} as unknown as PlayerProfile;

const SAMPLE_PREVIEW_BUNDLE: PortalV4PreviewBundle = {
  inboxView: {
    unread: 3,
    decisions: 2,
    deadlines: 1,
    items: [
      {
        key: "m1",
        message_id: 1,
        kind: "decision",
        category: "staff",
        date: "2026-03-15",
        due: null,
        days_left: null,
        from: "A. Stuivenberg · Assistant Manager",
        subject: "Pre-match tactical brief: Merseyside high line",
        body: "Merseyside Reds push their full-backs 14 metres past halfway during build-up. Switching to direct early switches toward our right channel gave us 2.1 xG in training drills.",
        read: false,
        flagged: false,
        archived: false,
        urgent: true,
        screen: "tactics",
        action: "Open Tactics",
      } as unknown as InboxView["items"][number],
      {
        key: "event-2026-03-16-0",
        message_id: null,
        kind: "deadline",
        category: "squad",
        date: "2026-03-15",
        due: "2026-03-16",
        days_left: 1,
        from: "Diary",
        subject: "Team meeting",
        body: "Team meeting in the morning. Routine weekly meeting on your diary — open Schedule if you want to move or cancel it.",
        read: false,
        flagged: false,
        archived: false,
        urgent: true,
        screen: "schedule",
        action: "Open Schedule",
      } as unknown as InboxView["items"][number],
      {
        key: "m2",
        message_id: 2,
        kind: "decision",
        category: "scouting",
        date: "2026-03-14",
        due: null,
        days_left: null,
        from: "E. Gaspar · Sporting Director",
        subject: "Scout dossier: 19yo Lisbon deep playmaker",
        body: "Release clause sits at £38M until June 30. Two continental rivals have already opened preliminary talks with his camp.",
        read: false,
        flagged: false,
        archived: false,
        urgent: false,
        screen: "transfers",
        action: "Open Transfer Room",
      } as unknown as InboxView["items"][number],
      {
        key: "m3",
        message_id: 3,
        kind: "message",
        category: "board",
        date: "2026-03-13",
        due: null,
        days_left: null,
        from: "Board of Directors",
        subject: "Champions Cup quarter-final bonus approved",
        body: "Following the 3-1 aggregate victory, the board have unlocked an additional £12M for summer recruitment.",
        read: true,
        flagged: false,
        archived: false,
        urgent: false,
        screen: "club",
        action: "Club Finances",
      } as unknown as InboxView["items"][number],
    ],
  } as unknown as InboxView,
  newsFeed: {
    items: [
      { id: 1, date: "2026-03-15", source: "Touchline Broadcast", headline: "Title six-pointer under the floodlights at Ashburton Park", body: "First meets second in Matchweek 29 with just two points separating the top two.", ours: true, importance: 9 },
      { id: 2, date: "2026-03-14", source: "European Wire", headline: "Continental Quarter-Final draw sets blockbuster tie", body: "North London FC face a mouth-watering two-legged clash next month.", ours: true, importance: 8 },
    ],
  } as unknown as NewsFeed,
  fixtures: [
    { ...SAMPLE_FIXTURE, id: 898, date: "2026-03-01", round_name: "MW 27", away: "Tyneside United", home_goals: 3, away_goals: 1 },
    { ...SAMPLE_FIXTURE, id: 899, date: "2026-03-08", round_name: "MW 28", home_id: 4, home: "West London Blues", away_id: 1, away: "North London FC", home_goals: 1, away_goals: 2 },
    SAMPLE_FIXTURE,
    { ...SAMPLE_FIXTURE, id: 902, date: "2026-03-22", round_name: "MW 30", away: "Midlands Villa", kickoff: "14:00" },
  ],
  table: SAMPLE_TABLE,
  finances: {
    balance: 112_000_000,
    transfer_budget: 84_500_000,
    wage_budget_weekly: 4_200_000,
    player_wages_weekly: 2_120_000,
    staff_wages_weekly: 160_000,
  } as unknown as FinanceView,
  training: {
    plan_name: "Match Prep · High Press",
    formation: "4-3-3",
    cohesion: 0.84,
    familiarity: [["4-3-3", 0.91]],
    players: Array.from({ length: 23 }, (_, i) => ({
      sharpness: i % 2 === 0 ? 0.95 : 0.93,
      condition: 0.93,
      injury_days: 0,
      risk: "Low",
    })),
  } as unknown as TrainingView,
  oppReport: {
    name: "Merseyside Reds",
    formation: "4-2-3-1",
    style: "High Counter-Press",
    mentality: "Attacking",
    advice: ["Exploit space behind advanced full-backs on early diagonal switches."],
  } as unknown as PortalV4PreviewBundle["oppReport"],
};

/**
 * Interactive standalone preview of the REAL Theme V4 Career Shell (PortalV4 +
 * live V4 Entity Header modals + screen-aware full-bleed backdrop + PreMatch 3D modal + Options)
 * for web preview when Tauri desktop runtime is not active.
 */
export default function V4GamePreview({ onBackToThemeLab }: { onBackToThemeLab: () => void }) {
  const [prefs, savePrefs] = usePrefs();
  const initialV4Tab = typeof window !== "undefined" ? new URLSearchParams(window.location.search).get("v4-tab") : null;
  const [tab, setTab] = useState<Tab>(
    initialV4Tab === "tactics" ? "tactics" : initialV4Tab === "location" ? "location" : initialV4Tab === "inbox" ? "inbox" : "home",
  );
  const [previewMode, setPreviewMode] = useState<
    "ft12" | "u21nav" | "portal" | "inbox" | "location" | "tactics" | "diary" | "routines" | "training" | "headers" | "jobsecurity" | "dynamics" | "youthcomps"
  >(
    initialV4Tab === "portal" ||
      initialV4Tab === "inbox" ||
      initialV4Tab === "tactics" ||
      initialV4Tab === "location" ||
      initialV4Tab === "diary" ||
      initialV4Tab === "jobsecurity" ||
      initialV4Tab === "dynamics" ||
      initialV4Tab === "youthcomps" ||
      initialV4Tab === "u21nav"
      ? initialV4Tab
      : "ft12",
  );
  const [previewInbox, setPreviewInbox] = useState<InboxView>(() => createPreviewInboxView());
  const [previewInboxKey, setPreviewInboxKey] = useState<string | null>("m101");
  const handlePreviewInboxChange = useCallback((c: InboxChange) => {
    setPreviewInbox((prev) => applyPreviewInboxChange(prev, c));
  }, []);
  const handlePreviewInboxInlineAction = useCallback(
    (action: EmailInlineAction, item: InboxItem) => {
      let msg = "Decision recorded.";
      setPreviewInbox((prev) => {
        const res = applyPreviewInlineAction(prev, action, item);
        msg = res.message;
        return res.view;
      });
      setToast(msg);
      return msg;
    },
    [],
  );
  const livePreviewBundle = useMemo<PortalV4PreviewBundle>(
    () => ({ ...SAMPLE_PREVIEW_BUNDLE, inboxView: previewInbox }),
    [previewInbox],
  );
  const [jobSecurityData, setJobSecurityData] = useState(SAMPLE_JOB_SECURITY_VIEW);
  const [tacticsPreview, setTacticsPreview] = useState(() => createInitialV4TacticsPreviewState());
  const [tacticsHistory, setTacticsHistory] = useState<TacticsHistoryState>(EMPTY_TACTICS_HISTORY);
  const commitPreviewTactic = (next: Parameters<typeof applyPreviewTacticCommit>[1], label: string) => {
    setTacticsPreview((cur) => {
      setTacticsHistory((h) => pushTacticsHistory(h, cur.view.tactic, next, label));
      return applyPreviewTacticCommit(cur, next);
    });
  };
  const handlePreviewTacticsUndo = () => {
    const res = popTacticsUndo(tacticsHistory, tacticsPreview.view.tactic);
    if (!res) return;
    setTacticsHistory(res.state);
    setTacticsPreview((cur) => applyPreviewTacticCommit(cur, res.nextTactic));
  };
  const handlePreviewTacticsRedo = () => {
    const res = popTacticsRedo(tacticsHistory, tacticsPreview.view.tactic);
    if (!res) return;
    setTacticsHistory(res.state);
    setTacticsPreview((cur) => applyPreviewTacticCommit(cur, res.nextTactic));
  };
  const [tacticsSubTab, setTacticsSubTab] = useState<string>("overview");
  const [locationPreview, setLocationPreview] = useState(() => createInitialLocationPreviewState());
  const [previewVipToast, setPreviewVipToast] = useState<{ arrival: VipArrival; seq: number } | null>(null);
  const [previewChatPerson, setPreviewChatPerson] = useState<PersonHere | null>(null);
  const [previewPhoneOpen, setPreviewPhoneOpen] = useState(false);
  const phoneDrag = useDraggablePhone();
  const [previewPhoneUnread, setPreviewPhoneUnread] = useState(1);
  const [previewPhoneMessages, setPreviewPhoneMessages] = useState<
    { id: string; fromName: string; fromWho: { kind: "staff"; id: number }; role: string; clock: string; text: string; unread: boolean }[]
  >(() => [
    {
      id: "init-1",
      fromName: "Sebastián Parrilla",
      fromWho: { kind: "staff", id: 102 },
      role: "Assistant Manager",
      clock: "08:00",
      text: "Morning boss — cones are out for the 09:30 tactical session. Let me know if you want to adjust the load.",
      unread: true,
    },
  ]);
  const seenPreviewVipIdsRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    const arrivals = locationPreview.view.vip_arrivals ?? [];
    for (const vip of arrivals) {
      if (seenPreviewVipIdsRef.current.has(vip.id)) continue;
      seenPreviewVipIdsRef.current.add(vip.id);
      setPreviewVipToast((prev) => ({ arrival: vip, seq: (prev?.seq ?? 0) + 1 }));
      setPreviewPhoneUnread((n) => n + 1);
      setPreviewPhoneMessages((prev) => [
        ...prev,
        {
          id: `vip-msg-${vip.id}`,
          fromName: "Sebastián Parrilla",
          fromWho: { kind: "staff", id: 102 },
          role: "Assistant Manager",
          clock: locationPreview.view.clock,
          text: buildVipPhoneMessage(vip),
          unread: true,
        },
      ]);
    }
  }, [locationPreview.view.vip_arrivals, locationPreview.view.clock]);

  const [continuePrefs, setContinuePrefsState] = useState<ContinuePrefs>(() => loadContinuePrefs());
  const updateContinuePrefs = useCallback((next: ContinuePrefs) => {
    setContinuePrefsState(next);
    saveContinuePrefs(next);
  }, []);
  const previewContinueHeader = useMemo(
    () => ({
      date: locationPreview.view.now.date,
      match_today: Boolean(locationPreview.view.match_today),
      out_of_work: false,
      next_fixture: SAMPLE_HEADER.next_fixture,
      seat: SAMPLE_HEADER.seat,
    }),
    [locationPreview.view.now.date, locationPreview.view.match_today],
  );
  const handlePreviewContinue = useCallback(
    (mode: ContinueMode) => {
      if (mode === "matchday") {
        setPreMatchOpen(true);
      }
      setLocationPreview((prev) => {
        const next = applyPreviewContinue(prev, mode, continuePrefs);
        if (next.notice) setToast(next.notice);
        return next;
      });
    },
    [continuePrefs],
  );
  const handlePreviewWait = useCallback((minutes: number) => {
    setLocationPreview((prev) => {
      const next = applyLocationPreviewAction(prev, { kind: "wait", minutes });
      if (next.notice) setToast(next.notice);
      return next;
    });
  }, []);
  const [entityModal, setEntityModal] = useState<"club" | "league" | "player" | "matchPreview" | "matchPlayed" | "pitch" | null>(null);
  const [modalTab, setModalTab] = useState<string>("overview");
  const [mdView, setMdView] = useState<"summary" | "stats" | "lineups" | "charts">("summary");
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [preMatchOpen, setPreMatchOpen] = useState(false);
  const [liveCinemaOpen, setLiveCinemaOpen] = useState(false);
  const [toast, setToastState] = useState<string | null>(null);
  const [toastSeq, setToastSeq] = useState(0);
  const [toastHovered, setToastHovered] = useState(false);
  const setToast = useCallback((msg: string | null) => {
    setToastState(msg);
    if (msg !== null) setToastSeq((n) => n + 1);
  }, []);
  useEffect(() => {
    if (toastHovered) return;
    const ms = stepNoteAutoDismissMs(toast, false);
    if (ms === null) return;
    const timer = window.setTimeout(() => setToastState(null), ms);
    return () => window.clearTimeout(timer);
  }, [toast, toastSeq, toastHovered]);
  const [moreOpen, setMoreOpen] = useState(false);
  const [visibleNavCount, setVisibleNavCount] = useState(10);
  const topbarRef = useRef<HTMLDivElement>(null);
  const crestRef = useRef<HTMLButtonElement>(null);
  const rightBarRef = useRef<HTMLDivElement>(null);
  const navBtnRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const navWidthCacheRef = useRef<Map<string, number>>(new Map());

  const previewNavItems = useMemo(
    () => [
      { key: "ft12", label: "FT12 Redesign", active: previewMode === "ft12", run: () => { setTab("home"); setPreviewMode("ft12"); } },
      { key: "u21nav", label: "U21 / U18 Hub", active: previewMode === "u21nav", run: () => { setTab("tactics"); setPreviewMode("u21nav"); } },
      { key: "home", label: "Portal", active: previewMode === "portal" && tab === "home", run: () => { setTab("home"); setPreviewMode("portal"); } },
      { key: "inbox", label: `Inbox (${previewInbox.unread})`, active: previewMode === "inbox", run: () => { setTab("inbox"); setPreviewMode("inbox"); setToast(null); } },
      { key: "location", label: "Location", active: previewMode === "location", run: () => { setTab("location"); setPreviewMode("location"); } },
      { key: "tactics", label: "Tactics", active: previewMode === "tactics", run: () => { setTab("tactics"); setTacticsSubTab("overview"); setPreviewMode("tactics"); } },
      { key: "transfers", label: "Transfers", active: previewMode === "portal" && tab === "transfers", run: () => { setTab("transfers"); setPreviewMode("portal"); } },
      { key: "competitions", label: "Competitions", active: previewMode === "portal" && tab === "competitions", run: () => { setTab("competitions"); setPreviewMode("portal"); } },
      { key: "training", label: "Squad Schedule", active: previewMode === "training", run: () => { setTab("training"); setPreviewMode("training"); } },
      { key: "squad", label: "Squad", active: previewMode === "portal" && tab === "squad", run: () => { setTab("squad"); setPreviewMode("portal"); } },
      { key: "diary", label: "Personal Diary", active: previewMode === "diary", run: () => setPreviewMode("diary") },
      { key: "jobsecurity", label: "Job Security", active: previewMode === "jobsecurity", run: () => setPreviewMode("jobsecurity") },
      { key: "dynamics", label: "Dynamics", active: previewMode === "dynamics", run: () => setPreviewMode("dynamics") },
      { key: "youthcomps", label: "Youth Comps", active: previewMode === "youthcomps", run: () => setPreviewMode("youthcomps") },
      { key: "routines", label: "Routines", active: previewMode === "routines", run: () => setPreviewMode("routines") },
      { key: "headers", label: "Entity Headers", active: previewMode === "headers", run: () => setPreviewMode("headers") },
    ],
    [previewMode, tab, previewInbox.unread],
  );

  const recomputePreviewNav = useCallback(() => {
    const bar = topbarRef.current;
    const right = rightBarRef.current;
    if (!bar || !right) return;
    const barW = bar.clientWidth;
    if (barW <= 0) return;
    const compact = barW <= 1480;
    const bucket = compact ? "c" : "f";
    const widths = previewNavItems.map((it) => {
      const ck = `${it.key}:${bucket}`;
      const el = navBtnRefs.current.get(it.key);
      if (el && el.offsetWidth > 0) {
        navWidthCacheRef.current.set(ck, el.offsetWidth);
        return el.offsetWidth;
      }
      return navWidthCacheRef.current.get(ck) ?? estimatePillarWidth(it.label, 0, compact);
    });
    const cs = window.getComputedStyle(bar);
    const padX = (parseFloat(cs.paddingLeft) || 0) + (parseFloat(cs.paddingRight) || 0);
    const barGap = parseFloat(cs.columnGap || cs.gap) || 10;
    const crestW = crestRef.current?.offsetWidth ?? 36;
    const available = Math.max(0, barW - padX - barGap - crestW - 8 - right.offsetWidth - TOPBAR_SAFETY_GAP);
    const next = computeVisiblePillarCount(available, widths, { itemGap: 2, moreButtonWidth: 78, minVisible: 1 });
    setVisibleNavCount((prev) => (prev === next ? prev : next));
  }, [previewNavItems]);

  useLayoutEffect(() => {
    recomputePreviewNav();
  }, [recomputePreviewNav, prefs.uiZoom, prefs.v4Layout, prefs.v4Scaling]);

  useEffect(() => {
    const bar = topbarRef.current;
    const right = rightBarRef.current;
    if (!bar) return;
    let raf = 0;
    const schedule = () => {
      window.cancelAnimationFrame(raf);
      raf = window.requestAnimationFrame(() => recomputePreviewNav());
    };
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(schedule) : null;
    ro?.observe(bar);
    if (right) ro?.observe(right);
    window.addEventListener("resize", schedule);
    return () => {
      window.cancelAnimationFrame(raf);
      ro?.disconnect();
      window.removeEventListener("resize", schedule);
    };
  }, [recomputePreviewNav]);

  // Live stateful preview for Manager Routines, Personal Diary & Training Microcycles
  const [routineCards, setRoutineCards] = useState(() => buildManagerRoutineCards(true, true));
  const [dailyBlocks, setDailyBlocks] = useState<DailyBlocks>(DEFAULT_DAILY_BLOCKS);
  const [trainingPlanKey, setTrainingPlanKey] = useState<string | null>("standard");
  const [trainingSchedule, setTrainingSchedule] = useState<Session[][]>(() => PREVIEW_SCHEDULE_PRESETS.standard.map((d) => [...d]));
  const [trainingHourly, setTrainingHourly] = useState<Session[][]>(() => HOURLY_PRESETS.standard.map((d) => [...d]));
  const [trainingIntensity, setTrainingIntensity] = useState<TeamIntensity>("normal");
  const [trainingRules, setTrainingRules] = useState<TrainingRules>(DEFAULT_TRAINING_RULES);
  const [trainingDelegate, setTrainingDelegate] = useState(false);
  const [assistantNote, setAssistantNote] = useState<string | null>(null);
  const [assistantTweaks, setAssistantTweaks] = useState<[number, number][]>([]);
  const [managerOverrides, setManagerOverrides] = useState<[number, number][]>([]);
  const [dateOverrides, setDateOverrides] = useState<Record<string, Session[]>>({});
  const [earlyPlannedWeeks, setEarlyPlannedWeeks] = useState<string[]>([]);
  const [dayStart, setDayStart] = useState<DayStart>({ mode: "first_event" });
  const [npcCommitments, setNpcCommitments] = useState<NpcPersonalCommitment[]>(() => [
    {
      playerId: 102,
      playerName: "Bukayo Vance",
      date: PREVIEW_START_DATE,
      activity: "charity",
      label: "Charity hospital visit",
      startMin: 18 * 60,
      durationHours: 2,
      placeKey: "town",
      important: true,
      clashStatus: "none",
    },
    {
      playerId: 105,
      playerName: "Declan Rice",
      date: "2026-03-18",
      activity: "media",
      label: "Podcast recording",
      startMin: 18 * 60 + 30,
      durationHours: 3,
      placeKey: "town",
      important: true,
      clashStatus: "none",
    },
  ]);
  const makePreviewEntry = (e: {
    id: number;
    date: string;
    slot: Slot;
    minute: number;
    kind: Kind;
    title: string;
    place: Place;
    routine?: boolean;
    invitee_names?: string[];
  }): EntryView => ({
    id: e.id,
    date: e.date,
    slot: e.slot,
    kind: e.kind,
    invitees: [],
    urgent: false,
    routine: e.routine ?? false,
    auto: false,
    status: "planned",
    outcome: null,
    alerted: false,
    club: null,
    fixture: null,
    reached: false,
    minute: e.minute,
    at: e.place,
    announced: false,
    conv: null,
    warned: false,
    report: null,
    title: e.title,
    place: e.place,
    invitee_names: e.invitee_names ?? [],
    topics: [],
  });

  const [diaryEntries, setDiaryEntries] = useState<EntryView[]>(() => [
    makePreviewEntry({
      id: 1000,
      date: "2026-03-14",
      slot: "afternoon",
      minute: 14 * 60,
      kind: "press_conference",
      title: "Pre-match press conference",
      place: "press_room",
      routine: true,
      invitee_names: ["Press Officer"],
    }),
    makePreviewEntry({
      id: 1001,
      date: "2026-03-18",
      slot: "afternoon",
      minute: 14 * 60,
      kind: "board_meeting",
      title: "Board review meeting",
      place: "boardroom",
      routine: true,
      invitee_names: ["Chairman", "Sporting Director"],
    }),
    makePreviewEntry({
      id: 1002,
      date: "2026-03-18",
      slot: "afternoon",
      minute: 16 * 60,
      kind: "club_meeting",
      title: "Recruitment meeting (window active)",
      place: "office",
      routine: true,
      invitee_names: ["Sporting Director", "Chief Scout"],
    }),
    makePreviewEntry({
      id: 1012,
      date: "2026-03-19",
      slot: "evening",
      minute: 18 * 60 + 30,
      kind: "club_event",
      title: "Sponsor dinner",
      place: "town",
      invitee_names: ["Commercial Director"],
    }),
    makePreviewEntry({
      id: 1003,
      date: "2026-03-20",
      slot: "afternoon",
      minute: 16 * 60,
      kind: "press_conference",
      title: "Pre-match press conference",
      place: "press_room",
      routine: true,
      invitee_names: ["Press Officer"],
    }),
    makePreviewEntry({
      id: 1004,
      date: "2026-03-20",
      slot: "evening",
      minute: 19 * 60,
      kind: "travel",
      title: "Team travel to Midlands",
      place: "hotel",
    }),
    // Week 3+ confirmed events (shown even before training is planned)
    makePreviewEntry({
      id: 1005,
      date: "2026-03-28",
      slot: "afternoon",
      minute: 14 * 60,
      kind: "press_conference",
      title: "Pre-match press conference (v ARS)",
      place: "press_room",
      routine: true,
      invitee_names: ["Press Officer"],
    }),
    makePreviewEntry({
      id: 1006,
      date: "2026-03-28",
      slot: "evening",
      minute: 19 * 60,
      kind: "travel",
      title: "Away hotel check-in",
      place: "hotel",
    }),
    makePreviewEntry({
      id: 1007,
      date: "2026-04-01",
      slot: "afternoon",
      minute: 14 * 60,
      kind: "board_meeting",
      title: "Monthly board review",
      place: "boardroom",
      routine: true,
      invitee_names: ["Chairman", "CEO"],
    }),
    makePreviewEntry({
      id: 1008,
      date: "2026-04-01",
      slot: "afternoon",
      minute: 16 * 60,
      kind: "club_meeting",
      title: "Academy pathway review",
      place: "academy",
      routine: true,
      invitee_names: ["Head of Youth Development"],
    }),
    makePreviewEntry({
      id: 1009,
      date: "2026-04-04",
      slot: "afternoon",
      minute: 14 * 60,
      kind: "press_conference",
      title: "Pre-match press conference (v NEW)",
      place: "press_room",
      routine: true,
      invitee_names: ["Press Officer"],
    }),
    makePreviewEntry({
      id: 1010,
      date: "2026-04-15",
      slot: "afternoon",
      minute: 15 * 60,
      kind: "club_meeting",
      title: "Summer recruitment shortlist",
      place: "office",
      routine: true,
      invitee_names: ["Sporting Director", "Chief Scout"],
    }),
    makePreviewEntry({
      id: 1011,
      date: "2026-05-01",
      slot: "afternoon",
      minute: 14 * 60,
      kind: "board_meeting",
      title: "End-of-season budget review",
      place: "boardroom",
      routine: true,
      invitee_names: ["Chairman", "Finance Director"],
    }),
  ]);

  const eventsByDate = useMemo<Record<string, DayEvent[]>>(() => {
    const out: Record<string, DayEvent[]> = {};
    for (const e of diaryEntries) {
      if (e.status === "cancelled") continue;
      const ev: DayEvent = {
        minute: e.minute ?? 14 * 60,
        title: e.title,
        kind: e.kind,
        place_key: e.place,
        place_label: PLACE_SHORT_LABEL[e.place] ?? e.place,
      };
      (out[e.date] ??= []).push(ev);
    }
    return out;
  }, [diaryEntries]);

  const previewTrainingView = useMemo<TrainingView>(() => {
    // Press conference & staff briefing automatically move to vacant slots on Friday if available;
    // only if every afternoon slot is occupied do they overlap an active pitch hour.
    const friHours = trainingHourly[4] ?? HOURLY_PRESETS.standard[4];
    const pressMin = pickVacantMeetingMinute({ hours: friHours, preferredSlot: "afternoon" });
    const conflictsByDate: Record<string, { hour_idx: number; reason: string; excused: boolean }[]> = {};
    if (pressMin === null) {
      conflictsByDate["2026-03-20"] = [{ hour_idx: 5, reason: "Pre-match press", excused: true }];
    }
    const days = computeMicrocycleDays({
      startDate: PREVIEW_START_DATE,
      daysCount: PREVIEW_SEASON_DAYS,
      matches: PREVIEW_MATCHES,
      matchMeta: PREVIEW_MATCH_META,
      schedule: trainingSchedule,
      hourly: trainingHourly,
      dateOverrides,
      earlyPlannedWeeks,
      eventsByDate,
      conflictsByDate,
      intensity: trainingIntensity,
      rules: trainingRules,
      dailyBlocks,
      sessionLoads: SESSION_LOAD_MAP,
    });
    const excusedHours = pressMin === null ? 1 : 0;
    const presence = computePresenceSummary({
      scheduledHours: 18,
      presentHours: 18 - excusedHours,
      excusedHours,
      unexcusedHours: 0,
      assistantName: "Marco Silva",
      assistantRating: 82,
      delegateSchedule: trainingDelegate,
    });
    return {
      editable: true,
      delegate: trainingDelegate,
      assistant_note: assistantNote,
      assistant_tweaks: assistantTweaks,
      manager_overrides: managerOverrides,
      plan: trainingPlanKey,
      plan_name:
        trainingPlanKey === "congested"
          ? "Busy fixture list"
          : trainingPlanKey === "tactical"
            ? "Tactical focus"
            : trainingPlanKey === "standard"
              ? "Standard week"
              : "Custom schedule",
      presets: [
        ["standard", "Standard week", "A balanced week of 1-hour fitness, ball work, tactics and meetings."],
        ["congested", "Busy fixture list", "Light sessions and recovery for weeks with two or more matches."],
        ["tactical", "Tactical focus", "Shape, pressing, game reading and set pieces."],
      ],
      schedule: trainingSchedule,
      hourly: trainingHourly,
      hour_starts: HOUR_STARTS,
      presence,
      intensity: trainingIntensity,
      rules: trainingRules,
      daily_blocks: dailyBlocks,
      baseline: 3.1,
      sessions: PREVIEW_SESSIONS,
      today: PREVIEW_START_DATE,
      season_end: PREVIEW_SEASON_END,
      early_planned_weeks: earlyPlannedWeeks,
      days,
      quality: [
        ["fitness", 84],
        ["technical", 89],
        ["tactical", 92],
        ["goalkeeping", 80],
      ],
      assignments: [],
      coaches: [],
      players: SAMPLE_PREVIEW_BUNDLE.training?.players ?? [],
      familiarity: [["4-3-3", 0.91]],
      formation: "4-3-3",
      cohesion: 0.84,
      set_pieces_drilled: 2,
      prepared: true,
      reports: [],
      drilled: { in_possession: 0.88, out_of_possession: 0.85, pressing: 0.91, build_up: 0.87, transition: 0.84, set_pieces: 0.76 },
      complexity: 68,
      capacity: 80,
      learning: 1.08,
    };
  }, [
    trainingSchedule,
    trainingHourly,
    dateOverrides,
    earlyPlannedWeeks,
    eventsByDate,
    trainingIntensity,
    trainingRules,
    dailyBlocks,
    trainingDelegate,
    trainingPlanKey,
    assistantNote,
    assistantTweaks,
    managerOverrides,
  ]);

  const previewAgendaView = useMemo<AgendaView>(() => {
    const week: DayCell[] = previewTrainingView.days.map((d) => ({
      date: d.date,
      matchday: Boolean(d.match_today),
      md_tag: d.md_tag ?? null,
      rest_day: Boolean(d.rest_day),
      planned: d.planned ?? true,
      venue: d.venue ?? "Training Ground",
      venue_key: d.venue_key ?? "training_ground",
      match_label: d.match_today ? (d.match_away ? `@ ${d.match_today}` : `v ${d.match_today}`) : null,
      match_kickoff: d.match_kickoff ?? null,
      squad_hours: squadHoursFromDayPlan(d),
      slots: [null, d.match_today ? "Match" : null, null],
      entry_ids: [null, null, null],
    }));
    const todayDate = previewTrainingView.days[0]?.date ?? PREVIEW_START_DATE;
    const todayStart = resolvePreviewDayStart(dayStart, "training_ground", week[0], dailyBlocks);
    const tomorrowStart = resolvePreviewDayStart(dayStart, "training_ground", week[1], dailyBlocks);
    return {
      active: true,
      now: {
        date: todayDate,
        slot: "morning",
        minute: todayStart.minute,
        day_over: false,
        place: todayStart.place,
        place_name: PLACE_SHORT_LABEL[todayStart.place] ?? "Training Ground",
        town: "London",
        away: false,
      },
      start_place: dayStart.mode === "custom" ? dayStart.place : null,
      start_default: "training_ground",
      start_places: ["training_ground", "office", "academy", "home"],
      day_start: dayStart,
      next_day_start: tomorrowStart,
      week,
      today: diaryEntries.filter((e) => e.date === todayDate),
      upcoming: diaryEntries.filter((e) => e.date !== todayDate),
      routine_cards: routineCards,
      presets: [
        ["recommended", "Recommended", "Balanced manager routine with auto-trim in busy weeks and window boost."],
        ["hands_on", "Hands-on", "You personally attend every presser, staff, squad, and board session."],
        ["light", "Light", "Essentials only; assistant covers routine press and regular check-ins."],
        ["off", "All off", "Clear all recurring routines from your diary."],
      ] as [Preset, string, string][],
    } as unknown as AgendaView;
  }, [previewTrainingView.days, diaryEntries, routineCards, dayStart, dailyBlocks]);

  const runAssistantPreviewPlan = () => {
    const res = planAssistantWeek({
      assistantName: "Marco Silva",
      bias: "tactical",
      competence: 82,
      matchesInWeek: 1,
      matchWeekdays: [false, false, false, false, false, true, false],
      avgJaded: 0.22,
      avgSharpness: 0.88,
      familiarity: 0.91,
      cohesion: 0.84,
      setPiecesDrilled: 1,
      drilled: { in_possession: 0.88, out_of_possession: 0.85, pressing: 0.91, build_up: 0.87, transition: 0.84, set_pieces: 0.76 },
      ourRep: 76,
      nextOpponent: { name: "Aston Villa", rep: 82 },
    });
    setTrainingPlanKey(res.plan);
    setTrainingIntensity(res.intensity);
    setTrainingHourly(res.hourly);
    setTrainingSchedule(res.schedule);
    setAssistantNote(res.assistantNote);
    setAssistantTweaks(res.assistantTweaks);
    setManagerOverrides([]);
    // Clear date overrides inside the assistant's rolling 2-week window so fresh assistant plan applies cleanly.
    setDateOverrides((prev) => {
      const next: Record<string, Session[]> = {};
      for (const [dt, row] of Object.entries(prev)) {
        if (daysBetweenIso(PREVIEW_START_DATE, dt) >= 14) next[dt] = row;
      }
      return next;
    });
  };

  const handlePreviewTrainingChange = (c: TrainingChange) => {
    if (c.kind === "daily_blocks") {
      setDailyBlocks(c.blocks);
    } else if (c.kind === "rules") {
      setTrainingRules(c.rules);
    } else if (c.kind === "intensity") {
      setTrainingIntensity(c.intensity);
    } else if (c.kind === "delegate") {
      setTrainingDelegate(c.on);
      if (c.on) {
        runAssistantPreviewPlan();
      } else {
        setAssistantNote(null);
        setAssistantTweaks([]);
        setManagerOverrides([]);
      }
    } else if (c.kind === "replan_week") {
      setTrainingDelegate(true);
      runAssistantPreviewPlan();
    } else if (c.kind === "preset" && PREVIEW_SCHEDULE_PRESETS[c.key]) {
      setTrainingPlanKey(c.key);
      setTrainingSchedule(PREVIEW_SCHEDULE_PRESETS[c.key].map((d) => [...d]));
      if (HOURLY_PRESETS[c.key]) {
        setTrainingHourly(HOURLY_PRESETS[c.key].map((d) => [...d]));
      }
      setTrainingDelegate(false);
      setAssistantNote(null);
      setAssistantTweaks([]);
      setManagerOverrides([]);
      setDateOverrides({});
    } else if (c.kind === "session") {
      setTrainingSchedule((prev) => prev.map((row, di) => (di === c.day ? row.map((s, si) => (si === c.slot ? c.session : s)) : row)));
      if (!trainingDelegate) {
        setTrainingPlanKey(null);
      }
    } else if (c.kind === "hourly_session") {
      setTrainingHourly((prev) => {
        const next = prev.map((row, di) => (di === c.day ? row.map((s, hi) => (hi === c.hour_idx ? c.session : s)) : row));
        setTrainingSchedule((oldSched) =>
          oldSched.map((row, di) => (di === c.day ? syncSummaryDay(next[di]) : row)),
        );
        return next;
      });
      if (trainingDelegate) {
        setManagerOverrides((prev) => (prev.some(([d, h]) => d === c.day && h === c.hour_idx) ? prev : [...prev, [c.day, c.hour_idx]]));
        setAssistantTweaks((prev) => prev.filter(([d, h]) => !(d === c.day && h === c.hour_idx)));
      } else {
        setTrainingPlanKey(null);
      }
    } else if (c.kind === "hourly_date_session") {
      const targetDay = previewTrainingView.days.find((d) => d.date === c.date);
      const wd = mondayFirstWeekday(c.date);
      const baseRow =
        dateOverrides[c.date] ??
        (targetDay?.planned && targetDay.hourly && targetDay.hourly.length === HOUR_STARTS.length
          ? targetDay.hourly
          : trainingHourly[wd] ?? HOURLY_PRESETS.standard[wd]);
      const nextRow = [...baseRow];
      nextRow[c.hour_idx] = c.session;
      setDateOverrides((prev) => ({ ...prev, [c.date]: nextRow }));
      if (daysBetweenIso(PREVIEW_START_DATE, c.date) >= 14) {
        const mon = mondayOfIso(c.date);
        setEarlyPlannedWeeks((prev) => (prev.includes(mon) ? prev : [...prev, mon]));
      }
      if (trainingDelegate) {
        setManagerOverrides((prev) => (prev.some(([d, h]) => d === wd && h === c.hour_idx) ? prev : [...prev, [wd, c.hour_idx]]));
        setAssistantTweaks((prev) => prev.filter(([d, h]) => !(d === wd && h === c.hour_idx)));
      }
      // Detect clashes against pre-booked NPC commitments on this date (today/tomorrow/visible week).
      setNpcCommitments((prev) => {
        const matching = prev.filter((item) => item.date === c.date);
        if (matching.length === 0) return prev;
        const { updated, newlyRequested } = detectNpcTrainingClashes(nextRow, matching);
        if (newlyRequested.length > 0) {
          const who = newlyRequested[0];
          setToast(
            `${who.playerName} messaged you: clashes with ${who.label} (${formatClockMin(who.startMin)})`,
          );
        }
        const byPlayer = new Map(updated.map((u) => [`${u.playerId}-${u.date}`, u]));
        return prev.map((item) => byPlayer.get(`${item.playerId}-${item.date}`) ?? item);
      });
    } else if (c.kind === "plan_week_early") {
      const mon = mondayOfIso(c.week_start);
      setEarlyPlannedWeeks((prev) => (prev.includes(mon) ? prev : [...prev, mon]));
    } else if (c.kind === "resolve_clash") {
      setNpcCommitments((prev) => resolveNpcClash(prev, c.player, c.excuse));
      setToast(c.excuse ? "Player excused from that session" : "Player required at training");
    }
  };

  const todayPreviewHourly = useMemo(() => {
    const todayPlan = previewTrainingView.days.find((d) => d.date === PREVIEW_START_DATE);
    return todayPlan?.hourly ?? HOURLY_PRESETS.standard[mondayFirstWeekday(PREVIEW_START_DATE)];
  }, [previewTrainingView.days]);

  const vanceScheduleBlocks = useMemo(() => {
    const comm = npcCommitments.find((c) => c.playerId === 102 && c.date === PREVIEW_START_DATE) ?? null;
    return buildNpcDaySchedule(todayPreviewHourly, comm);
  }, [todayPreviewHourly, npcCommitments]);

  const pendingClashAsks = useMemo(
    () => npcCommitments.filter((c) => c.clashStatus === "requested"),
    [npcCommitments],
  );

  useEffect(() => {
    if (prefs.uiVersion !== "v4") {
      savePrefs({ ...prefs, uiVersion: "v4" });
    }
  }, [prefs, savePrefs]);

  const openEntityModal = (kind: "club" | "league" | "player") => {
    setModalTab("overview");
    setEntityModal(kind);
  };

  const activeLayout = V4_LAYOUTS.find((l) => l.id === prefs.v4Layout) ?? V4_LAYOUTS[0];
  const isSidebar = prefs.v4Layout === "sidebar";

  const moduleCtx: CareerModuleContextValue = useMemo(
    () => ({
      header: SAMPLE_HEADER,
      refresh: 0,
      busy: false,
      trades: true,
      screens: ["home", "tactics", "transfers", "competitions", "training", "squad", "tables", "inbox"],
      anLink: null,
      compPage: null,
      setCompPage: () => {},
      onTab: (t) => {
        setTab(t);
        if (t === "inbox") {
          setPreviewMode("inbox");
          setToast(null);
        } else if (t === "tactics") {
          setTacticsSubTab("overview");
          setPreviewMode("tactics");
          setToast(null);
        } else if (t === "training") {
          setPreviewMode("training");
          setToast(null);
        } else {
          setPreviewMode("portal");
          setToast(t === "home" ? null : `Switched V4 backdrop to ${backdropForTab(t)} (${t})`);
        }
      },
      onChange: () => {},
      onPlayer: () => openEntityModal("player"),
      onResume: () => {},
      onContinue: () => setPreMatchOpen(true),
      onDeadlineDay: () => {},
      onOpenAnalytics: () => {},
      onWatchSaved: () => {},
      onReadKickfeed: () => {},
    }),
    [],
  );

  return (
    <GameNavProvider
      value={{
        openPlayer: () => openEntityModal("player"),
        openScoutReport: () => {
          setToast("Opened full Scout Report.");
          openEntityModal("player");
        },
        openClub: () => openEntityModal("club"),
        openNpc: () => {},
        openCompetition: () => openEntityModal("league"),
        openMatch: (_fixtureId, played) => {
          setMdView("summary");
          setEntityModal(played ? "matchPlayed" : "matchPreview");
        },
      }}
    >
      <CareerModuleProvider value={moduleCtx}>
        <div
          className={`shell career ${isSidebar ? "v3-sidebar-shell" : "v3-shell"} v4-broadcast-shell`}
          style={{ minHeight: "var(--app-vh, 100vh)", position: "relative" }}
        >
          {/* Full-screen live V4 Broadcast Backdrop (same DOM as CareerScreen) */}
          <div className="v4-studio-backdrop" aria-hidden="true">
            <img src={backdropForTab(tab)} alt="" className="v4-studio-photo" />
            <div className="v4-studio-beams" />
            <div className="v4-studio-carbon" />
          </div>

          <div className="career-main">
            <header className="v3-chrome">
              <div className="v3-topbar-primary" ref={topbarRef}>
                <div className="v3-tb-left">
                  <button
                    type="button"
                    className="v3-club-crest-btn"
                    ref={crestRef}
                    onClick={() => openEntityModal("club")}
                    title="Open Club Broadcast Header"
                  >
                    <Crest
                      club={SAMPLE_HEADER.club_id}
                      seed={SAMPLE_HEADER.kit.crest}
                      primary={SAMPLE_HEADER.kit.primary}
                      secondary={SAMPLE_HEADER.kit.secondary}
                      code={SAMPLE_HEADER.kit.code}
                      size={32}
                    />
                  </button>
                  <nav className="v3-primary-nav" aria-label="V4 Career Navigation">
                    {previewNavItems.slice(0, Math.max(1, Math.min(previewNavItems.length, visibleNavCount))).map((item) => (
                      <button
                        key={item.key}
                        type="button"
                        ref={(el) => {
                          if (el) navBtnRefs.current.set(item.key, el);
                          else navBtnRefs.current.delete(item.key);
                        }}
                        className={`v3-pillar-btn ${item.active ? "active" : ""}`}
                        onClick={() => {
                          setMoreOpen(false);
                          item.run();
                        }}
                      >
                        {item.label}
                      </button>
                    ))}
                    {visibleNavCount < previewNavItems.length && (
                      <div className={`v3-pillar-wrap v3-more-wrap ${moreOpen ? "open" : ""}`}>
                        <button
                          type="button"
                          className={`v3-pillar-btn ${previewNavItems.slice(visibleNavCount).some((i) => i.active) ? "active" : ""}`}
                          aria-expanded={moreOpen}
                          aria-haspopup="menu"
                          onClick={() => setMoreOpen((v) => !v)}
                        >
                          <span>More</span>
                          <span className="v3-pillar-caret" aria-hidden="true">▾</span>
                        </button>
                        {moreOpen && (
                          <div className="v3-pillar-dropdown v3-more-dropdown" role="menu" aria-label="More navigation sections">
                            {previewNavItems.slice(visibleNavCount).map((item) => (
                              <button
                                key={item.key}
                                type="button"
                                role="menuitem"
                                className={`v3-dd-item ${item.active ? "active" : ""}`}
                                onClick={() => {
                                  setMoreOpen(false);
                                  item.run();
                                }}
                              >
                                <span>{item.label}</span>
                              </button>
                            ))}
                          </div>
                        )}
                      </div>
                    )}
                  </nav>
                </div>

                <div className="row tight" ref={rightBarRef} style={{ flex: "none", marginTop: 0 }}>
                  <button type="button" className="secondary small" onClick={() => setOptionsOpen(true)}>
                    Options ({activeLayout.name})
                  </button>
                  <button type="button" className="secondary small" onClick={onBackToThemeLab}>
                    Theme Lab
                  </button>
                  <ContinueSplitButton
                    view={locationPreview.view}
                    header={previewContinueHeader}
                    busy={null}
                    disabled={false}
                    prefs={continuePrefs}
                    onPrefsChange={updateContinuePrefs}
                    onAdvance={handlePreviewContinue}
                    onWait={handlePreviewWait}
                  />
                </div>
              </div>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 10,
                  flexWrap: "wrap",
                  padding: "6px 14px",
                  background: "rgba(6, 10, 20, 0.72)",
                  borderBottom: "1px solid rgba(255, 255, 255, 0.10)",
                }}
              >
                <div className="row tight" style={{ flexWrap: "wrap" }}>
                  <span className="small muted">
                    Theme V4 · Live Modals:
                  </span>
                  <button
                    type="button"
                    className={entityModal === "club" ? "small" : "secondary small"}
                    onClick={() => openEntityModal("club")}
                  >
                    Club Header Modal
                  </button>
                  <button
                    type="button"
                    className={entityModal === "league" ? "small" : "secondary small"}
                    onClick={() => openEntityModal("league")}
                  >
                    League Header Modal
                  </button>
                  <button
                    type="button"
                    className={entityModal === "player" ? "small" : "secondary small"}
                    onClick={() => openEntityModal("player")}
                  >
                    Player Header Modal
                  </button>
                  <button
                    type="button"
                    className={entityModal === "matchPreview" ? "small" : "secondary small"}
                    onClick={() => setEntityModal("matchPreview")}
                  >
                    Match Preview
                  </button>
                  <button
                    type="button"
                    className={entityModal === "matchPlayed" ? "small" : "secondary small"}
                    onClick={() => {
                      setMdView("summary");
                      setEntityModal("matchPlayed");
                    }}
                  >
                    Played Match
                  </button>
                  <button
                    type="button"
                    className={entityModal === "pitch" ? "small" : "secondary small"}
                    onClick={() => setEntityModal("pitch")}
                  >
                    Team Pitch
                  </button>
                  {previewMode === "location" && (
                    <button
                      type="button"
                      className={locationPreview.restDay ? "small" : "secondary small"}
                      onClick={() => {
                        const nextRest = !locationPreview.restDay;
                        seenPreviewVipIdsRef.current.clear();
                        setPreviewVipToast(null);
                        setLocationPreview((prev) => setPreviewRestDay(prev, nextRest));
                      }}
                    >
                      {locationPreview.restDay ? "Rest Day: ON" : "Rest Day: OFF"}
                    </button>
                  )}
                </div>
                <div className="v3-sub-right">
                  <div className="v4-filter-pills" role="group" aria-label="Quick V4 Colour Pack">
                    {V4_COLORS.map((c) => (
                      <button
                        key={c.id}
                        type="button"
                        className={prefs.v4Color === c.id ? "active" : ""}
                        onClick={() => savePrefs({ ...prefs, uiVersion: "v4", v4Color: c.id })}
                      >
                        {c.name}
                      </button>
                    ))}
                  </div>
                  <div className="v3-loc-slot">
                    <LocationBar
                      refresh={0}
                      onOpen={() => {
                        setTab("location");
                        setPreviewMode("location");
                      }}
                      onGoToMatch={() => handlePreviewContinue("matchday")}
                      onNotify={setToast}
                      compact
                      previewView={locationPreview.view}
                      onPreviewAction={(act) =>
                        setLocationPreview((prev) => {
                          const next = applyLocationPreviewAction(prev, act);
                          if (next.notice) setToast(next.notice);
                          return next;
                        })
                      }
                    />
                  </div>
                </div>
              </div>
            </header>

            <main className="content">
              {previewMode === "ft12" ? (
                <Ft12PreviewDemo />
              ) : previewMode === "u21nav" ? (
                <YouthNavPreviewDemo
                  onPlayer={() => openEntityModal("player")}
                  onOpenYouthComps={() => setPreviewMode("youthcomps")}
                />
              ) : previewMode === "tactics" ? (
                <>
                  <Tabs
                    header
                    value={tacticsSubTab}
                    onChange={setTacticsSubTab}
                    tabs={[
                      ["overview", "Shape & Instructions"],
                      ["fit", "Roles & Fit"],
                      ["set_pieces", "Set Pieces"],
                      ["opposition", "Opposition"],
                      ["plan", "Match Plan"],
                      ["lab", "Analysis"],
                      ["share", "Share & Workshop"],
                    ]}
                  />
                  {tacticsSubTab === "overview" ? (
                    <TacticsV4Screen
                      view={tacticsPreview.view}
                      catalogue={V4_PREVIEW_CATALOGUE}
                      squad={V4_PREVIEW_SQUAD}
                      lineup={tacticsPreview.view.lineup}
                      bench={tacticsPreview.view.bench}
                      kit={V4_PREVIEW_KIT}
                      disabled={false}
                      editable={true}
                      nextFixtureLabel="vs Aston Villa (4-4-2)"
                      onPlayer={() => openEntityModal("player")}
                      onCommit={(next) => {
                        const label =
                          next.formation !== tacticsPreview.view.tactic.formation
                            ? `Change formation to ${next.formation}`
                            : next.lineup.length > 0 && next.lineup.every((id) => id === null)
                              ? "Clear XI"
                              : "Update tactic";
                        commitPreviewTactic(next, label);
                      }}
                      onSetInstructions={(nextInstr) =>
                        commitPreviewTactic(
                          {
                            ...tacticsPreview.view.tactic,
                            instructions: nextInstr,
                            style: null,
                          },
                          "Update instructions",
                        )
                      }
                      onApplyStyle={(styleName) => {
                        const found = V4_PREVIEW_CATALOGUE.styles.find((s) => s.name === styleName);
                        if (!found) return;
                        commitPreviewTactic(
                          {
                            ...tacticsPreview.view.tactic,
                            formation: found.tactic.formation,
                            instructions: found.tactic.instructions,
                            plans: found.tactic.plans,
                            style: found.name,
                            shape: [],
                            oop_shape: [],
                            lineup: found.tactic.formation === tacticsPreview.view.tactic.formation ? tacticsPreview.view.lineup : [],
                            auto_select: found.tactic.formation !== tacticsPreview.view.tactic.formation,
                          },
                          `Style: ${found.name}`,
                        );
                      }}
                      onSetSlot={(slotIdx, playerId) => {
                        const cur = tacticsPreview;
                        const nextLineup = [...cur.view.lineup];
                        const nextBench = [...cur.view.bench];
                        const prevInSlot = nextLineup[slotIdx] ?? null;
                        if (playerId !== null) {
                          const existingXi = nextLineup.indexOf(playerId);
                          if (existingXi >= 0 && existingXi !== slotIdx) {
                            nextLineup[existingXi] = prevInSlot;
                          }
                          const existingBench = nextBench.indexOf(playerId);
                          if (existingBench >= 0) {
                            if (prevInSlot !== null) nextBench[existingBench] = prevInSlot;
                            else nextBench.splice(existingBench, 1);
                          }
                        }
                        nextLineup[slotIdx] = playerId;
                        commitPreviewTactic(
                          {
                            ...cur.view.tactic,
                            auto_select: false,
                            lineup: nextLineup,
                            bench: nextBench,
                          },
                          playerId === null ? "Clear slot" : "Change player",
                        );
                      }}
                      onSwapSlots={(slotA, slotB) => {
                        const cur = tacticsPreview;
                        const nextLineup = [...cur.view.lineup];
                        const tmp = nextLineup[slotA] ?? null;
                        nextLineup[slotA] = nextLineup[slotB] ?? null;
                        nextLineup[slotB] = tmp;
                        commitPreviewTactic(
                          {
                            ...cur.view.tactic,
                            auto_select: false,
                            lineup: nextLineup,
                          },
                          "Swap players",
                        );
                      }}
                      onMoveSlot={(targetPhase, slotIndex, x, y) => {
                        const cur = tacticsPreview;
                        const baseSlots = targetPhase === "ip" ? [...cur.view.slots] : [...cur.view.oop_slots];
                        if (!baseSlots[slotIndex]) return;
                        baseSlots[slotIndex] = { ...baseSlots[slotIndex], x, y };
                        commitPreviewTactic(
                          targetPhase === "ip"
                            ? { ...cur.view.tactic, shape: baseSlots }
                            : { ...cur.view.tactic, oop_shape: baseSlots },
                          "Move position",
                        );
                      }}
                      onAssignToEmptySpot={(targetPhase, x, y, playerId) => {
                        const cur = tacticsPreview;
                        const emptyIdx = cur.view.lineup.findIndex((id, k) => k !== 0 && id === null);
                        if (emptyIdx < 0) return;
                        const baseSlots = targetPhase === "ip" ? [...cur.view.slots] : [...cur.view.oop_slots];
                        baseSlots[emptyIdx] = { ...baseSlots[emptyIdx], x, y };
                        const nextLineup = [...cur.view.lineup];
                        nextLineup[emptyIdx] = playerId;
                        commitPreviewTactic(
                          {
                            ...cur.view.tactic,
                            auto_select: false,
                            lineup: nextLineup,
                            shape: targetPhase === "ip" ? baseSlots : cur.view.tactic.shape,
                            oop_shape: targetPhase === "oop" ? baseSlots : cur.view.tactic.oop_shape,
                          },
                          "Assign player",
                        );
                      }}
                      onSetBench={(benchIdx, playerId) => {
                        const cur = tacticsPreview;
                        const nextBench = [...cur.view.bench];
                        while (nextBench.length <= benchIdx) nextBench.push(-1);
                        if (playerId === null) {
                          nextBench.splice(benchIdx, 1);
                        } else {
                          const existing = nextBench.indexOf(playerId);
                          if (existing >= 0) nextBench[existing] = nextBench[benchIdx];
                          nextBench[benchIdx] = playerId;
                        }
                        commitPreviewTactic(
                          {
                            ...cur.view.tactic,
                            bench: nextBench.filter((id, i, arr) => id > 0 && arr.indexOf(id) === i),
                          },
                          "Update substitutes",
                        );
                      }}
                      onSetPlan={(slotIndex, plan) => {
                        const cur = tacticsPreview;
                        const nextPlans = [...cur.view.tactic.plans];
                        nextPlans[slotIndex] = plan;
                        commitPreviewTactic({ ...cur.view.tactic, plans: nextPlans }, "Update role");
                      }}
                      onLoadSaved={(name) => {
                        const found = tacticsPreview.savedMap[name];
                        if (!found) return;
                        commitPreviewTactic(found, `Load "${name}"`);
                      }}
                      onSaveNamed={(name) => {
                        setTacticsPreview((cur) => {
                          const nextSaved = cur.view.saved.includes(name) ? cur.view.saved : [...cur.view.saved, name].slice(0, 3);
                          return {
                            view: { ...cur.view, saved: nextSaved },
                            savedMap: { ...cur.savedMap, [name]: cur.view.tactic },
                          };
                        });
                      }}
                      onDeleteSaved={(name) => {
                        setTacticsPreview((cur) => {
                          const nextMap = { ...cur.savedMap };
                          delete nextMap[name];
                          return {
                            view: { ...cur.view, saved: cur.view.saved.filter((s) => s !== name) },
                            savedMap: nextMap,
                          };
                        });
                      }}
                      onOpenAnalysis={() => setTacticsSubTab("lab")}
                      canUndo={tacticsHistory.past.length > 0}
                      canRedo={tacticsHistory.future.length > 0}
                      undoLabel={peekUndoLabel(tacticsHistory)}
                      redoLabel={peekRedoLabel(tacticsHistory)}
                      onUndo={handlePreviewTacticsUndo}
                      onRedo={handlePreviewTacticsRedo}
                    />
                  ) : (
                    <div className="v4-glass-panel" style={{ padding: 18, display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
                      <div>
                        <strong style={{ display: "block", marginBottom: 4 }}>
                          {tacticsSubTab === "lab"
                            ? "Tactical Analysis & Matchup Lab"
                            : tacticsSubTab === "fit"
                              ? "Roles & Squad Fit Guide"
                              : `Tactics · ${tacticsSubTab.replace(/_/g, " ")}`}
                        </strong>
                        <span className="small muted">
                          Consolidated V4 sub-section active. Phase instructions live directly inside Shape &amp; Instructions.
                        </span>
                      </div>
                      <button type="button" className="small" onClick={() => setTacticsSubTab("overview")}>
                        Back to Shape &amp; Instructions
                      </button>
                    </div>
                  )}
                </>
              ) : previewMode === "location" ? (
                <LocationPanel
                  refresh={0}
                  onChange={() => {}}
                  onPlayer={() => setEntityModal("player")}
                  previewView={locationPreview.view}
                  previewCandidates={locationPreview.candidates}
                  previewNotice={locationPreview.notice}
                  onOpenPhone={() => {
                    setPreviewPhoneOpen(true);
                    setPreviewPhoneUnread(0);
                  }}
                  onPreviewAction={(act) => {
                    if (act.kind === "talk") {
                      setPreviewChatPerson(act.person);
                    }
                    setLocationPreview((prev) => {
                      const next = applyLocationPreviewAction(prev, act);
                      if (next.notice) setToast(next.notice);
                      return next;
                    });
                  }}
                  onDismissPreviewNotice={() => setLocationPreview((prev) => ({ ...prev, notice: null }))}
                />
              ) : previewMode === "headers" ? (
                <HeadersPreview ratingScale={prefs.attrScale === "20" ? "20" : "100"} />
              ) : previewMode === "diary" ? (
                <HybridPlanner
                  view={previewAgendaView}
                  onOpenDayStartSettings={() => setPreviewMode("routines")}
                  onBook={({ date, slot, minute, kind }) => {
                    const nextId = Math.max(2000, ...diaryEntries.map((x) => x.id)) + 1;
                    const chosenKind = kind ?? "office";
                    const startMin = minute ?? (slot === "morning" ? 9 * 60 : slot === "afternoon" ? 14 * 60 : 19 * 60);
                    setDiaryEntries((prev) => [
                      ...prev,
                      makePreviewEntry({
                        id: nextId,
                        date,
                        slot,
                        minute: startMin,
                        kind: chosenKind,
                        title: chosenKind === "office" ? "Personal office work" : "Booked meeting",
                        place: "office",
                      }),
                    ]);
                    setToast(`Scheduled at ${formatClockMin(startMin)} on ${date}`);
                  }}
                  onShiftEntry={(entry, nextMinute) => {
                    setDiaryEntries((prev) =>
                      prev.map((item) =>
                        item.id === entry.id
                          ? { ...item, minute: nextMinute }
                          : item,
                      ),
                    );
                    setToast(`Moved "${entry.title}" to ${formatClockMin(nextMinute)}`);
                  }}
                  onOpen={(entry) => setToast(`${entry.title} (${entry.date} ${formatClockMin(entry.minute ?? 14 * 60)})`)}
                  onFastForward={(target, delegateIntervening) => {
                    setToast(
                      `Fast-forwarded to ${target.date} ${formatClockMin(target.minute)} (${delegateIntervening ? "assistant covered earlier meetings" : "paused at first meeting"})`,
                    );
                  }}
                />
              ) : previewMode === "jobsecurity" ? (
                <div className="panel page-panel">
                  <header className="page-head">
                    <h2 className="screen-title">Job Centre · Job Security</h2>
                    <p className="muted">Worldwide manager job security, club ratings, league form and live vacancies.</p>
                  </header>
                  <JobSecurityView
                    initialData={jobSecurityData}
                    onApply={(clubId) => {
                      setJobSecurityData((prev) => ({
                        ...prev,
                        rows: prev.rows.map((r) => (r.club_id === clubId ? { ...r, applied: true } : r)),
                      }));
                      setToast("Application submitted to club board.");
                    }}
                  />
                </div>
              ) : previewMode === "dynamics" ? (
                <DynamicsPanel
                  refresh={0}
                  onChange={() => {}}
                  initialData={SAMPLE_DYNAMICS_VIEW}
                />
              ) : previewMode === "youthcomps" ? (
                <div className="panel page-panel">
                  <header className="page-head">
                    <h2 className="screen-title">Youth Competitions</h2>
                    <p className="muted">Broadcast V4 Youth Competitions Hub — standings, fixtures, results and academy stat leaders.</p>
                  </header>
                  <YouthCompsView mode="mine" initialData={SAMPLE_YOUTH_COMPS_HUB} />
                </div>
              ) : previewMode === "routines" ? (
                <RoutineSetup
                  view={previewAgendaView}
                  onSet={(r: Routine) => setRoutineCards((prev) => patchRoutineCard(prev, r, true))}
                  onPreset={(p: Preset) => setRoutineCards((prev) => applyPresetToCards(prev, p, true))}
                  dailyBlocks={dailyBlocks}
                  onDailyBlocks={setDailyBlocks}
                  onDayStart={setDayStart}
                />
              ) : previewMode === "training" ? (
                <>
                  {pendingClashAsks.length > 0 && (
                    <div className="clash-ask-banner" role="status" data-testid="squad-clash-ask-banner">
                      {pendingClashAsks.map((ask) => (
                        <div key={`${ask.playerId}-${ask.date}`} style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12, width: "100%", flexWrap: "wrap" }}>
                          <div className="clash-ask-copy">
                            <strong>Player message · Schedule clash</strong>
                            <span>
                              <strong>{ask.playerName}</strong>: &ldquo;Boss, I already had{" "}
                              <em>
                                {ask.label} ({ask.durationHours}h, {formatClockMin(ask.startMin)}–
                                {formatClockMin(ask.startMin + ask.durationHours * 60)})
                              </em>{" "}
                              booked on {ask.date}. Can I be excused from that session, or should I cancel it?&rdquo;
                            </span>
                          </div>
                          <div className="clash-ask-actions">
                            <button
                              type="button"
                              className="small"
                              data-testid={`excuse-clash-${ask.playerId}`}
                              onClick={() =>
                                handlePreviewTrainingChange({
                                  kind: "resolve_clash",
                                  player: ask.playerId,
                                  date: ask.date,
                                  excuse: true,
                                })
                              }
                            >
                              Excuse from session
                            </button>
                            <button
                              type="button"
                              className="secondary small"
                              data-testid={`require-clash-${ask.playerId}`}
                              onClick={() =>
                                handlePreviewTrainingChange({
                                  kind: "resolve_clash",
                                  player: ask.playerId,
                                  date: ask.date,
                                  excuse: false,
                                })
                              }
                            >
                              Require training
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                  <TrainingPanel
                    refresh={0}
                    previewView={previewTrainingView}
                    onPreviewChange={handlePreviewTrainingChange}
                  />
                </>
              ) : previewMode === "inbox" ? (
                <div className="panel page-panel">
                  <InboxPanel
                    refresh={0}
                    onChange={() => {}}
                    screens={["home", "tactics", "transfers", "competitions", "training", "squad", "tables", "inbox", "staff", "club", "fixtures", "schedule", "news"]}
                    onOpen={(screen) => {
                      if (screen === "tactics") {
                        setTab("tactics");
                        setTacticsSubTab("overview");
                        setPreviewMode("tactics");
                      } else if (screen === "training") {
                        setTab("training");
                        setPreviewMode("training");
                      } else if (screen === "schedule") {
                        setPreviewMode("diary");
                      } else {
                        setTab(screen as Tab);
                        setPreviewMode("portal");
                        setToast(`Navigated from email to "${screen}".`);
                      }
                    }}
                    previewView={previewInbox}
                    onPreviewChange={handlePreviewInboxChange}
                    onPreviewInlineAction={handlePreviewInboxInlineAction}
                    initialSelectedKey={previewInboxKey}
                  />
                </div>
              ) : (
                <>
                  {toast && (
                    <div className="v4-glass-panel" style={{ marginBottom: 14, display: "flex", justifyContent: "space-between", alignItems: "center", padding: "10px 16px" }}>
                      <span className="small">{toast}</span>
                      <button type="button" className="secondary small" onClick={() => { setTab("home"); setToast(null); }}>
                        Back to PortalV4
                      </button>
                    </div>
                  )}

                  <PortalV4
                    header={SAMPLE_HEADER}
                    refresh={0}
                    onTab={(t) => {
                      setTab(t);
                      if (t === "inbox") {
                        setPreviewMode("inbox");
                        setToast(null);
                      } else if (t === "tactics") {
                        setTacticsSubTab("overview");
                        setPreviewMode("tactics");
                        setToast(null);
                      } else if (t === "training") {
                        setPreviewMode("training");
                      } else if (t !== "home") {
                        setToast(`Live V4 Backdrop switched to ${backdropForTab(t)} for "${t}". Click "Matchday →" to inspect the 3D Pre-Match Studio modal.`);
                      } else {
                        setToast(null);
                      }
                    }}
                    onChange={() => {}}
                    onOpenInboxItem={(key) => {
                      setPreviewInboxKey(key);
                      setTab("inbox");
                      setPreviewMode("inbox");
                      setToast(null);
                    }}
                    previewData={livePreviewBundle}
                    onPreviewInlineAction={handlePreviewInboxInlineAction}
                  />
                </>
              )}
            </main>
          </div>
        </div>

        {entityModal === "club" && (
          <Modal onClose={() => setEntityModal(null)} size="profile" className="v4-entity-modal">
            <V4ClubBroadcastHeader
              page={SAMPLE_CLUB_PAGE}
              preferredCaptainId={101}
              compact
              modalBleed
              actions={
                <>
                  <button type="button" className="secondary small" onClick={() => openEntityModal("league")}>
                    Premier Division ↗
                  </button>
                  <button type="button" className="secondary small">
                    ★ Following
                  </button>
                </>
              }
            />
            <Tabs
              value={modalTab}
              onChange={setModalTab}
              tabs={[
                ["overview", "Squad", 4],
                ["finances", "Finances"],
              ]}
            />
            {modalTab === "overview" ? (
              <div className="table-scroll">
                <table className="league compact">
                  <thead>
                    <tr>
                      <th>Player</th>
                      <th>Pos</th>
                      <th className="num">Age</th>
                      <th className="num">Apps</th>
                      <th className="num">G</th>
                      <th className="num">A</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(SAMPLE_CLUB_PAGE.squad as unknown as { id: number; name: string; position: string; age: number; apps: number; goals: number; assists: number }[]).map((pl) => (
                      <tr key={pl.id}>
                        <td><PlayerLink id={pl.id} name={pl.name} /></td>
                        <td><span className={`pos pos-${pl.position}`}>{pl.position}</span></td>
                        <td className="num">{pl.age}</td>
                        <td className="num">{pl.apps}</td>
                        <td className="num">{pl.goals}</td>
                        <td className="num">{pl.assists}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <div className="card">
                <p className="muted small">Transfer budget £84.5M · Bank balance £112.0M · Weekly wage budget £4.2M.</p>
              </div>
            )}
          </Modal>
        )}

        {entityModal === "league" && (
          <Modal onClose={() => setEntityModal(null)} size="profile" className="v4-entity-modal">
            <V4CompetitionBroadcastHeader
              detail={SAMPLE_COMP_DETAIL}
              leagueStats={SAMPLE_LEAGUE_STATS}
              compact
              modalBleed
              actions={
                <>
                  <button type="button" className="secondary small" onClick={() => openEntityModal("club")}>
                    Club View ↗
                  </button>
                  <button type="button" className="secondary small">
                    ★ Following
                  </button>
                </>
              }
            />
            <Tabs
              value={modalTab}
              onChange={setModalTab}
              tabs={[
                ["overview", "Table"],
                ["stats", "Leaders", SAMPLE_LEAGUE_STATS.players.length],
              ]}
              small
            />
            {modalTab === "overview" ? (
              <div className="table-scroll">
                <table className="league compact">
                  <thead>
                    <tr>
                      <th className="num">#</th>
                      <th>Club</th>
                      <th className="num">P</th>
                      <th className="num">W</th>
                      <th className="num">D</th>
                      <th className="num">L</th>
                      <th className="num">GD</th>
                      <th className="num">Pts</th>
                    </tr>
                  </thead>
                  <tbody>
                    {SAMPLE_TABLE.rows.map((r) => (
                      <tr key={r.club_id} className={r.club_id === 1 ? "me" : ""}>
                        <td className="num">{r.position}</td>
                        <td><ClubLink id={r.club_id} name={r.club} /></td>
                        <td className="num">{r.played}</td>
                        <td className="num">{r.won}</td>
                        <td className="num">{r.drawn}</td>
                        <td className="num">{r.lost}</td>
                        <td className="num">+{r.goal_difference}</td>
                        <td className="num strong">{r.points}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <div className="table-scroll">
                <table className="league compact">
                  <thead>
                    <tr>
                      <th>Player</th>
                      <th>Pos</th>
                      <th>Club</th>
                      <th className="num">Apps</th>
                      <th className="num">G/A</th>
                      <th className="num">Avg</th>
                    </tr>
                  </thead>
                  <tbody>
                    {SAMPLE_LEAGUE_STATS.players.map((l) => (
                      <tr key={l.player_id}>
                        <td><PlayerLink id={l.player_id} name={l.name} /></td>
                        <td><span className={`pos pos-${l.position}`}>{l.position}</span></td>
                        <td><ClubLink id={l.club_id} name={l.club} /></td>
                        <td className="num">{l.apps}</td>
                        <td className="num">{l.goals}G · {l.assists}A</td>
                        <td className="num strong">{l.average_rating?.toFixed(2)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </Modal>
        )}

        {entityModal === "player" && (
          <Modal onClose={() => setEntityModal(null)} size="profile" className="v3-profile-modal v4-entity-modal">
            <V4PlayerBroadcastHeader
              playerId={102}
              profile={SAMPLE_PLAYER_PROFILE}
              portrait={null}
              compact
              modalBleed
              actions={
                <>
                  <button type="button" className="secondary small">
                    Contact
                  </button>
                  <button type="button" className="secondary small">
                    Compare…
                  </button>
                  <button type="button" className="secondary small">
                    ★ Following
                  </button>
                </>
              }
            />
            <Tabs
              value={modalTab}
              onChange={setModalTab}
              tabs={[
                ["overview", "Season Stats", 35],
                ["contract", "Contract"],
              ]}
            />
            {modalTab === "overview" ? (
              <>
                <div className="table-scroll">
                  <table className="league compact">
                    <thead>
                      <tr>
                        <th>Competition</th>
                        <th className="num">Apps</th>
                        <th className="num">Mins</th>
                        <th className="num">Goals</th>
                        <th className="num">Assists</th>
                        <th className="num">Avg</th>
                      </tr>
                    </thead>
                    <tbody>
                      {SAMPLE_PLAYER_PROFILE.season.map((s) => (
                        <tr key={s.competition_id}>
                          <td>{s.competition}</td>
                          <td className="num">{s.apps} ({s.starts})</td>
                          <td className="num">{s.minutes}</td>
                          <td className="num">{s.goals}</td>
                          <td className="num">{s.assists}</td>
                          <td className="num strong">{s.average_rating?.toFixed(2)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                {prefs.showNpcSchedule && (
                  <PlayerDayScheduleCard
                    playerName="Bukayo Vance"
                    dateLabel="Sat 14 Mar"
                    blocks={vanceScheduleBlocks}
                    onResolveClash={(excuse) =>
                      handlePreviewTrainingChange({
                        kind: "resolve_clash",
                        player: 102,
                        date: PREVIEW_START_DATE,
                        excuse,
                      })
                    }
                  />
                )}
              </>
            ) : (
              <div className="card">
                <p className="muted small">Full Time · £295,000 / wk · Expires 30 Jun 2029 · Est. Cost £128M.</p>
              </div>
            )}
          </Modal>
        )}

        {(entityModal === "matchPreview" || entityModal === "matchPlayed") && (() => {
          const isPlayed = entityModal === "matchPlayed";
          const sampleMd: MatchDetails = {
            fixture: {
              ...SAMPLE_FIXTURE,
              home: "Chelsea",
              home_kit: { primary: "#034694", secondary: "#ffffff", pattern: "plain", crest: 101, code: "CHE" },
              away: "Liverpool",
              away_kit: { primary: "#c8102e", secondary: "#f6eb61", pattern: "plain", crest: 202, code: "LIV" },
              venue: "Stamford Bridge",
              round_name: "Matchweek 2",
              kickoff: "12:30",
              home_goals: isPlayed ? 2 : null,
              away_goals: isPlayed ? 1 : null,
              attendance: isPlayed ? 40182 : null,
              away_attendance: isPlayed ? 3000 : null,
            },
            played: isPlayed,
            competition: "Premier League",
            day: "Sat 29 Aug 2026",
            kickoff: "12:30",
            kickoff_note: "Moved to 12:30 for television",
            venue: "Stamford Bridge",
            capacity: 40343,
            days_away: 0,
            conditions: {
              weather: "clear",
              weather_label: "Clear",
              temperature: 14,
              pitch: 84,
              pitch_label: "Good (84%)",
              referee: 1,
              referee_name: "Michael Oliver",
              referee_strictness: 58,
              referee_type: "Fair",
              referee_style: { whistle: 55, advantage: 68, consistency: 82, accuracy: 86, home_bias: 50 },
              advice: [
                "A good surface rewards short passing and quick combinations through midfield.",
                "Moderate refereeing — firm challenges are fair game, though late tackles will draw cards.",
              ],
            },
            forecast_confidence: 100,
            referee_known: true,
            half_time: isPlayed ? [1, 0] : null,
            goals: isPlayed
              ? [
                  { minute: 23, stoppage: 0, team: 0, player_id: 102, player: "Cole Palmer", assist_id: 103, assist: "Enzo Fernández", penalty: false, own_goal: false, score: [1, 0] },
                  { minute: 61, stoppage: 0, team: 1, player_id: 201, player: "Mohamed Salah", assist_id: 202, assist: "Dominik Szoboszlai", penalty: false, own_goal: false, score: [1, 1] },
                  { minute: 84, stoppage: 0, team: 0, player_id: 104, player: "João Pedro", assist_id: 102, assist: "Cole Palmer", penalty: false, own_goal: false, score: [2, 1] },
                ]
              : [],
            events: isPlayed
              ? [
                  { minute: 41, team: 1, kind: "yellow", player_id: 203, player: "Alexis Mac Allister", other_id: null, other: null },
                  { minute: 72, team: 0, kind: "sub", player_id: 105, player: "Pedro Neto", other_id: 106, other: "Estêvão" },
                ]
              : [],
            stats: isPlayed
              ? [
                  { possession: 54, shots: 15, on_target: 6, xg: 1.94, passes: 512, pass_pct: 87, tackles: 18, fouls: 10, corners: 7 },
                  { possession: 46, shots: 11, on_target: 4, xg: 1.18, passes: 438, pass_pct: 83, tackles: 15, fouls: 13, corners: 4 },
                ]
              : null,
            cards: [[1, 0], [2, 0]],
            formations: ["4-3-3", "4-2-3-1"],
            lineups: isPlayed
              ? [
                  [
                    { id: 101, name: "Robert Sánchez", number: 1, position: "GK", started: true, minutes: 90, rating: 7.1, goals: 0, assists: 0, yellow: false, red: false, on: null, off: null, team: 0 },
                    { id: 102, name: "Cole Palmer", number: 10, position: "RW", started: true, minutes: 90, rating: 8.6, goals: 1, assists: 1, yellow: false, red: false, on: null, off: null, team: 0 },
                    { id: 103, name: "Enzo Fernández", number: 8, position: "CM", started: true, minutes: 90, rating: 7.8, goals: 0, assists: 1, yellow: false, red: false, on: null, off: null, team: 0 },
                    { id: 104, name: "João Pedro", number: 9, position: "ST", started: true, minutes: 90, rating: 7.9, goals: 1, assists: 0, yellow: false, red: false, on: null, off: null, team: 0 },
                    { id: 106, name: "Estêvão", number: 41, position: "RW", started: false, minutes: 18, rating: 6.9, goals: 0, assists: 0, yellow: false, red: false, on: 72, off: null, team: 0 },
                  ],
                  [
                    { id: 200, name: "Alisson Becker", number: 1, position: "GK", started: true, minutes: 90, rating: 6.8, goals: 0, assists: 0, yellow: false, red: false, on: null, off: null, team: 1 },
                    { id: 201, name: "Mohamed Salah", number: 11, position: "RW", started: true, minutes: 90, rating: 7.6, goals: 1, assists: 0, yellow: false, red: false, on: null, off: null, team: 1 },
                    { id: 202, name: "Dominik Szoboszlai", number: 8, position: "AM", started: true, minutes: 90, rating: 7.2, goals: 0, assists: 1, yellow: false, red: false, on: null, off: null, team: 1 },
                    { id: 203, name: "Alexis Mac Allister", number: 10, position: "CM", started: true, minutes: 90, rating: 6.3, goals: 0, assists: 0, yellow: true, red: false, on: null, off: null, team: 1 },
                  ],
                ]
              : [[], []],
            player_of_match: isPlayed
              ? { id: 102, name: "Cole Palmer", number: 10, position: "RW", started: true, minutes: 90, rating: 8.6, goals: 1, assists: 1, yellow: false, red: false, on: null, off: null, team: 0 }
              : null,
            standing: [
              { position: 8, played: 1, points: 3, goals_for: 1, goals_against: 0, form: "W" },
              { position: 2, played: 1, points: 3, goals_for: 3, goals_against: 0, form: "W" },
            ],
            meetings: [
              { fixture_id: 901, date: "2026-05-03", competition_id: 1, intl_key: null, competition: "Premier League", home_id: 1, home: "Chelsea", away_id: 2, away: "Liverpool", home_goals: 2, away_goals: 1 },
              { fixture_id: 902, date: "2025-10-19", competition_id: 1, intl_key: null, competition: "Premier League", home_id: 2, home: "Liverpool", away_id: 1, away: "Chelsea", home_goals: 1, away_goals: 1 },
            ],
            scorers: [
              [{ id: 104, name: "João Pedro", goals: 1, assists: 0 }],
              [
                { id: 204, name: "Alexander Isak", goals: 1, assists: 0 },
                { id: 205, name: "Florian Wirtz", goals: 1, assists: 1 },
                { id: 201, name: "Mohamed Salah", goals: 1, assists: 0 },
              ],
            ],
            absent: [
              [
                { id: 107, name: "Levi Colwill", reason: "Injured (~2 wk)" },
                { id: 108, name: "Pedro Neto", reason: "Injured (~1 wk)" },
              ],
              [],
            ],
            notes: [],
          };
          return (
            <Modal
              onClose={() => setEntityModal(null)}
              size="wide"
              className="md-dialog"
              title={isPlayed ? "Chelsea 2–1 Liverpool" : "Chelsea v Liverpool"}
            >
              <MatchDetailsContent
                d={sampleMd}
                view={mdView}
                onView={setMdView}
                onSelectFixture={() => {}}
              />
            </Modal>
          );
        })()}

        {entityModal === "pitch" && (() => {
          const previewSlots = [
            { position: "GK" as const, role: "sk" as const, x: 0.06, y: 0.5 },
            { position: "LB" as const, role: "fb" as const, x: 0.24, y: 0.14 },
            { position: "CB" as const, role: "cb" as const, x: 0.22, y: 0.38 },
            { position: "CB" as const, role: "cb" as const, x: 0.22, y: 0.62 },
            { position: "RB" as const, role: "fb" as const, x: 0.24, y: 0.86 },
            { position: "DM" as const, role: "dm" as const, x: 0.42, y: 0.5 },
            { position: "CM" as const, role: "cm" as const, x: 0.52, y: 0.3 },
            { position: "CM" as const, role: "cm" as const, x: 0.52, y: 0.7 },
            { position: "LW" as const, role: "w" as const, x: 0.74, y: 0.18 },
            { position: "ST" as const, role: "cf" as const, x: 0.78, y: 0.5 },
            { position: "RW" as const, role: "w" as const, x: 0.74, y: 0.82 },
          ];
          const names: [number, string, number, number, number][] = [
            [1, "Robert Sánchez", 1, 0.96, 0],
            [2, "Marc Cucurella", 3, 0.88, 0],
            [3, "Wesley Fofana", 29, 0.91, 0],
            [4, "Trevoh Chalobah", 23, 0.94, 0],
            [5, "Reece James", 24, 0.68, 0],
            [6, "Moisés Caicedo", 25, 0.92, 0],
            [7, "Enzo Fernández", 8, 0.90, 0],
            [8, "Cole Palmer", 10, 0.95, 0],
            [9, "Alejandro Garnacho", 17, 0.89, 0],
            [10, "João Pedro", 9, 0.93, 0],
            [11, "Estêvão", 41, 0.87, 5],
          ];
          const sqMap = new Map<number, SquadRow>(
            names.map(([id, name, number, condition, injury_days]) => [
              id,
              {
                id,
                name,
                number,
                position: "CM",
                other_positions: [],
                age: 24,
                ability: 84,
                potential_hint: "",
                freshness: "fresh",
                condition,
                injury_days,
                suspended: 0,
                yellows: 0,
                apps: 12,
                goals: 2,
                assists: 2,
                average_rating: 7.3,
                wage: 120000,
                contract_expires: "2030-06-30",
                youth: false,
                value: 45000000,
                listed: false,
                loan_listed: false,
                loan_from: null,
                loaned_to: null,
                release_clause: null,
                leaving: false,
              },
            ]),
          );
          return (
            <Modal onClose={() => setEntityModal(null)} size="wide" title="Team Overview · Starting XI Pitch">
              <div style={{ width: "100%", maxWidth: 660, margin: "0 auto" }}>
                <OverviewPitch
                  formation="4-3-3"
                  kit={{ primary: "#034694", secondary: "#ffffff", pattern: "plain", crest: 101, code: "CHE" }}
                  slots={previewSlots}
                  lineup={names.map((n) => n[0])}
                  squadById={sqMap}
                  onPlayer={() => {}}
                  onEmptySlot={() => {}}
                />
              </div>
            </Modal>
          );
        })()}

        {preMatchOpen && (
          <PreMatch
            fixture={SAMPLE_FIXTURE}
            header={SAMPLE_HEADER}
            busy={null}
            initialForecast={SAMPLE_PREMATCH_FORECAST}
            initialMd={null}
            onPlay={(watch) => {
              setPreMatchOpen(false);
              if (watch) {
                setLiveCinemaOpen(true);
              }
            }}
            onTactics={() => {
              setPreMatchOpen(false);
              setTab("tactics");
            }}
            onClose={() => setPreMatchOpen(false)}
          />
        )}

        {liveCinemaOpen && (
          <Ft12PreviewDemo
            initialTab="matchday"
            cinemaFullscreen
            onExitCinema={() => setLiveCinemaOpen(false)}
          />
        )}

        {optionsOpen && <OptionsDialog onClose={() => setOptionsOpen(false)} />}

        {/* Unified Bottom-Right Notification Stack (Option 1) */}
        <BottomRightStack compactBottom>
          {toast && (
            <div
              key={toastSeq}
              className={`step-note${/warning:/i.test(toast) ? " is-warn" : ""}`}
              role="status"
              onMouseEnter={() => setToastHovered(true)}
              onMouseLeave={() => setToastHovered(false)}
            >
              <div style={{ display: "grid", gap: 6, flex: 1, minWidth: 0 }}>
                <span>{toast}</span>
              </div>
              <button
                type="button"
                className="link small"
                onClick={() => setToast(null)}
                aria-label="Dismiss notification"
              >
                ×
              </button>
            </div>
          )}
          {previewVipToast && (() => {
            const vip = previewVipToast.arrival;
            const copy = formatVipAlertCopy(vip);
            return (
              <div
                key={`prev-vip-${previewVipToast.seq}`}
                className="step-note is-vip"
                role="status"
                aria-label={`VIP arrival notification: ${vip.name}`}
              >
                <ChatFace who={vip.who} name={vip.name} size={38} reaction={null} link={false} />
                <div style={{ display: "grid", gap: 5, flex: 1, minWidth: 0 }}>
                  <span className="step-note-vip-kicker">Assistant · VIP Arrival</span>
                  <strong>{copy.title}</strong>
                  <span className="step-note-vip-sub">{copy.body}</span>
                  <div className="row tight" style={{ flexWrap: "wrap", marginTop: 2 }}>
                    {vip.same_place ? (
                      <button
                        type="button"
                        className="small"
                        onClick={() => {
                          setPreviewVipToast(null);
                          const person = locationPreview.view.here.find(
                            (p) => p.who.kind === vip.who.kind && ("id" in p.who && "id" in vip.who ? p.who.id === vip.who.id : true),
                          );
                          setPreviewChatPerson(
                            person ?? {
                              who: vip.who,
                              name: vip.name,
                              role: vip.role,
                              short_role: vip.role,
                              group: "Visitors at the training ground",
                              group_order: 0,
                              doing: vip.doing,
                              injured: false,
                              walk_in: true,
                              spoken: false,
                            },
                          );
                        }}
                      >
                        {copy.primaryActionLabel}
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="small"
                        onClick={() => {
                          setPreviewVipToast(null);
                          setLocationPreview((prev) => applyLocationPreviewAction(prev, { kind: "go", place: vip.place }));
                          setTab("location");
                          setPreviewMode("location");
                        }}
                      >
                        {copy.primaryActionLabel}
                      </button>
                    )}
                    <button
                      type="button"
                      className="secondary small"
                      onClick={() => {
                        setPreviewVipToast(null);
                        setPreviewPhoneOpen(true);
                        setPreviewPhoneUnread(0);
                      }}
                    >
                      Open Phone
                    </button>
                  </div>
                </div>
                <button
                  type="button"
                  className="link small"
                  aria-label="Dismiss VIP notification"
                  onClick={() => {
                    dismissVipArrival(vip.id);
                    setPreviewVipToast(null);
                  }}
                >
                  ×
                </button>
              </div>
            );
          })()}
          <button
            ref={phoneDrag.ref}
            type="button"
            data-testid="phone-fab-button"
            className={`phone-fab${phoneDrag.isFloating ? " is-floating" : ""}${phoneDrag.isDragging ? " is-dragging" : ""}`}
            style={phoneDrag.style}
            onPointerDown={phoneDrag.onPointerDown}
            onPointerMove={phoneDrag.onPointerMove}
            onPointerUp={phoneDrag.onPointerUp}
            onPointerCancel={phoneDrag.onPointerCancel}
            onClick={() => {
              if (phoneDrag.consumeSuppressedClick()) return;
              setPreviewPhoneOpen((o) => !o);
              setPreviewPhoneUnread(0);
            }}
            aria-label={`Open Phone (${previewPhoneUnread} unread)`}
            title="Open Phone · Drag to move anywhere on screen"
          >
            <span aria-hidden="true">📱</span>
            <span>Phone</span>
            {previewPhoneUnread > 0 && <span className="phone-badge">{previewPhoneUnread}</span>}
          </button>
        </BottomRightStack>

        {previewPhoneOpen && (
          <Modal title="Phone · KickChat" onClose={() => setPreviewPhoneOpen(false)}>
            <div style={{ display: "grid", gap: 10 }}>
              {previewPhoneMessages.map((m) => (
                <div
                  key={m.id}
                  style={{
                    display: "grid",
                    gridTemplateColumns: "38px minmax(0, 1fr)",
                    gap: 10,
                    alignItems: "start",
                    padding: "10px 12px",
                    borderRadius: 8,
                    border: "1px solid var(--border)",
                    background: "var(--surface-2)",
                  }}
                >
                  <ChatFace who={m.fromWho} name={m.fromName} size={36} reaction={null} link={false} />
                  <div style={{ display: "grid", gap: 3 }}>
                    <div style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
                      <strong>{m.fromName}</strong>
                      <span className="small muted">{m.clock}</span>
                    </div>
                    <span className="small muted">{m.role}</span>
                    <p style={{ margin: "4px 0 0", fontSize: 13, lineHeight: 1.45 }}>{m.text}</p>
                  </div>
                </div>
              ))}
            </div>
          </Modal>
        )}

        {previewChatPerson && (
          <Modal
            title={`${previewChatPerson.name} · ${previewChatPerson.short_role || previewChatPerson.role}`}
            onClose={() => setPreviewChatPerson(null)}
            footer={
              <button type="button" className="secondary" onClick={() => setPreviewChatPerson(null)}>
                End the conversation
              </button>
            }
          >
            <div style={{ display: "grid", gap: 14 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                <ChatFace who={previewChatPerson.who} name={previewChatPerson.name} size={46} reaction={1} link={false} />
                <div>
                  <strong style={{ fontSize: 16 }}>{previewChatPerson.name}</strong>
                  <div className="small muted">
                    {previewChatPerson.role} · Face to face · {locationPreview.view.places.find((p) => p.place === locationPreview.view.now.place)?.title}
                  </div>
                </div>
              </div>
              <div className="turns" style={{ maxHeight: 320, overflow: "auto", padding: 12, borderRadius: 8, border: "1px solid var(--border)", background: "var(--surface-2)" }}>
                <div className="turn them">
                  <ChatFace who={previewChatPerson.who} name={previewChatPerson.name} size={32} reaction={0} link={false} />
                  <div className="turn-col">
                    <span className="turn-speaker">
                      {resolveTurnSpeakerName(
                        { user: false, speaker: null },
                        { withName: previewChatPerson.name, userName: SAMPLE_HEADER.person_name },
                      )}
                    </span>
                    <div className="bubble">Come in. What&apos;s on your mind?</div>
                  </div>
                </div>
                <div className="turn me">
                  <div className="turn-col">
                    <span className="turn-speaker">
                      {resolveTurnSpeakerName(
                        { user: true, speaker: null },
                        { withName: previewChatPerson.name, userName: SAMPLE_HEADER.person_name },
                      )}
                    </span>
                    <div className="bubble">Good morning — glad you could drop by the training ground today.</div>
                  </div>
                  <ChatFace who={{ kind: "user" }} name={SAMPLE_HEADER.person_name ?? "Alex Mercer"} size={32} reaction={null} link={false} />
                </div>
                <div className="turn them">
                  <ChatFace who={previewChatPerson.who} name={previewChatPerson.name} size={32} reaction={1} link={false} />
                  <div className="turn-col">
                    <span className="turn-speaker">
                      {resolveTurnSpeakerName(
                        { user: false, speaker: null },
                        { withName: previewChatPerson.name, userName: SAMPLE_HEADER.person_name },
                      )}
                    </span>
                    <div className="bubble">
                      Good to see the squad working sharply ahead of the weekend fixture. Keep me posted on fitness.
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </Modal>
        )}
      </CareerModuleProvider>
    </GameNavProvider>
  );
}
