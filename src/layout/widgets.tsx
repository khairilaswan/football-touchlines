import { useEffect, useState } from "react";
import { api, koText, money, niceDate, ordinal, scoreText } from "../api";
import { agendaApi } from "../agenda/api";
import { useMoveGuard } from "../agenda/MoveGuard";
import { KIND_DURATION_MINUTES, evaluateActivityRisk } from "../agenda/matchdayGuard";
import { PLACE_TITLE, SLOT_TITLE, clockOf, type AgendaView } from "../agenda/types";
import { anApi } from "../analytics/api";
import { AnalystBadge, AskBox, PanelCard } from "../analytics/AnalyticsScreen";
import type { Dashboard } from "../analytics/types";
import Crest from "../components/Crest";
import ChatDialog from "../screens/career/ChatDialog";
import LeagueTable from "../screens/career/LeagueTable";
import type { Tab } from "../screens/career/CareerScreen";
import { useOpenChats } from "../talk/openChats";
import type { FixtureRow, Message, TableView } from "../types";
import { ClubLink, CompetitionLink, useGameNav } from "../ui/GameNav";
import Icon from "../ui/icons";
import { MatchLink } from "../ui/MatchLink";
import { CountUp } from "../ui/motion";
import { useCareerModule } from "./context";
import { MODULE_BY_KEY } from "./catalog";
import type { PageModuleConfig } from "./types";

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

function PreviewStub({ mod }: { mod: PageModuleConfig }) {
  const def = MODULE_BY_KEY[mod.moduleKey];
  return (
    <section className="card lp-stub">
      <div className="spread">
        <h3>{mod.title || def?.label || mod.moduleKey}</h3>
        <span className="tag">Preview</span>
      </div>
      <p className="muted small" style={{ margin: "6px 0 0" }}>
        {def?.tip || "Open a career to view live data in this module."}
      </p>
    </section>
  );
}

function GreetingWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [agenda, setAgenda] = useState<AgendaView | null>(null);
  const person = !!ctx?.header.seat.person;

  useEffect(() => {
    if (!ctx || person) {
      setAgenda(null);
      return;
    }
    agendaApi.view().then(setAgenda).catch(() => setAgenda(null));
  }, [ctx?.refresh, person]);

  if (!ctx) return <PreviewStub mod={mod} />;
  const { header, onTab } = ctx;
  const first = header.person_name?.split(/[ ,]/)[0];

  return (
    <header className="page-head spread lp-greeting">
      <div>
        <h1 className="keep">{mod.title || (first && !person ? `Good morning, ${first}` : header.club)}</h1>
        <span className="muted small">
          {niceDate(header.date)} · {header.club}
          {header.position && header.played > 0 ? ` · ${ordinal(header.position)} in ${header.competition}` : ""}
        </span>
      </div>
      {!person && agenda?.active && (
        <button className="secondary small" onClick={() => onTab("schedule")}>
          {PLACE_TITLE[agenda.now.place]} · {agenda.clock} · Open Diary →
        </button>
      )}
    </header>
  );
}

function NextMatchWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  if (!ctx) return <PreviewStub mod={mod} />;
  const { header, onTab } = ctx;
  const next = header.next_fixture;

  return (
    <section className="card home-match-card">
      <div className="spread">
        <h3>{mod.title || "Next match"}</h3>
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
  );
}

function ActionsWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [press, setPress] = useState(false);
  const [pressConvId, setPressConvId] = useState<number | null>(null);
  const nav = useGameNav();
  const moveGuard = useMoveGuard();
  const [pressBusy, setPressBusy] = useState(false);
  const [agenda, setAgenda] = useState<AgendaView | null>(null);
  const person = !!ctx?.header.seat.person;

  useEffect(() => {
    if (!ctx || person) {
      setAgenda(null);
      return;
    }
    agendaApi.view().then(setAgenda).catch(() => setAgenda(null));
  }, [ctx?.refresh, person]);

  if (!ctx) return <PreviewStub mod={mod} />;
  const { header, onTab, onChange } = ctx;
  const plannedPress = (agenda?.today ?? []).find((e) => e.status === "planned" && e.kind === "press_conference") ?? null;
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
    <section className={`card home-action-card ${actionCount > 0 ? "has-action" : "all-clear"}`}>
      {moveGuard.dialog}
      {press && (
        <ChatDialog
          kind={{ kind: "press", fixture: null }}
          resumeId={pressConvId ?? undefined}
          onClose={(changed) => {
            setPress(false);
            setPressConvId(null);
            if (changed) void onChange();
          }}
        />
      )}
      <div className="spread">
        <h3>{mod.title || "Needs your attention"}</h3>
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
                        void onChange();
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
                        void onChange();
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
                You have <strong>{header.unread}</strong> unread {header.unread === 1 ? "message" : "messages"} in Inbox, or click <strong>Continue</strong>.
              </>
            ) : (
              <>Click <strong>Continue</strong> whenever you are ready to move on.</>
            )}
          </p>
        )}
      </div>
    </section>
  );
}

function PriorityInboxWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [inbox, setInbox] = useState<Message[]>([]);
  const limit = Math.max(1, Math.min(15, Number(mod.opts?.limit) || 5));

  useEffect(() => {
    if (!ctx) return;
    api.inbox().then(setInbox).catch(() => setInbox([]));
  }, [ctx?.refresh]);

  if (!ctx) return <PreviewStub mod={mod} />;
  const { header, onTab } = ctx;
  const unread = inbox.filter((m) => !m.read);

  return (
    <section className="card">
      <div className="spread">
        <h3>
          {mod.title || "Priority inbox"}{" "}
          {header.unread + header.inbox_decisions > 0 && <span className="tag">{header.unread + header.inbox_decisions}</span>}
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
          {unread.slice(0, limit).map((m) => (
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
  );
}

function TodayDiaryWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [agenda, setAgenda] = useState<AgendaView | null>(null);
  const limit = Math.max(1, Math.min(12, Number(mod.opts?.limit) || 4));
  const person = !!ctx?.header.seat.person;

  useEffect(() => {
    if (!ctx || person) {
      setAgenda(null);
      return;
    }
    agendaApi.view().then(setAgenda).catch(() => setAgenda(null));
  }, [ctx?.refresh, person]);

  if (!ctx) return <PreviewStub mod={mod} />;
  const { onTab } = ctx;
  if (person) {
    return (
      <section className="card">
        <h3>{mod.title || "Today's diary"}</h3>
        <p className="muted small">Diary & daily schedule is available for club management seats.</p>
      </section>
    );
  }
  const todayPlanned = (agenda?.today ?? []).filter((e) => e.status === "planned");

  return (
    <section className="card">
      <div className="spread">
        <h3>{mod.title || "Today's diary"}</h3>
        <button className="link small" onClick={() => onTab("schedule")}>
          Full diary & planner →
        </button>
      </div>
      {agenda?.active ? (
        <>
          <p className="muted small" style={{ margin: "4px 0 8px" }}>
            Currently at <strong>{PLACE_TITLE[agenda.now.place]}</strong> ({agenda.town}, {agenda.clock}) ·{" "}
            {agenda.here.length} {agenda.here.length === 1 ? "person" : "people"} around
          </p>
          {todayPlanned.length === 0 ? (
            <p className="muted small" style={{ margin: 0 }}>
              No scheduled meetings left today.
            </p>
          ) : (
            <ul className="home-agenda-list">
              {todayPlanned.slice(0, limit).map((e) => (
                <li key={e.id}>
                  <span className="where-clock small">{e.minute !== null ? clockOf(e.minute) : e.slot}</span>
                  <strong>{e.title}</strong>
                  <span className="muted small">· {PLACE_TITLE[e.place]}</span>
                </li>
              ))}
              {todayPlanned.length > limit && <li className="muted small">+{todayPlanned.length - limit} more in Diary</li>}
            </ul>
          )}
        </>
      ) : (
        <p className="muted small">No active diary schedule today.</p>
      )}
    </section>
  );
}

function MiniTableWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [table, setTable] = useState<TableView | null>(null);
  const rows = Math.max(3, Math.min(24, Number(mod.opts?.rows) || 6));
  const around = mod.opts?.around !== false;

  useEffect(() => {
    if (!ctx) return;
    api.leagueTable(ctx.header.competition_id).then(setTable).catch(() => setTable(null));
  }, [ctx?.refresh, ctx?.header.competition_id]);

  if (!ctx) return <PreviewStub mod={mod} />;
  const { header, onTab } = ctx;
  let slice = table;
  if (table && table.rows.length > rows) {
    if (around) {
      const idx = table.rows.findIndex((r) => r.club_id === header.club_id);
      const half = Math.floor(rows / 2);
      const start = Math.max(0, Math.min(idx - half, table.rows.length - rows));
      slice = { ...table, rows: table.rows.slice(start, start + rows) };
    } else {
      slice = { ...table, rows: table.rows.slice(0, rows) };
    }
  }

  return (
    <section className="card">
      <div className="spread">
        <h3>
          {mod.title ? mod.title : <CompetitionLink id={header.competition_id} name={header.competition} />}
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
      {slice ? <LeagueTable table={slice} highlight={header.club_id} compact /> : <p className="muted small">Table loading…</p>}
    </section>
  );
}

function ClubPulseWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [fixtures, setFixtures] = useState<FixtureRow[]>([]);

  useEffect(() => {
    if (!ctx) return;
    api.clubFixtures().then(setFixtures).catch(() => setFixtures([]));
  }, [ctx?.refresh]);

  if (!ctx) return <PreviewStub mod={mod} />;
  const { header, onTab } = ctx;
  const conf = Math.round(header.board_confidence);
  const played = fixtures.filter((f) => f.home_goals !== null).slice(-5).reverse();

  return (
    <section className="card home-pulse-card">
      <div className="spread">
        <h3>{mod.title || "Club pulse"}</h3>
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
                    <MatchLink fixture={f.id} className={`form-pill form-${out.toLowerCase()}`}>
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
  );
}

function RecentFormWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [fixtures, setFixtures] = useState<FixtureRow[]>([]);
  const limit = Math.max(3, Math.min(12, Number(mod.opts?.limit) || 5));

  useEffect(() => {
    if (!ctx) return;
    api.clubFixtures().then(setFixtures).catch(() => setFixtures([]));
  }, [ctx?.refresh]);

  if (!ctx) return <PreviewStub mod={mod} />;
  const { header, onTab } = ctx;
  const played = fixtures.filter((f) => f.home_goals !== null).slice(-limit).reverse();

  return (
    <section className="card">
      <div className="spread">
        <h3>{mod.title || "Recent matches & form"}</h3>
        <button className="link small" onClick={() => onTab("fixtures")}>
          All fixtures →
        </button>
      </div>
      {played.length === 0 ? (
        <p className="muted small" style={{ margin: "6px 0 0" }}>
          No matches played yet this season.
        </p>
      ) : (
        <ul className="lp-form-list">
          {played.map((f) => {
            const out = formOutcome(f, header.club_id);
            const isHome = f.home_id === header.club_id;
            const opp = isHome ? f.away : f.home;
            const oppId = isHome ? f.away_id : f.home_id;
            return (
              <li key={f.id}>
                <span className={`form-pill form-${out.toLowerCase()}`}>{out}</span>
                <span className="lp-form-venue muted small">{isHome ? "H" : "A"}</span>
                <ClubLink id={oppId} name={opp} className="lp-form-opp" />
                <MatchLink fixture={f.id} className="lp-form-score">
                  {scoreText(f)}
                </MatchLink>
                <span className="muted small">{niceDate(f.date)}</span>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

function OpenChatsWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const chats = useOpenChats();
  if (!ctx) return <PreviewStub mod={mod} />;
  const { onTab, onResume } = ctx;

  return (
    <section className="card">
      <div className="spread">
        <h3>{mod.title || "Open chats"}</h3>
        <button className="link small" onClick={() => onTab("contacts")}>
          Contacts →
        </button>
      </div>
      {chats.length === 0 ? (
        <p className="muted small" style={{ margin: "6px 0 0" }}>
          No active conversations right now.
        </p>
      ) : (
        <ul className="plain small" style={{ marginTop: 6 }}>
          {chats.slice(0, 6).map((c) => (
            <li key={c.id}>
              <button className="link" onClick={() => onResume({ id: c.id, kind: c.kind })}>
                {c.name}
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function QuickLinksWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const rawLinks = Array.isArray(mod.opts?.links) ? mod.opts.links : [];
  const links = rawLinks
    .filter((l): l is { target: string; label?: string } => !!l && typeof l === "object" && typeof (l as Record<string, unknown>).target === "string")
    .map((l) => ({ target: l.target, label: l.label || l.target }));

  if (!ctx) return <PreviewStub mod={mod} />;

  return (
    <section className="card">
      <h3>{mod.title || "Quick shortcuts"}</h3>
      {links.length === 0 ? (
        <p className="muted small">No shortcuts configured yet.</p>
      ) : (
        <div className="lp-quick-links">
          {links.map((l, idx) => (
            <button key={`${l.target}-${idx}`} className="secondary lp-quick-btn" onClick={() => ctx.onTab(l.target as Tab)}>
              <Icon name={l.target} size={15} />
              <span>{l.label}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

function NotesWidget({ mod }: { mod: PageModuleConfig }) {
  const heading = typeof mod.opts?.heading === "string" ? mod.opts.heading : mod.title || "Notes";
  const body = typeof mod.opts?.body === "string" ? mod.opts.body : "";
  const tone = typeof mod.opts?.tone === "string" ? mod.opts.tone : "default";

  return (
    <section className={`card lp-notes-card tone-${tone}`}>
      <h3>{heading}</h3>
      <div className="lp-notes-body">{body || <span className="muted small">Edit this note in Layout Studio or Live Edit.</span>}</div>
    </section>
  );
}

function AnalyticsWidget({ mod }: { mod: PageModuleConfig }) {
  const ctx = useCareerModule();
  const [dash, setDash] = useState<Dashboard | null>(null);

  useEffect(() => {
    if (!ctx) return;
    anApi.dashboard().then(setDash).catch(() => setDash(null));
  }, [ctx?.refresh]);

  if (!ctx) return <PreviewStub mod={mod} />;

  if (mod.moduleKey === "analytics:ask") {
    return (
      <section className="card lp-an-wrap">
        <div className="spread" style={{ marginBottom: 8 }}>
          <h3>{mod.title || "Ask the Analyst"}</h3>
          {dash && <AnalystBadge a={dash.analyst} />}
        </div>
        <AskBox onPlayer={ctx.onPlayer} onOpen={ctx.onOpenAnalytics} />
      </section>
    );
  }

  if (!dash) {
    return (
      <section className="card">
        <h3>{mod.title || MODULE_BY_KEY[mod.moduleKey]?.label || "Analytics"}</h3>
        <p className="muted small">Loading analytics…</p>
      </section>
    );
  }

  if (mod.moduleKey === "analytics:summary") {
    return (
      <div className="an-grid">
        {dash.summary.map((p) => (
          <PanelCard key={p.key} p={{ ...p, size: "xl" }} onPlayer={ctx.onPlayer} />
        ))}
      </div>
    );
  }

  if (mod.moduleKey === "analytics:pins") {
    return (
      <section className="card">
        <div className="spread">
          <h3>{mod.title || "Pinned analytics panels"}</h3>
          <button className="link small" onClick={() => ctx.onTab("an:dash")}>
            Data Hub →
          </button>
        </div>
        {dash.pins.length === 0 ? (
          <p className="muted small" style={{ marginTop: 6 }}>
            Nothing pinned yet. Pin any chart inside Data Hub to show it here.
          </p>
        ) : (
          <div className="an-grid" style={{ marginTop: 8 }}>
            {dash.pins.map(([pin, p]) => (
              <PanelCard
                key={pin.id}
                p={p}
                onPlayer={ctx.onPlayer}
                extra={
                  <button
                    className="an-icon"
                    data-tip="Open in Data Hub"
                    onClick={() => ctx.onOpenAnalytics(pin.section, pin.tab, (pin.args as Record<string, unknown>) ?? {})}
                  >
                    ↗
                  </button>
                }
              />
            ))}
          </div>
        )}
      </section>
    );
  }

  if (mod.moduleKey === "analytics:alerts") {
    return (
      <section className="card">
        <div className="spread">
          <h3>{mod.title || "Analyst alerts"}</h3>
          <button className="link small" onClick={() => ctx.onTab("an:dash")}>
            Manage alerts →
          </button>
        </div>
        {dash.alerts.length === 0 ? (
          <p className="muted small" style={{ marginTop: 6 }}>
            No post-match alerts configured.
          </p>
        ) : (
          <div className="an-alerts" style={{ marginTop: 8 }}>
            {dash.alerts.map((a) => (
              <div key={a.id} className={`an-alert ${a.on ? "on" : ""}`}>
                <span className="an-alert-dot">{a.on ? "⚠" : "●"}</span>
                <span>
                  <strong>{a.text}</strong>
                  <span className="muted small"> — {a.status}</span>
                </span>
              </div>
            ))}
          </div>
        )}
      </section>
    );
  }

  return <PreviewStub mod={mod} />;
}

/** Renders any compact widget (`widget:*`) or analytics module (`analytics:*`). */
export function WidgetRenderer({ mod }: { mod: PageModuleConfig }) {
  switch (mod.moduleKey) {
    case "widget:greeting":
      return <GreetingWidget mod={mod} />;
    case "widget:next_match":
      return <NextMatchWidget mod={mod} />;
    case "widget:actions":
      return <ActionsWidget mod={mod} />;
    case "widget:inbox_priority":
      return <PriorityInboxWidget mod={mod} />;
    case "widget:diary_today":
      return <TodayDiaryWidget mod={mod} />;
    case "widget:league_mini":
      return <MiniTableWidget mod={mod} />;
    case "widget:club_pulse":
      return <ClubPulseWidget mod={mod} />;
    case "widget:recent_form":
      return <RecentFormWidget mod={mod} />;
    case "widget:open_chats":
      return <OpenChatsWidget mod={mod} />;
    case "widget:quick_links":
      return <QuickLinksWidget mod={mod} />;
    case "widget:notes":
      return <NotesWidget mod={mod} />;
    case "analytics:summary":
    case "analytics:pins":
    case "analytics:alerts":
    case "analytics:ask":
      return <AnalyticsWidget mod={mod} />;
    default:
      return <PreviewStub mod={mod} />;
  }
}
