import { useMemo, useState } from "react";
import type { CareerHeader, FinanceView, FixtureRow, TableView, TrainingView } from "../../types";
import type { InboxView } from "../../inbox/types";
import type { NewsFeed } from "../../officeTypes";
import { CareerModuleProvider, type CareerModuleContextValue } from "../../layout/context";
import { GameNavProvider } from "../../ui/GameNav";
import OptionsDialog from "../../ui/OptionsDialog";
import { V4_COLORS, V4_LAYOUTS, usePrefs } from "../../ui/prefs";
import Crest from "../../components/Crest";
import PortalV4, { type PortalV4PreviewBundle } from "./PortalV4";
import PreMatch from "./PreMatch";
import HeadersPreview from "../../themelab/HeadersPreview";
import type { Tab } from "./CareerScreen";
import { backdropForTab } from "./v4BroadcastHelpers";

const SAMPLE_FIXTURE: FixtureRow = {
  id: 901,
  date: "2026-03-15",
  competition_id: 1,
  competition: "Premier Division",
  kind: "league",
  round_name: "Matchweek 29",
  round: 29,
  home_id: 1,
  home: "North London FC",
  home_kit: { primary: "#dc2626", secondary: "#ffffff", pattern: "plain", crest: 1, code: "NLD" },
  away_id: 2,
  away: "Merseyside Reds",
  away_kit: { primary: "#b91c1c", secondary: "#facc15", pattern: "plain", crest: 2, code: "MRY" },
  neutral: false,
  venue: "Ashburton Park",
  home_goals: null,
  away_goals: null,
  penalties: null,
  extra_time: false,
  attendance: 60240,
  leg: 0,
  aggregate: null,
  kickoff: "16:30",
  kickoff_set: true,
};

const SAMPLE_HEADER: CareerHeader = {
  date: "2026-03-15",
  weekday: 6,
  season: 2025,
  club_id: 1,
  club: "North London FC",
  short_name: "NLD",
  kit: SAMPLE_FIXTURE.home_kit,
  seat: { manager: true, owner: false, player: false, agent: false, international: false } as unknown as CareerHeader["seat"],
  competition_id: 1,
  competition: "Premier Division",
  position: 1,
  played: 28,
  points: 68,
  expected_position: 2,
  board_confidence: 88,
  balance: 112_000_000,
  unread: 3,
  next_fixture: SAMPLE_FIXTURE,
  match_today: true,
  sacked: false,
  window_open: true,
  bids_waiting: 2,
  editor_used: false,
  press_due: false,
  seat_title: "First Team Manager",
  person_name: "Alex Mercer",
  decisions: 2,
  news_unread: 2,
  sponsor_offers: 0,
  duty_proposals: 0,
  inbox_decisions: 2,
  board_alerts: 0,
  facility_alerts: 0,
  pages: [],
  out_of_work: false,
};

const SAMPLE_TABLE: TableView = {
  competition_id: 1,
  name: "Premier Division",
  rows: [
    { position: 1, club_id: 1, club: "North London FC", played: 28, won: 21, drawn: 5, lost: 2, goals_for: 64, goals_against: 23, goal_difference: 41, points: 68, form: "WWDWW", zone: "champions" },
    { position: 2, club_id: 2, club: "Merseyside Reds", played: 28, won: 20, drawn: 6, lost: 2, goals_for: 59, goals_against: 23, goal_difference: 36, points: 66, form: "WDWWW", zone: "champions" },
    { position: 3, club_id: 3, club: "East Manchester", played: 28, won: 19, drawn: 5, lost: 4, goals_for: 61, goals_against: 27, goal_difference: 34, points: 62, form: "WLWWD", zone: "champions" },
    { position: 4, club_id: 4, club: "West London Blues", played: 28, won: 16, drawn: 6, lost: 6, goals_for: 49, goals_against: 31, goal_difference: 18, points: 54, form: "WWLWD", zone: "champions" },
    { position: 5, club_id: 5, club: "Tyneside United", played: 28, won: 15, drawn: 6, lost: 7, goals_for: 47, goals_against: 33, goal_difference: 14, points: 51, form: "DWWDL", zone: "playoff" },
    { position: 6, club_id: 6, club: "Midlands Villa", played: 28, won: 14, drawn: 7, lost: 7, goals_for: 45, goals_against: 34, goal_difference: 11, points: 49, form: "WDDWL", zone: "" },
  ],
};

const SAMPLE_PREVIEW_BUNDLE: PortalV4PreviewBundle = {
  inboxView: {
    unread: 3,
    decisions: 2,
    deadlines: 1,
    items: [
      {
        key: "m1",
        message_id: 1,
        kind: "decision",
        category: "staff",
        date: "2026-03-15",
        due: null,
        days_left: null,
        from: "A. Stuivenberg · Assistant Manager",
        subject: "Pre-match tactical brief: Merseyside high line",
        body: "Merseyside Reds push their full-backs 14 metres past halfway during build-up. Switching to direct early switches toward our right channel gave us 2.1 xG in training drills.",
        read: false,
        flagged: false,
        archived: false,
        urgent: true,
        screen: "tactics",
        action: "Open Tactics",
      } as unknown as InboxView["items"][number],
      {
        key: "event-2026-03-16-0",
        message_id: null,
        kind: "deadline",
        category: "squad",
        date: "2026-03-15",
        due: "2026-03-16",
        days_left: 1,
        from: "Diary",
        subject: "Team meeting",
        body: "Team meeting in the morning. Routine weekly meeting on your diary — open Schedule if you want to move or cancel it.",
        read: false,
        flagged: false,
        archived: false,
        urgent: true,
        screen: "schedule",
        action: "Open Schedule",
      } as unknown as InboxView["items"][number],
      {
        key: "m2",
        message_id: 2,
        kind: "decision",
        category: "scouting",
        date: "2026-03-14",
        due: null,
        days_left: null,
        from: "E. Gaspar · Sporting Director",
        subject: "Scout dossier: 19yo Lisbon deep playmaker",
        body: "Release clause sits at £38M until June 30. Two continental rivals have already opened preliminary talks with his camp.",
        read: false,
        flagged: false,
        archived: false,
        urgent: false,
        screen: "transfers",
        action: "Open Transfer Room",
      } as unknown as InboxView["items"][number],
      {
        key: "m3",
        message_id: 3,
        kind: "message",
        category: "board",
        date: "2026-03-13",
        due: null,
        days_left: null,
        from: "Board of Directors",
        subject: "Champions Cup quarter-final bonus approved",
        body: "Following the 3-1 aggregate victory, the board have unlocked an additional £12M for summer recruitment.",
        read: true,
        flagged: false,
        archived: false,
        urgent: false,
        screen: "club",
        action: "Club Finances",
      } as unknown as InboxView["items"][number],
    ],
  } as unknown as InboxView,
  newsFeed: {
    items: [
      { id: 1, date: "2026-03-15", source: "Touchline Broadcast", headline: "Title six-pointer under the floodlights at Ashburton Park", body: "First meets second in Matchweek 29 with just two points separating the top two.", ours: true, importance: 9 },
      { id: 2, date: "2026-03-14", source: "European Wire", headline: "Continental Quarter-Final draw sets blockbuster tie", body: "North London FC face a mouth-watering two-legged clash next month.", ours: true, importance: 8 },
    ],
  } as unknown as NewsFeed,
  fixtures: [
    { ...SAMPLE_FIXTURE, id: 898, date: "2026-03-01", round_name: "MW 27", away: "Tyneside United", home_goals: 3, away_goals: 1 },
    { ...SAMPLE_FIXTURE, id: 899, date: "2026-03-08", round_name: "MW 28", home_id: 4, home: "West London Blues", away_id: 1, away: "North London FC", home_goals: 1, away_goals: 2 },
    SAMPLE_FIXTURE,
    { ...SAMPLE_FIXTURE, id: 902, date: "2026-03-22", round_name: "MW 30", away: "Midlands Villa", kickoff: "14:00" },
  ],
  table: SAMPLE_TABLE,
  finances: {
    balance: 112_000_000,
    transfer_budget: 84_500_000,
    wage_budget_weekly: 4_200_000,
    player_wages_weekly: 2_120_000,
    staff_wages_weekly: 160_000,
  } as unknown as FinanceView,
  training: {
    plan_name: "Match Prep · High Press",
    formation: "4-3-3",
    cohesion: 0.84,
    familiarity: [["4-3-3", 0.91]],
    players: Array.from({ length: 23 }, (_, i) => ({
      sharpness: i % 2 === 0 ? 0.95 : 0.93,
      condition: 0.93,
      injury_days: 0,
      risk: "Low",
    })),
  } as unknown as TrainingView,
  oppReport: {
    name: "Merseyside Reds",
    formation: "4-2-3-1",
    style: "High Counter-Press",
    mentality: "Attacking",
    advice: ["Exploit space behind advanced full-backs on early diagonal switches."],
  } as unknown as PortalV4PreviewBundle["oppReport"],
};

/**
 * Interactive standalone preview of the REAL Theme V4 Career Shell (PortalV4 +
 * screen-aware full-bleed backdrop + PreMatch 3D modal + Options) for web preview
 * when Tauri desktop runtime is not active.
 */
export default function V4GamePreview({ onBackToThemeLab }: { onBackToThemeLab: () => void }) {
  const [prefs, savePrefs] = usePrefs();
  const [tab, setTab] = useState<Tab>("home");
  const [showHeaders, setShowHeaders] = useState(true);
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [preMatchOpen, setPreMatchOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const activeLayout = V4_LAYOUTS.find((l) => l.id === prefs.v4Layout) ?? V4_LAYOUTS[0];
  const isSidebar = prefs.v4Layout === "sidebar";

  const moduleCtx: CareerModuleContextValue = useMemo(
    () => ({
      header: SAMPLE_HEADER,
      refresh: 0,
      busy: false,
      trades: true,
      screens: ["home", "tactics", "transfers", "competitions", "training", "squad", "tables", "inbox"],
      anLink: null,
      compPage: null,
      setCompPage: () => {},
      onTab: (t) => {
        setTab(t);
        setToast(t === "home" ? null : `Switched V4 backdrop to ${backdropForTab(t)} (${t})`);
      },
      onChange: () => {},
      onPlayer: () => {},
      onResume: () => {},
      onContinue: () => setPreMatchOpen(true),
      onDeadlineDay: () => {},
      onOpenAnalytics: () => {},
      onWatchSaved: () => {},
      onReadKickfeed: () => {},
    }),
    [],
  );

  return (
    <GameNavProvider
      value={{
        openPlayer: () => {},
        openClub: () => {},
        openNpc: () => {},
        openCompetition: () => {},
      }}
    >
      <CareerModuleProvider value={moduleCtx}>
        <div
          className={`shell career ${isSidebar ? "v3-sidebar-shell" : "v3-shell"} v4-broadcast-shell`}
          style={{ minHeight: "100vh", position: "relative" }}
        >
          {/* Full-screen live V4 Broadcast Backdrop (same DOM as CareerScreen) */}
          <div className="v4-studio-backdrop" aria-hidden="true">
            <img src={backdropForTab(tab)} alt="" className="v4-studio-photo" />
            <div className="v4-studio-beams" />
            <div className="v4-studio-carbon" />
          </div>

          <div className="career-main">
            <header className="v3-chrome">
              <div className="v3-topbar-primary">
                <div className="v3-tb-left">
                  <button type="button" className="v3-club-crest-btn" onClick={() => setTab("home")} title="Portal">
                    <Crest
                      club={SAMPLE_HEADER.club_id}
                      seed={SAMPLE_HEADER.kit.crest}
                      primary={SAMPLE_HEADER.kit.primary}
                      secondary={SAMPLE_HEADER.kit.secondary}
                      code={SAMPLE_HEADER.kit.code}
                      size={32}
                    />
                  </button>
                  <nav className="v3-primary-nav" aria-label="V4 Career Navigation">
                    <button
                      type="button"
                      className={`v3-pillar-btn ${showHeaders ? "active" : ""}`}
                      onClick={() => setShowHeaders(true)}
                    >
                      Entity Headers
                    </button>
                    {(
                      [
                        ["home", "Portal"],
                        ["tactics", "Tactics"],
                        ["transfers", "Transfers"],
                        ["competitions", "Competitions"],
                        ["training", "Training"],
                        ["squad", "Squad"],
                      ] as [Tab, string][]
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        type="button"
                        className={`v3-pillar-btn ${!showHeaders && tab === id ? "active" : ""}`}
                        onClick={() => {
                          setShowHeaders(false);
                          setTab(id);
                        }}
                      >
                        {label}
                      </button>
                    ))}
                  </nav>
                </div>

                <div className="row tight">
                  <button type="button" className="secondary small" onClick={() => setOptionsOpen(true)}>
                    Options ({activeLayout.name})
                  </button>
                  <button type="button" className="secondary small" onClick={onBackToThemeLab}>
                    Theme Lab
                  </button>
                  <button type="button" className="v3-continue-btn" onClick={() => setPreMatchOpen(true)}>
                    Matchday →
                  </button>
                </div>
              </div>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 10,
                  flexWrap: "wrap",
                  padding: "6px 14px",
                  background: "rgba(6, 10, 20, 0.72)",
                  borderBottom: "1px solid rgba(255, 255, 255, 0.10)",
                }}
              >
                <span className="small muted">
                  Theme V4 Broadcast Suite · Live Backdrop: <strong style={{ color: "var(--v4-accent-1)" }}>{backdropForTab(tab)}</strong>
                </span>
                <div className="v4-filter-pills" role="group" aria-label="Quick V4 Colour Pack">
                  {V4_COLORS.map((c) => (
                    <button
                      key={c.id}
                      type="button"
                      className={prefs.v4Color === c.id ? "active" : ""}
                      onClick={() => savePrefs({ ...prefs, uiVersion: "v4", v4Color: c.id })}
                    >
                      {c.name}
                    </button>
                  ))}
                </div>
              </div>
            </header>

            <main className="content">
              {showHeaders ? (
                <HeadersPreview ratingScale={prefs.attrScale === "20" ? "20" : "100"} />
              ) : (
                <>
                  {toast && (
                    <div className="v4-glass-panel" style={{ marginBottom: 14, display: "flex", justifyContent: "space-between", alignItems: "center", padding: "10px 16px" }}>
                      <span className="small">{toast}</span>
                      <button type="button" className="secondary small" onClick={() => { setTab("home"); setToast(null); }}>
                        Back to PortalV4
                      </button>
                    </div>
                  )}

                  <PortalV4
                    header={SAMPLE_HEADER}
                    refresh={0}
                    onTab={(t) => {
                      setTab(t);
                      if (t !== "home") {
                        setToast(`Live V4 Backdrop switched to ${backdropForTab(t)} for "${t}". Click "Matchday →" to inspect the 3D Pre-Match Studio modal.`);
                      } else {
                        setToast(null);
                      }
                    }}
                    onChange={() => {}}
                    previewData={SAMPLE_PREVIEW_BUNDLE}
                  />
                </>
              )}
            </main>
          </div>
        </div>

        {preMatchOpen && (
          <PreMatch
            fixture={SAMPLE_FIXTURE}
            header={SAMPLE_HEADER}
            busy={null}
            onPlay={() => setPreMatchOpen(false)}
            onTactics={() => {
              setPreMatchOpen(false);
              setTab("tactics");
            }}
            onClose={() => setPreMatchOpen(false)}
          />
        )}

        {optionsOpen && <OptionsDialog onClose={() => setOptionsOpen(false)} />}
      </CareerModuleProvider>
    </GameNavProvider>
  );
}
