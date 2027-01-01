import { useEffect, useState } from "react";
import { api, koText, money, niceDate, ordinal, scoreText } from "../../api";
import { agendaApi } from "../../agenda/api";
import { useMoveGuard } from "../../agenda/MoveGuard";
import { KIND_DURATION_MINUTES, evaluateActivityRisk } from "../../agenda/matchdayGuard";
import { PLACE_TITLE, SLOT_TITLE, clockOf, type AgendaView } from "../../agenda/types";
import Crest from "../../components/Crest";
import { useOpenChats } from "../../talk/openChats";
import type { CareerHeader, FixtureRow, Message, PortalBootstrap, TableView, TalkKind } from "../../types";
import { ClubLink, CompetitionLink, useGameNav } from "../../ui/GameNav";
import { MatchLink } from "../../ui/MatchLink";
import { CountUp } from "../../ui/motion";
import { usePrefs } from "../../ui/prefs";
import type { Tab } from "./CareerScreen";
import ChatDialog from "./ChatDialog";
import LeagueTable from "./LeagueTable";
import PortalV2 from "./PortalV2";
import PortalV3 from "./PortalV3";
import PortalV4 from "./PortalV4";

function confidenceWord(c: number) {
  if (c >= 80) return "Delighted";
  if (c >= 60) return "Pleased";
  if (c >= 40) return "Content";
  if (c >= 25) return "Concerned";
  return "Losing patience";
}

function formOutcome(f: FixtureRow, clubId: number): "W" | "D" | "L" {
  const hg = f.home_goals ?? 0;
  const ag = f.away_goals ?? 0;
  const mine = f.home_id === clubId ? hg : ag;
  const theirs = f.home_id === clubId ? ag : hg;
  if (mine > theirs) return "W";
  if (mine < theirs) return "L";
  return "D";
}

type HomePanelProps = {
  header: CareerHeader;
  refresh: number;
  bootstrapPortal?: PortalBootstrap | null;
  onTab: (t: Tab) => void;
  onChange: () => void;
  onResume: (c: { id: number; kind: TalkKind }) => void;
};

export default function HomePanel(props: HomePanelProps) {
  const [prefs] = usePrefs();
  if (prefs.uiVersion === "v4") {
    return prefs.v4Layout === "portal" ? <PortalV4 {...props} /> : <PortalV2 {...props} />;
  }
  if (prefs.uiVersion === "v3") {
    return prefs.v3Layout === "portal" ? <PortalV3 {...props} /> : <PortalV2 {...props} />;
  }
  if (prefs.uiVersion === "v2") {
    return <PortalV2 {...props} />;
  }
  return <HomePanelV1 {...props} />;
}

/**
 * Calm, action-first 3-zone "Today's Desk" Home screen (Theme V1):
 *   Zone 1 (Top Hero): Next Match + Priority Action Needed
 *   Zone 2 (Left Col): Priority Inbox + Compact Today's Diary (+ Open Chats only when active)
 *   Zone 3 (Right Col): League Snapshot + Club Pulse (Board, Recent Form, Balance)
 */
function HomePanelV1({
  header,
  refresh,
  bootstrapPortal,
  onTab,
  onChange,
  onResume,
}: HomePanelProps) {
  const chats = useOpenChats();
  const person = !!header.seat.person;
  const first = header.person_name?.split(/[ ,]/)[0];
  const [press, setPress] = useState(false);
  const [table, setTable] = useState<TableView | null>(() => bootstrapPortal?.table ?? null);
  const [fixtures, setFixtures] = useState<FixtureRow[]>(() => bootstrapPortal?.fixtures ?? []);
  const [inbox, setInbox] = useState<Message[]>([]);
  const [agenda, setAgenda] = useState<AgendaView | null>(null);

  useEffect(() => {
    const useBoot = refresh === 0 && !!bootstrapPortal;
    if (!useBoot) {
      api.leagueTable(header.competition_id).then(setTable).catch(() => setTable(null));
      api.clubFixtures().then(setFixtures).catch(() => setFixtures([]));
    }
    api.inbox().then(setInbox).catch(() => setInbox([]));
    if (!person) {
      agendaApi.view().then(setAgenda).catch(() => setAgenda(null));
    } else {
      setAgenda(null);
    }
  }, [refresh, header.competition_id, person, bootstrapPortal]);

  const played = fixtures.filter((f) => f.home_goals !== null).slice(-5).reverse();
  const next = header.next_fixture;
  const idx = table?.rows.findIndex((r) => r.club_id === header.club_id) ?? -1;
  const start = Math.max(0, Math.min(idx - 2, (table?.rows.length ?? 0) - 5));
  const slice = table ? { ...table, rows: table.rows.slice(start, start + 5) } : null;
  const conf = Math.round(header.board_confidence);
  const unread = inbox.filter((m) => !m.read);
  const todayPlanned = (agenda?.today ?? []).filter((e) => e.status === "planned");
  const plannedPress = todayPlanned.find((e) => e.kind === "press_conference") ?? null;
  const nav = useGameNav();
  const moveGuard = useMoveGuard();
  const [pressConvId, setPressConvId] = useState<number | null>(null);
  const [pressBusy, setPressBusy] = useState(false);
  const actionCount = (header.press_due || plannedPress ? 1 : 0) + header.inbox_decisions + (agenda?.ongoing ? 1 : 0);

  const openPressNow = async () => {
    if (plannedPress) {
      setPressBusy(true);
      try {
        const res = await agendaApi.openMeeting(plannedPress.id);
        setAgenda(res.view);
        setPressConvId(res.conv);
        setPress(true);
        return;
      } catch {
        // Fallback to direct press dialog
      } finally {
        setPressBusy(false);
      }
    }
    setPressConvId(null);
    setPress(true);
  };

  const startPress = () => {
    if (plannedPress && agenda?.active) {
      const dur = KIND_DURATION_MINUTES[plannedPress.kind] ?? 45;
      const risk = evaluateActivityRisk(agenda, `Attending ${plannedPress.title} (${dur} min)`, dur, "Attend anyway", {
        excludeEntryId: plannedPress.id,
      });
      if (risk) {
        moveGuard.guard({
          question: risk.title,
          move: false,
          inPerson: agenda.in_person,
          matchRisk: risk,
          onGoToMatch: nav?.proceedSchedule,
          run: openPressNow,
        });
        return;
      }
    }
    void openPressNow();
  };

  return (
    <div className="home-desk">
      {moveGuard.dialog}
      <header className="page-head spread">
        <div>
          <h1>{first && !person ? `Good morning, ${first}` : header.club}</h1>
          <span className="muted small">
            {niceDate(header.date)} · {header.club}
            {header.position && header.played > 0 ? ` · ${ordinal(header.position)} in ${header.competition}` : ""}
          </span>
        </div>
        {!person && agenda?.active && (
          <button className="secondary small" onClick={() => onTab("schedule")}>
            📍 {PLACE_TITLE[agenda.now.place]} · {agenda.clock} · Open Diary →
          </button>
        )}
      </header>

      {press && (
        <ChatDialog
          kind={{ kind: "press", fixture: null }}
          resumeId={pressConvId ?? undefined}
          onClose={(changed) => {
            setPress(false);
            setPressConvId(null);
            if (changed) onChange();
          }}
        />
      )}

      {/* ---------------- ZONE 1: TOP HERO STRIP ---------------- */}
      <div className="home-hero">
        <section className="card home-match-card">
          <div className="spread">
            <h3>Next match</h3>
            {next && (
              <div className="row tight">
                <button className="link small" onClick={() => onTab("tactics")}>
                  Tactics
                </button>
                <button className="link small" onClick={() => onTab("page:prep")}>
                  Match prep
                </button>
              </div>
            )}
          </div>
          {next ? (
            <>
              <div className="versus">
                <div>
                  <Crest club={next.home_id} seed={next.home_kit.crest} primary={next.home_kit.primary} secondary={next.home_kit.secondary} code={next.home_kit.code} size={38} />
                  <strong>
                    <ClubLink id={next.home_id} name={next.home} />
                  </strong>
                </div>
                <MatchLink fixture={next.id} played={false} className="muted">
                  v
                </MatchLink>
                <div>
                  <Crest club={next.away_id} seed={next.away_kit.crest} primary={next.away_kit.primary} secondary={next.away_kit.secondary} code={next.away_kit.code} size={38} />
                  <strong>
                    <ClubLink id={next.away_id} name={next.away} />
                  </strong>
                </div>
              </div>
              <p className="muted small center-text" style={{ margin: "6px 0 0" }}>
                <CompetitionLink id={next.competition_id} name={next.competition} /> · {next.round_name} · {niceDate(next.date)} · {koText(next)} · {next.venue}
              </p>
            </>
          ) : (
            <p className="muted small">No upcoming fixtures scheduled right now.</p>
          )}
        </section>

        <section className={`card home-action-card ${actionCount > 0 ? "has-action" : "all-clear"}`}>
          <div className="spread">
            <h3>Needs your attention</h3>
            {actionCount === 0 && <span className="tag good">All clear ✓</span>}
          </div>

          <div className="home-action-list">
            {(header.press_due || plannedPress) && (
              <div className="home-action-row">
                <div>
                  <strong>Press conference waiting</strong>
                  <div className="muted small">
                    {plannedPress
                      ? `${SLOT_TITLE[plannedPress.slot]} · ${PLACE_TITLE[plannedPress.place]} — shapes squad & board mood.`
                      : "Reporters want your reaction — shapes squad & board mood."}
                  </div>
                </div>
                <div className="row tight">
                  <button className="small" disabled={pressBusy} onClick={() => void startPress()}>
                    Face press
                  </button>
                  {plannedPress && (
                    <>
                      <button
                        className="link small"
                        disabled={pressBusy}
                        onClick={async () => {
                          setPressBusy(true);
                          try {
                            const r = await agendaApi.handOver(plannedPress.id);
                            setAgenda(r.view);
                            onChange();
                          } finally {
                            setPressBusy(false);
                          }
                        }}
                        data-tip="Send your assistant to run the press conference"
                      >
                        Hand over
                      </button>
                      <button
                        className="link small"
                        disabled={pressBusy}
                        onClick={async () => {
                          setPressBusy(true);
                          try {
                            const r = await agendaApi.cancel(plannedPress.id);
                            setAgenda(r.view);
                            onChange();
                          } finally {
                            setPressBusy(false);
                          }
                        }}
                      >
                        Call off
                      </button>
                    </>
                  )}
                </div>
              </div>
            )}

            {agenda?.ongoing && (
              <div className="home-action-row">
                <div>
                  <strong>Meeting in progress: {agenda.ongoing.title}</strong>
                  <div className="muted small">
                    At {PLACE_TITLE[agenda.ongoing.place]} until {agenda.ongoing.ends}
                  </div>
                </div>
                <button className="small" onClick={() => onTab("schedule")}>
                  Open diary
                </button>
              </div>
            )}

            {header.inbox_decisions > 0 && (
              <div className="home-action-row">
                <div>
                  <strong>
                    {header.inbox_decisions} {header.inbox_decisions === 1 ? "decision" : "decisions"} waiting in Inbox
                  </strong>
                  <div className="muted small">Respond before advancing the day.</div>
                </div>
                <button className="secondary small" onClick={() => onTab("inbox")}>
                  Review
                </button>
              </div>
            )}

            {actionCount === 0 && (
              <p className="muted small" style={{ margin: "2px 0 0" }}>
                Nothing urgent is blocking you.{" "}
                {header.unread > 0 ? (
                  <>
                    You have <strong>{header.unread}</strong> unread {header.unread === 1 ? "message" : "messages"} in Inbox, or click <strong>Continue</strong> to advance.
                  </>
                ) : (
                  <>
                    Click <strong>Continue</strong> whenever you are ready to move on.
                  </>
                )}
              </p>
            )}
          </div>
        </section>
      </div>

      {/* ---------------- ZONE 2 & ZONE 3: CLEAN 2-COLUMN DESK ---------------- */}
      <div className="home-columns">
        {/* ZONE 2: LEFT COLUMN (ACTIONABLE) */}
        <div className="home-col">
          <section className="card">
            <div className="spread">
              <h3>
                Priority inbox{" "}
                {(header.unread + header.inbox_decisions) > 0 && (
                  <span className="tag">{header.unread + header.inbox_decisions}</span>
                )}
              </h3>
              <button className="link small" onClick={() => onTab("inbox")}>
                Open inbox →
              </button>
            </div>
            {unread.length === 0 ? (
              <p className="muted small" style={{ margin: "6px 0 0" }}>
                You're all caught up on messages.
              </p>
            ) : (
              <ul className="home-inbox-list">
                {unread.slice(0, 4).map((m) => (
                  <li key={m.id}>
                    <button className="home-inbox-item" onClick={() => onTab("inbox")}>
                      <span className="home-inbox-subj">{m.subject}</span>
                      <span className="muted small">{m.from}</span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>

          {!person && agenda?.active && (
            <section className="card">
              <div className="spread">
                <h3>Today's diary</h3>
                <button className="link small" onClick={() => onTab("schedule")}>
                  Full diary & planner →
                </button>
              </div>
              <p className="muted small" style={{ margin: "4px 0 8px" }}>
                Currently at <strong>{PLACE_TITLE[agenda.now.place]}</strong> ({agenda.town}, {agenda.clock}) ·{" "}
                {agenda.here.length} {agenda.here.length === 1 ? "person" : "people"} around
              </p>
              {todayPlanned.length === 0 ? (
                <p className="muted small" style={{ margin: 0 }}>
                  No scheduled meetings left today. Use <strong>Continue</strong> to finish the day, or visit another place from the top location bar.
                </p>
              ) : (
                <ul className="home-agenda-list">
                  {todayPlanned.slice(0, 3).map((e) => (
                    <li key={e.id}>
                      <span className="where-clock small">{e.minute !== null ? clockOf(e.minute) : e.slot}</span>
                      <strong>{e.title}</strong>
                      <span className="muted small">· {PLACE_TITLE[e.place]}</span>
                    </li>
                  ))}
                  {todayPlanned.length > 3 && (
                    <li className="muted small">+{todayPlanned.length - 3} more in Diary & Schedule</li>
                  )}
                </ul>
              )}
            </section>
          )}

          {chats.length > 0 && (
            <section className="card">
              <div className="spread">
                <h3>Open chats</h3>
                <button className="link small" onClick={() => onTab("contacts")}>
                  Contacts →
                </button>
              </div>
              <ul className="plain small" style={{ marginTop: 6 }}>
                {chats.slice(0, 4).map((c) => (
                  <li key={c.id}>
                    <button className="link" onClick={() => onResume({ id: c.id, kind: c.kind })}>
                      {c.name}
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </div>

        {/* ZONE 3: RIGHT COLUMN (AT A GLANCE) */}
        <div className="home-col">
          <section className="card">
            <div className="spread">
              <h3>
                <CompetitionLink id={header.competition_id} name={header.competition} />
              </h3>
              <div className="row tight">
                <button className="link small" onClick={() => onTab("tables")}>
                  Full table
                </button>
                <button className="link small" onClick={() => onTab("competitions")}>
                  Competitions →
                </button>
              </div>
            </div>
            {slice ? (
              <LeagueTable table={slice} highlight={header.club_id} compact />
            ) : (
              <p className="muted small">Table loading…</p>
            )}
          </section>

          <section className="card home-pulse-card">
            <div className="spread">
              <h3>Club pulse</h3>
              <button className="link small" onClick={() => onTab("board")}>
                Board & finances →
              </button>
            </div>

            <div className="home-pulse-row">
              <div className="spread small">
                <span className="muted">Board confidence</span>
                <strong>{confidenceWord(conf)}</strong>
              </div>
              <div className="bar">
                <span className="track">
                  <span className={`fill ${conf < 25 ? "low" : conf < 60 ? "mid" : "high"}`} style={{ width: `${conf}%` }} />
                </span>
                <span className="num">
                  <CountUp value={conf} />
                </span>
              </div>
              <span className="muted small">
                Target: {ordinal(header.expected_position)} place
                {header.position && header.played > 0 ? ` · Currently ${ordinal(header.position)}` : ""}
              </span>
            </div>

            <div className="home-pulse-meta">
              <div>
                <div className="muted small">Club balance</div>
                <strong className={header.balance < 0 ? "negative" : ""}>
                  <CountUp value={header.balance} format={money} />
                </strong>
              </div>
              <div>
                <div className="muted small">Recent form</div>
                {played.length === 0 ? (
                  <span className="muted small">No matches yet</span>
                ) : (
                  <div className="home-form-pills">
                    {played.map((f) => {
                      const out = formOutcome(f, header.club_id);
                      const opp = f.home_id === header.club_id ? f.away : f.home;
                      return (
                        <span key={f.id} data-tip={`${f.home} ${scoreText(f)} ${f.away} (vs ${opp})`}>
                          <MatchLink
                            fixture={f.id}
                            className={`form-pill form-${out.toLowerCase()}`}
                          >
                            {out}
                          </MatchLink>
                        </span>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}
