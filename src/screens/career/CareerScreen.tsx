import ErrorBoundary from "../../ui/ErrorBoundary";
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api, money, niceDate, ordinal } from "../../api";
import { perf } from "../../speed/perf";
import type { CareerBootstrap, CareerHeader, LiveStart, Loaded, MatchForecast, OfferDraft, PlayedMatch, SavedMatchInfo, ScreenContext, Stop, SuggestedOffer, SuggestedTactic, TalkView } from "../../types";
import { pdsApi } from "../../pds/api";
import Crest from "../../components/Crest";
import Icon from "../../ui/icons";
import { pagesApi } from "../../pages/api";
import { findHubForTab } from "./nav";
import SideMenu from "../../ui/SideMenu";
import GoTo, { type GoToEntry, useRecentScreens } from "../../ui/GoTo";
import { canUseFastMatchdayStep, preMatchCacheKey, prefetchPreMatch, shouldWaitCalendarBeat } from "./preMatchLoad";
import { didDateAdvance, placeNavLabel, shouldShowProcessingOverlay, willStepRollDay } from "./continueFlow";
import StudioJobs from "../../studio/StudioJobs";
import { minimised as studioMinimised, setMinimised as setStudioMinimised } from "../../studio/ui";
import type { Target } from "../../studio/types";
import type { AnLink } from "../../analytics/AnalyticsScreen";
import { useKickfeedRunner } from "../../kickfeed/runner";
import { kickfeedPicturesFor } from "../../kickfeed/pictures";
import { useIdleWriting } from "../../speed/idle";
import SituationAlert from "../../facilities/SituationAlert";
import { CountUp, useScreenFade } from "../../ui/motion";
import { ClubLink, CompetitionLink, GameNavProvider, type ChatPresentRequest } from "../../ui/GameNav";
import ContextMenu from "../../ui/ContextMenu";
import { CareerModuleProvider } from "../../layout/context";
import { resolveLayoutNav } from "../../layout/resolveNav";
import ScreenRenderer from "../../layout/ScreenRenderer";
import { getActiveLayout, useLayoutStore } from "../../layout/store";

const LiveMatchScreen = lazy(() => import("./LiveMatchScreen"));
const MatchScreen = lazy(() => import("./MatchScreen"));
const PreMatch = lazy(() => import("./PreMatch"));
const IntlPreMatch = lazy(() => import("./IntlPreMatch"));
const PlayerProfile = lazy(() => import("./PlayerProfile"));
const ClubPage = lazy(() => import("./ClubPage"));
const ChatDialog = lazy(() => import("./ChatDialog"));
const AiSettings = lazy(() => import("../AiSettings"));
const PortraitSettings = lazy(() => import("../PortraitSettings"));
const StudioDialog = lazy(() => import("../../studio/StudioDialog"));
const StudioBrowser = lazy(() => import("../../studio/StudioBrowser"));
const OptionsDialog = lazy(() => import("../../ui/OptionsDialog"));
const HolidayDialog = lazy(() => import("../../ui/HolidayDialog"));
const SavesDialog = lazy(() => import("../../saves/SavesDialog"));
const ShortcutsHelp = lazy(() => import("../../shortcuts/ShortcutsHelp"));
const RetireLegacyModal = lazy(() => import("../../profile/RetireLegacyModal"));
const ScoutReportDialog = lazy(() => import("../../scouting/ReportDialog"));
const CustomPageView = lazy(() => import("../../layout/CustomPageView"));
const LiveEditBar = lazy(() => import("../../layout/LiveEditBar"));
const ProspectDialog = lazy(() => import("./market").then((m) => ({ default: m.ProspectDialog })));
const ScoutClubDialog = lazy(() => import("./RecruitmentPanel").then((m) => ({ default: m.ScoutClubDialog })));
const NpcCardDialog = lazy(() => import("../../npc/NpcCard").then((m) => ({ default: m.NpcCardDialog })));
const KickfeedAuthorDialog = lazy(() => import("../../kickfeed/KickfeedAuthorDialog"));
const CompetitionDetailDialog = lazy(() => import("../../ui/CompetitionDetailDialog"));
const PlayerCompareDialog = lazy(() => import("../../ui/PlayerCompareDialog"));
const DeadlineDayDialog = lazy(() => import("./DeadlineDayDialog"));
const TrainingGround = lazy(() => import("../../facilities/estate/TrainingGround"));
import { talkKindFor } from "../../npc/talkKind";
import { commsApi } from "../../comms/api";
import { backdropForTab } from "./v4BroadcastHelpers";
import { NameIndexProvider } from "../../comms/names";
import ProcessingCalendarOverlay, { type ProcessingCalendarView } from "./ProcessingCalendarOverlay";
import AssistantDock, { loadAssistantDockSide, type AssistantDockSide } from "../../assistant/AssistantDock";
import type { AssistantAction } from "../../assistant/types";
import type { TalkKind, Who } from "../../types";
import type { KnockInfo } from "../../agenda/types";
import {
  createStepNoteMeta,
  shouldClearStepNoteForAgenda,
  shouldClearStepNoteForEntryAction,
  shouldClearStepNoteOnConversationClose,
  stepNoteAutoDismissMs,
  type StepNoteMeta,
} from "../../agenda/stepNoteLifecycle";
import Tour from "../../intro/Tour";
import LocationBar from "../../agenda/LocationBar";
import OpenChatsPill from "../../talk/OpenChatsPill";
import PhoneDock from "../../phone/PhoneDock";
import BottomRightStack from "../../ui/BottomRightStack";
import { openPhone } from "../../phone/api";
import type { Opening } from "../../comms/types";
import ChatFace from "../../ui/ChatFace";
import NextMatch from "./NextMatch";
import V3TopBar from "./V3TopBar";
import { clearChats, syncOpenChats } from "../../talk/openChats";
import { useCareerKeys } from "../../shortcuts/useCareerKeys";
import { useScreenHistory } from "../../shortcuts/useScreenHistory";
import { usePrefs } from "../../ui/prefs";
import { HeaderSlotProvider } from "../../ui/HeaderSlot";
import { clubVars } from "../../ui/clubColours";
import "../../shortcuts/shortcuts.css";
import "../../ui/shell.css";
import { agendaApi } from "../../agenda/api";
import { evaluateActivityRisk } from "../../agenda/matchdayGuard";
import { publishLocationNotice } from "../../agenda/locationHelpers";
import {
  dismissVipArrival,
  formatVipAlertCopy,
  reportVipArrivals,
  subscribeVipArrival,
} from "../../agenda/vipAlerts";
import ContinueSplitButton from "../../agenda/ContinueSplitButton";
import {
  type ContinueMode,
  type ContinuePrefs,
  loadContinuePrefs,
  saveContinuePrefs,
} from "../../agenda/continueLogic";
import UpcomingDialog from "../../agenda/UpcomingDialog";
import InProgressDialog from "../../agenda/InProgressDialog";
import { ReportDialog } from "../../agenda/MeetingReport";
import { useMoveGuard } from "../../agenda/MoveGuard";
import type { AgendaView, Ongoing, Report, Upcoming, VipArrival } from "../../agenda/types";
import type { AcademyTeam } from "../../facilities/types";
import { forgetMe } from "../../ui/me";

export type Tab = "home" | "location" | "team_overview" | "academy_overview" | "competitions_overview" | "data_overview" | "transfers_overview" | "club_overview" | "social_overview" | "world_overview" | "inbox" | "schedule" | "profile" | "holiday" | "news" | "calendar" | "squad" | "transfers" | "recruitment" | "tactics" | "training" | "competitions" | "comp_analysis" | "fixtures" | "tables" | "cups" | "club" | "history" | "people" | "editor" | "job" | "staff" | "duties" | "stats" | "contacts" | "dynamics" | "states" | "academy" | "board" | "info" | "facilities" | "kickfeed" | "devstudio" | "saved" | "companies" | `page:${string}` | `an:${string}` | `custom:${string}`;

type Overlay =
  | { kind: "prematch" }
  | { kind: "intl_prematch"; fixture: number }
  | { kind: "match"; played: PlayedMatch; watch: boolean; saved?: SavedMatchInfo }
  | { kind: "live"; start: LiveStart }
  | { kind: "season_end"; year: number }
  | { kind: "sacked" }
  | null;

export default function CareerScreen({
  initial,
  bootstrap,
  onExit,
  onLoaded,
  tour,
  onTourDone,
}: {
  initial: CareerHeader;
  bootstrap?: CareerBootstrap | null;
  onExit: () => void;
  onLoaded: (l: Loaded, b?: CareerBootstrap | null) => void;
  tour?: boolean;
  onTourDone?: () => void;
}) {
  const [header, setHeader] = useState(initial);
  const [tab, setTab] = useState<Tab>("home");
  const [anLink, setAnLink] = useState<AnLink | null>(null);
  /** Opens an Analytics screen at a tab with its pickers set (pins, Ask, the assistant). */
  const openAnalytics = (section: string, sub: string, args: Record<string, unknown>) => {
    if (section === "stats") {
      setTab("stats");
      return;
    }
    setAnLink(section === "dash" ? { section, ask: sub === "ask" ? String(args.q ?? "") : undefined } : { section, tab: sub, args });
    setTab(`an:${section}` as Tab);
  };
  /** The career has ended (a manager between jobs or watching as a retired spectator carries on). */
  const over = header.sacked && !header.out_of_work && !header.retired_spectator;
  const [newManagerOpen, setNewManagerOpen] = useState(false);
  const [overlay, setOverlay] = useState<Overlay>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refresh, setRefresh] = useState(0);
  const [dayRefresh, setDayRefresh] = useState(0);
  const advancingRef = useRef(false);
  const agendaSyncedRefreshRef = useRef<number | null>(bootstrap?.agenda ? 0 : null);
  const skipInitialSquadRef = useRef(bootstrap != null);
  const [player, setPlayer] = useState<number | null>(null);
  const [npc, setNpc] = useState<Who | null>(null);
  const [manage, setManage] = useState<number | null>(null);
  const [clubPage, setClubPage] = useState<number | null>(null);
  const [compDetail, setCompDetail] = useState<{ id: number | null; intlKey: string | null } | null>(null);
  const [compPage, setCompPage] = useState<{ id: number | null; intlKey: string | null } | null>(null);
  const [fullPageEntity, setFullPageEntity] = useState<{ kind: "player" | "club"; id: number } | null>(null);
  const [holidayOpen, setHolidayOpen] = useState(false);
  const [comparePair, setComparePair] = useState<{ a: number; b?: number | null } | null>(null);
  const [deadlineOpen, setDeadlineOpen] = useState(false);
  const [quickChat, setQuickChat] = useState<TalkKind | null>(null);
  /** A conversation hosted in top-level docked mode beside the career workspace/modals. */
  const [dockedChat, setDockedChat] = useState<{ id?: number; kind: TalkKind; initialView?: TalkView; nonce?: number } | null>(null);
  /** Live Transfer Room state (open player & offer draft) shared with docked conversations. */
  const [transferCtx, setTransferCtx] = useState<{ prospect_id: number | null; prospect_name?: string | null; offer_draft?: OfferDraft | null }>({
    prospect_id: null,
    prospect_name: null,
    offer_draft: null,
  });
  /** Selected/edited pitch slot on the Tactics board (0..10), shared with docked conversations. */
  const [tacticsFocusSlot, setTacticsFocusSlot] = useState<number | null>(null);
  /** The screen the user was on before an NPC switched screens during a conversation. */
  const [chatReturnTo, setChatReturnTo] = useState<Tab | null>(null);
  /** True while any ChatDialog is pinned as a side drawer so the career shell reflows beside it. */
  const [chatDockedLayout, setChatDockedLayout] = useState(false);
  // The next career has another manager.
  useEffect(() => forgetMe, []);
  useEffect(() => {
    const root = document.documentElement;
    if (chatDockedLayout) root.dataset.chatDocked = "1";
    else delete root.dataset.chatDocked;
    return () => {
      delete root.dataset.chatDocked;
    };
  }, [chatDockedLayout]);
  useEffect(() => {
    setFullPageEntity(null);
    if (tab !== "tactics") setTacticsFocusSlot(null);
  }, [tab]);
  useEffect(() => {
    if (player !== null) perf.beginPageLoad("modal:player_profile", "nav");
  }, [player]);
  useEffect(() => {
    if (clubPage !== null) perf.beginPageLoad("modal:club_page", "nav");
  }, [clubPage]);
  const [kickfeedAuthor, setKickfeedAuthor] = useState<{ kind: "player" | "club"; id: number } | null>(null);
  const [ownPlayerIds, setOwnPlayerIds] = useState<Set<number>>(() => new Set(bootstrap?.own_player_ids ?? []));
  const [scoutClub, setScoutClub] = useState<number | null>(null);
  const [clubStamp, setClubStamp] = useState(0);
  const [saved, setSaved] = useState(false);
  const [phoneDrawerOpen, setPhoneDrawerOpen] = useState(false);
  const [pendingInboxKey, setPendingInboxKey] = useState<string | null>(null);
  const [aiOpen, setAiOpen] = useState(false);
  const [artOpen, setArtOpen] = useState(false);
  // The studio, for the club unless something asked for a person or a picture.
  const [browseOpen, setBrowseOpen] = useState(false);
  const [studioOpen, setStudioOpen] = useState<
    false | { target?: Target; picture?: string | null; kind?: string; mode?: "create" | "edit" | "quick" | "upload" }
  >(false);
  useEffect(() => {
    if (header.out_of_work || header.retired_spectator) {
      setOwnPlayerIds(new Set());
      return;
    }
    if (dayRefresh === 0 && skipInitialSquadRef.current) {
      skipInitialSquadRef.current = false;
      const timer = window.setTimeout(() => {
        import("../../ui/PlayerHighlightStore").then((m) => m.refreshPlayerHighlights()).catch(() => {});
      }, 300);
      return () => window.clearTimeout(timer);
    }
    api
      .squad()
      .then((list) => setOwnPlayerIds(new Set(list.map((p) => p.id))))
      .catch(() => {});
    import("../../ui/PlayerHighlightStore").then((m) => m.refreshPlayerHighlights()).catch(() => {});
  }, [dayRefresh, header.club_id, header.out_of_work, header.retired_spectator]);
  const onExitRef = useRef(onExit);
  onExitRef.current = onExit;
  useEffect(() => {
    const onSquadChanged = () => {
      setRefresh((r) => r + 1);
      setDayRefresh((r) => r + 1);
    };
    const onCareerHeader = (e: Event) => {
      const next = (e as CustomEvent<CareerHeader>).detail;
      if (next) setHeader(next);
      setOverlay(null);
      setRefresh((r) => r + 1);
      setDayRefresh((r) => r + 1);
    };
    const onCareerExit = () => onExitRef.current();
    const settings = () => setArtOpen(true);
    const studio = (e: Event) => {
      const d = (e as CustomEvent).detail as
        | { target?: Target; picture?: string | null; kind?: string; mode?: "create" | "edit" | "quick" | "upload" }
        | undefined;
      // A tucked-away studio comes back as it was when nothing else is asked for.
      const tucked = studioMinimised();
      setStudioMinimised(null);
      if (tucked && !d?.target) return;
      setStudioOpen({ target: d?.target, picture: d?.picture, kind: d?.kind, mode: d?.mode });
    };
    const browse = () => setBrowseOpen(true);
    // Any screen can ask to open another: detail is the tab key.
    const go = (e: Event) => setTab((e as CustomEvent).detail as Tab);
    window.addEventListener("fsw-squad-changed", onSquadChanged);
    window.addEventListener("fsw-inbox-prefs-changed", onSquadChanged);
    window.addEventListener("fsw-career-header", onCareerHeader);
    window.addEventListener("fsw-career-exit", onCareerExit);
    window.addEventListener("fsw-go", go);
    window.addEventListener("fsw-studio-settings", settings);
    window.addEventListener("fsw-studio-open", studio);
    window.addEventListener("fsw-studio-browse", browse);
    return () => {
      window.removeEventListener("fsw-squad-changed", onSquadChanged);
      window.removeEventListener("fsw-inbox-prefs-changed", onSquadChanged);
      window.removeEventListener("fsw-career-header", onCareerHeader);
      window.removeEventListener("fsw-career-exit", onCareerExit);
      window.removeEventListener("fsw-studio-settings", settings);
      window.removeEventListener("fsw-studio-open", studio);
      window.removeEventListener("fsw-studio-browse", browse);
      window.removeEventListener("fsw-go", go);
    };
  }, []);
  const openStudioHub = () => window.dispatchEvent(new CustomEvent("fsw-studio-open"));
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [assistantDock, setAssistantDock] = useState<AssistantDockSide>(loadAssistantDockSide);
  const [assistantLayout, setAssistantLayout] = useState<{ dock: AssistantDockSide; open: boolean; expanded: boolean }>({
    dock: assistantDock,
    open: true,
    expanded: false,
  });
  const assistantRightOffset =
    assistantLayout.dock === "right" ? (assistantLayout.open ? (assistantLayout.expanded ? 460 : 360) : 38) : 0;
  const [talk, setTalk] = useState<TalkKind | null>(null);
  const [phoneCall, setPhoneCall] = useState<{ kind: TalkKind; opening: Opening } | null>(null);
  // Open conversations belong to one career: reset and hydrate any open talks saved in this career.
  useEffect(() => {
    clearChats();
    if (bootstrap?.talks) {
      syncOpenChats(bootstrap.talks);
      return;
    }
    api.talkList().then(syncOpenChats).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /** A conversation the player left open and has picked up again. */
  const [resume, setResume] = useState<{ id: number; kind: TalkKind } | null>(null);
  const [savesOpen, setSavesOpen] = useState(false);
  const [keysOpen, setKeysOpen] = useState(false);
  const [goToOpen, setGoToOpen] = useState(false);
  const recent = useRecentScreens(tab);
  const [prefs] = usePrefs();
  /** The strip under the screen title where a screen puts its own tabs. */
  const [tabSlot, setTabSlot] = useState<HTMLDivElement | null>(null);
  const contentRef = useRef<HTMLElement>(null);
  // Each new screen fades in.
  useScreenFade(contentRef, tab);
  const [scoutReportPlayer, setScoutReportPlayer] = useState<number | null>(null);
  const [stepNote, setStepNoteState] = useState<string | null>(null);
  const [stepNoteSeq, setStepNoteSeq] = useState(0);
  /** The academy team that the player came to watch, and when. */
  const [visit, setVisit] = useState<{ team: AcademyTeam; at?: number }>();
  const [stepNoteHovered, setStepNoteHovered] = useState(false);
  const stepNoteMetaRef = useRef<StepNoteMeta | null>(null);
  const setStepNote = useCallback((msg: string | null, meta?: Partial<StepNoteMeta>) => {
    setStepNoteState(msg);
    if (msg === null) {
      stepNoteMetaRef.current = null;
    } else {
      stepNoteMetaRef.current = meta ? createStepNoteMeta(meta) : null;
      setStepNoteSeq((n) => n + 1);
    }
  }, []);
  const clearStepNoteIfEntry = useCallback(
    (entryId: number) => {
      if (shouldClearStepNoteForEntryAction(stepNoteMetaRef.current, entryId)) {
        setStepNote(null);
        setStepKnock(null);
      }
    },
    [setStepNote],
  );
  const [vipToast, setVipToast] = useState<{ arrival: VipArrival; seq: number } | null>(null);
  const [phoneRefresh, setPhoneRefresh] = useState(0);
  const [stepKnock, setStepKnock] = useState<KnockInfo | null>(null);
  const [knockChat, setKnockChat] = useState<TalkKind | null>(null);
  /** Continue stopped to say what is next. */
  const [upcoming, setUpcoming] = useState<Upcoming | null>(null);
  /** Continue stopped because a meeting is under way. */
  const [ongoing, setOngoing] = useState<Ongoing | null>(null);
  /** The report of a meeting someone else held (or nobody did). */
  const [report, setReport] = useState<{ title: string; report: Report } | null>(null);
  const moveGuard = useMoveGuard();
  const [agendaView, setAgendaView] = useState<AgendaView | null>(() => bootstrap?.agenda ?? null);
  const [continuePrefs, setContinuePrefsState] = useState<ContinuePrefs>(() => loadContinuePrefs());
  const updateContinuePrefs = useCallback((next: ContinuePrefs) => {
    setContinuePrefsState(next);
    saveContinuePrefs(next);
  }, []);

  useEffect(() => {
    return subscribeVipArrival((arrival) => {
      setVipToast((prev) => ({ arrival, seq: (prev?.seq ?? 0) + 1 }));
      setPhoneRefresh((n) => n + 1);
    });
  }, []);

  useEffect(() => {
    if (bootstrap?.agenda?.vip_arrivals?.length) {
      reportVipArrivals(bootstrap.agenda.vip_arrivals);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (header.out_of_work || header.retired_spectator || header.seat.person) {
      setAgendaView(null);
      return;
    }
    if (agendaSyncedRefreshRef.current === refresh) {
      agendaSyncedRefreshRef.current = null;
      return;
    }
    agendaApi
      .hud()
      .then((v) => {
        setAgendaView(v);
        reportVipArrivals(v.vip_arrivals);
      })
      .catch(() => setAgendaView(null));
  }, [refresh, header.out_of_work, header.retired_spectator, header.seat.person]);

  // Automatically dismiss event-linked bottom-right notices once the event finishes or moves off today's schedule.
  useEffect(() => {
    if (!agendaView || !stepNote) return;
    if (shouldClearStepNoteForAgenda(stepNoteMetaRef.current, agendaView)) {
      setStepNote(null);
      setStepKnock(null);
    }
  }, [agendaView, stepNote, setStepNote]);

  // Auto-dismiss passive bottom-right notifications after 4–5 seconds (pauses while hovered).
  useEffect(() => {
    if (stepNoteHovered) return;
    const ms = stepNoteAutoDismissMs(stepNote, !!stepKnock);
    if (ms === null) return;
    const timer = window.setTimeout(() => {
      setStepNote(null);
    }, ms);
    return () => window.clearTimeout(timer);
  }, [stepNote, stepNoteSeq, stepKnock, stepNoteHovered, setStepNote]);

  const syncHeader = useCallback(() => {
    void api.careerHeader().then(setHeader).catch(() => {});
  }, []);

  const reload = useCallback(async () => {
    setHeader(await api.careerHeader());
    setRefresh((r) => r + 1);
    setDayRefresh((r) => r + 1);
  }, []);
  // Kickfeed pictures loaded for another career are not this one's.
  kickfeedPicturesFor(header.career_uid || `${header.club_id}-${header.seat_title}`);
  // Kickfeed background work (AI words, automatic photos) each new day.
  useKickfeedRunner(header.date, !over);
  useIdleWriting(!over);

  useEffect(() => {
    if (header.sacked && !header.out_of_work && !header.retired_spectator) setOverlay({ kind: "sacked" });
    else if (header.out_of_work) setTab((t) => (t === "inbox" || t === "news" || t === "history" || t === "tables" || t === "comp_analysis" || t === "profile" || t === "holiday" ? t : "page:jobs"));
  }, [header.sacked, header.out_of_work, header.retired_spectator, header.club_id]);

  const [procCal, setProcCal] = useState<ProcessingCalendarView | null>(null);
  const [showProcOverlay, setShowProcOverlay] = useState(false);
  const [procDismissed, setProcDismissed] = useState(false);
  const cachedProcCalRef = useRef<ProcessingCalendarView | null>(null);
  const deferredPortalRefreshRef = useRef(false);

  // Pre-cache the 7-day Processing Calendar strip whenever the date or club changes
  // so clicking Continue on a day-rolling step paints the full 7-day overlay on frame 0
  // without racing agenda_next for the career lock.
  useEffect(() => {
    if (over || header.out_of_work) {
      cachedProcCalRef.current = null;
      return;
    }
    let live = true;
    const timer = window.setTimeout(() => {
      api
        .processingCalendarView()
        .then((v) => {
          if (live) cachedProcCalRef.current = v;
        })
        .catch(() => {});
    }, dayRefresh === 0 ? 800 : 0);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [header.date, header.club_id, header.out_of_work, over, dayRefresh]);

  // Warm the Matchday modal's forecast & PDS data in the background while on Matchday
  // so clicking "Matchday" opens the modal immediately with zero height jump.
  useEffect(() => {
    if (!header.match_today || !header.next_fixture || header.out_of_work) return;
    const fid = header.next_fixture.id;
    const key = preMatchCacheKey(header.date, fid);
    void prefetchPreMatch(
      key,
      () => invoke<MatchForecast>("match_forecast", { fixture: fid }),
      () => pdsApi.matchday(fid),
    );
  }, [header.match_today, header.date, header.next_fixture?.id, header.out_of_work]);

  async function guard(
    label: string,
    task: (ctx: { markOpenedPreMatch: () => void }) => Promise<void>,
    opts?: { fastMatchday?: boolean; rollsDay?: boolean },
  ) {
    const fastMatchday = Boolean(opts?.fastMatchday);
    const rollsDay = opts?.rollsDay ?? true;
    let openedPreMatch = false;
    advancingRef.current = true;
    setBusy(label);
    setError(null);
    const isAdvancing = label === "Advancing…";
    const showOverlay = shouldShowProcessingOverlay({ isAdvancing, fastMatchday, rollsDay });
    if (showOverlay) {
      setProcDismissed(false);
      setShowProcOverlay(true);
      const cached = cachedProcCalRef.current;
      if (cached && cached.today === header.date) {
        setProcCal(cached);
      } else {
        // Cache miss (e.g. instant click right after load): fetch under read lock
        // before starting the write-locked advance task so it never renders blank.
        const fresh = await api.processingCalendarView().catch(() => null);
        if (fresh) {
          cachedProcCalRef.current = fresh;
          setProcCal(fresh);
        }
      }
    } else {
      setShowProcOverlay(false);
      setProcCal(null);
    }
    const started = Date.now();
    try {
      await task({
        markOpenedPreMatch: () => {
          openedPreMatch = true;
          setShowProcOverlay(false);
          setProcCal(null);
          setBusy(null);
        },
      });
      if (shouldWaitCalendarBeat({ isAdvancing, fastMatchday, openedPreMatch, showOverlay })) {
        // Brief minimum beat so the 7-day calendar strip is readable instead of flashing.
        const waitMs = Math.max(0, 380 - (Date.now() - started));
        if (waitMs > 0) await new Promise((r) => setTimeout(r, waitMs));
      }
    } catch (e) {
      setError(String(e));
    } finally {
      advancingRef.current = false;
      setBusy(null);
      if (isAdvancing) {
        setShowProcOverlay(false);
        setProcCal(null);
      }
    }
  }

  const warmPreMatchForHeader = (h: CareerHeader) => {
    if (!h.next_fixture) return;
    const fid = h.next_fixture.id;
    const key = preMatchCacheKey(h.date, fid);
    void prefetchPreMatch(
      key,
      () => invoke<MatchForecast>("match_forecast", { fixture: fid }),
      () => pdsApi.matchday(fid),
    );
  };

  /** What happens after a day ends (or the game stops for something). */
  const afterDay = (stop: Stop, h: CareerHeader, onPreMatch?: () => void) => {
    if (stop.kind === "match_day") {
      warmPreMatchForHeader(h);
      onPreMatch?.();
      setOverlay({ kind: "prematch" });
    } else if (stop.kind === "intl_match_day") setOverlay({ kind: "intl_prematch", fixture: stop.fixture_id });
    else if (stop.kind === "season_end") setOverlay({ kind: "season_end", year: stop.year });
    else if (stop.kind === "week") {
      if (h.decisions > 0 && !h.retired_spectator) setTab("job");
    } else if (!h.retired_spectator) setOverlay({ kind: "sacked" });
  };

  // Continue: club seats step through today's diary using Option A (auto-flow routines)
  // and Option B (explicit target mode: smart | evening | next_day | matchday).
  const step = (mode: ContinueMode = "smart", opts?: { fastMatchday?: boolean; rollsDay?: boolean }) => {
    const prevDate = header.date;
    return guard(
      opts?.fastMatchday ? "Opening matchday…" : "Advancing…",
      async ({ markOpenedPreMatch }) => {
        const res = await agendaApi.next({
          mode,
          pauseEvening: continuePrefs.pauseAtEvening,
          autoFlow: continuePrefs.autoFlowRoutines,
        });
        setHeader(res.header);
        if (res.agenda) {
          setAgendaView(res.agenda);
          reportVipArrivals(res.agenda.vip_arrivals);
        }
        setSaved(false);
        const s = res.step;
        const opensPreMatch = s.kind === "match" || (s.kind === "day" && s.stop.kind === "match_day");
        const dateChanged = didDateAdvance(prevDate, res.header.date);
        if (opensPreMatch) {
          // Defer the background Portal refresh storm until the modal is dismissed so
          // PreMatch never contends with 6+ Portal widgets for the career lock.
          deferredPortalRefreshRef.current = true;
          warmPreMatchForHeader(res.header);
          markOpenedPreMatch();
        } else {
          setRefresh((r) => {
            const next = r + 1;
            if (res.agenda) agendaSyncedRefreshRef.current = next;
            return next;
          });
          if (dateChanged) setDayRefresh((r) => r + 1);
        }
        setStepKnock(s.kind === "event" ? (s.knock ?? null) : null);
        if (s.kind === "upcoming") {
          setStepNote(null);
          setUpcoming(s);
        } else if (s.kind === "in_progress") {
          setStepNote(null);
          setOngoing(s);
        } else if (s.kind === "match") {
          setStepNote(null);
          setOverlay({ kind: "prematch" });
        } else if (s.kind === "event") {
          // Arriving at a meeting starts it: open it as a conversation directly without leaving
          // a stale "Everyone is waiting" toast behind the meeting dialog.
          if (s.hold && s.entry !== null) {
            setTab("schedule");
            try {
              const r = await agendaApi.openMeeting(s.entry);
              setStepNote(null);
              setResume({ id: r.conv, kind: r.press ? { kind: "press", fixture: null } : { kind: "team" } });
            } catch {
              // Nobody there, or a statement already made: show note tied to entry lifecycle.
              setStepNote(s.text, { entryId: s.entry, date: res.header.date, isEventNotice: true });
            }
          } else if (res.agenda?.today.some((e) => e.id === s.entry && e.kind === "appointment" && e.reached && e.status === "planned")) {
            // Somebody waits in town: show the place and what the two can do there.
            setTab("location");
            publishLocationNotice(s.text, res.agenda, true);
          } else {
            setStepNote(s.text, { entryId: s.entry, date: res.header.date, isEventNotice: true });
            const came = res.agenda?.today.find((e) => e.id === s.entry && e.status === "done");
            if (came?.team) setVisit({ team: came.team, at: came.minute ?? undefined });
          }
        } else {
          setStepNote(null);
          afterDay(s.stop, res.header, markOpenedPreMatch);
        }
      },
      opts,
    );
  };

  /** Start stepping immediately from cached HUD state (no pre-flight IPC wait). */
  const continueGuarded = (mode: ContinueMode = "smart") => {
    if (canUseFastMatchdayStep({ matchToday: header.match_today, mode, agendaView })) {
      void step(mode, { fastMatchday: true, rollsDay: false });
      return;
    }
    // A meeting under way: say so and offer the ways out, instead of moving on.
    if (agendaView?.ongoing) {
      setOngoing(agendaView.ongoing);
      return;
    }
    const fastMatchday = header.match_today && (mode === "matchday" || mode === "smart");
    const rollsDay = willStepRollDay({ mode, header, agendaView, prefs: continuePrefs });
    void step(mode, { fastMatchday, rollsDay });
  };

  /** Wait in place for a chosen number of minutes from the Continue dropdown. */
  const waitMinutes = async (minutes: number) => {
    const v = agendaView ?? (await agendaApi.hud().catch(() => null));
    const label = minutes >= 60 ? `Waiting ${Math.round(minutes / 60)}h here` : `Waiting ${minutes} min here`;
    const matchRisk = v ? evaluateActivityRisk(v, label, minutes, "Wait anyway") : null;
    const runWait = () =>
      guard(
        "Waiting…",
        async () => {
          const r = await agendaApi.wait(minutes);
          setStepNote(r.message);
          await reload();
        },
        { rollsDay: false },
      );
    if (matchRisk) {
      moveGuard.guard({
        question: `${label}?`,
        move: false,
        inPerson: [],
        matchRisk,
        onGoToMatch: () => void proceed("matchday"),
        run: runWait,
      });
      return;
    }
    void runWait();
  };

  /** Opens (or goes back into) a meeting due now. */
  const joinMeeting = (entry: number) =>
    guard("Going in…", async () => {
      clearStepNoteIfEntry(entry);
      setTab("schedule");
      const r = await agendaApi.openMeeting(entry);
      setResume({ id: r.conv, kind: r.press ? { kind: "press", fixture: null } : { kind: "team" } });
      await reload();
    });

  /** Someone else holds a meeting today; show what they report. */
  const handOver = (entry: number, title: string) =>
    guard("Handing over…", async () => {
      clearStepNoteIfEntry(entry);
      const r = await agendaApi.handOver(entry);
      setHeader(r.header);
      setRefresh((x) => x + 1);
      setReport({ title: `Report: ${title.toLowerCase()}`, report: r.report });
    });

  /** The player leaves a meeting to itself. */
  const skipMeeting = (entry: number, title: string) =>
    guard("Leaving it…", async () => {
      clearStepNoteIfEntry(entry);
      const r = await agendaApi.skip(entry);
      setHeader(r.header);
      setRefresh((x) => x + 1);
      if (r.report.points.length > 0) setReport({ title: `Missed: ${title.toLowerCase()}`, report: r.report });
      else setStepNote(r.report.outcome);
    });

  /** The trip home from another town, from the reminder. */
  const tripHome = (choice: "now" | "later" | "stay") =>
    guard("Travelling…", async () => {
      const r = await agendaApi.tripHome(choice);
      setStepNote(r.message);
      setUpcoming(null);
      await reload();
    });

  const proceed = (mode?: ContinueMode) => {
    if (advancingRef.current || busy !== null || over) return;
    const effectiveMode: ContinueMode = typeof mode === "string" ? mode : "smart";
    if (header.retired_spectator) {
      return guard(
        "Advancing…",
        async () => {
          const res = await api.advance();
          setHeader(res.header);
          setSaved(false);
          setRefresh((r) => r + 1);
          setDayRefresh((r) => r + 1);
          afterDay(res.stop, res.header);
        },
        { rollsDay: true },
      );
    }
    if (header.out_of_work) {
      // Between jobs: a day passes and the clubs get on with their decisions.
      return guard(
        "A day passes…",
        async () => {
          await pagesApi.act("jobs", "wait", { days: 1 });
          await reload();
          setSaved(false);
        },
        { rollsDay: true },
      );
    }
    if (!header.seat.person) {
      continueGuarded(effectiveMode);
      return;
    }
    if (header.match_today) {
      warmPreMatchForHeader(header);
      setOverlay({ kind: "prematch" });
      return;
    }
    return guard(
      "Advancing…",
      async ({ markOpenedPreMatch }) => {
        const res = await api.advance();
        setHeader(res.header);
        setSaved(false);
        if (res.stop.kind === "match_day") {
          deferredPortalRefreshRef.current = true;
          afterDay(res.stop, res.header, markOpenedPreMatch);
        } else {
          setRefresh((r) => r + 1);
          setDayRefresh((r) => r + 1);
          afterDay(res.stop, res.header);
        }
      },
      { rollsDay: true },
    );
  };

  const play = (watch: boolean) =>
    guard(watch ? "Loading match…" : "Playing…", async () => {
      if (watch) {
        const start = await api.matchStart();
        setOverlay({ kind: "live", start });
        return;
      }
      const played = await api.playMatch(false);
      setOverlay({ kind: "match", played, watch: false });
      await reload();
    });

  // The national team's match: played with the full engine, then shown in
  // the match viewer as a finished match (no club-only tools).
  const playIntl = (watch: boolean) =>
    guard(watch ? "Loading match…" : "Playing…", async () => {
      const played = await api.playIntlMatch(watch);
      const info: SavedMatchInfo = {
        id: `intl-${played.fixture.id}`,
        title: `${played.home.name} v ${played.away.name}`,
        date: played.fixture.date,
        fixture_id: played.fixture.id,
        competition: played.fixture.round_name,
        round: played.fixture.round_name,
        home: played.home.name,
        away: played.away.name,
        home_id: 0,
        away_id: 0,
        home_goals: played.outcome.home_goals,
        away_goals: played.outcome.away_goals,
        has_replay: watch,
        bytes: 0,
      };
      setOverlay({ kind: "match", played, watch, saved: info });
      await reload();
    });

  const save = () =>
    guard("Saving…", async () => {
      await api.saveCareer();
      setSaved(true);
    });

  const exit = () =>
    guard("Saving…", async () => {
      // A finished career is closed without writing over its last save.
      await api.closeCareer(!over);
      onExit();
    });

  const seat = header.person_name ? `${header.person_name}, ${header.seat_title.toLowerCase()}` : header.seat_title;
  const person = !!header.seat.person;
  const trades = header.seat.manager || !!header.seat.director;

  const layoutStore = useLayoutStore();
  const activeLayout = getActiveLayout(layoutStore);
  const shell = activeLayout.shell;
  const liveEditActive = layoutStore.liveEdit && prefs.devStudio;

  // Apply custom shell layout mode when set, respecting Theme V4, V3 & V2 topbar vs sidebar POV.
  const effectiveLayout =
    prefs.uiVersion === "v4"
      ? prefs.v4Layout === "sidebar"
        ? "classic"
        : "topbar"
      : prefs.uiVersion === "v3"
        ? prefs.v3Layout === "sidebar"
          ? "classic"
          : "topbar"
        : prefs.uiVersion === "v2"
          ? prefs.v2Layout === "sidebar"
            ? "classic"
            : "topbar"
          : prefs.layout;
  useEffect(() => {
    const root = document.documentElement;
    if (shell.layoutMode !== "inherit") {
      root.dataset.layout = shell.layoutMode;
    } else {
      root.dataset.layout = effectiveLayout;
    }
    return () => {
      root.dataset.layout = effectiveLayout;
    };
  }, [shell.layoutMode, effectiveLayout]);

  const [placeLabelOverride, setPlaceLabelOverride] = useState<string | null>(null);
  useEffect(() => {
    setPlaceLabelOverride(null);
  }, [agendaView?.now.place]);
  useEffect(() => {
    const onPlaceChanged = (e: Event) => {
      const detail = (e as CustomEvent<{ place?: string; title?: string }>).detail;
      if (detail?.title) {
        setPlaceLabelOverride(detail.title);
      } else if (detail?.place) {
        setPlaceLabelOverride(placeNavLabel(detail.place));
      } else {
        agendaApi
          .hud()
          .then((v) => {
            setAgendaView(v);
            setPlaceLabelOverride(null);
          })
          .catch(() => {});
      }
    };
    window.addEventListener("fsw-place-changed", onPlaceChanged);
    return () => {
      window.removeEventListener("fsw-place-changed", onPlaceChanged);
    };
  }, []);
  const homePlaceLabel = placeLabelOverride ?? placeNavLabel(agendaView?.now.place);

  const { groups, reachable: flatScreens } = useMemo(() => {
    const base = resolveLayoutNav(activeLayout, header, prefs.devStudio);
    const renameHome = (items: typeof base.groups[number]["items"]): typeof base.groups[number]["items"] =>
      items.map((it) => ({
        ...it,
        // Sidebar always reads "Location"; the topbar page header dynamically shows the active place.
        label: it.key === "home" ? "Location" : it.label,
        children: it.children ? renameHome(it.children) : undefined,
      }));
    return {
      groups: base.groups.map((g) => ({
        ...g,
        label: g.key === "office" || g.label === "Office" ? "Portal" : g.label,
        items: renameHome(g.items),
      })),
      reachable: base.reachable.map((s) => (s.key === "home" ? { ...s, label: homePlaceLabel } : s)),
    };
  }, [activeLayout, header, prefs.devStudio, homePlaceLabel]);
  const screens = flatScreens.map((s) => s.key);
  const labels: Record<string, string> = Object.fromEntries(flatScreens.map((s) => [s.key, s.label]));
  const activeHub = findHubForTab(groups, tab);
  const openLayoutStudio = useCallback(() => {
    try {
      sessionStorage.setItem("fsw.devstudio.section", "layout");
    } catch {
      /* ignore */
    }
    setTab("devstudio");
    window.setTimeout(() => window.dispatchEvent(new CustomEvent("fsw-devstudio-section", { detail: "layout" })), 0);
  }, []);
  /** The tools Go to (Ctrl+K) can open besides the screens. */
  const goToTools: GoToEntry[] = [
    { key: "tool:options", label: "Options", where: "Tools", icon: "tool:options", tip: "Themes, layouts, focused or expanded menu, help tips, AI and voice settings (Ctrl+,)", run: () => setOptionsOpen(true) },
    { key: "tool:saves", label: "Saved games", where: "Tools", icon: "tool:saves", tip: "Slots, loading and autosave (Ctrl+Shift+S)", run: () => setSavesOpen(true) },
    { key: "tool:keys", label: "Keyboard shortcuts", where: "Tools", icon: "tool:keys", tip: "Every keyboard shortcut (?)", run: () => setKeysOpen(true) },
    { key: "tool:ai", label: "AI chat settings", where: "Tools", icon: "tool:ai", tip: "Local or online AI for conversations", run: () => setAiOpen(true) },
    { key: "tool:portraits", label: "Image studio", where: "Tools", icon: "tool:portraits", tip: "AI and uploaded pictures for people, kits, crest and stadium", run: () => openStudioHub() },
    { key: "tool:assistant", label: "Assistant", where: "Tools", icon: "tool:ai", tip: "Open the assistant to ask or tell it anything (Ctrl+J)", run: () => window.dispatchEvent(new CustomEvent("fsw-assistant-ask", { detail: "" })) },
  ];

  const history = useScreenHistory(
    { tab, player, club: clubPage },
    useCallback((p) => {
      setTab(p.tab);
      setPlayer(p.player);
      setClubPage(p.club);
    }, []),
    () => contentRef.current,
  );

  const goPending = useCareerKeys(overlay === null, screens, {
    proceed: () => {
      if (busy === null && !over) proceed();
    },
    save: () => {
      if (busy === null && !over) save();
    },
    saves: () => setSavesOpen(true),
    back: history.back,
    forward: history.forward,
    go: (t) => {
      window.dispatchEvent(new CustomEvent("fsw-park-chat"));
      setPlayer(null);
      setClubPage(null);
      setTab(t);
    },
    help: () => setKeysOpen(true),
    find: () => setGoToOpen(true),
    options: () => setOptionsOpen(true),
  });

  /** Carries out what the assistant asks for. Returns a note to show in its panel. */
  const assistantAction = async (a: AssistantAction): Promise<string | void> => {
    switch (a.kind) {
      case "open": {
        if (a.screen === "studio") {
          openStudioHub();
          return;
        }
        if (a.screen === "studio-browse") {
          setBrowseOpen(true);
          return;
        }
        // The player search with a filter on, e.g. "find:realistic".
        if (a.screen.startsWith("find:")) {
          const patch = a.screen === "find:realistic" ? { realistic: true } : {};
          sessionStorage.setItem("fsw.finder", JSON.stringify(patch));
          setTab("transfers");
          setTimeout(() => window.dispatchEvent(new CustomEvent("fsw-finder", { detail: patch })), 0);
          return;
        }
        // Analytics deep links: "an:section|tab|{args}" or "an:dash|ask|question".
        if (a.screen.startsWith("an:") && a.screen.includes("|")) {
          const [sec, sub, rest] = a.screen.slice(3).split("|");
          let args: Record<string, unknown> = {};
          if (sec === "dash") args = { q: rest ?? "" };
          else {
            try {
              args = rest ? JSON.parse(rest) : {};
            } catch {
              args = {};
            }
          }
          openAnalytics(sec, sub ?? "", args);
          return;
        }
        if ((screens as string[]).includes(a.screen)) setTab(a.screen as Tab);
        return;
      }
      case "options":
        setOptionsOpen(true);
        return;
      case "save":
        if (over) return "This career is over, so there is nothing to save.";
        await api.saveCareer();
        setSaved(true);
        return;
      case "continue":
        proceed();
        return;
      case "talk":
        setTalk(a.talk);
        return;
      case "contact":
        // Players, staff and the owner open the conversation straight away.
        // Agents, reporters and referees are reached from Contacts, which
        // lists who can be reached and how.
        if (a.who.kind === "player") setTalk({ kind: "player", player: a.who.id });
        else if (a.who.kind === "staff") setTalk({ kind: "staff", staff: a.who.id });
        else if (a.who.kind === "owner") setTalk({ kind: "owner", owner: a.who.id });
        else setTab("contacts");
        return;
      case "player":
        setPlayer(a.id);
        return;
      case "club":
        setPlayer(null);
        setClubPage(a.id);
        return;
      case "ask":
        return;
    }
  };

  const parkOpenChat = () => window.dispatchEvent(new CustomEvent("fsw-park-chat"));

  /** Navigates to any screen, profile, club, Transfer Room, or player comparison requested from a conversation without parking the chat. */
  const openChatTarget = (target: string) => {
    const t = target.trim();
    if (!t) return;
    if (t.startsWith("prospect:") || t.startsWith("deal:")) {
      const id = Number(t.slice(t.indexOf(":") + 1));
      if (Number.isFinite(id) && id > 0) {
        setComparePair(null);
        setPlayer(null);
        setClubPage(null);
        setManage(id);
      }
      return;
    }
    if (t.startsWith("player:")) {
      const id = Number(t.slice(7));
      if (Number.isFinite(id) && id > 0) {
        setComparePair(null);
        setClubPage(null);
        setPlayer(id);
      }
      return;
    }
    if (t.startsWith("club:")) {
      const id = Number(t.slice(5));
      if (Number.isFinite(id) && id > 0) {
        setComparePair(null);
        setPlayer(null);
        setClubPage(id);
      }
      return;
    }
    if (t.startsWith("compare:")) {
      const parts = t.slice(8).split(":").map((x) => Number(x));
      if (Number.isFinite(parts[0]) && parts[0] > 0) {
        setPlayer(null);
        setClubPage(null);
        setComparePair({ a: parts[0], b: parts.length > 1 && Number.isFinite(parts[1]) && parts[1] > 0 ? parts[1] : null });
      }
      return;
    }
    if (t.startsWith("an:") && t.includes("|")) {
      const [sec, sub, rest] = t.slice(3).split("|");
      let args: Record<string, unknown> = {};
      if (sec === "dash") args = { q: rest ?? "" };
      else {
        try {
          args = rest ? JSON.parse(rest) : {};
        } catch {
          args = {};
        }
      }
      setPlayer(null);
      setClubPage(null);
      setComparePair(null);
      openAnalytics(sec, sub ?? "", args);
      return;
    }
    if ((screens as string[]).includes(t)) {
      setPlayer(null);
      setClubPage(null);
      setComparePair(null);
      setTab(t as Tab);
    }
  };

  const activeScreenCtx: ScreenContext = {
    screen: tab,
    player_id: player,
    club_id: clubPage,
    compare_a: comparePair?.a ?? null,
    compare_b: comparePair?.b ?? null,
    prospect_id: transferCtx.prospect_id ?? manage,
    offer_draft: transferCtx.offer_draft ?? null,
    focused_slot: tab === "tactics" ? tacticsFocusSlot : null,
  };

  const activeScreenLabel = transferCtx.prospect_id !== null
    ? `Transfer Room${transferCtx.prospect_name ? ` · ${transferCtx.prospect_name}` : ""}`
    : comparePair
      ? "Player Comparison"
      : player !== null
        ? "Player Profile"
        : clubPage !== null
          ? "Club Page"
          : (labels[tab] ?? tab);

  const navValue = {
    openClub: (id: number) => {
      // The club page sits under the player profile, so close the profile and auto-park any open chat.
      parkOpenChat();
      setPlayer(null);
      setClubPage(id);
    },
    openPlayer: setPlayer,
    openScoutReport: setScoutReportPlayer,
    openNpc: setNpc,
    openCompetition: (id?: number | null, intlKey?: string | null) => setCompDetail({ id: id ?? null, intlKey: intlKey ?? null }),
    openChat: (who: Who) => {
      const kind = talkKindFor(who);
      if (kind) setQuickChat(kind);
    },
    openDockedChat: (kind: TalkKind) => {
      setQuickChat(null);
      setDockedChat({ kind, nonce: Date.now() + Math.random() });
    },
    openHoliday: () => setHolidayOpen(true),
    openCompare: (id: number, secondId?: number | null) => setComparePair({ a: id, b: secondId ?? null }),
    openApproach: (id: number) => {
      setPlayer(null);
      setManage(id);
    },
    openKickfeed: (author: { kind: "player" | "club"; id: number }) => setKickfeedAuthor(author),
    openStudio: (target: { kind: "player" | "club"; id: number }) =>
      window.dispatchEvent(new CustomEvent("fsw-studio-open", { detail: { target } })),
    presentFromChat: (req: ChatPresentRequest) => {
      if (req.target) {
        if (!chatReturnTo && req.target !== tab) setChatReturnTo(tab);
        openChatTarget(req.target);
      }
      if (req.handoff) {
        setDockedChat({ id: req.handoff.convId, kind: req.handoff.kind, initialView: req.handoff.view });
      }
    },
    returnFromChat: () => {
      if (!chatReturnTo) return;
      const dest = chatReturnTo;
      setChatReturnTo(null);
      setPlayer(null);
      setClubPage(null);
      setComparePair(null);
      setTab(dest);
    },
    chatReturnLabel: chatReturnTo && chatReturnTo !== tab ? (labels[chatReturnTo] ?? chatReturnTo) : null,
    activeScreenCtx,
    activeScreenLabel,
    setChatDockedLayout,
    chatDocked: chatDockedLayout,
    setTransferContext: (ctx: { prospect_id: number | null; prospect_name?: string | null; offer_draft?: OfferDraft | null }) => {
      setTransferCtx((prev) => {
        if (
          prev.prospect_id === ctx.prospect_id &&
          prev.prospect_name === ctx.prospect_name &&
          JSON.stringify(prev.offer_draft ?? null) === JSON.stringify(ctx.offer_draft ?? null)
        ) {
          return prev;
        }
        return ctx;
      });
    },
    setTacticsFocusSlot,
    applySuggestedOffer: (offer: SuggestedOffer) => {
      (window as unknown as { __fswPendingOffer?: SuggestedOffer }).__fswPendingOffer = offer;
      if (transferCtx.prospect_id !== offer.player_id && manage !== offer.player_id) {
        setPlayer(null);
        setClubPage(null);
        setComparePair(null);
        setManage(offer.player_id);
      }
      window.dispatchEvent(new CustomEvent("fsw-apply-offer", { detail: offer }));
    },
    applySuggestedTactic: async (convId: number | null, tactic: SuggestedTactic) => {
      const res = await api.talkApplyTactic(convId, tactic);
      setStepNote(res.message);
      reload();
      return res;
    },
    proceedSchedule: () => {
      void proceed();
    },
    notify: (message: string) => {
      setStepNote(message);
    },
  };

  const defaultStudioTarget: Target = header.out_of_work ? { kind: "user" } : { kind: "club", id: header.club_id };
  const studioOverlays = (
    <>
      {artOpen && (
        <Suspense fallback={null}>
          <PortraitSettings onClose={() => setArtOpen(false)} />
        </Suspense>
      )}
      {studioOpen && (
        <Suspense fallback={null}>
          <StudioDialog
            key={`${JSON.stringify(studioOpen.target ?? defaultStudioTarget)}:${studioOpen.kind ?? ""}:${studioOpen.mode ?? ""}:${studioOpen.picture ?? ""}`}
            target={studioOpen.target ?? defaultStudioTarget}
            initialKind={studioOpen.kind}
            initialMode={studioOpen.mode}
            initialPicture={studioOpen.picture}
            onClose={() => setStudioOpen(false)}
            onSettings={() => setArtOpen(true)}
          />
        </Suspense>
      )}
      {browseOpen && (
        <Suspense fallback={null}>
          <StudioBrowser
            onClose={() => setBrowseOpen(false)}
            onOpen={(t) => {
              setBrowseOpen(false);
              window.dispatchEvent(new CustomEvent("fsw-studio-open", { detail: { target: t } }));
            }}
          />
        </Suspense>
      )}
      <StudioJobs />
    </>
  );

  const isDeadlineDay = header.date.endsWith("-08-31") || header.date.endsWith("-01-31");

  if (overlay?.kind === "live") {
    return (
      <GameNavProvider value={navValue}>
        <ContextMenu ownPlayerIds={ownPlayerIds} onToast={setStepNote} />
        <Suspense fallback={<p className="muted" style={{ padding: 24 }}>Loading live match…</p>}>
          <LiveMatchScreen
            start={overlay.start}
            onPlayer={setPlayer}
            onDone={(played) => {
              setOverlay({ kind: "match", played, watch: false });
              setSaved(false);
              reload();
            }}
          />
          {player !== null && <PlayerProfile playerId={player} onClose={() => setPlayer(null)} />}
          {compDetail && (
            <CompetitionDetailDialog
              competitionId={compDetail.id}
              intlKey={compDetail.intlKey}
              clubId={header.club_id}
              onClose={() => setCompDetail(null)}
            />
          )}
          {comparePair !== null && (
            <PlayerCompareDialog
              playerAId={comparePair.a}
              initialPlayerBId={comparePair.b ?? null}
              onChangeB={(b) => setComparePair((prev) => (prev ? { ...prev, b } : prev))}
              onClose={() => setComparePair(null)}
            />
          )}
          {kickfeedAuthor && (
            <KickfeedAuthorDialog author={kickfeedAuthor} onClose={() => setKickfeedAuthor(null)} />
          )}
          {studioOverlays}
        </Suspense>
      </GameNavProvider>
    );
  }

  if (overlay?.kind === "match") {
    return (
      <Suspense fallback={<p className="muted" style={{ padding: 24 }}>Loading match…</p>}>
        <MatchScreen
          played={overlay.played}
          watch={overlay.watch}
          userClub={header.club_id}
          saved={overlay.saved}
          onDone={() => setOverlay(null)}
        />
      </Suspense>
    );
  }

  const shellVars: React.CSSProperties = {
    ...clubVars(header.kit.primary, header.kit.secondary),
    ["--custom-side-w" as string]: `${shell.sidebarWidth}px`,
    ["--custom-card-radius" as string]: `${shell.cardRadius}px`,
    ["--custom-content-max" as string]: shell.contentMaxWidth ? `${shell.contentMaxWidth}px` : "none",
    ...(shell.accentOverride ? { ["--accent" as string]: shell.accentOverride } : {}),
    ...(shell.sidebarBgOverride ? { ["--side-bg" as string]: shell.sidebarBgOverride } : {}),
  };

  const moduleCtx = {
    header,
    refresh,
    bootstrapPortal: bootstrap?.portal ?? null,
    busy: busy !== null,
    busyLabel: busy,
    trades,
    screens,
    anLink,
    compPage,
    setCompPage,
    onTab: setTab,
    onChange: reload,
    onPlayer: setPlayer,
    onManage: trades ? setManage : undefined,
    onResume: setResume,
    onContinue: proceed,
    onDeadlineDay: () => setDeadlineOpen(true),
    onOpenAnalytics: openAnalytics,
    onWatchSaved: (m: { played: PlayedMatch; info: SavedMatchInfo }) => setOverlay({ kind: "match", played: m.played, watch: true, saved: m.info }),
    onWatchLast: (played: PlayedMatch) => setOverlay({ kind: "match", played, watch: true }),
    onReadKickfeed: syncHeader,
    onHeaderSync: syncHeader,
    pendingInboxKey,
    onOpenInboxItem: (key: string) => {
      setPendingInboxKey(key);
      setTab("inbox");
    },
    onConsumeInboxKey: () => setPendingInboxKey(null),
  };

  const isCustomPage = tab.startsWith("custom:");
  const isCustomHome = tab === "home" && activeLayout.customizeHome;
  const isV3Topbar =
    (prefs.uiVersion === "v4" && prefs.v4Layout !== "sidebar") ||
    (prefs.uiVersion === "v3" && prefs.v3Layout !== "sidebar");
  const isV3Sidebar =
    (prefs.uiVersion === "v4" && prefs.v4Layout === "sidebar") ||
    (prefs.uiVersion === "v3" && prefs.v3Layout === "sidebar");

  return (
    <GameNavProvider value={navValue}>
    <CareerModuleProvider value={moduleCtx}>
    <ContextMenu onNavigate={(t) => setTab(t as Tab)} ownPlayerIds={ownPlayerIds} onToast={setStepNote} />
    <NameIndexProvider refresh={dayRefresh}>
    <div className={`shell career ${isV3Topbar ? "v3-shell" : ""} ${isV3Sidebar ? "v3-sidebar-shell" : ""} ${prefs.uiVersion === "v4" ? "v4-broadcast-shell" : ""} density-${shell.contentDensity} ${liveEditActive ? "has-live-edit" : ""} ${chatDockedLayout ? "chat-docked" : ""}`} style={shellVars}>
      {prefs.uiVersion === "v4" && (
        <div className="v4-studio-backdrop" aria-hidden="true">
          <img src={backdropForTab(tab)} alt="" className="v4-studio-photo" />
          <div className="v4-studio-beams" />
          <div className="v4-studio-carbon" />
        </div>
      )}
      {!isV3Topbar && (
      <aside className="sidebar">
        {shell.showClubBrand && (
          <div className="brand club-brand">
            <Crest club={header.club_id} seed={header.kit.crest} primary={header.kit.primary} secondary={header.kit.secondary} code={header.kit.code} size={34} />
            <div>
              <strong>{header.club}</strong>
              <small>{seat}</small>
            </div>
          </div>
        )}
        <SideMenu
          groups={groups}
          tab={tab}
          onGo={setTab}
          onFind={() => setGoToOpen(true)}
          shell={shell}
          liveEdit={liveEditActive}
          onOpenMenuBuilder={openLayoutStudio}
        />
        {shell.showSidebarStats && (
          <div className="stats">
            <div>
              Season {header.season}/{String((header.season + 1) % 100).padStart(2, "0")}
            </div>
            <div>{header.position && header.played > 0 ? `${ordinal(header.position)} after ${header.played}` : "Season not started"}</div>
            <div>Board expects {ordinal(header.expected_position)}</div>
            <div className={header.balance < 0 ? "negative" : ""}>Balance <CountUp value={header.balance} format={money} /></div>
            {header.editor_used && <div className="tag warn">Editor used</div>}
          </div>
        )}
        {shell.showSidebarTools && (
          <div className="aside-tools">
            <button className="tool" onClick={() => setOptionsOpen(true)} data-tip="Options: themes, layouts, help tips and AI settings (Ctrl+,)" aria-label="Options">
              <Icon name="tool:options" size={16} />
              <span className="nav-label">Options</span>
            </button>
            <button className="tool" onClick={() => setSavesOpen(true)} data-tip="Saved games: slots, loading and autosave (Ctrl+Shift+S)" aria-label="Saved games">
              <Icon name="tool:saves" size={16} />
              <span className="nav-label">Saves</span>
            </button>
            <button className="tool" onClick={() => setKeysOpen(true)} data-tip="Every keyboard shortcut (?)" aria-label="Shortcuts">
              <Icon name="tool:keys" size={16} />
              <span className="nav-label">Keys</span>
            </button>
            <button className="tool" onClick={() => setAiOpen(true)} data-tip="AI chat: local or online AI for conversations" aria-label="AI chat">
              <Icon name="tool:ai" size={16} />
              <span className="nav-label">AI chat</span>
            </button>
            <button className="tool" onClick={() => openStudioHub()} data-tip="Image studio: AI and uploaded pictures for people, kits, crest and stadium" aria-label="Image studio">
              <Icon name="tool:portraits" size={16} />
              <span className="nav-label">Studio</span>
            </button>
            <button className="tool" onClick={exit} disabled={busy !== null} data-tip="Save the career and go back to the start" aria-label="Save and exit">
              <Icon name="tool:exit" size={16} />
              <span className="nav-label">Exit</span>
            </button>
          </div>
        )}
      </aside>
      )}
      <div className="career-main">
        {isV3Topbar ? (
          <V3TopBar
            header={header}
            groups={groups}
            tab={tab}
            busy={busy}
            over={over}
            saved={saved}
            error={error}
            isDeadlineDay={isDeadlineDay}
            canBack={history.canBack}
            canForward={history.canForward}
            showLocationBar={shell.showLocationBar}
            refresh={refresh}
            onBack={history.back}
            onForward={history.forward}
            onGo={(t) => {
              if (t === "location") {
                setPlayer(null);
                setClubPage(null);
                setFullPageEntity(null);
              }
              setTab(t);
            }}
            onResetCompPage={() => setCompPage(null)}
            onProceed={proceed}
            agendaView={agendaView}
            onAgendaViewUpdate={setAgendaView}
            continuePrefs={continuePrefs}
            onContinuePrefsChange={updateContinuePrefs}
            onWaitMinutes={waitMinutes}
            onSave={save}
            onFind={() => setGoToOpen(true)}
            onOptions={() => setOptionsOpen(true)}
            onSaves={() => setSavesOpen(true)}
            onAi={() => setAiOpen(true)}
            onStudio={() => openStudioHub()}
            onExit={exit}
            onDeadlineDay={() => setDeadlineOpen(true)}
            onReload={reload}
            onOngoing={setOngoing}
            onNotify={setStepNote}
          />
        ) : (
        <header className="topbar game-header">
          <div className="gh-row">
            {shell.showHeaderHistory && (
              <span className="history-nav">
                <button className="gh-btn" onClick={history.back} disabled={!history.canBack} aria-label="Back" data-tip="Back to the last screen (Alt+← or Backspace)">
                  ‹
                </button>
                <button className="gh-btn" onClick={history.forward} disabled={!history.canForward} aria-label="Forward" data-tip="Forward again (Alt+→)">
                  ›
                </button>
              </span>
            )}
            <div className="gh-title">
              <h1>{labels[tab] ?? "Home"}</h1>
              {shell.showHeaderSubtitle && (
                <small>
                  <ClubLink id={header.club_id} name={header.club} /> · <CompetitionLink id={header.competition_id} name={header.competition} />
                </small>
              )}
            </div>
            <div className="gh-right">
              {error && <span className="error small">{error}</span>}
              {isDeadlineDay && !over && (
                <button className="gh-btn wide deadline-btn" onClick={() => setDeadlineOpen(true)} data-tip="Enter live hour-by-hour Transfer Deadline Day event">
                  Deadline Day
                </button>
              )}
              {shell.showHeaderSave && (
                <button
                  className={`gh-save ${saved ? "is-saved" : ""}`}
                  onClick={save}
                  disabled={busy !== null || over}
                  data-tip="Save the slot you are playing (Ctrl+S)"
                >
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
                    {saved ? (
                      <path d="M5 13l4 4L19 7" />
                    ) : (
                      <>
                        <path d="M5 4h11l3 3v13H5z" />
                        <path d="M8 4v5h7V4M8 20v-6h8v6" />
                      </>
                    )}
                  </svg>
                  <span>{saved ? "Saved" : "Save"}</span>
                </button>
              )}
              {shell.showHeaderDate && (
                <div className="gh-date">
                  <div className="gh-date-top">
                    <strong>{niceDate(header.date)}</strong>
                  </div>
                  {header.next_fixture && <NextMatch f={header.next_fixture} clubId={header.club_id} today={header.date} />}
                </div>
              )}
              <ContinueSplitButton
                view={agendaView}
                header={header}
                busy={busy}
                disabled={over}
                prefs={continuePrefs}
                onPrefsChange={updateContinuePrefs}
                onAdvance={proceed}
                onWait={waitMinutes}
                variant="classic"
              />
            </div>
          </div>
          <div className="gh-sub">
            {activeHub?.item.subtabs && activeHub.item.subtabs.length > 1 ? (
              <div className="gh-tabs hub-header-tabs" role="tablist" aria-label={`${activeHub.item.label} sections`}>
                {activeHub.item.subtabs.map((s) => (
                  <button
                    key={s.key}
                    type="button"
                    role="tab"
                    aria-selected={tab === s.key}
                    className={`hub-htab ${tab === s.key ? "active" : ""}`}
                    data-tip={s.tip}
                    onClick={() => {
                      if (s.key === "competitions") setCompPage(null);
                      setTab(s.key);
                    }}
                  >
                    <span>{s.label}</span>
                    {s.badge && <span className="badge">{s.badge}</span>}
                  </button>
                ))}
              </div>
            ) : (
              <div className="gh-tabs" ref={setTabSlot} />
            )}
            {shell.showLocationBar && (
              <LocationBar
                refresh={refresh}
                onChange={reload}
                onOpen={() => {
                  setPlayer(null);
                  setClubPage(null);
                  setFullPageEntity(null);
                  setTab("location");
                }}
                onOngoing={setOngoing}
                onGoToMatch={proceed}
                onNotify={setStepNote}
                externalView={agendaView}
                onViewUpdate={setAgendaView}
              />
            )}
          </div>
        </header>
        )}
        <div className={`career-workspace ${assistantDock === "right" ? "is-assistant-right" : ""}`}>
        <HeaderSlotProvider value={tabSlot}>
        <main className="content" ref={contentRef}>
          {knockChat && (
            <Suspense fallback={null}>
              <ChatDialog
                kind={knockChat}
                hostedByCareer
                onLiveChange={reload}
                onClose={(changed) => {
                  setKnockChat(null);
                  setChatReturnTo(null);
                  if (changed) reload();
                }}
              />
            </Suspense>
          )}
          {(isV3Topbar || (activeHub?.item.subtabs && activeHub.item.subtabs.length > 1)) && (
            <div className={`child-tabs-slot ${isV3Topbar ? "v3-screen-tabs" : ""}`} ref={setTabSlot} />
          )}
          {header.retired_spectator && (
            <div className="car-spectator-banner" role="region" aria-label="Spectator mode">
              <div className="car-spectator-copy">
                <span className="car-spectator-kicker">Spectator Mode · Retired</span>
                <span className="car-spectator-sub">
                  Watching the football world unfold ({niceDate(header.date)}). Continue day by day, simulate ahead, or step back in as a new manager.
                </span>
              </div>
              <div className="car-spectator-actions">
                <button type="button" className="secondary small" onClick={() => setTab("holiday")}>
                  Simulate / Holiday
                </button>
                <button type="button" className="small" onClick={() => setNewManagerOpen(true)}>
                  Start New Manager
                </button>
                <button type="button" className="secondary small" onClick={exit}>
                  Main Menu
                </button>
              </div>
            </div>
          )}
          <div className="career-content-inner">
            <ErrorBoundary
              scope="pane"
              resetLabel="Back to the home screen"
              resetKey={`${tab}|${fullPageEntity?.kind ?? ""}|${fullPageEntity?.id ?? ""}`}
              onReset={() => {
                setFullPageEntity(null);
                setTab("home");
              }}
            >
            {fullPageEntity?.kind === "player" ? (
              <Suspense fallback={<p className="muted">Loading…</p>}>
                <PlayerProfile
                  key={`fp-player-${fullPageEntity.id}`}
                  playerId={fullPageEntity.id}
                  fullPage
                  onClose={() => setFullPageEntity(null)}
                  onContact={talk || resume ? undefined : (k) => {
                    setFullPageEntity(null);
                    setTalk(k);
                  }}
                  onManage={
                    trades
                      ? (id) => {
                          setFullPageEntity(null);
                          setManage(id);
                        }
                      : undefined
                  }
                />
              </Suspense>
            ) : fullPageEntity?.kind === "club" ? (
              <Suspense fallback={<p className="muted">Loading…</p>}>
                <ClubPage
                  key={`fp-club-${fullPageEntity.id}-${clubStamp}`}
                  clubId={fullPageEntity.id}
                  fullPage
                  onClose={() => setFullPageEntity(null)}
                  onScout={trades ? (id) => setScoutClub(id) : undefined}
                />
              </Suspense>
            ) : isCustomPage ? (
              <Suspense fallback={<p className="muted">Loading…</p>}>
                <CustomPageView pageId={tab.slice("custom:".length)} liveEdit={liveEditActive} onGoDevStudio={openLayoutStudio} />
              </Suspense>
            ) : isCustomHome ? (
              <Suspense fallback={<p className="muted">Loading…</p>}>
                <CustomPageView pageId="home" liveEdit={liveEditActive} onGoDevStudio={openLayoutStudio} />
              </Suspense>
            ) : (
              <ScreenRenderer screenKey={tab} />
            )}
            </ErrorBoundary>
          </div>
        </main>
        </HeaderSlotProvider>
        <AssistantDock
          key={header.career_uid || `${header.club_id}-${header.seat_title}`}
          logKey={header.career_uid || `${header.club_id}-${header.seat_title}`}
          date={header.date}
          screens={[
            ...flatScreens.map((s) => ({ key: s.key, label: s.label, tip: s.tip, group: s.where })),
            {
              key: "studio",
              label: "Image studio",
              tip: "Create, edit or upload pictures: AI portraits, action shots and celebrations for any player, staff member or contact; put anyone in the club kit with crest and sponsor; and the club's crest, logo, kits, stadium and facility pictures. Open it from a profile picture or Club info",
            },
          ]}
          onAction={assistantAction}
          onChanged={reload}
          disabled={header.sacked}
          dock={assistantDock}
          onDockChange={setAssistantDock}
          onLayoutChange={setAssistantLayout}
        />
        </div>
        {!person && !header.sacked && (
          <SituationAlert
            refresh={dayRefresh}
            today={header.date}
            alertCount={header.facility_alerts}
            onChange={reload}
            onOpen={() => setTab("facilities")}
          />
        )}
        <OpenChatsPill
          onResume={(c) => {
            if (dockedChat?.id === c.id) setDockedChat(null);
            setResume({ id: c.id, kind: c.kind });
          }}
        />
        <BottomRightStack
          phoneOpen={phoneDrawerOpen}
          compactBottom={assistantDock === "right"}
          rightOffset={assistantRightOffset}
        >
          {stepNote && (
            <div
              key={stepNoteSeq}
              className={`step-note${/warning:/i.test(stepNote) ? " is-warn" : ""}`}
              role="status"
              onMouseEnter={() => setStepNoteHovered(true)}
              onMouseLeave={() => setStepNoteHovered(false)}
            >
              <div style={{ display: "grid", gap: 8, flex: 1, minWidth: 0 }}>
                <span>{stepNote}</span>
                {stepKnock && (
                  <div className="row tight" style={{ flexWrap: "wrap" }}>
                    <button
                      type="button"
                      className="small"
                      onClick={() => {
                        const tk = talkKindFor(stepKnock.who);
                        setStepNote(null);
                        setStepKnock(null);
                        if (tk) setKnockChat(tk);
                        else setTab("contacts");
                      }}
                    >
                      Talk face to face
                    </button>
                    <button
                      type="button"
                      className="secondary small"
                      onClick={async () => {
                        const reqId = stepKnock.request_id;
                        setStepNote(null);
                        setStepKnock(null);
                        await commsApi.declineRequest(reqId).catch(() => {});
                        reload();
                      }}
                      data-tip="Turn them away (costs a little trust)"
                    >
                      Turn away
                    </button>
                    <button
                      type="button"
                      className="link small"
                      onClick={() => {
                        setStepNote(null);
                        setStepKnock(null);
                        setTab("contacts");
                      }}
                    >
                      Contacts
                    </button>
                  </div>
                )}
              </div>
              <button
                className="link small"
                onClick={() => {
                  setStepNote(null);
                  setStepKnock(null);
                }}
                aria-label="Dismiss"
              >
                ×
              </button>
            </div>
          )}
          {tour && overlay === null && <Tour header={header} onTab={(t) => setTab(t)} onDone={() => onTourDone?.()} />}
          {vipToast && (() => {
            const vip = vipToast.arrival;
            const copy = formatVipAlertCopy(vip);
            const tk = talkKindFor(vip.who);
            return (
              <div
                key={`vip-${vipToast.seq}`}
                className="step-note is-vip"
                role="status"
                aria-label={`VIP arrival: ${vip.name}`}
              >
                <ChatFace who={vip.who} name={vip.name} size={38} reaction={null} link={false} />
                <div style={{ display: "grid", gap: 5, flex: 1, minWidth: 0 }}>
                  <span className="step-note-vip-kicker">Assistant · VIP Arrival</span>
                  <strong>{copy.title}</strong>
                  <span className="step-note-vip-sub">{copy.body}</span>
                  <div className="row tight" style={{ flexWrap: "wrap", marginTop: 2 }}>
                    {vip.same_place && tk ? (
                      <button
                        type="button"
                        className="small"
                        onClick={() => {
                          setVipToast(null);
                          setKnockChat(tk);
                        }}
                      >
                        {copy.primaryActionLabel}
                      </button>
                    ) : !vip.same_place ? (
                      <button
                        type="button"
                        className="small"
                        onClick={async () => {
                          setVipToast(null);
                          try {
                            const res = await agendaApi.go(vip.place);
                            setAgendaView(res.view);
                            reportVipArrivals(res.view.vip_arrivals);
                            if (res.message) {
                              publishLocationNotice(res.message, res.view);
                              setStepNote(res.message);
                            }
                            setPlayer(null);
                            setClubPage(null);
                            setFullPageEntity(null);
                            setTab("location");
                            await reload();
                          } catch (e) {
                            setStepNote(String(e));
                          }
                        }}
                      >
                        {copy.primaryActionLabel}
                      </button>
                    ) : null}
                    <button
                      type="button"
                      className="secondary small"
                      onClick={() => {
                        setVipToast(null);
                        openPhone(
                          vip.phone_sender_who
                            ? { app: "kickchat", dmWho: vip.phone_sender_who }
                            : { app: "kickchat" },
                        );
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
                    setVipToast(null);
                  }}
                >
                  ×
                </button>
              </div>
            );
          })()}
          <PhoneDock
            refresh={refresh + phoneRefresh}
            disabled={header.sacked}
            initialBadge={bootstrap?.phone_badge ?? null}
            onStartPhoneCall={(kind, opening) => setPhoneCall({ kind, opening })}
            onResumeOpenChat={(c) => {
              if (dockedChat?.id === c.id) setDockedChat(null);
              setResume({ id: c.id, kind: c.kind });
            }}
            onExpandKickfeed={() => setTab("kickfeed")}
            onExpandNews={() => setTab("news")}
            onChanged={reload}
            onOpenChange={setPhoneDrawerOpen}
          />
        </BottomRightStack>
        {liveEditActive && (
          <Suspense fallback={null}>
            <LiveEditBar tab={tab} today={header.date} onTab={setTab} onOpenStudioLayout={openLayoutStudio} />
          </Suspense>
        )}
      </div>

      <Suspense fallback={null}>
        {manage !== null && (
          <ProspectDialog
            playerId={manage}
            today={header.date}
            onClose={() => {
              setManage(null);
              reload();
            }}
            onView={() => undefined}
            onDetails={setPlayer}
          />
        )}
        {talk && (
          <ChatDialog
            kind={talk}
            hostedByCareer
            onLiveChange={reload}
            onClose={(changed) => {
              setTalk(null);
              setChatReturnTo(null);
              if (changed) reload();
            }}
          />
        )}
        {phoneCall && (
          <ChatDialog
            kind={phoneCall.kind}
            opening={phoneCall.opening}
            hostedByCareer
            onLiveChange={reload}
            onClose={(changed) => {
              setPhoneCall(null);
              setChatReturnTo(null);
              if (changed) reload();
            }}
          />
        )}
      </Suspense>
      {visit && (
        <Suspense fallback={null}>
          <TrainingGround {...visit} refresh={refresh} onClose={() => setVisit(undefined)} />
        </Suspense>
      )}
      {upcoming && (
        <UpcomingDialog
          up={upcoming}
          onClose={() => setUpcoming(null)}
          onGo={() => {
            const up = upcoming;
            setUpcoming(null);
            if (up.home) {
              void (agendaView ? Promise.resolve(agendaView) : agendaApi.hud()).then((v) => {
                const mins = v.trip_home?.minutes ?? 30;
                const matchRisk = evaluateActivityRisk(v, `Travelling home now (${mins} min)`, mins, "Travel home anyway");
                moveGuard.guard({
                  question: "Travel home now?",
                  move: true,
                  inPerson: v.in_person,
                  matchRisk,
                  onGoToMatch: () => void proceed(),
                  run: () => tripHome("now"),
                });
              });
            } else proceed();
          }}
          onCancel={
            upcoming.entry !== null
              ? () =>
                  guard("Calling it off…", async () => {
                    const r = await agendaApi.cancel(upcoming.entry!);
                    setStepNote(r.message);
                    setUpcoming(null);
                    await reload();
                  })
              : undefined
          }
          onLater={() => tripHome("later")}
          onStay={() => tripHome("stay")}
          onHandOver={
            upcoming.entry !== null && upcoming.meeting
              ? () => {
                  const up = upcoming;
                  setUpcoming(null);
                  handOver(up.entry!, up.title);
                }
              : undefined
          }
        />
      )}
      {ongoing && (
        <InProgressDialog
          on={ongoing}
          onClose={() => setOngoing(null)}
          onRejoin={() => {
            const o = ongoing;
            setOngoing(null);
            if (o.conv !== null) setResume({ id: o.conv, kind: o.press ? { kind: "press", fixture: null } : { kind: "team" } });
            else joinMeeting(o.entry);
          }}
          onHandOver={() => {
            const o = ongoing;
            setOngoing(null);
            handOver(o.entry, o.title);
          }}
          onSkip={() => {
            const o = ongoing;
            setOngoing(null);
            skipMeeting(o.entry, o.title);
          }}
        />
      )}
      {report && <ReportDialog title={report.title} report={report.report} onClose={() => setReport(null)} />}
      {moveGuard.dialog}
      <Suspense fallback={null}>
        {resume && (
          <ChatDialog
            kind={resume.kind}
            resumeId={resume.id}
            hostedByCareer
            onLiveChange={reload}
            onClose={(changed) => {
              const closedId = resume.id;
              setResume(null);
              setChatReturnTo(null);
              if (shouldClearStepNoteOnConversationClose(stepNoteMetaRef.current, closedId, changed)) {
                setStepNote(null);
                setStepKnock(null);
              }
              if (changed) reload();
            }}
          />
        )}
        {clubPage !== null && (
          <ClubPage
            key={clubStamp}
            clubId={clubPage}
            onClose={() => setClubPage(null)}
            onScout={trades ? (id) => setScoutClub(id) : undefined}
            onOpenFullPage={() => {
              parkOpenChat();
              const id = clubPage;
              setClubPage(null);
              setPlayer(null);
              setFullPageEntity({ kind: "club", id });
            }}
          />
        )}
        {scoutClub !== null && <ScoutClubDialog
            clubId={scoutClub}
            onClose={() => {
              setScoutClub(null);
              setClubStamp((n) => n + 1);
            }}
          />}
        {aiOpen && <AiSettings onClose={() => setAiOpen(false)} />}
        {optionsOpen && <OptionsDialog name={header.person_name ?? undefined} onClose={() => setOptionsOpen(false)} onShortcuts={() => { setOptionsOpen(false); setKeysOpen(true); }} />}
        {savesOpen && <SavesDialog gameDate={header.date} onClose={() => setSavesOpen(false)} onLoaded={(l, b) => { setSavesOpen(false); onLoaded(l, b); }} />}
        {keysOpen && <ShortcutsHelp labels={labels} onClose={() => setKeysOpen(false)} />}
      </Suspense>
      {goToOpen && (
        <GoTo
          groups={groups}
          allScreens={flatScreens}
          recent={recent}
          tools={goToTools}
          onGo={(t) => {
            parkOpenChat();
            setPlayer(null);
            setClubPage(null);
            setTab(t);
          }}
          onAsk={(text) => window.dispatchEvent(new CustomEvent("fsw-assistant-ask", { detail: text }))}
          onClose={() => setGoToOpen(false)}
        />
      )}
      {studioOverlays}
      {goPending && <div className="go-pending">Go to… press a letter (? lists them)</div>}
      <Suspense fallback={null}>
        {npc && <NpcCardDialog key={`${npc.kind}:${"id" in npc ? npc.id : 0}`} who={npc} onClose={() => setNpc(null)} />}
        {player !== null && (
          <PlayerProfile
            key={player}
            playerId={player}
            onClose={() => setPlayer(null)}
            onOpenFullPage={() => {
              parkOpenChat();
              const id = player;
              setPlayer(null);
              setClubPage(null);
              setFullPageEntity({ kind: "player", id });
            }}
            onContact={talk || resume ? undefined : (k) => {
              setPlayer(null);
              setClubPage(null);
              setTalk(k);
            }}
            onManage={
              trades
                ? (id) => {
                    setPlayer(null);
                    setManage(id);
                  }
                : undefined
            }
          />
        )}
        {scoutReportPlayer !== null && (
          <ScoutReportDialog
            key={scoutReportPlayer}
            playerId={scoutReportPlayer}
            onClose={() => setScoutReportPlayer(null)}
            onTalks={
              trades
                ? (id) => {
                    setScoutReportPlayer(null);
                    setManage(id);
                  }
                : undefined
            }
          />
        )}

        {overlay?.kind === "intl_prematch" && (
          <IntlPreMatch
            fixture={overlay.fixture}
            busy={busy}
            onPlay={playIntl}
            onSquad={() => {
              setOverlay(null);
              setTab("page:international");
            }}
            onClose={() => setOverlay(null)}
          />
        )}

        {overlay?.kind === "prematch" && header.next_fixture && (
          <PreMatch
            fixture={header.next_fixture}
            header={header}
            busy={busy === "Advancing…" || busy === "Opening matchday…" ? null : busy}
            onPlay={play}
            onTactics={() => {
              setOverlay(null);
              if (deferredPortalRefreshRef.current) {
                deferredPortalRefreshRef.current = false;
                setRefresh((r) => r + 1);
                setDayRefresh((r) => r + 1);
              }
              setTab("tactics");
            }}
            onClose={() => {
              setOverlay(null);
              if (deferredPortalRefreshRef.current) {
                deferredPortalRefreshRef.current = false;
                setRefresh((r) => r + 1);
                setDayRefresh((r) => r + 1);
              }
            }}
          />
        )}
      </Suspense>

      {overlay?.kind === "season_end" && (
        <div className="modal-backdrop">
          <div className="modal">
            <h2>
              Season {overlay.year}/{String((overlay.year + 1) % 100).padStart(2, "0")} is over
            </h2>
            <p>
              Promotions, relegations, contracts, retirements and the youth intake are done. The new fixtures are out.
              Your inbox has the details.
            </p>
            <div className="row end">
              <button className="secondary" onClick={() => { setOverlay(null); setTab("history"); }}>
                See history
              </button>
              <button onClick={() => { setOverlay(null); setTab("inbox"); }}>Read inbox</button>
            </div>
          </div>
        </div>
      )}

      {overlay?.kind === "sacked" && (
        <div className="modal-backdrop">
          <div className="modal">
            <h2>{person ? "Your career is over" : header.out_of_work ? "You are out of work" : "You have been sacked"}</h2>
            <p>
              {person
                ? "Your inbox has the details. This career is over."
                : header.out_of_work
                  ? `Your time at ${header.club} is over, but your career is not. The job centre lists the clubs looking for a manager; apply, and let the days pass while they decide.`
                  : `The board has lost patience with results at ${header.club}. This career is over.`}
            </p>
            <div className="row end">
              <button className="secondary" onClick={() => { setOverlay(null); setTab("inbox"); }}>
                Read the letter
              </button>
              {header.out_of_work ? (
                <button onClick={() => { setOverlay(null); setTab("page:jobs"); }}>Open the job centre</button>
              ) : (
                <button onClick={exit}>Back to start</button>
              )}
            </div>
          </div>
        </div>
      )}
      {compDetail && (
        <Suspense fallback={null}>
          <CompetitionDetailDialog
            competitionId={compDetail.id}
            intlKey={compDetail.intlKey}
            clubId={header.club_id}
            onClose={() => setCompDetail(null)}
            onOpenFullPage={() => {
              parkOpenChat();
              setCompPage(compDetail);
              setCompDetail(null);
              setTab("competitions");
            }}
          />
        </Suspense>
      )}
      {comparePair !== null && (
        <Suspense fallback={null}>
          <PlayerCompareDialog
            playerAId={comparePair.a}
            initialPlayerBId={comparePair.b ?? null}
            onChangeB={(b) => setComparePair((prev) => (prev ? { ...prev, b } : prev))}
            onClose={() => setComparePair(null)}
          />
        </Suspense>
      )}
      {deadlineOpen && (
        <Suspense fallback={null}>
          <DeadlineDayDialog
            onClose={() => setDeadlineOpen(false)}
            onApproach={(id) => {
              setDeadlineOpen(false);
              setManage(id);
            }}
            onChange={reload}
          />
        </Suspense>
      )}
      <Suspense fallback={null}>
        {holidayOpen && (
          <HolidayDialog
            today={header.date}
            onClose={() => setHolidayOpen(false)}
            onDone={async () => {
              try {
                setHeader(await api.careerHeader());
              } catch {
                /* ignore */
              }
              setRefresh((n) => n + 1);
              setDayRefresh((n) => n + 1);
            }}
          />
        )}
        {newManagerOpen && (
          <RetireLegacyModal
            initialStep="new_manager"
            currentDate={header.date}
            onContinueSpectator={() => setNewManagerOpen(false)}
            onStartedNewManager={(nextHeader) => {
              setNewManagerOpen(false);
              setHeader(nextHeader);
              setOverlay(null);
              setTab("home");
              setRefresh((n) => n + 1);
              setDayRefresh((n) => n + 1);
            }}
            onMainMenu={() => {
              setNewManagerOpen(false);
              exit();
            }}
            onClose={() => setNewManagerOpen(false)}
          />
        )}
        {quickChat && (
          <ChatDialog
            kind={quickChat}
            hostedByCareer
            onLiveChange={reload}
            onClose={(changed) => {
              setQuickChat(null);
              setChatReturnTo(null);
              if (changed) {
                setRefresh((n) => n + 1);
                setDayRefresh((n) => n + 1);
              }
            }}
          />
        )}
        {dockedChat && (
          <ChatDialog
            key={`docked-${dockedChat.id ?? dockedChat.nonce ?? JSON.stringify(dockedChat.kind)}`}
            kind={dockedChat.kind}
            resumeId={dockedChat.id}
            initialView={dockedChat.initialView}
            initialDocked
            hostedByCareer
            onLiveChange={() => {
              reload();
              window.dispatchEvent(new CustomEvent("fsw-transfer-refresh"));
            }}
            onClose={(changed) => {
              setDockedChat(null);
              setChatReturnTo(null);
              if (changed) {
                reload();
                window.dispatchEvent(new CustomEvent("fsw-transfer-refresh"));
              }
            }}
          />
        )}
      </Suspense>
      {kickfeedAuthor && (
        <Suspense fallback={null}>
          <KickfeedAuthorDialog author={kickfeedAuthor} onClose={() => setKickfeedAuthor(null)} />
        </Suspense>
      )}
      {showProcOverlay && busy === "Advancing…" && !procDismissed && (
        <ProcessingCalendarOverlay
          data={procCal}
          label={busy}
          onBrowse={() => setProcDismissed(true)}
        />
      )}
    </div>
    </NameIndexProvider>
    </CareerModuleProvider>
    </GameNavProvider>
  );
}
