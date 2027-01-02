import type { MatchListener, MatchPeople, MatchWord } from "./types";
import { decodePlayed, decodeTrack, type WireTrack, type WirePlayed, type WireSaved } from "./replayCodec";
import { invoke } from "@tauri-apps/api/core";
import { trackDownload } from "./ui/downloads";
import type {
  LastMatchState,
  SavedMatchInfo,
  WhistleAct,
  WhistleOffer,
  WhistleReply,
  ConfrontReply,
  ConfrontTarget,
  ConfrontView,
  AiConfig,
  AiSettings,
  AiStage,
  AiAllocation,
  AiResources,
  AiTest,
  Approach,
  Knowledge,
  Person,
  TalkKind,
  TalkSummary,
  TalkView,
  Who,
  Advanced,
  CareerBootstrap,
  CareerHeader,
  ClubDetail,
  ClubRow,
  CompetitionRow,
  CupView,
  FinanceView,
  FixtureRow,
  MatchDetails,
  HistoryView,
  Id,
  Loaded,
  Message,
  PlayerDetail,
  SaveInfo,
  SquadRow,
  TableView,
  Tactic,
  TacticView,
  YouthTeamConfig,
  WorkshopEntry,
  WorldSummary,
  Answer,
  Cell,
  CsvImport,
  Issue,
  MergeMode,
  MergeReport,
  EditResult,
  EditorInfo,
  Grid,
  MarketPlayer,
  MarketView,
  Offer,
  PackImport,
  Prospect,
  Search,
  Table,
  RoleAction,
  RoleView,
  Seat,
  SeatOptions,
  ImageConfig,
  ImageSettings,
  PortraitSubject,
  QueueStatus,
  Catalogue,
  LeagueStats,
  LiveChunk,
  LiveSnapshot,
  Shout,
  TalkPhase,
  TeamTalkReply,
  GuestOption,
  GuestReply,
  BenchPerson,
  BenchReply,
  BenchAsk,
  ColourMoment,
  LiveStart,
  MatchCommand,
  PlayerProfile,
  TrainingChange,
  TrainingView,
  LabView,
  OppositionReport,
  TestReport,
  SetPieceAdvice,
  AnalysisView,
} from "./types";
import type { CalendarView, CommercialAction, CommercialView, Companies, CompanyAction, NewsFeed } from "./officeTypes";

/** True when running inside the desktop app rather than a plain browser. */
export const inDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const api = {
  generateWorld: (seed: number | null) => invoke<WorldSummary>("generate_world", { seed }),
  loadMainDatabase: () => invoke<WorldSummary>("load_main_database"),
  /** The world already loaded in the game (after the window is reloaded). */
  worldSummary: () => invoke<WorldSummary>("world_summary"),
  listSaves: () => invoke<SaveInfo[]>("list_saves"),
  loadSave: (path: string) => invoke<Loaded>("load_save", { path }),
  competitions: () => invoke<CompetitionRow[]>("competitions"),
  leagueClubs: (competitionId: Id) => invoke<ClubRow[]>("league_clubs", { competitionId }),
  clubDetail: (clubId: Id) => invoke<ClubDetail>("club_detail", { clubId }),
  playerDetail: (playerId: Id) => invoke<PlayerDetail>("player_detail", { playerId }),

  newCareer: (clubId: Id, seat: Seat) => invoke<CareerHeader>("new_career", { clubId, seat }),
  seatOptions: (clubId: Id) => invoke<SeatOptions>("seat_options", { clubId }),
  roleView: () => invoke<RoleView>("role_view"),
  roleAction: (action: RoleAction) => invoke<{ message: string; view: RoleView }>("role_action", { action }),
  imageSettings: () => invoke<ImageSettings>("image_settings"),
  imageSave: (config: ImageConfig) => invoke<ImageSettings>("image_save", { config }),
  imageUnload: () => invoke<ImageSettings>("image_unload"),
  imageTest: () => invoke<string>("image_test"),
  imageSetKey: (provider: string, key: string) => invoke<ImageSettings>("image_set_key", { provider, key }),
  imageClearKey: (provider: string) => invoke<ImageSettings>("image_clear_key", { provider }),
  imageInstall: (model: string) => trackDownload(`Image model: ${model}`, "ai", invoke<void>("image_install", { model })),
  imageFastInstall: (model: string) => trackDownload(`Fast mode for ${model}`, "ai", invoke<void>("image_fast_install", { model })),
  imageDelete: (model: string) => invoke<ImageSettings>("image_delete", { model }),
  portraitGet: (subject: PortraitSubject) => invoke<string | null>("portrait_get", { subject }),
  portraitsStart: () => invoke<QueueStatus>("portraits_start"),
  portraitsStop: () => invoke<void>("portraits_stop"),
  portraitsStatus: () => invoke<QueueStatus>("portraits_status"),
  careerHeader: () => invoke<CareerHeader>("career_header"),
  advance: () => invoke<Advanced>("advance"),
  playMatch: (watch: boolean) => invoke<WirePlayed>("play_match", { watch }).then(decodePlayed),
  playIntlMatch: (watch: boolean) => invoke<WirePlayed>("play_intl_match", { watch }).then(decodePlayed),
  lastMatch: () => invoke<WirePlayed | null>("last_match").then(m => m && decodePlayed(m)),
  matchStart: () => invoke<LiveStart>("match_start"),
  matchStep: (seconds: number) => invoke<WireTrack<LiveChunk>>("match_step", { seconds }).then(decodeTrack<LiveChunk>),
  matchCommand: (command: MatchCommand) => invoke<{ line: string; snapshot: LiveSnapshot }>("match_command", { command }),
  matchFinish: () => invoke<WirePlayed>("match_finish").then(decodePlayed),
  savedMatchState: () => invoke<LastMatchState>("saved_match_state"),
  savedMatchSave: (title: string | null = null) => invoke<SavedMatchInfo>("saved_match_save", { title }),
  savedMatches: () => invoke<SavedMatchInfo[]>("saved_matches"),
  savedMatchOpen: (id: string) => invoke<WireSaved>("saved_match_open", { id }).then(m => ({ ...m, played: decodePlayed(m.played) })),
  savedMatchRename: (id: string, title: string) => invoke<SavedMatchInfo>("saved_match_rename", { id, title }),
  savedMatchDelete: (id: string) => invoke<void>("saved_match_delete", { id }),
  matchPeople: () => invoke<MatchPeople>("match_people"),
  matchWord: (listener: MatchListener, text: string, atFrame?: number) =>
    invoke<MatchWord>("match_word", { listener, text, atFrame: atFrame ?? null }),
  /** A team talk line; `apply` makes it take effect (once per audience and talk). */
  matchTalk: (phase: TalkPhase, player: Id | null, text: string, shout: Shout | null, apply: boolean, history: [boolean, string][], atFrame?: number) =>
    invoke<TeamTalkReply>("match_talk", { phase, player, text, shout, apply, history, atFrame: atFrame ?? null }),
  /** Ask the captain, a senior player or a coach to speak to the team (once per break). */
  matchTalkGuest: (phase: TalkPhase, who: Who) => invoke<GuestReply>("match_talk_guest", { phase, who }),
  /** Full-time actions switched on, and which are done. */
  matchWhistleOffers: () => invoke<WhistleOffer[]>("match_whistle_offers"),
  /** Do a full-time action (shake hands, thank the crowd, complain to the referee...), with optional words. */
  matchWhistle: (act: WhistleAct, text: string) => invoke<WhistleReply>("match_whistle", { act, text }),
  /** Who the manager can turn to on the touchline, and his record in this match. */
  matchConfrontView: () => invoke<ConfrontView>("match_confront_view"),
  /** Turn to an official, the other bench, the fans or the ball boys, with an approach and optional words. */
  matchConfront: (target: ConfrontTarget, approach: string, text: string) => invoke<ConfrontReply>("match_confront", { target, approach, text }),
  /** How each player of the manager's matchday squad feels now, -1 to 1. */
  talkFeelings: () => invoke<[Id, number][]>("talk_feelings"),
  /** How words sound by the rules of the game, at once and without the AI. */
  talkTone: (text: string) => invoke<Shout>("talk_tone", { text }),
  /** Who could speak to the team in a team talk. */
  talkGuests: () => invoke<GuestOption[]>("talk_guests"),
  /** Staff and substitutes on the bench right now. */
  benchView: () => invoke<BenchPerson[]>("bench_view"),
  /** A word with someone on the bench: advice, warm up, are you ready, a word before going on. */
  benchTalk: (who: Who, text: string, shout: Shout | null, askAs: BenchAsk | null, history: [boolean, string][], atFrame?: number) =>
    invoke<BenchReply>("bench_talk", { who, text, shout, askAs, history, atFrame: atFrame ?? null }),
  /** A line or two of colour from the commentary team (empty when the AI is off). */
  matchColour: (moment: ColourMoment) => invoke<{ lines: { speaker: string | null; text: string }[]; ai_note: string | null }>("match_colour", { moment }),
  tacticsCatalogue: () => invoke<Catalogue>("tactics_catalogue"),
  leagueStats: (competitionId: Id) => invoke<LeagueStats | null>("league_stats", { competitionId }),
  playerProfile: (playerId: Id) => invoke<PlayerProfile | null>("player_profile", { playerId }),
  squad: (clubId?: Id, team?: "senior" | "reserve" | "youth") => invoke<SquadRow[]>("squad", { clubId: clubId ?? null, team: team ?? null }),
  tacticView: (team?: "senior" | "reserve" | "youth") => invoke<TacticView>("tactic_view", { team: team ?? null }),
  setTactic: (tactic: Tactic, team?: "senior" | "reserve" | "youth") => invoke<TacticView>("set_tactic", { tactic, team: team ?? null }),
  savedTactic: (action: "save" | "load" | "delete", name: string, team?: "senior" | "reserve" | "youth") =>
    invoke<TacticView>("saved_tactic", { action, name, team: team ?? null }),
  savedTacticGet: (name: string) => invoke<Tactic>("saved_tactic_get", { name }),
  tacticsLab: () => invoke<LabView>("tactics_lab_view"),
  oppositionReport: (clubId: Id) => invoke<OppositionReport | null>("opposition_report", { clubId }),
  delegateOpposition: (on: boolean) => invoke<LabView>("delegate_opposition", { on }),
  tacticTest: (runs: number) => invoke<TestReport>("tactic_test", { runs }),
  setPieceAdvice: () => invoke<SetPieceAdvice>("set_piece_advice"),
  tacticExport: (name: string, team?: "senior" | "reserve" | "youth") => invoke<string>("tactic_export", { name, team: team ?? null }),
  tacticImport: (text: string, team?: "senior" | "reserve" | "youth") => invoke<TacticView>("tactic_import", { text, team: team ?? null }),
  youthTeamConfig: (team: "reserve" | "youth") => invoke<YouthTeamConfig>("youth_team_config", { team }),
  /** The tactics pack: role library, share codes, left/right versions, head-to-head, counter builder, clips. */
  tacticsPlus: <T = unknown>(action: string, args?: Record<string, unknown>) => invoke<T>("tactics_plus", { action, args: args ?? null }),
  workshopList: () => invoke<WorkshopEntry[]>("workshop_list"),
  workshopSave: (name: string, description: string, tags: string[], code: string) => invoke<WorkshopEntry[]>("workshop_save", { name, description, tags, code }),
  workshopDelete: (id: string) => invoke<WorkshopEntry[]>("workshop_delete", { id }),
  promiseRole: (playerId: Id, role: string) => invoke<string>("promise_role", { playerId, role }),
  matchAnalysis: () => invoke<AnalysisView>("match_analysis"),
  trainingView: (team?: "senior" | "reserve" | "youth", maxDays?: number) =>
    invoke<TrainingView>("training_view", { team: team ?? null, maxDays: maxDays ?? null }),
  careerBootstrap: () => invoke<CareerBootstrap>("career_bootstrap"),
  trainingChange: (change: TrainingChange, team?: "senior" | "reserve" | "youth") =>
    invoke<TrainingView>("training_change", { change, team: team ?? null }),
  leagueTable: (competitionId: Id) => invoke<TableView | null>("league_table", { competitionId }),
  competitionFixtures: (competitionId: Id) => invoke<FixtureRow[]>("competition_fixtures", { competitionId }),
  matchDetails: (fixture: number) => invoke<MatchDetails>("match_details", { fixture }),
  intlMatchDetails: (fixture: number) => invoke<MatchDetails>("intl_match_details", { fixture }),
  clubFixtures: (clubId?: Id) => invoke<FixtureRow[]>("club_fixtures", { clubId: clubId ?? null }),
  cups: (nation?: string | null) => invoke<CupView[]>("cups", { nation: nation ?? null }),
  finances: () => invoke<FinanceView>("finances"),
  setTicketPrice: (price: number) => invoke<FinanceView>("set_ticket_price", { price }),
  setWageBudget: (weekly: number) => invoke<FinanceView>("set_wage_budget", { weekly }),
  invest: (amount: number) => invoke<FinanceView>("invest", { amount }),
  hireManager: (staffId: Id) => invoke<FinanceView>("hire_manager", { staffId }),
  inbox: () => invoke<Message[]>("inbox"),
  markRead: (id: number | null) => invoke<void>("mark_read", { id }),
  history: () => invoke<HistoryView[]>("history"),
  saveCareer: () => invoke<void>("save_career"),
  /** Closes the career; `save` false leaves the save files as they are. */
  closeCareer: async (save = true) => {
    const res = await invoke<void>("close_career", { save });
    import("./ui/PlayerHighlightStore").then((m) => m.clearPlayerHighlights()).catch(() => {});
    return res;
  },

  marketView: () => invoke<MarketView>("market_view"),
  marketSearch: (search: Search) => invoke<MarketPlayer[]>("market_search", { search }),
  prospect: (playerId: Id) => invoke<Prospect>("prospect", { playerId }),
  makeOffer: async (playerId: Id, loan: boolean, offer: Offer) => {
    const res = await invoke<MarketView>("make_offer", { playerId, loan, offer });
    import("./ui/PlayerHighlightStore").then((m) => m.refreshPlayerHighlights()).catch(() => {});
    return res;
  },
  reviseOffer: (dealId: number, offer: Offer) => invoke<MarketView>("revise_offer", { dealId, offer }),
  acceptCounter: (dealId: number) => invoke<MarketView>("accept_counter", { dealId }),
  confirmLoan: (dealId: number) => invoke<MarketView>("confirm_loan", { dealId }),
  withdrawDeal: async (dealId: number) => {
    const res = await invoke<MarketView>("withdraw_deal", { dealId });
    import("./ui/PlayerHighlightStore").then((m) => m.refreshPlayerHighlights()).catch(() => {});
    return res;
  },
  answerBid: (dealId: number, answer: Answer, fee: number | null) => invoke<MarketView>("answer_bid", { dealId, answer, fee }),
  setListing: (playerId: Id, transfer: boolean, loan: boolean) => invoke<void>("set_listing", { playerId, transfer, loan }),
  releasePlayer: (playerId: Id) => invoke<number>("release_player", { playerId }),
  exerciseOption: (playerId: Id) => invoke<void>("exercise_option", { playerId }),
  scoutPlayer: async (playerId: Id) => {
    const res = await invoke<string>("scout_player", { playerId });
    import("./ui/PlayerHighlightStore").then((m) => m.refreshPlayerHighlights()).catch(() => {});
    return res;
  },
  toggleShortlist: async (playerId: Id) => {
    const res = await invoke<void>("toggle_shortlist", { playerId });
    import("./ui/PlayerHighlightStore").then((m) => m.refreshPlayerHighlights()).catch(() => {});
    return res;
  },
  setPlayerSquad: (playerId: Id, team: "senior" | "reserve" | "youth") =>
    invoke<string>("set_player_squad", { playerId, team }),
  processingCalendarView: () =>
    invoke<import("./screens/career/ProcessingCalendarOverlay").ProcessingCalendarView>("processing_calendar_view"),
  setTransferBudget: (amount: number) => invoke<FinanceView>("set_transfer_budget", { amount }),

  editorInfo: () => invoke<EditorInfo>("editor_info"),
  editorColumns: (table: Table) => invoke<string[]>("editor_columns", { table }),
  editorGrid: (table: Table, columns: string[], filter: string | null, offset: number, limit: number, sortBy?: string | null, sortDesc?: boolean) =>
    invoke<Grid>("editor_grid", { table, columns, filter, offset, limit, sortBy: sortBy ?? null, sortDesc: !!sortDesc }),
  editorAdd: (table: Table) => invoke<Id>("editor_add", { table }),
  editorDuplicate: (table: Table, id: Id) => invoke<Id>("editor_duplicate", { table, id }),
  editorRecord: (table: Table, id: Id) => invoke<Record<string, unknown>>("editor_record", { table, id }),
  editorUpdate: (table: Table, id: Id, changes: [string, Cell][]) => invoke<EditResult>("editor_update", { table, id, changes }),
  editorGenerate: (action: string, id: Id) => invoke<string>("editor_generate", { action, id }),
  editorSave: () => invoke<void>("editor_save"),
  exportPack: (table: Table | null) => invoke<string | null>("export_pack", { table }),
  importPack: () => invoke<PackImport | null>("import_pack"),
  importCsv: (table: Table) => invoke<CsvImport | null>("import_csv", { table }),
  mergePack: (mode: MergeMode) => invoke<MergeReport | null>("merge_pack", { mode }),
  editorReport: () => invoke<Issue[]>("editor_report"),
  competitionDetail: (competitionId: Id | null, intlKey: string | null) =>
    invoke<import("./types").CompetitionDetail>("competition_detail", { competitionId, intlKey }),
  holidayStep: (until: string, options?: import("./types").HolidayOptions) =>
    invoke<import("./types").HolidayStep>("holiday_step", { until, options: options ?? null }),
  languageCourseStart: (who: Who, language: string | null, clubPaid: boolean) =>
    invoke<string>("language_course_start", { who, language, clubPaid }),
  deadlineDayView: (hour: number) => invoke<import("./types").DeadlineDayView>("deadline_day_view", { hour }),
  deadlineDayStep: (hour: number) => invoke<import("./types").DeadlineDayView>("deadline_day_step", { hour }),
  competitionsHub: () => invoke<import("./types").CompetitionsHubView>("competitions_hub"),
  freeWillPulse: () => invoke<import("./types").FreeWillPulseView>("free_will_pulse"),

  aiMatchStage: (stage: AiStage) => invoke<AiAllocation>("ai_match_stage", { stage }),
  aiResources: () => invoke<AiResources>("ai_resources"),
  aiSettings: () => invoke<AiSettings>("ai_settings"),
  aiSave: (config: AiConfig) => invoke<AiSettings>("ai_save", { config }),
  aiSetKey: (provider: string, key: string) => invoke<AiSettings>("ai_set_key", { provider, key }),
  aiClearKey: (provider: string) => invoke<AiSettings>("ai_clear_key", { provider }),
  aiInstall: (model: string, downloadOnly = false) => trackDownload(`AI model: ${model}`, "ai", invoke<AiSettings>("ai_install", { model, downloadOnly })),
  aiStart: () => invoke<AiSettings>("ai_start"),
  aiStop: () => invoke<AiSettings>("ai_stop"),
  aiTest: (name?: string) => invoke<AiTest>("ai_test", { name: name ?? null }),
  talkStart: (kind: TalkKind) => invoke<TalkView>("talk_start", { kind }),
  talkSay: (id: number, text: string, approach: Approach | null, tone?: string | null, screenCtx?: import("./types").ScreenContext | null) =>
    invoke<TalkView>("talk_say", { id, text, approach, tone: tone ?? null, screenCtx: screenCtx ?? null }),
  talkSuggestReplies: (id: number, avoid?: string[]) =>
    invoke<import("./types").SuggestedReply[]>("talk_suggest_replies", { id, avoid: avoid ?? null }),
  talkFinish: (id: number) => invoke<TalkView>("talk_finish", { id }),
  talkApplyTactic: (convId: number | null, tactic: import("./types").SuggestedTactic) =>
    invoke<{ message: string; view?: TalkView | null }>("talk_apply_tactic", { convId, tactic }),
  /** Walk away from a talk face to face or a meeting before the end. */
  talkWalkOut: (id: number) => invoke<TalkView>("talk_walk_out", { id }),
  /** Raise an agenda item in a meeting under way. */
  meetingRaise: (id: number, topic: import("./agenda/types").Topic) => invoke<TalkView>("meeting_raise", { id, topic }),
  meetingFocus: (id: number, who: import("./types").Who | null) => invoke<TalkView>("meeting_focus", { id, who }),
  /** Who asks next while the hands are up. Null leaves it to the press officer. */
  pressCallOn: (id: number, reporter: number | null) => invoke<TalkView>("press_call_on", { id, reporter }),
  /** Who could sit beside the manager, those who fit the day first. */
  pressGuests: (id: number) => invoke<import("./types").PressInvitations>("press_guests", { id }),
  /** The manager sits down with somebody, or alone. */
  pressSit: (id: number, who: import("./types").Who | null) => invoke<TalkView>("press_sit", { id, who }),
  /** Whoever sits there answers the question, or says something first. */
  pressGuestSpeak: (id: number, ask: import("./types").PressAsk) => invoke<TalkView>("press_guest_speak", { id, ask }),
  /** Start a two-player mediation / mentoring meeting in the manager's office. */
  talkStartMediation: (playerA: Id, playerB: Id, reason?: string | null) =>
    invoke<TalkView>("talk_start_mediation", { playerA, playerB, reason: reason ?? null }),
  /** Post-match Film Room bundle (Coach's Tape highlights, Telestrator slot map, active coaching imprints). */
  matchFilmView: (fixtureId?: number | null) =>
    invoke<import("./types").MatchFilmView>("match_film_view", { fixtureId: fixtureId ?? null }),
  talkSetConfidential: (id: number, confidential: boolean) =>
    invoke<TalkView>("talk_set_confidential", { id, confidential }),
  talkBringIn: (id: number, who: Who) => invoke<TalkView>("talk_bring_in", { id, who }),
  talkQuickWordPresets: (who: Who) => invoke<import("./types").QuickWordPreset[]>("talk_quick_word_presets", { who }),
  talkQuickWord: (who: Who, text: string) => invoke<import("./types").QuickWordReply>("talk_quick_word", { who, text }),
  talkMicroEncounters: (tunnel?: { top_player: Id | null; low_player: Id | null; subbed_player: Id | null; won: boolean; lost: boolean } | null) =>
    invoke<import("./types").MicroEncounter[]>("talk_micro_encounters", { tunnel: tunnel ?? null }),
  talkStartMicro: (encounter: import("./types").MicroEncounter) =>
    invoke<TalkView>("talk_start_micro", { encounter }),
  talkList: () => invoke<TalkSummary[]>("talk_list"),
  talkGet: (id: number) => invoke<TalkView>("talk_get", { id }),
  knowledgePeople: (query: string) => invoke<Person[]>("knowledge_people", { query }),
  knowledge: (who: Who) => invoke<Knowledge>("knowledge", { who }),
  squadMoods: () => invoke<[Id, number][]>("squad_moods"),

  commercialView: () => invoke<CommercialView>("commercial_view"),
  commercialAction: (action: CommercialAction) => invoke<{ message: string; view: CommercialView }>("commercial_action", { action }),
  companiesView: () => invoke<Companies>("companies_view"),
  companyAction: (action: CompanyAction) => invoke<{ message: string; view: Companies }>("company_action", { action }),
  newsFeed: () => invoke<NewsFeed>("news_feed"),
  newsRead: (id: number | null) => invoke<void>("news_read", { id }),
  calendar: (year: number, month: number) => invoke<CalendarView>("calendar", { year, month }),
  addReminder: (date: string, text: string, stop: boolean) => invoke<CalendarView>("add_reminder", { date, text, stop }),
  removeReminder: (id: number, year: number, month: number) => invoke<CalendarView>("remove_reminder", { id, year, month }),
  resolveStadiumAsset: (query: import("./types").StadiumLookup) =>
    invoke<import("./types").ResolvedStadium | null>("resolve_stadium_asset", { query }),
  listStadiumPacks: () => invoke<import("./types").StadiumPackInfo[]>("list_stadium_packs"),
};

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "2026-08-08" as "Sat 8 Aug 2026" (or without the year). */
export function niceDate(iso: string, withYear = true): string {
  const [y, m, d] = iso.split("-").map(Number);
  const wd = new Date(Date.UTC(y, m - 1, d)).getUTCDay();
  const day = DAYS[(wd + 6) % 7];
  return `${day} ${d} ${MONTHS[m - 1]}${withYear ? ` ${y}` : ""}`;
}

export function ordinal(n: number): string {
  const s = ["th", "st", "nd", "rd"];
  const v = n % 100;
  return n + (s[(v - 20) % 10] || s[v] || s[0]);
}

/** Score text for a fixture row, or "v" when unplayed. */
/** Kick-off of a fixture to be played: "16:30", or "15:00 TBC" while the league has still to confirm it. */
export function koText(f: FixtureRow): string {
  if (!f.kickoff) return "";
  return f.kickoff_set ? f.kickoff : `${f.kickoff} TBC`;
}

export function scoreText(f: FixtureRow): string {
  if (f.home_goals === null || f.away_goals === null) return "v";
  const pens = f.penalties ? ` (${f.penalties[0]}–${f.penalties[1]} pens)` : f.extra_time ? " aet" : "";
  return `${f.home_goals}–${f.away_goals}${pens}`;
}

const gbp = new Intl.NumberFormat("en-GB", { style: "currency", currency: "GBP", maximumFractionDigits: 0 });

/** Money in a compact form: £1.2m, £350k, £900. */
export function money(v: number): string {
  const abs = Math.abs(v);
  const sign = v < 0 ? "-" : "";
  if (abs >= 1e9) return `${sign}£${(abs / 1e9).toFixed(1)}bn`;
  if (abs >= 1e6) return `${sign}£${(abs / 1e6).toFixed(1)}m`;
  if (abs >= 1e4) return `${sign}£${Math.round(abs / 1e3)}k`;
  return gbp.format(v);
}

export function label(snake: string): string {
  const s = snake.replace(/_/g, " ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}
