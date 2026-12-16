import { useMemo, useState, type CSSProperties } from "react";
import {
  BROADCAST_STUDIO_PRESETS,
  CLUB_KIT_PRESETS,
  INBOX_BRIEFS,
  LEAGUE_TABLE,
  SAMPLE_SQUAD,
  SHOWCASE_THEMES,
  SIM_MATCH_TIMELINE,
  THEME_GROUPS,
  deriveClubPalette,
  filterAndSortSquad,
  formatRating,
  type AdaptiveTone,
  type BlueprintMode,
  type BroadcastPaletteMode,
  type ClubKitPattern,
  type FormationKey,
  type LabScreenTab,
  type MentalityKey,
  type ShowcaseThemeId,
  type SquadPlayer,
  type TerraceMode,
} from "./themeData";
import PitchBoard from "./PitchBoard";
import {
  CompetitionsView,
  LiveMatchView,
  TrainingPressView,
  TransfersView,
} from "./GamePages";
import HeadersPreview from "./HeadersPreview";
import LocationPreview from "./LocationPreview";
import PlayerAttributesPreview from "./PlayerAttributesPreview";
import TacticsPreview from "./TacticsPreview";
import OptionsDialog from "../ui/OptionsDialog";
import { V4_LAYOUTS, usePrefs } from "../ui/prefs";
import "./themeLab.css";

interface ThemeLabProps {
  onOpenSceneLab?: () => void;
  onOpenV4Preview?: () => void;
  onBack?: () => void;
}

const FORMATIONS_LIST: FormationKey[] = ["4-3-3", "4-2-3-1", "3-4-2-1"];
const MENTALITIES: { id: MentalityKey; label: string; note: string }[] = [
  { id: "controlled", label: "Controlled", note: "Mid-block rest defence, patient build-up" },
  { id: "balanced", label: "Balanced", note: "Fluid transitions, structured vertical lanes" },
  { id: "high-press", label: "High Press", note: "Aggressive counter-press in final third" },
];

export default function ThemeLab({ onOpenSceneLab, onOpenV4Preview, onBack }: ThemeLabProps) {
  const [prefs, savePrefs] = usePrefs();
  const [optionsOpen, setOptionsOpen] = useState(false);

  // Start directly on High-Impact Broadcast & Club Culture -> Super Sunday Broadcast
  const [activeTheme, setActiveTheme] = useState<ShowcaseThemeId>("super-sunday");
  const [activeTab, setActiveTab] = useState<LabScreenTab>("tactics-redesign");
  const [labScale, setLabScale] = useState<"100" | "20">("20");
  const ratingScale: "100" | "20" = labScale;

  // Theme-specific interactive sub-modes (Super Sunday colour pack stays synced with V4 Options)
  const broadcastPalette: BroadcastPaletteMode = prefs.v4Color;
  const activeV4Layout = V4_LAYOUTS.find((l) => l.id === prefs.v4Layout) ?? V4_LAYOUTS[0];
  const [pitch3D, setPitch3D] = useState<boolean>(true);
  const [clubId, setClubId] = useState<string>("arsenal");
  const [clubTone, setClubTone] = useState<AdaptiveTone>("dark");
  const [clubPattern, setClubPattern] = useState<ClubKitPattern>("pinstripes");
  const [terraceMode, setTerraceMode] = useState<TerraceMode>("newsprint");
  const [blueprintMode, setBlueprintMode] = useState<BlueprintMode>("drafting-navy");

  // Interactive Portal state
  const [simStep, setSimStep] = useState<number>(0);
  const [selectedInboxId, setSelectedInboxId] = useState<string>(INBOX_BRIEFS[0].id);
  const [inboxResponses, setInboxResponses] = useState<Record<string, { label: string; effect: string }>>({});
  const [moraleBoost, setMoraleBoost] = useState<number>(0);
  const [highlightedClubId, setHighlightedClubId] = useState<string>("arsenal");

  // Interactive Tactics state
  const [formation, setFormation] = useState<FormationKey>("4-3-3");
  const [mentality, setMentality] = useState<MentalityKey>("high-press");
  const [selectedPlayerId, setSelectedPlayerId] = useState<string>("p7");

  // Interactive Squad state
  const [posFilter, setPosFilter] = useState<"ALL" | SquadPlayer["pos"]>("ALL");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [sortBy, setSortBy] = useState<"rating" | "form" | "age" | "valueM">("rating");

  const currentSpec = SHOWCASE_THEMES.find((t) => t.id === activeTheme) ?? SHOWCASE_THEMES[0];
  const currentClub = CLUB_KIT_PRESETS.find((c) => c.id === clubId) ?? CLUB_KIT_PRESETS[0];
  const derivedClub = useMemo(() => deriveClubPalette(currentClub, clubTone), [currentClub, clubTone]);

  const currentSim = SIM_MATCH_TIMELINE[simStep];
  const isLiveSim = simStep > 0 && simStep < SIM_MATCH_TIMELINE.length - 1;
  const selectedInbox = INBOX_BRIEFS.find((m) => m.id === selectedInboxId) ?? INBOX_BRIEFS[0];
  const selectedPlayer = SAMPLE_SQUAD.find((p) => p.id === selectedPlayerId) ?? SAMPLE_SQUAD[0];

  const filteredSquad = useMemo(
    () => filterAndSortSquad(SAMPLE_SQUAD, posFilter, searchQuery, sortBy),
    [posFilter, searchQuery, sortBy],
  );

  // Dynamic CSS variable overrides strictly when "dynamic-club" theme is active
  const dynamicVars: CSSProperties | undefined =
    activeTheme === "dynamic-club"
      ? ({
          "--tl-bg": derivedClub.bg,
          "--tl-surface": derivedClub.surface,
          "--tl-surface-2": derivedClub.surfaceAlt,
          "--tl-border": derivedClub.border,
          "--tl-text": derivedClub.text,
          "--tl-muted": derivedClub.muted,
          "--tl-accent": derivedClub.accent,
          "--tl-accent-text": derivedClub.accentText,
          "--tl-accent-2": derivedClub.trim,
          "--tl-header-bg": derivedClub.headerBg,
          "--tl-header-text": derivedClub.headerText,
          "--tl-club-primary": currentClub.primary,
          "--tl-club-secondary": currentClub.secondary,
          "--tl-club-trim": derivedClub.trim,
        } as CSSProperties)
      : undefined;

  const homeTeamName = activeTheme === "dynamic-club" ? currentClub.name : "North London FC";
  const homeTeamCode = activeTheme === "dynamic-club" ? currentClub.code : "NLD";
  const homeStadium = activeTheme === "dynamic-club" ? currentClub.stadium : "Ashburton Park";
  const homeLeague = activeTheme === "dynamic-club" ? currentClub.league : "Premier Division";

  function handleSelectClub(nextId: string) {
    setClubId(nextId);
    const preset = CLUB_KIT_PRESETS.find((c) => c.id === nextId);
    if (preset) setClubPattern(preset.defaultPattern);
  }

  function handleAdvanceMatch() {
    setSimStep((prev) => (prev >= SIM_MATCH_TIMELINE.length - 1 ? 0 : prev + 1));
  }

  function handleInboxReply(briefId: string, label: string, effect: string, delta: number) {
    setInboxResponses((prev) => {
      if (prev[briefId]) return prev;
      setMoraleBoost((m) => m + delta);
      return { ...prev, [briefId]: { label, effect } };
    });
  }

  const baseCohesion = 84 + moraleBoost;

  const backdropImage =
    activeTab === "location" || activeTab === "tactics" || activeTab === "tactics-redesign" || activeTab === "training"
      ? "/v2/training.jpg"
      : activeTab === "transfers"
        ? "/v2/boardroom.jpg"
        : activeTab === "squad"
          ? "/v2/office.jpg"
          : activeTab === "competitions"
            ? "/v2/press.jpg"
            : "/v2/stadium.jpg";

  return (
    <>
    <div
      className="tl-app"
      data-showcase-theme={activeTheme}
      data-broadcast-palette={broadcastPalette}
      data-v4-layout={prefs.v4Layout}
      data-club-tone={clubTone}
      data-club-pattern={clubPattern}
      data-terrace-mode={terraceMode}
      data-blueprint-mode={blueprintMode}
      style={dynamicVars}
    >
      {/* Translucent Stadium & Floodlight Texture Stage (active in Super Sunday Broadcast) */}
      {activeTheme === "super-sunday" && (
        <div className="tl-studio-backdrop" aria-hidden="true">
          <img src={backdropImage} alt="" className="tl-studio-photo" />
          <div className="tl-studio-beams" />
          <div className="tl-studio-carbon" />
        </div>
      )}

      {/* Top Bar — clean 3-zone layout (Brand · Concise Game Screen Links · Lab Switcher) */}
      <header className="tl-topbar">
        <div className="tl-topbar-brand">
          {onBack && (
            <button type="button" className="tl-ghost-btn" onClick={onBack}>
              ← Title
            </button>
          )}
          <span className="tl-wordmark">Football Touchlines</span>
        </div>

        <nav className="tl-topbar-nav" aria-label="Game screen examples">
          {(
            [
              ["tactics-redesign", "Tactics UI"],
              ["location", "Location"],
              ["attributes", "Attributes"],
              ["headers", "Headers"],
              ["portal", "Portal"],
              ["live-match", "Live Match"],
              ["tactics", "3D Pitch"],
              ["transfers", "Transfers"],
              ["competitions", "Cups"],
              ["squad", "Squad"],
              ["training", "Training"],
              ["compare", "All 7"],
            ] as [LabScreenTab, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={`tl-nav-link ${activeTab === id ? "is-active" : ""}`}
              aria-current={activeTab === id ? "page" : undefined}
              onClick={() => setActiveTab(id)}
            >
              {label}
            </button>
          ))}
        </nav>

        <div className="tl-topbar-action">
          {onOpenV4Preview && (
            <button type="button" className="tl-ghost-btn" onClick={onOpenV4Preview}>
              V4 Game
            </button>
          )}
          <button
            type="button"
            className="tl-primary-btn tl-options-btn"
            onClick={() => setOptionsOpen(true)}
          >
            Options
          </button>
          {onOpenSceneLab ? (
            <button type="button" className="tl-ghost-btn" onClick={onOpenSceneLab}>
              SVG Lab
            </button>
          ) : (
            <button
              type="button"
              className="tl-ghost-btn"
              onClick={() => setActiveTab(activeTab === "compare" ? "portal" : "compare")}
            >
              {activeTab === "compare" ? "Live View" : "All 7"}
            </button>
          )}
        </div>
      </header>

      {/* Theme Selector Bar — Compact studio-pack bar on Headers tab; full 7-theme dock on other tabs */}
      <section className="tl-theme-dock" aria-label="Theme showcase selector">
        {activeTab !== "headers" && activeTab !== "attributes" && activeTab !== "location" && activeTab !== "tactics-redesign" && (
          <div className="tl-dock-inner">
            {THEME_GROUPS.map((group) => {
              const groupThemes = SHOWCASE_THEMES.filter((t) => t.group === group.id);
              return (
                <div key={group.id} className="tl-dock-group">
                  <div className="tl-dock-group-head">
                    <span className="tl-dock-group-title">{group.title}</span>
                    <span className="tl-dock-group-sub">{group.subtitle}</span>
                  </div>
                  <div className="tl-theme-buttons" role="radiogroup" aria-label={group.title}>
                    {groupThemes.map((t) => {
                      const isSelected = activeTheme === t.id;
                      return (
                        <button
                          key={t.id}
                          type="button"
                          className={`tl-theme-btn ${isSelected ? "is-active" : ""}`}
                          aria-pressed={isSelected}
                          onClick={() => setActiveTheme(t.id)}
                        >
                          <span className="tl-mini-swatches" aria-hidden="true">
                            <span style={{ background: t.swatches[0] }} />
                            <span style={{ background: t.swatches[2] }} />
                            <span style={{ background: t.swatches[3] }} />
                          </span>
                          <span className="tl-theme-btn-name">
                            {t.id === "terrace-retro" ? "Terrace Retro ’90s" : t.name}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {/* Active Theme Context Strip + Theme-Specific Live Controls */}
        <div className="tl-context-strip">
          <div className="tl-context-meta">
            <strong className="tl-context-name">{currentSpec.name}</strong>
            <span className="tl-sep" aria-hidden="true">·</span>
            <span className="tl-context-desc">{currentSpec.tagline}</span>
            <span className="tl-sep" aria-hidden="true">·</span>
            <span className="tl-context-note">
              {activeTheme === "dynamic-club"
                ? `${currentClub.code} ${clubTone} · ${clubPattern} · Contrast ${derivedClub.contrastAccent}:1 (WCAG AA)`
                : activeTheme === "super-sunday"
                  ? `Theme V4 · Layout: ${activeV4Layout.name} · ${currentSpec.typographyNote}`
                  : currentSpec.typographyNote}
            </span>
          </div>

          <div className="tl-context-controls">
            {/* Super Sunday Broadcast 6 studio lighting packs (synced with Options V4) */}
            {activeTheme === "super-sunday" && (
              <div className="tl-seg tl-seg-wrap" role="group" aria-label="Broadcast studio colour pack">
                {BROADCAST_STUDIO_PRESETS.map((bp) => (
                  <button
                    key={bp.id}
                    type="button"
                    className={broadcastPalette === bp.id ? "is-active" : ""}
                    aria-pressed={broadcastPalette === bp.id}
                    onClick={() => savePrefs({ ...prefs, uiVersion: "v4", v4Color: bp.id })}
                  >
                    {bp.name}
                  </button>
                ))}
              </div>
            )}

            {/* Dynamic Club Kit live controls */}
            {activeTheme === "dynamic-club" && (
              <>
                <div className="tl-control-group">
                  <label htmlFor="tl-club-select" className="tl-control-label">Club kit</label>
                  <select
                    id="tl-club-select"
                    className="tl-select"
                    value={clubId}
                    onChange={(e) => handleSelectClub(e.target.value)}
                  >
                    {CLUB_KIT_PRESETS.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name} ({c.code})
                      </option>
                    ))}
                  </select>
                </div>

                <div className="tl-seg" role="group" aria-label="Adaptive finish">
                  <button
                    type="button"
                    className={clubTone === "dark" ? "is-active" : ""}
                    aria-pressed={clubTone === "dark"}
                    onClick={() => setClubTone("dark")}
                  >
                    Dark
                  </button>
                  <button
                    type="button"
                    className={clubTone === "light" ? "is-active" : ""}
                    aria-pressed={clubTone === "light"}
                    onClick={() => setClubTone("light")}
                  >
                    Light
                  </button>
                </div>

                <div className="tl-seg" role="group" aria-label="Kit texture pattern">
                  {(
                    [
                      ["pinstripes", "Pinstripes"],
                      ["sash", "Sash"],
                      ["halftone", "Halftone"],
                    ] as [ClubKitPattern, string][]
                  ).map(([pat, label]) => (
                    <button
                      key={pat}
                      type="button"
                      className={clubPattern === pat ? "is-active" : ""}
                      aria-pressed={clubPattern === pat}
                      onClick={() => setClubPattern(pat)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </>
            )}

            {/* Terrace Retro variant switch */}
            {activeTheme === "terrace-retro" && (
              <div className="tl-seg" role="group" aria-label="Terrace palette variant">
                <button
                  type="button"
                  className={terraceMode === "newsprint" ? "is-active" : ""}
                  aria-pressed={terraceMode === "newsprint"}
                  onClick={() => setTerraceMode("newsprint")}
                >
                  Newsprint Daylight
                </button>
                <button
                  type="button"
                  className={terraceMode === "crt-navy" ? "is-active" : ""}
                  aria-pressed={terraceMode === "crt-navy"}
                  onClick={() => setTerraceMode("crt-navy")}
                >
                  CRT Pitch Navy
                </button>
              </div>
            )}

            {/* Tactical Blueprint variant switch */}
            {activeTheme === "tactical-blueprint" && (
              <div className="tl-seg" role="group" aria-label="Blueprint surface variant">
                <button
                  type="button"
                  className={blueprintMode === "drafting-navy" ? "is-active" : ""}
                  aria-pressed={blueprintMode === "drafting-navy"}
                  onClick={() => setBlueprintMode("drafting-navy")}
                >
                  Drafting Navy
                </button>
                <button
                  type="button"
                  className={blueprintMode === "matte-stone" ? "is-active" : ""}
                  aria-pressed={blueprintMode === "matte-stone"}
                  onClick={() => setBlueprintMode("matte-stone")}
                >
                  Matte Stone
                </button>
              </div>
            )}

            {/* Shared 0-100 vs 0-20 rating scale */}
            <div className="tl-seg" role="group" aria-label="Rating scale">
              <button
                type="button"
                className={ratingScale === "100" ? "is-active" : ""}
                aria-pressed={ratingScale === "100"}
                onClick={() => {
                  setLabScale("100");
                  savePrefs({ ...prefs, attrScale: "100" });
                }}
              >
                0–100
              </button>
              <button
                type="button"
                className={ratingScale === "20" ? "is-active" : ""}
                aria-pressed={ratingScale === "20"}
                onClick={() => {
                  setLabScale("20");
                  savePrefs({ ...prefs, attrScale: "20" });
                }}
              >
                0–20 FM
              </button>
            </div>
          </div>
        </div>
      </section>

      {/* Main Interactive Preview Viewport */}
      <main className="tl-stage" data-screen="theme-lab-stage">
        {activeTab === "tactics-redesign" && <TacticsPreview />}
        {activeTab === "location" && <LocationPreview />}
        {activeTab === "attributes" && <PlayerAttributesPreview ratingScale={ratingScale} />}
        {activeTab === "headers" && <HeadersPreview ratingScale={ratingScale} />}

        {activeTab === "portal" && (
          <div className="tl-portal">
            {/* Dominant Focal Anchor: Matchday Broadcast / Editorial Hero Banner */}
            <section className="tl-match-hero" aria-label="Next matchday fixture">
              <div className="tl-match-hero-pattern" aria-hidden="true" />
              <div className="tl-match-hero-top">
                <div className="tl-meta-line">
                  <span>{homeLeague}</span>
                  <span aria-hidden="true">·</span>
                  <span>Matchweek 29</span>
                  <span aria-hidden="true">·</span>
                  <span>{homeStadium}</span>
                  <span aria-hidden="true">·</span>
                  <span>Sun 16:30</span>
                </div>
                <div className="tl-match-state-label">
                  <span>
                    {simStep === 0
                      ? "PRE-MATCH BRIEF"
                      : simStep === SIM_MATCH_TIMELINE.length - 1
                        ? "FULL TIME"
                        : `LIVE ${currentSim.minute}'`}
                  </span>
                </div>
              </div>

              <div className="tl-scorebug-row">
                <div className="tl-team-block is-home">
                  <span className="tl-crest-mark" aria-hidden="true">
                    {homeTeamCode}
                  </span>
                  <div className="tl-team-copy">
                    <h1>{homeTeamName}</h1>
                    <span className="tl-team-sub">1st · 68 pts · Form W W D W W</span>
                  </div>
                </div>

                <div className="tl-score-center" data-testid="match-scorebug">
                  {simStep === 0 ? (
                    <div className="tl-score-digits">
                      <span className="tl-kickoff-vs">VS</span>
                    </div>
                  ) : (
                    <div className="tl-score-digits">
                      <span>{currentSim.homeScore}</span>
                      <span className="tl-score-dash">–</span>
                      <span>{currentSim.awayScore}</span>
                    </div>
                  )}
                  <span className="tl-score-clock">
                    {simStep === 0 ? "KICK-OFF 16:30" : `${currentSim.minute}' · ${currentSim.type}`}
                  </span>
                </div>

                <div className="tl-team-block is-away">
                  <div className="tl-team-copy is-right">
                    <h2>Merseyside Reds</h2>
                    <span className="tl-team-sub">2nd · 66 pts · Form W D W W W</span>
                  </div>
                  <span className="tl-crest-mark is-away-crest" aria-hidden="true">
                    MRY
                  </span>
                </div>
              </div>

              <div className="tl-match-hero-foot">
                <p className="tl-commentary" data-testid="match-commentary">
                  {currentSim.text}
                </p>
                <div className="tl-hero-actions">
                  <button type="button" className="tl-primary-btn" onClick={handleAdvanceMatch}>
                    {simStep === 0
                      ? "Kick Off Match Preview"
                      : simStep >= SIM_MATCH_TIMELINE.length - 1
                        ? "Reset Match Preview"
                        : isLiveSim
                          ? "Next Key Highlight →"
                          : "Continue"}
                  </button>
                  <button type="button" className="tl-secondary-btn" onClick={() => setActiveTab("tactics")}>
                    Adjust Tactics ({formation})
                  </button>
                </div>
              </div>
            </section>

            {/* Full-Width 4-Column KPI Strip */}
            <section className="tl-kpi-strip" aria-label="Club pulse metrics">
              <div className="tl-kpi">
                <span className="tl-kpi-label">Squad Cohesion</span>
                <strong className="tl-kpi-val">{baseCohesion}%</strong>
                <span className="tl-kpi-sub">
                  {moraleBoost > 0 ? `+${moraleBoost}% from inbox talks` : "High tactical trust"}
                </span>
              </div>
              <div className="tl-kpi">
                <span className="tl-kpi-label">Transfer Budget</span>
                <strong className="tl-kpi-val">£84.5M</strong>
                <span className="tl-kpi-sub">£1.92M / wk wage headroom</span>
              </div>
              <div className="tl-kpi">
                <span className="tl-kpi-label">Expected Goals (Last 5)</span>
                <strong className="tl-kpi-val">2.34 xG</strong>
                <span className="tl-kpi-sub">0.71 xGA · +1.63 net edge</span>
              </div>
              <div className="tl-kpi">
                <span className="tl-kpi-label">Match Sharpness</span>
                <strong className="tl-kpi-val">94%</strong>
                <span className="tl-kpi-sub">All 11 starters fit · 0 new knocks</span>
              </div>
            </section>

            {/* Two-Column Manager Desk: Priority Inbox + League Table */}
            <div className="tl-portal-grid">
              {/* Interactive Manager Inbox */}
              <section className="tl-panel" aria-label="Manager inbox">
                <div className="tl-panel-head">
                  <h3>Manager Inbox</h3>
                  <span className="tl-panel-meta">
                    {INBOX_BRIEFS.length - Object.keys(inboxResponses).length} awaiting decision
                  </span>
                </div>

                <div className="tl-inbox-layout">
                  <div className="tl-inbox-list" role="tablist" aria-label="Inbox threads">
                    {INBOX_BRIEFS.map((item) => {
                      const isOpen = item.id === selectedInbox.id;
                      const answered = Boolean(inboxResponses[item.id]);
                      return (
                        <button
                          key={item.id}
                          type="button"
                          role="tab"
                          aria-selected={isOpen}
                          className={`tl-inbox-row ${isOpen ? "is-active" : ""}`}
                          onClick={() => setSelectedInboxId(item.id)}
                        >
                          <div className="tl-inbox-row-top">
                            <strong>{item.sender}</strong>
                            <span className="tl-mono-muted">{item.time}</span>
                          </div>
                          <span className="tl-inbox-subj">{item.subject}</span>
                          <span className="tl-inbox-cat">
                            {item.category}
                            {answered ? " · Actioned" : " · Needs reply"}
                          </span>
                        </button>
                      );
                    })}
                  </div>

                  <article className="tl-inbox-detail" aria-live="polite">
                    <div className="tl-meta-line">
                      <span>{selectedInbox.sender}</span>
                      <span aria-hidden="true">·</span>
                      <span>{selectedInbox.role}</span>
                      <span aria-hidden="true">·</span>
                      <span>{selectedInbox.category}</span>
                    </div>
                    <h4>{selectedInbox.subject}</h4>
                    <p>{selectedInbox.body}</p>

                    {inboxResponses[selectedInbox.id] ? (
                      <div className="tl-decision-confirm" data-testid="inbox-decision-result">
                        <strong>Decision logged:</strong> {inboxResponses[selectedInbox.id].label}
                        <span>{inboxResponses[selectedInbox.id].effect}</span>
                      </div>
                    ) : (
                      <div className="tl-reply-actions">
                        {selectedInbox.replies.map((rep) => (
                          <button
                            key={rep.id}
                            type="button"
                            className="tl-secondary-btn"
                            onClick={() =>
                              handleInboxReply(selectedInbox.id, rep.label, rep.effect, rep.moraleDelta)
                            }
                          >
                            {rep.label}
                          </button>
                        ))}
                      </div>
                    )}
                  </article>
                </div>
              </section>

              {/* Interactive League Standings */}
              <section className="tl-panel" aria-label="League standings">
                <div className="tl-panel-head">
                  <h3>{homeLeague} Table</h3>
                  <span className="tl-panel-meta">Top 6 · Click row to focus</span>
                </div>

                <div className="tl-table-scroll">
                  <table className="tl-table">
                    <thead>
                      <tr>
                        <th className="num">#</th>
                        <th>Club</th>
                        <th className="num">P</th>
                        <th className="num">GD</th>
                        <th className="num">Pts</th>
                        <th>Form</th>
                      </tr>
                    </thead>
                    <tbody>
                      {LEAGUE_TABLE.map((row) => {
                        const isMine = row.clubId === "arsenal";
                        const isFocused = row.clubId === highlightedClubId;
                        const label = isMine ? homeTeamName : row.club;
                        const pts = isMine && simStep === SIM_MATCH_TIMELINE.length - 1 ? row.pts + 3 : row.pts;
                        const played =
                          isMine && simStep === SIM_MATCH_TIMELINE.length - 1 ? row.played + 1 : row.played;
                        return (
                          <tr
                            key={row.clubId}
                            className={`${isMine ? "is-club-row" : ""} ${isFocused ? "is-focused" : ""}`}
                            onClick={() => setHighlightedClubId(row.clubId)}
                          >
                            <td className="num">{row.pos}</td>
                            <td>
                              <button
                                type="button"
                                className="tl-row-btn"
                                onClick={() => setHighlightedClubId(row.clubId)}
                              >
                                <span className="tl-code">{isMine ? homeTeamCode : row.code}</span>
                                <span>{label}</span>
                              </button>
                            </td>
                            <td className="num">{played}</td>
                            <td className="num">{row.gd > 0 ? `+${row.gd}` : row.gd}</td>
                            <td className="num tl-pts">{pts}</td>
                            <td className="tl-form-cell">
                              {row.form.map((res, idx) => (
                                <span key={idx} className={`tl-form-ch is-${res.toLowerCase()}`}>
                                  {res}
                                </span>
                              ))}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </section>
            </div>
          </div>
        )}

        {activeTab === "live-match" && (
          <LiveMatchView
            homeTeamName={homeTeamName}
            homeTeamCode={homeTeamCode}
            ratingScale={ratingScale}
          />
        )}

        {activeTab === "transfers" && <TransfersView ratingScale={ratingScale} />}

        {activeTab === "competitions" && <CompetitionsView />}

        {activeTab === "training" && <TrainingPressView />}

        {activeTab === "tactics" && (
          <div className="tl-tactics-view">
            <section className="tl-panel tl-tactics-main">
              <div className="tl-panel-head">
                <div>
                  <h3>First XI Tactical Shape</h3>
                  <span className="tl-panel-meta">
                    Click any player on the pitch to inspect role and key attributes
                  </span>
                </div>

                <div className="tl-tactics-bar">
                  <div className="tl-seg" role="group" aria-label="Pitch camera angle">
                    <button
                      type="button"
                      className={pitch3D ? "is-active" : ""}
                      aria-pressed={pitch3D}
                      onClick={() => setPitch3D(true)}
                    >
                      3D Studio View
                    </button>
                    <button
                      type="button"
                      className={!pitch3D ? "is-active" : ""}
                      aria-pressed={!pitch3D}
                      onClick={() => setPitch3D(false)}
                    >
                      2D Overhead
                    </button>
                  </div>

                  <div className="tl-seg" role="group" aria-label="Formation selector">
                    {FORMATIONS_LIST.map((f) => (
                      <button
                        key={f}
                        type="button"
                        className={formation === f ? "is-active" : ""}
                        aria-pressed={formation === f}
                        onClick={() => setFormation(f)}
                      >
                        {f}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <div className="tl-tactics-split">
                <PitchBoard
                  themeId={activeTheme}
                  formation={formation}
                  mentality={mentality}
                  players={SAMPLE_SQUAD}
                  selectedPlayerId={selectedPlayerId}
                  onSelectPlayer={setSelectedPlayerId}
                  ratingScale={ratingScale}
                  blueprintLight={blueprintMode === "matte-stone"}
                  terraceDark={terraceMode === "crt-navy"}
                  accentHex={activeTheme === "dynamic-club" ? derivedClub.accent : undefined}
                  perspective3D={pitch3D}
                />

                <div className="tl-tactics-inspector" role="region" aria-label="Selected player & tactical controls">
                  <div className="tl-inspector-block">
                    <h4>Team Mentality &amp; Press Line</h4>
                    <div className="tl-mentality-list" role="radiogroup" aria-label="Team mentality">
                      {MENTALITIES.map((m) => (
                        <button
                          key={m.id}
                          type="button"
                          className={`tl-mentality-btn ${mentality === m.id ? "is-active" : ""}`}
                          aria-pressed={mentality === m.id}
                          onClick={() => setMentality(m.id)}
                        >
                          <strong>{m.label}</strong>
                          <span>{m.note}</span>
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="tl-inspector-block" data-testid="selected-player-panel">
                    <div className="tl-player-head">
                      <div>
                        <div className="tl-meta-line">
                          <span>#{selectedPlayer.shirt}</span>
                          <span aria-hidden="true">·</span>
                          <span>{selectedPlayer.pos}</span>
                          <span aria-hidden="true">·</span>
                          <span>{selectedPlayer.nationality}</span>
                        </div>
                        <h4>{selectedPlayer.name}</h4>
                        <span className="tl-panel-meta">{selectedPlayer.role}</span>
                      </div>
                      <div className="tl-big-rating">
                        <span>{formatRating(selectedPlayer.rating, ratingScale)}</span>
                        <small>{ratingScale === "20" ? "OVR / 20" : "OVR"}</small>
                      </div>
                    </div>

                    <div className="tl-attr-bars">
                      {(
                        [
                          ["Pace", selectedPlayer.attrs.pace],
                          ["Passing", selectedPlayer.attrs.passing],
                          ["Vision", selectedPlayer.attrs.vision],
                          ["Finishing", selectedPlayer.attrs.finishing],
                          ["Defending", selectedPlayer.attrs.defending],
                          ["Stamina", selectedPlayer.attrs.stamina],
                        ] as [string, number][]
                      ).map(([label, val]) => (
                        <div key={label} className="tl-attr-row">
                          <span>{label}</span>
                          <div className="tl-bar-track" aria-hidden="true">
                            <div className="tl-bar-fill" style={{ width: `${val}%` }} />
                          </div>
                          <strong className="num">{formatRating(val, ratingScale)}</strong>
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            </section>
          </div>
        )}

        {activeTab === "squad" && (
          <div className="tl-squad-view">
            <section className="tl-panel">
              <div className="tl-panel-head tl-squad-head">
                <div>
                  <h3>First Team Squad &amp; Valuation</h3>
                  <span className="tl-panel-meta">
                    Showing {filteredSquad.length} of {SAMPLE_SQUAD.length} players
                  </span>
                </div>

                <div className="tl-squad-controls">
                  <div className="tl-seg" role="group" aria-label="Position filter">
                    {(["ALL", "GK", "DEF", "MID", "FWD"] as const).map((pos) => (
                      <button
                        key={pos}
                        type="button"
                        className={posFilter === pos ? "is-active" : ""}
                        aria-pressed={posFilter === pos}
                        onClick={() => setPosFilter(pos)}
                      >
                        {pos === "ALL" ? "All" : pos}
                      </button>
                    ))}
                  </div>

                  <label className="tl-search-wrap">
                    <span className="tl-sr-only">Search squad</span>
                    <input
                      type="search"
                      className="tl-input"
                      placeholder="Search player or role…"
                      value={searchQuery}
                      onChange={(e) => setSearchQuery(e.target.value)}
                    />
                  </label>

                  <select
                    aria-label="Sort squad by"
                    className="tl-select"
                    value={sortBy}
                    onChange={(e) => setSortBy(e.target.value as "rating" | "form" | "age" | "valueM")}
                  >
                    <option value="rating">Sort: Rating</option>
                    <option value="form">Sort: Match Form</option>
                    <option value="valueM">Sort: Market Value</option>
                    <option value="age">Sort: Youngest First</option>
                  </select>
                </div>
              </div>

              {filteredSquad.length === 0 ? (
                <div className="tl-empty-state" data-testid="squad-empty">
                  <h4>No players match your filter</h4>
                  <p>Clear the search query or switch back to all positions to view the full squad.</p>
                  <button
                    type="button"
                    className="tl-secondary-btn"
                    onClick={() => {
                      setPosFilter("ALL");
                      setSearchQuery("");
                    }}
                  >
                    Reset Squad Filters
                  </button>
                </div>
              ) : (
                <div className="tl-squad-split">
                  <div className="tl-table-scroll">
                    <table className="tl-table">
                      <thead>
                        <tr>
                          <th className="num">#</th>
                          <th>Player</th>
                          <th>Pos</th>
                          <th className="num">Age</th>
                          <th className="num">OVR</th>
                          <th className="num">Form</th>
                          <th className="num">Fit</th>
                          <th className="num">Value</th>
                        </tr>
                      </thead>
                      <tbody>
                        {filteredSquad.map((p) => {
                          const isSel = p.id === selectedPlayer.id;
                          return (
                            <tr
                              key={p.id}
                              className={isSel ? "is-focused" : ""}
                              onClick={() => setSelectedPlayerId(p.id)}
                            >
                              <td className="num">{p.shirt}</td>
                              <td>
                                <button
                                  type="button"
                                  className="tl-row-btn"
                                  onClick={() => setSelectedPlayerId(p.id)}
                                >
                                  <strong>{p.name}</strong>
                                  <span className="tl-row-sub">{p.role}</span>
                                </button>
                              </td>
                              <td>{p.pos}</td>
                              <td className="num">{p.age}</td>
                              <td className="num tl-pts">{formatRating(p.rating, ratingScale)}</td>
                              <td className="num">{p.form.toFixed(1)}</td>
                              <td className="num">{p.fitness}%</td>
                              <td className="num">£{p.valueM}M</td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>

                  <div className="tl-tactics-inspector" role="region" aria-label="Player profile summary">
                    <div className="tl-inspector-block">
                      <div className="tl-player-head">
                        <div>
                          <div className="tl-meta-line">
                            <span>{selectedPlayer.nationality}</span>
                            <span aria-hidden="true">·</span>
                            <span>Morale: {selectedPlayer.morale}</span>
                          </div>
                          <h4>{selectedPlayer.name}</h4>
                          <span className="tl-panel-meta">{selectedPlayer.role}</span>
                        </div>
                        <div className="tl-big-rating">
                          <span>{formatRating(selectedPlayer.rating, ratingScale)}</span>
                          <small>£{selectedPlayer.valueM}M</small>
                        </div>
                      </div>

                      <div className="tl-attr-bars">
                        {(
                          [
                            ["Pace", selectedPlayer.attrs.pace],
                            ["Passing", selectedPlayer.attrs.passing],
                            ["Vision", selectedPlayer.attrs.vision],
                            ["Finishing", selectedPlayer.attrs.finishing],
                            ["Defending", selectedPlayer.attrs.defending],
                            ["Stamina", selectedPlayer.attrs.stamina],
                          ] as [string, number][]
                        ).map(([label, val]) => (
                          <div key={label} className="tl-attr-row">
                            <span>{label}</span>
                            <div className="tl-bar-track" aria-hidden="true">
                              <div className="tl-bar-fill" style={{ width: `${val}%` }} />
                            </div>
                            <strong className="num">{formatRating(val, ratingScale)}</strong>
                          </div>
                        ))}
                      </div>
                    </div>
                  </div>
                </div>
              )}
            </section>
          </div>
        )}

        {activeTab === "compare" && (
          <div className="tl-compare-view">
            {THEME_GROUPS.map((group) => {
              const items = SHOWCASE_THEMES.filter((t) => t.group === group.id);
              return (
                <section key={group.id} className="tl-compare-group">
                  <div className="tl-compare-head">
                    <h2>{group.title}</h2>
                    <p>{group.subtitle}</p>
                  </div>
                  <div className="tl-compare-grid">
                    {items.map((t) => {
                      const isCurrent = activeTheme === t.id;
                      return (
                        <article
                          key={t.id}
                          className={`tl-compare-card ${isCurrent ? "is-current" : ""}`}
                        >
                          <div
                            className="tl-compare-banner"
                            style={{
                              background: t.swatches[0],
                              borderBottom: `3px solid ${t.swatches[2]}`,
                            }}
                          >
                            <div className="tl-compare-mini-ui">
                              <span
                                className="tl-compare-mini-score"
                                style={{
                                  background: t.swatches[1],
                                  color: t.swatches[2],
                                }}
                              >
                                NLD 2 – 1 MRY
                              </span>
                              <span
                                className="tl-compare-mini-accent"
                                style={{ background: t.swatches[3] }}
                              />
                            </div>
                            <div className="tl-compare-swatches">
                              {t.swatches.map((hex) => (
                                <span key={hex} style={{ background: hex }} title={hex} />
                              ))}
                            </div>
                          </div>

                          <div className="tl-compare-body">
                            <div className="tl-meta-line">
                              <span>{t.modeLabel}</span>
                              <span aria-hidden="true">·</span>
                              <span>{t.inspiration}</span>
                            </div>
                            <h3>{t.name}</h3>
                            <p>{t.tagline}</p>
                            <dl className="tl-spec-dl">
                              <div>
                                <dt>Typography</dt>
                                <dd>{t.typographyNote}</dd>
                              </div>
                              <div>
                                <dt>Surface</dt>
                                <dd>{t.surfaceNote}</dd>
                              </div>
                              <div>
                                <dt>Signature</dt>
                                <dd>{t.signatureTouch}</dd>
                              </div>
                            </dl>
                            <button
                              type="button"
                              className={isCurrent ? "tl-primary-btn" : "tl-secondary-btn"}
                              onClick={() => {
                                setActiveTheme(t.id);
                                setActiveTab("portal");
                              }}
                            >
                              {isCurrent ? "Active — Open Live View" : `Preview ${t.name}`}
                            </button>
                          </div>
                        </article>
                      );
                    })}
                  </div>
                </section>
              );
            })}
          </div>
        )}
      </main>
    </div>
    {optionsOpen && <OptionsDialog onClose={() => setOptionsOpen(false)} />}
    </>
  );
}
