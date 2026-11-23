import { MatchLink } from "../../ui/MatchLink";
import { CountUp } from "../../ui/motion";
import { useEffect, useState } from "react";
import { ClubLink, CompetitionLink } from "../../ui/GameNav";
import { api, niceDate, ordinal, scoreText, koText } from "../../api";
import type { CareerHeader, FixtureRow, Message, TableView } from "../../types";
import Crest from "../../components/Crest";
import type { Tab } from "./CareerScreen";
import LeagueTable from "./LeagueTable";
import ChatDialog from "./ChatDialog";
import SchedulePanel from "../../agenda/SchedulePanel";
import { useOpenChats } from "../../talk/openChats";

function confidenceWord(c: number) {
  if (c >= 80) return "Delighted";
  if (c >= 60) return "Pleased";
  if (c >= 40) return "Content";
  if (c >= 25) return "Concerned";
  return "Losing patience";
}


/**
 * Home: your day (the planner, meetings and who is here) with the next
 * match, the inbox, open chats and the board's mood at a glance.
 */
export default function HomePanel({
  header,
  refresh,
  onTab,
  onChange,
  onPlayer,
  onResume,
}: {
  header: CareerHeader;
  refresh: number;
  onTab: (t: Tab) => void;
  onChange: () => void;
  onPlayer: (id: number) => void;
  onResume: (c: { id: number; kind: import("../../types").TalkKind }) => void;
}) {
  const chats = useOpenChats();
  const person = !!header.seat.person;
  const first = header.person_name?.split(/[ ,]/)[0];
  const [press, setPress] = useState(false);
  const [table, setTable] = useState<TableView | null>(null);
  const [fixtures, setFixtures] = useState<FixtureRow[]>([]);
  const [inbox, setInbox] = useState<Message[]>([]);

  useEffect(() => {
    api.leagueTable(header.competition_id).then(setTable).catch(() => setTable(null));
    api.clubFixtures().then(setFixtures).catch(() => setFixtures([]));
    api.inbox().then(setInbox).catch(() => setInbox([]));
  }, [refresh, header.competition_id]);

  const played = fixtures.filter((f) => f.home_goals !== null).slice(-5).reverse();
  const next = header.next_fixture;
  const idx = table?.rows.findIndex((r) => r.club_id === header.club_id) ?? -1;
  const start = Math.max(0, Math.min(idx - 3, (table?.rows.length ?? 0) - 7));
  const slice = table ? { ...table, rows: table.rows.slice(start, start + 7) } : null;
  const conf = Math.round(header.board_confidence);

  const unread = inbox.filter((m) => !m.read);
  return (
    <>
      <header className="page-head spread">
        <h1>{first && !person ? `Good morning, ${first}` : header.club}</h1>
        <span className="muted small">
          {niceDate(header.date)} · {header.club}
        </span>
      </header>
      {press && (
        <ChatDialog
          kind={{ kind: "press", fixture: null }}
          onClose={(changed) => {
            setPress(false);
            if (changed) onChange();
          }}
        />
      )}
      {header.press_due && (
        <section className="card press-card">
          <h3>The press are waiting</h3>
          <p className="small muted">Reporters want your thoughts on the last match. What you say reaches the dressing room and the board.</p>
          <div className="row tight">
            <button onClick={() => setPress(true)}>Face the press</button>
          </div>
        </section>
      )}
      <div className="cards">
        <section className="card">
          <h3>Next match</h3>
          {next ? (
            <>
              <div className="versus">
                <div>
                  <Crest club={next.home_id} seed={next.home_kit.crest} primary={next.home_kit.primary} secondary={next.home_kit.secondary} code={next.home_kit.code} size={36} />
                  <strong>
                    <ClubLink id={next.home_id} name={next.home} />
                  </strong>
                </div>
                <MatchLink fixture={next.id} played={false} className="muted">v</MatchLink>
                <div>
                  <Crest club={next.away_id} seed={next.away_kit.crest} primary={next.away_kit.primary} secondary={next.away_kit.secondary} code={next.away_kit.code} size={36} />
                  <strong>
                    <ClubLink id={next.away_id} name={next.away} />
                  </strong>
                </div>
              </div>
              <p className="muted small center-text">
                <CompetitionLink id={next.competition_id} name={next.competition} />, {next.round_name} · {niceDate(next.date)} · {koText(next)} · {next.venue}
              </p>
            </>
          ) : (
            <p className="muted">No fixtures scheduled.</p>
          )}
        </section>
        <section className="card">
          <h3>The board</h3>
          <p className="big">{confidenceWord(conf)}</p>
          <div className="bar">
            <span className="muted">Confidence</span>
            <span className="track">
              <span className={`fill ${conf < 25 ? "low" : conf < 60 ? "mid" : "high"}`} style={{ width: `${conf}%` }} />
            </span>
            <span className="num"><CountUp value={conf} /></span>
          </div>
          <p className="muted small">
            They expect a {ordinal(header.expected_position)} place finish in <CompetitionLink id={header.competition_id} name={header.competition} />
            {header.position && header.played > 0 ? `; you are ${ordinal(header.position)}.` : "."}
          </p>
        </section>
        <section className="card">
          <h3>
            Inbox <button className="link small" onClick={() => onTab("inbox")}>Open</button>
          </h3>
          <p className="big"><CountUp value={header.unread + header.inbox_decisions} ms={400} /></p>
          <p className="muted small">
            {header.unread} unread{header.inbox_decisions > 0 ? `, ${header.inbox_decisions} waiting for a decision` : ""}
          </p>
          <ul className="plain small">
            {unread.slice(0, 3).map((m) => (
              <li key={m.id}>
                <strong>{m.subject}</strong> <span className="muted">· {m.from}</span>
              </li>
            ))}
          </ul>
        </section>
        <section className="card">
          <h3>
            Open chats <button className="link small" onClick={() => onTab("contacts")}>Contacts</button>
          </h3>
          {chats.length === 0 ? (
            <p className="muted small">No conversations left open.</p>
          ) : (
            <ul className="plain small">
              {chats.slice(0, 4).map((c) => (
                <li key={c.id}>
                  <button className="link" onClick={() => onResume({ id: c.id, kind: c.kind })}>
                    {c.name}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>
      {!person && <SchedulePanel refresh={refresh} onChange={onChange} onPlayer={onPlayer} embedded />}
      <div className="two-col">
        <section>
          <h3>Recent results</h3>
          {played.length === 0 ? (
            <p className="muted">No matches played yet.</p>
          ) : (
            <ul className="plain">
              {played.map((f) => (
                <li key={f.id}>
                  <span className="muted small">{niceDate(f.date, false)}</span> <ClubLink id={f.home_id} name={f.home} /> <strong><MatchLink fixture={f.id}>{scoreText(f)}</MatchLink></strong>{" "}
                  <ClubLink id={f.away_id} name={f.away} />
                </li>
              ))}
            </ul>
          )}
        </section>
        <section>
          <h3>
            <CompetitionLink id={header.competition_id} name={header.competition} /> <button className="link small" onClick={() => onTab("tables")}>Full table</button>
          </h3>
          {slice && <LeagueTable table={slice} highlight={header.club_id} compact />}
        </section>
      </div>
    </>
  );
}
