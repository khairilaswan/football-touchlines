import { useMemo, useState } from "react";
import type { Id, LiveSnapshot, LiveStart, MatchDetails, Position } from "../../../types";
import type { MatchdayOverview } from "../../../pds/types";
import Crest from "../../../components/Crest";
import Kit from "../../../components/Kit";
import { resolveAwayKit } from "./kitColors";
import TeamTalk, { type TalkRoomScene, type Talks } from "./TeamTalk";
import {
  buildSocialRoundup,
  buildStaffReaction,
  dressingRoomSubtitle,
  PREMATCH_STEPS,
  summarizeSquadMood,
  surname,
  type PreMatchStage,
} from "./preMatchSequence";
import "./pre-match-stage.css";

const WEATHER_LABEL: Record<string, string> = {
  clear: "Clear skies",
  sunny: "Sunny",
  cloudy: "Overcast",
  rain: "Rain",
  heavy_rain: "Heavy rain",
  windy: "Breezy",
  snow: "Snow",
  fog: "Misty",
};

const POS_ORDER: Record<Position, number> = {
  GK: 0,
  LB: 1,
  CB: 2,
  RB: 3,
  DM: 4,
  CM: 5,
  AM: 6,
  LW: 7,
  RW: 8,
  ST: 9,
};

function pitchQualityLabel(v: number): string {
  if (v >= 85) return "Excellent";
  if (v >= 70) return "Very good";
  if (v >= 55) return "Good";
  if (v >= 40) return "Worn";
  return "Heavy";
}

function CompactForm({ form }: { form: string }) {
  const items = form.trim().toUpperCase().slice(-5).split("");
  if (items.length === 0) return null;
  return (
    <span className="pmd-form-pills" aria-label={`Recent form ${items.join(" ")}`}>
      {items.map((c, i) => (
        <span key={`${c}-${i}`} className={`pmd-form-dot ${c === "W" ? "is-w" : c === "L" ? "is-l" : "is-d"}`}>
          {c}
        </span>
      ))}
    </span>
  );
}

export interface PreMatchDressingRoomProps {
  stage?: Extract<PreMatchStage, "team_news" | "dressing_room">;
  start: LiveStart;
  snapshot?: LiveSnapshot;
  details?: MatchDetails | null;
  pds?: MatchdayOverview | null;
  homeFormation: string;
  awayFormation: string;
  name?: (id: Id) => string;
  talks: Talks;
  onTalk?: (t: Talks) => void;
  onSnapshot?: (s: LiveSnapshot) => void;
  /** For the team talk in the 3D dressing room. */
  talkScene?: TalkRoomScene;
  onSelectStage?: (stage: Extract<PreMatchStage, "team_news" | "dressing_room">) => void;
  onOpenTactics: () => void;
  onProceedToPreview?: () => void;
  onSkipToKickOff?: () => void;
  /** Compact audio mute state & toggle shown while live match header is hidden in pre-match cinema mode. */
  crowdMuted?: boolean;
  onToggleCrowdMute?: () => void;
  /** Legacy preview callbacks kept optional for standalone demo harnesses. */
  onOpenTalk?: () => void;
  onKickOff?: () => void;
}

/**
 * V4 Super Sunday Pre-Match Stage rendered in place of the live pitch while the
 * teams are in the tunnel / dressing room:
 *  - Step 1 (`team_news`): 3-column V4 Matchday Desk (Assistant Report, Official Team Sheet, Kickfeed Pulse).
 *  - Step 2 (`dressing_room`): Inline mount of the existing `TeamTalk` component with live squad mood telemetry.
 */
export default function PreMatchDressingRoom({
  stage = "team_news",
  start,
  snapshot = start.snapshot,
  details = null,
  pds = null,
  homeFormation,
  awayFormation,
  name,
  talks,
  onTalk,
  onSnapshot,
  talkScene,
  onSelectStage,
  onOpenTactics,
  onProceedToPreview,
  onSkipToKickOff,
  crowdMuted,
  onToggleCrowdMute,
  onOpenTalk,
  onKickOff,
}: PreMatchDressingRoomProps) {
  const { home, away, side } = start;
  const [localStage, setLocalStage] = useState<Extract<PreMatchStage, "team_news" | "dressing_room">>(stage);
  const activeStage = onSelectStage ? stage : localStage;
  const handleSelectStage = (next: Extract<PreMatchStage, "team_news" | "dressing_room">) => {
    if (onSelectStage) {
      onSelectStage(next);
    } else if (next === "dressing_room" && onOpenTalk) {
      onOpenTalk();
    } else {
      setLocalStage(next);
    }
  };
  const handleProceed = onProceedToPreview ?? onKickOff ?? (() => {});
  const handleSkip = onSkipToKickOff ?? onKickOff ?? (() => {});
  const resolveName = useMemo(() => {
    if (name) return name;
    const map = new Map<Id, string>();
    for (const p of [...home.starters, ...home.bench, ...away.starters, ...away.bench]) map.set(p.id, p.name);
    return (id: Id) => map.get(id) ?? "?";
  }, [name, home, away]);
  const [rosterTab, setRosterTab] = useState<"xi" | "bench">("xi");
  const awayKit = useMemo(
    () => resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary),
    [home.kit_primary, away.kit_primary, away.kit_secondary],
  );
  const mine = side === 0 ? home : away;
  const individualCount = Object.keys(talks.players ?? {}).length;
  const talked = Boolean(talks.team) || individualCount > 0 || Boolean(talks.guest);

  const homeXI = useMemo(
    () => [...home.starters].sort((a, b) => (POS_ORDER[a.natural_position] ?? 99) - (POS_ORDER[b.natural_position] ?? 99)),
    [home.starters],
  );
  const awayXI = useMemo(
    () => [...away.starters].sort((a, b) => (POS_ORDER[a.natural_position] ?? 99) - (POS_ORDER[b.natural_position] ?? 99)),
    [away.starters],
  );

  const myLivePlayers = useMemo(
    () => snapshot.players.filter((p) => p.team === side && p.on_pitch),
    [snapshot.players, side],
  );
  const myBenchIds = useMemo(() => mine.bench.map((b) => b.id), [mine.bench]);
  const teamMood = snapshot.mood?.[side] ?? 0;
  const teamFire = snapshot.fire?.[side] ?? 0;
  const teamFocus = snapshot.focus?.[side] ?? 0;
  const mood = useMemo(
    () => summarizeSquadMood(myLivePlayers, { teamMood, teamFire, teamFocus, pds }),
    [myLivePlayers, teamMood, teamFire, teamFocus, pds],
  );
  const staffReport = useMemo(() => buildStaffReaction(start, details, pds), [start, details, pds]);
  const socialPosts = useMemo(() => buildSocialRoundup(start, details, pds), [start, details, pds]);

  const h2hTally = useMemo(() => {
    const ms = details?.meetings ?? [];
    if (ms.length === 0) return null;
    let hw = 0;
    let aw = 0;
    let d = 0;
    for (const m of ms) {
      if (m.home_goals === m.away_goals) d += 1;
      else if ((m.home_goals > m.away_goals ? m.home : m.away) === home.name) hw += 1;
      else aw += 1;
    }
    return { hw, d, aw };
  }, [details?.meetings, home.name]);

  const weatherText = WEATHER_LABEL[String(start.weather).toLowerCase()] ?? String(start.weather);
  const tempText = start.conditions?.temperature != null ? `${Math.round(start.conditions.temperature)}°C` : null;
  const pitchText = start.conditions?.pitch != null ? `Pitch: ${start.conditions.pitch_label || pitchQualityLabel(start.conditions.pitch)}` : null;
  const refText = start.conditions?.referee_name ? `Ref: ${start.conditions.referee_name}` : null;
  const crowdText = (start.attendance ?? 0) > 0 ? `Crowd ${start.attendance!.toLocaleString()}` : null;

  return (
    <section
      className={`pmd-stage is-${activeStage}`}
      aria-label={activeStage === "team_news" ? "Pre-match team news" : "Pre-match dressing room team talk"}
      data-testid="prematch-dressing-room"
      style={
        {
          "--pmd-home-color": home.kit_primary,
          "--pmd-away-color": awayKit.primary,
        } as React.CSSProperties
      }
    >
      <div className="pmd-backdrop-glow" aria-hidden="true" />

      <div className="pmd-inner">
        {/* Top V4 Broadcast Stepper + Stage Action Header */}
        <header className="pmd-top-strip">
          <nav className="pmd-stepper" aria-label="Pre-match opening sequence">
            {PREMATCH_STEPS.filter((st) => start.controls || st.id !== "dressing_room").map((st, idx) => {
              const isCurrent = st.id === activeStage;
              const isDone = activeStage === "dressing_room" && st.id === "team_news";
              const canJump = st.id === "team_news" || (start.controls && st.id === "dressing_room");
              return (
                <button
                  key={st.id}
                  type="button"
                  className={`pmd-step${isCurrent ? " is-current" : ""}${isDone ? " is-done" : ""}`}
                  disabled={!canJump}
                  onClick={() => {
                    if (st.id === "team_news" || (start.controls && st.id === "dressing_room")) handleSelectStage(st.id);
                  }}
                >
                  <span className="pmd-step-num">{isDone ? "✓" : idx + 1}</span>
                  <span>{st.label}</span>
                </button>
              );
            })}
          </nav>

          <div className="pmd-top-cta-group">
            {onToggleCrowdMute && (
              <button
                type="button"
                className={`secondary small v4-sec-gloss pmd-mute-btn${crowdMuted ? " is-muted" : ""}`}
                onClick={onToggleCrowdMute}
                aria-label={crowdMuted ? "Unmute match audio" : "Mute match audio"}
                aria-pressed={Boolean(crowdMuted)}
                data-tip={crowdMuted ? "Unmute crowd audio" : "Mute crowd audio"}
              >
                <span aria-hidden="true">{crowdMuted ? "🔇" : "🔊"}</span>
              </button>
            )}
            {start.controls && (
              <button type="button" className="secondary small v4-sec-gloss" onClick={onOpenTactics}>
                Tactics &amp; Subs
              </button>
            )}
            <button
              type="button"
              className="secondary small v4-sec-gloss"
              onClick={handleSkip}
              data-tip="Skip straight to live kick-off"
            >
              Skip »
            </button>
            {activeStage === "team_news" && start.controls ? (
              <button
                type="button"
                className="v4-cta-gloss small pmd-btn-primary"
                onClick={() => handleSelectStage("dressing_room")}
              >
                Dressing Room →
              </button>
            ) : (
              <button
                type="button"
                className="v4-cta-gloss small pmd-btn-primary"
                onClick={handleProceed}
              >
                Match Preview →
              </button>
            )}
          </div>
        </header>

        {/* Quiet unboxed matchday metadata line */}
        <div className="pmd-meta-bar">
          <span className="pmd-live-ribbon">
            <span>{activeStage === "team_news" ? "TEAM NEWS" : "DRESSING ROOM"}</span>
          </span>
          <span>{start.competition}</span>
          <span aria-hidden="true">·</span>
          <span>{start.stadium}</span>
          {crowdText && (
            <>
              <span aria-hidden="true">·</span>
              <span>{crowdText}</span>
            </>
          )}
          <span aria-hidden="true">·</span>
          <span>
            {weatherText}
            {tempText ? ` (${tempText})` : ""}
          </span>
          {pitchText && (
            <>
              <span aria-hidden="true">·</span>
              <span>{pitchText}</span>
            </>
          )}
          {refText && (
            <>
              <span aria-hidden="true">·</span>
              <span>{refText}</span>
            </>
          )}
        </div>

        {activeStage === "team_news" ? (
          <>
            {/* Compact V4 Broadcast Matchup Banner */}
            <div className="pmd-matchup">
              <div className="pmd-club is-home">
                <div className="pmd-badges">
                  <Crest club={home.club_id} seed={home.club_id} primary={home.kit_primary} secondary={home.kit_secondary} code={home.short_name.slice(0, 3).toUpperCase()} size={42} />
                  <Kit primary={home.kit_primary} secondary={home.kit_secondary} pattern={home.kit?.pattern ?? undefined} details={home.kit?.details} size={30} />
                </div>
                <div className="pmd-club-info">
                  <div className="pmd-club-name">{home.name}</div>
                  <div className="pmd-club-sub">
                    {home.manager_name ? `${home.manager_name} · ` : ""}
                    {homeFormation}
                    {side === 0 ? " · Your XI" : ""}
                  </div>
                </div>
              </div>

              <div className="pmd-vs-block">
                <span className="pmd-vs-kicker">OFFICIAL SHEETS</span>
                <strong className="pmd-vs-mark">VS</strong>
                <span className="pmd-vs-note">{details?.kickoff ? `KO ${details.kickoff}` : "Teams confirmed"}</span>
              </div>

              <div className="pmd-club is-away">
                <div className="pmd-club-info is-right">
                  <div className="pmd-club-name">{away.name}</div>
                  <div className="pmd-club-sub">
                    {side === 1 ? "Your XI · " : ""}
                    {awayFormation}
                    {away.manager_name ? ` · ${away.manager_name}` : ""}
                  </div>
                </div>
                <div className="pmd-badges">
                  <Kit primary={awayKit.primary} secondary={awayKit.secondary} size={30} />
                  <Crest club={away.club_id} seed={away.club_id} primary={awayKit.primary} secondary={awayKit.secondary} code={away.short_name.slice(0, 3).toUpperCase()} size={42} />
                </div>
              </div>
            </div>

            {/* V4 3-Column Matchday Desk: Assistant Report | Official Roster | Kickfeed Pulse */}
            <div className="pmd-desk-grid">
              {/* LEFT: Assistant Reaction to Team News */}
              <article className="pmd-glass-card pmd-staff-col">
                <div className="pmd-card-head">
                  <strong>Staff Reaction</strong>
                  <span>{staffReport.opponentFormation}</span>
                </div>

                {(staffReport.changesIn.length > 0 || staffReport.changesOut.length > 0) && (
                  <ul className="pmd-changes-list" aria-label="Opposition lineup changes">
                    {staffReport.changesIn.slice(0, 4).map((p) => (
                      <li key={`in-${p}`} className="is-in">
                        <span>{p}</span>
                        <span className="pmd-arrow" aria-label="Brought in">▲</span>
                      </li>
                    ))}
                    {staffReport.changesOut.slice(0, 4).map((p) => (
                      <li key={`out-${p}`} className="is-out">
                        <span>{p}</span>
                        <span className="pmd-arrow" aria-label="Dropped">▼</span>
                      </li>
                    ))}
                  </ul>
                )}

                <p className="pmd-staff-note">{staffReport.summary}</p>

                {staffReport.intel.length > 0 && (
                  <div className="pmd-mini-block">
                    <span className="pmd-mini-label">Opposition Watch</span>
                    <div className="pmd-chip-list">
                      {staffReport.intel.map((it) => (
                        <span key={it.id} className="pmd-intel-chip">
                          <strong>{surname(it.name)}</strong> · {it.label}
                        </span>
                      ))}
                    </div>
                  </div>
                )}

                {staffReport.absentees.length > 0 && (
                  <div className="pmd-mini-block">
                    <span className="pmd-mini-label">Missing for {staffReport.opponentName}</span>
                    <ul className="pmd-absent-list">
                      {staffReport.absentees.map((a) => (
                        <li key={a.name}>
                          <span>{surname(a.name)}</span>
                          <small>{a.reason}</small>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}

                <div className="pmd-staff-sig">
                  <span>{staffReport.advisorName}</span>
                  <small>Assistant Report</small>
                </div>
              </article>

              {/* CENTER: V4 Smoked-Glass Official Team Sheet */}
              <article className="pmd-glass-card pmd-roster-col">
                <div className="pmd-card-head">
                  <strong>Official Team Sheet</strong>
                  <div className="pmd-roster-tabs" role="tablist" aria-label="Team sheet view">
                    <button
                      type="button"
                      role="tab"
                      aria-selected={rosterTab === "xi"}
                      className={rosterTab === "xi" ? "is-on" : ""}
                      onClick={() => setRosterTab("xi")}
                    >
                      Starting XI
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={rosterTab === "bench"}
                      className={rosterTab === "bench" ? "is-on" : ""}
                      onClick={() => setRosterTab("bench")}
                    >
                      Bench ({home.bench.length})
                    </button>
                  </div>
                </div>

                <div className="pmd-roster-split">
                  <div className="pmd-roster-side">
                    <div className="pmd-roster-side-head" style={{ borderColor: home.kit_primary }}>
                      <strong>{home.short_name}</strong>
                      <span>{homeFormation}</span>
                    </div>
                    <ul className="pmd-roster-list">
                      {(rosterTab === "xi" ? homeXI : home.bench).map((p) => (
                        <li key={p.id} className="pmd-roster-row">
                          <span className={`pos pos-${p.natural_position}`}>{p.natural_position}</span>
                          <span className="pmd-xi-num">{p.number}</span>
                          <span className="pmd-xi-name">
                            {surname(p.name)}
                            {home.captain_id === p.id && <em className="pmd-cap">C</em>}
                          </span>
                        </li>
                      ))}
                    </ul>
                  </div>

                  <div className="pmd-roster-side">
                    <div className="pmd-roster-side-head" style={{ borderColor: awayKit.primary }}>
                      <strong>{away.short_name}</strong>
                      <span>{awayFormation}</span>
                    </div>
                    <ul className="pmd-roster-list">
                      {(rosterTab === "xi" ? awayXI : away.bench).map((p) => (
                        <li key={p.id} className="pmd-roster-row">
                          <span className={`pos pos-${p.natural_position}`}>{p.natural_position}</span>
                          <span className="pmd-xi-num">{p.number}</span>
                          <span className="pmd-xi-name">
                            {surname(p.name)}
                            {away.captain_id === p.id && <em className="pmd-cap">C</em>}
                          </span>
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>

                {start.conditions?.referee_name && (
                  <div className="pmd-roster-foot">
                    Match Official: <strong>{start.conditions.referee_name}</strong>
                  </div>
                )}
              </article>

              {/* RIGHT: Kickfeed Matchday Pulse & Form */}
              <article className="pmd-glass-card pmd-social-col">
                <div className="pmd-card-head">
                  <strong>Kickfeed Pulse</strong>
                  <span>LIVE</span>
                </div>

                {(details?.standing[0] || details?.standing[1] || h2hTally) && (
                  <div className="pmd-form-card">
                    {details?.standing[0]?.form && (
                      <div className="pmd-form-line">
                        <span className="pmd-form-team">{home.short_name}</span>
                        <CompactForm form={details.standing[0].form} />
                      </div>
                    )}
                    {details?.standing[1]?.form && (
                      <div className="pmd-form-line">
                        <span className="pmd-form-team">{away.short_name}</span>
                        <CompactForm form={details.standing[1].form} />
                      </div>
                    )}
                    {h2hTally && (
                      <div className="pmd-h2h-line">
                        <span>Head-to-Head</span>
                        <strong>
                          {home.short_name} {h2hTally.hw}W · {h2hTally.d}D · {h2hTally.aw}W {away.short_name}
                        </strong>
                      </div>
                    )}
                  </div>
                )}

                <div className="pmd-social-list">
                  {socialPosts.map((post) => (
                    <div key={post.id} className={`pmd-social-post tone-${post.tone}`}>
                      <div className="pmd-social-head">
                        <span className="pmd-social-avatar" aria-hidden="true">{post.initials}</span>
                        <div className="pmd-social-who">
                          <strong>{post.author}</strong>
                          <span>{post.handle} · Just now</span>
                        </div>
                      </div>
                      <p className="pmd-social-body">{post.text}</p>
                      <div className="pmd-social-meta">♥ {post.likes.toLocaleString()}</div>
                    </div>
                  ))}
                </div>
              </article>
            </div>
          </>
        ) : (
          /* STEP 2: DRESSING ROOM — Inline mount of existing TeamTalk.tsx */
          <div className="pmd-dressing-wrap" data-testid="prematch-inline-teamtalk">
            <div className="pmd-mood-strip">
              <div className="pmd-mood-title">
                <strong>{mine.name} Dressing Room</strong>
                <span>
                  {talked
                    ? `${talks.team ? "Team addressed" : talks.guest ? `${talks.guest} spoke` : "Ready"}${individualCount > 0 ? ` · ${individualCount} individual ${individualCount === 1 ? "word" : "words"}` : ""} — head out for broadcast build-up when ready.`
                    : dressingRoomSubtitle(start)}
                </span>
              </div>
              <div className="pmd-mood-pills" aria-label="Dressing room mood summary">
                {mood.inspired > 0 && <span className="pmd-mpill is-inspired">Inspired {mood.inspired}</span>}
                {mood.focused > 0 && <span className="pmd-mpill is-focused">Focused {mood.focused}</span>}
                {mood.motivated > 0 && <span className="pmd-mpill is-motivated">Motivated {mood.motivated}</span>}
                {mood.composed > 0 && <span className="pmd-mpill is-composed">Composed {mood.composed}</span>}
                {mood.tense > 0 && <span className="pmd-mpill is-tense">Tense {mood.tense}</span>}
              </div>
            </div>

            <div className="pmd-inline-talk-surface">
              <TeamTalk
                phase="pre_match"
                side={side}
                snapshot={snapshot}
                players={myLivePlayers}
                bench={myBenchIds}
                name={resolveName}
                talks={talks}
                onTalk={onTalk ?? (() => {})}
                onSnapshot={onSnapshot ?? (() => {})}
                scene={talkScene}
              />
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
