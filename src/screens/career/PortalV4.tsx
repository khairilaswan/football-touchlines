import { useEffect, useMemo, useState } from "react";
import { api, niceDate, scoreText } from "../../api";
import { inboxApi } from "../../inbox/api";
import EmailCardView from "../../inbox/EmailCardView";
import { executeInlineEmailAction } from "../../inbox/inboxActions";
import type { EmailInlineAction, InboxCategory, InboxItem, InboxView } from "../../inbox/types";
import type { NewsFeed, NewsView } from "../../officeTypes";
import type {
  CareerHeader,
  FinanceView,
  FixtureRow,
  OppositionReport,
  PortalBootstrap,
  TableView,
  TalkKind,
  TrainingView,
} from "../../types";
import Crest from "../../components/Crest";
import { ClubLink, useGameNav } from "../../ui/GameNav";
import { MatchLink } from "../../ui/MatchLink";
import Modal from "../../ui/Modal";
import { useCareerModule } from "../../layout/context";
import type { Tab } from "./CareerScreen";
import ChatDialog from "./ChatDialog";
import {
  computeMatchdayHeroModel,
  computePortalV4Kpis,
} from "./v4BroadcastHelpers";
import { formatInboxWhen, inboxStatusBadge } from "./inboxHelpers";

type MsgFilter = "all" | "unread" | "decisions" | "upcoming";

const CAT_LABELS: Record<InboxCategory, string> = {
  board: "Board",
  staff: "Staff",
  squad: "Squad",
  transfers: "Transfers",
  scouting: "Scouting",
  money: "Finance",
  media: "Media",
  matches: "Match",
  diary: "Schedule",
  other: "Brief",
};

export interface PortalV4PreviewBundle {
  inboxView: InboxView | null;
  newsFeed: NewsFeed | null;
  fixtures: FixtureRow[];
  table: TableView | null;
  finances: FinanceView | null;
  training: TrainingView | null;
  oppReport: OppositionReport | null;
}

function outcomeOf(f: FixtureRow, clubId: number): "W" | "D" | "L" | null {
  if (f.home_goals === null || f.away_goals === null) return null;
  const mine = f.home_id === clubId ? f.home_goals : f.away_goals;
  const theirs = f.home_id === clubId ? f.away_goals : f.home_goals;
  if (mine > theirs) return "W";
  if (mine < theirs) return "L";
  return "D";
}

/**
 * Theme V4 — Super Sunday Broadcast Portal:
 *   Hero-first broadcast layout wired directly to live career data:
 *   1. Matchday Broadcast Hero (blurred stadium backdrop, 3D skewed VS plate, crests, form, glossy CTA)
 *   2. 4-Card Broadcast KPI Telemetry Strip (Squad Cohesion, Transfer Budget, Goals/Form, Match Sharpness)
 *   3. 2-Column Split: Inline Manager Inbox Reader (left) + Broadcast League Table (right)
 *   4. Compact Lower Broadcast Rail (News Headlines, Fixture Run, Opposition & 7-Day Training Strip)
 */
export default function PortalV4({
  header,
  refresh,
  bootstrapPortal,
  onTab,
  onChange,
  onOpenInboxItem,
  previewData,
  onPreviewInlineAction,
}: {
  header: CareerHeader;
  refresh: number;
  bootstrapPortal?: PortalBootstrap | null;
  onTab: (t: Tab) => void;
  onChange: () => void;
  onResume?: (c: { id: number; kind: TalkKind }) => void;
  onOpenInboxItem?: (key: string) => void;
  previewData?: PortalV4PreviewBundle;
  onPreviewInlineAction?: (action: EmailInlineAction, item: InboxItem) => string | Promise<string>;
}) {
  const careerCtx = useCareerModule();
  const nav = useGameNav();
  const [inboxView, setInboxView] = useState<InboxView | null>(
    () => previewData?.inboxView ?? bootstrapPortal?.inbox_view ?? null,
  );
  const [newsFeed, setNewsFeed] = useState<NewsFeed | null>(
    () => previewData?.newsFeed ?? bootstrapPortal?.news_feed ?? null,
  );
  const [fixtures, setFixtures] = useState<FixtureRow[]>(
    () => previewData?.fixtures ?? bootstrapPortal?.fixtures ?? [],
  );
  const [table, setTable] = useState<TableView | null>(
    () => previewData?.table ?? bootstrapPortal?.table ?? null,
  );
  const [finances, setFinances] = useState<FinanceView | null>(
    () => previewData?.finances ?? bootstrapPortal?.finances ?? null,
  );
  const [training, setTraining] = useState<TrainingView | null>(
    () => previewData?.training ?? bootstrapPortal?.training ?? null,
  );
  const [oppReport, setOppReport] = useState<OppositionReport | null>(
    () => previewData?.oppReport ?? bootstrapPortal?.opp_report ?? null,
  );

  const [msgFilter, setMsgFilter] = useState<MsgFilter>("all");
  const [selectedMsgKey, setSelectedMsgKey] = useState<string | null>(null);
  const [selectedNews, setSelectedNews] = useState<NewsView | null>(null);
  const [pressOpen, setPressOpen] = useState(false);
  const [busyInlineId, setBusyInlineId] = useState<string | null>(null);
  const [inlineFeedback, setInlineFeedback] = useState<{ tone: "ok" | "error"; text: string } | null>(null);

  const next = header.next_fixture;
  const oppId = next ? (next.home_id === header.club_id ? next.away_id : next.home_id) : null;

  useEffect(() => {
    if (previewData) {
      setInboxView(previewData.inboxView);
      setNewsFeed(previewData.newsFeed);
      setFixtures(previewData.fixtures);
      setTable(previewData.table);
      setFinances(previewData.finances);
      setTraining(previewData.training);
      setOppReport(previewData.oppReport);
      return;
    }
    if (refresh === 0 && bootstrapPortal) {
      setInboxView(bootstrapPortal.inbox_view);
      setNewsFeed(bootstrapPortal.news_feed);
      setFixtures(bootstrapPortal.fixtures);
      setTable(bootstrapPortal.table);
      setFinances(bootstrapPortal.finances);
      setTraining(bootstrapPortal.training);
      setOppReport(bootstrapPortal.opp_report);
      return;
    }
    let live = true;
    inboxApi.view().then((v) => live && setInboxView(v)).catch(() => live && setInboxView(null));
    api.newsFeed().then((v) => live && setNewsFeed(v)).catch(() => live && setNewsFeed(null));
    api.clubFixtures().then((v) => live && setFixtures(v)).catch(() => live && setFixtures([]));
    api.leagueTable(header.competition_id).then((v) => live && setTable(v)).catch(() => live && setTable(null));
    api.finances().then((v) => live && setFinances(v)).catch(() => live && setFinances(null));
    api.trainingView(undefined, 14).then((v) => live && setTraining(v)).catch(() => live && setTraining(null));
    if (oppId) {
      api.oppositionReport(oppId).then((v) => live && setOppReport(v)).catch(() => live && setOppReport(null));
    } else {
      setOppReport(null);
    }
    return () => {
      live = false;
    };
  }, [previewData, bootstrapPortal, refresh, header.competition_id, oppId]);

  const hero = useMemo(() => computeMatchdayHeroModel(header, table), [header, table]);
  const kpis = useMemo(
    () => computePortalV4Kpis(header, finances, training, table),
    [header, finances, training, table],
  );

  const visibleMessages = useMemo(() => {
    const all = (inboxView?.items ?? []).filter((m) => !m.archived);
    return all
      .filter((m) => {
        if (msgFilter === "unread") return !m.read;
        if (msgFilter === "decisions") return m.kind === "decision";
        if (msgFilter === "upcoming") return m.kind === "deadline";
        return true;
      })
      .slice(0, 14);
  }, [inboxView, msgFilter]);

  const activeMsg: InboxItem | null = useMemo(() => {
    if (!visibleMessages.length) return null;
    if (selectedMsgKey) {
      const found = visibleMessages.find((m) => m.key === selectedMsgKey);
      if (found) return found;
    }
    return visibleMessages[0];
  }, [visibleMessages, selectedMsgKey]);

  const decisionsCount = inboxView?.decisions ?? 0;
  const upcomingCount = inboxView?.deadlines ?? 0;
  const unreadCount = inboxView?.unread ?? header.unread;

  const tableSlice = useMemo(() => {
    if (!table || !table.rows.length) return [];
    const idx = table.rows.findIndex((r) => r.club_id === header.club_id);
    if (idx <= 5) return table.rows.slice(0, 8);
    const start = Math.max(0, Math.min(idx - 3, table.rows.length - 8));
    return table.rows.slice(start, start + 8);
  }, [table, header.club_id]);

  const newsItems = useMemo(() => {
    const items = newsFeed?.items ?? [];
    return [...items]
      .sort((a, b) => (b.ours ? 1 : 0) - (a.ours ? 1 : 0) || b.importance - a.importance)
      .slice(0, 4);
  }, [newsFeed]);

  const fixtureStrip = useMemo(() => {
    const played = fixtures.filter((f) => f.home_goals !== null).slice(-3);
    const upcoming = fixtures.filter((f) => f.home_goals === null).slice(0, 3);
    return [...played, ...upcoming];
  }, [fixtures]);

  function handleSelectMsg(item: InboxItem) {
    setSelectedMsgKey(item.key);
    setInlineFeedback(null);
    if (!previewData && !item.read && item.message_id !== null) {
      inboxApi
        .change({ kind: "read", id: item.message_id, read: true })
        .then((v) => {
          setInboxView(v);
          onChange();
        })
        .catch(() => {});
    }
  }

  async function handlePortalInlineAction(action: EmailInlineAction, item: InboxItem) {
    setBusyInlineId(action.id);
    setInlineFeedback(null);
    try {
      if (previewData && onPreviewInlineAction) {
        const msg = await onPreviewInlineAction(action, item);
        setInlineFeedback({ tone: "ok", text: msg });
        onChange();
      } else {
        const outcome = await executeInlineEmailAction(action.command);
        const refreshed = await inboxApi.view();
        setInboxView(refreshed);
        setInlineFeedback({ tone: "ok", text: outcome.message });
        onChange();
      }
    } catch (e) {
      setInlineFeedback({ tone: "error", text: String(e) });
    } finally {
      setBusyInlineId(null);
    }
  }

  return (
    <div className="v4-portal">
      {pressOpen && (
        <ChatDialog
          kind={{ kind: "press", fixture: null }}
          onClose={(changed) => {
            setPressOpen(false);
            if (changed) onChange();
          }}
        />
      )}

      {selectedNews && (
        <Modal
          title={selectedNews.headline}
          onClose={() => setSelectedNews(null)}
          size="wide"
          footer={
            <button
              type="button"
              className="secondary"
              onClick={() => {
                setSelectedNews(null);
                onTab("news");
              }}
            >
              Open Newsroom
            </button>
          }
        >
          <p className="muted small" style={{ marginTop: 0 }}>
            {selectedNews.source} · {niceDate(selectedNews.date)}
          </p>
          <p style={{ lineHeight: 1.6 }}>{selectedNews.body}</p>
        </Modal>
      )}

      {/* ==================== 1. MATCHDAY BROADCAST HERO ==================== */}
      <section className={`v4-match-hero ${hero.isMatchToday ? "is-live-day" : ""}`} aria-label="Next matchday broadcast banner">
        <div className="v4-hero-top">
          <div className="v4-hero-meta">
            <span>{hero.competition}</span>
            <span className="v4-dot" aria-hidden="true">·</span>
            <span>{hero.roundLabel}</span>
            <span className="v4-dot" aria-hidden="true">·</span>
            <span>{hero.venue}</span>
            <span className="v4-dot" aria-hidden="true">·</span>
            <span>{niceDate(hero.dateIso, false)}</span>
          </div>
          <span className={`v4-hero-ribbon ${hero.isMatchToday ? "is-live" : ""}`}>
            <span>{hero.badgeText}</span>
          </span>
        </div>

        <div className="v4-hero-matchup">
          {(() => {
            const homeClubId = hero.fixture ? hero.fixture.home_id : header.club_id;
            const awayClubId = hero.fixture ? hero.fixture.away_id : null;
            const homeContent = (
              <>
                <div className="v4-hero-crest">
                  {hero.fixture ? (
                    <Crest
                      club={hero.fixture.home_id}
                      seed={hero.fixture.home_kit.crest}
                      primary={hero.fixture.home_kit.primary}
                      secondary={hero.fixture.home_kit.secondary}
                      code={hero.fixture.home_kit.code}
                      size={50}
                    />
                  ) : (
                    <Crest
                      club={header.club_id}
                      seed={header.kit.crest}
                      primary={header.kit.primary}
                      secondary={header.kit.secondary}
                      code={header.kit.code}
                      size={50}
                    />
                  )}
                </div>
                <div className="v4-hero-team-text">
                  <h2>{hero.homeName}</h2>
                  <div className="v4-hero-subrow">
                    <span>{hero.homeSub}</span>
                    {hero.homeForm.length > 0 && (
                      <span className="v4-form-dots" aria-label="Home form">
                        {hero.homeForm.map((ch, idx) => (
                          <i key={idx} className={`v4-fdot f-${ch.toLowerCase()}`}>{ch}</i>
                        ))}
                      </span>
                    )}
                  </div>
                </div>
              </>
            );
            const awayContent = (
              <>
                <div className="v4-hero-team-text">
                  <h2>{hero.awayName}</h2>
                  <div className="v4-hero-subrow is-right">
                    {hero.awayForm.length > 0 && (
                      <span className="v4-form-dots" aria-label="Away form">
                        {hero.awayForm.map((ch, idx) => (
                          <i key={idx} className={`v4-fdot f-${ch.toLowerCase()}`}>{ch}</i>
                        ))}
                      </span>
                    )}
                    <span>{hero.awaySub}</span>
                  </div>
                </div>
                <div className="v4-hero-crest">
                  {hero.fixture ? (
                    <Crest
                      club={hero.fixture.away_id}
                      seed={hero.fixture.away_kit.crest}
                      primary={hero.fixture.away_kit.primary}
                      secondary={hero.fixture.away_kit.secondary}
                      code={hero.fixture.away_kit.code}
                      size={50}
                    />
                  ) : (
                    <span className="v4-crest-placeholder">TBD</span>
                  )}
                </div>
              </>
            );
            return (
              <>
                {nav && homeClubId ? (
                  <button
                    type="button"
                    className="v4-hero-team v4-hero-team-btn"
                    onClick={() => nav.openClub(homeClubId)}
                    aria-label={`Open ${hero.homeName} club profile`}
                    data-tip={`View ${hero.homeName} club profile`}
                  >
                    {homeContent}
                  </button>
                ) : (
                  <div className="v4-hero-team">{homeContent}</div>
                )}

                {hero.fixture ? (
                  <MatchLink
                    fixture={hero.fixture.id}
                    played={false}
                    className="v4-hero-vs-btn"
                    ariaLabel={`Open match preview: ${hero.homeName} vs ${hero.awayName}, kick-off ${hero.kickoff}`}
                  >
                    <div className="v4-hero-vs-3d">
                      <div className="v4-hero-vs-inner">
                        <strong>VS</strong>
                        <span>KICK-OFF {hero.kickoff}</span>
                      </div>
                    </div>
                  </MatchLink>
                ) : (
                  <div className="v4-hero-vs-3d" aria-label={`Kick-off ${hero.kickoff}`}>
                    <div className="v4-hero-vs-inner">
                      <strong>VS</strong>
                      <span>KICK-OFF {hero.kickoff}</span>
                    </div>
                  </div>
                )}

                {nav && awayClubId ? (
                  <button
                    type="button"
                    className="v4-hero-team is-away v4-hero-team-btn"
                    onClick={() => nav.openClub(awayClubId)}
                    aria-label={`Open ${hero.awayName} club profile`}
                    data-tip={`View ${hero.awayName} club profile`}
                  >
                    {awayContent}
                  </button>
                ) : (
                  <div className="v4-hero-team is-away">{awayContent}</div>
                )}
              </>
            );
          })()}
        </div>

        <div className="v4-hero-footer">
          <p className="v4-hero-brief">
            {oppReport
              ? `${oppReport.name} usually line up ${oppReport.formation}${oppReport.style ? ` (${oppReport.style})` : ""}. ${oppReport.advice[0] ?? `${oppReport.mentality} approach.`}`
              : hero.fixture
                ? `${hero.fixture.venue} ready for ${hero.roundLabel}. ${header.press_due ? "Pre-match press conference waiting." : "Squad preparations on schedule."}`
                : "Review inbox decisions, squad readiness, and transfer targets before the next fixture."}
          </p>
          <div className="v4-hero-actions">
            {careerCtx && (
              <button
                type="button"
                className={`v4-cta-gloss${careerCtx.busy ? " is-busy" : ""}`}
                disabled={careerCtx.busy || header.sacked}
                onClick={careerCtx.onContinue}
              >
                {careerCtx.busy && <span className="v3-continue-spinner" aria-hidden="true" />}
                <span>
                  {careerCtx.busy
                    ? (careerCtx.busyLabel ?? "Advancing…")
                    : hero.isMatchToday
                      ? "Go to Matchday"
                      : "Continue"}
                </span>
              </button>
            )}
            <button
              type="button"
              className="secondary v4-sec-gloss"
              onClick={() => onTab("tactics")}
            >
              Adjust Tactics{training?.formation ? ` (${training.formation})` : ""}
            </button>
            {header.press_due && (
              <button
                type="button"
                className="secondary v4-sec-gloss"
                onClick={() => setPressOpen(true)}
              >
                Press Conference
              </button>
            )}
          </div>
        </div>
      </section>

      {/* ==================== 2. 4-CARD KPI TELEMETRY STRIP ==================== */}
      <section className="v4-kpi-grid" aria-label="Club telemetry KPIs">
        {kpis.map((kpi) => (
          <button
            key={kpi.id}
            type="button"
            className={`v4-kpi-card tone-${kpi.tone}`}
            onClick={() => onTab(kpi.targetTab)}
          >
            <span className="v4-kpi-label">{kpi.label}</span>
            <strong className="v4-kpi-val">{kpi.value}</strong>
            <span className="v4-kpi-sub">{kpi.sub}</span>
          </button>
        ))}
      </section>

      {/* ==================== 3. 2-COLUMN SPLIT: INBOX + LEAGUE TABLE ==================== */}
      <div className="v4-portal-split">
        <section className="v4-glass-panel v4-inbox-panel" aria-label="Manager inbox">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Manager Inbox</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="Inbox filter">
                <button
                  type="button"
                  className={msgFilter === "all" ? "active" : ""}
                  onClick={() => setMsgFilter("all")}
                >
                  All
                </button>
                <button
                  type="button"
                  className={msgFilter === "unread" ? "active" : ""}
                  onClick={() => setMsgFilter("unread")}
                >
                  Unread {unreadCount > 0 ? `(${unreadCount})` : ""}
                </button>
                <button
                  type="button"
                  className={msgFilter === "decisions" ? "active" : ""}
                  onClick={() => setMsgFilter("decisions")}
                >
                  Decisions {decisionsCount > 0 ? `(${decisionsCount})` : ""}
                </button>
                <button
                  type="button"
                  className={msgFilter === "upcoming" ? "active" : ""}
                  onClick={() => setMsgFilter("upcoming")}
                >
                  Upcoming {upcomingCount > 0 ? `(${upcomingCount})` : ""}
                </button>
              </div>
            </div>
            <button type="button" className="link small" onClick={() => onTab("inbox")}>
              Full Inbox →
            </button>
          </header>

          {visibleMessages.length === 0 ? (
            <p className="muted small" style={{ padding: "12px 0" }}>
              No messages in this filter.
            </p>
          ) : (
            <div className="v4-inbox-split">
              <div className="v4-inbox-list" role="listbox" aria-label="Recent messages">
                {visibleMessages.map((m) => {
                  const isActive = activeMsg?.key === m.key;
                  const badge = inboxStatusBadge(m);
                  const badgeClass =
                    badge?.tone === "action"
                      ? "v4-needs-reply"
                      : badge?.tone === "soon"
                        ? "v4-badge-soon"
                        : "v4-badge-scheduled";
                  return (
                    <button
                      key={m.key}
                      type="button"
                      role="option"
                      aria-selected={isActive}
                      className={`v4-inbox-item ${isActive ? "is-active" : ""} ${!m.read ? "is-unread" : ""}`}
                      onClick={() => handleSelectMsg(m)}
                    >
                      <div className="v4-inbox-item-top">
                        <strong>{m.from}</strong>
                        <span>{formatInboxWhen(m, niceDate, false)}</span>
                      </div>
                      <div className="v4-inbox-item-subj">{m.subject}</div>
                      <div className="v4-inbox-item-meta">
                        <span>{CAT_LABELS[m.category] ?? "Brief"}</span>
                        {badge && <span className={badgeClass}>{badge.label}</span>}
                      </div>
                    </button>
                  );
                })}
              </div>

              {activeMsg && (
                <article className="v4-inbox-reader">
                  <EmailCardView
                    item={activeMsg}
                    compact
                    canOpenScreen={Boolean(activeMsg.screen)}
                    onOpenScreen={(screen) => onTab(screen as Tab)}
                    onInlineAction={handlePortalInlineAction}
                    busyActionId={busyInlineId}
                    actionFeedback={inlineFeedback}
                    extraFooterActions={
                      <button
                        type="button"
                        className="secondary small"
                        onClick={() => {
                          const openItem = onOpenInboxItem ?? careerCtx?.onOpenInboxItem;
                          if (openItem && activeMsg) {
                            openItem(activeMsg.key);
                          } else {
                            onTab("inbox");
                          }
                        }}
                      >
                        Open in Inbox
                      </button>
                    }
                  />
                </article>
              )}
            </div>
          )}
        </section>

        <section className="v4-glass-panel v4-table-panel" aria-label="League standings">
          <header className="v4-panel-head">
            <h3>{table?.name ?? header.competition}</h3>
            <button type="button" className="link small" onClick={() => onTab("tables")}>
              Full Table →
            </button>
          </header>

          {tableSlice.length === 0 ? (
            <p className="muted small">Standings will appear once fixtures begin.</p>
          ) : (
            <div className="v4-table-wrap">
              <table className="v4-standings-table">
                <thead>
                  <tr>
                    <th>#</th>
                    <th>Club</th>
                    <th className="num">P</th>
                    <th className="num">GD</th>
                    <th className="num">PTS</th>
                    <th>Form</th>
                  </tr>
                </thead>
                <tbody>
                  {tableSlice.map((row) => {
                    const isMine = row.club_id === header.club_id;
                    const formChars = (row.form ?? "")
                      .toUpperCase()
                      .replace(/[^WDL]/g, "")
                      .slice(-5)
                      .split("");
                    return (
                      <tr key={row.club_id} className={isMine ? "is-ours" : ""}>
                        <td className="v4-pos-cell">{row.position}</td>
                        <td className="v4-club-cell">
                          <ClubLink id={row.club_id} name={row.club} />
                        </td>
                        <td className="num">{row.played}</td>
                        <td className="num">
                          {row.goal_difference > 0 ? `+${row.goal_difference}` : row.goal_difference}
                        </td>
                        <td className="num v4-pts-cell">{row.points}</td>
                        <td>
                          <span className="v4-form-dots">
                            {formChars.map((ch, idx) => (
                              <i key={idx} className={`v4-fdot f-${ch.toLowerCase()}`}>{ch}</i>
                            ))}
                          </span>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>
      </div>

      {/* ==================== 4. COMPACT LOWER BROADCAST STRIP ==================== */}
      <div className="v4-lower-grid">
        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Headlines</h3>
            <button type="button" className="link small" onClick={() => onTab("news")}>
              Newsroom →
            </button>
          </header>
          {newsItems.length === 0 ? (
            <p className="muted small">No breaking headlines yet.</p>
          ) : (
            <div className="v4-mini-list">
              {newsItems.map((n) => (
                <button
                  key={n.id}
                  type="button"
                  className="v4-mini-row"
                  onClick={() => setSelectedNews(n)}
                >
                  <span className="v4-mini-kicker">{n.source}</span>
                  <strong>{n.headline}</strong>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Fixture Run</h3>
            <button type="button" className="link small" onClick={() => onTab("fixtures")}>
              Schedule →
            </button>
          </header>
          {fixtureStrip.length === 0 ? (
            <p className="muted small">No fixtures scheduled.</p>
          ) : (
            <div className="v4-fixture-list">
              {fixtureStrip.map((f) => {
                const isHome = f.home_id === header.club_id;
                const opp = isHome ? f.away : f.home;
                const out = outcomeOf(f, header.club_id);
                return (
                  <div key={f.id} className="v4-fix-row">
                    <span className="v4-fix-date">{niceDate(f.date, false)}</span>
                    <span className="v4-fix-venue">{isHome ? "H" : "A"}</span>
                    <span className="v4-fix-opp">{opp}</span>
                    <span className={`v4-fix-score ${out ? `out-${out.toLowerCase()}` : ""}`}>
                      {f.home_goals !== null && f.away_goals !== null ? (
                        <MatchLink fixture={f.id}>{scoreText(f)}</MatchLink>
                      ) : (
                        f.kickoff_set ? f.kickoff : "TBD"
                      )}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Club Shortcuts</h3>
            <button type="button" className="link small" onClick={() => onTab("competitions")}>
              All Cups →
            </button>
          </header>
          <div className="v4-shortcut-grid">
            <button type="button" className="v4-shortcut-btn" onClick={() => onTab("squad")}>
              <span>Squad Hub</span>
              <small>Selection &amp; fitness</small>
            </button>
            <button type="button" className="v4-shortcut-btn" onClick={() => onTab("transfers")}>
              <span>Transfer Room</span>
              <small>{header.bids_waiting > 0 ? `${header.bids_waiting} bids active` : header.window_open ? "Window open" : "Scouting"}</small>
            </button>
            <button type="button" className="v4-shortcut-btn" onClick={() => onTab("competitions")}>
              <span>Competitions</span>
              <small>Cups &amp; standings</small>
            </button>
            <button type="button" className="v4-shortcut-btn" onClick={() => onTab("training")}>
              <span>Training Ground</span>
              <small>{training ? `${training.plan_name}` : "Weekly load"}</small>
            </button>
          </div>
        </section>
      </div>
    </div>
  );
}
