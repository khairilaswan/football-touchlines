import { useMemo, useState, type CSSProperties } from "react";
import {
  PREVIEW_PLAYERS,
  formatImpactArrow,
  resolvePdsAttrV2,
  resolveRoleHighlight,
  trendMeta,
  type AttrScaleMode,
  type CluesPlacement,
  type PassivePlacement,
  type PdsDisplayOption,
  type PdsPreviewMode,
  type PreviewAttrEntry,
  type PreviewCounterplayAction,
} from "./playerAttributesPreviewHelpers";
import "./player-attributes-preview.css";

interface PlayerAttributesPreviewProps {
  ratingScale?: AttrScaleMode;
}

function MiniStars({ value }: { value: number }) {
  const stars = [1, 2, 3, 4, 5];
  return (
    <span className="pap-stars" aria-label={`${value} out of 5 stars`}>
      {stars.map((idx) => {
        const full = value >= idx;
        const half = !full && value >= idx - 0.5;
        return (
          <svg
            key={idx}
            className="pap-star"
            viewBox="0 0 16 16"
            aria-hidden="true"
          >
            {half ? (
              <>
                <defs>
                  <linearGradient id={`pap-half-${idx}`} x1="0" x2="1" y1="0" y2="0">
                    <stop offset="50%" stopColor="#facc15" />
                    <stop offset="50%" stopColor="rgba(255,255,255,0.18)" />
                  </linearGradient>
                </defs>
                <path
                  d="M8 1.2l2.1 4.3 4.7.7-3.4 3.3.8 4.7L8 12l-4.2 2.2.8-4.7-3.4-3.3 4.7-.7L8 1.2z"
                  fill={`url(#pap-half-${idx})`}
                />
              </>
            ) : (
              <path
                d="M8 1.2l2.1 4.3 4.7.7-3.4 3.3.8 4.7L8 12l-4.2 2.2.8-4.7-3.4-3.3 4.7-.7L8 1.2z"
                fill={full ? "#facc15" : "rgba(255,255,255,0.18)"}
              />
            )}
          </svg>
        );
      })}
    </span>
  );
}

export default function PlayerAttributesPreview({
  ratingScale = "20",
}: PlayerAttributesPreviewProps) {
  // Interactive toggles for all 3 PDS v2 brainstorm questions
  const [pdsMode, setPdsMode] = useState<PdsPreviewMode>("matchday");
  const [pdsOption, setPdsOption] = useState<PdsDisplayOption>("clean-badge");
  const [showLiveNumbers, setShowLiveNumbers] = useState<boolean>(true);
  const [cluesPlacement, setCluesPlacement] = useState<CluesPlacement>("ribbon");
  const [passivePlacement, setPassivePlacement] = useState<PassivePlacement>("profile");

  const [playerId, setPlayerId] = useState<string>(PREVIEW_PLAYERS[0].id);
  const [activeRoleId, setActiveRoleId] = useState<string>(PREVIEW_PLAYERS[0].roles[0].id);
  const [localScale, setLocalScale] = useState<AttrScaleMode>("20");

  // Interactive counterplay state (cooldown + cleared negative state + feedback)
  const [usedActions, setUsedActions] = useState<Set<string>>(new Set());
  const [clearedStates, setClearedStates] = useState<Set<string>>(new Set());
  const [outcomeText, setOutcomeText] = useState<string | null>(null);

  const [lastPropScale, setLastPropScale] = useState<AttrScaleMode>(ratingScale);
  if (ratingScale !== lastPropScale) {
    setLastPropScale(ratingScale);
    setLocalScale(ratingScale);
  }

  const player = useMemo(
    () => PREVIEW_PLAYERS.find((p) => p.id === playerId) ?? PREVIEW_PLAYERS[0],
    [playerId],
  );

  const { keySet, prefSet, activeRole } = useMemo(
    () => resolveRoleHighlight(player.roles, activeRoleId),
    [player.roles, activeRoleId],
  );

  const activeMoodStates = useMemo(
    () => player.pdsStates.filter((s) => !s.passive && !clearedStates.has(s.id)),
    [player.pdsStates, clearedStates],
  );

  const passiveStates = useMemo(
    () => player.pdsStates.filter((s) => s.passive),
    [player.pdsStates],
  );

  function handleSelectPlayer(nextId: string) {
    setPlayerId(nextId);
    const nextPlayer = PREVIEW_PLAYERS.find((p) => p.id === nextId);
    setActiveRoleId(nextPlayer?.roles[0]?.id ?? "");
    setUsedActions(new Set());
    setClearedStates(new Set());
    setOutcomeText(null);
  }

  function handleRunCounterplay(act: PreviewCounterplayAction) {
    setUsedActions((prev) => new Set(prev).add(act.id));
    if (act.targetStateId) {
      setClearedStates((prev) => new Set(prev).add(act.targetStateId));
    }
    setOutcomeText(act.outcomeText);
  }

  function handleResetCounterplay() {
    setUsedActions(new Set());
    setClearedStates(new Set());
    setOutcomeText(null);
  }

  const showMatchdayArrows = pdsMode === "matchday" || (pdsMode === "numbers" && showLiveNumbers);

  function renderColHeader(
    title: string,
    area: keyof typeof player.matchdayImpact,
    isSub = false,
  ) {
    const rawImpact = player.matchdayImpact[area];
    // If counterplay cleared the negative state driving a physical/mental dip, reflect that live!
    const effectiveImpact =
      rawImpact < 0 && activeMoodStates.every((s) => s.good) ? 0 : rawImpact;
    const arrow = showMatchdayArrows ? formatImpactArrow(effectiveImpact) : null;

    return (
      <h4 className={isSub ? "sub" : undefined}>
        <span className="pap-col-head-left">
          <span>{title}</span>
          {arrow && (
            <span
              className={`pap-col-impact ${arrow.tone}`}
              data-tip={`${title}: ${arrow.tip}`}
            >
              {arrow.sym}
            </span>
          )}
        </span>
      </h4>
    );
  }

  function renderV4Row(attr: PreviewAttrEntry) {
    const isKey = keySet.has(attr.key);
    const isPref = !isKey && prefSet.has(attr.key);
    const trend = trendMeta(attr.trend);
    const resolved = resolvePdsAttrV2(
      attr,
      localScale,
      pdsMode,
      showLiveNumbers,
      clearedStates,
    );

    const tipParts = [attr.label];
    if (isKey) tipParts.push("Key attribute");
    else if (isPref) tipParts.push("Preferable attribute");
    if (resolved.pdsTooltip) tipParts.push(resolved.pdsTooltip);
    if (trend) tipParts.push(trend.label);

    const pdsBadgeCls =
      resolved.pdsState !== "none" ? `pds-${resolved.pdsState}` : "";

    const showMicroDelta =
      pdsMode === "numbers" && showLiveNumbers && pdsOption === "micro-delta";

    return (
      <div
        key={attr.key}
        className={`pap-attr-row ${isKey ? "is-key" : isPref ? "is-pref" : ""}`}
        data-tip={tipParts.join(" · ")}
      >
        <span className="pap-attr-name">{attr.label}</span>
        <span className="pap-attr-right">
          {/* Pure training arrow lane — never conflated with PDS */}
          <span
            className={`pap-trend-slot ${attr.trend ?? ""}`}
            aria-label={trend?.label}
          >
            {trend?.sym ?? ""}
          </span>

          {/* Option B micro-delta (only in Exact Numbers mode) */}
          {showMicroDelta && (
            <span
              className={`pap-pds-delta pds-${resolved.pdsState}`}
              aria-hidden={resolved.deltaText === null}
            >
              {resolved.deltaText ?? ""}
            </span>
          )}

          {/* Recessed numeric badge */}
          <span className={`pap-attr-num tier-${resolved.tier} ${pdsBadgeCls}`}>
            {resolved.displayVal}
          </span>
        </span>
      </div>
    );
  }

  const gkAverages = useMemo(() => {
    if (!player.isGk) return null;
    const byKey = new Map(
      [...player.columns.left, ...player.columns.middle, ...player.columns.right].map((a) => [
        a.key,
        a.val20,
      ]),
    );
    const avg = (keys: string[]) => {
      const vals = keys.map((k) => byKey.get(k) ?? 10);
      const mean = vals.reduce((s, n) => s + n, 0) / vals.length;
      return localScale === "20" ? mean.toFixed(1) : String(Math.round(mean * 5 - 2));
    };
    return [
      { label: "Saves", val: avg(["reflexes", "one_on_ones", "handling"]) },
      { label: "Command", val: avg(["aerial_reach", "command", "communication"]) },
      { label: "Dist.", val: avg(["kicking", "passing", "throwing"]) },
    ];
  }, [player, localScale]);

  const goodCount = activeMoodStates.filter((s) => s.good).length;
  const badCount = activeMoodStates.filter((s) => !s.good).length;

  return (
    <div
      className="pap-shell"
      data-testid="player-attributes-preview"
      style={{ "--pap-club": player.clubPrimary } as CSSProperties}
    >
      {/* Top Interactive Comparison Bar covering all 3 PDS v2 Brainstorm Questions */}
      <div className="pap-bar">
        <div className="pap-bar-title">
          <h1>Player Profile — PDS v2 + V4 Options Preview</h1>
          <p>
            3 Glass Cards &amp; Recessed Badges · Test all 3 PDS v2 regimes, Clues &amp; Counterplay placement, and Passive states placement.
          </p>
        </div>

        <div className="pap-controls">
          <div className="pap-ctrl-group">
            <span className="pap-ctrl-label">1. PDS Mode</span>
            <div className="pap-seg" role="group" aria-label="PDS v2 display mode">
              <button
                type="button"
                className={pdsMode === "midweek" ? "is-active" : ""}
                aria-pressed={pdsMode === "midweek"}
                onClick={() => setPdsMode("midweek")}
              >
                Midweek
              </button>
              <button
                type="button"
                className={pdsMode === "matchday" ? "is-active" : ""}
                aria-pressed={pdsMode === "matchday"}
                onClick={() => setPdsMode("matchday")}
              >
                Matchday
              </button>
              <button
                type="button"
                className={pdsMode === "numbers" ? "is-active" : ""}
                aria-pressed={pdsMode === "numbers"}
                onClick={() => setPdsMode("numbers")}
              >
                PDS Numbers On
              </button>
            </div>
          </div>

          {pdsMode === "numbers" && (
            <div className="pap-ctrl-group">
              <span className="pap-ctrl-label">Delta</span>
              <div className="pap-seg" role="group" aria-label="Numeric PDS badge style">
                <button
                  type="button"
                  className={pdsOption === "clean-badge" ? "is-active" : ""}
                  aria-pressed={pdsOption === "clean-badge"}
                  onClick={() => setPdsOption("clean-badge")}
                >
                  Clean Badges
                </button>
                <button
                  type="button"
                  className={pdsOption === "micro-delta" ? "is-active" : ""}
                  aria-pressed={pdsOption === "micro-delta"}
                  onClick={() => setPdsOption("micro-delta")}
                >
                  Micro Delta
                </button>
              </div>
            </div>
          )}

          <div className="pap-ctrl-group">
            <span className="pap-ctrl-label">2. Clues &amp; Actions</span>
            <div className="pap-seg" role="group" aria-label="Clues and counterplay placement">
              <button
                type="button"
                className={cluesPlacement === "ribbon" ? "is-active" : ""}
                aria-pressed={cluesPlacement === "ribbon"}
                onClick={() => setCluesPlacement("ribbon")}
              >
                Choice 1 · Top Ribbon
              </button>
              <button
                type="button"
                className={cluesPlacement === "dynamics" ? "is-active" : ""}
                aria-pressed={cluesPlacement === "dynamics"}
                onClick={() => setCluesPlacement("dynamics")}
              >
                Choice 2 · Dynamics Card
              </button>
            </div>
          </div>

          <div className="pap-ctrl-group">
            <span className="pap-ctrl-label">3. Passive States</span>
            <div className="pap-seg" role="group" aria-label="Passive states placement">
              <button
                type="button"
                className={passivePlacement === "profile" ? "is-active" : ""}
                aria-pressed={passivePlacement === "profile"}
                onClick={() => setPassivePlacement("profile")}
              >
                In Profile Card
              </button>
              <button
                type="button"
                className={passivePlacement === "mood-strip" ? "is-active" : ""}
                aria-pressed={passivePlacement === "mood-strip"}
                onClick={() => setPassivePlacement("mood-strip")}
              >
                In Mood Strip
              </button>
            </div>
          </div>

          <div className="pap-ctrl-group">
            <span className="pap-ctrl-label">Player</span>
            <div className="pap-seg" role="group" aria-label="Sample player">
              {PREVIEW_PLAYERS.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={player.id === p.id ? "is-active" : ""}
                  aria-pressed={player.id === p.id}
                  onClick={() => handleSelectPlayer(p.id)}
                >
                  {p.isGk ? "Goalkeeper" : "Outfield · RW"}
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>

      {/* Context Strip: V4 Broadcast Player Header */}
      <div className="pap-context-hero" aria-label="Player header context">
        <div className="pap-hero-left">
          <div className="pap-shirt-badge" aria-hidden="true">
            #{player.shirtNumber}
          </div>
          <div className="pap-hero-id">
            <div className="pap-hero-name-row">
              <h2 className="pap-hero-name">{player.name}</h2>
              <span className="pap-hero-pos">{player.posCode}</span>
            </div>
            <div className="pap-hero-meta">
              <span>{player.club}</span>
              <span aria-hidden="true">·</span>
              <span>{player.nationName}</span>
              <span aria-hidden="true">·</span>
              <span>{player.age} yrs</span>
              <span aria-hidden="true">·</span>
              <span>{player.mediaDescription}</span>
            </div>
          </div>
        </div>

        <div className="pap-hero-right">
          <div className="pap-hero-stat">
            <small>PDS Mode</small>
            <strong className="is-accent">
              {pdsMode === "midweek"
                ? "Midweek"
                : pdsMode === "matchday"
                  ? "Matchday"
                  : "Numbers On"}
            </strong>
          </div>
          <div className="pap-hero-stat">
            <small>Est. Value</small>
            <strong>{player.isGk ? "£48.5m" : "£92.0m"}</strong>
          </div>
          <div className="pap-hero-stat">
            <small>Contract</small>
            <strong>Jun 2029</strong>
          </div>
        </div>
      </div>

      {/* Choice 1: Slim Contextual V4 Briefing Ribbon (Staff Clues + Counterplay Actions) */}
      {cluesPlacement === "ribbon" && (
        <section className="pap-ribbon" aria-label="Staff briefing and counterplay actions">
          <div className="pap-ribbon-clue">
            <span className="pap-ribbon-role">
              Staff Observation · {player.clues[0].role} ({player.clues[0].by})
            </span>
            <p className="pap-ribbon-quote">&ldquo;{player.clues[0].text}&rdquo;</p>
          </div>

          <div className="pap-ribbon-actions">
            {player.actions.map((act) => {
              const onCooldown = usedActions.has(act.id);
              return (
                <button
                  key={act.id}
                  type="button"
                  className="pap-action-btn"
                  disabled={onCooldown}
                  data-tip={onCooldown ? "Recently taken — on cooldown" : act.detail}
                  onClick={() => handleRunCounterplay(act)}
                >
                  {onCooldown ? `${act.label} ✓` : act.label}
                </button>
              );
            })}
          </div>

          {outcomeText && (
            <div className="pap-outcome-note" role="status">
              <span>{outcomeText}</span>
              <button
                type="button"
                className="pap-clear-btn"
                onClick={handleResetCounterplay}
              >
                Reset demo
              </button>
            </div>
          )}
        </section>
      )}

      {/* Main 3 Glass Cards Stage (Default locked: 3 Glass Cards + Recessed Badges) */}
      <section
        className="pap-stage layout-cards num-badges"
        data-testid="pap-v4-stage"
        aria-label="V4 Player Attributes Layout"
      >
        {/* Card 1: Positions & Role Suitability */}
        <div className="pap-card">
          <div className="pap-card-head">
            <span className="pap-kicker">Positions</span>
            <span className="pap-kicker-muted">{player.posCode} Natural</span>
          </div>

          <div className="pap-pitch" aria-label="Positional familiarity pitch">
            <svg
              className="pap-pitch-svg"
              viewBox="0 0 200 118"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <rect
                x="6"
                y="6"
                width="188"
                height="106"
                fill="none"
                stroke="rgba(255,255,255,0.24)"
                strokeWidth="1.2"
              />
              <line
                x1="100"
                y1="6"
                x2="100"
                y2="112"
                stroke="rgba(255,255,255,0.22)"
                strokeWidth="1.1"
              />
              <circle
                cx="100"
                cy="59"
                r="16"
                fill="none"
                stroke="rgba(255,255,255,0.22)"
                strokeWidth="1.1"
              />
              <circle cx="100" cy="59" r="1.8" fill="rgba(255,255,255,0.35)" />
              <rect
                x="6"
                y="26"
                width="28"
                height="66"
                fill="none"
                stroke="rgba(255,255,255,0.22)"
                strokeWidth="1.1"
              />
              <rect
                x="6"
                y="43"
                width="10"
                height="32"
                fill="none"
                stroke="rgba(255,255,255,0.22)"
                strokeWidth="1.1"
              />
              <rect
                x="166"
                y="26"
                width="28"
                height="66"
                fill="none"
                stroke="rgba(255,255,255,0.22)"
                strokeWidth="1.1"
              />
              <rect
                x="184"
                y="43"
                width="10"
                height="32"
                fill="none"
                stroke="rgba(255,255,255,0.22)"
                strokeWidth="1.1"
              />
            </svg>

            {player.pitchNodes.map((node) => (
              <span
                key={node.pos}
                className={`pap-pitch-node ${node.level}`}
                style={{ left: `${node.x}%`, top: `${node.y}%` }}
                data-tip={`${node.label} (${node.pos}) · Suitability ${node.suitability}%`}
              >
                {node.pos}
              </span>
            ))}
          </div>

          <div className="pap-pitch-caption">
            <span>{player.posFull}</span>
            {player.alsoPositions && (
              <small>Also: {player.alsoPositions.join(", ")}</small>
            )}
          </div>

          <div className="pap-roles">
            <div className="pap-subhead-row">
              <h3 className="pap-subhead">Role &amp; Suitability</h3>
              {activeRole && (
                <button
                  type="button"
                  className="pap-clear-btn"
                  onClick={() => setActiveRoleId("")}
                >
                  Clear
                </button>
              )}
            </div>

            {player.roles.map((r) => {
              const isActive = activeRoleId === r.id;
              return (
                <button
                  key={r.id}
                  type="button"
                  className={`pap-role-btn ${isActive ? "is-active" : ""}`}
                  aria-pressed={isActive}
                  onClick={() => setActiveRoleId(isActive ? "" : r.id)}
                >
                  <MiniStars value={r.stars} />
                  <span className="pap-role-name">{r.name}</span>
                  <span className="pap-role-pct">{r.suitability}%</span>
                </button>
              );
            })}

            {activeRole && (
              <p className="pap-role-desc">{activeRole.description}</p>
            )}
          </div>
        </div>

        {/* Card 2: Three-Column Attribute Sheet */}
        <div className="pap-card">
          <div className="pap-card-head">
            <span className="pap-kicker">
              Attributes{activeRole ? ` · ${activeRole.name}` : ""}
            </span>

            <div className="pap-attr-head-right">
              {activeRole && (
                <div className="pap-legend" aria-label="Role highlight legend">
                  <span className="pap-legend-item">
                    <i className="pap-legend-swatch key" />
                    Key
                  </span>
                  <span className="pap-legend-item">
                    <i className="pap-legend-swatch pref" />
                    Preferable
                  </span>
                </div>
              )}

              {/* Live / Base toggle only appears when Exact PDS Numbers pref is enabled */}
              {pdsMode === "numbers" && activeMoodStates.length > 0 && (
                <div
                  className="pap-pds-toggle"
                  role="group"
                  aria-label="Toggle live PDS numbers versus base attributes"
                >
                  <button
                    type="button"
                    className={showLiveNumbers ? "is-active" : ""}
                    aria-pressed={showLiveNumbers}
                    onClick={() => setShowLiveNumbers(true)}
                  >
                    Live (PDS · {activeMoodStates.length})
                  </button>
                  <button
                    type="button"
                    className={!showLiveNumbers ? "is-active" : ""}
                    aria-pressed={!showLiveNumbers}
                    onClick={() => setShowLiveNumbers(false)}
                  >
                    Base
                  </button>
                </div>
              )}
            </div>
          </div>

          {/* Active Mood Strip (adapts across Midweek / Matchday / Numbers + Passive placement) */}
          {(activeMoodStates.length > 0 ||
            (passivePlacement === "mood-strip" && passiveStates.length > 0)) && (
            <div className="pap-pds-strip" aria-label="Active PDS mood strip">
              <div className="pap-pds-strip-states">
                {activeMoodStates.map((st, idx) => (
                  <span
                    key={st.id}
                    className={`pap-pds-state-item ${st.good ? "is-good" : "is-bad"}`}
                    data-tip={`${st.name}${st.stacks && st.stacks > 1 ? ` ×${st.stacks}` : ""}\nWhy: ${st.cause}\nFeel: ${pdsMode === "numbers" ? st.effect : st.effectQualitative}\nLasts: ${st.length}`}
                  >
                    {idx > 0 && <span aria-hidden="true" style={{ opacity: 0.38 }}>·</span>}
                    <strong>
                      {st.good ? "▲" : "▼"} {st.name}
                      {st.stacks && st.stacks > 1 ? ` ×${st.stacks}` : ""}
                    </strong>
                  </span>
                ))}

                {passivePlacement === "mood-strip" &&
                  passiveStates.map((st) => (
                    <span
                      key={st.id}
                      className="pap-passive-tag"
                      data-tip={`${st.name} (Passive)\nWhy: ${st.cause}\nFeel: ${pdsMode === "numbers" ? st.effect : st.effectQualitative}`}
                    >
                      {st.name}
                    </span>
                  ))}
              </div>

              {pdsMode === "midweek" ? (
                <span className="pap-kicker-muted">Midweek · Base ratings shown</span>
              ) : (
                <div className="pap-pds-strip-legend" aria-label="PDS badge legend">
                  <span className="pap-pds-key"><i className="gold" /> Peak</span>
                  <span className="pap-pds-key"><i className="up" /> Lift</span>
                  <span className="pap-pds-key"><i className="down" /> Dip</span>
                </div>
              )}
            </div>
          )}

          <div className="pap-attr-grid">
            <div className="pap-attr-col">
              {renderColHeader(player.columns.leftTitle, player.columns.leftArea)}
              {player.columns.left.map(renderV4Row)}
            </div>

            <div className="pap-attr-col">
              {renderColHeader(player.columns.middleTitle, player.columns.middleArea)}
              {player.columns.middle.map(renderV4Row)}
            </div>

            <div className="pap-attr-col">
              {renderColHeader(player.columns.rightTitle, player.columns.rightArea)}
              {player.columns.right.map(renderV4Row)}

              {player.columns.rightSubTitle &&
                player.columns.rightSubArea &&
                player.columns.rightSub && (
                  <>
                    {renderColHeader(
                      player.columns.rightSubTitle,
                      player.columns.rightSubArea,
                      true,
                    )}
                    {player.columns.rightSub.map(renderV4Row)}
                  </>
                )}

              <div className="pap-phys-tiles">
                <div className="pap-phys-tile">
                  <span>Height</span>
                  <strong>{player.heightCm} cm</strong>
                </div>
                <div className="pap-phys-tile">
                  <span>Weight</span>
                  <strong>{player.weightKg} kg</strong>
                </div>
              </div>

              {gkAverages && (
                <div className="pap-sw-block">
                  <span className="pap-sw-label">Goalkeeper Profile</span>
                  <div className="pap-gk-summary">
                    {gkAverages.map((item) => (
                      <div key={item.label} className="pap-phys-tile">
                        <span>{item.label}</span>
                        <strong>{item.val}</strong>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {!player.isGk && (player.strengths || player.weaknesses) && (
                <div className="pap-sw-block">
                  {player.strengths && (
                    <div className="pap-sw-row">
                      <span className="pap-sw-label">Strengths</span>
                      <span className="pap-sw-line good">
                        {player.strengths.join(" · ")}
                      </span>
                    </div>
                  )}
                  {player.weaknesses && (
                    <div className="pap-sw-row">
                      <span className="pap-sw-label">Weaknesses</span>
                      <span className="pap-sw-line bad">
                        {player.weaknesses.join(" · ")}
                      </span>
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Card 3: Player Profile, Traits & (optionally) Passive Identity States */}
        <div className="pap-card">
          <div className="pap-card-head">
            <span className="pap-kicker">Profile &amp; Traits</span>
          </div>

          <div className="pap-bio-list">
            <div className="pap-bio-item">
              <span className="pap-bio-lbl">Reputation</span>
              <span className="pap-bio-val">{player.reputation}</span>
            </div>

            <div className="pap-bio-item">
              <span className="pap-bio-lbl">Preferred Foot</span>
              <span className="pap-bio-val">{player.preferredFoot}</span>
              <div className="pap-foot-bars" aria-label={`Left ${player.leftFoot}%, Right ${player.rightFoot}%`}>
                <div className="pap-foot-col">
                  <div className="pap-foot-head">
                    <span>L</span>
                    <span>{player.leftFoot}</span>
                  </div>
                  <div className="pap-foot-track">
                    <div
                      className={`pap-foot-fill ${player.leftFoot >= player.rightFoot ? "is-strong" : ""}`}
                      style={{ width: `${player.leftFoot}%` }}
                    />
                  </div>
                </div>
                <div className="pap-foot-col">
                  <div className="pap-foot-head">
                    <span>R</span>
                    <span>{player.rightFoot}</span>
                  </div>
                  <div className="pap-foot-track">
                    <div
                      className={`pap-foot-fill ${player.rightFoot >= player.leftFoot ? "is-strong" : ""}`}
                      style={{ width: `${player.rightFoot}%` }}
                    />
                  </div>
                </div>
              </div>
            </div>

            <div className="pap-bio-item">
              <span className="pap-bio-lbl">Personality</span>
              <span className="pap-bio-val">{player.personality}</span>
              <span className="pap-bio-sub">{player.personalitySub}</span>
            </div>

            <div className="pap-bio-item">
              <span className="pap-bio-lbl">Media Description</span>
              <span className="pap-bio-val">{player.mediaDescription}</span>
            </div>

            <div className="pap-bio-item">
              <span className="pap-bio-lbl">Languages</span>
              <span className="pap-bio-val">{player.languages.join(", ")}</span>
            </div>

            {/* Question 3: Passive identity states placed cleanly in Profile & Traits */}
            {passivePlacement === "profile" && passiveStates.length > 0 && (
              <div className="pap-bio-item" data-testid="pap-passive-profile">
                <span className="pap-bio-lbl">Squad Identity (Passive)</span>
                <div className="pap-passive-list">
                  {passiveStates.map((st) => (
                    <div
                      key={st.id}
                      className="pap-passive-card"
                      data-tip={`Why: ${st.cause}\nFeel: ${pdsMode === "numbers" ? st.effect : st.effectQualitative}`}
                    >
                      <strong>{st.name}</strong>
                      <small>{st.effectQualitative}</small>
                    </div>
                  ))}
                </div>
              </div>
            )}

            <div className="pap-bio-item">
              <span className="pap-bio-lbl">Player Traits</span>
              <ul className="pap-traits-list">
                {player.traits.map((trait) => (
                  <li key={trait}>{trait}</li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      </section>

      {/* Choice 2: Bottom Status Row where DYNAMICS card hosts Staff Clues & Counterplay Actions */}
      {cluesPlacement === "dynamics" && (
        <section className="pap-status-row" aria-label="Player status cards">
          <div className="pap-status-card">
            <div className="pap-status-head">
              <span className="pap-kicker">Fitness</span>
              <span className="pap-status-headline">Match Fit · 94%</span>
            </div>
            <div className="pap-status-body">
              Sharpness: Sharp · Injury Risk: Low
            </div>
          </div>

          <div
            className="pap-status-card is-highlighted"
            data-testid="pap-dynamics-card"
          >
            <div className="pap-status-head">
              <span className="pap-kicker">Dynamics &amp; Counterplay</span>
              <span className="pap-kicker-muted">
                {goodCount} Positive / {badCount} Negative
              </span>
            </div>
            <p className="pap-ribbon-quote">
              <strong style={{ fontStyle: "normal", color: "var(--pap-a2)" }}>
                {player.clues[0].role} ({player.clues[0].by}):
              </strong>{" "}
              &ldquo;{player.clues[0].text}&rdquo;
            </p>
            <div className="pap-ribbon-actions">
              {player.actions.map((act) => {
                const onCooldown = usedActions.has(act.id);
                return (
                  <button
                    key={act.id}
                    type="button"
                    className="pap-action-btn"
                    disabled={onCooldown}
                    data-tip={onCooldown ? "Recently taken — on cooldown" : act.detail}
                    onClick={() => handleRunCounterplay(act)}
                  >
                    {onCooldown ? `${act.label} ✓` : act.label}
                  </button>
                );
              })}
            </div>
            {outcomeText && (
              <div className="pap-outcome-note" role="status">
                <span>{outcomeText}</span>
                <button
                  type="button"
                  className="pap-clear-btn"
                  onClick={handleResetCounterplay}
                >
                  Reset demo
                </button>
              </div>
            )}
          </div>

          <div className="pap-status-card">
            <div className="pap-status-head">
              <span className="pap-kicker">Plans</span>
              <span className="pap-kicker-muted">Settled</span>
            </div>
            <div className="pap-status-body">
              No short-term transfer plans · Happy with first-team role
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
