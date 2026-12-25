import { useEffect, useRef, useState } from "react";
import type {
  BenchAsk,
  BenchPerson,
  ConfrontTarget,
  ConfrontView,
  Id,
  PlanPreset,
  PlayerOrder,
  Shout,
  Who,
} from "../../../types";
import type { FocusedInteractable, WorldInteractable } from "./three/managerInteract";
import { BRIEF_PHRASES, staffAsks, SUB_ASKS } from "./phrases";
import { AroundMeter, SANCTION_TAG, TARGET_ICON, TouchStatus } from "./Confront";
import { SHOUTS } from "./TouchlineDialog";
import { ManagerPropViews, type LiveMatchTelemetry } from "./ManagerPropViews";

export type { LiveMatchTelemetry };

export interface ManagerInteractionBridge {
  disabled?: boolean;
  nowMinute: number;
  touch: ConfrontView | null;
  delegated?: boolean;
  telemetry?: LiveMatchTelemetry;
  loadBench: () => Promise<BenchPerson[]>;
  benchTalk: (
    who: Who,
    text: string,
    shout: Shout | null,
    askAs: BenchAsk | null,
    history: [boolean, string][],
  ) => Promise<{ reply: string; landed: string; bench?: BenchPerson[]; note?: string | null }>;
  confront: (
    target: ConfrontTarget,
    approach: string,
    text: string,
  ) => Promise<{ view: ConfrontView; scene: { speaker: string | null; text: string }[]; landed: string[]; note?: string | null }>;
  playerTalk: (playerId: Id, shout: Shout) => Promise<string | null>;
  playerOrder: (playerId: Id, order: PlayerOrder) => Promise<string | null>;
  teamShout?: (shout: Shout) => Promise<string | null>;
  applyPreset?: (preset: PlanPreset) => Promise<string | null>;
  revertTactics?: () => Promise<string | null>;
  openFullOrder?: (playerId: Id) => void;
  openSubs?: (playerId?: Id) => void;
  openDialogTab?: (tab: "tactics" | "talk" | "subs" | "shape" | "plan" | "analysis") => void;
  openHeatmap?: (team: number) => void;
  toggleDelegate?: (on: boolean) => Promise<string | null> | void;
}

interface ExchangeLine {
  you: boolean;
  speaker?: string | null;
  text: string;
  meta?: string;
}

function shortSpeakerName(name: string | null | undefined, fallback: string): string {
  const raw = (name ?? fallback).trim();
  if (!raw) return fallback;
  const parts = raw.split(/\s+/);
  const last = parts[parts.length - 1] ?? raw;
  // Keep full label when trailing token is numeric (e.g. "NBU Sub 6", "NBU Player 4")
  return /\d/.test(last) ? raw : last;
}

const QUICK_ORDERS: [Exclude<PlayerOrder, { target: Id }>["kind"], string][] = [
  ["press_more", "Press more"],
  ["get_forward", "Get forward"],
  ["stay_back", "Stay back"],
  ["hold_position", "Hold position"],
  ["ease_off", "Ease off tackles"],
  ["shoot_on_sight", "Shoot on sight"],
  ["keep_it_simple", "Keep it simple"],
  ["take_them_on", "Take them on"],
];

const QUICK_SHOUTS = SHOUTS.filter(([k]) => k !== "rage");

export function ManagerReticle({
  focused,
  activeOpen,
  disabled,
  telemetry,
  binoculars,
  ballDistance,
  onEngage,
}: {
  focused: FocusedInteractable | null;
  activeOpen: boolean;
  disabled?: boolean;
  telemetry?: LiveMatchTelemetry;
  binoculars?: boolean;
  ballDistance?: number;
  onEngage: (target: WorldInteractable) => void;
}) {
  if (activeOpen) return null;
  const scannedPlayer =
    focused && focused.target.kind === "pitch_player" && focused.target.playerId != null
      ? telemetry?.squadFitness.find((p) => p.id === focused.target.playerId) ?? null
      : null;

  return (
    <div className="mgr-reticle-layer" aria-live="polite">
      {binoculars && (
        <div className="mgr-binoculars-overlay" aria-label="Touchline binoculars zoom active">
          <div className="mgr-bino-ring" aria-hidden="true" />
          <div className="mgr-bino-hud">
            <span>2.7× OPTICS</span>
            <span>BALL {Math.round(ballDistance ?? 0)}m</span>
            {focused && (
              <span className="mgr-bino-lock">
                {focused.target.label} · {Math.round(focused.distance)}m
              </span>
            )}
            <span className="mgr-bino-hint">Press B to lower</span>
          </div>
        </div>
      )}
      <div className={`mgr-reticle${focused && !disabled ? " is-targeted" : ""}${binoculars ? " is-bino" : ""}`} aria-hidden="true" />
      {focused && !disabled && (
        <button
          type="button"
          className="mgr-interact-prompt"
          onClick={() => onEngage(focused.target)}
          aria-label={`Interact with ${focused.target.label}`}
        >
          <span className="mgr-prompt-key">E</span>
          <span className="mgr-prompt-name">{focused.target.label}</span>
          <span className="mgr-prompt-meta">
            {focused.target.role} · {Math.round(focused.distance)}m
          </span>
          {scannedPlayer && (
            <span className="mgr-prompt-scan">
              Cond {Math.round(scannedPlayer.fitness * 100)}% · Eng {Math.round(scannedPlayer.energy * 100)}%
              {scannedPlayer.injured && <span className="mgr-badge-knock">KNOCK</span>}
              {scannedPlayer.yellow > 0 && <span className="mgr-badge-yc">YC</span>}
            </span>
          )}
        </button>
      )}
    </div>
  );
}

export function ManagerInteractPanel({
  target,
  bridge,
  onClose,
  onSwitchCamera,
  onKickBottle,
}: {
  target: WorldInteractable;
  bridge: ManagerInteractionBridge;
  onClose: () => void;
  onSwitchCamera?: (mode: "dugoutSeat" | "coOp" | "broadcast" | "director" | "managerPov") => void;
  onKickBottle?: () => void;
}) {
  const [bench, setBench] = useState<BenchPerson[]>([]);
  const [benchLoaded, setBenchLoaded] = useState(false);
  const [selectedStaffIdx, setSelectedStaffIdx] = useState(0);
  const [selectedApproach, setSelectedApproach] = useState<string | null>(null);
  const [showBrief, setShowBrief] = useState(false);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [statusNote, setStatusNote] = useState<string | null>(null);
  const [log, setLog] = useState<ExchangeLine[]>([]);
  const logEndRef = useRef<HTMLDivElement>(null);

  const isPropTarget =
    target.kind === "tactics_board" ||
    target.kind === "dugout_tablet" ||
    target.kind === "manager_seat" ||
    target.kind === "water_crate" ||
    target.kind === "physio_bag" ||
    target.kind === "tv_camera";
  const isBenchTarget = target.kind === "sub" || target.kind === "staff" || target.kind === "physio_bag";
  const isConfrontTarget = target.confrontTarget != null;
  const isPitchPlayer = target.kind === "pitch_player" && target.playerId != null;

  // Reset per-target transient UI when switching targets
  useEffect(() => {
    setSelectedApproach(null);
    setShowBrief(false);
    setDraft("");
    setStatusNote(null);
    setLog([]);
    setSelectedStaffIdx(0);
  }, [target.id]);

  // Load live bench data whenever engaging a substitute or staff member
  useEffect(() => {
    if (!isBenchTarget) return;
    let cancelled = false;
    setBenchLoaded(false);
    bridge
      .loadBench()
      .then((list) => {
        if (!cancelled) {
          setBench(list);
          setBenchLoaded(true);
        }
      })
      .catch(() => {
        if (!cancelled) setBenchLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, [isBenchTarget, target.id, bridge]);

  useEffect(() => {
    logEndRef.current?.scrollIntoView({ block: "nearest" });
  }, [log.length]);

  const staffPeople = bench.filter((p) => p.who.kind === "staff");

  // Match the clicked 3D staff human (by staffId or station) once bench data loads
  useEffect(() => {
    if (target.kind !== "staff" || staffPeople.length === 0) return;
    let idx = -1;
    if (target.staffId != null) {
      idx = staffPeople.findIndex((sp) => sp.who.kind === "staff" && sp.who.id === target.staffId);
    }
    if (idx < 0 && target.staffStation) {
      const pattern =
        target.staffStation === "physio"
          ? /physio|doctor|medical/i
          : target.staffStation === "analyst"
            ? /analyst/i
            : target.staffStation === "assistant"
              ? /assistant/i
              : /coach|fitness|set-piece|goalkeep/i;
      idx = staffPeople.findIndex((sp) => pattern.test(sp.role));
    }
    setSelectedStaffIdx(idx >= 0 ? idx : 0);
  }, [target.id, target.kind, target.staffId, target.staffStation, benchLoaded]);

  const activeStaff = staffPeople[selectedStaffIdx] ?? staffPeople[0] ?? null;
  const activeSub =
    target.kind === "sub" && target.playerId != null
      ? bench.find((p) => p.who.kind === "player" && p.who.id === target.playerId) ?? null
      : null;

  const activeBenchWho: Who | null =
    target.kind === "sub" && target.playerId != null
      ? { kind: "player", id: target.playerId }
      : activeStaff
        ? activeStaff.who
        : null;

  const confrontView = bridge.touch;
  const confrontOffer =
    isConfrontTarget && confrontView
      ? confrontView.targets.find((x) => x.target === target.confrontTarget) ?? null
      : null;
  const activeApproach = confrontOffer?.approaches.find((a) => a.id === selectedApproach) ?? null;

  const cd = confrontView?.cooldown_mins ?? 3;
  const liveRemaining =
    confrontView && confrontView.last_minute != null && cd > 0
      ? Math.max(0, confrontView.last_minute + cd - bridge.nowMinute)
      : (confrontView?.ready_in ?? 0);
  const inStands = Boolean(confrontView && (confrontView.banned || confrontView.sent_off !== null));
  const confrontBlocked = !confrontView
    ? null
    : inStands
      ? confrontView.blocked ?? "Watching from the stands."
      : liveRemaining > 0
        ? `Refilling — ready in ${Math.ceil(liveRemaining)} min.`
        : null;

  const sendBenchSay = async (words: string, ask: BenchAsk | null = null, tone: Shout | null = null) => {
    if (!activeBenchWho || busy || bridge.disabled || !words.trim()) return;
    const clean = words.trim();
    const history: [boolean, string][] = log.map((x) => [!x.you, x.text]);
    setBusy(true);
    setStatusNote(null);
    setDraft("");
    setShowBrief(false);
    setLog((prev) => [...prev, { you: true, text: clean }]);
    try {
      const res = await bridge.benchTalk(activeBenchWho, clean, tone, ask, history);
      if (res.bench) setBench(res.bench);
      setLog((prev) => {
        const next = [...prev];
        if (next.length > 0 && next[next.length - 1].you && res.landed) {
          next[next.length - 1] = { ...next[next.length - 1], meta: res.landed };
        }
        next.push({
          you: false,
          speaker: activeSub?.name ?? activeStaff?.name ?? target.label,
          text: res.reply,
        });
        return next;
      });
      if (res.note) setStatusNote(res.note);
    } catch (err) {
      setStatusNote(String(err));
    } finally {
      setBusy(false);
    }
  };

  const sendConfront = async (approachId: string, words: string) => {
    if (!target.confrontTarget || busy || bridge.disabled || confrontBlocked) return;
    if (approachId === "say" && !words.trim()) return;
    setBusy(true);
    setStatusNote(null);
    try {
      const res = await bridge.confront(target.confrontTarget, approachId, words.trim());
      const latestClash = res.view.log[res.view.log.length - 1];
      const sanction = latestClash ? SANCTION_TAG[latestClash.sanction] : null;
      const lines: ExchangeLine[] = [];
      lines.push({
        you: true,
        text: words.trim() || latestClash?.said || activeApproach?.label || approachId,
        meta: sanction ? `${sanction[0]}${res.landed[0] ? ` · ${res.landed[0]}` : ""}` : res.landed[0],
      });
      for (const s of res.scene) {
        lines.push({ you: false, speaker: s.speaker ?? target.label, text: s.text });
      }
      setLog((prev) => [...prev, ...lines]);
      if (res.note) setStatusNote(res.note);
      setDraft("");
      setSelectedApproach(null);
    } catch (err) {
      setStatusNote(String(err));
    } finally {
      setBusy(false);
    }
  };

  const sendPlayerTalk = async (shout: Shout, label: string) => {
    if (target.playerId == null || busy || bridge.disabled) return;
    setBusy(true);
    setStatusNote(null);
    try {
      const reply = await bridge.playerTalk(target.playerId, shout);
      setLog((prev) => [
        ...prev,
        { you: true, text: `Shout (${label}) to ${target.label}` },
        ...(reply ? [{ you: false, speaker: target.label, text: reply }] : []),
      ]);
    } catch (err) {
      setStatusNote(String(err));
    } finally {
      setBusy(false);
    }
  };

  const sendPlayerOrder = async (order: PlayerOrder, label: string) => {
    if (target.playerId == null || busy || bridge.disabled) return;
    setBusy(true);
    setStatusNote(null);
    try {
      const reply = await bridge.playerOrder(target.playerId, order);
      setLog((prev) => [
        ...prev,
        { you: true, text: `Order: ${label}` },
        ...(reply ? [{ you: false, speaker: target.label, text: reply }] : []),
      ]);
    } catch (err) {
      setStatusNote(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleToggleDelegate = async () => {
    if (!bridge.toggleDelegate || busy || bridge.disabled) return;
    setBusy(true);
    try {
      const nextOn = !bridge.delegated;
      const reply = await bridge.toggleDelegate(nextOn);
      setLog((prev) => [
        ...prev,
        {
          you: true,
          text: nextOn ? "Take over the touchline for me." : "I'll take back the touchline.",
        },
        ...(reply ? [{ you: false, speaker: activeStaff?.name ?? "Assistant", text: reply }] : []),
      ]);
    } catch (err) {
      setStatusNote(String(err));
    } finally {
      setBusy(false);
    }
  };

  const titleIcon = target.confrontTarget ? `${TARGET_ICON[target.confrontTarget]} ` : "";
  const warmingNow = activeSub ? activeSub.warming !== null : Boolean(target.warming);
  const subReady = activeSub?.ready ?? false;
  const subBriefed = activeSub?.briefed ?? false;

  return (
    <section
      className="mgr-panel"
      role="dialog"
      data-testid="mgr-interact-panel"
      aria-label={`Touchline interaction: ${target.label}`}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
    >
      <header className="mgr-panel-head">
        <div className="mgr-panel-title-wrap">
          <strong className="mgr-panel-title">
            {titleIcon}
            {activeStaff && target.kind === "staff" ? activeStaff.name : target.label}
          </strong>
          <span className="mgr-panel-sub">
            {activeStaff && target.kind === "staff" ? activeStaff.role : target.role}
            {activeSub && activeSub.condition != null ? ` · Cond ${Math.round(activeSub.condition * 100)}%` : ""}
            {target.kind === "sub" && (subReady ? " · Ready" : warmingNow ? " · Warming up" : " · Cold")}
          </span>
        </div>
        <button type="button" className="mgr-panel-close" onClick={onClose} aria-label="Close interaction panel">
          ✕
        </button>
      </header>

      <div className="mgr-panel-body">
        {/* Compact single-row Bench Staff switcher so log & actions always have room */}
        {target.kind === "staff" && staffPeople.length > 1 && (
          <div className="mgr-staff-bar">
            <label className="mgr-staff-label" htmlFor="mgr-staff-select">
              Dugout staff
            </label>
            <select
              id="mgr-staff-select"
              className="mgr-staff-select"
              aria-label="Choose bench staff member"
              value={selectedStaffIdx}
              onChange={(e) => {
                setSelectedStaffIdx(Number(e.target.value));
                setLog([]);
              }}
            >
              {staffPeople.map((sp, idx) => (
                <option key={`${sp.who.kind}:${"id" in sp.who ? sp.who.id : idx}`} value={idx}>
                  {sp.name} ({sp.role})
                </option>
              ))}
            </select>
          </div>
        )}

        {/* Confront status bar */}
        {isConfrontTarget && confrontView && (
          <div className="mgr-status-row">
            <TouchStatus view={confrontView} />
            <AroundMeter view={confrontView} nowMinute={bridge.nowMinute} />
          </div>
        )}

        {/* Exchange transcript */}
        {log.length > 0 && (
          <div className="mgr-log" aria-live="polite">
            {log.slice(-6).map((entry, idx) => (
              <div key={idx} className={`mgr-log-line ${entry.you ? "is-you" : "is-them"}`}>
                <strong>{entry.you ? "You" : shortSpeakerName(entry.speaker, target.label)}:</strong>{" "}
                <span>{entry.text}</span>
                {entry.meta && <span className="mgr-log-meta"> · {entry.meta}</span>}
              </div>
            ))}
            <div ref={logEndRef} />
          </div>
        )}

        {/* Actions: Substitute */}
        {target.kind === "sub" && (
          <div className="mgr-actions">
            <div className="mgr-action-grid">
              {SUB_ASKS.map(([q, ask]) => {
                const disabledBtn =
                  busy ||
                  bridge.disabled ||
                  !activeBenchWho ||
                  (ask === "warm_up" && warmingNow) ||
                  (ask === "sit_down" && !warmingNow);
                return (
                  <button
                    key={ask}
                    type="button"
                    className="mgr-btn"
                    disabled={disabledBtn}
                    onClick={() => void sendBenchSay(q, ask)}
                  >
                    {q}
                  </button>
                );
              })}
              <button
                type="button"
                className={`mgr-btn${showBrief ? " is-active" : ""}`}
                disabled={busy || bridge.disabled || subBriefed || !activeBenchWho}
                onClick={() => setShowBrief((v) => !v)}
              >
                {subBriefed ? "Briefed ✓" : "Brief before going on ▾"}
              </button>
              {bridge.openSubs && (
                <button
                  type="button"
                  className="mgr-btn is-primary"
                  disabled={bridge.disabled}
                  onClick={() => {
                    bridge.openSubs?.(target.playerId);
                    onClose();
                  }}
                >
                  Bring on (Subs)
                </button>
              )}
            </div>
            {showBrief && (
              <div className="mgr-chip-row">
                {BRIEF_PHRASES.map((p) => (
                  <button
                    key={p.text}
                    type="button"
                    className="mgr-btn"
                    disabled={busy || bridge.disabled}
                    onClick={() => void sendBenchSay(p.text, "brief", p.tone)}
                  >
                    {p.text}
                  </button>
                ))}
              </div>
            )}
            <form
              className="mgr-input-row"
              onSubmit={(e) => {
                e.preventDefault();
                void sendBenchSay(draft);
              }}
            >
              <input
                type="text"
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                placeholder={`Say something to ${shortSpeakerName(target.label, target.label)}…`}
                disabled={busy || bridge.disabled || !activeBenchWho}
                maxLength={240}
                aria-label="Message to substitute"
              />
              <button type="submit" className="mgr-btn is-primary" disabled={busy || bridge.disabled || !draft.trim()}>
                {busy ? "…" : "Say"}
              </button>
            </form>
          </div>
        )}

        {/* Actions: Assistant Manager / Staff */}
        {target.kind === "staff" && (
          <div className="mgr-actions">
            {!benchLoaded ? (
              <p className="mgr-muted">Checking dugout staff…</p>
            ) : !activeStaff ? (
              <p className="mgr-muted">No bench staff available to speak right now.</p>
            ) : (
              <>
                <div className="mgr-action-grid">
                  {staffAsks(activeStaff.role).map((q) => (
                    <button
                      key={q}
                      type="button"
                      className="mgr-btn"
                      disabled={busy || bridge.disabled}
                      onClick={() => void sendBenchSay(q, "advice")}
                    >
                      {q}
                    </button>
                  ))}
                </div>
                {bridge.toggleDelegate && (
                  <div className="mgr-staff-actions-row">
                    <button
                      type="button"
                      className={`mgr-btn mgr-delegate-btn${bridge.delegated ? " is-active" : ""}`}
                      disabled={busy || bridge.disabled}
                      onClick={() => void handleToggleDelegate()}
                    >
                      {bridge.delegated ? "Take back touchline" : "Delegate touchline"}
                    </button>
                  </div>
                )}
                <form
                  className="mgr-input-row"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void sendBenchSay(draft, "advice");
                  }}
                >
                  <input
                    type="text"
                    value={draft}
                    onChange={(e) => setDraft(e.target.value)}
                    placeholder={`Ask ${shortSpeakerName(activeStaff.name, activeStaff.role)} anything…`}
                    disabled={busy || bridge.disabled}
                    maxLength={240}
                    aria-label="Question for bench staff"
                  />
                  <button type="submit" className="mgr-btn is-primary" disabled={busy || bridge.disabled || !draft.trim()}>
                    {busy ? "…" : "Ask"}
                  </button>
                </form>
              </>
            )}
          </div>
        )}

        {/* Actions: Officials, Opposing Manager/Bench, Fans, Ball Boys */}
        {isConfrontTarget && (
          <div className="mgr-actions">
            {confrontBlocked ? (
              <p className="mgr-muted">{confrontBlocked}</p>
            ) : !confrontOffer ? (
              <p className="mgr-muted">Touchline confrontations are unavailable right now.</p>
            ) : (
              <>
                <div className="mgr-action-grid">
                  {confrontOffer.approaches.map((ap) => (
                    <button
                      key={ap.id}
                      type="button"
                      className={`mgr-btn${selectedApproach === ap.id ? " is-active" : ""}${ap.risk ? ` mgr-risk-${ap.risk}` : ""}`}
                      title={ap.blurb}
                      disabled={busy || bridge.disabled}
                      onClick={() => setSelectedApproach(ap.id)}
                    >
                      {ap.label}
                    </button>
                  ))}
                </div>
                {activeApproach && (
                  <form
                    className="mgr-input-row"
                    onSubmit={(e) => {
                      e.preventDefault();
                      void sendConfront(activeApproach.id, draft);
                    }}
                  >
                    <input
                      type="text"
                      value={draft}
                      onChange={(e) => setDraft(e.target.value)}
                      placeholder={activeApproach.id === "say" ? "What do you say?" : "Optional words to add…"}
                      disabled={busy || bridge.disabled}
                      maxLength={240}
                      aria-label="Touchline confrontation words"
                    />
                    <button
                      type="submit"
                      className="mgr-btn is-primary"
                      disabled={busy || bridge.disabled || (activeApproach.id === "say" && !draft.trim())}
                    >
                      {busy ? "…" : "Go"}
                    </button>
                  </form>
                )}
              </>
            )}
          </div>
        )}

        {/* Actions: On-Pitch Player (1-on-1 Shout + Quick Orders + Full Order Dialog) */}
        {isPitchPlayer && (
          <div className="mgr-actions">
            <div className="mgr-section">
              <div className="mgr-section-label">1-on-1 Shout</div>
              <div className="mgr-chip-row">
                {QUICK_SHOUTS.map(([key, label, tip]) => (
                  <button
                    key={key}
                    type="button"
                    className="mgr-btn"
                    title={tip}
                    disabled={busy || bridge.disabled}
                    onClick={() => void sendPlayerTalk(key, label)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
            <div className="mgr-section">
              <div className="mgr-section-label">Quick Tactical Order</div>
              <div className="mgr-action-grid">
                {QUICK_ORDERS.map(([kind, label]) => (
                  <button
                    key={kind}
                    type="button"
                    className="mgr-btn"
                    disabled={busy || bridge.disabled}
                    onClick={() => void sendPlayerOrder({ kind }, label)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
            {bridge.openFullOrder && (
              <div className="mgr-panel-footer">
                <button
                  type="button"
                  className="mgr-btn is-primary"
                  disabled={bridge.disabled}
                  onClick={() => {
                    bridge.openFullOrder?.(target.playerId!);
                    onClose();
                  }}
                >
                  All orders…
                </button>
              </div>
            )}
          </div>
        )}

        {/* Actions: Phase 2 Physical Dugout Props */}
        {isPropTarget && (
          <ManagerPropViews
            target={target}
            busy={busy}
            onClose={onClose}
            onAppendLog={(youText, speaker, reply, meta) => {
              setLog((prev) => [
                ...prev,
                { you: true, text: youText, meta },
                ...(reply ? [{ you: false, speaker: speaker ?? target.label, text: reply }] : []),
              ]);
            }}
            cb={{
              disabled: bridge.disabled,
              telemetry: bridge.telemetry,
              applyPreset: bridge.applyPreset,
              revertTactics: bridge.revertTactics,
              teamShout: bridge.teamShout,
              openDialogTab: bridge.openDialogTab,
              openHeatmap: bridge.openHeatmap,
              openSubs: bridge.openSubs,
              onSwitchCamera,
              onKickBottle,
              confrontReady: Boolean(confrontView && !confrontBlocked),
              benchLoading: !benchLoaded,
              physioPerson: staffPeople.find((s) => /physio|doctor|medical/i.test(s.role)) ?? staffPeople[0] ?? null,
              onAskPhysio:
                staffPeople.length > 0
                  ? async () => {
                      const physio =
                        staffPeople.find((s) => /physio|doctor|medical/i.test(s.role)) ?? staffPeople[0];
                      const res = await bridge.benchTalk(
                        physio.who,
                        "Who's carrying a knock or flagging out there?",
                        null,
                        "advice",
                        [],
                      );
                      if (res.bench) setBench(res.bench);
                      return res.reply;
                    }
                  : undefined,
              onConfrontKick: async () => {
                const res = await bridge.confront(
                  "fourth_official",
                  "fume",
                  "Kicks a water bottle down the touchline in frustration!",
                );
                const latestClash = res.view.log[res.view.log.length - 1];
                const sanction = latestClash ? SANCTION_TAG[latestClash.sanction] : null;
                const lines: ExchangeLine[] = [
                  {
                    you: true,
                    text: "Kicked the water bottle and fumed at the fourth official!",
                    meta: sanction ? `${sanction[0]}${res.landed[0] ? ` · ${res.landed[0]}` : ""}` : res.landed[0],
                  },
                  ...res.scene.map((s) => ({
                    you: false,
                    speaker: s.speaker ?? "Fourth Official",
                    text: s.text,
                  })),
                ];
                setLog((prev) => [...prev, ...lines]);
              },
            }}
          />
        )}

        {statusNote && <p className="mgr-muted">{statusNote}</p>}
      </div>
    </section>
  );
}
