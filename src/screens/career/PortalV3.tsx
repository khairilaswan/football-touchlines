import { useEffect, useMemo, useState } from "react";
import { api, money, niceDate, ordinal, scoreText } from "../../api";
import { inboxApi } from "../../inbox/api";
import type { InboxCategory, InboxItem, InboxView } from "../../inbox/types";
import type { NewsFeed, NewsView } from "../../officeTypes";
import type {
  CareerHeader,
  FinanceView,
  FixtureRow,
  LeagueStats,
  OppositionReport,
  PortalBootstrap,
  TableView,
  TalkKind,
  TrainingView,
} from "../../types";
import Crest from "../../components/Crest";
import { ClubLink, PlayerLink } from "../../ui/GameNav";
import { MatchLink } from "../../ui/MatchLink";
import Modal from "../../ui/Modal";
import { daysBetween, whenWord } from "./NextMatch";
import type { Tab } from "./CareerScreen";
import ChatDialog from "./ChatDialog";

type MsgFilter = "all" | "unread" | "tasks" | "flagged";

const CAT_BADGE: Record<InboxCategory, { label: string; tone: string }> = {
  board: { label: "Board", tone: "violet" },
  staff: { label: "Staff Advice", tone: "teal" },
  squad: { label: "Squad", tone: "blue" },
  transfers: { label: "Transfers", tone: "magenta" },
  scouting: { label: "Scouting", tone: "emerald" },
  money: { label: "Finance", tone: "amber" },
  media: { label: "Media", tone: "rose" },
  matches: { label: "Match", tone: "indigo" },
  diary: { label: "Schedule", tone: "slate" },
  other: { label: "General", tone: "slate" },
};

const DAY_SHORT = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function shortDateNum(iso: string): string {
  const parts = iso.split("-");
  if (parts.length !== 3) return iso;
  return `${parts[2]}/${parts[1]}`;
}

function outcomeOf(f: FixtureRow, clubId: number): "W" | "D" | "L" | null {
  if (f.home_goals === null || f.away_goals === null) return null;
  const mine = f.home_id === clubId ? f.home_goals : f.away_goals;
  const theirs = f.home_id === clubId ? f.away_goals : f.home_goals;
  if (mine > theirs) return "W";
  if (mine < theirs) return "L";
  return "D";
}

function initials(name: string): string {
  const parts = name.trim().split(/\s+/);
  if (parts.length >= 2) return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  return name.slice(0, 2).toUpperCase();
}

function sessionTone(session: string): string {
  const s = session.toLowerCase();
  if (s.includes("rest") || s.includes("recovery")) return "rest";
  if (s.includes("attack") || s.includes("finish") || s.includes("chance")) return "att";
  if (s.includes("defend") || s.includes("press") || s.includes("shape")) return "def";
  if (s.includes("tactic") || s.includes("match") || s.includes("set")) return "tac";
  if (s.includes("physical") || s.includes("fit") || s.includes("endurance")) return "phy";
  return "gen";
}

/** Octagonal SVG radar chart for the Data Hub telemetry card. */
function DataHubRadar({ values }: { values: number[] }) {
  const cx = 44;
  const cy = 44;
  const maxR = 34;
  const n = values.length;
  const pt = (i: number, frac: number) => {
    const angle = -Math.PI / 2 + (i * 2 * Math.PI) / n;
    return `${(cx + Math.cos(angle) * maxR * frac).toFixed(1)},${(cy + Math.sin(angle) * maxR * frac).toFixed(1)}`;
  };
  const ring = (frac: number) => Array.from({ length: n }, (_, i) => pt(i, frac)).join(" ");
  const poly = values.map((v, i) => pt(i, Math.max(0.18, Math.min(1, v)))).join(" ");

  return (
    <svg viewBox="0 0 88 88" className="v3-radar-svg" aria-hidden="true">
      {[1, 0.66, 0.33].map((f) => (
        <polygon key={f} points={ring(f)} className="v3-radar-grid" />
      ))}
      {Array.from({ length: n }, (_, i) => {
        const [x, y] = pt(i, 1).split(",");
        return <line key={i} x1={cx} y1={cy} x2={x} y2={y} className="v3-radar-axis" />;
      })}
      <polygon points={poly} className="v3-radar-fill" />
    </svg>
  );
}

/**
 * Theme V3 Modern Portal Dashboard:
 *   4-column obsidian modular bento matching the reference portal architecture:
 *   Col 1: Messages stream (filter pills + date grouping + inline reader)
 *   Col 2: News (featured card + secondary rows) & Fixture Schedule
 *   Col 3: League Table (with vertical zone bars) & Player Stats leaders
 *   Col 4: Next Opposition Report, Data Hub radar, Transfer & Wage Budgets, 7-day Training strip
 */
export default function PortalV3({
  header,
  refresh,
  bootstrapPortal,
  onTab,
  onChange,
}: {
  header: CareerHeader;
  refresh: number;
  bootstrapPortal?: PortalBootstrap | null;
  onTab: (t: Tab) => void;
  onChange: () => void;
  onResume: (c: { id: number; kind: TalkKind }) => void;
}) {
  const [inboxView, setInboxView] = useState<InboxView | null>(() => bootstrapPortal?.inbox_view ?? null);
  const [newsFeed, setNewsFeed] = useState<NewsFeed | null>(() => bootstrapPortal?.news_feed ?? null);
  const [fixtures, setFixtures] = useState<FixtureRow[]>(() => bootstrapPortal?.fixtures ?? []);
  const [table, setTable] = useState<TableView | null>(() => bootstrapPortal?.table ?? null);
  const [stats, setStats] = useState<LeagueStats | null>(null);
  const [finances, setFinances] = useState<FinanceView | null>(() => bootstrapPortal?.finances ?? null);
  const [training, setTraining] = useState<TrainingView | null>(() => bootstrapPortal?.training ?? null);
  const [oppReport, setOppReport] = useState<OppositionReport | null>(() => bootstrapPortal?.opp_report ?? null);

  const [msgFilter, setMsgFilter] = useState<MsgFilter>("all");
  const [selectedMsg, setSelectedMsg] = useState<InboxItem | null>(null);
  const [selectedNews, setSelectedNews] = useState<NewsView | null>(null);
  const [pressOpen, setPressOpen] = useState(false);

  const next = header.next_fixture;
  const oppId = next ? (next.home_id === header.club_id ? next.away_id : next.home_id) : null;

  useEffect(() => {
    let live = true;
    const useBoot = refresh === 0 && !!bootstrapPortal;
    if (useBoot) {
      setInboxView(bootstrapPortal.inbox_view);
      setNewsFeed(bootstrapPortal.news_feed);
      setFixtures(bootstrapPortal.fixtures);
      setTable(bootstrapPortal.table);
      setFinances(bootstrapPortal.finances);
      setTraining(bootstrapPortal.training);
      setOppReport(bootstrapPortal.opp_report);
    } else {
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
    }
    api.leagueStats(header.competition_id).then((v) => live && setStats(v)).catch(() => live && setStats(null));
    return () => {
      live = false;
    };
  }, [bootstrapPortal, refresh, header.competition_id, oppId]);

  // Filtered messages grouped by date.
  const filteredMessages = useMemo(() => {
    const all = (inboxView?.items ?? []).filter((m) => !m.archived);
    const list = all.filter((m) => {
      if (msgFilter === "unread") return !m.read;
      if (msgFilter === "tasks") return m.kind === "decision" || m.kind === "deadline" || m.urgent;
      if (msgFilter === "flagged") return m.flagged;
      return true;
    });
    const groups: { date: string; items: InboxItem[] }[] = [];
    for (const item of list.slice(0, 24)) {
      const last = groups[groups.length - 1];
      if (last && last.date === item.date) last.items.push(item);
      else groups.push({ date: item.date, items: [item] });
    }
    return groups;
  }, [inboxView, msgFilter]);

  const tasksCount = (inboxView?.decisions ?? 0) + (inboxView?.deadlines ?? 0);
  const unreadCount = inboxView?.unread ?? header.unread;

  // Fixture schedule slice: up to 5 recent played + next 4 upcoming.
  const scheduleRows = useMemo(() => {
    const played = fixtures.filter((f) => f.home_goals !== null).slice(-5);
    const upcoming = fixtures.filter((f) => f.home_goals === null).slice(0, 4);
    return [...played, ...upcoming];
  }, [fixtures]);

  // News hero + secondary items.
  const newsItems = useMemo(() => {
    const items = newsFeed?.items ?? [];
    const sorted = [...items].sort((a, b) => (b.ours ? 1 : 0) - (a.ours ? 1 : 0) || b.importance - a.importance);
    return sorted.slice(0, 4);
  }, [newsFeed]);
  const heroNews = newsItems[0] ?? null;
  const subNews = newsItems.slice(1, 4);

  // League leaders from LeagueStats.
  const leaders = useMemo(() => {
    const players = stats?.players ?? [];
    if (players.length === 0) return [];
    const byRating = [...players].filter((p) => p.average_rating !== null && p.apps > 0).sort((a, b) => (b.average_rating ?? 0) - (a.average_rating ?? 0))[0];
    const byGoals = [...players].filter((p) => p.goals > 0).sort((a, b) => b.goals - a.goals)[0];
    const byAssists = [...players].filter((p) => p.assists > 0).sort((a, b) => b.assists - a.assists)[0];
    const byCS = [...players].filter((p) => p.clean_sheets > 0).sort((a, b) => b.clean_sheets - a.clean_sheets)[0];
    const rows: { title: string; player: typeof players[number]; value: string }[] = [];
    if (byRating) rows.push({ title: "Highest Average Rating", player: byRating, value: (byRating.average_rating ?? 0).toFixed(2) });
    if (byGoals) rows.push({ title: "Most Goals", player: byGoals, value: String(byGoals.goals) });
    if (byAssists) rows.push({ title: "Most Assists", player: byAssists, value: String(byAssists.assists) });
    if (byCS) rows.push({ title: "Most Clean Sheets", player: byCS, value: String(byCS.clean_sheets) });
    return rows;
  }, [stats]);

  // Opponent table row & form.
  const oppTableRow = useMemo(
    () => (oppId && table ? table.rows.find((r) => r.club_id === oppId) ?? null : null),
    [oppId, table],
  );
  const myTableRow = useMemo(
    () => (table ? table.rows.find((r) => r.club_id === header.club_id) ?? null : null),
    [table, header.club_id],
  );

  // Data Hub radar values computed from real league & board metrics.
  const radar = useMemo(() => {
    const conf = Math.max(0.15, Math.min(1, header.board_confidence / 100));
    const played = Math.max(1, myTableRow?.played ?? header.played);
    const totalTeams = Math.max(2, table?.rows.length ?? 20);
    const posScore = myTableRow ? 1 - (myTableRow.position - 1) / (totalTeams - 1) : 0.55;
    const attack = myTableRow ? Math.min(1, myTableRow.goals_for / (played * 2.4)) : 0.55;
    const defence = myTableRow ? Math.max(0.15, 1 - myTableRow.goals_against / (played * 2.4)) : 0.6;
    const ppg = myTableRow ? Math.min(1, myTableRow.points / (played * 2.6)) : 0.55;
    const formStr = myTableRow?.form ?? "";
    const formScore =
      formStr.length > 0
        ? formStr.split("").reduce((acc, ch) => acc + (ch === "W" ? 1 : ch === "D" ? 0.45 : 0.1), 0) / formStr.length
        : 0.55;
    const cohesion = training ? Math.min(1, training.cohesion / 100) : 0.6;
    const avg = (conf + posScore + attack + defence + ppg + formScore + cohesion) / 7;
    const status =
      avg >= 0.68
        ? { label: "Performing above expectations", tone: "good", note: "Key statistical indicators are trending ahead of division benchmarks." }
        : avg >= 0.46
          ? { label: "Steady statistical output", tone: "mid", note: "Metrics are broadly in line with expected league standing." }
          : { label: "Below performance target", tone: "warn", note: "Open Data Hub to inspect tactical and chance-creation gaps." };
    return { values: [attack, defence, ppg, formScore, conf, posScore, cohesion], status };
  }, [header.board_confidence, header.played, myTableRow, table, training]);

  // Budget bar percentages.
  const transferSpentRatio = useMemo(() => {
    if (!finances) return 0;
    const avail = Math.max(0, finances.transfer_budget);
    const bal = Math.max(avail, Math.abs(finances.balance), 1);
    return Math.min(100, Math.max(8, Math.round((avail / bal) * 100)));
  }, [finances]);

  const wageUsedRatio = useMemo(() => {
    if (!finances || finances.wage_budget_weekly <= 0) return 0;
    const spend = finances.player_wages_weekly + finances.staff_wages_weekly;
    return Math.min(100, Math.round((spend / finances.wage_budget_weekly) * 100));
  }, [finances]);

  const openMessage = (item: InboxItem) => {
    setSelectedMsg(item);
    if (!item.read && item.message_id !== null) {
      inboxApi.change({ kind: "read", id: item.message_id, read: true }).then((v) => {
        setInboxView(v);
        onChange();
      }).catch(() => {});
    }
  };

  const oppName = next ? (next.home_id === header.club_id ? next.away : next.home) : null;
  const oppKit = next ? (next.home_id === header.club_id ? next.away_kit : next.home_kit) : null;
  const nextVenueLetter = next ? (next.home_id === header.club_id ? "H" : next.neutral ? "N" : "A") : "";
  const nextDays = next ? daysBetween(header.date, next.date) : null;

  return (
    <div className="v3-portal">
      {pressOpen && (
        <ChatDialog
          kind={{ kind: "press", fixture: null }}
          onClose={(changed) => {
            setPressOpen(false);
            if (changed) onChange();
          }}
        />
      )}

      {selectedMsg && (
        <Modal
          title={selectedMsg.subject}
          onClose={() => setSelectedMsg(null)}
          size="wide"
          footer={
            <div className="row tight">
              {selectedMsg.screen && (
                <button
                  type="button"
                  onClick={() => {
                    const target = selectedMsg.screen as Tab;
                    setSelectedMsg(null);
                    onTab(target);
                  }}
                >
                  {selectedMsg.action || "Open screen"} →
                </button>
              )}
              <button
                type="button"
                className="secondary"
                onClick={() => {
                  setSelectedMsg(null);
                  onTab("inbox");
                }}
              >
                Open full Inbox
              </button>
            </div>
          }
        >
          <div className="v3-msg-modal-meta">
            <strong>{selectedMsg.from}</strong>
            <span className="muted small">· {niceDate(selectedMsg.date)}</span>
            <span className={`v3-cat-pill tone-${CAT_BADGE[selectedMsg.category]?.tone ?? "slate"}`}>
              {CAT_BADGE[selectedMsg.category]?.label ?? selectedMsg.category}
            </span>
          </div>
          <div className="v3-msg-modal-body">{selectedMsg.body}</div>
        </Modal>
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
              Open News Desk →
            </button>
          }
        >
          <div className="v3-msg-modal-meta">
            <strong>{selectedNews.source}</strong>
            <span className="muted small">· {niceDate(selectedNews.date)}</span>
          </div>
          <div className="v3-msg-modal-body">{selectedNews.body}</div>
        </Modal>
      )}

      {/* ==================== COLUMN 1: MESSAGES ==================== */}
      <section className="v3-tile v3-col-messages">
        <header className="v3-tile-head">
          <button type="button" className="v3-tile-title-plain" onClick={() => onTab("inbox")}>
            MESSAGES
          </button>
          <button type="button" className="v3-tile-link" onClick={() => onTab("inbox")}>
            Open all →
          </button>
        </header>

        <div className="v3-msg-filters" role="tablist" aria-label="Filter messages">
          <button type="button" className={msgFilter === "all" ? "active" : ""} onClick={() => setMsgFilter("all")}>
            All
          </button>
          <button type="button" className={msgFilter === "unread" ? "active" : ""} onClick={() => setMsgFilter("unread")}>
            Unread ({unreadCount})
          </button>
          <button type="button" className={msgFilter === "tasks" ? "active" : ""} onClick={() => setMsgFilter("tasks")}>
            Tasks ({tasksCount})
          </button>
          <button type="button" className={msgFilter === "flagged" ? "active" : ""} onClick={() => setMsgFilter("flagged")}>
            Flagged
          </button>
        </div>

        {header.press_due && (
          <div className="v3-urgent-banner">
            <div>
              <strong>Press conference waiting</strong>
              <small>Media are ready for your pre/post-match briefing.</small>
            </div>
            <button type="button" className="v3-mini-cta" onClick={() => setPressOpen(true)}>
              Attend
            </button>
          </div>
        )}

        <div className="v3-msg-scroll">
          {filteredMessages.length === 0 ? (
            <div className="v3-empty-state">No messages matching this filter.</div>
          ) : (
            filteredMessages.map((group) => (
              <div key={group.date} className="v3-msg-day">
                <div className="v3-msg-day-head">{niceDate(group.date, false)}</div>
                {group.items.map((m) => {
                  const cat = CAT_BADGE[m.category] ?? CAT_BADGE.other;
                  return (
                    <button
                      key={m.key}
                      type="button"
                      className={`v3-msg-row ${!m.read ? "unread" : ""} ${m.urgent ? "urgent" : ""}`}
                      onClick={() => openMessage(m)}
                    >
                      <div className="v3-msg-top">
                        <span className="v3-msg-from">
                          {!m.read && <i className="v3-unread-dot" aria-hidden="true" />}
                          {m.from}
                        </span>
                        <span className={`v3-cat-pill tone-${cat.tone}`}>{cat.label}</span>
                      </div>
                      <div className="v3-msg-bottom">
                        <span className="v3-msg-subj">{m.subject}</span>
                        {m.days_left !== null && (
                          <span className="v3-msg-time">
                            {m.days_left <= 0 ? (m.kind === "decision" ? "Due" : "Today") : m.days_left === 1 ? "Tomorrow" : `${m.days_left}d`}
                          </span>
                        )}
                      </div>
                    </button>
                  );
                })}
              </div>
            ))
          )}
        </div>
      </section>

      {/* ==================== COLUMN 2: NEWS + FIXTURE SCHEDULE ==================== */}
      <div className="v3-col-center-a">
        <section className="v3-tile v3-news-tile">
          <header className="v3-tile-head">
            <button type="button" className="v3-tile-title-accent" onClick={() => onTab("news")}>
              News
            </button>
            <button type="button" className="v3-tile-link" onClick={() => onTab("news")}>
              All news →
            </button>
          </header>

          {heroNews ? (
            <>
              <div
                className="v3-news-hero"
                role="button"
                tabIndex={0}
                onClick={() => setSelectedNews(heroNews)}
                onKeyDown={(e) => e.key === "Enter" && setSelectedNews(heroNews)}
              >
                <div className="v3-news-hero-art">
                  <Crest
                    club={header.club_id}
                    seed={header.kit.crest}
                    primary={header.kit.primary}
                    secondary={header.kit.secondary}
                    code={header.kit.code}
                    size={54}
                  />
                  <span className="v3-news-hero-cat">{heroNews.category}</span>
                </div>
                <div className="v3-news-hero-body">
                  <strong>{heroNews.headline}</strong>
                  <div className="v3-news-meta">
                    <span>{niceDate(heroNews.date, false)} · {heroNews.source}</span>
                    <span className="v3-arrow">→</span>
                  </div>
                </div>
              </div>

              <div className="v3-news-list">
                {subNews.map((n) => (
                  <button key={n.id} type="button" className="v3-news-item" onClick={() => setSelectedNews(n)}>
                    <span className="v3-news-badge">{n.category.slice(0, 3).toUpperCase()}</span>
                    <div className="v3-news-item-text">
                      <strong>{n.headline}</strong>
                      <small>{niceDate(n.date, false)} · {n.source}</small>
                    </div>
                    <span className="v3-arrow">→</span>
                  </button>
                ))}
              </div>
            </>
          ) : (
            <div className="v3-empty-state">No recent headlines yet.</div>
          )}
        </section>

        <section className="v3-tile v3-fixtures-tile">
          <header className="v3-tile-head">
            <button type="button" className="v3-tile-title-accent" onClick={() => onTab("fixtures")}>
              Fixture Schedule
            </button>
            <button type="button" className="v3-tile-link" onClick={() => onTab("calendar")}>
              Calendar →
            </button>
          </header>

          <div className="v3-table-wrap">
            <table className="v3-dense-table v3-sched-table">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Club</th>
                  <th className="center-text">V</th>
                  <th>Result</th>
                  <th>Comp</th>
                </tr>
              </thead>
              <tbody>
                {scheduleRows.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="muted center-text">
                      No fixtures scheduled.
                    </td>
                  </tr>
                ) : (
                  scheduleRows.map((f) => {
                    const isHome = f.home_id === header.club_id;
                    const rivalId = isHome ? f.away_id : f.home_id;
                    const rivalName = isHome ? f.away : f.home;
                    const rivalKit = isHome ? f.away_kit : f.home_kit;
                    const out = outcomeOf(f, header.club_id);
                    const compShort = f.competition.length > 10 ? f.competition.split(/\s+/).map((w) => w[0]).join("").toUpperCase() : f.competition;
                    return (
                      <tr key={f.id} className={f.id === next?.id ? "v3-next-row" : ""}>
                        <td className="v3-mono">{shortDateNum(f.date)}</td>
                        <td className="v3-club-cell">
                          <Crest club={rivalId} seed={rivalKit.crest} primary={rivalKit.primary} secondary={rivalKit.secondary} size={15} />
                          <ClubLink id={rivalId} name={rivalName} />
                        </td>
                        <td className="center-text muted">{isHome ? "H" : f.neutral ? "N" : "A"}</td>
                        <td>
                          {out ? (
                            <MatchLink fixture={f.id} played className="v3-res-cell">
                              <i className={`v3-res-dot res-${out}`} />
                              <span>{scoreText(f)}</span>
                            </MatchLink>
                          ) : (
                            <MatchLink fixture={f.id} played={false} className="muted">
                              —
                            </MatchLink>
                          )}
                        </td>
                        <td className="muted small" title={f.competition}>{compShort}</td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </section>
      </div>

      {/* ==================== COLUMN 3: LEAGUE TABLE + PLAYER STATS ==================== */}
      <div className="v3-col-center-b">
        <section className="v3-tile v3-table-tile">
          <header className="v3-tile-head">
            <button type="button" className="v3-tile-title-accent" onClick={() => onTab("tables")}>
              League Table
            </button>
            <button type="button" className="v3-comp-pill" onClick={() => onTab("competitions")}>
              {header.competition} ▾
            </button>
          </header>

          <div className="v3-table-wrap v3-league-scroll">
            <table className="v3-dense-table v3-league-table">
              <thead>
                <tr>
                  <th className="num">Pos</th>
                  <th>Team</th>
                  <th className="num">Pld</th>
                  <th className="num">W</th>
                  <th className="num">D</th>
                  <th className="num">L</th>
                  <th className="num">Pts</th>
                </tr>
              </thead>
              <tbody>
                {(table?.rows ?? []).map((r) => (
                  <tr
                    key={r.club_id}
                    className={`${r.zone ? `v3-zone-${r.zone}` : ""} ${r.club_id === header.club_id ? "v3-me-row" : ""}`}
                  >
                    <td className="num v3-pos-cell">{r.position}</td>
                    <td className="v3-team-cell">
                      <ClubLink id={r.club_id} name={r.club} />
                    </td>
                    <td className="num">{r.played}</td>
                    <td className="num">{r.won}</td>
                    <td className="num">{r.drawn}</td>
                    <td className="num">{r.lost}</td>
                    <td className="num strong">{r.points}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="v3-zone-legend">
            <span><i className="lz-champions" /> Champions / UCL</span>
            <span><i className="lz-playoff" /> Playoff / Euro</span>
            <span><i className="lz-relegation" /> Rel.</span>
          </div>
        </section>

        <section className="v3-tile v3-stats-tile">
          <header className="v3-tile-head">
            <button type="button" className="v3-tile-title-accent" onClick={() => onTab("stats")}>
              Player Stats
            </button>
            <button type="button" className="v3-tile-link" onClick={() => onTab("stats")}>
              Full leaders →
            </button>
          </header>

          {leaders.length === 0 ? (
            <div className="v3-empty-state">Season statistics populate after matches are played.</div>
          ) : (
            <div className="v3-leaders-list">
              {leaders.map((item) => (
                <div key={item.title} className="v3-leader-row">
                  <div className="v3-leader-left">
                    <span className="v3-leader-cat">{item.title}</span>
                    <div className="v3-leader-person">
                      <span className="v3-avatar-mini">{initials(item.player.name)}</span>
                      <PlayerLink id={item.player.player_id} name={item.player.name} />
                      <span className="muted small">· {item.player.club}</span>
                    </div>
                  </div>
                  <strong className="v3-leader-val">{item.value}</strong>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      {/* ==================== COLUMN 4: TELEMETRY RAIL ==================== */}
      <aside className="v3-col-rail">
        {/* 1. Next Opposition Report */}
        <section
          className="v3-tile v3-rail-card clickable"
          role="button"
          tabIndex={0}
          onClick={() => onTab("tactics")}
          onKeyDown={(e) => e.key === "Enter" && onTab("tactics")}
        >
          <div className="v3-rail-kicker">NEXT OPPOSITION REPORT</div>
          {next && oppName && oppKit ? (
            <>
              <div className="v3-opp-head">
                <Crest club={oppId ?? undefined} seed={oppKit.crest} primary={oppKit.primary} secondary={oppKit.secondary} code={oppKit.code} size={34} />
                <div className="v3-opp-title">
                  <strong>
                    {oppName} ({nextVenueLetter})
                  </strong>
                  <small className="muted">
                    {oppTableRow ? `${ordinal(oppTableRow.position)} in ${header.competition}` : next.competition}
                    {nextDays !== null ? ` · ${whenWord(nextDays)}` : ""}
                  </small>
                </div>
              </div>
              <div className="v3-opp-meta">
                <div>
                  <span className="v3-meta-lbl">Form</span>
                  <div className="v3-form-dots">
                    {(oppReport?.form || oppTableRow?.form || "-----")
                      .slice(-5)
                      .split("")
                      .map((ch, idx) => (
                        <span key={idx} className={`v3-fdot fd-${ch}`}>
                          {ch}
                        </span>
                      ))}
                  </div>
                </div>
                <div>
                  <span className="v3-meta-lbl">Most Used Formation</span>
                  <strong className="v3-opp-form">{oppReport?.formation ?? "4-2-3-1"}</strong>
                </div>
              </div>
            </>
          ) : (
            <p className="muted small" style={{ margin: 0 }}>No upcoming opponent scheduled.</p>
          )}
        </section>

        {/* 2. Data Hub Radar */}
        <section
          className="v3-tile v3-rail-card clickable"
          role="button"
          tabIndex={0}
          onClick={() => onTab("an:dash")}
          onKeyDown={(e) => e.key === "Enter" && onTab("an:dash")}
        >
          <div className="v3-rail-kicker">DATA HUB</div>
          <div className="v3-datahub-body">
            <DataHubRadar values={radar.values} />
            <div className="v3-datahub-copy">
              <span className={`v3-status-pill tone-${radar.status.tone}`}>{radar.status.label}</span>
              <p className="muted small" style={{ margin: 0 }}>
                {radar.status.note}
              </p>
            </div>
          </div>
        </section>

        {/* 3. Transfer Budget */}
        <section
          className="v3-tile v3-rail-card clickable"
          role="button"
          tabIndex={0}
          onClick={() => onTab("club")}
          onKeyDown={(e) => e.key === "Enter" && onTab("club")}
        >
          <div className="v3-rail-kicker">TRANSFER BUDGET</div>
          <div className="v3-budget-label">Available Budget</div>
          <div className="v3-budget-figure">{finances ? money(finances.transfer_budget) : money(header.balance)}</div>
          <div className="v3-budget-sub">
            <span>Club Balance</span>
            <strong>{finances ? money(finances.balance) : money(header.balance)}</strong>
          </div>
          <div className="v3-progress-track">
            <i style={{ width: `${transferSpentRatio}%` }} />
          </div>
        </section>

        {/* 4. Wage Budget */}
        <section
          className="v3-tile v3-rail-card clickable"
          role="button"
          tabIndex={0}
          onClick={() => onTab("club")}
          onKeyDown={(e) => e.key === "Enter" && onTab("club")}
        >
          <div className="v3-rail-kicker">WAGE BUDGET</div>
          <div className="v3-budget-label">Weekly Wage Budget</div>
          <div className="v3-budget-figure">
            {finances ? `${money(finances.wage_budget_weekly)} p/w` : "—"}
          </div>
          <div className="v3-budget-sub">
            <span>Spending Wage</span>
            <strong>
              {finances ? `${money(finances.player_wages_weekly + finances.staff_wages_weekly)} p/w` : "—"}
            </strong>
          </div>
          <div className="v3-progress-track">
            <i style={{ width: `${wageUsedRatio}%` }} />
          </div>
        </section>

        {/* 5. Training 7-Day Strip */}
        <section
          className="v3-tile v3-rail-card clickable"
          role="button"
          tabIndex={0}
          onClick={() => onTab("training")}
          onKeyDown={(e) => e.key === "Enter" && onTab("training")}
        >
          <div className="v3-rail-kicker">TRAINING</div>
          <div className="v3-train-week">
            {DAY_SHORT.map((dayName, idx) => {
              const dayPlan = training?.days?.[idx];
              const isToday = idx === header.weekday;
              const sessions = dayPlan?.sessions ?? [];
              return (
                <div key={dayName} className={`v3-train-day ${isToday ? "today" : ""}`}>
                  <span className="v3-train-dlabel">{dayName}</span>
                  <div className="v3-train-slots">
                    {dayPlan?.match_today ? (
                      <span className="v3-tslot tone-match" title={dayPlan.match_today}>M</span>
                    ) : sessions.length > 0 ? (
                      sessions.slice(0, 3).map((s, si) => (
                        <span key={si} className={`v3-tslot tone-${sessionTone(String(s))}`} title={String(s).replace(/_/g, " ")} />
                      ))
                    ) : (
                      <span className="v3-tslot tone-rest" />
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      </aside>
    </div>
  );
}
