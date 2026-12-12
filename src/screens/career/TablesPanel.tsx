import { useEffect, useMemo, useState } from "react";
import { ClubLink } from "../../ui/GameNav";
import { api } from "../../api";
import type { CareerHeader, CompetitionDetail, CompetitionRow, FixtureRow, Id, LeaguePlayerLine, LeagueStats, TableRowView, TableView } from "../../types";
import Tabs from "../../ui/Tabs";
import Visuals from "../../analytics/Visuals";
import LeagueTable from "./LeagueTable";
import FixtureList from "./FixtureList";
import { usePrefs } from "../../ui/prefs";
import { V4CompetitionBroadcastHeader } from "../../ui/V4EntityHeaders";

type Show = "table" | "home" | "away" | "form" | "results" | "players" | "teams" | "charts";

type Board = {
  title: string;
  tip: string;
  value: (l: LeaguePlayerLine) => number;
  shown: (l: LeaguePlayerLine) => string;
  keep?: (l: LeaguePlayerLine, minApps: number) => boolean;
  asc?: boolean;
};

const BOARDS: Board[] = [
  { title: "Top scorers", tip: "Goals in this league", value: (l) => l.goals * 1000 - l.minutes / 1000, shown: (l) => String(l.goals) },
  { title: "Most assists", tip: "The final pass before a goal", value: (l) => l.assists * 1000 - l.minutes / 1000, shown: (l) => String(l.assists) },
  {
    title: "Goal involvements",
    tip: "Goals plus assists",
    value: (l) => (l.goals + l.assists) * 1000 + l.goals,
    shown: (l) => `${l.goals + l.assists} (${l.goals}+${l.assists})`,
  },
  {
    title: "Best average rating",
    tip: "Average match rating, among players with enough appearances",
    value: (l) => l.average_rating ?? 0,
    shown: (l) => (l.average_rating ?? 0).toFixed(2),
    keep: (l, min) => l.apps >= min,
  },
  { title: "Player of the match", tip: "Highest-rated player in the match", value: (l) => l.best, shown: (l) => String(l.best) },
  {
    title: "Clean sheets",
    tip: "Goalkeepers: matches without conceding, playing 60 minutes or more",
    value: (l) => l.clean_sheets,
    shown: (l) => String(l.clean_sheets),
    keep: (l) => l.position === "GK",
  },
  {
    title: "Minutes per goal",
    tip: "Among players with at least three goals",
    value: (l) => (l.goals ? l.minutes / l.goals : 1e9),
    shown: (l) => (l.goals ? `${Math.round(l.minutes / l.goals)}'` : "–"),
    keep: (l) => l.goals >= 3,
    asc: true,
  },
  { title: "Most cards", tip: "Yellow cards, with reds counting as two", value: (l) => l.yellow + 2 * l.red, shown: (l) => `${l.yellow}Y${l.red ? ` ${l.red}R` : ""}` },
];

function Leaderboard({ board, lines, minApps, highlight, onPlayer }: { board: Board; lines: LeaguePlayerLine[]; minApps: number; highlight: Id; onPlayer?: (id: Id) => void }) {
  const rows = lines
    .filter((l) => (board.keep ? board.keep(l, minApps) : true) && board.value(l) > 0)
    .sort((a, b) => (board.asc ? board.value(a) - board.value(b) : board.value(b) - board.value(a)))
    .slice(0, 10);
  return (
    <section className="card">
      <div className="leader-head" data-tip={board.tip}>
        <h3 style={{ margin: 0 }}>{board.title}</h3>
      </div>
      {rows.length === 0 ? (
        <p className="muted small">Nothing yet.</p>
      ) : (
        <table>
          <tbody>
            {rows.map((l, i) => (
              <tr
                key={l.player_id}
                className={`clickable ${l.club_id === highlight ? "highlight" : ""}`}
                data-ctx-player={l.player_id}
                data-ctx-label={l.name}
                onClick={() => onPlayer?.(l.player_id)}
              >
                <td className="num muted">{i + 1}</td>
                <td>
                  <strong>{l.name}</strong>
                  <div className="muted small">
                    <span className={`pos pos-${l.position}`}>{l.position}</span> <ClubLink id={l.club_id} name={l.club} /> · {l.apps} apps
                  </div>
                </td>
                <td className="num strong">{board.shown(l)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}

export default function TablesPanel({ refresh, header, onPlayer }: { refresh: number; header: CareerHeader; onPlayer?: (id: Id) => void }) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [leagues, setLeagues] = useState<CompetitionRow[]>([]);
  const [comp, setComp] = useState<Id>(header.competition_id);
  const [table, setTable] = useState<TableView | null>(null);
  const [stats, setStats] = useState<LeagueStats | null>(null);
  const [fixtures, setFixtures] = useState<FixtureRow[]>([]);
  const [show, setShow] = useState<Show>("table");

  useEffect(() => {
    api.competitions().then((c) => setLeagues(c.filter((x) => x.kind === "league" && x.playable)));
  }, []);
  useEffect(() => {
    api.leagueTable(comp).then(setTable);
    api.competitionFixtures(comp).then(setFixtures);
    api.leagueStats(comp).then(setStats);
  }, [comp, refresh]);

  const played = fixtures.filter((f) => f.home_goals !== null).reverse();
  const rounds = table ? Math.max(0, ...table.rows.map((r) => r.played)) : 0;
  const minApps = Math.max(3, Math.floor(rounds / 3));
  const sub = (rows: TableRowView[]): TableView | null => (table ? { ...table, rows } : null);
  const teams = useMemo(() => stats?.teams ?? [], [stats]);
  // Leagues grouped by nation, in world order (the home nation first).
  const nations = useMemo(() => [...new Set(leagues.map((l) => l.nation_name))], [leagues]);
  const activeLeague = useMemo(() => leagues.find((l) => l.id === comp) ?? null, [leagues, comp]);

  const v4CompDetail = useMemo<CompetitionDetail | null>(() => {
    if (!isV4 || !table) return null;
    const tierLabel = activeLeague?.tier ? `Tier ${activeLeague.tier}` : "Playable League";
    return {
      title: table.name,
      subtitle: activeLeague ? `${tierLabel} · ${activeLeague.format}` : tierLabel,
      kind: "league",
      nation: activeLeague?.nation ?? "",
      nation_name: activeLeague?.nation_name ?? "",
      intl_key: null,
      competition_id: comp,
      rules: activeLeague?.tier ? [["Tier", String(activeLeague.tier)]] : [],
      table,
      cup: null,
      fixtures,
      intl_groups: [],
      intl_fixtures: [],
      top_scorers: [],
      top_assists: [],
      top_rated: [],
      past_winners: [],
    };
  }, [isV4, table, activeLeague, comp, fixtures]);

  const leagueSelect = (
    <select value={comp} onChange={(e) => setComp(Number(e.target.value))} aria-label="League">
      {nations.map((n) => (
        <optgroup key={n} label={n}>
          {leagues
            .filter((l) => l.nation_name === n)
            .map((l) => (
              <option key={l.id} value={l.id}>
                {l.name}
              </option>
            ))}
        </optgroup>
      ))}
    </select>
  );

  return (
    <>
      {isV4 && v4CompDetail ? (
        <div className="beh-page-wrap">
          <V4CompetitionBroadcastHeader
            detail={v4CompDetail}
            leagueStats={stats}
            actions={leagueSelect}
          />
        </div>
      ) : (
        <header className="page-head spread">
          <h1 className="keep">{table?.name ?? "Tables"}</h1>
          {leagueSelect}
        </header>
      )}
      <Tabs header
        value={show}
        onChange={setShow}
        tabs={[
          ["table", "Table"],
          ["home", "Home", undefined, "Results at home only"],
          ["away", "Away", undefined, "Results away from home only"],
          ["form", "Form", undefined, "Each club's last six league matches"],
          ["results", "Results"],
          ["players", "Player stats", undefined, "Top scorers, assists, ratings and more"],
          ["teams", "Team stats"],
          ["charts", "Charts", undefined, "Every club's position after each round, and the points gaps"],
        ]}
      />
      {show === "table" && table && (
        <>
          <LeagueTable table={table} highlight={header.club_id} />
          <p className="muted small legend">
            <span className="key zone-champions" /> Champions <span className="key zone-promotion" /> Promotion <span className="key zone-playoff" /> Play-offs{" "}
            <span className="key zone-relegation" /> Relegation
          </p>
        </>
      )}
      {show === "home" && stats && sub(stats.home) && <LeagueTable table={sub(stats.home)!} highlight={header.club_id} />}
      {show === "away" && stats && sub(stats.away) && <LeagueTable table={sub(stats.away)!} highlight={header.club_id} />}
      {show === "form" && stats && sub(stats.form) && <LeagueTable table={sub(stats.form)!} highlight={header.club_id} />}
      {show === "results" && <FixtureList rows={played} clubId={header.club_id} showCompetition={false} />}
      {show === "players" && stats && (
        <>
          <p className="muted small">League matches only. Ratings need at least {minApps} appearances. Click a player for their profile.</p>
          <div className="leaders">
            {BOARDS.map((b) => (
              <Leaderboard key={b.title} board={b} lines={stats.players} minApps={minApps} highlight={header.club_id} onPlayer={onPlayer} />
            ))}
          </div>
        </>
      )}
      {show === "charts" && <Visuals page="league" args={{ competition: comp }} refresh={refresh} />}
      {show === "teams" && (
        <table>
          <thead>
            <tr>
              <th>Club</th>
              <th className="num">P</th>
              <th className="num">Scored</th>
              <th className="num">Conceded</th>
              <th className="num" data-tip="Goals per game">GF/g</th>
              <th className="num" data-tip="Matches without conceding">Clean sheets</th>
              <th className="num" data-tip="Matches without scoring">Blanks</th>
              <th className="num">Yellow</th>
              <th className="num">Red</th>
              <th>Biggest win</th>
            </tr>
          </thead>
          <tbody>
            {teams.map((t) => (
              <tr key={t.club_id} className={t.club_id === header.club_id ? "highlight" : ""}>
                <td>
                  <ClubLink id={t.club_id} name={t.club} />
                </td>
                <td className="num">{t.played}</td>
                <td className="num">{t.goals_for}</td>
                <td className="num">{t.goals_against}</td>
                <td className="num">{t.played ? (t.goals_for / t.played).toFixed(2) : "–"}</td>
                <td className="num">{t.clean_sheets}</td>
                <td className="num">{t.failed_to_score}</td>
                <td className="num">{t.yellow}</td>
                <td className="num">{t.red}</td>
                <td className="muted">{t.biggest_win ?? ""}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}
