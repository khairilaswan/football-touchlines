import { useState } from "react";
import type { BenchPerson, Id, PlanPreset, Shout, TeamStats } from "../../../types";
import type { WorldInteractable } from "./three/managerInteract";
import { SHOUTS } from "./TouchlineDialog";

export interface SquadFitnessItem {
  id: Id;
  name: string;
  number: number;
  position: string;
  fitness: number;
  energy: number;
  injured: boolean;
  yellow: number;
}

export interface LiveMatchTelemetry {
  homeName: string;
  awayName: string;
  side: number;
  score: [number, number];
  formation: [string, string];
  stats: [TeamStats, TeamStats];
  subsUsed: [number, number];
  maxSubs: number;
  squadFitness: SquadFitnessItem[];
}

export interface PropViewCallbacks {
  disabled?: boolean;
  telemetry?: LiveMatchTelemetry;
  applyPreset?: (preset: PlanPreset) => Promise<string | null>;
  revertTactics?: () => Promise<string | null>;
  teamShout?: (shout: Shout) => Promise<string | null>;
  openDialogTab?: (tab: "tactics" | "talk" | "subs" | "shape" | "plan" | "analysis") => void;
  openHeatmap?: (team: number) => void;
  openSubs?: () => void;
  onSwitchCamera?: (mode: "dugoutSeat" | "coOp" | "broadcast" | "director" | "managerPov") => void;
  onKickBottle?: () => void;
  onAskPhysio?: () => Promise<string | null>;
  onConfrontKick?: () => Promise<void>;
  confrontReady?: boolean;
  benchLoading?: boolean;
  physioPerson?: BenchPerson | null;
}

const TACTIC_PRESETS: [PlanPreset, string, string][] = [
  ["press_high", "Press high", "Push the line up and squeeze possession"],
  ["chase_goal", "Chase goal", "Commit numbers forward in search of a goal"],
  ["keep_ball", "Keep the ball", "Slow the tempo and control possession"],
  ["protect_lead", "Protect lead", "Tighten shape and see out the result"],
  ["sit_deep", "Sit deep", "Drop into a compact low block"],
];

const QUICK_SHOUTS = SHOUTS.slice(0, 6);

export function ManagerPropViews({
  target,
  cb,
  busy,
  onAppendLog,
  onClose,
}: {
  target: WorldInteractable;
  cb: PropViewCallbacks;
  busy: boolean;
  onAppendLog: (youText: string, speaker: string | null, reply?: string | null, meta?: string) => void;
  onClose: () => void;
}) {
  const [localBusy, setLocalBusy] = useState(false);
  const working = busy || localBusy;
  const tel = cb.telemetry;
  const side = tel?.side ?? 0;
  const oppSide = 1 - side;

  const runAction = async (label: string, speaker: string | null, fn: () => Promise<string | null>, meta?: string) => {
    if (working || cb.disabled) return;
    setLocalBusy(true);
    try {
      const reply = await fn();
      onAppendLog(label, speaker, reply, meta);
    } catch (err) {
      onAppendLog(label, null, String(err));
    } finally {
      setLocalBusy(false);
    }
  };

  // 1. Magnetic Tactics Board
  if (target.kind === "tactics_board") {
    return (
      <div className="mgr-actions">
        {tel && (
          <div className="mgr-prop-banner">
            <span>
              <strong>{side === 0 ? tel.homeName : tel.awayName}</strong>
              <span className="mgr-prop-formation">{tel.formation[side]}</span>
            </span>
            <span className="mgr-muted">
              vs {side === 0 ? tel.awayName : tel.homeName} {tel.formation[oppSide]}
            </span>
          </div>
        )}
        <div className="mgr-section">
          <div className="mgr-section-label">Quick Tactical Shift</div>
          <div className="mgr-action-grid">
            {TACTIC_PRESETS.map(([preset, label, tip]) => (
              <button
                key={preset}
                type="button"
                className="mgr-btn"
                title={tip}
                disabled={working || cb.disabled || !cb.applyPreset}
                onClick={() =>
                  cb.applyPreset &&
                  void runAction(`Tactics: ${label}`, "Bench", () => cb.applyPreset!(preset), "Applied")
                }
              >
                {label}
              </button>
            ))}
            {cb.revertTactics && (
              <button
                type="button"
                className="mgr-btn"
                title="Return to your starting tactical instructions"
                disabled={working || cb.disabled}
                onClick={() => void runAction("Revert to starting shape", "Bench", () => cb.revertTactics!())}
              >
                Revert to kickoff
              </button>
            )}
          </div>
        </div>
        {cb.openDialogTab && (
          <div className="mgr-panel-footer is-start">
            <button
              type="button"
              className="mgr-btn is-primary"
              disabled={cb.disabled}
              onClick={() => {
                cb.openDialogTab?.("tactics");
                onClose();
              }}
            >
              Full Tactics…
            </button>
            <button
              type="button"
              className="mgr-btn"
              disabled={cb.disabled}
              onClick={() => {
                cb.openDialogTab?.("shape");
                onClose();
              }}
            >
              Formation…
            </button>
            <button
              type="button"
              className="mgr-btn"
              disabled={cb.disabled}
              onClick={() => {
                cb.openDialogTab?.("plan");
                onClose();
              }}
            >
              Match Plan…
            </button>
          </div>
        )}
      </div>
    );
  }

  // 2. Dugout Analyst Monitor
  if (target.kind === "dugout_tablet") {
    const hs = tel?.stats[0];
    const as = tel?.stats[1];
    const hPassPct = hs && hs.passes > 0 ? Math.round((hs.passes_completed / hs.passes) * 100) : 0;
    const aPassPct = as && as.passes > 0 ? Math.round((as.passes_completed / as.passes) * 100) : 0;
    return (
      <div className="mgr-actions">
        {tel && hs && as ? (
          <div className="mgr-telemetry-grid" aria-label="Live match statistics">
            <div className="mgr-tel-head">
              <span>{tel.homeName}</span>
              <strong>
                {tel.score[0]} – {tel.score[1]}
              </strong>
              <span>{tel.awayName}</span>
            </div>
            <div className="mgr-tel-row">
              <span>{Math.round(hs.possession)}%</span>
              <span className="mgr-tel-lbl">Possession</span>
              <span>{Math.round(as.possession)}%</span>
            </div>
            <div className="mgr-tel-row">
              <span>
                {hs.shots} ({hs.on_target})
              </span>
              <span className="mgr-tel-lbl">Shots (On)</span>
              <span>
                {as.shots} ({as.on_target})
              </span>
            </div>
            <div className="mgr-tel-row">
              <span>{hs.xg.toFixed(2)}</span>
              <span className="mgr-tel-lbl">xG</span>
              <span>{as.xg.toFixed(2)}</span>
            </div>
            <div className="mgr-tel-row">
              <span>{hPassPct}%</span>
              <span className="mgr-tel-lbl">Pass Acc</span>
              <span>{aPassPct}%</span>
            </div>
            <div className="mgr-tel-row">
              <span>
                {hs.corners} · {hs.fouls}f
              </span>
              <span className="mgr-tel-lbl">Corners / Fouls</span>
              <span>
                {as.corners} · {as.fouls}f
              </span>
            </div>
          </div>
        ) : (
          <p className="mgr-muted">Live match feed is waiting for kickoff telemetry.</p>
        )}

        <div className="mgr-section">
          <div className="mgr-section-label">Video &amp; Heatmaps</div>
          <div className="mgr-action-grid">
            {cb.openHeatmap && (
              <>
                <button
                  type="button"
                  className="mgr-btn"
                  onClick={() => {
                    cb.openHeatmap?.(side);
                    onClose();
                  }}
                >
                  Our Heatmap
                </button>
                <button
                  type="button"
                  className="mgr-btn"
                  onClick={() => {
                    cb.openHeatmap?.(oppSide);
                    onClose();
                  }}
                >
                  Opposition Heatmap
                </button>
              </>
            )}
            {cb.onSwitchCamera && (
              <>
                <button
                  type="button"
                  className="mgr-btn"
                  onClick={() => {
                    cb.onSwitchCamera?.("coOp");
                    onClose();
                  }}
                >
                  Co-Op Analyst Cam
                </button>
                <button
                  type="button"
                  className="mgr-btn"
                  onClick={() => {
                    cb.onSwitchCamera?.("broadcast");
                    onClose();
                  }}
                >
                  Broadcast Feed
                </button>
              </>
            )}
          </div>
        </div>
        {cb.openDialogTab && (
          <div className="mgr-panel-footer">
            <button
              type="button"
              className="mgr-btn is-primary"
              onClick={() => {
                cb.openDialogTab?.("analysis");
                onClose();
              }}
            >
              Full Analysis…
            </button>
          </div>
        )}
      </div>
    );
  }

  // 3. Manager's Dugout Seat
  if (target.kind === "manager_seat") {
    return (
      <div className="mgr-actions">
        <div className="mgr-section">
          <div className="mgr-section-label">Shout to the Whole Team</div>
          <div className="mgr-action-grid">
            {QUICK_SHOUTS.map(([key, label, tip]) => (
              <button
                key={key}
                type="button"
                className="mgr-btn"
                title={tip}
                disabled={working || cb.disabled || !cb.teamShout}
                onClick={() =>
                  cb.teamShout &&
                  void runAction(`Team shout: ${label}`, "Pitch", () => cb.teamShout!(key))
                }
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {(cb.onSwitchCamera || cb.openDialogTab) && (
          <div className="mgr-panel-footer">
            {cb.openDialogTab && (
              <button
                type="button"
                className="mgr-btn"
                disabled={cb.disabled}
                onClick={() => {
                  cb.openDialogTab?.("talk");
                  onClose();
                }}
              >
                Team Talk…
              </button>
            )}
            {cb.onSwitchCamera && (
              <button
                type="button"
                className="mgr-btn is-primary"
                onClick={() => {
                  cb.onSwitchCamera?.("dugoutSeat");
                  onClose();
                }}
              >
                Sit in Dugout
              </button>
            )}
          </div>
        )}
      </div>
    );
  }

  // 4. Water Bottle Crate & Drinks Station
  if (target.kind === "water_crate") {
    const tiredThree = [...(tel?.squadFitness ?? [])]
      .sort((a, b) => a.energy - b.energy)
      .slice(0, 3);
    return (
      <div className="mgr-actions">
        {tiredThree.length > 0 && (
          <div className="mgr-section">
            <div className="mgr-section-label">Lowest Energy on Pitch</div>
            <div className="mgr-fitness-list">
              {tiredThree.map((p) => (
                <div key={p.id} className="mgr-fitness-row">
                  <span className="mgr-fitness-name">
                    <span className="mgr-fitness-num">#{p.number}</span>
                    <span className="mgr-fitness-player">{p.name}</span>
                    <span className="mgr-fitness-pos">{p.position}</span>
                  </span>
                  <div className="mgr-fitness-bar" aria-label={`Energy ${Math.round(p.energy * 100)}%`}>
                    <span
                      style={{ width: `${Math.round(p.energy * 100)}%` }}
                      className={p.energy < 0.45 ? "is-low" : p.energy < 0.7 ? "is-mid" : "is-ok"}
                    />
                  </div>
                  <span className="mgr-fitness-pct">{Math.round(p.energy * 100)}%</span>
                </div>
              ))}
            </div>
          </div>
        )}

        <div className="mgr-chip-row">
          <button
            type="button"
            className="mgr-btn mgr-risk-heated"
            disabled={working}
            onClick={() => {
              cb.onKickBottle?.();
              onAppendLog(
                "Booted a water bottle down the touchline!",
                "Touchline",
                "The bottle bounces skidding past the technical area line — the crowd roars.",
                "Physical outburst",
              );
            }}
          >
            Kick water bottle!
          </button>
          {cb.onConfrontKick && cb.confrontReady && (
            <button
              type="button"
              className="mgr-btn mgr-risk-reckless"
              disabled={working || cb.disabled}
              onClick={async () => {
                cb.onKickBottle?.();
                setLocalBusy(true);
                try {
                  await cb.onConfrontKick?.();
                } catch (err) {
                  onAppendLog("Kicked the water bottle toward the touchline!", null, String(err));
                } finally {
                  setLocalBusy(false);
                }
              }}
            >
              Kick bottle &amp; fume at official
            </button>
          )}
          <button
            type="button"
            className="mgr-btn"
            disabled={working || cb.disabled}
            onClick={() => {
              if (cb.teamShout) {
                void runAction("Grabbed a drink · Calm down", "Pitch", () => cb.teamShout!("calm_down"));
              } else {
                onAppendLog("Took a sip of water.", "Touchline", "Steadied yourself on the touchline.");
              }
            }}
          >
            Take a drink &amp; calm team
          </button>
        </div>
      </div>
    );
  }

  // 5. Medical / Physio Cooler
  if (target.kind === "physio_bag") {
    const sorted = [...(tel?.squadFitness ?? [])]
      .sort((a, b) => Number(b.injured) - Number(a.injured) || a.fitness - b.fitness)
      .slice(0, 5);
    const subsLeft = tel ? Math.max(0, tel.maxSubs - tel.subsUsed[side]) : null;
    return (
      <div className="mgr-actions">
        {tel && (
          <div className="mgr-prop-banner">
            <strong>Squad Condition</strong>
            <span className="mgr-muted">
              Subs left: {subsLeft}/{tel.maxSubs}
            </span>
          </div>
        )}
        {sorted.length > 0 ? (
          <div className="mgr-fitness-list" aria-label="Lowest condition starters">
            {sorted.map((p) => (
              <div key={p.id} className="mgr-fitness-row">
                <span className="mgr-fitness-name">
                  <span className="mgr-fitness-num">#{p.number}</span>
                  <span className="mgr-fitness-player">{p.name}</span>
                  <span className="mgr-fitness-pos">{p.position}</span>
                  {p.injured && <span className="mgr-badge-knock">KNOCK</span>}
                  {p.yellow > 0 && <span className="mgr-badge-yc">YC</span>}
                </span>
                <div className="mgr-fitness-bar" aria-label={`Condition ${Math.round(p.fitness * 100)}%`}>
                  <span
                    style={{ width: `${Math.round(p.fitness * 100)}%` }}
                    className={p.injured || p.fitness < 0.6 ? "is-low" : p.fitness < 0.76 ? "is-mid" : "is-ok"}
                  />
                </div>
                <span className="mgr-fitness-pct">{Math.round(p.fitness * 100)}%</span>
              </div>
            ))}
          </div>
        ) : (
          <p className="mgr-muted">All starters look sharp — no knocks reported.</p>
        )}

        <div className="mgr-panel-footer">
          {cb.benchLoading ? (
            <button type="button" className="mgr-btn" disabled>
              Checking physio…
            </button>
          ) : cb.onAskPhysio ? (
            <button
              type="button"
              className="mgr-btn"
              disabled={working || cb.disabled}
              onClick={() =>
                void runAction(
                  "Who's carrying a knock or flagging?",
                  cb.physioPerson?.name ?? "Head Physio",
                  () => cb.onAskPhysio!(),
                )
              }
            >
              Ask Head Physio
            </button>
          ) : null}
          {cb.openSubs && (
            <button
              type="button"
              className="mgr-btn is-primary"
              disabled={cb.disabled}
              onClick={() => {
                cb.openSubs?.();
                onClose();
              }}
            >
              Open Substitutions…
            </button>
          )}
        </div>
      </div>
    );
  }

  // 6. Phase 3 Pitchside Broadcast TV Camera Rig
  if (target.kind === "tv_camera") {
    return (
      <div className="mgr-actions">
        <div className="mgr-prop-banner">
          <strong>Live Broadcast Rig</strong>
          <span className="mgr-muted">
            {tel ? `${tel.homeName} ${tel.score[0]} – ${tel.score[1]} ${tel.awayName}` : "Pitchside OB Feed"}
          </span>
        </div>
        <div className="mgr-section">
          <div className="mgr-section-label">Live Camera Feeds</div>
          <div className="mgr-action-grid">
            {cb.onSwitchCamera && (
              <>
                <button
                  type="button"
                  className="mgr-btn is-primary"
                  onClick={() => {
                    cb.onSwitchCamera?.("director");
                    onClose();
                  }}
                >
                  Dynamic TV Feed
                </button>
                <button
                  type="button"
                  className="mgr-btn"
                  onClick={() => {
                    cb.onSwitchCamera?.("broadcast");
                    onClose();
                  }}
                >
                  Main Broadcast
                </button>
                <button
                  type="button"
                  className="mgr-btn"
                  onClick={() => {
                    cb.onSwitchCamera?.("coOp");
                    onClose();
                  }}
                >
                  Co-Op Tactical
                </button>
              </>
            )}
          </div>
        </div>
        <div className="mgr-section">
          <div className="mgr-section-label">Touchline Presence</div>
          <div className="mgr-chip-row">
            <button
              type="button"
              className="mgr-btn"
              disabled={working || cb.disabled}
              onClick={() => {
                if (cb.teamShout) {
                  void runAction(
                    "Pumped fist toward the pitchside camera",
                    "Broadcast",
                    () => cb.teamShout!("encourage"),
                    "Live on air",
                  );
                } else {
                  onAppendLog(
                    "Pumped fist toward the pitchside camera",
                    "Broadcast",
                    "The red tally light glows as the director lingers on your reaction.",
                    "Live on air",
                  );
                }
              }}
            >
              Play to the cameras
            </button>
            <button
              type="button"
              className="mgr-btn"
              disabled={working}
              onClick={() =>
                onAppendLog(
                  "Waved the TV camera away from the technical area",
                  "Camera Operator",
                  "Fair enough, boss — pulling the lens back toward midfield.",
                )
              }
            >
              Wave camera away
            </button>
          </div>
        </div>
      </div>
    );
  }

  return null;
}
