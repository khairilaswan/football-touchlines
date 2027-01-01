import { MatchBuffer } from "../../replayCodec";
import { presentMatch, commentarySamples, clock } from "./live/presentation";
import { possessionAt } from "./live/tracking";
import { tacticalFrame, type BlockView } from "./live/matchFrame";
import { useMatchView } from "./live/MatchView";
import type { ManagerInteractionBridge } from "./live/ManagerInteractPanel";
import { answers, sayLines } from "../../voice/say";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import ConditionsStrip from "../../components/ConditionsStrip";
import { api } from "../../api";
import type { Catalogue, ConfrontView, Id, Incident, LiveChunk, LiveSnapshot, LiveStart, MatchCommand, MatchDetails, MatchEvent, MatchTrack, Note, PeriodMark, PlayedMatch, TableView, TeamStats } from "../../types";
import Tabs from "../../ui/Tabs";
import { eventMinute, ink } from "./MatchScreen";
import { resolveAwayKit } from "./live/kitColors";
import { roleShort } from "./tactics/controls";
import {
  createOfficialsState,
  drawDugouts,
  drawMatchEffects,
  drawOfficials,
  drawPitch,
  drawPitchAtmosphere,
  drawLooseBall,
  drawPlayer2D,
  drawShoutBubble,
  drawSpeech,
  drawTacticalLines,
  fitPitch,
  pxScale,
  SHOUT_GLYPH,
  SHOUT_SHOW_SECONDS,
  type OfficialsState,
  type PitchFx,
  type WarmingSub,
  type BenchSide,
  type ManagerPose,
  type SubBoard,
  type PhysioRun,
  PHYSIO_OUT,
  PHYSIO_TREAT,
} from "./live/pitchDraw";
import { hull } from "./live/teamShape";
import { buildCommentary, type Line, type MomentKind, type OffsideMark, type Who } from "./live/commentary";
import { drawLiveOffsideLine, drawOffsideLine } from "./live/offside";
import TouchlineDock from "./live/TouchlineDock";
import { Spoken } from "./live/TeamTalk";
import LiveTableView, { type LiveResult } from "./live/LiveTable";
import PlayerName, { type Known } from "./live/PlayerName";
import Timeline, { STRIP_SECONDS } from "./live/Timeline";
import {
  DEFAULT_REPLAY_TRIGGERS,
  REPLAY_GROUPS,
  REPLAY_PRESETS,
  REPLAY_SPEEDS,
  REPLAY_TRIGGERS,
  collectReplayCandidates,
  normalizeReplaySpeed,
  normalizeReplayTriggers,
  pickBestReplay,
  type ReplayCandidate,
  type ReplaySpeed,
  type ReplayTriggerKind,
} from "./live/replayTriggers";
import Heatmap, { heatGrid, paintHeat, slotTracker } from "./live/Heatmap";
import OrderDialog from "./live/OrderDialog";
import Modal from "../../ui/Modal";
import TouchlineDialog, { EnergyMeter, energyTip, SHOUTS, type Talks, type TouchTab } from "./live/TouchlineDialog";
import { NO_TALKS } from "./live/TeamTalk";
import FullTime from "./live/FullTime";
import { TouchRecord, TouchStatus } from "./live/Confront";
import WindowsEditor from "./live/WindowsEditor";
import { info, loadWindows, saveWindows, type WinId, type WinOpts, type WinPref } from "./live/windows";
import type { WhistleLog } from "./live/Whistle";
import { pdsApi } from "../../pds/api";
import { LiveStateIcons } from "../../pds/StateChips";
import type { CatalogueEntry, MatchdayOverview } from "../../pds/types";
import { touchline } from "../../voice/stadiumAcoustics";
import { useCrowd } from "../../voice/useCrowd";
import { matchdayAt, matchOccasion } from "../../matchday";
import { motionReduced } from "../../ui/prefs";
import { useBump } from "../../ui/motion";
import { CompetitionLink } from "../../ui/GameNav";
import {
  computeLiveHighWater,
  computeTimelineExtent,
  countActiveOverlays,
  isBehindLiveEdge,
  shouldBufferMatchFrames,
} from "./live/matchUiHelpers";
import PreMatchDressingRoom from "./live/PreMatchDressingRoom";
import PreMatchBroadcastOverlay from "./live/PreMatchBroadcastOverlay";
import { drawPreMatch2DCanvas } from "./live/preMatch2D";
import {
  BROADCAST_AUTO_DURATION,
  WALKOUT_TOTAL_DURATION,
  walkoutBeatAt,
  isPreMatchCinema,
  shouldShowCommentaryTicker,
  shouldShowLiveChrome,
  type PreMatchStage,
} from "./live/preMatchSequence";
import BetweenHighlightsPanel from "./live/BetweenHighlightsPanel";
import {
  BETWEEN_SPEEDS,
  DEFAULT_BETWEEN_SPEED,
  DEFAULT_FULL_MATCH_SPEED,
  DEFAULT_WATCH_MODE,
  FULL_MATCH_SPEEDS,
  HIGHLIGHT_LOOKAHEAD_SEC,
  WATCH_MODES,
  buildHighlightClips,
  findActiveHighlight,
  findDeadBallSpans,
  momentsForWatchMode,
  normalizeBetweenSpeed,
  normalizeFullMatchSpeed,
  normalizeWatchMode,
  resolveHardCut,
  type BetweenSpeed,
  type FullMatchSpeed,
  type HighlightClip,
  type WatchMode,
} from "./live/highlightDirector";

interface MatchPrefs {
  /** Full Match continuous playback speed. */
  speed: FullMatchSpeed;
  /** Between-highlights 2D playback speed (2x / 8x / 16x / 36x; 16x default). */
  betweenSpeed: BetweenSpeed;
  /** FM-style watch mode preset: Key / Extended / Comprehensive / Full Match. */
  watchMode: WatchMode;
  replays: boolean;
  /** Which match events trigger automatic instant replays. */
  replayTriggers: ReplayTriggerKind[];
  /** Playback rate for instant replays (0.5x, 0.75x, or 1x). */
  replaySpeed: ReplaySpeed;
  /** The live feed: everything, or key moments only. */
  feed: "all" | "key";
}

function loadMatchPrefs(): MatchPrefs {
  try {
    const v = JSON.parse(localStorage.getItem("fsw.match") ?? "{}");
    const replayTriggers = normalizeReplayTriggers(v.replayTriggers, v.replays);
    const replaySpeed = normalizeReplaySpeed(v.replaySpeed);
    return {
      speed: normalizeFullMatchSpeed(v.speed),
      betweenSpeed: normalizeBetweenSpeed(v.betweenSpeed),
      watchMode: normalizeWatchMode(v.watchMode, v.smart),
      replays: replayTriggers.length > 0,
      replayTriggers,
      replaySpeed,
      feed: v.feed === "key" ? "key" : "all",
    };
  } catch {
    return {
      speed: DEFAULT_FULL_MATCH_SPEED,
      betweenSpeed: DEFAULT_BETWEEN_SPEED,
      watchMode: DEFAULT_WATCH_MODE,
      replays: true,
      replayTriggers: [...DEFAULT_REPLAY_TRIGGERS],
      replaySpeed: 1 as ReplaySpeed,
      feed: "all",
    };
  }
}

/** Kinds of line the key-moments feed shows, besides the chosen moments. */
const ALWAYS_KEY: MomentKind[] = ["goal", "whistle", "colour"];

/** How much colour the commentary team adds, from the AI settings. */
type Intensity = "low" | "normal" | "rich";
const COLOUR_FOR: Record<Intensity, MomentKind[]> = {
  low: ["goal"],
  normal: ["goal", "penalty", "woodwork", "offside", "whistle", "save"],
  rich: ["goal", "penalty", "woodwork", "offside", "whistle", "save", "card", "chance", "analysis"],
};

function StatBars({ stats, home, away, rows: only }: { stats: [TeamStats, TeamStats]; home: string; away: string; rows?: string[] }) {
  const [a, b] = stats;
  const rows: [string, number, number, string, string, string][] = [
    ["Possession", a.possession, b.possession, `${Math.round(a.possession)}%`, `${Math.round(b.possession)}%`, "Share of the time each side had the ball"],
    ["Shots", a.shots, b.shots, String(a.shots), String(b.shots), "All attempts on goal"],
    ["On target", a.on_target, b.on_target, String(a.on_target), String(b.on_target), "Shots the keeper had to deal with, plus goals"],
    ["Expected goals", a.xg, b.xg, a.xg.toFixed(2), b.xg.toFixed(2), "Quality of chances: the goals an average finisher would score from them"],
    ["Passes completed", a.passes_completed, b.passes_completed, String(a.passes_completed), String(b.passes_completed), "Passes that reached a teammate"],
    [
      "Pass accuracy",
      a.passes ? a.passes_completed / a.passes : 0,
      b.passes ? b.passes_completed / b.passes : 0,
      a.passes ? `${Math.round((100 * a.passes_completed) / a.passes)}%` : "–",
      b.passes ? `${Math.round((100 * b.passes_completed) / b.passes)}%` : "–",
      "Completed passes as a share of all passes",
    ],
    ["Tackles", a.tackles, b.tackles, String(a.tackles), String(b.tackles), "Challenges made"],
    ["Fouls", a.fouls, b.fouls, String(a.fouls), String(b.fouls), "Fouls committed"],
    ["Corners", a.corners, b.corners, String(a.corners), String(b.corners), "Corners won"],
    ["Cards", a.yellow + 2 * a.red, b.yellow + 2 * b.red, `${a.yellow}/${a.red}`, `${b.yellow}/${b.red}`, "Yellow / red cards"],
  ];
  return (
    <div className="stat-bars">
      <div className="stat-bar">
        <strong>{home}</strong>
        <span />
        <strong className="r">{away}</strong>
      </div>
      {rows.filter(([label]) => !only || only.length === 0 || only.includes(label)).map(([label, x, y, tx, ty, tip]) => {
        const total = x + y || 1;
        return (
          <div className="stat-bar" key={label} data-tip={tip}>
            <span className="lbl">{label}</span>
            <span>{tx}</span>
            <span className="twin">
              <span style={{ width: `${(100 * x) / total}%` }} />
              <span style={{ width: `${(100 * y) / total}%` }} />
            </span>
            <span className="r">{ty}</span>
          </div>
        );
      })}
    </div>
  );
}

type Flash = { title: string; sub: string; tone: "goal" | "red" | "penalty" | "ft"; key: number };
type Replay = { from: number; to: number; label: string; offside?: OffsideMark };
type DialogState = { tab: TouchTab; notice: string | null; preselectOff: Id | null; resume: boolean };
/** How often, in milliseconds, the screen around the pitch catches up while the match plays. */
const SCREEN_MS = 100;

export default function LiveMatchScreen({
  start,
  onDone,
  onPlayer,
  stepOverride,
  skipPreMatch = false,
}: {
  start: LiveStart;
  onDone: (played: PlayedMatch) => void;
  onPlayer?: (id: Id) => void;
  /** Optional browser-preview chunk provider replacing api.matchStep. */
  stepOverride?: (seconds: number) => Promise<LiveChunk>;
  /** Optional preview flag to start immediately at kick-off. */
  skipPreMatch?: boolean;
}) {
  const { home, away, fps, frame_len: fl } = start;
  const side = start.side;
  const mine = side === 0 ? home : away;
  const stream = useMemo(() => new MatchBuffer(fl), [start, fl]);
  const [frameCount, setFrameCount] = useState(0);
  const [periods, setPeriods] = useState<PeriodMark[]>([]);
  const [events, setEvents] = useState<MatchEvent[]>([]);
  const [notes, setNotes] = useState<Note[]>([]);
  const snaps = useRef<LiveSnapshot[]>([start.snapshot]);
  const [latest, setLatest] = useState<LiveSnapshot>(start.snapshot);
  const [frame, setFrame] = useState(0);
  /** Furthest match frame actually reached by the viewer (monotonic DVR live edge). */
  const [liveFrame, setLiveFrame] = useState(0);
  const [trails, setTrails] = useState(false);
  const [heat, setHeat] = useState<{ team: number; player: Id | null } | null>(null);
  /** Live heat on the pitch: which side, over the whole match or the last 15 minutes. */
  const [liveHeat, setLiveHeat] = useState<{ team: number; recent: boolean } | null>(null);
  /** The player being given an order from the touchline. */
  const [ordering, setOrdering] = useState<Id | null>(null);
  const frameRef = useRef(0);
  const prefs0 = useMemo(loadMatchPrefs, []);
  const presence = start.presence;
  const atKickoff = !skipPreMatch && (!presence || presence.kind === "at_ground");
  const [playing, setPlaying] = useState(!atKickoff);
  const [speed, setSpeed] = useState<FullMatchSpeed>(prefs0.speed);
  const [betweenSpeed, setBetweenSpeed] = useState<BetweenSpeed>(prefs0.betweenSpeed);
  const [watchMode, setWatchMode] = useState<WatchMode>(prefs0.watchMode);
  const [skippedClipIds, setSkippedClipIds] = useState<Set<number>>(() => new Set());
  const [cutNotice, setCutNotice] = useState<{ text: string; key: number } | null>(null);
  const [replayTriggers, setReplayTriggers] = useState<ReplayTriggerKind[]>(prefs0.replayTriggers);
  const [replaySpeed, setReplaySpeed] = useState<ReplaySpeed>(prefs0.replaySpeed);
  const autoReplay = replayTriggers.length > 0;
  const [replaysOpen, setReplaysOpen] = useState(false);
  const replaysMenuRef = useRef<HTMLDivElement>(null);
  const moments = useMemo(() => momentsForWatchMode(watchMode), [watchMode]);
  const [feedMode, setFeedMode] = useState<"all" | "key">(prefs0.feed);
  const [overlaysOpen, setOverlaysOpen] = useState(false);
  const overlaysMenuRef = useRef<HTMLDivElement>(null);
  const [colourLines, setColourLines] = useState<Line[]>([]);
  const [intensity, setIntensity] = useState<Intensity>("normal");
  const [speech, setSpeech] = useState<{ id: Id; text: string; until: number }[]>([]);
  const [box, setBox] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [engineDone, setEngineDone] = useState(false);
  const [breakAt, setBreakAt] = useState<number | null>(null);
  const [atBreak, setAtBreak] = useState(false);
  const [incident, setIncident] = useState<{ frame: number; inc: Incident } | null>(null);
  const fetching = useRef(false);
  const [error, setError] = useState<string | null>(null);
  const [reaction, setReaction] = useState<string>("");
  const [leftTab, setLeftTab] = useState<WinId>("commentary");
  // The windows around the pitch: which, where, in what order (saved).
  const [windows, setWindows] = useState<WinPref[]>(loadWindows);
  const [winOpen, setWinOpen] = useState(false);
  useEffect(() => saveWindows(windows), [windows]);
  // The manager's touchline record today: warnings, cards, the stands.
  const [touch, setTouch] = useState<ConfrontView | null>(null);
  useEffect(() => {
    if (start.controls) api.matchConfrontView().then(setTouch).catch(() => undefined);
  }, [start.controls]);
  // Expandable pitch & collapsible sidebars / bottom bar (persisted per user).
  const [hideLeft, setHideLeft] = useState(() => localStorage.getItem("fsw.live.hideLeft") === "1");
  const [hideRight, setHideRight] = useState(() => localStorage.getItem("fsw.live.hideRight") === "1");
  const [hideBottom, setHideBottom] = useState(() => localStorage.getItem("fsw.live.hideBottom") === "1");
  const [expanded, setExpanded] = useState(false);
  useEffect(() => {
    localStorage.setItem("fsw.live.hideLeft", hideLeft ? "1" : "0");
    localStorage.setItem("fsw.live.hideRight", hideRight ? "1" : "0");
    localStorage.setItem("fsw.live.hideBottom", hideBottom ? "1" : "0");
  }, [hideLeft, hideRight, hideBottom]);
  // On a narrow window the right column folds into the left one's tabs.
  const [narrow, setNarrow] = useState(() => window.innerWidth <= 1280);
  useEffect(() => {
    const on = () => setNarrow(window.innerWidth <= 1280);
    window.addEventListener("resize", on);
    return () => window.removeEventListener("resize", on);
  }, []);
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const [talks, setTalks] = useState<Talks>(NO_TALKS);
  // Pre-match opening sequence: team_news -> dressing_room (manager) -> broadcast_lineups -> walkout -> live.
  const [preStage, setPreStage] = useState<PreMatchStage>(atKickoff ? "team_news" : "live");
  const preMatch = preStage !== "live";
  const showPreMatchCard = preStage === "team_news" || preStage === "dressing_room";
  const inPreMatchBroadcast = preStage === "broadcast_lineups" || preStage === "walkout";
  const [preDetails, setPreDetails] = useState<MatchDetails | null>(null);
  const [prePds, setPrePds] = useState<MatchdayOverview | null>(null);
  useEffect(() => {
    let alive = true;
    api.matchDetails(start.fixture_id).then((d) => alive && setPreDetails(d)).catch(() => undefined);
    pdsApi.matchday(start.fixture_id).then((m) => alive && setPrePds(m)).catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [start.fixture_id]);
  const [preElapsed, setPreElapsed] = useState(0);
  const preElapsedRef = useRef(0);
  const [kickoffRevealed, setKickoffRevealed] = useState(false);
  const kickOffNow = useCallback(() => {
    setKickoffRevealed(true);
    setPreStage("live");
    setTalks(NO_TALKS);
    setPlaying(true);
  }, []);
  const enterBroadcastPreview = useCallback(() => {
    preElapsedRef.current = 0;
    setPreElapsed(0);
    setPreStage("broadcast_lineups");
  }, []);
  const startWalkout = useCallback(() => {
    if (motionReduced()) {
      kickOffNow();
      return;
    }
    preElapsedRef.current = 0;
    setPreElapsed(0);
    setPreStage("walkout");
  }, [kickOffNow]);
  const [postTalks, setPostTalks] = useState<Talks>(NO_TALKS);
  const [whistleLog, setWhistleLog] = useState<WhistleLog>([]);
  const [fullTime, setFullTime] = useState(false);
  const [finishing, setFinishing] = useState(false);
  const [catalogue, setCatalogue] = useState<Catalogue | null>(null);
  const [pdsCat, setPdsCat] = useState<Map<string, CatalogueEntry>>(new Map());
  useEffect(() => {
    pdsApi
      .catalogue()
      .then((c) => setPdsCat(new Map(c.map((e) => [e.kind, e]))))
      .catch(() => {});
  }, []);
  const [baseTable, setBaseTable] = useState<TableView | null>(null);
  const [flash, setFlash] = useState<Flash | null>(null);
  const [replay, setReplay] = useState<Replay | null>(null);
  const [replayFrame, setReplayFrame] = useState(0);
  const pendingReplay = useRef<ReplayCandidate | null>(null);
  const lastReplayAt = useRef(-10000);
  const lastSeen = useRef(0);
  const [crowdVol, setCrowdVol] = useState<number>(() => {
    // Nothing saved yet reads as null, and Number(null) is 0: a new player
    // would start with a silent crowd.
    const saved = localStorage.getItem("fsw.crowd.vol");
    const raw = saved === null || saved.trim() === "" ? NaN : Number(saved);
    return Number.isFinite(raw) && raw >= 0 && raw <= 1 ? raw : 0.6;
  });
  const [crowdMuted, setCrowdMuted] = useState<boolean>(() => localStorage.getItem("fsw.crowd.muted") === "1");
  const [varEnabled, setVarEnabled] = useState<boolean>(() => localStorage.getItem("fsw.var") !== "0");
  const [cameraMode, setCameraMode] = useState<"full" | "zoom">(() => (localStorage.getItem("fsw.cam") === "zoom" ? "zoom" : "full"));
  const [nameMode, setNameMode] = useState<"auto" | "all" | "off">(() => {
    const v = localStorage.getItem("fsw.names");
    return v === "all" || v === "off" ? v : "auto";
  });
  // The team block on the pitch: off, both defensive lines only (the old
  // "Lines" switch), or the block of my team, theirs, or both.
  const [blockView, setBlockView] = useState<BlockView>(() => {
    const v = localStorage.getItem("fsw.block_view");
    if (v === "off" || v === "lines" || v === "mine" || v === "theirs" || v === "both") return v;
    return localStorage.getItem("fsw.tac_overlay") === "1" ? "lines" : "off";
  });
  // Floating "Line X m · Y m deep · Z m wide" pills on team blocks (hidden by default).
  const [blockLabels, setBlockLabels] = useState<boolean>(() => localStorage.getItem("fsw.block_labels") === "1");
  // How big people and the ball are drawn: Broadcast (about 6x life size, so
  // shirt numbers read at any window size) or Realistic (about 3.5x, so tight
  // marking and the ball's distance from a player look as they are in play).
  const [scaleView, setScaleView] = useState<"broadcast" | "realistic">(() =>
    localStorage.getItem("fsw.scale") === "realistic" ? "realistic" : "broadcast",
  );
  const [offsideView, setOffsideView] = useState<"off" | "attacking" | "both">(() => {
    const v = localStorage.getItem("fsw.offside_view");
    return v === "attacking" || v === "both" ? v : "off";
  });
  type TickerPos = "below" | "bottom-center" | "bottom-left" | "bottom-right" | "top-center" | "top-left" | "top-right" | "hidden";
  const [tickerPos, setTickerPos] = useState<TickerPos>(() => {
    const v = localStorage.getItem("fsw.ticker_pos");
    if (
      v === "below" ||
      v === "bottom-center" ||
      v === "bottom-left" ||
      v === "bottom-right" ||
      v === "top-center" ||
      v === "top-left" ||
      v === "top-right" ||
      v === "hidden"
    ) {
      return v;
    }
    return "below";
  });
  const tacOverlay = blockView !== "off";
  // The block's numbers, eased over about a second of match time so they
  // can be read while play goes on.
  const blockEase = useRef<{ frame: number; v: ([number, number, number] | null)[] } | null>(null);
  const camRef = useRef<{ x: number; y: number } | null>(null);
  const officialsRef = useRef<OfficialsState>(createOfficialsState(start.pitch_length, start.pitch_width));
  const pitchHitsRef = useRef<{ id: Id; x: number; y: number; r: number }[]>([]);
  const [eventPill, setEventPill] = useState<{ tag: string; detail: string; tone: "set" | "foul" | "card" | "sub" | "var"; key: number } | null>(null);
  const [varBanner, setVarBanner] = useState<{ text: string; tone: "check" | "good" | "bad"; key: number } | null>(null);
  const varSeen = useRef(0);
  const varTimers = useRef<number[]>([]);
  const canvas = useRef<HTMLCanvasElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const pitchBoxRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (stepOverride) return;
    api.tacticsCatalogue().then(setCatalogue).catch(() => undefined);
    if (start.league) api.leagueTable(start.competition_id).then(setBaseTable).catch(() => undefined);
  }, [start.league, start.competition_id, stepOverride]);

  useEffect(() => {
    localStorage.setItem(
      "fsw.match",
      JSON.stringify({
        speed,
        betweenSpeed,
        watchMode,
        smart: watchMode !== "full",
        replays: replayTriggers.length > 0,
        replayTriggers,
        replaySpeed,
        feed: feedMode,
      }),
    );
  }, [speed, betweenSpeed, watchMode, replayTriggers, replaySpeed, feedMode]);

  useEffect(() => {
    localStorage.setItem("fsw.crowd.vol", String(crowdVol));
  }, [crowdVol]);

  useEffect(() => {
    localStorage.setItem("fsw.crowd.muted", crowdMuted ? "1" : "0");
  }, [crowdMuted]);

  useEffect(() => {
    localStorage.setItem("fsw.var", varEnabled ? "1" : "0");
  }, [varEnabled]);

  useEffect(() => {
    localStorage.setItem("fsw.cam", cameraMode);
  }, [cameraMode]);

  useEffect(() => {
    localStorage.setItem("fsw.offside_view", offsideView);
  }, [offsideView]);

  useEffect(() => {
    localStorage.setItem("fsw.ticker_pos", tickerPos);
  }, [tickerPos]);

  useEffect(() => {
    localStorage.setItem("fsw.names", nameMode);
  }, [nameMode]);

  useEffect(() => {
    localStorage.setItem("fsw.block_view", blockView);
  }, [blockView]);

  useEffect(() => {
    localStorage.setItem("fsw.block_labels", blockLabels ? "1" : "0");
  }, [blockLabels]);

  useEffect(() => {
    localStorage.setItem("fsw.scale", scaleView);
  }, [scaleView]);

  useEffect(() => {
    if (!overlaysOpen && !replaysOpen) return;
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (overlaysOpen && overlaysMenuRef.current && !overlaysMenuRef.current.contains(target)) {
        setOverlaysOpen(false);
      }
      if (replaysOpen && replaysMenuRef.current && !replaysMenuRef.current.contains(target)) {
        setReplaysOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOverlaysOpen(false);
        setReplaysOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [overlaysOpen, replaysOpen]);

  const activeOverlayCount = countActiveOverlays({
    cameraMode,
    scaleView,
    nameMode,
    hasLiveHeat: liveHeat !== null,
    blockView,
    blockLabels,
    offsideView,
    tickerPos,
    trails,
    autoReplay,
    varEnabled,
  });

  // The commentary team's colour follows the AI's intensity setting.
  useEffect(() => {
    api
      .aiSettings()
      .then((a) => {
        const v = (a.config as unknown as { intensity?: string }).intensity?.toLowerCase();
        if (v === "low" || v === "rich" || v === "normal") setIntensity(v);
      })
      .catch(() => undefined);
  }, []);

  // The pitch fills whatever room the pitch host leaves (full stage in highlights/Full Match, left pane between highlights).
  useEffect(() => {
    const el = pitchBoxRef.current ?? wrap.current;
    if (!el) return;
    const sync = () => setBox({ w: el.clientWidth, h: el.clientHeight });
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    sync();
    return () => ro.disconnect();
  }, [watchMode, preMatch]);

  // The match waits while a dialog is open, then carries on as it was.
  const resume = useRef(false);
  const dialogOpen = dialog !== null;
  useEffect(() => {
    if (dialogOpen) {
      resume.current = resume.current || playing;
      setPlaying(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dialogOpen]);
  function closeDialog() {
    const d = dialog;
    setDialog(null);
    if (d?.resume) setIncident(null);
    if ((resume.current || d?.resume) && !atBreak) setPlaying(true);
    resume.current = false;
  }

  const known = useMemo(() => {
    const m = new Map<Id, Known>();
    [home, away].forEach((s, t) => [...s.starters, ...s.bench].forEach((p) => m.set(p.id, { player: p, team: t, teamName: s.short_name })));
    return m;
  }, [home, away]);
  const name = useCallback((id: Id) => known.get(id)?.player.name ?? "?", [known]);
  const short = useCallback((id: Id) => name(id).split(" ").slice(-1)[0], [name]);
  const teamName = useCallback((t: number) => (t === 0 ? home.short_name : t === 1 ? away.short_name : ""), [home, away]);

  // The snapshot that matches what is on screen.
  const shown = useMemo(() => {
    let s = snaps.current[0];
    for (const x of snaps.current) if (x.frame <= frame + 0.5) s = x;
    return s;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [frame, latest]);

  // Keep "Around you" cooldown & refill state live as match minutes advance.
  const latestClockMin = latest.minute + latest.stoppage;
  useEffect(() => {
    if (!start.controls || !touch) return;
    if (touch.banned || touch.sent_off !== null) return;
    if (touch.ready_in > 0 || touch.blocked) {
      api.matchConfrontView().then(setTouch).catch(() => undefined);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [start.controls, latestClockMin]);

  // Shouts and talks: the pitch shows a banner as one is given, and a bubble
  // by each player it reached for a few match minutes. A shout lands at the
  // engine's frame, which runs a little ahead of the picture, so it shows
  // from whichever comes first.
  const shoutStart = useRef<Map<number, number>>(new Map());
  const marks = useMemo(() => latest.shouts ?? [], [latest]);
  for (let k = 0; k < marks.length; k++) {
    if (!shoutStart.current.has(k)) shoutStart.current.set(k, Math.min(marks[k].frame, frameRef.current));
  }
  const [banner, setBanner] = useState<{ key: number; text: string; team: number } | null>(null);
  const bannerSeen = useRef(marks.length);
  useEffect(() => {
    if (marks.length <= bannerSeen.current) return;
    bannerSeen.current = marks.length;
    const m = marks[marks.length - 1];
    const label = SHOUTS.find(([s]) => s === m.shout)?.[1] ?? m.shout;
    const who = m.player !== null ? (known.get(m.player)?.player.name ?? "a player") : m.team_talk ? "Team talk" : (m.team === 0 ? home.short_name : away.short_name);
    const text = m.player !== null ? `Word with ${who}: ${label}` : `${who}: ${label}!`;
    const key = Date.now();
    setBanner({ key, text, team: m.team });
    const t = window.setTimeout(() => setBanner((b) => (b && b.key === key ? null : b)), 3500);
    return () => window.clearTimeout(t);
  }, [marks, known, home, away]);

  const isHighlightMode = watchMode !== "full";

  // Highlight Director: build 20–30s lead-in clips and dead-ball hard-cut maps from the lookahead buffer.
  const deadSpans = useMemo(() => findDeadBallSpans(stream.ball_state, fps), [frameCount, fps, stream]);
  const highlightClips = useMemo<HighlightClip[]>(
    () =>
      buildHighlightClips({
        mode: watchMode,
        events,
        notes,
        ballState: stream.ball_state,
        totalFrames: frameCount,
        fps,
      }),
    [watchMode, events, notes, frameCount, fps, stream],
  );
  const ended = engineDone && frame >= frameCount - 1.01;
  const liveEdge = computeLiveHighWater(liveFrame, frame, frameCount);
  useEffect(() => {
    if (liveEdge > liveFrame) setLiveFrame(liveEdge);
  }, [liveEdge, liveFrame]);
  const behindLive = !preMatch && frameCount > 1 && isBehindLiveEdge(frame, liveEdge, fps);
  const activeHighlight = useMemo(
    () => (isHighlightMode && !preMatch && !ended ? findActiveHighlight(highlightClips, frame, skippedClipIds) : null),
    [isHighlightMode, preMatch, ended, highlightClips, frame, skippedClipIds],
  );
  const betweenHighlights = isHighlightMode && !preMatch && !ended && !replay && activeHighlight === null;

  const effSpeed = isHighlightMode ? (activeHighlight ? 1 : betweenSpeed) : speed;
  const effRef = useRef(effSpeed);
  effRef.current = effSpeed;

  const directorRef = useRef({
    watchMode,
    highlightClips,
    deadSpans,
    notes,
    events,
    breakAt,
    incidentFrame: incident?.frame ?? null,
    skippedClipIds,
    activeHighlightId: activeHighlight?.id ?? null,
  });
  directorRef.current = {
    watchMode,
    highlightClips,
    deadSpans,
    notes,
    events,
    breakAt,
    incidentFrame: incident?.frame ?? null,
    skippedClipIds,
    activeHighlightId: activeHighlight?.id ?? null,
  };

  useEffect(() => {
    if (!cutNotice) return;
    const t = window.setTimeout(() => setCutNotice(null), 1600);
    return () => window.clearTimeout(t);
  }, [cutNotice]);

  // Keep pitch box size synced whenever switching between 2D overview split and full-stage highlight.
  useEffect(() => {
    const sync = () => {
      const el = pitchBoxRef.current ?? wrap.current;
      if (el) setBox({ w: el.clientWidth, h: el.clientHeight });
    };
    sync();
    const raf = requestAnimationFrame(sync);
    return () => cancelAnimationFrame(raf);
  }, [betweenHighlights]);

  const fetchMore = useCallback(async () => {
    if (fetching.current) return;
    fetching.current = true;
    try {
      const stepSec = isHighlightMode
        ? activeHighlight
          ? 15
          : Math.max(35, betweenSpeed * 2)
        : Math.max(15, speed * 2);
      const chunk = stepOverride ? await stepOverride(stepSec) : await api.matchStep(stepSec);
      stream.push(chunk);
      snaps.current.push(chunk.snapshot);
      if (snaps.current.length > 600) snaps.current.splice(1, snaps.current.length - 600);
      const last = stream.frames.length / fl - 1;
      setFrameCount(stream.frames.length / fl);
      if (chunk.periods.length) setPeriods((p) => [...p, ...chunk.periods]);
      if (chunk.events.length) setEvents((e) => [...e, ...chunk.events]);
      if (chunk.notes.length) setNotes((n) => [...n, ...chunk.notes]);
      setLatest(chunk.snapshot);
      if (chunk.at_break) setBreakAt(last);
      if (chunk.incident) setIncident({ frame: last, inc: chunk.incident });
      if (chunk.finished) setEngineDone(true);
    } catch (e) {
      setError(String(e));
      setPlaying(false);
    } finally {
      fetching.current = false;
    }
  }, [isHighlightMode, activeHighlight, betweenSpeed, speed, fl, stream, stepOverride]);

  // Keep a lookahead buffer ahead of the picture (62s between highlights so 20–30s lead-ins
  // and 30–45s set-piece dead-ball waits are known without ever rewinding the clock).
  // Pause advancing the frontier while playing a highlight or scrubbed back behind live (DVR pause).
  useEffect(() => {
    const pauseAhead = behindLive || Boolean(activeHighlight && frameCount - activeHighlight.endFrame >= fps * 8);
    if (
      !shouldBufferMatchFrames({
        preMatch,
        engineDone,
        breakAt,
        incidentActive: incident !== null,
        hasError: Boolean(error),
        frameCount,
        frame,
        fps,
        speed: isHighlightMode ? betweenSpeed : speed,
        lookaheadSec: isHighlightMode ? (activeHighlight ? 12 : HIGHLIGHT_LOOKAHEAD_SEC) : 0,
        pauseAhead,
      })
    ) {
      return;
    }
    fetchMore();
  }, [preMatch, frame, frameCount, engineDone, breakAt, incident, fetchMore, fps, speed, betweenSpeed, isHighlightMode, activeHighlight, error]);
  // The pitch is drawn straight from the animation loop at the screen's own
  // rate; the rest of the screen (clock, score, banners) catches up about ten
  // times a second, and at once whenever something happens.
  const drawRef = useRef<() => void>(() => {});
  const commandRef = useRef<(cmd: MatchCommand) => Promise<string | null>>(async () => null);
  commandRef.current = command;
  const nowMinute = Math.floor(frame / Math.max(1, fps) / 60);
  const interactionDisabled = !start.controls || (engineDone && frame >= frameCount - 1.01) || preMatch;
  const delegatedNow = Boolean(latest.delegated?.[side]);
  const managerInteraction = useMemo<ManagerInteractionBridge | undefined>(() => {
    if (!start.controls) return undefined;
    const squadFitness = latest.players
      .filter((p) => p.team === side && p.on_pitch)
      .map((p) => ({
        id: p.id,
        name: known.get(p.id)?.player.name ?? `#${p.number}`,
        number: p.number,
        position: String(p.position),
        fitness: p.fitness,
        energy: p.energy,
        injured: p.injured,
        yellow: p.yellow,
      }));
    return {
      disabled: interactionDisabled,
      nowMinute,
      touch,
      delegated: delegatedNow,
      telemetry: {
        homeName: home.short_name,
        awayName: away.short_name,
        side,
        score: latest.score,
        formation: latest.formation,
        stats: latest.stats,
        subsUsed: latest.subs_used,
        maxSubs: latest.max_subs,
        squadFitness,
      },
      loadBench: () => api.benchView(),
      benchTalk: async (who, text, shout, askAs, history) => {
        const r = await api.benchTalk(who, text, shout, askAs, history);
        snaps.current.push({ ...r.snapshot, frame: Math.max(r.snapshot.frame, frameRef.current) });
        setLatest(r.snapshot);
        sayLines("bench", [{ who, text: r.said.text }], "stadium");
        return { reply: r.said.text, landed: r.line, bench: r.bench, note: r.ai_note };
      },
      confront: async (target, approach, text) => {
        const r = await api.matchConfront(target, approach, text);
        setTouch(r.view);
        snaps.current.push({ ...r.snapshot, frame: Math.max(r.snapshot.frame, frameRef.current) });
        setLatest(r.snapshot);
        setReaction(r.landed[0] ?? "");
        const clash = r.view.log[r.view.log.length - 1];
        if (clash) {
          sayLines("touchline", [{ who: { kind: "user" }, text: clash.said, tone: "annoyed", short: true }, ...answers(clash.scene, 3)], "stadium");
        }
        return { view: r.view, scene: clash?.scene ?? [], landed: r.landed, note: r.ai_note };
      },
      playerTalk: (playerId, shout) => commandRef.current({ type: "talk", player: playerId, shout }),
      playerOrder: (playerId, order) => commandRef.current({ type: "order", player: playerId, order }),
      teamShout: (shout) => commandRef.current({ type: "shout", shout, team_talk: false }),
      applyPreset: (preset) => commandRef.current({ type: "preset", preset }),
      revertTactics: () => commandRef.current({ type: "revert" }),
      openFullOrder: (playerId) => setOrdering(playerId),
      openSubs: () => setDialog({ tab: "subs", notice: null, preselectOff: null, resume: false }),
      openDialogTab: (tab) => setDialog({ tab, notice: null, preselectOff: null, resume: false }),
      openHeatmap: (team) => setHeat({ team, player: null }),
      toggleDelegate: (on) => commandRef.current({ type: "delegate", on }),
    };
  }, [start.controls, interactionDisabled, nowMinute, touch, delegatedNow, latest, side, home.short_name, away.short_name, known]);
  const { layer, selector, stadium, quality, short: tight } = useMatchView(
    start,
    !showPreMatchCard ? start : null,
    drawRef,
    false,
    managerInteraction,
    undefined,
    betweenHighlights,
  );
  const activeStadium = betweenHighlights ? null : stadium;
  const occasion = useMemo(() => matchOccasion(start), [start]);
  const matchday = useMemo(() => matchdayAt(occasion, events, frame, fps, periods, engineDone ? frameCount - 1 : undefined, {
    frames: stream.frames, ball_state: stream.ball_state, frame_len: fl, pitch_length: start.pitch_length, pitch_width: start.pitch_width,
  }), [occasion, events, frame, fps, periods, engineDone, frameCount, fl, start, stream]);
  const talkScene = useMemo(() => ({ start, quality, short: tight, matchday }), [start, quality, tight, matchday]);
  // Single synthetic centre-spot frame so 3D stadium pan/walkout/huddle can render
  // before `matchStep` buffers frame 1.
  const preMatchTrack = useMemo<MatchTrack>(() => {
    const arr = new Int16Array(Math.max(47, fl));
    const cx = Math.round((start.pitch_length / 2) * 10);
    const cy = Math.round((start.pitch_width / 2) * 10);
    arr[0] = cx;
    arr[1] = cy;
    arr[2] = 0;
    for (let i = 0; i < 22; i++) {
      arr[3 + i * 2] = cx;
      arr[3 + i * 2 + 1] = cy;
    }
    return { frames: arr };
  }, [fl, start.pitch_length, start.pitch_width]);
  useEffect(() => {
    if (!inPreMatchBroadcast) return;
    const startTime = performance.now();
    let pushedAt = startTime;
    let shownBeat = walkoutBeatAt(0);
    let id = 0;
    preElapsedRef.current = 0;
    setPreElapsed(0);
    const reduced = motionReduced();
    const tick = (now: number) => {
      const elapsed = (now - startTime) / 1000;
      preElapsedRef.current = elapsed;
      drawRef.current();
      // The caption changes in the same frame as the camera cuts.
      const beat = walkoutBeatAt(elapsed);
      if (now - pushedAt >= SCREEN_MS || beat !== shownBeat) {
        pushedAt = now;
        shownBeat = beat;
        setPreElapsed(elapsed);
      }
      if (preStage === "broadcast_lineups" && !reduced && elapsed >= BROADCAST_AUTO_DURATION) {
        startWalkout();
        return;
      }
      if (preStage === "walkout" && elapsed >= WALKOUT_TOTAL_DURATION) {
        kickOffNow();
        return;
      }
      id = requestAnimationFrame(tick);
    };
    drawRef.current();
    id = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(id);
    };
  }, [inPreMatchBroadcast, preStage, stadium, startWalkout, kickOffNow]);
  const replayRef = useRef(0);
  const crossRef = useRef<(a: number, b: number) => boolean>(() => true);
  crossRef.current = (a, b) => {
    const hit = (s: number | null | undefined) => s !== null && s !== undefined && s > a && s <= b + 0.01;
    return hit(breakAt) || hit(incident?.frame) || hit(pendingReplay.current?.at) || events.some((e) => hit(e.frame)) || notes.some((n) => hit(n.frame));
  };

  // Animation with Highlight Director hard-cut dead-ball skipping.
  useEffect(() => {
    if (!playing || replay) return;
    let last = performance.now();
    let pushedAt = last;
    let pushed = frameRef.current;
    let id = 0;
    const step = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      const limit = Math.max(0, stream.frames.length / fl - 1);
      const prev = frameRef.current;
      const rawNext = Math.min(limit, prev + dt * fps * effRef.current);
      const dir = directorRef.current;
      const curClip = dir.watchMode !== "full" ? findActiveHighlight(dir.highlightClips, prev, dir.skippedClipIds) : null;
      const { frame: resolved, cut } = resolveHardCut({
        mode: dir.watchMode,
        prevFrame: prev,
        nextFrame: rawNext,
        activeClip: curClip,
        clips: dir.highlightClips,
        deadSpans: dir.deadSpans,
        notes: dir.notes,
        events: dir.events,
        fps,
        breakAt: dir.breakAt,
        incidentFrame: dir.incidentFrame,
        skippedIds: dir.skippedClipIds,
      });
      const next = Math.min(limit, resolved);
      frameRef.current = next;

      if (cut && next > rawNext + 1) {
        // Hard cut over a dead-ball wait: snap camera & skip stale banners/VAR checks from skipped dead air.
        camRef.current = null;
        lastSeen.current = Math.max(lastSeen.current, next - 0.5);
        varSeen.current = Math.max(varSeen.current, next - 0.5);
        setCutNotice({ text: `Cut to ${cut.reason.toLowerCase()}`, key: Date.now() });
      }

      const nextClip = dir.watchMode !== "full" ? findActiveHighlight(dir.highlightClips, next, dir.skippedClipIds) : null;
      const clipChanged = (nextClip?.id ?? null) !== dir.activeHighlightId;
      if (clipChanged) {
        camRef.current = null;
      }

      drawRef.current();
      if (cut || clipChanged || now - pushedAt >= SCREEN_MS || next >= limit || crossRef.current(pushed, next)) {
        pushedAt = now;
        pushed = next;
        setFrame(next);
      }
      id = requestAnimationFrame(step);
    };
    id = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(id);
      setFrame(frameRef.current);
    };
  }, [playing, replay, fps, fl, stream]);

  // Replays run at normal speed, then play picks up where it was.
  useEffect(() => {
    if (!replay) return;
    let last = performance.now();
    let pushedAt = last;
    let f = replay.from;
    let id = 0;
    const step = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      f += dt * fps * replaySpeed;
      if (f >= replay.to) {
        setReplay(null);
        return;
      }
      replayRef.current = f;
      drawRef.current();
      if (now - pushedAt >= SCREEN_MS) {
        pushedAt = now;
        setReplayFrame(f);
      }
      id = requestAnimationFrame(step);
    };
    replayRef.current = f;
    setReplayFrame(f);
    id = requestAnimationFrame(step);
    return () => cancelAnimationFrame(id);
  }, [replay, fps, replaySpeed]);

  // Moments that just happened on screen: banners, status pills, replays, breaks, incidents.
  useEffect(() => {
    const from = lastSeen.current;
    if (frame <= from) return;
    lastSeen.current = frame;
    const fresh = events.filter((e) => e.frame > from && e.frame <= frame);
    for (const e of fresh) {
      const k = e.kind;
      if (k.type === "goal") {
        setFlash({ title: k.own_goal ? "OWN GOAL" : "GOAL!", sub: `${name(k.scorer)} · ${teamName(e.team)} · ${eventMinute(e)}`, tone: "goal", key: e.frame });
      } else if (k.type === "red") {
        setFlash({ title: "RED CARD", sub: `${name(k.player)} · ${teamName(e.team)} · ${eventMinute(e)}`, tone: "red", key: e.frame });
      } else if (k.type === "yellow") {
        setEventPill({ tag: "YELLOW CARD", detail: `${short(k.player)} · ${teamName(e.team)}`, tone: "card", key: e.frame * 10 + 1 });
      } else if (k.type === "substitution") {
        setEventPill({ tag: "SUB", detail: `${teamName(e.team)}: ${short(k.on)} ▲ ${short(k.off)} ▼`, tone: "sub", key: e.frame * 10 + 2 });
      }
    }
    const freshNotes = notes.filter((n) => n.frame > from && n.frame <= frame);
    for (const n of freshNotes) {
      const k = n.kind;
      if (k.type === "penalty") {
        setFlash({ title: "PENALTY", sub: `${teamName(n.team)} · ${name(k.taker)} to take it`, tone: "penalty", key: n.frame });
      } else if (k.type === "foul") {
        setEventPill({ tag: "FOUL", detail: `${short(k.offender)} on ${short(k.victim)}`, tone: "foul", key: n.frame * 10 + 3 });
      } else if (k.type === "tactical_foul") {
        setEventPill({ tag: "TACTICAL FOUL", detail: `${short(k.offender)} stops counter`, tone: "card", key: n.frame * 10 + 4 });
      } else if (k.type === "advantage") {
        setEventPill({ tag: "ADVANTAGE", detail: `Ref waves play on (${teamName(1 - n.team)})`, tone: "foul", key: n.frame * 10 + 5 });
      } else if (k.type === "penalty_waved") {
        setEventPill({ tag: "NO PENALTY", detail: `Ref waves away ${teamName(n.team)} appeal`, tone: "foul", key: n.frame * 10 + 6 });
      } else if (k.type === "corner") {
        setEventPill({ tag: "CORNER", detail: `${teamName(n.team)} · ${short(k.taker)}`, tone: "set", key: n.frame * 10 + 7 });
      } else if (k.type === "free_kick") {
        setEventPill({ tag: "FREE KICK", detail: `${teamName(n.team)} · ${short(k.taker)}`, tone: "set", key: n.frame * 10 + 8 });
      } else if (k.type === "throw_in") {
        setEventPill({ tag: k.long ? "LONG THROW" : "THROW-IN", detail: `${teamName(n.team)} · ${short(k.taker)}`, tone: "set", key: n.frame * 10 + 9 });
      } else if (k.type === "goal_kick") {
        setEventPill({ tag: "GOAL KICK", detail: `${teamName(n.team)} · ${short(k.taker)}`, tone: "set", key: n.frame * 10 + 10 });
      } else if (k.type === "woodwork") {
        setEventPill({ tag: k.bar ? "CROSSBAR!" : "POST!", detail: `${short(k.player)} hits the woodwork`, tone: "card", key: n.frame * 10 + 11 });
      } else if (k.type === "offside") {
        setEventPill({ tag: "OFFSIDE", detail: `Flag up · ${short(k.player)}`, tone: "foul", key: n.frame * 10 + 12 });
      } else if (k.type === "nutmeg") {
        setEventPill({ tag: "NUTMEG!", detail: `${short(k.attacker)} megs ${short(k.defender)}`, tone: "set", key: n.frame * 10 + 21 });
      } else if (k.type === "panenka") {
        setEventPill({ tag: "PANENKA!", detail: k.scored ? `${short(k.taker)} ice-cold chip!` : `${short(k.taker)} caught out!`, tone: k.scored ? "set" : "card", key: n.frame * 10 + 22 });
      } else if (k.type === "olympic_goal") {
        setEventPill({ tag: "OLYMPIC GOAL!", detail: `${short(k.taker)} direct from corner!`, tone: "set", key: n.frame * 10 + 23 });
      } else if (k.type === "bicycle_kick") {
        setEventPill({ tag: "BICYCLE KICK!", detail: `${short(k.shooter)} overhead effort`, tone: "set", key: n.frame * 10 + 24 });
      } else if (k.type === "scorpion_kick") {
        setEventPill({ tag: "SCORPION KICK!", detail: `${short(k.shooter)} outrageous volley`, tone: "set", key: n.frame * 10 + 25 });
      } else if (k.type === "double_save") {
        setEventPill({ tag: "DOUBLE SAVE!", detail: `${short(k.keeper)} denies the rebound!`, tone: "set", key: n.frame * 10 + 26 });
      } else if (k.type === "goal_line_clearance") {
        setEventPill({ tag: "OFF THE LINE!", detail: `Heroic clearance by ${short(k.defender)}`, tone: "set", key: n.frame * 10 + 27 });
      } else if (k.type === "simulation") {
        setEventPill({
          tag: k.booked ? "DIVE!" : "CONTROVERSIAL PENALTY!",
          detail: k.booked ? `${short(k.player)} booked for simulation` : `${short(k.player)} goes down softly — penalty given!`,
          tone: k.booked ? "card" : "foul",
          key: n.frame * 10 + 28,
        });
      } else if (k.type === "shirt_pull") {
        setEventPill({ tag: "SHIRT PULL", detail: `${short(k.offender)} halts ${short(k.victim)}`, tone: "card", key: n.frame * 10 + 29 });
      } else if (k.type === "hospital_pass") {
        setEventPill({ tag: "HOSPITAL PASS", detail: `${short(k.passer)} leaves ${short(k.victim)} exposed`, tone: "foul", key: n.frame * 10 + 30 });
      }
    }
    const candidates = collectReplayCandidates({
      freshEvents: fresh,
      freshNotes,
      enabled: replayTriggers,
      fps,
      name,
      teamName,
    });
    if (candidates.length > 0) {
      pendingReplay.current = pickBestReplay(pendingReplay.current, candidates, lastReplayAt.current, fps * 4);
    }
    const pr = pendingReplay.current;
    if (pr && frame >= pr.at && stream.frames.length / fl > pr.to) {
      pendingReplay.current = null;
      lastReplayAt.current = frame;
      setReplay({ from: pr.from, to: pr.to, label: pr.label, offside: pr.offside });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [frame]);

  useEffect(() => {
    if (!flash) return;
    const t = window.setTimeout(() => setFlash(null), 3200);
    return () => window.clearTimeout(t);
  }, [flash]);

  useEffect(() => {
    if (!eventPill) return;
    const t = window.setTimeout(() => setEventPill(null), 2600);
    return () => window.clearTimeout(t);
  }, [eventPill]);

  // Half-time: stop the picture at the break and wait for the manager.
  useEffect(() => {
    if (breakAt !== null && frame >= breakAt - 0.01 && !atBreak && !replay) {
      setAtBreak(true);
      setPlaying(false);
      setTalks(NO_TALKS);
      if (start.controls) setDialog({ tab: "talk", notice: null, preselectOff: null, resume: false });
    }
  }, [frame, breakAt, atBreak, replay, start.controls]);

  // An injury or a sending-off: stop and hand over to the manager.
  useEffect(() => {
    if (!incident || frame < incident.frame - 0.01 || dialog || replay) return;
    const { inc } = incident;
    setPlaying(false);
    if (start.controls && inc.kind === "injury" && inc.team === side) {
      setDialog({
        tab: "subs",
        notice: `${name(inc.player)} is injured and needs to come off. Choose a replacement, or your assistant will make the change.`,
        preselectOff: inc.player,
        resume: true,
      });
    } else if (start.controls && inc.kind === "red") {
      setDialog({
        tab: "shape",
        notice:
          inc.team === side
            ? `${name(inc.player)} has been sent off. Reorganise the team.`
            : `${name(inc.player)} of ${teamName(inc.team)} has been sent off. A chance to change your approach.`,
        preselectOff: null,
        resume: true,
      });
    } else {
      setIncident(null);
      setPlaying(true);
    }
  }, [frame, incident, dialog, replay, start.controls, side, name, teamName]);

  const skipActiveHighlight = useCallback(() => {
    if (!activeHighlight) return;
    const target = Math.min(Math.max(0, frameCount - 1), activeHighlight.endFrame);
    setSkippedClipIds((prev) => {
      const next = new Set(prev);
      next.add(activeHighlight.id);
      return next;
    });
    camRef.current = null;
    lastSeen.current = Math.max(lastSeen.current, target);
    varSeen.current = Math.max(varSeen.current, target);
    frameRef.current = target;
    setFrame(target);
  }, [activeHighlight, frameCount]);

  // Spacebar toggles pause/play during live match (and skips active replay),
  // ignored while typing or when a modal/dialog is open.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== "Space" && e.key !== " ") return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const el = document.activeElement as HTMLElement | null;
      if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable)) return;
      if (dialog || winOpen || fullTime || ordering !== null || incident !== null) return;
      if (ended || atBreak) return;
      e.preventDefault();
      if (replay) {
        setReplay(null);
      } else if (showPreMatchCard) {
        return;
      } else if (preStage === "broadcast_lineups") {
        startWalkout();
      } else if (preStage === "walkout") {
        kickOffNow();
      } else {
        setPlaying((p) => !p);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialog, winOpen, fullTime, ordering, incident, ended, atBreak, replay, showPreMatchCard, preStage, startWalkout, kickOffNow]);
  // The crowd: follows events & notes as they appear on screen, scaled by away support share & atmosphere.
  const atmoMult =
    start.atmosphere === "cauldron" ? 1.35 : start.atmosphere === "electric" ? 1.24 : start.atmosphere === "heated" ? 1.12 : 1.0;
  const zoomListener = useRef(touchline(start.pitch_length, start.pitch_width));
  const triggerCrowd = useCrowd({
    referee: officialsRef.current,
    listener: activeStadium?.listener ?? (cameraMode === "zoom" ? zoomListener.current : undefined),
    track: stream, fps,
    events,
    notes,
    frame,
    minute: shown.minute,
    matchday,
    playing,
    quiet: !!replay || atBreak,
    ended: fullTime,
    speed: effSpeed,
    lastFrame: engineDone ? frameCount - 1 : undefined,
    pitchLength: start.pitch_length, pitchWidth: start.pitch_width, stride: fl, periods,
    stadium: {
      weather: start.conditions?.weather ?? start.weather,
      surface: start.visuals?.surface, pitchCondition: start.conditions?.pitch,
      nations: start.visuals?.supporter_nations, clubs: [home.club_id, away.club_id],
      capacity: start.visuals?.capacity, coveredPct: start.visuals?.covered_pct, bowl: start.visuals?.bowl,
      attendance: start.attendance, awayAttendance: start.away_attendance,
    },
    atmosphere: atmoMult,
    volume: crowdVol,
    muted: crowdMuted,
  });

  // VAR check drama overlay on key goals, red cards, and genuine VAR-disallowed strikes.
  useEffect(() => {
    const from = varSeen.current;
    if (frame <= from) return;
    varSeen.current = frame;
    if (!varEnabled || effSpeed > 8 || replay) return;
    const disallowed = notes.find((n) => n.frame > from && n.frame <= frame && n.kind.type === "var_disallowed");
    if (disallowed && disallowed.kind.type === "var_disallowed") {
      varTimers.current.forEach((t) => window.clearTimeout(t));
      varTimers.current = [];
      const key = Date.now();
      const reason = disallowed.kind.reason;
      const homeScoring = disallowed.team === 0;
      const scorerName = name(disallowed.kind.scorer);
      setVarBanner({ text: `VAR CHECK — Reviewing ${scorerName}'s goal…`, tone: "check", key });
      triggerCrowd("var_check");
      // Brief dramatic playback hold when watching live at normal speed so the VAR check lands!
      const shouldHold = playing && effSpeed <= 4;
      if (shouldHold) setPlaying(false);
      const t1 = window.setTimeout(() => {
        setVarBanner({ text: `NO GOAL! VAR DISALLOWED — ${reason}`, tone: "bad", key: key + 1 });
        setFlash({ title: "NO GOAL!", sub: `VAR rules out ${scorerName}'s strike · ${reason}`, tone: "red", key: key + 1 });
        triggerCrowd(homeScoring ? "var_boo" : "var_roar");
        if (shouldHold) setPlaying(true);
        const t2 = window.setTimeout(() => {
          setVarBanner((cur) => (cur && cur.key === key + 1 ? null : cur));
        }, 2400);
        varTimers.current.push(t2);
      }, 1450);
      varTimers.current.push(t1);
      return;
    }
    const hit = events.find((e) => e.frame > from && e.frame <= frame && (e.kind.type === "goal" || e.kind.type === "red"));
    if (!hit) return;
    varTimers.current.forEach((t) => window.clearTimeout(t));
    varTimers.current = [];
    const k = hit.kind;
    const key = Date.now();
    const label = k.type === "goal" ? "Checking possible offside / foul in build-up…" : "Reviewing serious foul play…";
    setVarBanner({ text: `VAR CHECK — ${label}`, tone: "check", key });
    triggerCrowd("var_check");
    const t1 = window.setTimeout(() => {
      const homeEvent = hit.team === 0;
      const verdict = k.type === "goal" ? "VAR CONFIRMED — Goal stands!" : "VAR CONFIRMED — Red card stands";
      setVarBanner({ text: verdict, tone: homeEvent === (k.type === "goal") ? "good" : "bad", key: key + 1 });
      triggerCrowd(homeEvent === (k.type === "goal") ? "var_roar" : "var_boo");
      const t2 = window.setTimeout(() => {
        setVarBanner((cur) => (cur && cur.key === key + 1 ? null : cur));
      }, 1600);
      varTimers.current.push(t2);
    }, 1500);
    varTimers.current.push(t1);
  }, [frame, events, notes, varEnabled, effSpeed, replay, playing, triggerCrowd, name]);

  useEffect(() => {
    return () => {
      varTimers.current.forEach((t) => window.clearTimeout(t));
    };
  }, []);
  useEffect(() => {
    if (!ended) return;
    setPlaying(false);
    // The final whistle: a short "FULL TIME" flash on the pitch, then the report.
    if (motionReduced()) {
      setFullTime(true);
      return;
    }
    const goals = [0, 0];
    for (const e of events) if (e.kind.type === "goal" && e.team < 2) goals[e.team]++;
    setFlash({ title: "FULL TIME", sub: `${home.name} ${goals[0]} – ${goals[1]} ${away.name}`, tone: "ft", key: -1 });
    const t = window.setTimeout(() => setFullTime(true), 1500);
    return () => window.clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ended]);
  const scoreBump = useBump(events.filter((e) => e.kind.type === "goal" && e.frame <= frame).length);
  const ftBump = useBump(ended);

  const viewFrame = replay ? replayFrame : frame;

  // Live heat is worked out again every half a minute of match time.
  const heatTick = Math.floor(frameCount / Math.max(1, fps * 30));
  const liveHeatGrid = useMemo(() => {
    if (!liveHeat || frameCount < 2) return null;
    const subs = events
      .filter((e) => e.kind.type === "substitution")
      .map((e) => (e.kind.type === "substitution" ? { frame: e.frame, off: e.kind.off, on: e.kind.on } : null))
      .filter((x): x is { frame: number; off: Id; on: Id } => x !== null);
    const total = Math.floor(stream.frames.length / fl);
    return heatGrid({
      data: stream.frames,
      fl,
      total,
      fps,
      L: start.pitch_length,
      W: start.pitch_width,
      playerAt: slotTracker(start.slot_players, subs),
      pick: (_, k) => (k < 11 ? 0 : 1) === liveHeat.team,
      from: liveHeat.recent ? total - fps * 60 * 15 : 0,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveHeat, heatTick, start, fl, fps, stream]);
  // Draw. The animation loop calls this every screen frame through drawRef;
  // it also runs whenever what it draws changes.
  useEffect(() => {
    drawRef.current = draw;
    draw();
    function draw() {
    const viewFrame = replay ? replayRef.current : frameRef.current;
    const c = canvas.current;
    if (!c || !wrap.current) return;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    if (inPreMatchBroadcast && (preStage === "broadcast_lineups" || preStage === "walkout")) {
      if (stadium) {
        const prePic = presentMatch(start, preMatchTrack, [], [], [], 0, officialsRef.current);
        if (prePic) {
          stadium.draw(ctx, prePic.sample, prePic.actors, [], {
            width: box.w,
            height: box.h,
            names: "off",
            side,
            intro: preElapsedRef.current,
            introMode: preStage === "broadcast_lineups" ? "stadium_pan" : "walkout",
            hideBroadcastCard: true,
          });
        }
        pitchHitsRef.current = [];
        return;
      }
      drawPreMatch2DCanvas(ctx, c, box, start, preStage, preElapsedRef.current, scaleView);
      pitchHitsRef.current = [];
      return;
    }
    if (frameCount < 1) return;
    const L = start.pitch_length,
      W = start.pitch_width;
    const data = stream.frames;
    const picture = presentMatch(start, stream, periods, events, notes, viewFrame, officialsRef.current);
    if (!picture) return;
    const { sample, actors: cast } = picture;
    const { flip, fx, fy, total, f0, at, lerp, ballAt, bm, bym, bz, nets, slots, carrierIdx } = sample;
    const { officials, offsideSide, whistlePulse, recentCardEv, leftDefTeam, rightDefTeam, leftOffsideLineX, rightOffsideLineX, poses } = cast;
    const showFor = SHOUT_SHOW_SECONDS * fps;
    const bubble = new Map<number, { glyph: string; alpha: number }>();
    for (let k = 0; k < marks.length; k++) {
      const m = marks[k];
      const from = shoutStart.current.get(k) ?? m.frame;
      const age = viewFrame - from;
      if (age < 0 || age > showFor) continue;
      const alpha = age > showFor * 0.7 ? Math.max(0.15, (showFor - age) / (showFor * 0.3)) : 1;
      const glyph = SHOUT_GLYPH[m.shout] ?? "!";
      for (let i = m.team * 11; i < m.team * 11 + 11; i++) {
        if (m.player !== null && slots[i] !== m.player) continue;
        bubble.set(i, { glyph, alpha });
      }
    }

    const resolvedAway = resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary);
    const awayPrimary = resolvedAway.primary;
    const awaySecondary = resolvedAway.secondary;
    const tactics = tacticalFrame(sample, blockView, side, [home.kit_primary, awayPrimary], shown.orders);
    const { blocks, lines, links } = tactics;
    if (activeStadium) {
      const hits = activeStadium.draw(ctx, sample, cast, events, {
        width: box.w, height: box.h, names: nameMode, side, offside: replay?.offside,
        offsideView, tactics, blockLabels, trails, heat: replay ? null : liveHeatGrid,
        intro: undefined, clip: replay ?? undefined, replaySpeed,
        warming: replay ? undefined : shown.bench_prep?.filter((bp) => bp.warming !== null).map((bp) => bp.player),
        bubble, speech,
      });
      pitchHitsRef.current = hits;
      return;
    }
    const { cssW, cssH } = fitPitch(Math.max(200, box.w), Math.max(120, box.h), L, W);
    const dpr = window.devicePixelRatio || 1;
    if (c.width !== Math.round(cssW * dpr) || c.height !== Math.round(cssH * dpr)) {
      c.width = Math.round(cssW * dpr);
      c.height = Math.round(cssH * dpr);
      c.style.width = `${cssW}px`;
      c.style.height = `${cssH}px`;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
    const bx = ox + bm * sx, by = oy + bym * sy;
    const coords = sample.coords.map(p => p && ({ ...p, x: ox + p.xm * sx, y: oy + p.ym * sy }));

    // Broadcast Zoom camera (1.45x) smoothly tracking ball with clamped bounds (full pitch in between-highlights 2D).
    ctx.save();
    // Where the pitch sits on screen (the zoom camera moves and scales it).
    let cam = { tx: 0, ty: 0, z: 1 };
    if (cameraMode === "zoom" && !betweenHighlights) {
      const zoom = 1.45;
      const targetX = bx;
      const targetY = by;
      const prev = camRef.current ?? { x: targetX, y: targetY };
      const cx = prev.x + (targetX - prev.x) * 0.14;
      const cy = prev.y + (targetY - prev.y) * 0.14;
      camRef.current = { x: cx, y: cy };
      const minTx = cssW - cssW * zoom;
      const minTy = cssH - cssH * zoom;
      const tx = Math.max(minTx, Math.min(0, cssW / 2 - cx * zoom));
      const ty = Math.max(minTy, Math.min(0, cssH / 2 - cy * zoom));
      ctx.translate(tx, ty);
      ctx.scale(zoom, zoom);
      cam = { tx, ty, z: zoom };
      zoomListener.current.angle = "zoom";
      zoomListener.current.x = ((cssW / 2 - tx) / zoom - ox) / sx;
      zoomListener.current.y = 8;
      zoomListener.current.z = ((cssH / 2 - ty) / zoom - oy) / sy + W * 0.44;
    } else {
      camRef.current = null;
    }

    drawPitch(ctx, cssW, cssH, L, W, nets);
    drawPitchAtmosphere(ctx, cssW, cssH, L, W, {
      weather: String(start.weather),
      pitch: start.conditions?.pitch ?? 75,
      evening: start.atmosphere === "electric" || start.atmosphere === "cauldron",
      tick: viewFrame,
    });
    if (liveHeatGrid && !replay) paintHeat(ctx, liveHeatGrid, sx, sy, ox, oy, L, W, flip);

    // uiR sizes what is laid over play (bubbles, labels, lines, clicks), r the
    // people themselves: 1.25 m in Broadcast, 0.8 m in Realistic.
    const uiR = Math.max(6, 1.25 * sx);
    const r = scaleView === "realistic" ? Math.max(4.5, 0.8 * sx) : uiR;

    // The bottom apron: dugouts with substitutes and staff, the managers,
    // substitutes warming up, the fourth official and the physio.
    const warmingSubs: WarmingSub[] = (shown.bench_prep ?? [])
      .filter((bp) => bp.warming !== null)
      .map((bp) => {
        const p = known.get(bp.player);
        return {
          team: (bp.team === 0 ? 0 : 1) as 0 | 1,
          colour: bp.team === 0 ? home.kit_primary : awayPrimary,
          edge: bp.team === 0 ? home.kit_secondary : awaySecondary,
          number: p?.player.number ?? 12,
        };
      });
    // The last item that matches (Array.findLast needs a newer library target).
    const lastOf = <T,>(xs: readonly T[], ok: (x: T) => boolean): T | undefined => {
      for (let k = xs.length - 1; k >= 0; k--) if (ok(xs[k])) return xs[k];
      return undefined;
    };
    const ago = (frame: number) => (viewFrame - frame) / fps;
    const within = (frame: number, secs: number) => frame <= viewFrame && ago(frame) <= secs;
    const benchSide = (team: 0 | 1): BenchSide => {
      const sheet = team === 0 ? home : away;
      // The manager's mood: a goal beats a decision, a decision beats a shout.
      let pose: ManagerPose = "idle";
      let poseAge = 0;
      let jump = 0;
      const goal = lastOf(events, (e) => e.kind.type === "goal" && within(e.frame, 6));
      const appealNote = lastOf(notes, 
        (n) =>
          within(n.frame, 3) &&
          (((n.kind.type === "foul" || n.kind.type === "tactical_foul" || n.kind.type === "offside") && n.team === team) ||
            (n.kind.type === "penalty" && n.team !== team)),
      );
      const appealCard = lastOf(events, (e) => (e.kind.type === "yellow" || e.kind.type === "red") && e.team === team && within(e.frame, 3));
      const shoutAt = Math.max(
        lastOf(marks, (m) => m.team === team && !m.team_talk && within(m.frame, 3))?.frame ?? -1,
        lastOf(notes, (n) => n.kind.type === "tactical" && n.team === team && within(n.frame, 3))?.frame ?? -1,
      );
      if (goal) {
        pose = goal.team === team ? "celebrate" : "despair";
        poseAge = ago(goal.frame) / 6;
        if (goal.team === team) jump = Math.min(1, ago(goal.frame) / 5);
      } else if (appealCard || appealNote) {
        const f = Math.max(appealCard?.frame ?? -1, appealNote?.frame ?? -1);
        pose = "appeal";
        poseAge = ago(f) / 3;
      } else if (shoutAt >= 0) {
        pose = "shout";
        poseAge = ago(shoutAt) / 3;
      }
      return {
        team,
        colour: team === 0 ? home.kit_primary : awayPrimary,
        edge: team === 0 ? home.kit_secondary : awaySecondary,
        short: sheet.short_name,
        seated: Math.max(0, sheet.bench.length - warmingSubs.filter((w) => w.team === team).length),
        manager: !(
          team === side &&
          (start.touchline_ban ||
            presence?.kind === "absent" ||
            (presence?.kind === "late" && shown.minute < presence.minutes))
        ),
        pose,
        poseAge,
        jump: jump > 0 && jump < 1 ? jump : 0,
      };
    };
    const subEv = lastOf(events, (e) => e.kind.type === "substitution" && within(e.frame, 5));
    const board: SubBoard | null =
      subEv && subEv.kind.type === "substitution"
        ? {
            on: known.get(subEv.kind.on)?.player.number ?? 0,
            off: known.get(subEv.kind.off)?.player.number ?? 0,
            colour: subEv.team === 0 ? home.kit_primary : awayPrimary,
            progress: ago(subEv.frame) / 5,
          }
        : null;
    // The physio goes to where the player went down.
    const hurt = lastOf(events, (e) => e.kind.type === "injury" && within(e.frame, PHYSIO_OUT * 2 + PHYSIO_TREAT));
    let physio: PhysioRun | null = null;
    if (hurt && hurt.kind.type === "injury") {
      const id = hurt.kind.player;
      let i = slots.indexOf(id);
      if (i < 0) {
        const swap = events.find((e) => e.kind.type === "substitution" && e.kind.off === id && e.frame >= hurt.frame);
        if (swap && swap.kind.type === "substitution") i = slots.indexOf(swap.kind.on);
      }
      const kx = 3 + i * 2;
      const hf = Math.min(total - 1, Math.max(0, hurt.frame));
      if (i >= 0 && at(hf, kx) >= 0) {
        physio = {
          team: hurt.team === 0 ? 0 : 1,
          x: ox + fx(at(hf, kx) / 10) * sx,
          y: oy + fy(at(hf, kx + 1) / 10) * sy,
          t: ago(hurt.frame),
        };
      }
    }
    const leftTeam: 0 | 1 = flip ? 1 : 0;
    drawDugouts(ctx, cssW, cssH, L, W, {
      sides: [benchSide(leftTeam), benchSide(leftTeam === 0 ? 1 : 0)],
      warmingSubs,
      board,
      physio,
      tick: viewFrame,
      r,
    });

    // Cache clickable screen coordinates of user's own players for instant click-to-order on the 2D pitch.
    const hits: { id: Id; x: number; y: number; r: number }[] = [];
    for (let i = 0; i < 22; i++) {
      const cp = coords[i];
      if (!cp || cp.team !== side) continue;
      hits.push({ id: slots[i], x: cp.x, y: cp.y, r: uiR * 1.45 });
    }
    pitchHitsRef.current = hits;

    if (tacOverlay) {
      for (const b of blocks) {
        const h = hull(b.shape.pts);
        ctx.beginPath();
        h.forEach((q, i) => (i === 0 ? ctx.moveTo(ox + q[0] * sx, oy + q[1] * sy) : ctx.lineTo(ox + q[0] * sx, oy + q[1] * sy)));
        ctx.closePath();
        ctx.save();
        ctx.fillStyle = b.colour;
        ctx.globalAlpha = 0.14;
        ctx.fill();
        ctx.globalAlpha = 0.6;
        ctx.strokeStyle = b.colour;
        ctx.lineWidth = 1.4;
        ctx.stroke();
        ctx.restore();
      }
      const lineX = (team: number) => lines[team] === null ? null : ox + lines[team] * sx;
      drawTacticalLines(ctx, lineX(0), lineX(1), oy, W * sy, home.kit_primary, awayPrimary);
      if (links.length > 0) {
        ctx.save();
        ctx.setLineDash([4, 4]);
        ctx.lineWidth = 1.6;
        for (const {from, to, colour} of links) {
          ctx.strokeStyle = colour;
          ctx.beginPath();
          ctx.moveTo(ox + from.xm * sx, oy + from.ym * sy);
          ctx.lineTo(ox + to.xm * sx, oy + to.ym * sy);
          ctx.stroke();
        }
        ctx.restore();
      }
    }

    if (trails) {
      // The last four seconds of each player's run, and of the ball.
      const back = Math.max(1, Math.round(fps / 2));
      const trail = (kx: number, colour: string) => {
        ctx.beginPath();
        let started = false;
        for (let j = 8; j >= 0; j--) {
          const f = f0 - j * back;
          if (f < 0) continue;
          const x = data[f * fl + kx],
            y = data[f * fl + kx + 1];
          if (x < 0 && y < 0) continue;
          if (!started) ctx.moveTo(ox + fx(x / 10) * sx, oy + fy(y / 10) * sy);
          else ctx.lineTo(ox + fx(x / 10) * sx, oy + fy(y / 10) * sy);
          started = true;
        }
        ctx.strokeStyle = colour;
        ctx.globalAlpha = 0.45;
        ctx.lineWidth = Math.max(1, r / 3);
        ctx.stroke();
        ctx.globalAlpha = 1;
      };
      for (let i = 0; i < 22; i++) trail(3 + i * 2, i < 11 ? home.kit_primary : awayPrimary);
      trail(0, "#ffffff");
    }

    drawOfficials(ctx, officials, { L, W, ox, oy, sx, sy, r, offsideSide, whistlePulse });

    const liveMap = new Map(shown.players.map((lp) => [lp.id, lp]));
    for (let i = 0; i < 22; i++) {
      const cPos = coords[i];
      if (!cPos) continue;
      const { x, y, team, gk, angle } = cPos;
      let fill = team === 0 ? home.kit_primary : awayPrimary;
      let edge = team === 0 ? home.kit_secondary : awaySecondary;
      if (gk) {
        fill = team === 0 ? "#e8c14a" : "#9b59b6";
        edge = "#222";
      }
      const pid = slots[i];
      const p = known.get(pid);
      const lp = liveMap.get(pid);
      const isCarrier = i === carrierIdx;
      const nearBall = (x - bx) ** 2 + (y - by) ** 2 < (uiR * 9.5) ** 2;
      const label =
        nameMode === "off" || !p
          ? null
          : nameMode === "all" || isCarrier || nearBall
            ? p.player.name.split(" ").slice(-1)[0]
            : null;
      const diving = cast.dives.has(i);
      drawPlayer2D(ctx, {
        x,
        y,
        r,
        angle: cast.diveAngles.get(i) ?? angle,
        fill,
        edge,
        inkColor: ink(fill),
        number: p?.player.number ?? i + 1,
        isCarrier,
        fitness: cPos.condition?.fitness ?? lp?.fitness ?? 1,
        energy: cPos.condition?.reserve ?? lp?.energy ?? 1,
        energyCap: cPos.condition ? 1 : lp?.energy_cap ?? 1,
        overdrafting: cPos.condition?.overdrafting ?? lp?.overdrafting ?? false,
        diving,
        label,
        pose: poses.get(i),
        jump: cast.jumps.get(i),
        challenge: cast.challenges.get(i),
        tick: viewFrame,
      });
    }
    // Live toggleable FIFA Law 11 offside line(s)
    if (offsideView !== "off" && !replay?.offside) {
      const rightLaw11X = Math.max(L * 0.5, rightOffsideLineX, bm);
      const leftLaw11X = Math.min(L * 0.5, leftOffsideLineX, bm);
      const carrierTeam = sample.possession.team;
      const showRight = offsideView === "both" || carrierTeam === leftDefTeam || (carrierTeam === null && bm >= L * 0.5);
      const showLeft = offsideView === "both" || carrierTeam === rightDefTeam || (carrierTeam === null && bm < L * 0.5);
      if (showRight) {
        const offsideAttackers = coords
          .filter((c): c is NonNullable<typeof c> => c !== null && c.team === leftDefTeam && !c.gk && c.xm > rightLaw11X + 0.15)
          .map((c) => ({ x: c.x, y: c.y }));
        drawLiveOffsideLine(ctx, {
          x: ox + rightLaw11X * sx,
          topY: oy,
          botY: oy + W * sy,
          r: uiR,
          colour: "rgba(255, 214, 10, 0.85)",
          label: offsideView === "both" ? "OFFSIDE" : "OFFSIDE LINE",
          offsidePlayers: offsideAttackers,
        });
      }
      if (showLeft) {
        const offsideAttackers = coords
          .filter((c): c is NonNullable<typeof c> => c !== null && c.team === rightDefTeam && !c.gk && c.xm < leftLaw11X - 0.15)
          .map((c) => ({ x: c.x, y: c.y }));
        drawLiveOffsideLine(ctx, {
          x: ox + leftLaw11X * sx,
          topY: oy,
          botY: oy + W * sy,
          r: uiR,
          colour: "rgba(96, 200, 255, 0.82)",
          label: offsideView === "both" ? "OFFSIDE" : "OFFSIDE LINE",
          offsidePlayers: offsideAttackers,
        });
      }
    }
    // In an offside replay: the line when the ball was played, and the man.
    if (replay?.offside && viewFrame >= replay.offside.pass - fps * 0.5) {
      const o = replay.offside;
      const i = slots.indexOf(o.player);
      const kx = 3 + i * 2;
      const pf = Math.min(total - 1, Math.max(0, o.pass));
      const man = i >= 0 && at(f0, kx) >= 0 ? { x: ox + fx(lerp(kx)) * sx, y: oy + fy(lerp(kx + 1)) * sy } : null;
      const then = i >= 0 && at(pf, kx) >= 0 ? ox + fx(at(pf, kx) / 10) * sx : null;
      drawOffsideLine(ctx, ox + fx(o.line) * sx, cssH, uiR, man, then, viewFrame < o.pass + fps * 0.6);
    }
    // Bubbles by the players a recent shout or talk reached.
    for (const [i, b] of bubble) {
      const kx = 3 + i * 2;
      if (at(f0, kx) < 0 && at(f0, kx + 1) < 0) continue;
      drawShoutBubble(ctx, ox + fx(lerp(kx)) * sx, oy + fy(lerp(kx + 1)) * sy, uiR, b.glyph, b.alpha);
    }
    // What players shouted back from the pitch.
    const nowMs = performance.now();
    for (const sp of speech) {
      if (sp.until < nowMs) continue;
      const i = slots.indexOf(sp.id);
      if (i < 0) continue;
      const kx = 3 + i * 2;
      if (at(f0, kx) < 0 && at(f0, kx + 1) < 0) continue;
      drawSpeech(ctx, ox + fx(lerp(kx)) * sx, oy + fy(lerp(kx + 1)) * sy, uiR, sp.text, cssW);
    }
    // Fast shot-power ball streak!
    const fPrevBall = Math.max(0, f0 - 2);
    const pbx = ox + fx(at(fPrevBall, 0) / 10) * sx;
    const pby = oy + fy(at(fPrevBall, 1) / 10) * sy;
    const ballSpeedPx = Math.hypot(bx - pbx, by - pby);
    const ballR = scaleView === "realistic" ? Math.max(2.2, 0.175 * sx) : r * 0.55;
    if (ballSpeedPx > uiR * 2.2) {
      const grad = ctx.createLinearGradient(pbx, pby, bx, by);
      grad.addColorStop(0, "rgba(255,255,255,0)");
      grad.addColorStop(1, "rgba(255,255,255,0.68)");
      ctx.strokeStyle = grad;
      ctx.lineWidth = Math.max(2, ballR * 1.1);
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(pbx, pby);
      ctx.lineTo(bx, by);
      ctx.stroke();
    }
    const { loose, helping } = sample;
    if (loose && helping) drawLooseBall(ctx, ox + loose.x * sx, oy + loose.z * sy, ballR, helping.age);
    // A ball in the net sits just behind the line while the net is moving.
    const inNet = nets.find((n) => (n.side === 0 ? bm < 2 : bm > L - 2));
    const pushed = inNet ? (inNet.side === 0 ? -1 : 1) * 1.1 * inNet.amp * sx : 0;
    // The shadow sits on the ball's true spot on the ground, so a high ball
    // shows where it is over the pitch; the ball is lifted above it and grows
    // a little with height.
    ctx.beginPath();
    ctx.ellipse(bx + pushed, by, ballR, ballR * 0.73, 0, 0, Math.PI * 2);
    ctx.fillStyle = `rgba(0,0,0,${Math.max(0.12, 0.3 - bz * 0.015).toFixed(3)})`;
    ctx.fill();
    ctx.beginPath();
    ctx.arc(bx + pushed, by - bz * sy * 0.4, ballR * (1 + bz / 20), 0, Math.PI * 2);
    ctx.fillStyle = "#fff";
    ctx.fill();
    ctx.strokeStyle = "#111";
    ctx.lineWidth = 1;
    ctx.stroke();

    // Rich 2D broadcast match animations (cards, goal shockwave/sparkles, VAR box, penalty spotlight, woodwork, save ring, free-kick spray).
    const matchFx: PitchFx = {};
    if (recentCardEv && (recentCardEv.kind.type === "yellow" || recentCardEv.kind.type === "red")) {
      const ci = slots.indexOf(recentCardEv.kind.player);
      const cp = ci >= 0 ? coords[ci] : null;
      if (cp) {
        matchFx.card = {
          x: cp.x,
          y: cp.y,
          kind: recentCardEv.kind.type,
          progress: Math.min(1, (viewFrame - recentCardEv.frame) / (fps * 2.8)),
        };
      }
    }
    const recentGoalEv = events.find((e) => e.kind.type === "goal" && viewFrame >= e.frame && viewFrame <= e.frame + fps * 2.6);
    if (recentGoalEv && recentGoalEv.kind.type === "goal") {
      const goalSideRaw: 0 | 1 = ballAt(recentGoalEv.frame) < L / 2 ? 0 : 1;
      const goalSide: 0 | 1 = flip ? ((1 - goalSideRaw) as 0 | 1) : goalSideRaw;
      const si = slots.indexOf(recentGoalEv.kind.scorer);
      const sp = si >= 0 ? coords[si] : null;
      matchFx.goal = {
        side: goalSide,
        colour: recentGoalEv.team === 0 ? home.kit_primary : awayPrimary,
        scorer: sp ? { x: sp.x, y: sp.y } : null,
        progress: Math.min(1, (viewFrame - recentGoalEv.frame) / (fps * 2.6)),
      };
    }
    const recentVarDis = notes.find((n) => n.kind.type === "var_disallowed" && viewFrame >= n.frame && viewFrame <= n.frame + fps * 3.8);
    if (recentVarDis) {
      const attackRight = (recentVarDis.team === 0) !== flip;
      matchFx.varBox = {
        side: attackRight ? 1 : 0,
        disallowed: true,
        progress: Math.min(1, (viewFrame - recentVarDis.frame) / (fps * 3.8)),
      };
    } else if (varBanner && varBanner.tone === "check") {
      matchFx.varBox = {
        side: bm >= L / 2 ? 1 : 0,
        disallowed: false,
        progress: (viewFrame % (fps * 2)) / (fps * 2),
      };
    }
    const recentPen = notes.find((n) => n.kind.type === "penalty" && viewFrame >= n.frame && viewFrame <= n.frame + fps * 4.5);
    if (recentPen) {
      const attackRight = (recentPen.team === 0) !== flip;
      matchFx.penalty = {
        side: attackRight ? 1 : 0,
        progress: Math.min(1, (viewFrame - recentPen.frame) / (fps * 4.5)),
      };
    }
    const recentWood = notes.find((n) => n.kind.type === "woodwork" && viewFrame >= n.frame && viewFrame <= n.frame + fps * 1.2);
    if (recentWood) {
      const attackRight = (recentWood.team === 0) !== flip;
      matchFx.woodwork = {
        side: attackRight ? 1 : 0,
        progress: Math.min(1, (viewFrame - recentWood.frame) / (fps * 1.2)),
      };
    }
    const recentSaveEv = events.find((e) => e.kind.type === "save" && viewFrame >= e.frame && viewFrame <= e.frame + fps * 1.0);
    if (recentSaveEv && recentSaveEv.kind.type === "save") {
      const ki = slots.indexOf(recentSaveEv.kind.keeper);
      const kp = ki >= 0 ? coords[ki] : null;
      if (kp) {
        matchFx.save = {
          x: kp.x,
          y: kp.y,
          progress: Math.min(1, (viewFrame - recentSaveEv.frame) / (fps * 1.0)),
        };
      }
    }
    const recentFk = notes.find((n) => n.kind.type === "free_kick" && viewFrame >= n.frame && viewFrame <= n.frame + fps * 3.0);
    if (recentFk) {
      const attackRight = (recentFk.team === 0) !== flip;
      matchFx.freeKick = {
        bx,
        by,
        goalX: attackRight ? ox + L * sx : ox,
        goalY: oy + (W * sy) / 2,
        progress: Math.min(1, (viewFrame - recentFk.frame) / (fps * 3.0)),
      };
    }
    drawMatchEffects(ctx, cssW, cssH, L, W, uiR, matchFx);

    ctx.restore();

    // Attack-direction labels fixed in screen space (stays readable in Zoom mode).
    ctx.font = `600 ${Math.max(10, Math.min(14, Math.round(cssH / 32)))}px system-ui, sans-serif`;
    ctx.fillStyle = "rgba(255,255,255,0.62)";
    ctx.textBaseline = "top";
    const homeRight = !flip;
    ctx.textAlign = "left";
    ctx.fillText(homeRight ? `${home.short_name} →` : `← ${home.short_name}`, ox + 6, 4);
    ctx.textAlign = "right";
    ctx.fillText(homeRight ? `← ${away.short_name}` : `${away.short_name} →`, cssW - ox - 6, 4);
    ctx.textAlign = "left";

    // The blocks' numbers, in screen space so they stay readable in Zoom
    // mode: hidden by default, toggleable via "Line metrics" in Overlays.
    if (blockLabels) {
      const prevEase = blockEase.current;
      const easing = playing && !replay && prevEase !== null && viewFrame >= prevEase.frame && viewFrame - prevEase.frame < fps * 3;
      const a = easing ? 1 - Math.exp(-(viewFrame - prevEase.frame) / fps) : 1;
      const eased: ([number, number, number] | null)[] = [null, null];
      for (const b of blocks) {
        const raw: [number, number, number] = [b.shape.lineHeight, b.shape.length, b.shape.width];
        const was = easing ? prevEase.v[b.team] : null;
        const v = was ? (raw.map((x, k) => was[k] + a * (x - was[k])) as [number, number, number]) : raw;
        eased[b.team] = v;
        // The kit-coloured dot says whose block it is.
        const label = `Line ${v[0].toFixed(0)} m · ${v[1].toFixed(0)} m deep · ${v[2].toFixed(0)} m wide`;
        const fs = Math.max(10, Math.min(12, Math.round(cssH / 40)));
        ctx.font = `600 ${fs}px system-ui, sans-serif`;
        ctx.textBaseline = "middle";
        const chip = fs * 0.7;
        const tw = ctx.measureText(label).width + chip + 14;
        const th = fs + 8;
        const lineX = cam.tx + (ox + b.shape.line * sx) * cam.z;
        const edgeY = cam.ty + (b.team === 0 ? oy + 3 : oy + W * sy - 3 - th / cam.z) * cam.z;
        const lx = Math.min(Math.max(lineX - tw / 2, 4), cssW - tw - 4);
        const ly = Math.min(Math.max(edgeY, 24), cssH - th - 4);
        ctx.fillStyle = "rgba(10, 16, 24, 0.66)";
        ctx.beginPath();
        ctx.roundRect(lx, ly, tw, th, th / 2);
        ctx.fill();
        ctx.fillStyle = b.colour;
        ctx.beginPath();
        ctx.arc(lx + 6 + chip / 2, ly + th / 2, chip / 2, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "#f1f5f9";
        ctx.fillText(label, lx + 10 + chip, ly + th / 2 + 0.5);
      }
      blockEase.current = blocks.length > 0 ? { frame: viewFrame, v: eased } : null;
    } else {
      blockEase.current = null;
    }
    }
  }, [activeStadium, stadium, betweenHighlights, stream, viewFrame, replay, replaySpeed, preMatch, preStage, inPreMatchBroadcast, preMatchTrack, frameCount, events, notes, home, away, known, shown, start, fl, trails, marks, box, periods, speech, liveHeatGrid, cameraMode, nameMode, scaleView, tacOverlay, blockView, blockLabels, offsideView, side, playing, atBreak, effSpeed, varBanner, triggerCrowd]);

  const shownEvents = events.filter((e) => e.frame <= frame);
  const score = matchday.score;
  const eventXg = [0, 0];
  for (const e of shownEvents) {
    if (e.kind.type === "shot" && e.team < 2) eventXg[e.team] += e.kind.xg;
  }
  const liveXg: [number, number] = [
    Math.max(eventXg[0], shown.stats[0].xg),
    Math.max(eventXg[1], shown.stats[1].xg),
  ];
  const minuteNow = shown.minute;
  const pens = ended ? events.find((e) => e.kind.type === "penalties") : undefined;

  async function command(cmd: MatchCommand): Promise<string | null> {
    setError(null);
    try {
      const r = await api.matchCommand(cmd);
      setReaction(r.line);
      snaps.current.push({ ...r.snapshot, frame: Math.max(r.snapshot.frame, frameRef.current) });
      setLatest(r.snapshot);
      return r.line;
    } catch (e) {
      setError(String(e));
      return null;
    }
  }

  async function finish() {
    setFinishing(true);
    setPlaying(false);
    try {
      const played = await api.matchFinish();
      onDone(played);
    } catch (e) {
      setError(String(e));
      setFinishing(false);
    }
  }

  const liveOf = (id: Id) => shown.players.find((p) => p.id === id);
  const pn = (id: Id, label?: string) => (
    <PlayerName id={id} known={known} live={liveOf(id)} catalogue={catalogue} onPlayer={onPlayer}>
      {label ?? name(id)}
    </PlayerName>
  );

  const describe = (e: MatchEvent) => {
    const k = e.kind;
    const sideName = teamName(e.team);
    switch (k.type) {
      case "goal":
        return (
          <>
            <strong>Goal</strong> {sideName}: {pn(k.scorer)}
            {k.penalty ? " (pen)" : ""}
            {k.own_goal ? " (own goal)" : ""}
            {k.assist !== null && (
              <span className="muted">
                , assist {pn(k.assist, short(k.assist))}
              </span>
            )}
          </>
        );
      case "shot":
        return (
          <span className="muted">
            {k.on_target ? "Shot on target" : "Shot off target"}: {short(k.player)} ({sideName})
          </span>
        );
      case "save":
        return <span className="muted">Save by {short(k.keeper)}</span>;
      case "yellow":
        return (
          <>
            <span className="card-y" /> {pn(k.player)} ({sideName})
          </>
        );
      case "red":
        return (
          <>
            <span className="card-r" /> {pn(k.player)} sent off ({sideName})
          </>
        );
      case "injury":
        return (
          <span className="negative">
            Injury: {pn(k.player)} ({sideName})
          </span>
        );
      case "substitution":
        return (
          <>
            Sub {sideName}: {pn(k.on, short(k.on))} on for {pn(k.off, short(k.off))}
          </>
        );
      case "half_time":
        return <strong>Half time</strong>;
      case "full_time":
        return <strong>Full time</strong>;
      case "extra_time":
        return <strong>Extra time</strong>;
      case "penalties":
        return (
          <strong>
            Penalties: {k.home}–{k.away}
          </strong>
        );
      default:
        return null;
    }
  };

  const who: Who = useMemo(
    () => ({
      name,
      short,
      team: teamName,
      sideOf: (id: Id) => known.get(id)?.team,
    }),
    [name, short, teamName, known],
  );
  // The picture, sampled every few seconds, for the commentary between events.
  const commentary = useMemo(() => {
    const samples = commentarySamples(start, stream, periods, events, snaps.current);
    const homePos = baseTable?.rows.findIndex((r) => r.club_id === home.club_id);
    const awayPos = baseTable?.rows.findIndex((r) => r.club_id === away.club_id);
    const playerMeta: Record<number, { goals?: number; assists?: number; apps?: number; age?: number; position?: string }> = {};
    for (const [id, k] of known.entries()) {
      playerMeta[id] = {
        position: k.player.natural_position,
      };
    }
    return buildCommentary(events, notes, samples, fps, who, start.pitch_length, start.pitch_width, {
      stadium: start.stadium,
      weather: String(start.weather),
      competition: start.competition,
      formations: [home.formation, away.formation],
      referee: start.conditions?.referee_name,
      attendance: start.attendance,
      positions: [homePos !== undefined && homePos >= 0 ? homePos + 1 : null, awayPos !== undefined && awayPos >= 0 ? awayPos + 1 : null],
      playerMeta,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [events, notes, latest, fps, who, stream, periods, start, baseTable, known]);
  // Who had the ball in each stretch of the match, for the timeline.
  const strip = useMemo(() => {
    const data = stream.frames;
    const total = Math.floor(data.length / fl);
    const step = Math.max(1, Math.round(fps * STRIP_SECONDS));
    const every = Math.max(1, Math.round(fps));
    const out: number[] = [];
    for (let f0 = 0; f0 < total; f0 += step) {
      let homeCount = 0,
        n = 0;
      for (let f = f0; f < Math.min(total, f0 + step); f += every) {
        const { phase, team } = possessionAt(data, fl, f, stream.ball_state);
        if (phase !== "dead" && team !== null) {
          n++;
          if (team === 0) homeCount++;
        }
      }
      out.push(n ? homeCount / n : 0.5);
    }
    return out;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [frameCount, fl, fps, stream]);
  function seek(f: number) {
    setReplay(null);
    setPlaying(false);
    setFlash(null);
    setEventPill(null);
    setCutNotice(null);
    camRef.current = null;
    frameRef.current = f;
    lastSeen.current = f;
    varSeen.current = f;
    setSkippedClipIds((prev) => {
      if (prev.size === 0) return prev;
      const next = new Set<number>();
      for (const id of prev) if (id < f) next.add(id);
      return next;
    });
    setFrame(f);
  }
  function goLive() {
    const maxValid = Math.max(0, stream.frames.length / fl - 1);
    const target = Math.min(maxValid, liveEdge);
    setReplay(null);
    setFlash(null);
    setEventPill(null);
    setCutNotice(null);
    camRef.current = null;
    frameRef.current = target;
    lastSeen.current = target;
    varSeen.current = target;
    setFrame(target);
    if (!ended && !atBreak && !incident && !preMatch) {
      setPlaying(true);
    }
  }
  const heatValue = useMemo(() => {
    if (!heat) return null;
    const subs = events.filter((e) => e.kind.type === "substitution").map((e) => (e.kind.type === "substitution" ? { frame: e.frame, off: e.kind.off, on: e.kind.on } : null));
    const tracker = slotTracker(
      start.slot_players,
      subs.filter((x): x is { frame: number; off: Id; on: Id } => x !== null),
    );
    return heatGrid({
      data: stream.frames,
      fl,
      total: Math.floor(stream.frames.length / fl),
      fps,
      L: start.pitch_length,
      W: start.pitch_width,
      playerAt: tracker,
      pick: (id, k) => (heat.player !== null ? id === heat.player : (k < 11 ? 0 : 1) === heat.team),
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [heat, frameCount, events, start, fl, fps, stream]);
  const allLines = useMemo(() => [...commentary, ...colourLines].sort((a, b) => a.frame - b.frame), [commentary, colourLines]);
  const shownLines = preMatch ? [] : allLines.filter((l) => l.frame <= frame);
  const keyKinds = useMemo(() => new Set<MomentKind>([...moments, ...ALWAYS_KEY]), [moments]);
  const feedLines = feedMode === "key" ? shownLines.filter((l) => keyKinds.has(l.kind) || l.tone === "red") : shownLines;
  const lastLine = shownLines[shownLines.length - 1];

  // Colour from the commentary team on the big moments, when the AI is on.
  const asked = useRef<Set<string>>(new Set());
  const askedFrames = useRef<Set<number>>(new Set());
  const lastColourFrame = useRef<number>(-999999);
  const colourBusy = useRef(false);
  const lastFlow = useRef(0);
  useEffect(() => {
    if (replay || colourBusy.current) return;
    const want = COLOUR_FOR[intensity];
    const fresh = commentary.filter(
      (l) =>
        l.frame <= frame &&
        l.frame > frame - fps * 8 &&
        want.includes(l.kind) &&
        !asked.current.has(`${l.frame}:${l.kind}`) &&
        !askedFrames.current.has(l.frame),
    );
    const eligible = fresh.filter(
      (l) =>
        l.kind !== "analysis" &&
        (l.kind !== "save" || /WHAT A|Brilliant|Superb/.test(l.text)) &&
        (l.kind !== "offside" || l.tone === "chance") &&
        (l.kind !== "chance" || /HUGE|miss|PENALTY/i.test(l.text)) &&
        (l.kind !== "card" || l.tone === "red") &&
        (l.kind !== "whistle" || /FULL TIME|half-time/.test(l.text)),
    );
    const priority = (k: MomentKind) => (k === "goal" ? 0 : k === "card" ? 1 : k === "penalty" ? 2 : 3);
    eligible.sort((a, b) => priority(a.kind) - priority(b.kind) || b.frame - a.frame);
    let pickLine = eligible[0];
    if (!pickLine && intensity === "rich") {
      const flow = fresh.find((l) => l.kind === "analysis");
      if (flow && flow.frame - lastFlow.current > fps * 60 * 9) {
        lastFlow.current = flow.frame;
        pickLine = flow;
      }
    }
    if (!pickLine) return;
    const l = pickLine;
    const isGoal = l.kind === "goal";
    // Prevent back-to-back AI commentary bursts on the same incident (e.g. red card + penalty).
    if (!isGoal && l.frame - lastColourFrame.current < fps * 15) {
      asked.current.add(`${l.frame}:${l.kind}`);
      askedFrames.current.add(l.frame);
      return;
    }
    asked.current.add(`${l.frame}:${l.kind}`);
    askedFrames.current.add(l.frame);
    lastColourFrame.current = l.frame;
    const kind = l.kind === "whistle" ? (/FULL TIME/.test(l.text) ? "full_time" : /half-time/.test(l.text) ? "half_time" : "whistle") : l.kind === "card" ? "red" : l.kind === "analysis" ? "flow" : l.kind;
    if (l.kind === "whistle" && kind === "whistle") return;
    if (l.kind === "card" && l.tone !== "red") return;
    // Merge simultaneous same-frame headline notes (e.g. PENALTY & RED CARD) into one prompt.
    const sameFrameExtras = fresh
      .filter((x) => x !== l && x.frame === l.frame && (x.kind === "penalty" || (x.kind === "card" && x.tone === "red")))
      .map((x) => x.text);
    const momentText = sameFrameExtras.length > 0 ? `${l.text} ${sameFrameExtras.join(" ")}` : l.text;
    const recent = commentary.filter((x) => x.frame < l.frame && x.frame > l.frame - fps * 40).slice(-4).map((x) => x.text);
    colourBusy.current = true;
    api
      .matchColour({ kind, minute: l.minute, text: momentText, recent, at_frame: Math.floor(l.frame) })
      .then((r) => {
        const base = Math.max(frameRef.current, l.frame) + fps * 1.5;
        setColourLines((c) => [...c, ...r.lines.map((x, i) => ({ frame: base + i * fps * 2, minute: l.minute, text: x.text, tone: "colour" as const, kind: "colour" as const, speaker: x.speaker ?? undefined }))]);
      })
      .catch(() => undefined)
      .finally(() => (colourBusy.current = false));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [frame, commentary, intensity, replay]);

  // Speech bubbles from the pitch fade after a few seconds.
  useEffect(() => {
    if (!speech.length) return;
    const t = window.setInterval(() => setSpeech((s) => s.filter((x) => x.until > performance.now())), 1000);
    return () => window.clearInterval(t);
  }, [speech.length]);
  const onSpeech = useCallback(
    (speaker: string, text: string) => {
      const p = [...known.values()].find((k) => k.player.name === speaker);
      if (!p) return;
      const clean = text.replace(/\[[^\]]*\]\s*/g, "").trim();
      setSpeech((s) => [...s.filter((x) => x.id !== p.player.id), { id: p.player.id, text: clean.length > 60 ? `${clean.slice(0, 57)}…` : clean, until: performance.now() + 6000 }]);
    },
    [known],
  );

  // Other scores, as of the minute on screen.
  // Matches kick off at different times: each one is shown as of the same
  // moment on the clock (a 15-minute half-time break in both).
  const clockNow = minuteNow + (minuteNow > 45 ? 15 : 0);
  const ticker = start.others.map((o) => {
    const elapsed = clockNow + (o.offset ?? 0);
    const m = elapsed <= 45 ? elapsed : elapsed <= 60 ? 45 : elapsed - 15;
    const last = o.goals.reduce((x, [g]) => Math.max(x, g), 90);
    const state = elapsed < 0 ? "pre" : elapsed > 45 && elapsed <= 60 ? "ht" : m > last + 4 ? "ft" : "on";
    const at = state === "ft" ? 999 : m;
    const goals = o.goals.filter(([g]) => g <= at);
    const h = goals.filter(([, t]) => t === 0).length;
    const a = goals.filter(([, t]) => t === 1).length;
    const fresh = state === "on" && o.goals.some(([g]) => g <= m && g > m - 3);
    const label = state === "pre" ? (o.kickoff ? `KO ${o.kickoff}` : "") : state === "ht" ? "HT" : state === "ft" ? "FT" : `${Math.max(1, m)}'`;
    return { o, h, a, fresh, state, label };
  });
  const liveResults: LiveResult[] = [
    { home: home.club_id, away: away.club_id, hg: score[0], ag: score[1] },
    ...ticker.filter((t) => t.o.competition_id === start.competition_id && t.state !== "pre").map((t) => ({ home: t.o.home_id, away: t.o.away_id, hg: t.h, ag: t.a })),
  ];

  // Who scored, assisted and was booked, by team.
  const facts = (t: number) =>
    shownEvents.filter((e) => e.team === t && (e.kind.type === "goal" || e.kind.type === "yellow" || e.kind.type === "red" || e.kind.type === "substitution"));


  const replayButton = (e: MatchEvent) =>
    (e.kind.type === "goal" || e.kind.type === "red") && e.frame > 0 && !replay ? (
      <button
        className="link small"
        data-tip="Watch it again"
        onClick={() => setReplay({ from: Math.max(0, e.frame - fps * 9), to: Math.min(stream.frames.length / fl - 1, e.frame + fps * 1.5), label: "Replay" })}
      >
        ▶
      </button>
    ) : null;

  const scorers = (t: number) =>
    shownEvents
      .filter((e) => e.kind.type === "goal" && e.team === t)
      .map((e) => (e.kind.type === "goal" ? `${short(e.kind.scorer)} ${eventMinute(e)}${e.kind.penalty ? " (p)" : ""}${e.kind.own_goal ? " (og)" : ""}` : ""));

  const teamTable = (t: number, o: WinOpts) => {
    const players = shown.players.filter((p) => p.team === t && p.on_pitch);
    return (
      <>
        <h3>{t === side ? "Your team" : teamName(t)}</h3>
        <table className="ratings">
          <tbody>
            {players.map((p) => {
              const role = catalogue?.roles.find((r) => r.role === p.role);
              return (
                <tr key={p.id}>
                  <td>
                    <span className={`pos pos-${p.position}`}>{p.position}</span>
                  </td>
                  <td className="num muted">{p.number}</td>
                  <td>
                    {pn(p.id, short(p.id))}
                    {p.yellow > 0 && <span className="card-y" />}
                    {p.injured && (
                      <span className="negative" data-tip="Injured">
                        {" "}
                        +
                      </span>
                    )}
                    {p.states && <LiveStateIcons kinds={p.states} lookup={pdsCat} />}
                  </td>
                  {o.role !== false && (
                    <td className="muted small" data-tip={role ? `${role.name} with the ball, ${catalogue?.roles.find((r) => r.role === p.oop_role)?.name ?? role.name} without` : undefined}>
                      {role ? roleShort(role.name) : ""}
                    </td>
                  )}
                  {o.energy !== false && (
                    <td data-tip={energyTip(p)}>
                      <EnergyMeter p={p} />
                    </td>
                  )}
                  {o.rating !== false && <td className="num strong">{preMatch ? "–" : p.rating.toFixed(1)}</td>}
                </tr>
              );
            })}
          </tbody>
        </table>
      </>
    );
  };
  const scoresPanel = (opts: WinOpts) => {
    const list = opts.mine ? ticker.filter((t) => t.o.competition_id === start.competition_id) : ticker;
    return (
      <>
        <h3>Scores elsewhere</h3>
        {list.length === 0 && <p className="muted small">No other matches {opts.mine ? "in your competition " : ""}today.</p>}
        <div className="ticker">
          {list.map(({ o, h, a, fresh, state, label }, i) => (
            <div key={o.fixture_id}>
              {(i === 0 || list[i - 1].o.competition_id !== o.competition_id) && (
                <div className="comp">
                  <CompetitionLink id={o.competition_id} name={o.competition} />
                </div>
              )}
              <div className={`tick ${fresh ? "flash" : ""}`} data-tip={o.kickoff ? `Kick-off ${o.kickoff}` : undefined}>
                <span className="h">{o.home}</span>
                <span className="s">{state === "pre" ? "v" : `${h}–${a}`}</span>
                <span>{o.away}</span>
                {label && <small className="muted tick-ko">{label}</small>}
              </div>
            </div>
          ))}
        </div>
      </>
    );
  };
  const venuePanel = (
    <>
      <p className="muted small live-venue">
        {start.stadium} · <CompetitionLink id={start.competition_id} name={start.competition} />
        {start.attendance ? ` · Crowd ${start.attendance.toLocaleString()}${start.away_attendance ? ` (${start.away_attendance.toLocaleString()} away)` : ""}` : ""}
        {!start.conditions && <> · weather: {start.weather}</>}
      </p>
      {start.atmosphere_note && (
        <div className={`atmosphere-badge atmo-${start.atmosphere ?? "normal"}`}>
          🔥 {start.atmosphere_note}
        </div>
      )}
      {start.conditions && <ConditionsStrip c={start.conditions} compact advice={false} />}
    </>
  );
  // Who has been on top lately: the change in the numbers over the last few minutes + 5-min xG momentum graph.
  const momentumPanel = (o: WinOpts) => {
    const span = o.span ?? 10;
    const nowMin = shown.minute + shown.stoppage;
    let then = snaps.current[0];
    for (const x of snaps.current) if (x.frame <= frame + 0.5 && x.minute + x.stoppage <= nowMin - span) then = x;
    const d = (f: (t: TeamStats) => number, t: number) => Math.max(0, f(shown.stats[t]) - f(then.stats[t]));
    const passes = [d((t) => t.passes, 0), d((t) => t.passes, 1)];
    const share = passes[0] + passes[1] > 0 ? passes.map((p) => (100 * p) / (passes[0] + passes[1])) : [50, 50];
    const rows: [string, number, number, string, string][] = [
      ["Share of passes", share[0], share[1], `${Math.round(share[0])}%`, `${Math.round(share[1])}%`],
      ["Shots", d((t) => t.shots, 0), d((t) => t.shots, 1), String(d((t) => t.shots, 0)), String(d((t) => t.shots, 1))],
      ["On target", d((t) => t.on_target, 0), d((t) => t.on_target, 1), String(d((t) => t.on_target, 0)), String(d((t) => t.on_target, 1))],
      ["xG", d((t) => t.xg, 0), d((t) => t.xg, 1), d((t) => t.xg, 0).toFixed(2), d((t) => t.xg, 1).toFixed(2)],
      ["Corners", d((t) => t.corners, 0), d((t) => t.corners, 1), String(d((t) => t.corners, 0)), String(d((t) => t.corners, 1))],
    ];
    const edge = share[0] - 50 + 8 * (d((t) => t.xg, 0) - d((t) => t.xg, 1)) * 10;
    const top = Math.abs(edge) < 6 ? "Nobody is on top" : `${edge > 0 ? home.short_name : away.short_name} on top`;

    // Build 5-minute xG momentum bars from recorded snapshots up to current frame.
    const maxMin = Math.max(90, Math.ceil(nowMin / 5) * 5);
    const buckets = Math.ceil(maxMin / 5);
    const homeBars = new Array<number>(buckets).fill(0);
    const awayBars = new Array<number>(buckets).fill(0);
    let prevH = 0;
    let prevA = 0;
    for (const s of snaps.current) {
      if (s.frame > frame + 0.5) break;
      const b = Math.min(buckets - 1, Math.max(0, Math.floor((s.minute + s.stoppage) / 5)));
      const dh = Math.max(0, s.stats[0].xg - prevH);
      const da = Math.max(0, s.stats[1].xg - prevA);
      homeBars[b] += dh;
      awayBars[b] += da;
      prevH = Math.max(prevH, s.stats[0].xg);
      prevA = Math.max(prevA, s.stats[1].xg);
    }
    const maxVal = Math.max(0.35, ...homeBars, ...awayBars);
    const awayColor = resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary).primary;
    const goalsSoFar = shownEvents.filter((e) => e.kind.type === "goal");

    return (
      <div className="momentum">
        <p className="small">
          <strong>{top}</strong> <span className="muted">· last {Math.min(span, nowMin)} min</span>
        </p>
        <div className="xg-momentum-wrap" title="5-minute xG momentum (bars above = home, below = away, gold dots = goals)">
          <div className="row spread muted" style={{ fontSize: 10 }}>
            <span>{home.short_name} xG ({shown.stats[0].xg.toFixed(2)})</span>
            <span>HT · {Math.max(1, nowMin)}'</span>
            <span>{away.short_name} xG ({shown.stats[1].xg.toFixed(2)})</span>
          </div>
          <svg className="xg-momentum-svg" viewBox="0 0 240 68" preserveAspectRatio="none">
            <line x1="0" y1="34" x2="240" y2="34" stroke="rgba(255,255,255,0.22)" strokeWidth="1" />
            <line x1={(45 / maxMin) * 240} y1="2" x2={(45 / maxMin) * 240} y2="66" stroke="rgba(255,255,255,0.16)" strokeDasharray="2 2" strokeWidth="1" />
            {homeBars.map((hv, i) => {
              const av = awayBars[i];
              const bw = 240 / buckets;
              const x = i * bw + 1;
              const w = Math.max(2, bw - 2);
              const hh = (hv / maxVal) * 29;
              const ah = (av / maxVal) * 29;
              return (
                <g key={i}>
                  {hh > 0.5 && <rect x={x} y={34 - hh} width={w} height={hh} fill={home.kit_primary} rx="1" />}
                  {ah > 0.5 && <rect x={x} y={34} width={w} height={ah} fill={awayColor} rx="1" />}
                </g>
              );
            })}
            {goalsSoFar.map((g, i) => {
              const gx = Math.min(236, Math.max(4, ((g.minute + (g.stoppage ?? 0)) / maxMin) * 240));
              const gy = g.team === 0 ? 7 : 61;
              return <circle key={i} cx={gx} cy={gy} r="3.2" fill="#fbbf24" stroke="#111" strokeWidth="0.9" />;
            })}
          </svg>
        </div>
        <div className="stat-bars">
          {rows.map(([label, x, y, tx, ty]) => {
            const total = x + y || 1;
            return (
              <div className="stat-bar" key={label}>
                <span className="lbl">{label}</span>
                <span>{tx}</span>
                <span className="twin">
                  <span style={{ width: `${(100 * x) / total}%` }} />
                  <span style={{ width: `${(100 * y) / total}%` }} />
                </span>
                <span className="r">{ty}</span>
              </div>
            );
          })}
        </div>
      </div>
    );
  };

  const winBody = (id: WinId, o: WinOpts): ReactNode => {
    switch (id) {
      case "commentary":
        return (
              <>
                <div className="feed-mode seg small">
                  <button className={feedMode === "all" ? "on" : ""} onClick={() => setFeedMode("all")} data-tip="Every line: the play-by-play, set pieces and analysis">
                    Everything
                  </button>
                  <button className={feedMode === "key" ? "on" : ""} onClick={() => setFeedMode("key")} data-tip="Only the moments you ticked under Key moments, plus goals and whistles">
                    Key moments
                  </button>
                </div>
                <div className="feed commentary">
                  <ul>
                    {preMatch && (
                      <li className="c-info">
                        <span className="muted minute">PRE</span>
                        <span>Teams are in the dressing room at {start.stadium}. Give your team talk, then head out for kick-off.</span>
                      </li>
                    )}
                    {[...feedLines]
                      .reverse()
                      .slice(0, 300)
                      .map((l, i) => (
                        <li key={`${l.frame}-${i}`} className={`c-${l.tone}`}>
                          <span className="muted minute">{l.minute}</span>
                          <span>
                            {l.speaker && <strong className="c-speaker">🎙 {l.speaker}: </strong>}
                            {l.speaker ? <Spoken text={l.text} /> : l.text}
                            {l.offside && !replay && stream.frames.length / fl > l.frame + fps && (
                              <button
                                className="link small"
                                data-tip="Watch it again, with the offside line"
                                onClick={() => {
                                  const o = l.offside!;
                                  setReplay({ from: Math.max(0, o.pass - fps * 4), to: Math.min(stream.frames.length / fl - 1, l.frame + fps), label: `Replay: ${name(o.player)} offside`, offside: o });
                                }}
                              >
                                {" "}▶
                              </button>
                            )}
                          </span>
                        </li>
                      ))}
                  </ul>
                </div>
              </>
            );
      case "events":
        return (
              <div className="feed">
                <ul>
                  {[...shownEvents]
                    .reverse()
                    .filter((e) => e.kind.type !== "kickoff")
                    .map((e, i) => (
                      <li key={i} className={e.kind.type === "goal" ? "goal" : ""}>
                        <span className="muted minute">{e.kind.type === "penalties" ? "" : eventMinute(e)}</span>
                        <span>
                          {describe(e)} {replayButton(e)}
                        </span>
                      </li>
                    ))}
                </ul>
              </div>
            );
      case "stats":
        return (
              <>
                <StatBars stats={shown.stats} home={home.short_name} away={away.short_name} rows={o.rows} />
                {(touch?.sent_off != null || touch?.yellow) && (
                  <p className="small" style={{ margin: "6px 0 4px" }}>
                    <span className={touch.sent_off != null ? "card-r" : "card-y"} aria-hidden />{" "}
                    <strong>Touchline:</strong>{" "}
                    {touch.sent_off != null
                      ? `You were sent to the stands (${touch.sent_off}').`
                      : "You have been booked on the touchline."}
                  </p>
                )}
                {o.facts !== false && <h3>Match facts</h3>}
                {o.facts !== false && <div className="facts">
                  {[0, 1].map((t) => (
                    <ul key={t}>
                      {facts(t).length === 0 && <li className="muted small">Nothing yet</li>}
                      {facts(t).map((e, i) => {
                        const k = e.kind;
                        return (
                          <li key={i}>
                            <span className="muted minute">{eventMinute(e)}</span>{" "}
                            {k.type === "goal" && (
                              <>
                                ⚽ {pn(k.scorer, short(k.scorer))}
                                {k.penalty ? " (p)" : ""}
                                {k.own_goal ? " (og)" : ""}
                                {k.assist !== null && (
                                  <span className="muted small">
                                    {" "}
                                    assist {pn(k.assist, short(k.assist))}
                                  </span>
                                )}
                              </>
                            )}
                            {k.type === "yellow" && (
                              <>
                                <span className="card-y" /> {pn(k.player, short(k.player))}
                              </>
                            )}
                            {k.type === "red" && (
                              <>
                                <span className="card-r" /> {pn(k.player, short(k.player))}
                              </>
                            )}
                            {k.type === "substitution" && (
                              <span className="muted">
                                ⇄ {short(k.on)} for {short(k.off)}
                              </span>
                            )}
                          </li>
                        );
                      })}
                    </ul>
                  ))}
                </div>}
              </>
            );
      case "ratings": {
        const subMapOn = new Map<Id, string>();
        const subMapOff = new Map<Id, string>();
        for (const ev of shownEvents) {
          if (ev.kind.type === "substitution") {
            subMapOn.set(ev.kind.on, eventMinute(ev));
            subMapOff.set(ev.kind.off, eventMinute(ev));
          }
        }
        return (o.side === "mine" ? [side] : o.side === "theirs" ? [1 - side] : [0, 1]).map((t) => (
                <div key={t}>
                  <h3 className="row tight spread">
                    {teamName(t)}
                    <button className="link small" onClick={() => setHeat({ team: t, player: null })} data-tip="Where the side has been so far">
                      Heat map
                    </button>
                  </h3>
                  <table className="ratings">
                    <tbody>
                      {shown.players
                        .filter((p) => p.team === t && (p.minutes > 0 || subMapOn.has(p.id) || subMapOff.has(p.id)))
                        .sort((a, b) => Number(b.on_pitch) - Number(a.on_pitch))
                        .map((p) => {
                          const onMin = subMapOn.get(p.id);
                          const offMin = subMapOff.get(p.id);
                          return (
                          <tr key={`${p.id}-${p.on_pitch}`} className={p.on_pitch ? "" : "muted"}>
                            <td>
                              <span className={`pos pos-${p.position}`}>{p.position}</span>
                            </td>
                            <td className="num muted">{p.number}</td>
                            <td>
                              {pn(p.id, short(p.id))}
                              {onMin && <span className="sub-badge sub-on" title={`Came on at ${onMin}`}>▲ {onMin}</span>}
                              {offMin && <span className="sub-badge sub-off" title={`Subbed off at ${offMin}`}>▼ {offMin}</span>}
                              {p.goals > 0 && " ⚽".repeat(p.goals)}
                              {p.yellow > 0 && <span className="card-y" />}
                              {p.red && <span className="card-r" />}
                              {p.injured && <span className="negative"> +</span>}
                              {p.states && <LiveStateIcons kinds={p.states} lookup={pdsCat} />}
                            </td>
                            <td data-tip={energyTip(p)}>
                              <EnergyMeter p={p} />
                            </td>
                            <td className="num strong">{preMatch ? "–" : p.rating.toFixed(1)}</td>
                            <td>
                              <button className="link small" onClick={() => setHeat({ team: p.team, player: p.id })} data-tip="Where this player has been">
                                Map
                              </button>
                              {start.controls && !ended && p.team === side && p.on_pitch && (
                                <button
                                  className={`link small ${(latest.orders ?? []).some((o) => o.player === p.id) ? "strong" : ""}`}
                                  onClick={() => setOrdering(p.id)}
                                  data-tip={`Give ${short(p.id)} an order: man-mark someone, shoot on sight, hold his position…`}
                                >
                                  Order
                                </button>
                              )}
                            </td>
                          </tr>
                          );
                        })}
                    </tbody>
                  </table>
                </div>
              ));
      }
      case "table":
        return baseTable ? <LiveTableView base={baseTable} results={liveResults} highlight={mine.club_id} around={o.around ? 3 : undefined} /> : null;
      case "team":
        return teamTable(side, o);
      case "opposition":
        return teamTable(1 - side, o);
      case "scores":
        return scoresPanel(o);
      case "momentum":
        return momentumPanel(o);
      case "touchline":
        return <TouchRecord view={touch} />;
      case "venue":
        return venuePanel;
    }
  };
  // Which windows show where; a window with nothing to show in this match is left out.
  const unavailable: Partial<Record<WinId, string>> = {
    ...(!(start.league && baseTable) ? { table: "no league table in this competition" } : {}),
    ...(!start.controls ? { touchline: "only when you manage the side" } : {}),
  };
  const usable = windows.filter((w) => !unavailable[w.id]);
  const leftWins = usable.filter((w) => w.place === "left");
  const rightWins = usable.filter((w) => w.place === "right");
  const tabWins = narrow ? [...leftWins, ...rightWins] : leftWins;
  const activeTab = tabWins.find((w) => w.id === leftTab) ?? tabWins[0];
  const GROW: WinId[] = ["commentary", "events", "scores", "ratings", "touchline"];
  const preMatchCinema = isPreMatchCinema(preStage, ended);
  const showLiveChrome = shouldShowLiveChrome(preStage, ended);
  const showTicker = shouldShowCommentaryTicker(preStage, ended);
  const showLeft = showLiveChrome && !expanded && !hideLeft && tabWins.length > 0;
  const showRight = showLiveChrome && !expanded && !hideRight && !narrow && rightWins.length > 0;
  const showBottom = showLiveChrome && !expanded && !hideBottom;
  const toggleExpand = () => {
    setExpanded((e) => !e);
  };
  const audioMuted = crowdMuted || crowdVol === 0;
  const toggleAudioMute = () => setCrowdMuted((m) => !m);

  return (
    <div
      className={`live ${preMatchCinema ? "prematch-cinema" : ""} ${kickoffRevealed && showLiveChrome ? "kickoff-reveal" : ""} ${!showLeft ? "no-left" : ""} ${!showRight ? "no-right" : ""} ${expanded ? "expanded" : ""} ${!showBottom ? "no-bottom" : ""}`}
      data-match-stage={preStage}
    >
      {showLiveChrome && (
      <header className="live-top">
        <div className="live-top-left" aria-label="Match layout controls">
          <button
            type="button"
            className={`secondary small layout-btn ${expanded ? "active" : ""}`}
            onClick={toggleExpand}
            data-tip={expanded ? "Exit expanded pitch view" : "Expand match pitch (hides sidebars & bottom bar)"}
            aria-pressed={expanded}
          >
            {expanded ? "⤢ Restore" : "⛶ Expand"}
          </button>
          {tabWins.length > 0 && (
            <button
              type="button"
              className={`secondary small layout-btn ${showLeft ? "active" : ""}`}
              onClick={() => {
                if (expanded) {
                  setExpanded(false);
                  setHideLeft(false);
                } else {
                  setHideLeft((v) => !v);
                }
              }}
              data-tip={showLeft ? "Hide left sidebar" : "Show left sidebar"}
              aria-pressed={showLeft}
            >
              ◧
            </button>
          )}
          {!narrow && rightWins.length > 0 && (
            <button
              type="button"
              className={`secondary small layout-btn ${showRight ? "active" : ""}`}
              onClick={() => {
                if (expanded) {
                  setExpanded(false);
                  setHideRight(false);
                } else {
                  setHideRight((v) => !v);
                }
              }}
              data-tip={showRight ? "Hide right sidebar" : "Show right sidebar"}
              aria-pressed={showRight}
            >
              ◨
            </button>
          )}
          <button
            type="button"
            className={`secondary small layout-btn ${showBottom ? "active" : ""}`}
            onClick={() => {
              if (expanded) {
                setExpanded(false);
                setHideBottom(false);
              } else {
                setHideBottom((v) => !v);
              }
            }}
            data-tip={showBottom ? "Hide bottom bar" : "Show bottom bar"}
            aria-pressed={showBottom}
          >
            ⬓
          </button>
        </div>
        <div className="team home">
          <span className="kit-dot" style={{ background: home.kit_primary, borderColor: home.kit_secondary }} />
          {home.name}
          <div className="scorers">{scorers(0).join(", ")}</div>
        </div>
        <div className="score-box">
          <span className={`score-big ${scoreBump ? "bump" : ""} ${ftBump ? "ft-bump" : ""}`}>
            {score[0]} – {score[1]}
          </span>
          <span className="clock">
            {ended
              ? "Full time"
              : preStage === "team_news"
                ? "Team news"
                : preStage === "dressing_room"
                  ? "Dressing room"
                  : preStage === "broadcast_lineups"
                    ? "Pre-match"
                    : preStage === "walkout"
                      ? "Walkout"
                      : atBreak
                        ? "Break"
                        : clock(periods, fps, frame)}
            {pens && pens.kind.type === "penalties" && ` · ${pens.kind.home}–${pens.kind.away} pens`}
          </span>
          <span className="score-xg" data-tip="Live Expected Goals (xG)">
            xG {liveXg[0].toFixed(2)} – {liveXg[1].toFixed(2)}
          </span>
        </div>
        <div className="team">
          {away.name}
          {(() => {
            const awayKit = resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary);
            return <span className="kit-dot" style={{ background: awayKit.primary, borderColor: awayKit.secondary }} />;
          })()}
          <div className="scorers">{scorers(1).join(", ")}</div>
        </div>
        <div className="live-top-actions">
          <div className="crowd-vol" data-tip="Crowd audio volume & mute">
            <button
              type="button"
              className="secondary small"
              onClick={() => setCrowdMuted((m) => !m)}
              aria-label={crowdMuted ? "Unmute crowd" : "Mute crowd"}
            >
              {crowdMuted || crowdVol === 0 ? "🔇" : crowdVol < 0.4 ? "🔉" : "🔊"}
            </button>
            <input
              type="range"
              min={0}
              max={100}
              value={crowdMuted ? 0 : Math.round(crowdVol * 100)}
              onChange={(e) => {
                const v = Number(e.target.value) / 100;
                setCrowdVol(v);
                if (v > 0 && crowdMuted) setCrowdMuted(false);
              }}
              aria-label="Crowd volume"
            />
          </div>
          <TouchStatus view={touch} />
          <button className="secondary small" onClick={() => setWinOpen(true)} data-tip="Choose the windows around the pitch: add, remove, move and set them up">
            ▦ Windows
          </button>
          {ended ? (
            <>
              <button className="secondary" onClick={() => setFullTime(true)}>
                Full-time report
              </button>
              <button onClick={finish} disabled={finishing}>
                {finishing ? "Saving…" : "Continue"}
              </button>
            </>
          ) : (
            <button className="secondary" onClick={finish} disabled={finishing} data-tip="Play the rest of the match instantly with no further changes.">
              {finishing ? "Finishing…" : "Instant result"}
            </button>
          )}
        </div>
      </header>
      )}

      <div className="live-body">
        {showLeft && (
          <div className="live-col">
            <div className="live-panel">
              {tabWins.length > 1 ? (
                <Tabs small value={activeTab.id} onChange={(k) => setLeftTab(k)} tabs={tabWins.map((w) => [w.id, info(w.id).short, undefined, info(w.id).tip] as [WinId, string, undefined, string])} />
              ) : (
                <h3>{info(activeTab.id).label}</h3>
              )}
              {winBody(activeTab.id, activeTab.opts)}
            </div>
          </div>
        )}

        <div className="live-centre">
          {atBreak && !ended && (
            <div className="break-banner">
              <span>
                <strong>{shown.period >= 3 ? "Before extra time" : "Half time"}.</strong> {start.controls ? "Talk to the players or make changes, then carry on." : "The teams are in the dressing room."} The teams change ends.
              </span>
              <div className="row tight">
                {start.controls && (
                  <button className="secondary" onClick={() => setDialog({ tab: "talk", notice: null, preselectOff: null, resume: false })}>
                    Team talk
                  </button>
                )}
                <button
                  onClick={() => {
                    setAtBreak(false);
                    setBreakAt(null);
                    setPlaying(true);
                  }}
                >
                  Start {shown.period >= 3 ? "extra time" : "the second half"}
                </button>
              </div>
            </div>
          )}
          <div
            ref={wrap}
            className={`canvas-wrap ${betweenHighlights ? "is-between-highlights" : ""} ${activeHighlight && !replay ? "is-highlight-active" : ""}`}
            data-watch-mode={watchMode}
            data-highlight-state={betweenHighlights ? "between" : activeHighlight ? "highlight" : "full"}
          >
            {showPreMatchCard && !ended && (preStage === "team_news" || preStage === "dressing_room") ? (
              <PreMatchDressingRoom
                stage={preStage}
                start={start}
                snapshot={latest}
                details={preDetails}
                pds={prePds}
                homeFormation={latest.formation[0]}
                awayFormation={latest.formation[1]}
                name={name}
                talks={talks}
                onTalk={setTalks}
                onSnapshot={(snap) => {
                  snaps.current.push({ ...snap, frame: Math.max(snap.frame, frameRef.current) });
                  setLatest(snap);
                }}
                onSelectStage={setPreStage}
                onOpenTactics={() => setDialog({ tab: "tactics", notice: null, preselectOff: null, resume: false })}
                onProceedToPreview={enterBroadcastPreview}
                onSkipToKickOff={kickOffNow}
                crowdMuted={audioMuted}
                onToggleCrowdMute={toggleAudioMute}
                talkScene={talkScene}
              />
            ) : (
              <>
                <div ref={pitchBoxRef} className="live-pitch-box">
                  {layer}
                  {!inPreMatchBroadcast && frameCount < 1 ? (
                    <p className="muted">Kicking off…</p>
                  ) : (
                    <canvas
                      ref={canvas}
                      aria-label="Match view"
                      style={{ cursor: !inPreMatchBroadcast && start.controls && !ended && (activeStadium || cameraMode === "full" || betweenHighlights) ? "pointer" : undefined }}
                      onClick={(ev) => {
                        if (inPreMatchBroadcast || !start.controls || ended || (!activeStadium && cameraMode !== "full" && !betweenHighlights)) return;
                        const el = canvas.current;
                        if (!el) return;
                        const rect = el.getBoundingClientRect();
                        const x = ev.clientX - rect.left;
                        const y = ev.clientY - rect.top;
                        let best: Id | null = null;
                        let bestD2 = Infinity;
                        for (const h of pitchHitsRef.current) {
                          const d2 = (h.x - x) ** 2 + (h.y - y) ** 2;
                          if (d2 <= h.r * h.r && d2 < bestD2) {
                            bestD2 = d2;
                            best = h.id;
                          }
                        }
                        if (best !== null) setOrdering(best);
                      }}
                    />
                  )}
                  {inPreMatchBroadcast && !ended && (preStage === "broadcast_lineups" || preStage === "walkout") && (
                    <PreMatchBroadcastOverlay
                      stage={preStage}
                      start={start}
                      details={preDetails}
                      elapsedSec={preElapsed}
                      onStartWalkout={startWalkout}
                      onSkipToKickOff={kickOffNow}
                      crowdMuted={audioMuted}
                      onToggleCrowdMute={toggleAudioMute}
                    />
                  )}
                  {activeHighlight && !replay && !ended && (
                    <div className={`highlight-badge ${activeStadium ? "is-3d" : ""}`} role="status" data-testid="highlight-badge">
                      <span className="hl-dot" aria-hidden="true" />
                      <strong>HIGHLIGHT</strong>
                      <span className="hl-clock">{clock(periods, fps, frame)}</span>
                      <span className="hl-rate">1×</span>
                      <button type="button" className="secondary small hl-skip-btn" onClick={skipActiveHighlight}>
                        Skip
                      </button>
                    </div>
                  )}
                  {cutNotice && !replay && !flash && (
                    <div key={cutNotice.key} className={`hardcut-pill ${activeStadium ? "is-3d" : ""}`} role="status" data-testid="hardcut-pill">
                      {cutNotice.text}
                    </div>
                  )}
                  {banner && (
                    <div key={banner.key} className={`shout-banner side-${banner.team}`} role="status">
                      <span aria-hidden="true">📣</span> {banner.text}
                    </div>
                  )}
                  {varBanner && (
                    <div key={varBanner.key} className={`var-banner var-${varBanner.tone}`} role="status">
                      <span className="var-tag">VAR</span> {varBanner.text}
                    </div>
                  )}
                  {eventPill && !varBanner && !flash && (
                    <div key={eventPill.key} className={`pitch-event-pill pill-${eventPill.tone}`} role="status">
                      <span className="pitch-event-pill-tag">{eventPill.tag}</span>
                      <span className="pitch-event-pill-detail">{eventPill.detail}</span>
                    </div>
                  )}
                  {replay && (
                    <div className="replay-badge">
                      <span>REPLAY</span> {replay.label}
                      <button className="secondary small" onClick={() => setReplay(null)}>
                        Skip
                      </button>
                    </div>
                  )}
                  {flash?.tone === "goal" && <div key={`glow-${flash.key}`} className="goal-glow" aria-hidden />}
                  {flash && (
                    <div key={flash.key} className={`moment moment-${flash.tone}`}>
                      <strong>{flash.title}</strong>
                      <span>{flash.sub}</span>
                    </div>
                  )}
                  {showTicker && tickerPos !== "below" && tickerPos !== "hidden" && !betweenHighlights && (
                    <div className={`ticker-overlay pos-${tickerPos}`} aria-live="polite">
                      {lastLine ? (
                        <>
                          <span className="muted minute">{lastLine.minute}</span> {lastLine.speaker && <strong>🎙 {lastLine.speaker}: </strong>}
                          {lastLine.speaker ? <Spoken text={lastLine.text} /> : lastLine.text}
                        </>
                      ) : (
                        <span className="muted">Waiting for kick-off.</span>
                      )}
                    </div>
                  )}
                </div>
                {betweenHighlights && (
                  <BetweenHighlightsPanel
                    watchMode={watchMode}
                    betweenSpeed={betweenSpeed}
                    onBetweenSpeed={setBetweenSpeed}
                    clockText={clock(periods, fps, frame)}
                    homeName={home.short_name}
                    awayName={away.short_name}
                    homeColor={home.kit_primary}
                    awayColor={resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary).primary}
                    score={[score[0], score[1]]}
                    stats={shown.stats}
                    snapshot={shown}
                    lines={shownLines}
                    side={side}
                    playerName={short}
                  />
                )}
              </>
            )}
          </div>
          {showTicker && tickerPos === "below" && !betweenHighlights && (
            <div className={`ticker-line ${expanded ? "expanded-ticker" : ""}`} aria-live="polite">
              {expanded ? (
                shownLines.length > 0 ? (
                  <div className="ticker-stack">
                    {shownLines.slice(-2).map((ln, idx) => (
                      <div key={`${ln.frame}-${idx}`} className={idx === 0 && shownLines.length > 1 ? "ticker-prev muted" : "ticker-curr"}>
                        <span className="muted minute">{ln.minute}</span>{" "}
                        {ln.speaker && <strong>🎙 {ln.speaker}: </strong>}
                        {ln.speaker ? <Spoken text={ln.text} /> : ln.text}
                      </div>
                    ))}
                  </div>
                ) : (
                  <span className="muted">Waiting for kick-off.</span>
                )
              ) : lastLine ? (
                <>
                  <span className="muted minute">{lastLine.minute}</span> {lastLine.speaker && <strong>🎙 {lastLine.speaker}: </strong>}
                  {lastLine.speaker ? <Spoken text={lastLine.text} /> : lastLine.text}
                </>
              ) : (
                <span className="muted">
                  {preStage === "team_news"
                    ? "Official team sheets are in ahead of kick-off."
                    : preStage === "dressing_room"
                      ? "Teams are in the dressing room ahead of kick-off."
                      : "Waiting for kick-off."}
                </span>
              )}
            </div>
          )}
          {showLiveChrome && (() => {
            const subEvents = shownEvents.filter((e) => e.kind.type === "substitution");
            if (subEvents.length === 0) return null;
            const byTeam = [0, 1].map((t) => subEvents.filter((e) => e.team === t));
            return (
              <div className="live-subs-strip" aria-label="Substitutions made">
                {[0, 1].map((t) =>
                  byTeam[t].length === 0 ? null : (
                    <div key={t} className="live-subs-team">
                      <span className="live-subs-label">{teamName(t)}:</span>
                      {byTeam[t].map((e, i) =>
                        e.kind.type === "substitution" ? (
                          <span key={`${e.frame}-${i}`} className="live-sub-chip">
                            <span className="muted">{eventMinute(e)}</span>{" "}
                            <span className="sub-on">▲ {short(e.kind.on)}</span>{" "}
                            <span className="sub-off">▼ {short(e.kind.off)}</span>
                          </span>
                        ) : null,
                      )}
                    </div>
                  ),
                )}
              </div>
            );
          })()}
          {(showBottom || expanded) && !preMatch && frameCount > 1 && (
            <Timeline
              frame={frame}
              total={computeTimelineExtent(liveEdge, frameCount)}
              events={events.filter((e) => e.frame <= liveEdge + 0.01)}
              strip={strip.slice(0, Math.max(1, Math.ceil((liveEdge + 1) / Math.max(1, Math.round(fps * STRIP_SECONDS)))))}
              home={home.name}
              away={away.name}
              minuteAt={(f) => clock(periods, fps, f)}
              onSeek={seek}
            />
          )}
          {showBottom && (() => {
            const keyReplays = shownEvents.filter((e) => (e.kind.type === "goal" || e.kind.type === "red") && e.frame > 0);
            if (keyReplays.length === 0) return null;
            return (
              <div className="replay-chips">
                <span className="muted small">Instant replays:</span>
                {keyReplays.map((e, i) => {
                  const k = e.kind;
                  const lbl =
                    k.type === "goal"
                      ? `⚽ ${eventMinute(e)} ${short(k.scorer)}`
                      : k.type === "red"
                        ? `🟥 ${eventMinute(e)} ${short(k.player)}`
                        : eventMinute(e);
                  return (
                    <button
                      key={`${e.frame}-${i}`}
                      type="button"
                      className="chip small"
                      disabled={!!replay}
                      onClick={() =>
                        setReplay({
                          from: Math.max(0, e.frame - fps * 8),
                          to: Math.min(Math.max(1, stream.frames.length / fl - 1), e.frame + fps * 1.5),
                          label: k.type === "goal" ? `Replay: ${name(k.scorer)} (${eventMinute(e)})` : `Replay: Red card (${eventMinute(e)})`,
                        })
                      }
                    >
                      ↺ {lbl}
                    </button>
                  );
                })}
              </div>
            );
          })()}
          {showLiveChrome && (
          <div className="controls">
            <button
              onClick={() => setPlaying((p) => !p)}
              disabled={ended || atBreak || !!replay || preMatch}
              data-tip={preMatch ? "Head out from the dressing room to kick off first." : "Pause to think; you can make changes while paused."}
            >
              {playing ? "Pause" : "Play"}
            </button>
            <button
              type="button"
              className={`secondary small live-jump-btn ${behindLive ? "is-behind" : "is-live"}`}
              disabled={preMatch || !behindLive}
              onClick={goLive}
              data-testid="go-live-btn"
              data-tip={behindLive ? `Jump back to live (${clock(periods, fps, liveEdge)})` : "You are watching live"}
            >
              <span className="live-dot" aria-hidden="true" />
              {behindLive ? `LIVE · ${clock(periods, fps, liveEdge)}` : "LIVE"}
            </button>
            <div className="watch-modes" role="group" aria-label="Highlight mode">
              {WATCH_MODES.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  className={`secondary small ${watchMode === m.id ? "active" : ""}`}
                  aria-pressed={watchMode === m.id}
                  data-tip={m.tip}
                  onClick={() => setWatchMode(m.id)}
                >
                  {m.shortLabel}
                </button>
              ))}
            </div>
            <div
              className="speeds"
              role="group"
              aria-label={isHighlightMode ? "Between-highlights 2D speed" : "Match speed"}
              data-tip={isHighlightMode ? "2D speed between highlights (highlights play at 1×)" : "Match speed"}
            >
              {isHighlightMode
                ? BETWEEN_SPEEDS.map((s) => (
                    <button
                      key={s}
                      type="button"
                      className={`secondary small ${betweenSpeed === s ? "active" : ""}`}
                      aria-pressed={betweenSpeed === s}
                      onClick={() => setBetweenSpeed(s)}
                    >
                      {s}×
                    </button>
                  ))
                : FULL_MATCH_SPEEDS.map((s) => (
                    <button
                      key={s}
                      type="button"
                      className={`secondary small ${speed === s ? "active" : ""}`}
                      aria-pressed={speed === s}
                      onClick={() => setSpeed(s)}
                    >
                      {s}×
                    </button>
                  ))}
            </div>
            {selector}
            <div className="overlays-menu" ref={replaysMenuRef}>
              <button
                type="button"
                className={`secondary small overlays-trigger ${replaysOpen || replayTriggers.length > 0 ? "has-active" : ""}`}
                onClick={() => {
                  setOverlaysOpen(false);
                  setReplaysOpen((o) => !o);
                }}
                aria-expanded={replaysOpen}
                aria-haspopup="dialog"
                data-tip="Choose which match events trigger automatic instant replays, plus replay speed"
              >
                <span>Replays</span>
                <span className="overlays-badge">{replayTriggers.length}</span>
                <span className="overlays-caret" aria-hidden="true">
                  {replaysOpen ? "▴" : "▾"}
                </span>
              </button>
              {replaysOpen && (
                <div className="overlays-pop replays-pop" role="dialog" aria-label="Instant replay triggers">
                  <div className="overlays-pop-head">
                    <strong>Instant Replays</strong>
                    <div className="replays-speed-seg" role="group" aria-label="Replay speed">
                      {REPLAY_SPEEDS.map((s) => (
                        <button
                          key={s.value}
                          type="button"
                          className={`small ${replaySpeed === s.value ? "is-active" : ""}`}
                          aria-pressed={replaySpeed === s.value}
                          onClick={() => setReplaySpeed(s.value)}
                          title={`Play instant replays at ${s.label} speed`}
                        >
                          {s.label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="replays-presets" role="group" aria-label="Replay trigger presets">
                    {Object.entries(REPLAY_PRESETS).map(([key, preset]) => {
                      const active =
                        preset.triggers.length === replayTriggers.length &&
                        preset.triggers.every((t) => replayTriggers.includes(t));
                      return (
                        <button
                          key={key}
                          type="button"
                          className={`secondary small ${active ? "active" : ""}`}
                          onClick={() => setReplayTriggers([...preset.triggers])}
                        >
                          {preset.label}
                        </button>
                      );
                    })}
                  </div>
                  {REPLAY_GROUPS.map((grp) => (
                    <div key={grp.key} className="overlays-section">
                      <span className="overlays-sec-lbl">{grp.title}</span>
                      <div className="replays-checks-grid">
                        {REPLAY_TRIGGERS.filter((t) => t.group === grp.key).map((t) => {
                          const checked = replayTriggers.includes(t.kind);
                          return (
                            <label key={t.kind} className="check small" data-tip={t.tip}>
                              <input
                                type="checkbox"
                                checked={checked}
                                onChange={(e) =>
                                  setReplayTriggers((prev) =>
                                    e.target.checked
                                      ? prev.includes(t.kind)
                                        ? prev
                                        : [...prev, t.kind]
                                      : prev.filter((x) => x !== t.kind),
                                  )
                                }
                              />
                              {t.label}
                            </label>
                          );
                        })}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
            <div className="overlays-menu" ref={overlaysMenuRef}>
              <button
                type="button"
                className={`secondary small overlays-trigger ${overlaysOpen || activeOverlayCount > 0 ? "has-active" : ""}`}
                onClick={() => {
                  setReplaysOpen(false);
                  setOverlaysOpen((o) => !o);
                }}
                aria-expanded={overlaysOpen}
                aria-haspopup="dialog"
                data-tip="Camera angle, player scale, names, heat map, tactical block, offside line, ticker, trails and VAR"
              >
                <span>Camera &amp; Overlays</span>
                {activeOverlayCount > 0 && <span className="overlays-badge">{activeOverlayCount}</span>}
                <span className="overlays-caret" aria-hidden="true">
                  {overlaysOpen ? "▴" : "▾"}
                </span>
              </button>
              {overlaysOpen && (
                <div className="overlays-pop" role="dialog" aria-label="Camera and overlays">
                  <div className="overlays-pop-head">
                    <strong>Camera &amp; Overlays</strong>
                    <button
                      type="button"
                      className="link small"
                      onClick={() => {
                        setCameraMode("full");
                        setScaleView("broadcast");
                        setNameMode("auto");
                        setLiveHeat(null);
                        setBlockView("off");
                        setOffsideView("off");
                        setTickerPos("below");
                        setTrails(false);
                        setBlockLabels(false);
                        setReplayTriggers([...DEFAULT_REPLAY_TRIGGERS]);
                        setReplaySpeed(1);
                        setVarEnabled(true);
                      }}
                    >
                      Reset
                    </button>
                  </div>

                  <div className="overlays-section">
                    <span className="overlays-sec-lbl">Camera &amp; Broadcast</span>
                    <div className="overlays-grid">
                      <label className="overlays-field" data-tip="Switch between Full Pitch and Broadcast Zoom following the ball.">
                        <span>2D camera</span>
                        <select disabled={!!stadium} value={cameraMode} onChange={(e) => setCameraMode(e.target.value as "full" | "zoom")} aria-label="2D camera mode">
                          <option value="full">Full pitch</option>
                          <option value="zoom">Zoom follow</option>
                        </select>
                      </label>
                      <label className="overlays-field" data-tip="Broadcast makes players larger and easy to read; Realistic draws them closer to life size.">
                        <span>2D scale</span>
                        <select disabled={!!stadium} value={scaleView} onChange={(e) => setScaleView(e.target.value as "broadcast" | "realistic")} aria-label="Size of players and ball on the 2D pitch">
                          <option value="broadcast">Broadcast</option>
                          <option value="realistic">Realistic</option>
                        </select>
                      </label>
                      <label className="overlays-field" data-tip="Show player surnames on the pitch.">
                        <span>Names</span>
                        <select value={nameMode} onChange={(e) => setNameMode(e.target.value as "auto" | "all" | "off")} aria-label="Player names">
                          <option value="auto">Near ball</option>
                          <option value="all">All</option>
                          <option value="off">Off</option>
                        </select>
                      </label>
                      <label className="overlays-field" data-tip="Choose where the live commentary ticker is shown.">
                        <span>Ticker</span>
                        <select value={tickerPos} onChange={(e) => setTickerPos(e.target.value as TickerPos)} aria-label="Commentary ticker location">
                          <option value="below">Below pitch</option>
                          <option value="bottom-center">Bottom center</option>
                          <option value="bottom-left">Bottom left</option>
                          <option value="bottom-right">Bottom right</option>
                          <option value="top-center">Top center</option>
                          <option value="top-left">Top left</option>
                          <option value="top-right">Top right</option>
                          <option value="hidden">Hidden</option>
                        </select>
                      </label>
                    </div>
                  </div>

                  <div className="overlays-section">
                    <span className="overlays-sec-lbl">Tactical Overlays</span>
                    <div className="overlays-grid">
                      <label className="overlays-field" data-tip="Paint where a side has been on the pitch itself, updated every 30s.">
                        <span>Heat map</span>
                        <select
                          value={liveHeat ? `${liveHeat.team}${liveHeat.recent ? "r" : ""}` : ""}
                          onChange={(e) => {
                            const v = e.target.value;
                            setLiveHeat(v === "" ? null : { team: Number(v[0]), recent: v.endsWith("r") });
                          }}
                          aria-label="Live heat on the pitch"
                        >
                          <option value="">Off</option>
                          <option value={`${side}`}>{mine.short_name}: whole match</option>
                          <option value={`${side}r`}>{mine.short_name}: last 15 min</option>
                          <option value={`${1 - side}`}>{(side === 0 ? away : home).short_name}: whole match</option>
                          <option value={`${1 - side}r`}>{(side === 0 ? away : home).short_name}: last 15 min</option>
                        </select>
                      </label>
                      <label className="overlays-field" data-tip="Show each side's defensive line and tactical block on the pitch.">
                        <span>Team block</span>
                        <select value={blockView} onChange={(e) => setBlockView(e.target.value as BlockView)} aria-label="Team block on the pitch">
                          <option value="off">Off</option>
                          <option value="lines">Lines only</option>
                          <option value="mine">{mine.short_name}</option>
                          <option value="theirs">{(side === 0 ? away : home).short_name}</option>
                          <option value="both">Both</option>
                        </select>
                      </label>
                      <label className="overlays-field" data-tip="Show the live FIFA Law 11 offside line(s) and highlight attackers in an offside position.">
                        <span>Offside line</span>
                        <select value={offsideView} onChange={(e) => setOffsideView(e.target.value as "off" | "attacking" | "both")} aria-label="Show live offside line">
                          <option value="off">Off</option>
                          <option value="attacking">Attacking</option>
                          <option value="both">Both halves</option>
                        </select>
                      </label>
                    </div>
                  </div>

                  <div className="overlays-checks">
                    <label className="check small" data-tip="Show the 'Line X m · deep · wide' dimension labels on team blocks.">
                      <input type="checkbox" checked={blockLabels} onChange={(e) => setBlockLabels(e.target.checked)} />
                      Line metrics
                    </label>
                    <label className="check small" data-tip="Show where each player has run over the last few seconds.">
                      <input type="checkbox" checked={trails} onChange={(e) => setTrails(e.target.checked)} />
                      Player trails
                    </label>
                    <label className="check small" data-tip="Show VAR review drama overlays on goals and red cards.">
                      <input type="checkbox" checked={varEnabled} onChange={(e) => setVarEnabled(e.target.checked)} />
                      VAR overlays
                    </label>
                  </div>
                </div>
              )}
            </div>
            <span className="spacer" />
            {error && <span className="error small">{error}</span>}
          </div>
          )}
          {showBottom && start.controls && (
            <TouchlineDock
              snapshot={shown}
              side={side}
              atFrame={Math.floor(frame)}
              minute={ended ? "FT" : clock(periods, fps, frame)}
              disabled={ended || atBreak || preMatch}
              benchDisabled={ended}
              name={name}
              onOpen={(tab) => setDialog({ tab, notice: null, preselectOff: null, resume: false })}
              onSnapshot={(snap) => {
                snaps.current.push({ ...snap, frame: Math.max(snap.frame, frameRef.current) });
                setLatest(snap);
              }}
              onSpeech={onSpeech}
              onLine={() => setReaction("")}
              touch={touch}
              onTouch={setTouch}
            />
          )}
          {showBottom && reaction && <p className="reaction">{reaction}</p>}
        </div>

        {showRight && (
          <div className="live-col live-right">
            {rightWins.map((w) =>
              w.id === "venue" ? (
                <div key={w.id} className="live-venue-wrap">
                  {venuePanel}
                </div>
              ) : (
                <div key={w.id} className={`live-panel live-win ${w.id === "team" ? "live-team" : w.id === "scores" ? "live-scores" : ""} ${GROW.includes(w.id) && w.id !== "scores" ? "grow" : ""}`}>
                  {w.id !== "team" && w.id !== "opposition" && w.id !== "scores" && <h3>{info(w.id).label}</h3>}
                  {winBody(w.id, w.opts)}
                </div>
              ),
            )}
          </div>
        )}
      </div>

      {ordering !== null &&
        (() => {
          const p = latest.players.find((x) => x.id === ordering);
          if (!p) return null;
          return (
            <OrderDialog
              player={p}
              name={name}
              opponents={latest.players.filter((x) => x.team !== side && x.on_pitch)}
              given={(latest.orders ?? []).filter((o) => o.player === ordering)}
              onOrder={(order) => command({ type: "order", player: ordering, order })}
              onClose={() => setOrdering(null)}
            />
          );
        })()}

      {heat && heatValue && (
        <Modal
          title={`${heat.player !== null ? name(heat.player) : teamName(heat.team)}: heat map`}
          onClose={() => setHeat(null)}
          size="wide"
          footer={<button onClick={() => setHeat(null)}>Close</button>}
        >
          <p className="muted small">Where they have been up to {clock(periods, fps, Math.max(0, frameCount - 1))}.</p>
          <Heatmap grid={heatValue} L={start.pitch_length} W={start.pitch_width} width={Math.min(620, window.innerWidth - 260)} />
        </Modal>
      )}

      {dialog && catalogue && (
        <TouchlineDialog
          catalogue={catalogue}
          snapshot={latest}
          side={side}
          name={name}
          natural={(id) => known.get(id)?.player.natural_position ?? "CM"}
          bench={mine.bench}
          teamKit={{ primary: mine.kit_primary, secondary: mine.kit_secondary }}
          preMatch={preMatch}
          initialTab={dialog.tab}
          notice={dialog.notice}
          preselectOff={dialog.preselectOff}
          subsMade={events.filter((e) => e.team === side && e.kind.type === "substitution").map((e) => (e.kind.type === "substitution" ? { off: e.kind.off, on: e.kind.on, minute: eventMinute(e) } : { off: 0, on: 0, minute: "" }))}
          atBreak={atBreak}
          talkPhase={preMatch ? "pre_match" : atBreak ? "half_time" : null}
          onSnapshot={(snap) => {
            snaps.current.push({ ...snap, frame: Math.max(snap.frame, frameRef.current) });
            setLatest(snap);
          }}
          talks={talks}
          onTalk={setTalks}
          onClose={closeDialog}
          onCommand={command}
          talkScene={talkScene}
        />
      )}

      {winOpen && (
        <WindowsEditor
          value={windows}
          onChange={setWindows}
          onClose={() => setWinOpen(false)}
          unavailable={{
            ...(!(start.league && baseTable) ? { table: "no league table in this competition" } : {}),
            ...(!start.controls ? { touchline: "only when you manage the side" } : {}),
          }}
        />
      )}

      {fullTime && ended && (
        <FullTime
          home={home.name}
          away={away.name}
          score={[score[0], score[1]]}
          snapshot={latest}
          events={events}
          side={side}
          controls={start.controls}
          name={name}
          person={(id) => pn(id)}
          stats={<StatBars stats={latest.stats} home={home.short_name} away={away.short_name} />}
          talks={postTalks}
          onTalk={setPostTalks}
          whistle={whistleLog}
          onWhistle={setWhistleLog}
          onSnapshot={setLatest}
          onContinue={finish}
          finishing={finishing}
          onClose={() => setFullTime(false)}
          talkScene={talkScene}
        />
      )}
    </div>
  );
}
