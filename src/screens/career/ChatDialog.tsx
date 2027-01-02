import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { listen } from "@tauri-apps/api/event";
import { api, money } from "../../api";
import type { Approach, FilmMomentRef, MatchFilmView, PressAsk, ScreenContext, ScreenCue, SuggestedOffer, SuggestedTactic, TalkKind, TalkView, Turn } from "../../types";
import type { Topic } from "../../agenda/types";
import { agendaApi } from "../../agenda/api";
import {
  SUMMON_MINUTES,
  canSwitchTalkToPhone,
  evaluateActivityRisk,
  evaluatePostActionAlert,
  evaluateTalkFinishRisk,
  evaluateTalkStartRisk,
  isTimedTalkStart,
  type ScheduleRisk,
} from "../../agenda/matchdayGuard";
import Modal from "../../ui/Modal";
import { isTopBackdrop, nextModalZ } from "../../ui/modalStack";
import { useGameNav } from "../../ui/GameNav";
import { usePrefs } from "../../ui/prefs";
import { commsApi, METHOD_LABEL, PLACE_LABEL, SUBJECT_LABEL } from "../../comms/api";
import type { Action, ActionDef, Opening } from "../../comms/types";
import MentionInput, { type DraftFill } from "../../comms/MentionInput";
import MentionText from "../../comms/MentionText";
import { addNamedInFull, nameKey, useNameIndex, whoByName } from "../../comms/names";
import ChatFace, { fromWarmth } from "../../ui/ChatFace";
import { EntityLink } from "../../ui/EntityCard";
import NegotiationDialog from "../../comms/NegotiationDialog";
import { endChat, parkChat } from "../../talk/openChats";
import "../../comms/comms.css";
import "../../talk/room.css";
import { PressHeadlines, PressRoom } from "../../talk/PressRoom";
import type { PressRoomHandle } from "../../talk/press3d/PressRoom3D";
import { PressHands } from "../../talk/PressHands";
import { PressGuestBar, PressSeat } from "../../talk/PressSeat";
import { PressLoading, PressWordsLoading } from "../../talk/PressLoading";
import { usePressFloor } from "../../talk/usePressFloor";
import { usePressView } from "../../talk/press3d/usePressView";
import { OFFICE_VIEW } from "../../office/office";
import { everybody, whoSits } from "../../office/visitors";
import { atDinner, RESTAURANT_VIEW } from "../../city/restaurant/dining";
import { useDining } from "../../city/restaurant/useDining";
import { atLunch, CANTEEN_VIEW } from "../../facilities/canteen/canteen";
import {
  describeSuggestedTactic,
  humanizeSnakeTokens,
  pressSuggestionsFor,
  resolveTurnSpeakerName,
  sameWho,
  shouldShowSpeakerLabel,
} from "../../talk/chatHelpers";
import { categoryBadge, highlightsForPlayer, highlightToFilmRef, stripLeadingMinute } from "../../talk/filmHelpers";
import type { Who } from "../../types";
import { bargeInNow, speakTurns, stop as stopVoice, useVoice } from "../../voice/player";
import { voiceApi, type VoiceConfig } from "../../voice/api";

const PressRoom3D = lazy(() => import("../../talk/press3d/PressRoom3D"));
const OfficeMeeting = lazy(() => import("../../office/OfficeMeeting"));
const RestaurantTalk = lazy(() => import("../../city/restaurant/RestaurantTalk"));
const CanteenTalk = lazy(() => import("../../facilities/canteen/CanteenTalk"));

type ScreenMode = "auto" | "ask" | "off";

const SCREEN_MODE_LABEL: Record<ScreenMode, string> = {
  auto: "Auto-show",
  ask: "Ask first",
  off: "Manual",
};

const SCREEN_MODE_TIP: Record<ScreenMode, string> = {
  auto: "NPCs automatically dock this chat and pull up Tactics, Training, Medical, Finances, Scouting, or Comparisons when illustrating a point (face-to-face & meetings). Click to switch to Ask first.",
  ask: "NPCs attach a clickable card when referring to a screen instead of switching automatically. Click to switch to Manual.",
  off: "Screens never switch automatically; cards stay clickable in the transcript. Click to re-enable Auto-show.",
};

const VOICE: Record<TalkView["voice"], string> = {
  classic: "Classic text",
  local: "AI on this PC",
  online: "AI online",
};

const NO_TURNS: Turn[] = [];
const TITLE: Record<TalkKind["kind"], string> = {
  press: "Press conference",
  agent: "Agent",
  player: "Player",
  staff: "Staff",
  owner: "Owner",
  team: "Team meeting",
  guardian: "Parent / Guardian",
  club_rep: "Club representative",
};

function describeSuggestedOffer(o: SuggestedOffer): string {
  if (o.loan) {
    const bits = [`Loan · ${o.loan_wage_pct}% wage`];
    if (o.fee > 0) bits.push(`${money(o.fee)} fee`);
    if (o.option_to_buy) bits.push(`${money(o.option_to_buy)} buy option`);
    return bits.join(" · ");
  }
  const bits = [money(o.fee)];
  bits.push(o.installments > 1 ? `${o.installments} yearly instalments` : "1 upfront payment");
  if (o.sell_on_pct > 0) bits.push(`${o.sell_on_pct}% sell-on`);
  if (o.buy_back_fee) bits.push(`${money(o.buy_back_fee)} buy-back`);
  return bits.join(" · ");
}

/**
 * A conversation with a player, staff member, the owner, an agent, the
 * squad or the press. Works with AI off. Mentions (@name), promises and
 * actions, contract talks, time off, and live side-by-side screen
 * collaboration all happen from here.
 */
export default function ChatDialog({
  kind,
  opening,
  resumeId,
  initialView,
  initialDocked,
  initialFilmMoment,
  initialDraft,
  hostedByCareer,
  onLiveChange,
  onClose,
}: {
  kind: TalkKind;
  opening?: Opening;
  resumeId?: number;
  initialView?: TalkView | null;
  initialDocked?: boolean;
  initialFilmMoment?: FilmMomentRef | null;
  initialDraft?: string | null;
  hostedByCareer?: boolean;
  onLiveChange?: () => void;
  onClose: (changed: boolean) => void;
}) {
  const nav = useGameNav();
  const [view, setView] = useState<TalkView | null>(initialView ?? null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [changed, setChanged] = useState(false);
  const [neg, setNeg] = useState<number | null>(null);
  const [leave, setLeave] = useState<ActionDef | null>(null);
  const [startRisk, setStartRisk] = useState<ScheduleRisk | null>(null);
  const [finishRisk, setFinishRisk] = useState<ScheduleRisk | null>(null);
  const [summonRisk, setSummonRisk] = useState<{ risk: ScheduleRisk; action: Action } | null>(null);
  const [days, setDays] = useState(3);
  const [docked, setDocked] = useState(!!initialDocked && kind.kind !== "press");
  const [dockSideOpen, setDockSideOpen] = useState(false);
  const [showCurrent, setShowCurrent] = useState(false);
  const [attachedFilm, setAttachedFilm] = useState<FilmMomentRef | null>(initialFilmMoment ?? null);
  const [filmPickerOpen, setFilmPickerOpen] = useState(false);
  const [filmView, setFilmView] = useState<MatchFilmView | null>(null);
  const [filmLoading, setFilmLoading] = useState(false);
  const [customMin, setCustomMin] = useState("");
  const [appliedTactics, setAppliedTactics] = useState<Set<number>>(() => new Set());
  const [applyingTactic, setApplyingTactic] = useState<number | null>(null);
  const initDraftApplied = useRef(false);

  useEffect(() => {
    setAppliedTactics(new Set());
  }, [view?.id]);

  const applyTacticCard = async (turnIdx: number, tactic: SuggestedTactic) => {
    if (applyingTactic !== null || appliedTactics.has(turnIdx)) return;
    setApplyingTactic(turnIdx);
    setError(null);
    try {
      const res = nav?.applySuggestedTactic
        ? await nav.applySuggestedTactic(view?.id ?? null, tactic)
        : await api.talkApplyTactic(view?.id ?? null, tactic);
      if (res.view) {
        setView(res.view);
      }
      setAppliedTactics((prev) => new Set(prev).add(turnIdx));
      setChanged(true);
      onLiveChange?.();
    } catch (e) {
      setError(String(e));
    } finally {
      setApplyingTactic(null);
    }
  };
  const [screenMode, setScreenMode] = useState<ScreenMode>(() => {
    try {
      const saved = localStorage.getItem("fsw.chat.screenMode");
      if (saved === "auto" || saved === "ask" || saved === "off") return saved;
    } catch {
      /* ignore */
    }
    return "auto";
  });
  const cycleScreenMode = () => {
    setScreenMode((cur) => {
      const next: ScreenMode = cur === "auto" ? "ask" : cur === "ask" ? "off" : "auto";
      try {
        localStorage.setItem("fsw.chat.screenMode", next);
      } catch {
        /* ignore */
      }
      return next;
    });
  };
  const [expanded, setExpanded] = useState(() => {
    try {
      return localStorage.getItem("fsw.chat.expanded") === "1";
    } catch {
      return false;
    }
  });
  const toggleExpand = () => {
    setExpanded((v) => {
      const next = !v;
      try {
        localStorage.setItem("fsw.chat.expanded", next ? "1" : "0");
      } catch {
        /* ignore */
      }
      return next;
    });
  };

  // Keep the career shell reflowed beside the docked conversation drawer.
  useEffect(() => {
    if (!nav?.setChatDockedLayout) return;
    nav.setChatDockedLayout(docked);
    return () => nav.setChatDockedLayout?.(false);
  }, [docked, nav?.setChatDockedLayout]);

  // A press conference has its room in 3D, or the list of reporters beside the words.
  const pressView = usePressView(kind.kind === "press");
  const pressRoom = useRef<PressRoomHandle>(null);
  const [roomReady, setRoomReady] = useState(false);
  // Somebody who comes to the office sits across the desk, or there are only the words. An old talk is only read.
  const [started, setStarted] = useState(false);
  if (view?.open && !started) setStarted(true);

  const end = useRef<HTMLDivElement>(null);
  // Track which turn index has already been checked for auto-showing a screen
  // so opening/resuming an existing talk never jumps unexpectedly.
  const handledShowTurn = useRef<number>(initialView ? initialView.turns.length - 1 : -1);
  // The voice: new lines are read aloud as they arrive (subtitles stay on screen).
  const [voiceCfg, setVoiceCfg] = useState<VoiceConfig | null>(null);
  const spoken = useRef<number | null>(resumeId !== undefined ? null : 0);
  const playing = useVoice();
  useEffect(() => {
    voiceApi.config().then(setVoiceCfg, () => setVoiceCfg(null));
    return () => stopVoice();
  }, []);
  useEffect(() => {
    if (!view) return;
    // Nobody says anything before the manager sits down.
    if (view.open && view.presser?.seating) return;
    const n = view.turns.length;
    // A talk picked up again: only lines from now on are read.
    if (spoken.current === null) spoken.current = n;
    if (n > spoken.current) {
      const from = spoken.current;
      spoken.current = n;
      if (voiceCfg && voiceCfg.engine !== "off") speakTurns(view.id, from, n);
    } else if (n < spoken.current) spoken.current = n;
  }, [view, voiceCfg]);
  const voiceOn = !!voiceCfg && voiceCfg.engine !== "off";
  const replayLine = (i: number) => {
    if (!view) return;
    stopVoice();
    speakTurns(view.id, i, i + 1);
  };

  const notifyScheduleIfOverdue = () => {
    if (!nav?.notify) return;
    agendaApi
      .view()
      .then((av) => {
        const alert = evaluatePostActionAlert(av);
        if (alert) nav.notify?.(alert);
      })
      .catch(() => {});
  };

  const startTalk = (o: Opening | null) => {
    setError(null);
    commsApi
      .open(kind, o)
      .then((v) => {
        handledShowTurn.current = v.turns.length - 1;
        setView(v);
        setChanged(true);
        if (v.timed) notifyScheduleIfOverdue();
      })
      .catch((e) => setError(String(e)));
  };

  useEffect(() => {
    if (initialView) return;
    if (resumeId !== undefined) {
      setError(null);
      api
        .talkGet(resumeId)
        .then((v) => {
          handledShowTurn.current = v.turns.length - 1;
          setView(v);
        })
        .catch((e) => setError(String(e)));
      return;
    }
    if (isTimedTalkStart(kind, opening ?? null)) {
      let alive = true;
      agendaApi
        .view()
        .then((av) => {
          if (!alive) return;
          const risk = evaluateTalkStartRisk(av, kind, opening ?? null);
          if (risk) {
            setStartRisk(risk);
          } else {
            startTalk(opening ?? null);
          }
        })
        .catch(() => {
          if (alive) startTalk(opening ?? null);
        });
      return () => {
        alive = false;
      };
    }
    startTalk(opening ?? null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /** Docks the chat beside the career workspace and opens the requested screen/profile/comparison. */
  const presentCue = (cue: ScreenCue) => {
    if (!nav?.presentFromChat) return;
    if (!hostedByCareer && view) {
      nav.presentFromChat({
        target: cue.target,
        handoff: { convId: view.id, kind, view },
      });
      // Release this child-mounted modal cleanly without parking or ending the conversation.
      onClose(changed);
      return;
    }
    setDocked(true);
    nav.presentFromChat({ target: cue.target });
  };

  const toggleDock = () => {
    if (kind.kind === "press") return;
    if (!docked && !hostedByCareer && nav?.presentFromChat && view) {
      nav.presentFromChat({
        handoff: { convId: view.id, kind, view },
      });
      onClose(changed);
      return;
    }
    setDocked((d) => !d);
  };

  // Auto-present a newly arrived NPC/meeting screen cue when Auto-show is on.
  useEffect(() => {
    if (!view) return;
    const lastIdx = view.turns.length - 1;
    if (lastIdx <= handledShowTurn.current) return;
    const prevIdx = handledShowTurn.current;
    handledShowTurn.current = lastIdx;
    if (kind.kind === "press" || screenMode !== "auto" || neg !== null || leave !== null) return;
    let latest: ScreenCue | null = null;
    for (let idx = prevIdx + 1; idx <= lastIdx; idx++) {
      const t = view.turns[idx];
      if (!t.user && t.show?.auto) latest = t.show;
    }
    if (latest) presentCue(latest);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view?.turns.length]);

  const [customSuggestions, setCustomSuggestions] = useState<import("../../types").SuggestedReply[] | null>(null);
  const [aiSuggesting, setAiSuggesting] = useState(false);
  const seenSuggestionsRef = useRef<string[]>([]);
  const suggestReqRef = useRef(0);

  // Reset AI-generated suggestions when a new turn arrives, the conversation changes,
  // or the pinned room member changes.
  const pinnedKey = view?.room?.pinned
    ? ("id" in view.room.pinned ? `${view.room.pinned.kind}:${view.room.pinned.id}` : view.room.pinned.kind)
    : "";
  useEffect(() => {
    suggestReqRef.current += 1;
    seenSuggestionsRef.current = [];
    setCustomSuggestions(null);
    setAiSuggesting(false);
  }, [view?.id, view?.turns.length, pinnedKey]);

  const fetchAiSuggestions = async () => {
    if (!view || aiSuggesting) return;
    const reqId = ++suggestReqRef.current;
    const shown =
      customSuggestions ??
      (view.presser ? pressSuggestionsFor(view.presser, view.suggested_replies) : (view.suggested_replies ?? []));
    const avoid = [...seenSuggestionsRef.current];
    for (const s of shown) {
      const t = s.text.trim();
      if (t && !avoid.includes(t)) avoid.push(t);
    }
    const cappedAvoid = avoid.slice(-9);
    seenSuggestionsRef.current = cappedAvoid;
    setAiSuggesting(true);
    setError(null);
    try {
      const list = await api.talkSuggestReplies(view.id, cappedAvoid);
      if (reqId !== suggestReqRef.current) return;
      if (list.length > 0) {
        setCustomSuggestions(list);
        const nextSeen = [...seenSuggestionsRef.current];
        for (const s of list) {
          const t = s.text.trim();
          if (t && !nextSeen.includes(t)) nextSeen.push(t);
        }
        seenSuggestionsRef.current = nextSeen.slice(-9);
      }
    } catch (e) {
      if (reqId === suggestReqRef.current) setError(String(e));
    } finally {
      if (reqId === suggestReqRef.current) setAiSuggesting(false);
    }
  };

  // A conversation that is over no longer needs picking up.
  useEffect(() => {
    if (view && !view.open) endChat(view.id);
  }, [view?.id, view?.open]);

  const backdrop = useRef<HTMLDivElement>(null);
  const [zIndex] = useState(() => nextModalZ());

  /** Leaving a press conference or a meeting under way asks first. */
  const [confirmLeave, setConfirmLeave] = useState(false);
  const walkAway = () => {
    const live = !!view?.open && (kind.kind === "press" || !!view?.room || kind.kind === "team");
    if (live) {
      setConfirmLeave(true);
      return;
    }
    leaveNow();
  };

  /** Whoever goes with questions still to come sees how the room takes it. */
  const walkOut = async () => {
    if (!stormsOut || !pressRoom.current) return;
    setBusy(true);
    setConfirmLeave(false);
    setConfirmEnd(false);
    await pressRoom.current.leave().catch(() => {});
  };

  /** Leaves the conversation where it is, so it can be picked up later. */
  const leaveNow = () => {
    if (view?.open && !press && !view.micro) {
      parkChat({ id: view.id, name: view.room?.title ?? view.with_name, kind, method: view.method, place: view.place });
    }
    // Press conferences and passing micro-encounters are not picked up later: closing ends them cleanly.
    if (view?.open && (press || view.micro)) {
      const out = walkOut();
      const close = () => void out.then(() => onClose(true));
      api.talkFinish(view.id).then(close, close);
      return;
    }
    onClose(changed);
  };

  // Escape triggers walkAway only when ChatDialog is the visually topmost modal.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (isTopBackdrop(backdrop.current)) walkAway();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });

  // Auto-park an open non-press chat when the user navigates to a full page (Club / Competition / Tab),
  // unless the conversation is intentionally docked side-by-side.
  useEffect(() => {
    const onPark = () => {
      if (kind.kind === "press" || docked) return;
      leaveNow();
    };
    window.addEventListener("fsw-park-chat", onPark);
    return () => window.removeEventListener("fsw-park-chat", onPark);
  });

  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [view?.turns.length, busy]);

  const [prefs] = usePrefs();
  const [userTone, setUserTone] = useState<"auto" | "calm" | "encouraging" | "assertive" | "cautious" | "passionate">("auto");
  const [langMsg, setLangMsg] = useState<string | null>(null);
  const [draft, setDraft] = useState<DraftFill | null>(null);
  const [bringInOpen, setBringInOpen] = useState(false);
  const [bringInFilter, setBringInFilter] = useState("");
  const [quickOpen, setQuickOpen] = useState(() => prefs.chatQuickReplies === "expanded");
  useEffect(() => {
    setQuickOpen(prefs.chatQuickReplies === "expanded");
  }, [prefs.chatQuickReplies]);
  const [streamText, setStreamText] = useState<string | null>(null);
  const [pendingUserTurn, setPendingUserTurn] = useState<string | null>(null);

  // Refresh live when background tasks finish (AI memory summaries, rewritten press headlines, Audit #5)
  // and render progressive spoken reply tokens while waiting on local/online LLMs (C1.14).
  useEffect(() => {
    const convId = view?.id;
    if (convId === undefined) return;
    let alive = true;
    const unlistenChanged = listen<number>("talk-changed", (ev) => {
      if (!alive || ev.payload !== convId) return;
      api.talkGet(convId).then((v) => {
        if (alive) setView(v);
      }).catch(() => {});
    });
    const unlistenStream = listen<{ id: number; text: string }>("talk-stream", (ev) => {
      if (!alive || ev.payload.id !== convId) return;
      setStreamText(ev.payload.text);
    });
    return () => {
      alive = false;
      unlistenChanged.then((fn) => fn()).catch(() => {});
      unlistenStream.then((fn) => fn()).catch(() => {});
    };
  }, [view?.id]);

  useEffect(() => {
    if (streamText || pendingUserTurn) end.current?.scrollIntoView({ block: "end" });
  }, [streamText, pendingUserTurn]);

  const fillDraft = (text: string, triggerMention = false) => {
    setDraft({ text, nonce: Date.now() + Math.random(), triggerMention });
  };

  const toggleConfidential = async () => {
    if (!view || busy || !view.open || kind.kind === "press" || view.micro) return;
    setBusy(true);
    setError(null);
    try {
      setView(await api.talkSetConfidential(view.id, !view.confidential));
      setChanged(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const bringIntoRoom = async (who: Who) => {
    if (!view || busy || !view.open) return;
    setBusy(true);
    setError(null);
    try {
      setView(await api.talkBringIn(view.id, who));
      setBringInOpen(false);
      setBringInFilter("");
      setChanged(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (initialDraft && !initDraftApplied.current && view?.open) {
      initDraftApplied.current = true;
      setDraft({ text: initialDraft, nonce: Date.now() + Math.random(), triggerMention: false });
    }
  }, [initialDraft, view?.open]);

  const toggleFilmPicker = async () => {
    const next = !filmPickerOpen;
    setFilmPickerOpen(next);
    if (next && !filmView && !filmLoading) {
      setFilmLoading(true);
      try {
        setFilmView(await api.matchFilmView(null));
      } catch {
        setFilmView(null);
      } finally {
        setFilmLoading(false);
      }
    }
  };

  /** The next words come from whoever sits beside the manager. */
  const [guestTurn, setGuestTurn] = useState(false);
  const say = async (words: string, approach: Approach | null, overrideTone?: string) => {
    if (!view || busy || (!words.trim() && !approach)) return;
    bargeInNow();
    setBusy(true);
    setStreamText(null);
    setPendingUserTurn(words.trim() || null);
    setError(null);
    const chosenTone = overrideTone ?? userTone;
    const toneToUse = chosenTone === "auto" ? null : chosenTone;
    const isPress = kind.kind === "press";
    let ctx: ScreenContext | null =
      !isPress && (docked || showCurrent) && nav?.activeScreenCtx
        ? { ...nav.activeScreenCtx, user_showing: showCurrent }
        : null;
    if (!isPress && attachedFilm) {
      ctx = {
        screen: nav?.activeScreenCtx?.screen ?? "match",
        ...(ctx ?? {}),
        film_moment: attachedFilm,
      };
    }
    try {
      setView(await api.talkSay(view.id, words, approach, isPress ? null : toneToUse, ctx));
      setChanged(true);
      setShowCurrent(false);
      setAttachedFilm(null);
      if (docked) onLiveChange?.();
    } catch (e) {
      setError(String(e));
    } finally {
      setStreamText(null);
      setPendingUserTurn(null);
      setBusy(false);
    }
  };

  const pickApproach = (a: Approach) => {
    if (!view || busy) return;
    const hasSubject = view.mentions.some((m) => m.kind === "player" || m.kind === "club");
    if (!hasSubject) {
      if (a === "ask_report") {
        fillDraft("Can you give me a report on @", true);
        return;
      }
      if (a === "scout_request") {
        fillDraft("Can you go scout @", true);
        return;
      }
      if (a === "challenge_rating") {
        fillDraft("Are you sure about your rating of @", true);
        return;
      }
    }
    say("", a);
  };

  /** Who asks next, while the hands are up. Null leaves it to the press officer. */
  const callOn = async (reporter: number | null) => {
    if (!view || busy) return;
    bargeInNow();
    setBusy(true);
    setError(null);
    try {
      setView(await api.pressCallOn(view.id, reporter));
      setChanged(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  /** The manager sits down, alone or with somebody. False when they say no. */
  const sitDown = async (who: Who | null) => {
    if (!view || busy) return false;
    setBusy(true);
    setError(null);
    try {
      setView(await api.pressSit(view.id, who));
      setChanged(true);
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  };

  /** Whoever sits beside the manager speaks. */
  const askGuest = async (ask: PressAsk) => {
    if (!view || busy) return;
    bargeInNow();
    setBusy(true);
    setGuestTurn(true);
    setStreamText(null);
    setError(null);
    try {
      setView(await api.pressGuestSpeak(view.id, ask));
      setChanged(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setStreamText(null);
      setGuestTurn(false);
      setBusy(false);
    }
  };

  const enrollLanguage = async () => {
    if (!view || busy) return;
    setBusy(true);
    setError(null);
    try {
      const msg = await api.languageCourseStart(view.with, null, true);
      setLangMsg(msg);
      setView(await api.talkGet(view.id));
      setChanged(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const act = async (action: Action) => {
    if (!view) return;
    setBusy(true);
    setError(null);
    try {
      const done = await commsApi.act(view.id, action);
      setView(done.conversation);
      setChanged(true);
      if (docked) onLiveChange?.();
      if (done.negotiation !== null) setNeg(done.negotiation);
      if (action.kind === "summon") notifyScheduleIfOverdue();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const pickAction = (d: ActionDef) => {
    if (d.popup === "leave") {
      setLeave(d);
      return;
    }
    if (d.action.kind === "negotiate" && view?.negotiation !== null && view?.negotiation !== undefined) {
      setNeg(view.negotiation);
      return;
    }
    if (d.action.kind === "summon") {
      void agendaApi
        .view()
        .then((av) => {
          const risk = evaluateActivityRisk(av, "Calling them over to meet in person (10 min)", SUMMON_MINUTES, "Summon anyway");
          if (risk) setSummonRisk({ risk, action: d.action });
          else void act(d.action);
        })
        .catch(() => void act(d.action));
      return;
    }
    void act(d.action);
  };

  /** Ending early asks first: a press conference with questions still to
   *  come looks like storming out, people who came with something to say
   *  feel unheard, and finishing a timed talk spends another 15–30 minutes. */
  const [confirmEnd, setConfirmEnd] = useState(false);
  const stormsOut = !!view?.open && !!view?.presser && view.presser.asked < view.presser.planned;
  const unheard = view?.open ? (view.unheard ?? []) : [];
  const askFinish = async () => {
    let risk: ScheduleRisk | null = null;
    if (view?.open && view.timed) {
      try {
        const av = await agendaApi.view();
        risk = evaluateTalkFinishRisk(av, true, meeting);
      } catch {
        /* ignore */
      }
    }
    setFinishRisk(risk);
    if (stormsOut || unheard.length > 0 || risk) {
      setConfirmEnd(true);
      return;
    }
    void finish();
  };

  /** Nothing came of leaving: the conference goes on, in a room that is built again. */
  const backInTheRoom = () => {
    if (!press) return;
    setBusy(false);
    pressView.again();
  };

  const finish = async () => {
    const wasTimed = !!view?.timed;
    const out = walkOut();
    if (view?.open) {
      try {
        setView(await api.talkFinish(view.id));
        setChanged(true);
        if (wasTimed) notifyScheduleIfOverdue();
      } catch (e) {
        backInTheRoom();
        setError(String(e));
        return;
      }
    }
    if (view) endChat(view.id);
    await out;
    onClose(true);
  };

  const cutShortFinish = async () => {
    const out = walkOut();
    if (view?.open) {
      try {
        setView(await api.talkWalkOut(view.id));
        setChanged(true);
      } catch (e) {
        backInTheRoom();
        setError(String(e));
        return;
      }
    }
    if (view) endChat(view.id);
    await out;
    onClose(true);
  };

  /** Raises an agenda item in a meeting. */
  const raise = async (t: Topic) => {
    if (!view) return;
    setBusy(true);
    setError(null);
    try {
      setView(await api.meetingRaise(view.id, t));
      setChanged(true);
      if (docked) onLiveChange?.();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const insist = () => {
    if (!view) return;
    startTalk({ method: view.method, subject: view.subject, urgent: true });
  };

  /** Picks (or clears) who to talk to in a meeting. */
  const focus = async (who: Who | null) => {
    if (!view?.room || busy) return;
    try {
      setView(await api.meetingFocus(view.id, who));
    } catch (e) {
      setError(String(e));
    }
  };

  const press = kind.kind === "press";
  const presser = view?.presser ?? null;
  const inRoom = press && pressView.view !== "text" && !startRisk;
  /** The manager has not sat down yet, so nothing has been said. */
  const seating = !!view?.open && !!presser?.seating;
  const turns = (seating ? undefined : view?.turns) ?? NO_TURNS;
  const guest = presser?.guest ?? null;
  const floor = usePressFloor({
    talk: view?.id,
    turns,
    presser: view?.open ? presser : null,
    aloud: voiceOn && !!voiceCfg?.press,
    held: busy || confirmEnd || confirmLeave,
    onTimeUp: () => void callOn(null),
  });
  const room = view?.room ?? null;
  const meeting = !!room || kind.kind === "team";
  const endTip = view?.timed ? (meeting ? "Ending it takes another 30 minutes." : "Ending it takes another 15 minutes.") : undefined;
  const patiencePct = view ? Math.max(0, Math.min(100, (view.patience / Math.max(1, view.patience_max)) * 100)) : 100;
  const promises = view?.log.filter((l) => l.kind === "promise" || l.kind === "action") ?? [];
  const notes = view?.log.filter((l) => l.kind === "info" || l.kind === "warning") ?? [];
  const nameIndex = useNameIndex();
  const preferredNames = useMemo(() => {
    const keys = new Set(view?.mentions.map((m) => nameKey(m.kind, m.id)));
    for (const who of [view?.with, ...(view?.room?.members.map((m) => m.who) ?? [])]) {
      if (who && who.kind !== "user") keys.add(nameKey(who.kind, who.id));
    }
    // Anyone named in full earlier in the chat: later, "Smith" means that Smith.
    return addNamedInFull(nameIndex, keys, view?.turns.map((t) => t.text) ?? []);
  }, [view, nameIndex]);

  /** Who said each line (null for the user and the room), for the faces. */
  const speakers = useMemo(() => {
    if (!view) return [];
    return view.turns.map((t): Who | null => {
      if (t.user) return { kind: "user" };
      if (t.speaker_who) return t.speaker_who;
      if (!t.speaker) return press && t.tone === "room" ? null : view.with;
      const plain = t.speaker.split(" · ")[0].trim();
      const reporter = view.presser?.reporters.find((r) => r.name === plain);
      if (reporter) return { kind: "journalist", id: reporter.id };
      const member = view.room?.members.find((m) => m.name === plain);
      if (member) return member.who;
      if (plain === view.with_name) return view.with;
      return whoByName(nameIndex, plain, preferredNames);
    });
  }, [view, press, nameIndex, preferredNames]);
  /** How each person took the last thing said to them, for the mood rings. */
  const lastMood = useMemo(() => {
    const out = new Map<string, number>();
    view?.turns.forEach((t, i) => {
      const w = speakers[i];
      if (!t.user && w && w.kind !== "user" && t.mood !== undefined && t.mood !== null) out.set(`${w.kind}:${w.id}`, t.mood);
    });
    return out;
  }, [view, speakers]);
  /** A line's ring: the reporter's warmth in the press room, else how they took it. */
  const ringFor = (t: TalkView["turns"][number], w: Who | null): number | null | undefined => {
    if (t.user || !w || w.kind === "user") return null;
    if (w.kind === "journalist" && presser) {
      const r = presser.reporters.find((x) => x.id === w.id);
      return r ? fromWarmth(r.warmth) : undefined;
    }
    return t.mood ?? undefined;
  };
  const moodOf = (w: Who): number | undefined => (w.kind === "user" ? undefined : lastMood.get(`${w.kind}:${w.id}`));
  const lunch = !!view && atLunch(view);
  const sits = view && started && !docked ? view : null;
  const dining = useDining(sits),
    dinner = sits && dining ? atDinner(sits, dining, moodOf) : [];
  /** Across the desk in the office, or at a table in the canteen or a restaurant. */
  const atDesk = sits ? (dinner.length ? dinner : (lunch ? everybody : whoSits)(sits, moodOf)) : [];
  const where = dinner.length ? "restaurant" : lunch ? "canteen" : "office";
  const officeView = usePressView(atDesk.length > 0, { restaurant: RESTAURANT_VIEW, canteen: CANTEEN_VIEW, office: OFFICE_VIEW }[where]);
  const Meeting = lunch ? CanteenTalk : OfficeMeeting;
  const inOffice = atDesk.length > 0 && officeView.view !== "text";
  /** What the picture of a meeting has to know. */
  const sitting = ({ id }: TalkView) => ({
    ...{ talk: id, people: atDesk, turns, speakers, saying: pendingUserTurn, busy, aloud: voiceOn },
    ...{ quality: officeView.quality, onLost: officeView.lost, onSlow: officeView.slow },
  });

  if (startRisk && !view) {
    const canPhone = canSwitchTalkToPhone(kind);
    return (
      <Modal
        title={startRisk.title}
        onClose={() => onClose(false)}
        footer={
          <>
            <button className="secondary" onClick={() => onClose(false)}>
              Cancel
            </button>
            <button
              className="secondary"
              onClick={() => {
                setStartRisk(null);
                startTalk(opening ?? null);
              }}
            >
              {startRisk.confirmLabel}
            </button>
            {canPhone && (
              <button
                className="secondary"
                onClick={() => {
                  setStartRisk(null);
                  startTalk({
                    method: "phone",
                    subject: opening?.subject ?? "general",
                    urgent: opening?.urgent ?? false,
                  });
                }}
              >
                Call by phone instead (0 min)
              </button>
            )}
            {nav?.proceedSchedule && (
              <button
                onClick={() => {
                  setStartRisk(null);
                  onClose(false);
                  nav.proceedSchedule?.();
                }}
              >
                {startRisk.goNowLabel}
              </button>
            )}
          </>
        }
      >
        <div className={`matchday-risk-box is-${startRisk.severity}`} role="alert">
          <p>{startRisk.body}</p>
          {startRisk.secondaryConflicts.length > 0 && (
            <ul className="schedule-risk-more small">
              {startRisk.secondaryConflicts.map((item, idx) => (
                <li key={idx}>Also affected: {item}</li>
              ))}
            </ul>
          )}
        </div>
        {canPhone && (
          <p className="small muted">A quick phone call takes 0 minutes and will not delay your schedule.</p>
        )}
      </Modal>
    );
  }

  return createPortal(
    <div
      ref={backdrop}
      className={`modal-backdrop chat-backdrop ${docked ? "docked" : ""}`}
      style={{ zIndex }}
      onMouseDown={(e) => !docked && e.target === e.currentTarget && walkAway()}
    >
      <div className={`modal huge chat chat2 ${expanded && !docked ? "expanded" : ""} ${docked ? "docked" : ""} ${docked && dockSideOpen ? "dock-side-open" : ""} ${inRoom || inOffice ? "with-press-room" : ""}`} role="dialog" aria-label="Conversation">
        {inRoom && (
          <div className="press-stage" aria-busy={!roomReady}>
            <Suspense>
              {view && presser && pressView.view === "room" && (
                <PressRoom3D
                  // Somebody beside the manager changes the table, so the room is set up for them.
                  key={`${pressView.round} ${guest?.name ?? ""}`}
                  talk={view.id}
                  turns={turns}
                  presser={presser}
                  open={view.open}
                  busy={busy}
                  saying={pendingUserTurn}
                  aloud={voiceOn && !!voiceCfg?.press}
                  quality={pressView.quality}
                  hands={floor.hands}
                  onPickReporter={callOn}
                  onLook={floor.look}
                  onReady={setRoomReady}
                  onLost={pressView.lost}
                  onSlow={pressView.slow}
                  handle={pressRoom}
                />
              )}
            </Suspense>
            <PressLoading
              text={view ? (guest ? `${guest.name} takes a seat beside you…` : "The reporters take their seats…") : error ? "The press conference can't start." : "The press officer calls the reporters in…"}
              done={roomReady}
              stopped={!view && !!error}
            />
          </div>
        )}
        {view && inOffice && (
          <div className="press-stage">
            <Suspense>
              {officeView.view === "room" && (where === "restaurant" && dining ? <RestaurantTalk {...sitting(view)} dining={dining} /> : <Meeting {...sitting(view)} />)}
            </Suspense>
          </div>
        )}
        <div className="modal-controls">
          {atDesk.length > 0 && officeView.view && (
            <div className="seg press-view" role="group" aria-label="How to show the meeting">
              <button type="button" className={inOffice ? "on" : ""} aria-pressed={inOffice} onClick={() => officeView.show("room")}>
                3D {where}
              </button>
              <button type="button" className={inOffice ? "" : "on"} aria-pressed={!inOffice} onClick={() => officeView.show("text")} title="Only the words. Easier on a slower PC.">
                Text
              </button>
            </div>
          )}
          {press && pressView.view && (
            <div className="seg press-view" role="group" aria-label="How to show the press conference">
              <button type="button" className={inRoom ? "on" : ""} aria-pressed={inRoom} disabled={busy} onClick={() => pressView.show("room")}>
                3D room
              </button>
              <button type="button" className={inRoom ? "" : "on"} aria-pressed={!inRoom} disabled={busy} onClick={() => pressView.show("text")} title="Only the words and a list of the reporters. Easier on a slower PC.">
                Text
              </button>
            </div>
          )}
          {!press && nav?.presentFromChat && (
            <>
              <button
                type="button"
                className={`modal-ctrl chat-mode-btn mode-${screenMode}`}
                onClick={cycleScreenMode}
                data-tip={SCREEN_MODE_TIP[screenMode]}
                aria-label={`NPC screen switching: ${SCREEN_MODE_LABEL[screenMode]}`}
              >
                {SCREEN_MODE_LABEL[screenMode]}
              </button>
              <button
                type="button"
                className={`modal-ctrl modal-dock ${docked ? "active" : ""}`}
                onClick={toggleDock}
                aria-label={docked ? "Center conversation window" : "Dock conversation beside screen"}
                title={docked ? "Center conversation window" : "Dock conversation beside screen (edit Tactics, Training, or browse live while talking)"}
              >
                {docked ? (
                  <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <rect x="2.5" y="3" width="11" height="10" rx="1.5" />
                  </svg>
                ) : (
                  <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" />
                    <path d="M9.5 2.5v11" />
                  </svg>
                )}
              </button>
            </>
          )}
          {!docked && (
            <button
              type="button"
              className="modal-ctrl modal-expand"
              onClick={toggleExpand}
              aria-label={expanded ? "Restore chat size" : "Expand chat window"}
              title={expanded ? "Restore chat size" : "Expand chat window"}
            >
              {expanded ? (
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M6 2v4H2M10 14v-4h4M2 6l4-4M14 10l-4 4" />
                </svg>
              ) : (
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M10 2h4v4M6 14H2v-4M14 2l-4.5 4.5M2 14l4.5-4.5" />
                </svg>
              )}
            </button>
          )}
          <button type="button" className="modal-ctrl close" onClick={walkAway} aria-label="Close" title="Close">
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" aria-hidden="true">
              <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" />
            </svg>
          </button>
        </div>
        <div className="chat-main">
          <header>
            <span className="muted small">
              {room ? "Meeting" : TITLE[kind.kind]}
              {view && !press && (
                <>
                  {" "}
                  · {METHOD_LABEL[view.method]}
                  {view.method !== "phone" && <> · {PLACE_LABEL[view.place]}</>}
                  {view.subject !== "general" && <> · {SUBJECT_LABEL[view.subject]}</>}
                  {view.urgent && <span className="tag warn">Urgent</span>}
                </>
              )}
            </span>
            <div className="chat-who">
              {view && !room && !press && view.with.kind !== "user" && <ChatFace who={view.with} name={view.with_name} size={docked ? 36 : 46} reaction={moodOf(view.with)} />}
              <h2>
                {press && presser ? (
                  presser.occasion.toLowerCase() === "press conference" ? "Press room" : presser.occasion
                ) : room || press || !view || view.with.kind === "user" ? (
                  (room?.title ?? view?.with_name ?? (press ? "Press room" : "…"))
                ) : (
                  <EntityLink kind={view.with.kind} id={view.with.id}>
                    {view.with_name}
                  </EntityLink>
                )}
              </h2>
            </div>
            <div className="row tight wrap chat-meta-row">
              {view && (
                <span className="muted small">
                  {presser
                    ? `${presser.reporters.length} reporters${!view.open ? "" : seating ? " · It starts when you sit down" : floor.gap ? " · Nobody has the floor" : ` · Floor: ${view.with_name}`}`
                    : view.with_role}
                </span>
              )}
              {view && <span className={`tag voice-${view.voice}`}>{VOICE[view.voice]}</span>}
              {view && view.resolution && view.resolution !== "none" && (
                <span
                  className={`tag res-pill res-${view.resolution}`}
                  data-tip={
                    view.resolution === "settled"
                      ? "The main issue behind this talk has been resolved — safe to wrap up."
                      : view.resolution === "deferred"
                        ? "Agreed to revisit this topic later."
                        : "The main issue or request is still open."
                  }
                >
                  {view.resolution === "settled" ? "✓ " : view.resolution === "deferred" ? "◔ " : "• "}
                  {view.resolution_note ? `${view.resolution_note}: ` : ""}
                  {capital(view.resolution)}
                </span>
              )}
              {view && view.open && !press && !view.micro && (
                <button
                  type="button"
                  className={`chip-toggle ${view.confidential ? "active" : ""}`}
                  disabled={busy}
                  onClick={toggleConfidential}
                  data-tip={
                    view.confidential
                      ? "Marked private — you asked them to keep this between you (discreet people honour it; gossips or angry players may still leak)."
                      : "Ask to keep this conversation private / off the record."
                  }
                >
                  {view.confidential ? "🔒 Private" : "🔓 Keep private"}
                </button>
              )}
              {view && view.open && !press && !view.micro && (view.bring_in?.length ?? 0) > 0 && (
                <button
                  type="button"
                  className={`chip-toggle ${bringInOpen ? "active" : ""}`}
                  disabled={busy}
                  onClick={() => setBringInOpen((o) => !o)}
                  data-tip="Pull another club staff member or player straight into this conversation without closing it."
                >
                  + Bring in
                </button>
              )}
            </div>
            {bringInOpen && view && (view.bring_in?.length ?? 0) > 0 && (
              <div className="bring-in-popover">
                <div className="bring-in-head">
                  <input
                    className="small"
                    placeholder="Find staff or player to pull in…"
                    value={bringInFilter}
                    onChange={(e) => setBringInFilter(e.target.value)}
                    autoFocus
                  />
                  <button type="button" className="link small" onClick={() => setBringInOpen(false)}>
                    Close
                  </button>
                </div>
                <div className="bring-in-list">
                  {view.bring_in!
                    .filter((c) => {
                      const q = bringInFilter.trim().toLowerCase();
                      return !q || c.name.toLowerCase().includes(q) || c.role.toLowerCase().includes(q);
                    })
                    .slice(0, 10)
                    .map((c) => (
                      <button
                        key={`${c.who.kind}-${"id" in c.who ? c.who.id : 0}`}
                        type="button"
                        className="bring-in-item"
                        disabled={busy}
                        onClick={() => bringIntoRoom(c.who)}
                      >
                        <span>
                          <strong>{c.name}</strong> <span className="small muted">{c.role}</span>
                        </span>
                        <span className="tag">{c.group}</span>
                      </button>
                    ))}
                </div>
              </div>
            )}
            {view && !presser && !press && (
              view.meter ? (
                <div className={`patience-top meter-mode-${view.meter.mode} meter-tone-${view.meter.tone}`} data-tip={view.meter.tip}>
                  <span className="label">{view.meter.label}</span>
                  {view.meter.fill_pct !== null ? (
                    <div className="meter patience">
                      <div
                        style={{ width: `${Math.max(4, Math.min(100, view.meter.fill_pct))}%` }}
                        className={view.meter.tone === "bad" ? "out" : view.meter.tone === "warn" ? "low" : "ok"}
                      />
                    </div>
                  ) : (
                    <span className="meter-spacer small muted">
                      {view.meter.mode === "working" ? "No timer — collaborate freely" : "Brief word in passing"}
                    </span>
                  )}
                  <span className={`state tone-text-${view.meter.tone}`}>{view.meter.state}</span>
                </div>
              ) : (
                <div className="patience-top">
                  <span className="label">{room ? "Room mood" : "Reception"}</span>
                  <div className="meter patience">
                    <div style={{ width: `${patiencePct}%` }} className={patiencePct > 50 ? "ok" : patiencePct > 20 ? "low" : "out"} />
                  </div>
                  <span className={`state ${view.strain > 0 ? "warn-text" : "muted"}`}>
                    {view.open ? (view.strain > 0 ? capital(view.state ?? "Wants to wrap up") : "Listening") : "Finished"}
                  </span>
                </div>
              )
            )}
            {presser && !seating && (
              <div className="patience-top press-top">
                <span className="label">
                  Question {Math.min(presser.asked, presser.planned)} of {presser.planned}
                  {presser.follow_ups > 0 && <span className="muted"> + {presser.follow_ups} follow-up{presser.follow_ups === 1 ? "" : "s"}</span>}
                </span>
                <div className="meter heat" data-tip="The room's temperature. Dodging and bold lines heat it up; a joke or a fair answer cools it.">
                  <div style={{ width: `${((presser.heat + 10) / 20) * 100}%` }} className={presser.heat >= 3 ? "out" : presser.heat >= -1 ? "low" : "ok"} />
                </div>
                <span className="state">{pressMood(presser.heat)}</span>
              </div>
            )}
          </header>
          {atDesk.length > 0 && officeView.trouble && (
            <p className="muted small press-trouble">
              {officeView.trouble === "lost" ? `The ${where} can't be shown in 3D right now, so these are only the words.` : `The 3D ${where} runs slowly on this PC.`}
              {officeView.trouble === "slow" && (
                <button type="button" className="secondary small" onClick={() => officeView.show("text")}>
                  Only the words
                </button>
              )}
            </p>
          )}
          {press && pressView.trouble && (
            <p className="muted small press-trouble">
              {pressView.trouble === "lost" ? "The 3D room can't be shown right now, so this is the text screen." : "The 3D room runs slowly on this PC."}
              {pressView.trouble === "slow" && (
                <button type="button" className="secondary small" onClick={() => pressView.show("text")}>
                  Use the text screen
                </button>
              )}
            </p>
          )}
          {docked && !press && nav && (
            <div className="chat-dock-bar">
              <span className="chat-dock-live small" title="Live screen visible beside this conversation — edits to Tactics or Training are noticed automatically">
                <span className="dock-dot" aria-hidden="true" />
                {nav.activeScreenLabel ?? "Workspace"}
              </span>
              <div className="chat-dock-actions">
                {view?.open && (
                  <button
                    type="button"
                    className={`secondary small chat-show-btn ${showCurrent ? "active" : ""}`}
                    onClick={() => setShowCurrent((v) => !v)}
                    data-tip={
                      showCurrent
                        ? "Attached: your next reply will explicitly point out what is currently on screen (click to cancel)."
                        : `Point to ${nav.activeScreenLabel ?? "this screen"} on your next reply so ${view.with_name} reacts directly to what you are showing them.`
                    }
                  >
                    {showCurrent ? "✓ Showing on next reply" : "Show screen"}
                  </button>
                )}
                {nav.chatReturnLabel && nav.returnFromChat && (
                  <button
                    type="button"
                    className="link small"
                    onClick={() => nav.returnFromChat?.()}
                    title={`Return to ${nav.chatReturnLabel}`}
                  >
                    ↩ {nav.chatReturnLabel}
                  </button>
                )}
                <button
                  type="button"
                  className={`secondary small ${dockSideOpen ? "active" : ""}`}
                  onClick={() => setDockSideOpen((o) => !o)}
                  title="Toggle room, agenda, promises and actions"
                >
                  {dockSideOpen ? "Hide panel" : "Details"}
                </button>
              </div>
            </div>
          )}
          {view?.language_note && (
            <div className={`lang-banner lang-${view.language_status ?? "limited"}`}>
              <span className="small">{view.language_note}</span>
              {view.language_course ? (
                <span className="tag">{view.language_course}</span>
              ) : (
                view.open &&
                (view.with.kind === "player" || view.with.kind === "staff") && (
                  <button type="button" className="secondary small" disabled={busy} onClick={enrollLanguage}>
                    Send on club language class (£600/wk)
                  </button>
                )
              )}
            </div>
          )}
          {langMsg && <p className="small muted">{langMsg}</p>}
          {seating ? (
            <PressSeat talk={view.id} busy={busy} onSit={sitDown} />
          ) : (
          <div className="transcript">
            {press && !view && !error && <PressWordsLoading />}
            {view && turns.map((t, i) => {
              if (t.tone === "room" && !t.speaker) {
                const isPressRosterLine = Boolean(view?.presser) && t.text.includes("reporters are in:");
                return (
                  <div key={i} className="turn stage">
                    <span className="stage-text">
                      {isPressRosterLine ? t.text : <MentionText text={t.text} preferred={preferredNames} />}
                    </span>
                    {t.show && nav?.presentFromChat && (
                      <button
                        type="button"
                        className="turn-show-card"
                        onClick={() => presentCue(t.show!)}
                        title={`Open ${t.show.label} beside this conversation`}
                      >
                        <span className="turn-show-icon" aria-hidden="true">📋</span>
                        <span className="turn-show-body">
                          <strong>{t.show.label}</strong>
                          {t.show.reason && <span className="small muted">{t.show.reason}</span>}
                        </span>
                        <span className="turn-show-cta">{docked ? "View" : "Dock & view"} →</span>
                      </button>
                    )}
                  </div>
                );
              }
              const speakerCtx = { withName: view.with_name, userName: view.user_name };
              const speakerDisplay = resolveTurnSpeakerName(t, speakerCtx);
              const showSpeaker = shouldShowSpeakerLabel(view.turns, i, speakerCtx);
              const spkWho = t.speaker_who;
              const matchedMember =
                spkWho && spkWho.kind !== "user"
                  ? view.room?.members.find((m) => m.who.kind !== "user" && m.who.kind === spkWho.kind && m.who.id === spkWho.id)
                  : undefined;
              const faceName = t.user
                ? (view.user_name?.trim() || "You")
                : (t.speaker?.split(" · ")[0] ?? matchedMember?.name ?? (speakers[i] ? view.with_name : "The room"));
              const tacticApplied = appliedTactics.has(i);
              const tacticBusy = applyingTactic === i;
              const spk = speakers[i] ?? null;
              const spkKey = spk ? ("id" in spk ? `${spk.kind}:${spk.id}` : spk.kind) : "none";
              const speakerParts = !t.user && t.speaker ? t.speaker.split(" · ") : null;
              return (
              <div key={i} className={`turn with-face ${t.user ? "me" : "them"} ${t.tone === "aside" || t.tone === "room" ? "aside" : ""} ${playing.conv === view.id && playing.turn === i ? "speaking-now" : ""}`}>
                <ChatFace key={spkKey} who={spk} name={faceName} size={t.tone === "aside" ? 28 : 34} reaction={ringFor(t, spk)} />
                <div className="turn-body">
                {showSpeaker && (
                  <div className="turn-speaker">
                    {speakerParts ? (
                      <>
                        <MentionText text={speakerParts[0]} preferred={preferredNames} />
                        {speakerParts.length > 1 && <span> · {speakerParts.slice(1).join(" · ")}</span>}
                      </>
                    ) : (
                      speakerDisplay
                    )}
                  </div>
                )}
                <div className="bubble">
                  {t.user && (t.addressed_to || t.speaker) && !t.text.trimStart().startsWith("@") && (
                    <span className="bubble-to">To {t.addressed_to ?? t.speaker}</span>
                  )}
                  {t.tone && t.tone !== "aside" && t.tone !== "room" && (() => {
                    const displayTone = t.tone === "normal" || t.tone === "neutral" ? "calm" : t.tone;
                    return (
                      <span className={`tone-pill tone-${displayTone}`} title={t.user ? `Your tone: ${displayTone}` : `Emotion / tone: ${displayTone}`}>
                        {displayTone}
                      </span>
                    );
                  })()}
                  {t.quote && (
                    <blockquote className="callback-quote">
                      <span className="callback-label">Previous quote</span>
                      “{t.quote}”
                    </blockquote>
                  )}
                  <MentionText text={t.text} preferred={preferredNames} />
                  {!t.user && t.by_ai && (
                    <span className="ai-mark" title="Worded by the AI">
                      AI
                    </span>
                  )}
                  {!t.user && voiceOn && (
                    <button type="button" className="link voice-replay" onClick={() => replayLine(i)} aria-label="Hear it again" data-tip="Hear it again">
                      ♪
                    </button>
                  )}
                </div>
                {t.show && nav?.presentFromChat && (
                  <button
                    type="button"
                    className={`turn-show-card ${t.user ? "from-me" : ""}`}
                    onClick={() => presentCue(t.show!)}
                    title={`Open ${t.show.label} beside this conversation`}
                  >
                    <span className="turn-show-icon" aria-hidden="true">{t.user ? "👁" : "📋"}</span>
                    <span className="turn-show-body">
                      <strong>{t.show.label}</strong>
                      {t.show.reason && <span className="small muted">{t.show.reason}</span>}
                    </span>
                    <span className="turn-show-cta">{docked ? "Open" : "Dock & open"} →</span>
                  </button>
                )}
                {t.suggested_offer && nav?.applySuggestedOffer && (
                  <button
                    type="button"
                    className="turn-show-card turn-offer-card"
                    onClick={() => {
                      if (!docked) toggleDock();
                      nav.applySuggestedOffer!(t.suggested_offer!);
                    }}
                    title="Populate the Transfer Room Offer Form with these terms"
                  >
                    <span className="turn-show-icon" aria-hidden="true">💼</span>
                    <span className="turn-show-body">
                      <strong>{t.suggested_offer.label ?? (t.suggested_offer.loan ? "Suggested loan terms" : "Suggested transfer offer")}</strong>
                      <span className="small muted">{describeSuggestedOffer(t.suggested_offer)}</span>
                    </span>
                    <span className="turn-show-cta">Load into Offer Form →</span>
                  </button>
                )}
                {t.suggested_tactic && (
                  <button
                    type="button"
                    className={`turn-show-card turn-tactic-card ${tacticApplied ? "applied" : ""}`}
                    disabled={tacticApplied || tacticBusy}
                    onClick={() => void applyTacticCard(i, t.suggested_tactic!)}
                    title="Apply this tactical change directly to your active club tactic"
                  >
                    <span className="turn-show-icon" aria-hidden="true">♟</span>
                    <span className="turn-show-body">
                      <strong>{t.suggested_tactic.label ?? "Suggested tactical change"}</strong>
                      <span className="small muted">{describeSuggestedTactic(t.suggested_tactic)}</span>
                    </span>
                    <span className="turn-show-cta">
                      {tacticApplied ? "Applied ✓" : tacticBusy ? "Applying…" : "Apply tactic →"}
                    </span>
                  </button>
                )}
                {t.note && <div className="turn-note"><MentionText text={humanizeSnakeTokens(t.note)} preferred={preferredNames} /></div>}
                {t.deltas && t.deltas.length > 0 && (
                  <div className="turn-deltas" aria-label="Reaction changes">
                    {t.deltas.map(([label, val], di) => {
                      const isAsking = label === "Asking %";
                      const good = isAsking ? val < 0 : val > 0;
                      const formatted = isAsking ? `${val > 0 ? `+${val}` : val}%` : `${val > 0 ? `+${val}` : val}`;
                      const why = t.delta_reasons?.[di];
                      return (
                        <span
                          key={di}
                          className={`turn-delta-pill ${good ? "pos" : "neg"}`}
                          data-tip={why || undefined}
                          title={why || undefined}
                        >
                          {label} {formatted}
                          {why && t.deltas!.length <= 2 && <span className="delta-why"> · {why}</span>}
                        </span>
                      );
                    })}
                  </div>
                )}
                </div>
              </div>
              );
            })}
            {presser && view && !view.open && <PressHeadlines presser={presser} />}
            {busy && pendingUserTurn && (
              <div className="turn with-face me pending-turn">
                <ChatFace who={{ kind: "user" }} name={view?.user_name?.trim() || "You"} size={34} reaction={null} />
                <div className="turn-body">
                  <div className="turn-speaker">{view?.user_name?.trim() || "You"}</div>
                  <div className="bubble">
                    {room?.pinned && !pendingUserTurn.trimStart().startsWith("@") && (
                      <span className="bubble-to">
                        To {room.members.find((m) => sameWho(m.who, room.pinned))?.name ?? view?.with_name}
                      </span>
                    )}
                    <MentionText text={pendingUserTurn} preferred={preferredNames} />
                  </div>
                </div>
              </div>
            )}
            {busy && (() => {
              const typingWho = room?.pinned ?? room?.last_speaker ?? view?.with ?? null;
              const typingName = (room && room.members.find((m) => sameWho(m.who, typingWho))?.name) || view?.with_name || "";
              const typingKey = typingWho ? ("id" in typingWho ? `${typingWho.kind}:${typingWho.id}` : typingWho.kind) : "none";
              return (
              <div className="turn them with-face">
                {view && !press && <ChatFace key={typingKey} who={typingWho} name={typingName} size={34} reaction={null} />}
                <div className="turn-body">
                  {view && !press && (
                    <div className="turn-speaker">
                      {typingName}
                    </div>
                  )}
                  <div className={`bubble ${streamText ? "streaming" : "muted typing"}`}>
                    {streamText ? (
                      <>
                        {streamText}
                        <span className="stream-caret" aria-hidden="true">▌</span>
                      </>
                    ) : (
                      <span className="thinking-cue">{guestTurn && guest ? `${guest.first} leans towards the microphone…` : thinkingCue(view)}</span>
                    )}
                  </div>
                </div>
              </div>
              );
            })()}
            <div ref={end} />
          </div>
          )}
          {(view?.ai_note || view?.tokens_per_sec) && (
            <p className="small muted spread">
              <span>{view?.ai_note ?? ""}</span>
              {view?.tokens_per_sec ? (
                <span className="tps-badge" title="LLM generation speed">
                  {view.tokens_per_sec.toFixed(1)} tok/s{view.prompt_tokens ? ` · ${view.prompt_tokens} prompt tok` : ""}
                </span>
              ) : null}
            </p>
          )}
          {error && <p className="error">{error}</p>}
          {seating ? null : view?.open && presser && floor.gap ? (
            <>
              <PressHands presser={presser} floor={floor} busy={busy} onCall={callOn} />
              <div className="row tight end">
                <button type="button" className="secondary" disabled={busy} onClick={askFinish} data-tip={endTip}>
                  End the conference
                </button>
              </div>
            </>
          ) : view?.open ? (
            <>
              {presser && guest && <PressGuestBar presser={presser} guest={guest} busy={busy} onAsk={(ask) => void askGuest(ask)} />}
              <div className={`quick-replies ${quickOpen ? "expanded" : "collapsed"}`}>
                <div className="quick-replies-head">
                  <button
                    type="button"
                    className="link small quick-toggle"
                    onClick={() => setQuickOpen((o) => !o)}
                    aria-expanded={quickOpen}
                  >
                    {quickOpen ? "▾" : "▸"} Quick replies & suggestions
                  </button>
                  <div className="row tight">
                    {!press && (kind.kind === "player" || !!room) && (
                      <button
                        type="button"
                        className={`secondary small ${filmPickerOpen || attachedFilm ? "active" : ""}`}
                        disabled={busy}
                        onClick={toggleFilmPicker}
                        title="Attach a specific minute or Coach's Tape clip from the last match"
                      >
                        🎞 {attachedFilm ? `Tape ${attachedFilm.minute}'` : "Attach tape"}
                      </button>
                    )}
                    <button
                      type="button"
                      className="secondary small"
                      disabled={busy || aiSuggesting}
                      onClick={() => {
                        setQuickOpen(true);
                        fetchAiSuggestions();
                      }}
                      title="Generate 3 custom tone-tagged replies tailored to the last message"
                    >
                      {aiSuggesting ? "Thinking…" : "✨ AI Suggest"}
                    </button>
                  </div>
                </div>
                {filmPickerOpen && !press && (
                  <div className="film-picker-pop">
                    <div className="row spread">
                      <strong className="small">
                        Film Room Tape{filmView?.opponent ? ` · vs ${filmView.opponent} (${filmView.score})` : ""}
                      </strong>
                      {filmView && (
                        <span className="small muted" title="Manager film-room credibility">
                          {filmView.credibility_label}
                        </span>
                      )}
                    </div>
                    {filmLoading ? (
                      <p className="small muted">Loading last match tape…</p>
                    ) : (
                      <>
                        {(() => {
                          const pid = kind.kind === "player" ? kind.player : 0;
                          const items = highlightsForPlayer(filmView, pid);
                          if (items.length === 0) {
                            return <p className="small muted">No auto-flagged clips from the last match — type any minute below to pull that moment.</p>;
                          }
                          return (
                            <div className="film-picker-list">
                              {items.map((h, idx) => {
                                const badge = categoryBadge(h.category);
                                return (
                                  <button
                                    key={idx}
                                    type="button"
                                    className="film-picker-item"
                                    onClick={() => {
                                      setAttachedFilm(highlightToFilmRef(h));
                                      fillDraft(h.starter_question);
                                      setFilmPickerOpen(false);
                                    }}
                                  >
                                    <span className={`tag ${badge.tone}`}>{h.minute}'</span>
                                    <span className="film-picker-text">
                                      <strong>{stripLeadingMinute(h.title, h.minute)}</strong>
                                      <span className="small muted">{h.detail}</span>
                                    </span>
                                  </button>
                                );
                              })}
                            </div>
                          );
                        })()}
                        <div className="film-picker-custom">
                          <input
                            type="number"
                            min={1}
                            max={120}
                            placeholder="Any minute (e.g. 16)"
                            value={customMin}
                            onChange={(e) => setCustomMin(e.target.value)}
                          />
                          <button
                            type="button"
                            className="secondary small"
                            disabled={!customMin || Number(customMin) < 1}
                            onClick={() => {
                              const m = Math.max(1, Math.min(120, Math.round(Number(customMin))));
                              setAttachedFilm({
                                fixture_id: filmView?.fixture_id ?? null,
                                minute: m,
                                actor_id: kind.kind === "player" ? kind.player : null,
                                label: `Minute ${m}'`,
                                summary: `Minute ${m}' review`,
                              });
                              setFilmPickerOpen(false);
                              setCustomMin("");
                            }}
                          >
                            Pin minute
                          </button>
                        </div>
                      </>
                    )}
                  </div>
                )}
                {quickOpen && (
                  <div className="quick-replies-body">
                    <div className="row wrap tight">
                      {view.approaches
                        .filter(([a]) => a !== "goodbye" && a !== "other")
                        .map(([a, label]) => (
                          <button key={a} type="button" className="secondary small" disabled={busy} onClick={() => pickApproach(a)}>
                            {label}
                          </button>
                        ))}
                    </div>
                    {(() => {
                      const activeSuggestions =
                        customSuggestions ??
                        (presser ? pressSuggestionsFor(presser, view.suggested_replies) : (view.suggested_replies ?? []));
                      if (activeSuggestions.length === 0) return null;
                      return (
                        <div className="suggestions-bar">
                          {activeSuggestions.map((s, idx) => (
                            <span key={idx} className={`suggestion-group ${s.tone === userTone ? "match" : ""}`}>
                              <button
                                type="button"
                                className="suggestion-chip"
                                disabled={busy}
                                onClick={() => {
                                  if (["calm", "encouraging", "assertive", "cautious", "passionate"].includes(s.tone)) {
                                    setUserTone(s.tone as typeof userTone);
                                  }
                                  fillDraft(s.text);
                                }}
                                title="Click to edit in the box before sending"
                              >
                                <span className={`tone-pill tone-${s.tone}`}>{s.tone}</span> {s.text}
                              </button>
                              <button
                                type="button"
                                className="suggestion-send"
                                disabled={busy}
                                onClick={() => say(s.text, null, s.tone)}
                                title={`Send now with ${s.tone} tone`}
                                aria-label="Send suggestion immediately"
                              >
                                ➤
                              </button>
                            </span>
                          ))}
                        </div>
                      );
                    })()}
                  </div>
                )}
              </div>
              {room && (
                <div className="talking-to">
                  <span className="muted small">Talking to</span>{" "}
                  {room.pinned ? (
                    <span className="chip">
                      {room.members.find((m) => sameWho(m.who, room.pinned))?.name ?? "someone"}
                      <button className="link" onClick={() => focus(null)} aria-label="Talk to the whole room">
                        ×
                      </button>
                    </span>
                  ) : (
                    <span className="small">the whole room</span>
                  )}
                  <span className="small muted"> · Say a name, a role ("skipper", "coach") or click someone in the room.</span>
                </div>
              )}
              {attachedFilm && !press && (
                <div className="film-attached-bar">
                  <span className="small">
                    <strong>🎞 Film tape · {attachedFilm.minute}'</strong>{" "}
                    <span className="muted">{attachedFilm.summary || attachedFilm.label || "Attached match clip"}</span>
                  </span>
                  <button
                    type="button"
                    className="link small"
                    onClick={() => setAttachedFilm(null)}
                    aria-label="Remove attached match tape"
                  >
                    × Clear
                  </button>
                </div>
              )}
              <MentionInput
                draft={draft}
                prefix={
                  !press ? (
                    <select
                      className="tone-select"
                      aria-label="Your tone"
                      title="Delivery tone: Auto reads your natural phrasing; pick a tone to explicitly colour delivery"
                      value={userTone}
                      disabled={busy}
                      onChange={(e) => setUserTone(e.target.value as typeof userTone)}
                    >
                      <option value="auto">Auto tone</option>
                      <option value="calm">Calm</option>
                      <option value="encouraging">Encouraging</option>
                      <option value="assertive">Assertive</option>
                      <option value="cautious">Cautious</option>
                      <option value="passionate">Passionate</option>
                    </select>
                  ) : undefined
                }
                onSubmit={(t) => say(t, null)}
                onTyping={bargeInNow}
                voiceInput={!!voiceCfg?.voice_input}
                disabled={busy}
                autoFocus
                placeholder={press ? (presser?.current?.to_guest && guest ? `Answer in ${guest.first}'s place…` : "Answer in your own words…") : room ? "Speak to the room. Type @ and a name to ask someone in particular…" : "Say it in your own words (e.g. 'stay late for extra training', 'take a vacation now', or @mention)…"}
              />
              <div className="row tight end">
                <button type="button" className="secondary" disabled={busy} onClick={askFinish} data-tip={endTip}>
                  {press
                    ? "End the conference"
                    : view.micro
                      ? "Head on"
                      : meeting
                        ? "End the meeting"
                        : view.resolution === "settled"
                          ? "Wrap up ✓"
                          : "End the conversation"}
                </button>
              </div>
            </>
          ) : (
            view && (
              <div className="row tight wrap">
                {view.summary && <p className="small muted grow">{view.summary}</p>}
                {view.refused && (
                  <button className="secondary" onClick={insist} data-tip="They must talk to you now. If it is not genuinely urgent, their trust in you drops.">
                    Insist: it's urgent
                  </button>
                )}
                <button onClick={() => onClose(true)}>Close</button>
              </div>
            )
          )}
        </div>
        {view && presser && !inRoom && (
          <aside className="chat-side">
            <PressRoom presser={presser} open={view.open} hands={floor.hands} onPickReporter={callOn} busy={busy} />
          </aside>
        )}
        {view && !press && (!docked || dockSideOpen) && (
          <aside className="chat-side">
            {view.briefing && view.briefing.length > 0 && (
              <section className="brief-card">
                <h4>Assistant brief</h4>
                <ul className="brief-list">
                  {view.briefing.map((line, i) => (
                    <li key={i} className="small">
                      <MentionText text={line} preferred={preferredNames} />
                    </li>
                  ))}
                </ul>
              </section>
            )}
            {room && (
              <section>
                <h4>In the room</h4>
                <ul className="plain room-list">
                  {room.members.map((m) => {
                    const wantsSpeak = unheard.some((u) => sameWho(u.who, m.who));
                    const mt = m.tension ?? 0;
                    const quietTag =
                      m.state
                        ? m.state
                        : m.left
                          ? "left"
                          : mt >= 2
                            ? "tense"
                            : mt <= -1
                              ? "engaged"
                              : null;
                    return (
                      <li
                        key={`${m.who.kind}-${"id" in m.who ? m.who.id : 0}`}
                        className={`${m.left ? "left" : ""} ${sameWho(m.who, room.pinned) ? "pinned" : ""} ${sameWho(m.who, room.last_speaker) ? "speaking" : ""} ${wantsSpeak ? "unheard" : ""}`}
                      >
                        <button
                          className="member-pick"
                          disabled={m.left || !view.open || busy}
                          onClick={() => focus(sameWho(m.who, room.pinned) ? null : m.who)}
                          data-tip={wantsSpeak ? "Wants to speak — click to address them so they feel heard." : sameWho(m.who, room.pinned) ? "Talking to them. Click again to speak to the whole room." : "Talk to them in particular"}
                        >
                          <span className="spread">
                            <span className="member-who">
                              <ChatFace who={m.who} name={m.name} size={26} reaction={moodOf(m.who)} link={false} />
                              {sameWho(m.who, room.last_speaker) && <span className="speaking-dot" aria-label="Spoke last" />}
                              <span>
                                {m.name} <span className="small muted">{m.role}</span>
                              </span>
                            </span>
                            {wantsSpeak && !m.left ? (
                              <span className="tag warn unheard-tag">✋ Wants to speak</span>
                            ) : quietTag ? (
                              <span className={`tag mood-${quietTag.replace(/\s+/g, "-")}`}>{quietTag}</span>
                            ) : null}
                          </span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </section>
            )}
            {view.priorities && view.priorities.length > 0 && (
              <section className="priorities-card">
                <h4>What they care about</h4>
                <ul className="plain priorities-list">
                  {view.priorities.map((pr, idx) => (
                    <li key={idx} className={`priority-row priority-${pr.status}`}>
                      <span className="priority-icon" aria-hidden="true">
                        {pr.status === "addressed" ? "✓" : pr.status === "concern" ? "!" : "?"}
                      </span>
                      <span className="priority-body">
                        <strong>{pr.label}</strong>
                        <span className="small muted">{pr.detail}</span>
                      </span>
                    </li>
                  ))}
                </ul>
              </section>
            )}
            {view.standing && (
              <section className="standing-card">
                <h4>Standing &amp; history{room ? ` · ${view.standing.who_name}` : ""}</h4>
                <div className="row tight wrap standing-tags">
                  <span className="tag">{view.standing.trust_label}</span>
                  <span className="tag">{view.standing.respect_label}</span>
                  {view.standing.regard && <span className="tag good">{view.standing.regard}</span>}
                </div>
                {view.standing.promises.length > 0 && (
                  <div className="standing-sub">
                    <span className="small muted">Active promises</span>
                    <ul className="plain standing-list">
                      {view.standing.promises.map((p, idx) => (
                        <li key={idx} className="small">
                          <span>{humanizeSnakeTokens(p.text)}</span>
                          {p.due_label && <span className={`tag ${p.overdue ? "bad" : ""}`}>{p.due_label}</span>}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {view.standing.tells.length > 0 && (
                  <div className="standing-sub">
                    <span className="small muted">What you know about them</span>
                    <ul className="plain tells-list">
                      {view.standing.tells.map((tell, idx) => (
                        <li key={idx} className="small">
                          · {tell}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {view.standing.memories.length > 0 && (
                  <div className="standing-sub">
                    <span className="small muted">Recent memories</span>
                    <ul className="plain memories-list">
                      {view.standing.memories.map((mem, idx) => (
                        <li key={idx} className="small muted">
                          {humanizeSnakeTokens(mem)}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </section>
            )}
            {room && view.open && view.agenda_items.length > 0 && (
              <section>
                <h4>Agenda</h4>
                <p className="small muted">
                  Up to 3 items per meeting{room.raised_topics && room.raised_topics.length > 0 ? ` (${room.raised_topics.length}/3 raised)` : ""}.
                </p>
                <div className="action-list">
                  {view.agenda_items.map(([t, label, tip]) => (
                    <button key={t} className="secondary" disabled={busy} onClick={() => raise(t)} data-tip={tip}>
                      {label}
                    </button>
                  ))}
                </div>
              </section>
            )}
            {room?.raised && (
              <section>
                <h4>Raised in this meeting</h4>
                <p className="small">{room.raised}</p>
              </section>
            )}
            <section>
              <h4>Setting</h4>
              <p className="small">
                <span className={`tag ${view.fit >= 1.05 ? "good" : view.fit < 0.8 ? "bad" : ""}`}>{view.fit >= 1.05 ? "Good fit" : view.fit < 0.8 ? "Poor fit" : "Fair fit"}</span>{" "}
                <span className="muted">effect ×{view.fit.toFixed(2)}</span>
              </p>
              {notes.map((n, i) => (
                <p key={i} className={`small ${n.kind === "warning" ? "warn-text" : "muted"}`}>
                  <MentionText text={humanizeSnakeTokens(n.text)} preferred={preferredNames} />
                </p>
              ))}
            </section>
            <section>
              <h4>Promises and actions</h4>
              {promises.length === 0 && <p className="small muted">Nothing promised or done yet.</p>}
              <ul className="commit-list">
                {promises.map((p, i) => (
                  <li key={i} className={p.kind}>
                    <span className="tag">{p.kind === "promise" ? "Promise" : "Done"}</span> <MentionText text={humanizeSnakeTokens(p.text)} preferred={preferredNames} />
                  </li>
                ))}
              </ul>
            </section>
            {view.open && view.actions.length > 0 && (
              <section>
                <h4>Actions</h4>
                <div className="action-list">
                  {view.actions.map((d, i) => (
                    <button key={i} className="secondary" disabled={busy || !d.enabled} onClick={() => pickAction(d)} data-tip={d.enabled ? d.hint : (d.why_not ?? d.hint)}>
                      {d.label}
                    </button>
                  ))}
                </div>
              </section>
            )}
            {view.negotiation !== null && (
              <section>
                <button className="link" onClick={() => setNeg(view.negotiation)}>
                  Open the contract talks
                </button>
              </section>
            )}
          </aside>
        )}
      </div>
      {confirmLeave && view && (
        <Modal
          title={press ? "A press conference is still open" : "A meeting is still open"}
          onClose={() => setConfirmLeave(false)}
          footer={
            <>
              <button className="secondary" onClick={() => setConfirmLeave(false)}>
                Stay
              </button>
              <button
                onClick={() => {
                  setConfirmLeave(false);
                  leaveNow();
                }}
              >
                {press ? "Leave and end it" : "Leave for now"}
              </button>
            </>
          }
        >
          <p>
            {press
              ? stormsOut
                ? "Leave now? It'll look like storming out. The reporters, the board and the squad will all hear about it."
                : "Leaving now ends the press conference."
              : "You can pick the meeting up later from the reminder at the top of the screen, but the people in the room are left waiting."}
          </p>
        </Modal>
      )}
      {confirmEnd && view && (
        <Modal
          title={finishRisk ? finishRisk.title : stormsOut ? "Leave now?" : meeting ? "End the meeting now?" : "End the conversation now?"}
          onClose={() => {
            setConfirmEnd(false);
            setFinishRisk(null);
          }}
          footer={
            <>
              <button
                className="secondary"
                onClick={() => {
                  setConfirmEnd(false);
                  setFinishRisk(null);
                }}
              >
                Stay
              </button>
              {finishRisk ? (
                <>
                  <button
                    className="secondary"
                    onClick={() => {
                      setConfirmEnd(false);
                      setFinishRisk(null);
                      void cutShortFinish();
                    }}
                  >
                    Cut short (0 min)
                  </button>
                  <button
                    className="secondary"
                    onClick={() => {
                      setConfirmEnd(false);
                      setFinishRisk(null);
                      void finish();
                    }}
                  >
                    {finishRisk.confirmLabel}
                  </button>
                  {nav?.proceedSchedule && (
                    <button
                      onClick={() => {
                        setConfirmEnd(false);
                        setFinishRisk(null);
                        leaveNow();
                        nav.proceedSchedule?.();
                      }}
                    >
                      {finishRisk.goNowLabel}
                    </button>
                  )}
                </>
              ) : (
                <button
                  onClick={() => {
                    setConfirmEnd(false);
                    void finish();
                  }}
                >
                  {stormsOut ? "Leave anyway" : "End it anyway"}
                </button>
              )}
            </>
          }
        >
          {finishRisk && (
            <div className={`matchday-risk-box is-${finishRisk.severity}`} role="alert">
              <p>{finishRisk.body}</p>
              {finishRisk.secondaryConflicts.length > 0 && (
                <ul className="schedule-risk-more small">
                  {finishRisk.secondaryConflicts.map((item, idx) => (
                    <li key={idx}>Also affected: {item}</li>
                  ))}
                </ul>
              )}
            </div>
          )}
          {stormsOut ? (
            <p>
              It'll look like storming out. There {view.presser && view.presser.planned - view.presser.asked === 1 ? "is 1 question" : `are ${(view.presser?.planned ?? 0) - (view.presser?.asked ?? 0)} questions`} still to come. The reporters will trust you less, the board will notice and it
              will make the papers.
            </p>
          ) : unheard.length > 0 ? (
            <p>
              {unheard.map((u, i) => (
                <span key={i}>
                  {i > 0 && (i === unheard.length - 1 ? " and " : ", ")}
                  {u.who.kind === "user" ? (
                    u.name
                  ) : (
                    <EntityLink kind={u.who.kind} id={u.who.id}>
                      {u.name}
                    </EntityLink>
                  )}
                </span>
              ))}{" "}
              {unheard.length === 1 ? "still has" : "still have"} something to say. End it now and they will feel unheard, and may ask to see you again.
            </p>
          ) : (
            finishRisk && (
              <p className="small muted">
                Cutting the talk short avoids spending the extra time, though they may feel brushed off.
              </p>
            )
          )}
        </Modal>
      )}
      {summonRisk && (
        <Modal
          title={summonRisk.risk.title}
          onClose={() => setSummonRisk(null)}
          footer={
            <>
              <button className="secondary" onClick={() => setSummonRisk(null)}>
                Cancel
              </button>
              <button
                className="secondary"
                onClick={() => {
                  const pending = summonRisk;
                  setSummonRisk(null);
                  void act(pending.action);
                }}
              >
                {summonRisk.risk.confirmLabel}
              </button>
              {nav?.proceedSchedule && (
                <button
                  onClick={() => {
                    setSummonRisk(null);
                    leaveNow();
                    nav.proceedSchedule?.();
                  }}
                >
                  {summonRisk.risk.goNowLabel}
                </button>
              )}
            </>
          }
        >
          <div className={`matchday-risk-box is-${summonRisk.risk.severity}`} role="alert">
            <p>{summonRisk.risk.body}</p>
            {summonRisk.risk.secondaryConflicts.length > 0 && (
              <ul className="schedule-risk-more small">
                {summonRisk.risk.secondaryConflicts.map((item, idx) => (
                  <li key={idx}>Also affected: {item}</li>
                ))}
              </ul>
            )}
          </div>
        </Modal>
      )}
      {leave && (
        <Modal
          title="Grant time off"
          onClose={() => setLeave(null)}
          footer={
            <>
              <button className="secondary" onClick={() => setLeave(null)}>
                Cancel
              </button>
              <button
                onClick={() => {
                  setLeave(null);
                  act({ kind: "grant_leave", days });
                }}
              >
                Grant {days} day{days === 1 ? "" : "s"}
              </button>
            </>
          }
        >
          <p className="small muted">{leave.hint}</p>
          <label className="neg-field">
            <span>Days away</span>
            <input type="range" min={1} max={14} value={days} onChange={(e) => setDays(Number(e.target.value))} />
            <strong>{days}</strong>
          </label>
        </Modal>
      )}
      {neg !== null && (
        <NegotiationDialog
          id={neg}
          onClose={(c) => {
            setNeg(null);
            if (view) {
              if (c) setChanged(true);
              api.talkGet(view.id).then(setView).catch(() => {});
            }
          }}
        />
      )}
    </div>,
    document.body,
  );
}

function capital(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

function pressMood(heat: number): string {
  if (heat >= 6) return "Hostile";
  if (heat >= 3) return "Tense";
  if (heat >= -1) return "Lively";
  if (heat >= -4) return "Relaxed";
  return "Warm";
}

function thinkingCue(view: TalkView | null): string {
  if (!view) return "Thinking…";
  const who = view.room?.members.find((m) => sameWho(m.who, view.room?.pinned ?? view.room?.last_speaker))?.name ?? view.with_name;
  const first = who.split(" ")[0] || who;
  if (view.presser) return "Reporters are jotting notes…";
  if (view.room) return view.room.pinned ? `${first} is considering that…` : "The room is weighing that up…";
  switch (view.kind.kind) {
    case "agent":
    case "club_rep":
      return `${first} is weighing up the numbers…`;
    case "staff":
      return `${first} is checking his notes…`;
    case "owner":
      return `${first} is mulling that over…`;
    case "guardian":
      return `${first} is thinking that through…`;
    default:
      return `${first} is taking a moment to answer…`;
  }
}
