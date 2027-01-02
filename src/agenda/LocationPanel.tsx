import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { niceDate } from "../api";
import { cityApi } from "../city/api";
import { academyTeams, type GroundTeam } from "../facilities/types";
import Modal from "../ui/Modal";
import ChatDialog from "../screens/career/ChatDialog";
import { NpcCardDialog } from "../npc/NpcCard";
import { talkKindFor } from "../npc/talkKind";
import HoverCard from "../ui/HoverCard";
import { EntityCardView } from "../ui/EntityCard";
import { useGameNav } from "../ui/GameNav";
import ChatFace from "../ui/ChatFace";
import { openPhone } from "../phone/api";
import { motionReduced } from "../ui/prefs";
import type { TalkKind } from "../types";
import { agendaApi } from "./api";
import BookDialog from "./BookDialog";
import { AgendaEntryRow } from "./AgendaEntryRow";
import VisitDialog from "./VisitDialog";
import { ReportDialog } from "./MeetingReport";
import { useMoveGuard } from "./MoveGuard";
import {
  DAY_END_MINUTE,
  KIND_DURATION_MINUTES,
  evaluateActivityRisk,
  evaluateMoveRisk,
  evaluateVisitClubRisk,
  getEventPillState,
} from "./matchdayGuard";
import {
  computeLocationParallax,
  consumePendingLocationNotice,
  filterHereGroups,
  filterNotHere,
  formatVenueCardDetail,
  getPlaceSceneMeta,
  groupHerePeople,
  partitionPlaces,
  subscribeLocationNotice,
  type LocationNoticePayload,
} from "./locationHelpers";
import {
  dismissVipArrival,
  formatVipAlertCopy,
  isVipArrivalDismissed,
  reportVipArrivals,
} from "./vipAlerts";
import { computeWaitOptions } from "./continueLogic";
import type {
  AgendaView,
  Candidate,
  EntryView,
  Kind,
  PersonHere,
  Place,
  PlaceInfo,
  Report,
  Slot,
  VipArrival,
  Who,
} from "./types";
import type { SpotId } from "../home/desk";
import { COMING_SOON_PLACES, PLACE_TITLE, duration, travelDetail, whoKey } from "./types";
import "./agenda.css";
import "./location-panel.css";

const CityPage = lazy(() => import("../city/CityPage"));
const HomePage = lazy(() => import("../home/HomePage"));
const TrainingGround = lazy(() => import("../facilities/estate/TrainingGround"));
const CanteenWindow = lazy(() => import("../facilities/canteen/CanteenWindow"));

const SUMMON_PLACES: Place[] = ["office", "training_ground", "academy", "boardroom"];

export type LocationPreviewAction =
  | { kind: "go"; place: Place }
  | { kind: "wait"; minutes: number | null }
  | { kind: "attend" }
  | { kind: "hold"; entryId: number }
  | { kind: "handOver"; entryId: number }
  | { kind: "cancel"; entryId: number }
  | { kind: "summon"; who: Who; place: Place }
  | { kind: "talk"; person: PersonHere }
  | { kind: "visitClub"; label: string };

function PinIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M12 21s7-6.2 7-12a7 7 0 0 0-14 0c0 5.8 7 12 7 12z" />
      <circle cx="12" cy="9" r="2.5" />
    </svg>
  );
}

function HomeIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M4 11l8-7 8 7v9h-5v-6H9v6H4z" />
    </svg>
  );
}

function ClockIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </svg>
  );
}

/**
 * Portal -> Location screen (Option 01: Parallax Hero + Command Deck, Real Travel, Clean HUD).
 *
 * Promotes the manager's current whereabouts, club campus travel, contextual actions
 * (Watch training / Watch youth teams / Scout match / Unwind), Today's meetings, and
 * grouped "Here with you" face-to-face roster into a dedicated Portal destination.
 */
export default function LocationPanel({
  refresh,
  onChange,
  onPlayer,
  onGoToMatch,
  onOffice,
  previewView,
  previewCandidates,
  previewNotice,
  onPreviewAction,
  onDismissPreviewNotice,
  onOpenPhone,
}: {
  refresh: number;
  onChange: () => void;
  onPlayer: (id: number) => void;
  onGoToMatch?: () => void;
  /** Something on the desk of the office opens its screen. */
  onOffice?: (id: Exclude<SpotId, "door">) => void;
  /** Optional browser-preview AgendaView so ThemeLab / V4GamePreview renders the real component. */
  previewView?: AgendaView;
  previewCandidates?: Candidate[];
  previewNotice?: string | null;
  onPreviewAction?: (action: LocationPreviewAction) => void;
  onDismissPreviewNotice?: () => void;
  /** Optional override for opening the phone (used in browser preview). */
  onOpenPhone?: () => void;
}) {
  const isPreview = !!previewView;
  const [liveView, setLiveView] = useState<AgendaView | null>(null);
  const [noteState, setNoteState] = useState<{ text: string; seq: number } | null>(null);
  const noteSeqRef = useRef(0);
  const setNote = (text: string | null) => {
    if (!text) {
      setNoteState(null);
      return;
    }
    noteSeqRef.current += 1;
    setNoteState({ text, seq: noteSeqRef.current });
  };
  const [error, setError] = useState<string | null>(null);
  const [booking, setBooking] = useState<{ kind?: Kind; date?: string; slot?: Slot; minute?: number; urgent?: boolean; club?: number } | null>(null);
  const [meeting, setMeeting] = useState<number | null>(null);
  const [meetingPress, setMeetingPress] = useState(false);
  const [visiting, setVisiting] = useState(false);
  const [inviting, setInviting] = useState(false);
  const [mapping, setMapping] = useState<"map" | "invite" | null>(null);
  /** The player's own home is open, perhaps with a word from the agent who has just sold it. */
  const [atHome, setAtHome] = useState<{ notice?: string } | null>(null);
  const [atDesk, setAtDesk] = useState(false);
  /** The team that trains in the 3D window. */
  const [training, setTraining] = useState<GroundTeam>();
  const [canteen, setCanteen] = useState(false);
  const [hereGroup, setHereGroup] = useState<string>("all");
  const [hereQuery, setHereQuery] = useState("");
  const [collapsedDepts, setCollapsedDepts] = useState<Record<string, boolean>>({});
  const [chat, setChat] = useState<TalkKind | null>(null);
  const [npcCard, setNpcCard] = useState<Who | null>(null);
  const [report, setReport] = useState<{ title: string; report: Report } | null>(null);
  const [imgFailed, setImgFailed] = useState<Record<string, boolean>>({});
  const [parallax, setParallax] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [dismissedVips, setDismissedVips] = useState<Record<string, boolean>>({});
  const stageRef = useRef<HTMLDivElement>(null);
  const moveGuard = useMoveGuard();
  const nav = useGameNav();

  const view = previewView ?? liveView;

  useEffect(() => {
    if (isPreview) return;
    agendaApi
      .view()
      .then((v) => {
        setLiveView(v);
        reportVipArrivals(v.vip_arrivals);
      })
      .catch((e) => setError(String(e)));
  }, [refresh, isPreview]);

  useEffect(() => {
    if (isPreview) return;
    const applyPayload = (payload: LocationNoticePayload) => {
      if (payload.view) setLiveView(payload.view);
      if (payload.city) setMapping("map");
      noteSeqRef.current = Math.max(noteSeqRef.current + 1, payload.seq);
      setNoteState({ text: payload.message, seq: noteSeqRef.current });
    };
    const pending = consumePendingLocationNotice();
    if (pending) applyPayload(pending);
    return subscribeLocationNotice(applyPayload);
  }, [isPreview]);

  const currentPlace = view?.now.place;
  useEffect(() => {
    setHereGroup("all");
    setHereQuery("");
    setCollapsedDepts({});
    setNotHereCollapsed(false);
  }, [currentPlace]);

  useEffect(() => {
    if (!currentPlace) return;
    window.dispatchEvent(
      new CustomEvent("fsw-place-changed", {
        detail: { place: currentPlace, title: PLACE_TITLE[currentPlace] },
      }),
    );
  }, [currentPlace]);

  const [notHereCollapsed, setNotHereCollapsed] = useState(false);

  const hereGroups = useMemo(() => (view ? groupHerePeople(view.here) : []), [view]);
  const visibleGroups = useMemo(
    () => filterHereGroups(hereGroups, hereGroup, hereQuery),
    [hereGroups, hereGroup, hereQuery],
  );
  const visibleNotHere = useMemo(
    () => filterNotHere(view?.not_here, hereQuery),
    [view, hereQuery],
  );
  const priorityHere = useMemo(() => (view ? view.here.filter((p) => p.walk_in) : []), [view]);
  const allCollapsed = visibleGroups.length > 0 && visibleGroups.every((g) => Boolean(collapsedDepts[g.group]));
  const toggleDept = (group: string) =>
    setCollapsedDepts((prev) => ({ ...prev, [group]: !prev[group] }));
  const toggleAllDepts = () => {
    if (allCollapsed) {
      setCollapsedDepts({});
    } else {
      const next: Record<string, boolean> = {};
      for (const g of visibleGroups) next[g.group] = true;
      setCollapsedDepts(next);
    }
  };

  if (error && !view) return <p className="error">{error}</p>;
  if (!view) return <p className="muted">Loading…</p>;
  if (!view.active) return <p className="muted">Only the owner, director and manager keep a club location diary.</p>;

  const n = view.now;
  const scene = getPlaceSceneMeta(n.place);
  const currentPlaceInfo = view.places.find((p) => p.place === n.place);
  const { corePlaces, quietVenues } = partitionPlaces(view.places, n.place);
  const away = view.town !== view.home_town;
  const canWatch = typeof view.can_watch === "boolean" ? view.can_watch : n.place === "academy" && !n.away;
  const canScoutHere = !!view.scout_match_here;
  const canUnwindHome = n.place === "home" && !n.away;
  const canSummonHere = !n.away && !n.day_over && SUMMON_PLACES.includes(n.place);
  const eventPill = getEventPillState(view);
  const waitCtx = computeWaitOptions(view);
  const activeNotice = isPreview ? previewNotice : noteState?.text ?? null;
  const activeNoticeKey = isPreview ? (previewNotice ?? "none") : String(noteState?.seq ?? 0);

  async function run(task: () => Promise<{ message: string; view: AgendaView } | AgendaView>) {
    setError(null);
    try {
      const r = await task();
      if ("active" in r) {
        setLiveView(r);
        reportVipArrivals(r.vip_arrivals);
      } else {
        setLiveView(r.view);
        reportVipArrivals(r.view.vip_arrivals);
        setNote(r.message);
        if (r.message) nav?.notify?.(r.message);
      }
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  const handleStageMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const el = stageRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const normX = (e.clientX - rect.left) / rect.width - 0.5;
    const normY = (e.clientY - rect.top) / rect.height - 0.5;
    setParallax(computeLocationParallax(normX, normY, motionReduced()));
  };

  /** Real travel only: advances the simulation clock and runs matchday / conversation guards. */
  const goTo = (info: PlaceInfo) => {
    const p = info.place;
    if (p === n.place || COMING_SOON_PLACES.includes(p)) return;
    const matchRisk = evaluateMoveRisk(view, info);
    moveGuard.guard({
      question: `Go to ${p === "town" || p === "home" ? PLACE_TITLE[p].toLowerCase() : `the ${PLACE_TITLE[p].toLowerCase()}`}?`,
      detail: travelDetail(n.minute, info.minutes),
      move: true,
      inPerson: view.in_person,
      matchRisk,
      onGoToMatch,
      run: () => {
        if (isPreview) {
          onPreviewAction?.({ kind: "go", place: p });
          return;
        }
        return run(() => agendaApi.go(p));
      },
    });
  };

  const guardActivity = (actionLabel: string, durationMinutes: number, confirmLabel: string, task: () => void | Promise<void>) => {
    if (isPreview) {
      void task();
      return;
    }
    const matchRisk = evaluateActivityRisk(view, actionLabel, durationMinutes, confirmLabel);
    if (matchRisk) {
      moveGuard.guard({
        question: matchRisk.title,
        move: false,
        inPerson: [],
        matchRisk,
        onGoToMatch,
        run: task,
      });
      return;
    }
    void task();
  };

  const handleWaitHere = (minutes: number | null) => {
    if (n.day_over) return;
    if (isPreview) {
      onPreviewAction?.({ kind: "wait", minutes });
      return;
    }
    const label = minutes === null ? "Waiting until your next event" : `Waiting ${duration(minutes)} at ${PLACE_TITLE[n.place].toLowerCase()}`;
    guardActivity(label, minutes ?? 30, "Wait anyway", () => run(() => agendaApi.wait(minutes)));
  };

  const hold = (e: EntryView) => {
    if (isPreview) {
      onPreviewAction?.({ kind: "hold", entryId: e.id });
      return;
    }
    const dur = KIND_DURATION_MINUTES[e.kind] ?? 60;
    const matchRisk = evaluateActivityRisk(view, `Holding ${e.title} (${dur} min)`, dur, "Hold anyway", { excludeEntryId: e.id });
    moveGuard.guard({
      question: `Go to the ${e.title.toLowerCase()}?`,
      move: false,
      inPerson: view.in_person,
      matchRisk,
      onGoToMatch,
      run: async () => {
        setError(null);
        try {
          const r = await agendaApi.openMeeting(e.id);
          setLiveView(r.view);
          setMeetingPress(r.press);
          setMeeting(r.conv);
          onChange();
        } catch (x) {
          setError(String(x));
        }
      },
    });
  };

  const handOver = async (e: EntryView) => {
    if (isPreview) {
      onPreviewAction?.({ kind: "handOver", entryId: e.id });
      return;
    }
    setError(null);
    try {
      const r = await agendaApi.handOver(e.id);
      setLiveView(r.view);
      setReport({ title: `Report: ${e.title.toLowerCase()}`, report: r.report });
      onChange();
    } catch (x) {
      setError(String(x));
    }
  };

  const cancelEntry = (e: EntryView) => {
    if (isPreview) {
      onPreviewAction?.({ kind: "cancel", entryId: e.id });
      return;
    }
    void run(() => agendaApi.cancel(e.id));
  };

  const readReport = (e: EntryView) =>
    e.report && setReport({ title: `${e.status === "missed" ? "Missed" : "Report"}: ${e.title.toLowerCase()}`, report: e.report });

  const renderPlaceCard = (info: PlaceInfo, quiet?: boolean) => {
    const p = info.place;
    const soon = COMING_SOON_PLACES.includes(p);
    const isHere = p === n.place;
    const detailText = formatVenueCardDetail(info, isHere, soon);

    return (
      <button
        key={`${p}-${info.here_town}`}
        type="button"
        className={`loc-venue-card ${isHere ? "is-here" : ""} ${soon ? "is-soon" : ""} ${quiet ? "is-quiet" : ""}`}
        onClick={() => goTo(info)}
        data-tip={soon ? "Coming soon." : isHere ? info.blurb : `${info.blurb} Getting there takes ${duration(info.minutes)}.`}
        disabled={isHere || soon}
      >
        <span className="loc-venue-top">
          <strong className="loc-venue-name">
            {info.title}
            {!info.here_town && <span className="loc-muted-inline"> · {view.home_town}</span>}
          </strong>
          {isHere ? (
            <span className="loc-venue-here">You are here</span>
          ) : (
            <span className="loc-venue-mins loc-mono">{duration(info.minutes)}</span>
          )}
        </span>
        {info.active_event && <span className="loc-venue-event">{info.active_event}</span>}
        {detailText && <span className="loc-venue-sub">{detailText}</span>}
      </button>
    );
  };

  return (
    <div className="loc-page">
      {/* 1. CLEAN HUD PARALLAX HERO STAGE */}
      <section
        ref={stageRef}
        className="loc-hero-stage"
        onMouseMove={handleStageMouseMove}
        onMouseLeave={() => setParallax({ x: 0, y: 0 })}
        aria-label={`${PLACE_TITLE[n.place]} location view`}
      >
        <div
          className="loc-backdrop-wrap"
          style={{ transform: `translate3d(${parallax.x}px, ${parallax.y}px, 0) scale(1.05)` }}
        >
          {!imgFailed[scene.img] ? (
            <img
              src={scene.img}
              alt={PLACE_TITLE[n.place]}
              className="loc-backdrop-img"
              referrerPolicy="no-referrer"
              onError={() => setImgFailed((prev) => ({ ...prev, [scene.img]: true }))}
            />
          ) : (
            <div className="loc-backdrop-fallback" />
          )}
        </div>
        <div className="loc-scrim-top" aria-hidden="true" />
        <div className="loc-scrim-bottom" aria-hidden="true" />
        {scene.outdoor && <div className="loc-rain-fx" aria-hidden="true" />}

        <div className="loc-hero-top">
          <div className="loc-hero-title-group">
            <div className="loc-hero-kicker">
              <PinIcon />
              <span>{scene.areaLabel}</span>
              <span aria-hidden="true">·</span>
              <span className={away ? "loc-away-city" : undefined}>{view.town}</span>
              {n.day_over && (
                <>
                  <span aria-hidden="true">·</span>
                  <span>End of day</span>
                </>
              )}
            </div>
            <h1 className="loc-hero-heading">{PLACE_TITLE[n.place]}</h1>
          </div>

          <div className="loc-hero-clock">
            <ClockIcon />
            <span className="loc-mono">{view.clock}</span>
            <span className="loc-hero-sep" aria-hidden="true">·</span>
            <span>{niceDate(n.date)}</span>
          </div>
        </div>

        <div className="loc-hero-bottom">
          <div className="loc-hero-blurb">
            <span>{currentPlaceInfo?.blurb}</span>
            <span aria-hidden="true">·</span>
            <span className="loc-mono">{view.here.length} here with you</span>
          </div>

          <nav className="loc-quick-rail" aria-label="Travel to club venues">
            {corePlaces.map((info) => {
              const isHere = info.place === n.place;
              return (
                <button
                  key={`rail-${info.place}-${info.here_town}`}
                  type="button"
                  className={`loc-rail-btn ${isHere ? "is-here" : ""}`}
                  disabled={isHere || COMING_SOON_PLACES.includes(info.place)}
                  onClick={() => goTo(info)}
                >
                  <span>{info.title}</span>
                  {!isHere && <span className="loc-rail-min loc-mono">{duration(info.minutes)}</span>}
                </button>
              );
            })}
            {!isPreview && (
              <button type="button" className="loc-rail-btn" onClick={() => setMapping("map")} data-tip={`Places to go in ${view.town}, your plans there, and other towns to visit`}>
                <PinIcon />
                <span>City map</span>
              </button>
            )}
            {!isPreview && (
              <button type="button" className="loc-rail-btn" onClick={() => setAtHome({})} data-tip="Walk through your own home and decorate it">
                <HomeIcon />
                <span>Your home</span>
              </button>
            )}
          </nav>
        </div>
      </section>

      {activeNotice && (
        <div key={activeNoticeKey} className="notice spread pop-in" role="status">
          <span>{activeNotice}</span>
          <button
            type="button"
            className="link small"
            onClick={() => (isPreview ? onDismissPreviewNotice?.() : setNote(null))}
          >
            Dismiss
          </button>
        </div>
      )}
      {(view.vip_arrivals ?? [])
        .filter((vip) => !dismissedVips[vip.id] && !isVipArrivalDismissed(vip.id))
        .map((vip: VipArrival) => {
          const copy = formatVipAlertCopy(vip);
          const talk = talkKindFor(vip.who);
          const targetPlace = view.places.find((pl) => pl.place === vip.place);
          const personHere = view.here.find((p) => whoKey(p.who) === whoKey(vip.who));
          return (
            <div key={vip.id} className="vip-arrival-banner pop-in" role="status" aria-label={`VIP arrival: ${vip.name}`}>
              <ChatFace who={vip.who} name={vip.name} size={40} reaction={null} link={false} />
              <div className="vip-arrival-body">
                <div className="vip-arrival-kicker">
                  <span className="vip-arrival-badge">VIP Arrival</span>
                  <span>{copy.title}</span>
                </div>
                <p className="vip-arrival-text">{copy.body}</p>
              </div>
              <div className="vip-arrival-actions">
                {vip.same_place && talk ? (
                  <button
                    type="button"
                    className="small"
                    onClick={() => {
                      if (isPreview) {
                        const fallbackPerson: PersonHere = personHere ?? {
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
                        };
                        onPreviewAction?.({ kind: "talk", person: fallbackPerson });
                      } else {
                        setChat(talk);
                      }
                    }}
                  >
                    {copy.primaryActionLabel}
                  </button>
                ) : targetPlace && targetPlace.place !== n.place ? (
                  <button type="button" className="small" onClick={() => goTo(targetPlace)}>
                    {copy.primaryActionLabel}
                  </button>
                ) : null}
                <button
                  type="button"
                  className="secondary small"
                  onClick={() =>
                    onOpenPhone
                      ? onOpenPhone()
                      : openPhone(
                          vip.phone_sender_who
                            ? { app: "kickchat", dmWho: vip.phone_sender_who }
                            : { app: "kickchat" },
                        )
                  }
                >
                  Open Phone
                </button>
                <button
                  type="button"
                  className="link small"
                  aria-label={`Dismiss ${vip.name} arrival alert`}
                  onClick={() => {
                    dismissVipArrival(vip.id);
                    setDismissedVips((prev) => ({ ...prev, [vip.id]: true }));
                  }}
                >
                  ×
                </button>
              </div>
            </div>
          );
        })}
      {error && <p className="error small">{error}</p>}

      {/* 2. TWO-COLUMN COMMAND DECK: WHERE TO GO + TODAY */}
      <div className="loc-deck-grid">
        <section className="card loc-card" aria-label="Where to go">
          <div className="loc-where-head">
            <div className="loc-meta-line">
              <span>{niceDate(n.date)}</span>
              <span aria-hidden="true">·</span>
              <span className="loc-mono">{view.clock}</span>
              {n.day_over && (
                <>
                  <span aria-hidden="true">·</span>
                  <span>Day over</span>
                </>
              )}
            </div>
            <p className="loc-where-copy">
              You are {n.place === "home" || n.place === "town" ? "" : "at the "}
              <strong>{PLACE_TITLE[n.place].toLowerCase()}</strong> in <strong>{view.town}</strong>.{" "}
              <span className="muted">{currentPlaceInfo?.blurb}</span>
            </p>

            {eventPill ? (
              <div className={eventPill.severity === "normal" ? "small" : `where-match-alert is-${eventPill.severity}`} role="status">
                <span>{eventPill.summary}</span>
                {eventPill.actionDirectToMatch && onGoToMatch && (
                  <button type="button" className="small" onClick={onGoToMatch}>
                    {eventPill.actionLabel ?? "Go now"}
                  </button>
                )}
              </div>
            ) : (
              view.coming_up && (
                <p className="small loc-next-copy">
                  Next today: <strong>{view.coming_up[1]}</strong> at <span className="loc-mono">{view.coming_up[0]}</span>. Continue takes you there.
                </p>
              )
            )}

            {view.tonight && <p className="small muted loc-next-copy">Tonight you stay in {view.tonight}.</p>}
            {view.trip_home && (
              <div className="notice spread small">
                <span>
                  Heading home from {view.trip_home.from} at <strong>{view.trip_home.leave}</strong> ({duration(view.trip_home.minutes)}).
                </span>
                <span className="row tight">
                  <button type="button" className="link small" onClick={() => run(() => agendaApi.tripHome("later"))} data-tip="Set off an hour later">
                    Later
                  </button>
                  <button type="button" className="link small" onClick={() => run(() => agendaApi.tripHome("stay"))} data-tip="Spend the night here">
                    Stay the night
                  </button>
                  <button
                    type="button"
                    className="link small"
                    onClick={() => {
                      const matchRisk = evaluateActivityRisk(view, "Travelling home now", view.trip_home!.minutes, "Leave anyway");
                      moveGuard.guard({
                        question: "Travel home now?",
                        move: true,
                        inPerson: view.in_person,
                        matchRisk,
                        onGoToMatch,
                        run: () => run(() => agendaApi.tripHome("now")),
                      });
                    }}
                  >
                    Go now
                  </button>
                </span>
              </div>
            )}
          </div>

          <div className="loc-venue-grid" role="group" aria-label="Club venues">
            {corePlaces.map((info) => renderPlaceCard(info, false))}
          </div>

          {quietVenues.length > 0 && (
            <div className="loc-quiet-section">
              <span className="loc-quiet-label">Event venues (quiet right now)</span>
              <div className="loc-quiet-grid" role="group" aria-label="Quiet event venues">
                {quietVenues.map((info) => renderPlaceCard(info, true))}
              </div>
            </div>
          )}

          <div className="loc-venue-footer">
            <div className="loc-wait-bar" role="group" aria-label="Wait at current location">
              <div className="loc-wait-head">
                <span className="loc-wait-title">
                  <ClockIcon />
                  <span>Wait here</span>
                </span>
                {waitCtx.hint && <span className="small muted loc-wait-hint">{waitCtx.hint}</span>}
              </div>
              <div className="loc-wait-btns">
                {waitCtx.options.map((opt) => (
                  <button
                    key={opt.label}
                    type="button"
                    className={`campus-wait-btn${opt.minutes === null ? " is-until" : ""}`}
                    disabled={opt.disabled}
                    title={opt.title}
                    onClick={() => handleWaitHere(opt.minutes)}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>

            <button
              type="button"
              className="link small loc-scout-link"
              onClick={() => {
                if (isPreview) {
                  onPreviewAction?.({ kind: "visitClub", label: "Visit another club / scout a match" });
                } else {
                  setVisiting(true);
                }
              }}
              data-tip="Travel to another club's ground, or scout a live match in the stands"
            >
              Visit another club / scout a match…
            </button>

            {canWatch && (
              <div className="loc-action-block">
                <div className="row tight" style={{ alignItems: "center", marginTop: 0 }}>
                  <button
                    type="button"
                    onClick={() =>
                      guardActivity(
                        n.place === "academy" ? "Watching the youth teams (90 min)" : "Watching training (60 min)",
                        n.place === "academy" ? 90 : 60,
                        "Watch anyway",
                        () => (isPreview ? onPreviewAction?.({ kind: "attend" }) : run(() => agendaApi.attend())),
                      )
                    }
                    disabled={n.day_over}
                  >
                    {n.place === "academy" ? "Watch the youth teams" : "Watch training"}
                  </button>
                  {view.visit_factor < 0.999 && (
                    <span className="small muted loc-mono">Impact now: {Math.round(view.visit_factor * 100)}%</span>
                  )}
                </div>
                {view.visit_warning && <p className="small warn-text loc-next-copy">{view.visit_warning}</p>}
                <p className="small muted loc-next-copy">
                  {n.place === "academy"
                    ? "Takes 90 minutes. Lifts U21 & U18 morale, builds rapport with academy coaches, and highlights standout prospects."
                    : "Takes 60 minutes. Lets the squad and coaching staff feel your support in person."}
                </p>
              </div>
            )}

            {(n.place === "training_ground" || n.place === "academy") && !n.away && !isPreview && (
              <div className="loc-action-block">
                <div className="row tight">
                  {n.place === "training_ground" ? (
                    <>
                      <button type="button" className="secondary" onClick={() => setTraining("senior")}>
                        Watch in 3D
                      </button>
                      <button type="button" className="secondary" onClick={() => setCanteen(true)}>
                        Canteen in 3D
                      </button>
                    </>
                  ) : (
                    (["reserve", "youth"] as const).map((team) => (
                      <button key={team} type="button" className="secondary" onClick={() => setTraining(team)}>
                        {academyTeams[team]}s in 3D
                      </button>
                    ))
                  )}
                </div>
                <p className="small muted loc-next-copy">{n.place === "training_ground" ? "See the squad train from the touchline, or eat in the canteen. To look takes no time." : "See the squad train from the touchline. Takes no time."}</p>
              </div>
            )}

            {canScoutHere && view.scout_match_here && (
              <div className="loc-action-block">
                <div className="scout-banner">
                  <strong>
                    Live match: {view.scout_match_here.home_name} vs {view.scout_match_here.away_name}
                  </strong>
                  <span className="small muted">
                    {view.scout_match_here.competition} · KO {view.scout_match_here.kickoff}
                  </span>
                </div>
                <button
                  type="button"
                  onClick={() =>
                    guardActivity("Watching this match from the stands (2 hours)", 120, "Watch anyway", () =>
                      isPreview ? onPreviewAction?.({ kind: "attend" }) : run(() => agendaApi.attend()),
                    )
                  }
                  disabled={n.day_over || view.scouted_today}
                >
                  {view.scouted_today ? "Already watched this match" : "Watch match from the stands"}
                </button>
                <p className="small muted loc-next-copy">
                  Takes 2 hours. Boosts scouting knowledge on players playing today and adds tactical notes if your next opponent is involved.
                </p>
              </div>
            )}

            {n.place === "office" && !isPreview && (
              <div className="loc-action-block">
                <button type="button" className="secondary" onClick={() => setAtDesk(true)}>
                  Sit at your desk in 3D
                </button>
                <p className="small muted loc-next-copy">Open your screens from the desk, walk around and decorate the room. It is free and takes no time.</p>
              </div>
            )}
            {canUnwindHome && !isPreview && (
              <div className="loc-action-block">
                <button type="button" className="secondary" onClick={() => setAtHome({})}>
                  Look around your home
                </button>
                <p className="small muted loc-next-copy">Walk through the rooms and decorate them. It is free and takes no time.</p>
              </div>
            )}
            {canUnwindHome && (
              <div className="loc-action-block">
                <button
                  type="button"
                  className="secondary"
                  onClick={() =>
                    guardActivity("Unwinding and ending the day", Math.max(60, DAY_END_MINUTE - n.minute), "Unwind anyway", () =>
                      isPreview ? onPreviewAction?.({ kind: "attend" }) : run(() => agendaApi.attend()),
                    )
                  }
                  disabled={n.day_over}
                >
                  Unwind &amp; end day
                </button>
                <p className="small muted loc-next-copy">Step away from football for the evening and wrap up the day at home.</p>
              </div>
            )}
          </div>
        </section>

        <section className="card loc-card" aria-label="Today's schedule">
          <div className="loc-section-head">
            <h2>Today</h2>
            <span className="small muted loc-mono">{view.today.length} scheduled</span>
          </div>
          {view.today.length === 0 && <p className="muted small">Nothing booked for today.</p>}
          <ul className="plain entries">
            {view.today.map((e) => (
              <AgendaEntryRow
                key={e.id}
                e={e}
                onHold={() => hold(e)}
                onCancel={() => cancelEntry(e)}
                onHandOver={() => handOver(e)}
                onReport={() => readReport(e)}
              />
            ))}
          </ul>
          {view.crisis && <p className="small warn-text loc-crisis-note">Pressing: {view.crisis}.</p>}
        </section>
      </div>

      {/* 3. FULL-WIDTH GROUPED "HERE WITH YOU" ROSTER */}
      <section className="card loc-card loc-here-card" aria-label="Here with you">
        <div className="loc-here-head">
          <div className="loc-section-head-left">
            <h2>Here with you</h2>
            <span className="small muted loc-mono">{view.here.length}</span>
          </div>
          <div className="row tight" style={{ marginTop: 0 }}>
            {view.here.length + (view.not_here?.length ?? 0) >= 10 && (
              <input
                className="here-search"
                placeholder="Filter by name, role or activity…"
                value={hereQuery}
                onChange={(e) => setHereQuery(e.target.value)}
              />
            )}
            {canSummonHere && (
              <button
                type="button"
                className="secondary small"
                onClick={() => setInviting(true)}
                data-tip={`Ask a player, staff member, agent or reporter to come to the ${PLACE_TITLE[n.place].toLowerCase()}`}
              >
                Invite here…
              </button>
            )}
            {n.place === "town" && !isPreview && (
              <>
                <button type="button" className="secondary small" onClick={() => setMapping("invite")}>
                  Invite someone
                </button>
                <button type="button" className="small" onClick={() => setMapping("map")}>
                  Open the city map
                </button>
              </>
            )}
          </div>
        </div>

        {hereGroups.length > 1 && (
          <div className="loc-zone-bar">
            <div className="loc-zone-tabs" role="tablist" aria-label="Filter people here by department">
              <button
                type="button"
                role="tab"
                aria-selected={hereGroup === "all"}
                className={`loc-zone-btn ${hereGroup === "all" ? "is-active" : ""}`}
                onClick={() => setHereGroup("all")}
              >
                All ({view.here.length})
              </button>
              {hereGroups.map((g) => (
                <button
                  key={g.group}
                  type="button"
                  role="tab"
                  aria-selected={hereGroup === g.group}
                  className={`loc-zone-btn ${hereGroup === g.group ? "is-active" : ""}`}
                  onClick={() => setHereGroup(g.group)}
                >
                  {g.group} ({g.people.length})
                </button>
              ))}
            </div>
            {visibleGroups.length > 1 && (
              <button type="button" className="link small loc-collapse-all" onClick={toggleAllDepts}>
                {allCollapsed ? "Expand all" : "Collapse all"}
              </button>
            )}
          </div>
        )}

        {priorityHere.length > 0 && hereGroup === "all" && !hereQuery.trim() && (
          <div className="loc-spotlight" aria-label="Waiting to see you">
            <div className="loc-spotlight-head">
              <span className="loc-spotlight-kicker">Waiting for a word</span>
              <span className="loc-mono small muted">{priorityHere.length}</span>
            </div>
            <div className="loc-spotlight-grid">
              {priorityHere.map((person) => {
                const talk = talkKindFor(person.who);
                return (
                  <div key={whoKey(person.who)} className="loc-spotlight-card">
                    <ChatFace who={person.who} name={person.name} size={34} reaction={null} link={false} />
                    <div className="loc-person-main">
                      <div className="loc-person-title-line">
                        <button
                          type="button"
                          className="link loc-person-name"
                          onClick={() =>
                            person.who.kind === "player" ? onPlayer(person.who.id) : setNpcCard(person.who)
                          }
                        >
                          {person.name}
                        </button>
                        <span className="loc-person-flag is-accent">Waiting</span>
                      </div>
                      <div className="loc-person-sub">
                        <span>{person.short_role || person.role}</span>
                        {person.doing && (
                          <>
                            <span aria-hidden="true">·</span>
                            <span>{person.doing}</span>
                          </>
                        )}
                      </div>
                    </div>
                    <button
                      type="button"
                      className="small"
                      disabled={!talk}
                      aria-label={`Talk to ${person.name}`}
                      onClick={() => {
                        if (!talk) return;
                        if (isPreview) onPreviewAction?.({ kind: "talk", person });
                        else setChat(talk);
                      }}
                    >
                      Talk
                    </button>
                  </div>
                );
              })}
            </div>
          </div>
        )}

        {view.here.length === 0 && (
          <p className="muted small">
            {n.place === "town"
              ? "You cannot tell from the street who is out. Open the city map to go in somewhere, or invite someone."
              : n.place === "boardroom"
                ? "The boardroom is empty outside board meetings and home matchdays. Executives work from the club office."
                : n.place === "press_room"
                  ? "The press room is empty outside press conferences, interviews and matchdays."
                  : "Nobody to talk to in person here. Go somewhere else, invite someone here, or use the phone."}
          </p>
        )}

        {view.here.length > 0 && visibleGroups.length === 0 && visibleNotHere.length === 0 && (
          <p className="muted small">No one here matches &ldquo;{hereQuery}&rdquo;.</p>
        )}

        <div className="loc-dept-list">
          {visibleGroups.map((g) => {
            const isCollapsed = Boolean(collapsedDepts[g.group]) && !hereQuery.trim();
            return (
              <div key={g.group} className="loc-dept-group">
                <button
                  type="button"
                  className="loc-dept-head"
                  aria-expanded={!isCollapsed}
                  onClick={() => toggleDept(g.group)}
                >
                  <span className="loc-dept-title">
                    <span className="loc-dept-chev" aria-hidden="true">
                      {isCollapsed ? "▸" : "▾"}
                    </span>
                    <span>{g.group}</span>
                  </span>
                  <span className="loc-mono">{g.people.length}</span>
                </button>
                {!isCollapsed && (
                  <ul className="plain loc-person-list">
                    {g.people.map((person) => (
                      <LocationPersonRow
                        key={whoKey(person.who)}
                        person={person}
                        isPreview={isPreview}
                        onPlayer={onPlayer}
                        onProfile={() => setNpcCard(person.who)}
                        onContact={(kind) => {
                          if (isPreview) onPreviewAction?.({ kind: "talk", person });
                          else setChat(kind);
                        }}
                      />
                    ))}
                  </ul>
                )}
              </div>
            );
          })}

          {visibleNotHere.length > 0 && (hereGroup === "all" || Boolean(hereQuery.trim())) && (
            <div className="loc-dept-group loc-not-here-group">
              <button
                type="button"
                className="loc-dept-head"
                aria-expanded={!(notHereCollapsed && !hereQuery.trim())}
                onClick={() => setNotHereCollapsed((prev) => !prev)}
              >
                <span className="loc-dept-title">
                  <span className="loc-dept-chev" aria-hidden="true">
                    {notHereCollapsed && !hereQuery.trim() ? "▸" : "▾"}
                  </span>
                  <span>Not on site</span>
                </span>
                <span className="loc-mono">{visibleNotHere.length}</span>
              </button>
              {!(notHereCollapsed && !hereQuery.trim()) && (
                <ul className="plain loc-person-list">
                  {visibleNotHere.map((person) => (
                    <li key={whoKey(person.who)} className="loc-person-row is-not-here">
                      <ChatFace who={person.who} name={person.name} size={34} reaction={null} link={false} />
                      <div className="loc-person-main">
                        <div className="loc-person-title-line">
                          <button
                            type="button"
                            className="link loc-person-name"
                            onClick={() =>
                              person.who.kind === "player" ? onPlayer(person.who.id) : setNpcCard(person.who)
                            }
                            data-tip="Open player profile"
                          >
                            {person.name}
                          </button>
                          {person.injured && <span className="loc-person-flag is-warn">Injured</span>}
                        </div>
                        <div
                          className="loc-person-sub"
                          title={[person.short_role || person.role, person.doing].filter(Boolean).join(" · ")}
                        >
                          <span>{person.short_role || person.role}</span>
                          {person.doing && (
                            <>
                              <span aria-hidden="true">·</span>
                              <span>{person.doing}</span>
                            </>
                          )}
                        </div>
                      </div>
                      <span className="loc-person-flag is-muted">Away</span>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </div>
      </section>

      {/* Dialogs */}
      {!isPreview && visiting && (
        <VisitDialog
          onClose={() => setVisiting(false)}
          onGo={(club, meta) => {
            setVisiting(false);
            const mins = meta?.minutes ?? 60;
            const matchRisk = meta ? evaluateVisitClubRisk(view, meta.name, mins, meta.town) : null;
            moveGuard.guard({
              question: matchRisk ? matchRisk.title : meta ? `Visit ${meta.name}?` : "Visit another club?",
              detail: travelDetail(n.minute, mins),
              move: true,
              inPerson: view.in_person,
              matchRisk,
              onGoToMatch,
              run: () => run(() => agendaApi.visit(club)),
            });
          }}
          onBook={(club, date) => {
            setVisiting(false);
            setBooking({ kind: "trip", club, date });
          }}
        />
      )}

      {inviting && (
        <InviteHereDialog
          place={n.place}
          previewCandidates={previewCandidates}
          onClose={() => setInviting(false)}
          onInvite={(who) => {
            setInviting(false);
            if (isPreview) {
              onPreviewAction?.({ kind: "summon", who, place: n.place });
              return;
            }
            guardActivity("Inviting someone over (10 min)", 10, "Invite anyway", () =>
              run(() => agendaApi.summon(who, n.place)),
            );
          }}
        />
      )}

      {mapping && (
        <Suspense fallback={null}>
          <CityPage
            stamp={view}
            town={view.town}
            notice={activeNotice ?? null}
            error={error}
            travel={(city) => {
              const town = view.places.find((p) => p.place === "town");
              if (!city.away) {
                if (town) goTo(town);
                return;
              }
              moveGuard.guard({
                question: city.home ? `Travel home to ${city.name}?` : `Travel to ${city.name}?`,
                detail: travelDetail(n.minute, city.minutes),
                move: true,
                inPerson: view.in_person,
                matchRisk: evaluateVisitClubRisk(view, city.name, city.minutes, city.home ? view.home_town : city.name, "town"),
                onGoToMatch,
                run: () => run(() => cityApi.travel(city.club)),
              });
            }}
            goHome={
              away
                ? () => {
                    const home = view.places.find((p) => p.place === "home");
                    if (home) goTo(home);
                  }
                : null
            }
            talk={(who) => {
              const kind = talkKindFor(who);
              return kind && (() => setChat(kind));
            }}
            talking={!!chat}
            inviteFirst={mapping === "invite"}
            callOff={(entry) => run(() => agendaApi.cancel(entry))}
            answer={(id, yes) => run(() => cityApi.answer(id, yes))}
            onView={(v) => {
              setLiveView(v);
              onChange();
            }}
            run={(label, minutes, errand, done) =>
              guardActivity(`${label} (${duration(minutes)})`, minutes, "Do it anyway", () =>
                run(async () => {
                  const r = await cityApi.run(errand);
                  done?.(r.message);
                  return r;
                }),
              )
            }
            seeHome={(notice) => setAtHome({ notice })}
            onClose={() => setMapping(null)}
          />
        </Suspense>
      )}
      {atHome && (
        <Suspense fallback={null}>
          <HomePage notice={atHome.notice} onClose={() => setAtHome(null)} />
        </Suspense>
      )}
      {atDesk && (
        <Suspense fallback={null}>
          <HomePage
            office={(id) => {
              setAtDesk(false);
              if (id !== "door") onOffice?.(id);
            }}
            onClose={() => setAtDesk(false)}
          />
        </Suspense>
      )}
      {training && (
        <Suspense fallback={null}>
          <TrainingGround team={training} refresh={refresh} onClose={() => setTraining(undefined)} />
        </Suspense>
      )}
      {canteen && (
        <Suspense fallback={null}>
          <CanteenWindow
            refresh={refresh}
            onClose={() => setCanteen(false)}
            onChange={() => {
              agendaApi.view().then(setLiveView).catch(() => {});
              onChange();
            }}
          />
        </Suspense>
      )}

      {!isPreview && booking && (
        <BookDialog
          view={view}
          initial={booking}
          onClose={() => setBooking(null)}
          onBooked={(v, m, start) => {
            setLiveView(v);
            setNote(m);
            setBooking(null);
            onChange();
            const e = start !== undefined ? v.today.find((x) => x.id === start) : undefined;
            if (e) hold(e);
          }}
        />
      )}

      {!isPreview && meeting !== null && (
        <ChatDialog
          kind={meetingPress ? { kind: "press", fixture: null } : { kind: "team" }}
          resumeId={meeting}
          onClose={() => {
            setMeeting(null);
            agendaApi.view().then(setLiveView).catch(() => {});
            onChange();
          }}
        />
      )}

      {moveGuard.dialog}

      {!isPreview && chat && (
        <ChatDialog
          kind={chat}
          onClose={() => {
            setChat(null);
            onChange();
          }}
        />
      )}

      {report && <ReportDialog title={report.title} report={report.report} onClose={() => setReport(null)} />}
      {!isPreview && npcCard && <NpcCardDialog who={npcCard} onClose={() => setNpcCard(null)} onContact={(k) => setChat(k)} />}
    </div>
  );
}

function LocationPersonRow({
  person,
  isPreview,
  onPlayer,
  onProfile,
  onContact,
}: {
  person: PersonHere;
  isPreview: boolean;
  onPlayer: (id: number) => void;
  onProfile: () => void;
  onContact: (kind: TalkKind) => void;
}) {
  const { name, role, short_role, doing, injured, walk_in, spoken, who } = person;
  const talk = talkKindFor(who);

  const nameButton = (
    <button
      type="button"
      className="link loc-person-name"
      onClick={() => (who.kind === "player" ? onPlayer(who.id) : onProfile())}
      data-tip={who.kind === "player" ? "Open player profile" : "Open profile"}
    >
      {name}
    </button>
  );

  return (
    <li className={`loc-person-row ${walk_in ? "is-walk-in" : ""} ${spoken ? "is-spoken" : ""}`}>
      <ChatFace who={who} name={name} size={34} reaction={null} link={false} />
      <div className="loc-person-main">
        <div className="loc-person-title-line">
          {isPreview ? (
            nameButton
          ) : (
            <HoverCard
              card={() => (
                <EntityCardView
                  kind={who.kind === "user" ? "player" : who.kind}
                  id={who.kind === "user" ? 0 : who.id}
                  fallback={{ title: name, detail: role }}
                />
              )}
            >
              {nameButton}
            </HoverCard>
          )}
          {walk_in && <span className="loc-person-flag is-accent">Waiting</span>}
          {injured && <span className="loc-person-flag is-warn">Injured</span>}
          {spoken && <span className="loc-person-flag is-muted">Spoken</span>}
        </div>
        <div className="loc-person-sub" title={[short_role || role, doing].filter(Boolean).join(" · ")}>
          <span>{short_role || role}</span>
          {doing && (
            <>
              <span aria-hidden="true">·</span>
              <span>{doing}</span>
            </>
          )}
        </div>
      </div>

      <button
        type="button"
        className="secondary small loc-talk-btn"
        disabled={!talk}
        aria-label={`Talk to ${name}`}
        onClick={() => talk && onContact(talk)}
        data-tip={
          talk
            ? `Talk to ${name.split(" ")[0]} face to face: 30 minutes, half when it starts and half when you end it`
            : "Not reachable in person"
        }
      >
        Talk
      </button>
    </li>
  );
}

function InviteHereDialog({
  place,
  previewCandidates,
  onClose,
  onInvite,
}: {
  place: Place;
  previewCandidates?: Candidate[];
  onClose: () => void;
  onInvite: (who: Who) => void;
}) {
  const [list, setList] = useState<Candidate[]>(previewCandidates ?? []);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(!previewCandidates);

  useEffect(() => {
    if (previewCandidates) {
      setList(previewCandidates);
      setLoading(false);
      return;
    }
    agendaApi
      .summonCandidates()
      .then((c) => {
        setList(c);
        setLoading(false);
      })
      .catch(() => {
        setList([]);
        setLoading(false);
      });
  }, [previewCandidates]);

  const shown = useMemo(() => {
    const f = filter.trim().toLowerCase();
    return f ? list.filter((c) => c.name.toLowerCase().includes(f) || c.role.toLowerCase().includes(f)) : list;
  }, [list, filter]);

  return (
    <Modal
      title={`Invite to the ${PLACE_TITLE[place].toLowerCase()}`}
      onClose={onClose}
      footer={
        <button type="button" className="secondary" onClick={onClose}>
          Close
        </button>
      }
    >
      <p className="small muted">
        {`Call a club staff member, player, agent or reporter over to the ${PLACE_TITLE[place].toLowerCase()} for a face-to-face chat (takes 10 min).`}
      </p>
      <input placeholder="Search by name or role…" value={filter} onChange={(e) => setFilter(e.target.value)} />
      <div className="travel-list">
        {loading && <p className="small muted">Loading…</p>}
        {!loading &&
          shown.map((c) => (
            <button key={whoKey(c.who)} type="button" className="travel-row" onClick={() => onInvite(c.who)}>
              <span>
                <strong>{c.name}</strong> <span className="small muted">{c.role}</span>
              </span>
              <span className="small">Invite</span>
            </button>
          ))}
        {!loading && shown.length === 0 && <p className="small muted">Nobody available to invite right now.</p>}
      </div>
    </Modal>
  );
}
