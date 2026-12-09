import { useEffect, useState, type CSSProperties, type MouseEvent } from "react";
import {
  COMPETITION_CARDS,
  INITIAL_TRAINING_WEEK,
  KICKFEED_POSTS,
  LIVE_MATCH_FRAMES,
  MATCH_BENCH,
  TRAINING_FOCUS_CYCLE,
  TRANSFER_TARGETS,
  calculateTrainingImpact,
  evaluateTransferOffer,
  formatRating,
  type CompetitionCardItem,
  type KickfeedPost,
  type TrainingDaySlot,
  type TransferEvaluation,
} from "./themeData";

/** Shared pointer-driven 3D tilt & glossy glint helper for interactive 3D cards. */
function handleCardTilt(e: MouseEvent<HTMLElement>) {
  const el = e.currentTarget;
  const rect = el.getBoundingClientRect();
  const px = (e.clientX - rect.left) / rect.width;
  const py = (e.clientY - rect.top) / rect.height;
  const rx = (0.5 - py) * 12;
  const ry = (px - 0.5) * 14;
  el.style.setProperty("--tilt-x", `${rx.toFixed(2)}deg`);
  el.style.setProperty("--tilt-y", `${ry.toFixed(2)}deg`);
  el.style.setProperty("--glint-x", `${(px * 100).toFixed(1)}%`);
  el.style.setProperty("--glint-y", `${(py * 100).toFixed(1)}%`);
}

function resetCardTilt(e: MouseEvent<HTMLElement>) {
  const el = e.currentTarget;
  el.style.setProperty("--tilt-x", "0deg");
  el.style.setProperty("--tilt-y", "0deg");
  el.style.setProperty("--glint-x", "50%");
  el.style.setProperty("--glint-y", "20%");
}

/* =========================================================================
   1. LIVE MATCHDAY STUDIO
   ========================================================================= */
export function LiveMatchView({
  homeTeamName,
  homeTeamCode,
  ratingScale,
}: {
  homeTeamName: string;
  homeTeamCode: string;
  ratingScale: "100" | "20";
}) {
  const [frameIdx, setFrameIdx] = useState(1); // Start on electric 29' goal frame!
  const [autoPlay, setAutoPlay] = useState(false);
  const [activeShout, setActiveShout] = useState<string>("Demand More");
  const [subbedIds, setSubbedIds] = useState<string[]>([]);

  useEffect(() => {
    if (!autoPlay) return;
    const id = window.setInterval(() => {
      setFrameIdx((prev) => (prev + 1) % LIVE_MATCH_FRAMES.length);
    }, 2600);
    return () => window.clearInterval(id);
  }, [autoPlay]);

  const frame = LIVE_MATCH_FRAMES[frameIdx];

  const homeDots = [
    { x: 10, y: 50 },
    { x: 28, y: 18 },
    { x: 26, y: 40 },
    { x: 26, y: 60 },
    { x: 28, y: 82 },
    { x: 48, y: 34 },
    { x: 46, y: 55 },
    { x: 58, y: 74 },
    { x: Math.min(88, frame.ballX - 6), y: 26 },
    { x: Math.min(92, frame.ballX), y: frame.ballY },
    { x: Math.min(86, frame.ballX - 8), y: 72 },
  ];

  const awayDots = [
    { x: 92, y: 50 },
    { x: 76, y: 20 },
    { x: 78, y: 42 },
    { x: 78, y: 58 },
    { x: 76, y: 80 },
    { x: 60, y: 32 },
    { x: 60, y: 52 },
    { x: 60, y: 72 },
    { x: 38, y: 28 },
    { x: 36, y: 52 },
    { x: 40, y: 74 },
  ];

  return (
    <div className="tl-page-stack" data-testid="live-match-view">
      {/* 3D Glossy Broadcast Live Scorebug Banner */}
      <section className={`tl-live-studio-hero ${frame.isGoal ? "is-goal-flash" : ""}`}>
        <div className="tl-live-hero-head">
          <div className="tl-meta-line">
            <span>SUPER SUNDAY LIVE</span>
            <span aria-hidden="true">·</span>
            <span>Ashburton Park</span>
            <span aria-hidden="true">·</span>
            <span>60,240 Attendance</span>
          </div>
          <div className="tl-live-controls">
            <button
              type="button"
              className={autoPlay ? "tl-primary-btn" : "tl-secondary-btn"}
              aria-pressed={autoPlay}
              onClick={() => setAutoPlay((a) => !a)}
            >
              {autoPlay ? "Pause Broadcast" : "Auto-Play Highlights"}
            </button>
            <button
              type="button"
              className="tl-primary-btn"
              onClick={() => setFrameIdx((prev) => (prev + 1) % LIVE_MATCH_FRAMES.length)}
            >
              Next Match Moment →
            </button>
          </div>
        </div>

        <div className="tl-live-scorebug-3d">
          <div className="tl-live-side">
            <span className="tl-crest-mark">{homeTeamCode}</span>
            <strong>{homeTeamName}</strong>
          </div>
          <div className="tl-live-score-core" data-testid="live-studio-score">
            <span className="tl-live-min">{frame.minute}&apos;</span>
            <div className="tl-live-score-nums">
              <span>{frame.homeScore}</span>
              <span className="tl-score-dash">–</span>
              <span>{frame.awayScore}</span>
            </div>
            <span className="tl-live-badge-txt">{frame.isGoal ? "GOAL FLASH" : "IN PLAY"}</span>
          </div>
          <div className="tl-live-side is-right">
            <strong>Merseyside Reds</strong>
            <span className="tl-crest-mark is-away-crest">MRY</span>
          </div>
        </div>

        <div className="tl-live-headline-bar">
          <strong>{frame.headline}</strong>
          <span>{frame.detail}</span>
        </div>
      </section>

      <div className="tl-live-grid">
        {/* 3D Angled Broadcast Pitch Radar + Momentum Wave */}
        <section className="tl-panel tl-glass-panel">
          <div className="tl-panel-head">
            <h3>3D Broadcast Pitch Tracker</h3>
            <span className="tl-panel-meta">
              Shout active: {activeShout} · Subs used: {subbedIds.length}/3
            </span>
          </div>

          <div className="tl-radar-3d-stage">
            <div className="tl-radar-3d-plane">
              <svg viewBox="0 0 500 300" className="tl-radar-svg" role="img" aria-label="3D Live match radar">
                <defs>
                  <linearGradient id="tlRadarTurf" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0%" stopColor="#0d2b22" />
                    <stop offset="50%" stopColor="#12382b" />
                    <stop offset="100%" stopColor="#0c231c" />
                  </linearGradient>
                  <radialGradient id="tlBallGlow" cx="50%" cy="50%" r="50%">
                    <stop offset="0%" stopColor="#d4ff00" stopOpacity="0.95" />
                    <stop offset="100%" stopColor="#d4ff00" stopOpacity="0" />
                  </radialGradient>
                </defs>
                <rect x="0" y="0" width="500" height="300" fill="url(#tlRadarTurf)" />
                {[0, 2, 4, 6, 8].map((i) => (
                  <rect key={i} x={20 + i * 46} y="16" width="46" height="268" fill="rgba(255,255,255,0.035)" />
                ))}
                <g fill="none" stroke="rgba(212,255,0,0.42)" strokeWidth="1.8">
                  <rect x="20" y="16" width="460" height="268" />
                  <line x1="250" y1="16" x2="250" y2="284" />
                  <circle cx="250" cy="150" r="42" />
                  <rect x="20" y="74" width="76" height="152" />
                  <rect x="404" y="74" width="76" height="152" />
                </g>

                {/* Away team markers */}
                {awayDots.map((d, i) => (
                  <circle
                    key={`a-${i}`}
                    cx={20 + (d.x / 100) * 460}
                    cy={16 + (d.y / 100) * 268}
                    r="6.5"
                    fill="#ff2a5f"
                    stroke="#ffffff"
                    strokeWidth="1.5"
                    className="tl-radar-dot"
                  />
                ))}

                {/* Home team markers */}
                {homeDots.map((d, i) => (
                  <circle
                    key={`h-${i}`}
                    cx={20 + (d.x / 100) * 460}
                    cy={16 + (d.y / 100) * 268}
                    r="6.5"
                    fill="#00e5ff"
                    stroke="#0b0d12"
                    strokeWidth="1.5"
                    className="tl-radar-dot"
                  />
                ))}

                {/* Glowing live match ball */}
                <circle
                  cx={20 + (frame.ballX / 100) * 460}
                  cy={16 + (frame.ballY / 100) * 268}
                  r="18"
                  fill="url(#tlBallGlow)"
                  className="tl-radar-ball"
                />
                <circle
                  cx={20 + (frame.ballX / 100) * 460}
                  cy={16 + (frame.ballY / 100) * 268}
                  r="5.5"
                  fill="#ffffff"
                  stroke="#0b0d12"
                  strokeWidth="1.5"
                  className="tl-radar-ball"
                />
              </svg>
            </div>
          </div>

          {/* Match Momentum Wave */}
          <div className="tl-momentum-wrap">
            <div className="tl-panel-head">
              <h4>Match Momentum Wave</h4>
              <span className="tl-panel-meta">Home surge vs Visitor pressure</span>
            </div>
            <div className="tl-momentum-bars" aria-label="Momentum bars">
              {frame.momentum.map((val, idx) => {
                const isHome = val >= 0;
                const h = Math.min(100, Math.abs(val) * 9 + 12);
                return (
                  <div key={idx} className="tl-mom-col">
                    <div className="tl-mom-half is-top">
                      {isHome && <span className="tl-mom-bar is-home" style={{ height: `${h}%` }} />}
                    </div>
                    <div className="tl-mom-half is-bot">
                      {!isHome && <span className="tl-mom-bar is-away" style={{ height: `${h}%` }} />}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </section>

        {/* Right Column: Live Telemetry, Touchline Shouts & Bench Subs */}
        <section className="tl-panel tl-glass-panel">
          <div className="tl-panel-head">
            <h3>Live Match Telemetry</h3>
            <span className="tl-panel-meta">Updated {frame.minute}&apos;</span>
          </div>

          <div className="tl-stat-duels">
            {(
              [
                ["Expected Goals (xG)", frame.homeXg.toFixed(2), frame.awayXg.toFixed(2), (frame.homeXg / (frame.homeXg + frame.awayXg)) * 100],
                ["Possession %", `${frame.homePossession}%`, `${100 - frame.homePossession}%`, frame.homePossession],
                ["Total Shots", String(frame.homeShots), String(frame.awayShots), (frame.homeShots / (frame.homeShots + frame.awayShots)) * 100],
              ] as [string, string, string, number][]
            ).map(([label, hVal, aVal, pct]) => (
              <div key={label} className="tl-duel-row">
                <div className="tl-duel-nums">
                  <strong className="num">{hVal}</strong>
                  <span>{label}</span>
                  <strong className="num">{aVal}</strong>
                </div>
                <div className="tl-duel-track" aria-hidden="true">
                  <div className="tl-duel-fill" style={{ width: `${Math.max(12, Math.min(88, pct))}%` }} />
                </div>
              </div>
            ))}
          </div>

          <div className="tl-inspector-block">
            <h4>Touchline Shouts</h4>
            <div className="tl-shout-grid" role="radiogroup" aria-label="Touchline shouts">
              {["Demand More", "Encourage", "Fire Up", "Tighten Up"].map((shout) => (
                <button
                  key={shout}
                  type="button"
                  className={`tl-shout-btn ${activeShout === shout ? "is-active" : ""}`}
                  aria-pressed={activeShout === shout}
                  onClick={() => setActiveShout(shout)}
                >
                  {shout}
                </button>
              ))}
            </div>
          </div>

          <div className="tl-inspector-block">
            <h4>Impact Substitutes</h4>
            <div className="tl-bench-list">
              {MATCH_BENCH.map((sub) => {
                const used = subbedIds.includes(sub.id);
                return (
                  <div key={sub.id} className="tl-bench-row">
                    <div>
                      <strong>
                        #{sub.shirt} {sub.name}
                      </strong>
                      <span className="tl-panel-meta">
                        {" "}
                        · {sub.pos} · OVR {formatRating(sub.rating, ratingScale)} · for {sub.replaces}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={used ? "tl-ghost-btn" : "tl-secondary-btn"}
                      disabled={used}
                      onClick={() => setSubbedIds((prev) => [...prev, sub.id])}
                    >
                      {used ? "Subbed On" : "Bring On"}
                    </button>
                  </div>
                );
              })}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}

/* =========================================================================
   2. TRANSFERS & DEADLINE DAY (3D Glossy Foil Cards + Bid Negotiator)
   ========================================================================= */
export function TransfersView({ ratingScale }: { ratingScale: "100" | "20" }) {
  const [selectedId, setSelectedId] = useState(TRANSFER_TARGETS[0].id);
  const [budgetM, setBudgetM] = useState(84.5);
  const [offerM, setOfferM] = useState(TRANSFER_TARGETS[0].askingM);
  const [result, setResult] = useState<TransferEvaluation | null>(null);

  const target = TRANSFER_TARGETS.find((t) => t.id === selectedId) ?? TRANSFER_TARGETS[0];

  function selectTarget(id: string) {
    setSelectedId(id);
    const next = TRANSFER_TARGETS.find((t) => t.id === id);
    if (next) setOfferM(next.askingM);
    setResult(null);
  }

  function submitOffer() {
    const evalRes = evaluateTransferOffer(target, offerM, budgetM);
    setResult(evalRes);
    if (evalRes.status === "Accepted") {
      setBudgetM(evalRes.remainingBudgetM);
    }
  }

  return (
    <div className="tl-page-stack" data-testid="transfers-view">
      <section className="tl-panel tl-glass-panel tl-deadline-banner">
        <div>
          <div className="tl-meta-line">
            <span>SUMMER TRANSFER WINDOW</span>
            <span aria-hidden="true">·</span>
            <span>DEADLINE DAY STUDIO</span>
            <span aria-hidden="true">·</span>
            <span>Hover cards for 3D foil tilt</span>
          </div>
          <h3>Priority Recruitment &amp; Bid Desk</h3>
        </div>
        <div className="tl-deadline-metrics">
          <div>
            <span className="tl-kpi-label">Window Closes</span>
            <strong className="tl-deadline-clock">04 : 18 : 42</strong>
          </div>
          <div>
            <span className="tl-kpi-label">Transfer Budget</span>
            <strong className="tl-deadline-clock" data-testid="transfer-budget">
              £{budgetM.toFixed(1)}M
            </strong>
          </div>
        </div>
      </section>

      {/* 3D Interactive Glossy Player Cards */}
      <div className="tl-foil-grid">
        {TRANSFER_TARGETS.map((p) => {
          const isSelected = p.id === target.id;
          return (
            <button
              key={p.id}
              type="button"
              className={`tl-foil-card ${isSelected ? "is-selected" : ""}`}
              style={
                {
                  "--foil-a": p.foilColor,
                  "--foil-b": p.foilSecondary,
                } as CSSProperties
              }
              aria-pressed={isSelected}
              onMouseMove={handleCardTilt}
              onMouseLeave={resetCardTilt}
              onClick={() => selectTarget(p.id)}
            >
              <span className="tl-foil-glint" aria-hidden="true" />
              <div className="tl-foil-top">
                <div className="tl-foil-ovr">
                  <strong>{formatRating(p.ovr, ratingScale)}</strong>
                  <span>{p.pos}</span>
                </div>
                <div className="tl-foil-meta">
                  <span>{p.scoutGrade}</span>
                  <span>POT {formatRating(p.potential, ratingScale)}</span>
                </div>
              </div>

              <div className="tl-foil-identity">
                <h4>{p.name}</h4>
                <span>
                  {p.club} · {p.nationality} · Age {p.age}
                </span>
              </div>

              <div className="tl-foil-stats">
                <div>
                  <span>PAC</span>
                  <strong>{formatRating(p.keyStats.pace, ratingScale)}</strong>
                </div>
                <div>
                  <span>TEC</span>
                  <strong>{formatRating(p.keyStats.tech, ratingScale)}</strong>
                </div>
                <div>
                  <span>MEN</span>
                  <strong>{formatRating(p.keyStats.mental, ratingScale)}</strong>
                </div>
                <div>
                  <span>PHY</span>
                  <strong>{formatRating(p.keyStats.physical, ratingScale)}</strong>
                </div>
              </div>

              <div className="tl-foil-foot">
                <span>Asking £{p.askingM}M</span>
                <span>£{p.wageK}k / wk</span>
              </div>
            </button>
          );
        })}
      </div>

      {/* Interactive Transfer Offer Negotiator */}
      <section className="tl-panel tl-glass-panel">
        <div className="tl-panel-head">
          <div>
            <h3>Official Bid Negotiation — {target.name}</h3>
            <span className="tl-panel-meta">
              {target.club} valuation: £{target.askingM}M · Role: {target.role}
            </span>
          </div>
          <strong className="tl-bid-readout">£{offerM}M</strong>
        </div>

        <div className="tl-bid-controls">
          <label htmlFor="tl-bid-slider" className="tl-control-label">
            Transfer Fee Offer (£35M – £85M)
          </label>
          <input
            id="tl-bid-slider"
            type="range"
            min={35}
            max={85}
            step={1}
            value={offerM}
            onChange={(e) => {
              setOfferM(Number(e.target.value));
              setResult(null);
            }}
          />
          <div className="tl-hero-actions">
            <button type="button" className="tl-primary-btn" onClick={submitOffer}>
              Submit Official Offer (£{offerM}M)
            </button>
            <button
              type="button"
              className="tl-secondary-btn"
              onClick={() => {
                setOfferM(target.askingM);
                setResult(null);
              }}
            >
              Match Asking Price (£{target.askingM}M)
            </button>
          </div>
        </div>

        {result && (
          <div className={`tl-offer-result is-${result.status.toLowerCase()}`} data-testid="transfer-offer-result">
            <strong>
              {result.status} · Deal Chance {result.probability}%
            </strong>
            <span>{result.verdict}</span>
          </div>
        )}
      </section>
    </div>
  );
}

/* =========================================================================
   3. COMPETITIONS & CUPS (Colorful 3D Glossy Trophy Cards + Bracket)
   ========================================================================= */
export function CompetitionsView() {
  const [selectedCompId, setSelectedCompId] = useState<string>(COMPETITION_CARDS[0].id);
  const comp: CompetitionCardItem =
    COMPETITION_CARDS.find((c) => c.id === selectedCompId) ?? COMPETITION_CARDS[0];

  return (
    <div className="tl-page-stack" data-testid="competitions-view">
      <div className="tl-cups-grid">
        {COMPETITION_CARDS.map((c) => {
          const isSel = c.id === comp.id;
          return (
            <button
              key={c.id}
              type="button"
              className={`tl-cup-card ${isSel ? "is-selected" : ""}`}
              style={
                {
                  "--cup-a": c.accentA,
                  "--cup-b": c.accentB,
                } as CSSProperties
              }
              aria-pressed={isSel}
              onMouseMove={handleCardTilt}
              onMouseLeave={resetCardTilt}
              onClick={() => setSelectedCompId(c.id)}
            >
              <span className="tl-foil-glint" aria-hidden="true" />
              <div className="tl-cup-emblem" aria-hidden="true">
                <svg viewBox="0 0 48 48" width="38" height="38">
                  <path
                    d="M14 9h20v9c0 6.5-4.4 11.4-10 12.2C18.4 29.4 14 24.5 14 18V9z"
                    fill="currentColor"
                    opacity="0.92"
                  />
                  <path
                    d="M14 12H8v4c0 3.5 2.5 6 6 6M34 12h6v4c0 3.5-2.5 6-6 6"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2.6"
                  />
                  <rect x="21" y="30" width="6" height="6" fill="currentColor" />
                  <rect x="15" y="36" width="18" height="4" rx="1.5" fill="currentColor" />
                </svg>
              </div>
              <span className="tl-cup-tag">{c.shortTag}</span>
              <h4>{c.name}</h4>
              <span className="tl-cup-stage">{c.stage}</span>
              <span className="tl-cup-status">{c.status}</span>
            </button>
          );
        })}
      </div>

      <section className="tl-panel tl-glass-panel">
        <div className="tl-panel-head">
          <div>
            <h3>{comp.name} — Schedule &amp; Knockout Path</h3>
            <span className="tl-panel-meta">
              Board Expectation: {comp.boardExpectation} · Prize Pool: {comp.prizeM}
            </span>
          </div>
          <span className="tl-panel-meta">Next: {comp.nextFixture}</span>
        </div>

        <div className="tl-bracket-grid">
          {comp.bracket.map((b, i) => (
            <div key={i} className="tl-bracket-tie">
              <span className="tl-bracket-round">{b.round}</span>
              <div className="tl-bracket-teams">
                <strong>{b.home}</strong>
                <span className="tl-bracket-score">{b.score}</span>
                <strong>{b.away}</strong>
              </div>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}

/* =========================================================================
   4. TRAINING & KICKFEED / PRESS ROOM
   ========================================================================= */
export function TrainingPressView() {
  const [week, setWeek] = useState<TrainingDaySlot[]>(INITIAL_TRAINING_WEEK);
  const [posts, setPosts] = useState<KickfeedPost[]>(KICKFEED_POSTS);
  const [likedIds, setLikedIds] = useState<string[]>([]);
  const [pressSpoken, setPressSpoken] = useState(false);

  const impact = calculateTrainingImpact(week);

  function cycleDay(index: number) {
    setWeek((prev) =>
      prev.map((slot, i) => {
        if (i !== index) return slot;
        const nextIdx = (TRAINING_FOCUS_CYCLE.indexOf(slot.focus) + 1) % TRAINING_FOCUS_CYCLE.length;
        return { ...slot, focus: TRAINING_FOCUS_CYCLE[nextIdx] };
      }),
    );
  }

  function postPressQuote(quote: string) {
    if (pressSpoken) return;
    setPressSpoken(true);
    setPosts((prev) => [
      {
        id: "k-manager",
        author: "Manager Press Conference",
        handle: "@ClubOfficial",
        tag: "Press",
        time: "Just now",
        text: quote,
        likes: 640,
      },
      ...prev,
    ]);
  }

  function toggleLike(id: string) {
    setLikedIds((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
  }

  return (
    <div className="tl-portal-grid" data-testid="training-press-view">
      {/* Interactive Training Week Planner */}
      <section className="tl-panel tl-glass-panel">
        <div className="tl-panel-head">
          <div>
            <h3>Weekly Training Planner</h3>
            <span className="tl-panel-meta">Click any weekday to cycle training focus</span>
          </div>
          <span className="tl-panel-meta">Tactical Gain +{impact.tacticalGain}%</span>
        </div>

        <div className="tl-training-grid">
          {week.map((slot, idx) => (
            <button
              key={slot.day}
              type="button"
              className={`tl-train-day is-${slot.focus.toLowerCase().replace(/\s+/g, "-")}`}
              onClick={() => cycleDay(idx)}
            >
              <span className="tl-train-dow">{slot.day}</span>
              <strong>{slot.focus}</strong>
              <span className="tl-train-hint">Click to change</span>
            </button>
          ))}
        </div>

        <div className="tl-attr-bars" data-testid="training-impact-bars">
          <div className="tl-attr-row">
            <span>Sharpness</span>
            <div className="tl-bar-track">
              <div className="tl-bar-fill" style={{ width: `${impact.sharpness}%` }} />
            </div>
            <strong className="num">{impact.sharpness}%</strong>
          </div>
          <div className="tl-attr-row">
            <span>Fatigue Risk</span>
            <div className="tl-bar-track">
              <div
                className="tl-bar-fill is-risk"
                style={{ width: `${impact.fatigueRisk}%` }}
              />
            </div>
            <strong className="num">{impact.fatigueRisk}%</strong>
          </div>
        </div>

        <p className="tl-commentary">{impact.verdict}</p>
      </section>

      {/* Kickfeed & Press Room */}
      <section className="tl-panel tl-glass-panel">
        <div className="tl-panel-head">
          <h3>Kickfeed &amp; Press Room</h3>
          <span className="tl-panel-meta">Live media &amp; supporter pulse</span>
        </div>

        <div className="tl-press-actions">
          <button
            type="button"
            className="tl-secondary-btn"
            disabled={pressSpoken}
            onClick={() =>
              postPressQuote(
                "“Sunday under the lights is what we live for. The players are hungry and ready to press from minute one.”",
              )
            }
          >
            {pressSpoken ? "Press Quote Published" : "Rally Crowd in Press Room"}
          </button>
          <button
            type="button"
            className="tl-secondary-btn"
            disabled={pressSpoken}
            onClick={() =>
              postPressQuote(
                "“Respect to Merseyside Reds, but our focus is strictly on our own structure and taking three points.”",
              )
            }
          >
            Stay Calm &amp; Measured
          </button>
        </div>

        <div className="tl-kickfeed-list">
          {posts.map((p) => {
            const liked = likedIds.includes(p.id);
            return (
              <article key={p.id} className="tl-kick-post">
                <div className="tl-kick-head">
                  <div>
                    <strong>{p.author}</strong>{" "}
                    <span className="tl-panel-meta">
                      {p.handle} · {p.tag} · {p.time}
                    </span>
                  </div>
                  <button
                    type="button"
                    className={`tl-ghost-btn ${liked ? "is-liked" : ""}`}
                    aria-pressed={liked}
                    onClick={() => toggleLike(p.id)}
                  >
                    ♥ {(p.likes + (liked ? 1 : 0)).toLocaleString()}
                  </button>
                </div>
                <p>{p.text}</p>
              </article>
            );
          })}
        </div>
      </section>
    </div>
  );
}
