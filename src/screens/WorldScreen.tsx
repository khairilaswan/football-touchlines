import { lazy, Suspense, useEffect, useState } from "react";
import { api } from "../api";
import type { CareerHeader, CompetitionRow, Id, WorldSummary } from "../types";
import NewCareerDialog from "./career/NewCareerDialog";
import CompetitionView from "./CompetitionView";
import ClubView from "./ClubView";
import PlayerDrawer from "../components/PlayerDrawer";
import AiSettings from "./AiSettings";
import PortraitSettings from "./PortraitSettings";

const EditorScreen = lazy(() => import("./editor/EditorScreen"));

type View = { kind: "competition"; id: Id } | { kind: "club"; id: Id; from: Id } | { kind: "editor" };

export default function WorldScreen({
  summary,
  onExit,
  onCareer,
}: {
  summary: WorldSummary;
  onExit: () => void;
  onCareer: (h: CareerHeader) => void;
}) {
  const [careerClub, setCareerClub] = useState<Id | null>(null);
  const [aiOpen, setAiOpen] = useState(false);
  const [artOpen, setArtOpen] = useState(false);
  const [competitions, setCompetitions] = useState<CompetitionRow[]>([]);
  const [view, setView] = useState<View | null>(null);
  const [player, setPlayer] = useState<Id | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reloadCompetitions = () => {
    api.competitions().then(setCompetitions);
  };

  useEffect(() => {
    api
      .competitions()
      .then((rows) => {
        setCompetitions(rows);
        if (rows.length > 0) setView({ kind: "competition", id: rows[0].id });
      })
      .catch((e) => setError(String(e)));
  }, []);

  // Competitions nation by nation, in the world's order (home first).
  const nations: { code: string; name: string; rows: CompetitionRow[] }[] = [];
  for (const c of competitions) {
    let n = nations.find((x) => x.code === c.nation);
    if (!n) {
      n = { code: c.nation, name: c.nation_name, rows: [] };
      nations.push(n);
    }
    n.rows.push(c);
  }
  const [shut, setShut] = useState<Set<string>>(new Set());
  const toggle = (code: string) =>
    setShut((s) => {
      const next = new Set(s);
      if (next.has(code)) next.delete(code);
      else next.add(code);
      return next;
    });
  const activeCompetition = view?.kind === "competition" ? view.id : view?.kind === "club" ? view.from : null;

  const navItem = (c: CompetitionRow) => (
    <li key={c.id}>
      <button
        className={`nav ${activeCompetition === c.id ? "active" : ""}`}
        onClick={() => setView({ kind: "competition", id: c.id })}
      >
        <span>{c.short_name}</span>
        <small>{c.kind === "cup" ? "" : c.playable ? `${c.clubs} clubs` : "background"}</small>
      </button>
    </li>
  );

  return (
    <div className="shell">
      <aside>
        <div className="brand">
          <strong>Football Simworld</strong>
          <small className="muted">
            Seed {summary.seed} · {summary.start_date}
          </small>
        </div>
        <p className="muted small hint">Open a club and choose “Start career” to take charge.</p>
        {nations.map((n) => (
          <div key={n.code}>
            <h3>
              <button className="nav nation-head" aria-expanded={!shut.has(n.code)} onClick={() => toggle(n.code)}>
                <span>{n.name}</span>
                <small>{shut.has(n.code) ? "▸" : "▾"}</small>
              </button>
            </h3>
            {!shut.has(n.code) && (
              <ul>
                {n.rows.filter((c) => c.kind === "league").map(navItem)}
                {n.rows.filter((c) => c.kind === "cup").map(navItem)}
              </ul>
            )}
          </div>
        ))}
        <h3>Tools</h3>
        <ul>
          <li>
            <button className={`nav ${view?.kind === "editor" ? "active" : ""}`} onClick={() => setView({ kind: "editor" })}>
              <span>Database editor</span>
            </button>
          </li>
          <li>
            <button className="nav" onClick={() => setAiOpen(true)}>
              <span>AI chat settings</span>
            </button>
          </li>
          <li>
            <button className="nav" onClick={() => setArtOpen(true)}>
              <span>Portraits</span>
            </button>
          </li>
        </ul>
        <div className="stats muted">
          <div>{summary.clubs} clubs</div>
          <div>{summary.players.toLocaleString()} players</div>
          <div>{summary.staff.toLocaleString()} staff</div>
          <div>{summary.free_agents} free agents</div>
        </div>
        <button className="secondary exit" onClick={onExit}>
          Close world
        </button>
      </aside>
      <main className="content">
        {aiOpen && <AiSettings onClose={() => setAiOpen(false)} />}
        {artOpen && <PortraitSettings onClose={() => setArtOpen(false)} />}
        {error && <p className="error">{error}</p>}
        {view?.kind === "competition" && (
          <CompetitionView
            competition={competitions.find((c) => c.id === view.id)!}
            onClub={(id) => setView({ kind: "club", id, from: view.id })}
          />
        )}
        {view?.kind === "editor" && (
          <Suspense fallback={<p className="muted">Loading editor…</p>}>
            <EditorScreen onChange={reloadCompetitions} />
          </Suspense>
        )}
        {view?.kind === "club" && (
          <ClubView
            clubId={view.id}
            onBack={() => setView({ kind: "competition", id: view.from })}
            onClub={(id) => setView({ kind: "club", id, from: view.from })}
            onPlayer={setPlayer}
            onStartCareer={setCareerClub}
          />
        )}
      </main>
      {player !== null && <PlayerDrawer playerId={player} onClose={() => setPlayer(null)} />}
      {careerClub !== null && (
        <NewCareerDialog clubId={careerClub} onCancel={() => setCareerClub(null)} onStarted={onCareer} />
      )}
    </div>
  );
}
