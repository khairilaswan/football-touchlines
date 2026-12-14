import { useMemo, useState, type CSSProperties } from "react";
import {
  PREVIEW_PLAYERS,
  attrTierFrom20,
  formatPreviewAttr,
  resolvePdsAttr,
  resolveRoleHighlight,
  trendMeta,
  type AttrScaleMode,
  type PdsDisplayOption,
  type PreviewAttrEntry,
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
  // Locked default: 3 Glass Cards + Recessed Badges
  const [pdsOption, setPdsOption] = useState<PdsDisplayOption>("clean-badge");
  const [showPdsLive, setShowPdsLive] = useState<boolean>(true);
  const [viewMode, setViewMode] = useState<"v4" | "before">("v4");
  const [playerId, setPlayerId] = useState<string>(PREVIEW_PLAYERS[0].id);
  const [activeRoleId, setActiveRoleId] = useState<string>(PREVIEW_PLAYERS[0].roles[0].id);
  const [localScale, setLocalScale] = useState<AttrScaleMode>("20");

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

  function handleSelectPlayer(nextId: string) {
    setPlayerId(nextId);
    const nextPlayer = PREVIEW_PLAYERS.find((p) => p.id === nextId);
    setActiveRoleId(nextPlayer?.roles[0]?.id ?? "");
  }

  function renderV4Row(attr: PreviewAttrEntry) {
    const isKey = keySet.has(attr.key);
    const isPref = !isKey && prefSet.has(attr.key);
    const trend = trendMeta(attr.trend);
    const resolved = resolvePdsAttr(attr, localScale, showPdsLive);

    const tipParts = [attr.label];
    if (isKey) tipParts.push("Key attribute");
    else if (isPref) tipParts.push("Preferable attribute");
    if (resolved.pdsTooltip) tipParts.push(resolved.pdsTooltip);
    if (trend) tipParts.push(trend.label);

    const pdsBadgeCls =
      resolved.pdsState !== "none" ? `pds-${resolved.pdsState}` : "";

    return (
      <div
        key={attr.key}
        className={`pap-attr-row ${isKey ? "is-key" : isPref ? "is-pref" : ""}`}
        data-tip={tipParts.join(" · ")}
      >
        <span className="pap-attr-name">{attr.label}</span>
        <span className="pap-attr-right">
          {/* Training arrow lane — cleanly decoupled from live PDS state */}
          <span
            className={`pap-trend-slot ${attr.trend ?? ""}`}
            aria-label={trend?.label}
          >
            {trend?.sym ?? ""}
          </span>

          {/* Option B: inline micro-delta next to PDS-affected badges */}
          {pdsOption === "micro-delta" && showPdsLive && (
            <span
              className={`pap-pds-delta pds-${resolved.pdsState}`}
              aria-hidden={resolved.deltaText === null}
            >
              {resolved.deltaText ?? ""}
            </span>
          )}

          {/* Recessed numeric badge (shows tier normally, or gold/up/down under PDS) */}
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

  return (
    <div
      className="pap-shell"
      data-testid="player-attributes-preview"
      style={{ "--pap-club": player.clubPrimary } as CSSProperties}
    >
      {/* Top Interactive Comparison Bar */}
      <div className="pap-bar">
        <div className="pap-bar-title">
          <h1>Player Attributes — V4 + PDS Preview</h1>
          <p>
            Default locked to 3 Glass Cards &amp; Recessed Badges · Compare PDS Option A vs Option B and flip Live/Base inside the card.
          </p>
        </div>

        <div className="pap-controls">
          <div className="pap-ctrl-group">
            <span className="pap-ctrl-label">View</span>
            <div className="pap-seg" role="group" aria-label="Redesign versus current view">
              <button
                type="button"
                className={viewMode === "v4" ? "is-active" : ""}
                aria-pressed={viewMode === "v4"}
                onClick={() => setViewMode("v4")}
              >
                V4 Redesign
              </button>
              <button
                type="button"
                className={viewMode === "before" ? "is-active" : ""}
                aria-pressed={viewMode === "before"}
                onClick={() => setViewMode("before")}
              >
                Current (Before)
              </button>
            </div>
          </div>

          {viewMode === "v4" && (
            <div className="pap-ctrl-group">
              <span className="pap-ctrl-label">1. PDS Style</span>
              <div className="pap-seg" role="group" aria-label="PDS badge display option">
                <button
                  type="button"
                  className={pdsOption === "clean-badge" ? "is-active" : ""}
                  aria-pressed={pdsOption === "clean-badge"}
                  onClick={() => setPdsOption("clean-badge")}
                >
                  Option A · Clean Badges
                </button>
                <button
                  type="button"
                  className={pdsOption === "micro-delta" ? "is-active" : ""}
                  aria-pressed={pdsOption === "micro-delta"}
                  onClick={() => setPdsOption("micro-delta")}
                >
                  Option B · Micro Delta
                </button>
              </div>
            </div>
          )}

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
            <small>Contract</small>
            <strong>Jun 2029</strong>
          </div>
          <div className="pap-hero-stat">
            <small>Est. Value</small>
            <strong className="is-accent">{player.isGk ? "£48.5m" : "£92.0m"}</strong>
          </div>
          <div className="pap-hero-stat">
            <small>Status</small>
            <strong>First-Team</strong>
          </div>
        </div>
      </div>

      {/* Main Preview Stage (Default: 3 Glass Cards + Recessed Badges) */}
      {viewMode === "v4" ? (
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

          {/* Card 2: Three-Column Attribute Sheet with Live PDS Toggle */}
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

                {player.pdsStates.length > 0 && (
                  <div
                    className="pap-pds-toggle"
                    role="group"
                    aria-label="Toggle live PDS modifiers versus base attributes"
                  >
                    <button
                      type="button"
                      className={showPdsLive ? "is-active" : ""}
                      aria-pressed={showPdsLive}
                      onClick={() => setShowPdsLive(true)}
                    >
                      Live (PDS · {player.pdsStates.length})
                    </button>
                    <button
                      type="button"
                      className={!showPdsLive ? "is-active" : ""}
                      aria-pressed={!showPdsLive}
                      onClick={() => setShowPdsLive(false)}
                    >
                      Base
                    </button>
                  </div>
                )}
              </div>
            </div>

            {/* Active PDS Summary Strip (only visible when Live PDS is active) */}
            {showPdsLive && player.pdsStates.length > 0 && (
              <div className="pap-pds-strip" aria-label="Active PDS states">
                <div className="pap-pds-strip-states">
                  {player.pdsStates.map((st, idx) => (
                    <span
                      key={st.id}
                      className={`pap-pds-state-item ${st.good ? "is-good" : "is-bad"}`}
                      data-tip={st.summary}
                    >
                      {idx > 0 && <span aria-hidden="true" style={{ opacity: 0.4 }}>·</span>}
                      <strong>{st.good ? "▲" : "▼"} {st.name}</strong>
                    </span>
                  ))}
                </div>
                <div className="pap-pds-strip-legend" aria-label="PDS badge legend">
                  <span className="pap-pds-key"><i className="gold" /> Over-cap</span>
                  <span className="pap-pds-key"><i className="up" /> Lifted</span>
                  <span className="pap-pds-key"><i className="down" /> Dropped</span>
                </div>
              </div>
            )}

            <div className="pap-attr-grid">
              <div className="pap-attr-col">
                <h4>{player.columns.leftTitle}</h4>
                {player.columns.left.map(renderV4Row)}
              </div>

              <div className="pap-attr-col">
                <h4>{player.columns.middleTitle}</h4>
                {player.columns.middle.map(renderV4Row)}
              </div>

              <div className="pap-attr-col">
                <h4>{player.columns.rightTitle}</h4>
                {player.columns.right.map(renderV4Row)}

                {player.columns.rightSubTitle && player.columns.rightSub && (
                  <>
                    <h4 className="sub">{player.columns.rightSubTitle}</h4>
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

          {/* Card 3: Player Profile & Traits */}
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
      ) : (
        /* Before Snapshot */
        <section
          className="pap-before-wrap"
          data-testid="pap-before-stage"
          aria-label="Current V3 Obsidian Attributes Layout"
        >
          <div className="pap-before-pos">
            <span className="pap-before-kicker">POSITIONS ›</span>
            <div className="pap-before-pitch">
              {player.pitchNodes.map((n) => (
                <span
                  key={n.pos}
                  className="pap-before-dot"
                  style={{ left: `${n.x}%`, top: `${n.y}%` }}
                />
              ))}
            </div>
            {player.roles.map((r) => (
              <div
                key={r.id}
                className={`pap-before-role ${activeRoleId === r.id ? "is-active" : ""}`}
              >
                <MiniStars value={r.stars} />
                <span>{r.name}</span>
              </div>
            ))}
          </div>

          <div className="pap-before-grid">
            {[
              { title: player.columns.leftTitle, list: player.columns.left },
              { title: player.columns.middleTitle, list: player.columns.middle },
              { title: player.columns.rightTitle, list: player.columns.right },
            ].map((col) => (
              <div key={col.title} className="pap-before-col">
                <h4>{col.title}</h4>
                {col.list.map((attr) => {
                  const isKey = keySet.has(attr.key);
                  const isPref = !isKey && prefSet.has(attr.key);
                  return (
                    <div
                      key={attr.key}
                      className={`pap-before-row ${isKey ? "is-key" : isPref ? "is-pref" : ""}`}
                    >
                      <span>{attr.label}</span>
                      <span className={`pap-before-val tier-${attrTierFrom20(attr.val20)}`}>
                        {formatPreviewAttr(attr.val20, localScale)}
                      </span>
                    </div>
                  );
                })}
              </div>
            ))}
          </div>

          <div className="pap-before-aside">
            <div>
              <span>REPUTATION</span>
              <div><small>{player.reputation}</small></div>
            </div>
            <div>
              <span>PREFERRED FOOT</span>
              <div><small>{player.preferredFoot}</small></div>
            </div>
            <div>
              <span>PERSONALITY</span>
              <div><small>{player.personality}</small></div>
            </div>
            <div>
              <span>MEDIA DESCRIPTION</span>
              <div><small>{player.mediaDescription}</small></div>
            </div>
            <div>
              <span>LANGUAGES</span>
              <div><small>{player.languages.join(", ")}</small></div>
            </div>
            <div>
              <span>PLAYER TRAITS ›</span>
              {player.traits.map((t) => (
                <div key={t}><small>{t}</small></div>
              ))}
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
