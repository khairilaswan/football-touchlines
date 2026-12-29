import { useEffect, useState } from "react";
import { InHeader } from "../../ui/HeaderSlot";
import { api, niceDate } from "../../api";
import type { CupView, Id } from "../../types";
import { ClubLink } from "../../ui/GameNav";
import { NationLink } from "../../intl/NationLink";
import FixtureList from "./FixtureList";
import EuroBadge from "../../ui/EuroBadge";

/** Continental group tables; the top two of each group go through. */
function Groups({ cup, clubId }: { cup: CupView; clubId: Id }) {
  return (
    <div className="groups">
      {cup.groups.map((g) => (
        <section key={g.name}>
          <h3>{g.name}</h3>
          <table className="league">
            <thead>
              <tr>
                <th className="num">#</th>
                <th>Club</th>
                <th className="num" title="Played">P</th>
                <th className="num" title="Won">W</th>
                <th className="num" title="Drawn">D</th>
                <th className="num" title="Lost">L</th>
                <th className="num" title="Goal difference">GD</th>
                <th className="num" title="Points">Pts</th>
              </tr>
            </thead>
            <tbody>
              {g.rows.map((r) => (
                <tr key={r.club_id} className={`${r.zone ? `zone-${r.zone}` : ""} ${r.club_id === clubId ? "me" : ""}`}>
                  <td className="num">{r.position}</td>
                  <td>
                    <ClubLink id={r.club_id} name={r.club} />
                  </td>
                  <td className="num">{r.played}</td>
                  <td className="num">{r.won}</td>
                  <td className="num">{r.drawn}</td>
                  <td className="num">{r.lost}</td>
                  <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
                  <td className="num strong">{r.points}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      ))}
    </div>
  );
}

/** The 36-club league phase table: 1st-8th to the round of 16, 9th-24th
 * to the knockout play-offs. */
function LeaguePhase({ cup, clubId }: { cup: CupView; clubId: Id }) {
  const [showPots, setShowPots] = useState(false);
  return (
    <section className="euro-league">
      <h3 className="spread">
        League phase
        {cup.pots.length > 0 && (
          <button className="link" onClick={() => setShowPots(!showPots)}>
            {showPots ? "Show table" : "Show pots"}
          </button>
        )}
      </h3>
      {showPots ? (
        <div className="groups">
          {cup.pots.map((pot, i) => (
            <section key={i}>
              <h3>Pot {i + 1}</h3>
              <ul className="plain">
                {pot.map((c) => (
                  <li key={c.id} className={c.id === clubId ? "me" : ""}>
                    <ClubLink id={c.id} name={c.name} />{" "}
                    <span className="muted small">
                      <NationLink code={c.nation} name={c.nation} />
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      ) : (
        <>
          <p className="muted small">
            <span className="key zone-champions">1st-8th: round of 16</span> · <span className="key zone-playoff">9th-24th: knockout play-offs</span> ·{" "}
            <span className="key zone-relegation">25th-36th: out</span>
          </p>
          <table className="league">
            <thead>
              <tr>
                <th className="num">#</th>
                <th>Club</th>
                <th className="num" title="Played">P</th>
                <th className="num" title="Won">W</th>
                <th className="num" title="Drawn">D</th>
                <th className="num" title="Lost">L</th>
                <th className="num" title="Goals for">GF</th>
                <th className="num" title="Goals against">GA</th>
                <th className="num" title="Goal difference">GD</th>
                <th className="num" title="Points">Pts</th>
              </tr>
            </thead>
            <tbody>
              {cup.league.map((r) => (
                <tr key={r.club_id} className={`${r.zone ? `zone-${r.zone}` : ""} ${r.club_id === clubId ? "me" : ""}`}>
                  <td className="num">{r.position}</td>
                  <td>
                    <ClubLink id={r.club_id} name={r.club} />
                  </td>
                  <td className="num">{r.played}</td>
                  <td className="num">{r.won}</td>
                  <td className="num">{r.drawn}</td>
                  <td className="num">{r.lost}</td>
                  <td className="num">{r.goals_for}</td>
                  <td className="num">{r.goals_against}</td>
                  <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
                  <td className="num strong">{r.points}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </section>
  );
}

/** The association ranking behind the places. */
function Ranking({ cup }: { cup: CupView }) {
  return (
    <section className="euro-ranking">
      <h3>Association ranking</h3>
      <p className="muted small">Five seasons of club results. The rank decides how many clubs a nation sends and where they start.</p>
      <table className="league">
        <thead>
          <tr>
            <th className="num">#</th>
            <th>Nation</th>
            <th className="num">Coefficient</th>
            <th>Places next season</th>
          </tr>
        </thead>
        <tbody>
          {cup.ranking.map((n) => (
            <tr key={n.code}>
              <td className="num">{n.rank}</td>
              <td>{n.name}</td>
              <td className="num" title={n.seasons.length ? `Seasons: ${n.seasons.map((x) => x.toFixed(3)).join(", ")}` : "Starting coefficient"}>
                {n.coefficient.toFixed(3)}
              </td>
              <td className="small">{n.places}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

/** The UEFA-style five-season club coefficient leaderboard. */
function ClubRanking({ cup, clubId }: { cup: CupView; clubId: Id }) {
  const rows = cup.club_ranking ?? [];
  return (
    <section className="euro-ranking">
      <h3>Club coefficient ranking</h3>
      <p className="muted small">Five seasons of European match points and stage bonuses (with a 20% association-coefficient floor). Seeds qualifying draws and league-phase pots.</p>
      <table className="league">
        <thead>
          <tr>
            <th className="num">#</th>
            <th>Club</th>
            <th>Nation</th>
            <th className="num">Coefficient</th>
            <th>Basis</th>
            <th className="num">Proj. Pot</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((c) => (
            <tr key={c.club_id} className={c.club_id === clubId ? "me" : ""}>
              <td className="num">{c.rank}</td>
              <td>
                <ClubLink id={c.club_id} name={c.name} />
              </td>
              <td className="small">
                <NationLink code={c.nation} name={c.nation} />
              </td>
              <td className="num" title={c.seasons.length ? `Seasons: ${c.seasons.map((x) => x.toFixed(2)).join(", ")}` : "Starting coefficient"}>
                {c.coefficient.toFixed(3)}
              </td>
              <td className="small muted">{c.floor_active ? "20% assoc floor" : "Club points"}</td>
              <td className="num small">{c.pot ? `Pot ${c.pot}` : "—"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export default function CupsPanel({ refresh, clubId }: { refresh: number; clubId: Id }) {
  const [cups, setCups] = useState<CupView[]>([]);
  const [sel, setSel] = useState(0);
  const [round, setRound] = useState<number | null>(null);
  const [nation, setNation] = useState<string | null>(null);
  // Only the nation on screen comes with its rounds and fixtures; picking
  // another nation loads its cups.
  useEffect(() => {
    api.cups(nation).then(setCups);
  }, [refresh, nation]);
  // Cups come own nation first; show one nation's cups at a time.
  const nations = [...new Set(cups.map((c) => c.nation_name))];
  const shown = nation ?? nations[0];
  const list = cups.map((c, i) => [c, i] as const).filter(([c]) => c.nation_name === shown);
  const cup = cups[sel]?.nation_name === shown ? cups[sel] : list[0]?.[0];
  const selIndex = cup ? cups.indexOf(cup) : -1;
  const latest = cup ? Math.max(0, cup.rounds.map((r) => r.fixtures.length > 0).lastIndexOf(true)) : 0;
  const nextDraw = cup?.rounds.find((rd) => rd.fixtures.length === 0);
  const r = cup?.rounds[round ?? latest];
  const [euroTab, setEuroTab] = useState<"rounds" | "league" | "ranking" | "club_ranking">("rounds");
  return (
    <>
      <header className="page-head spread">
        <h1>Cups</h1>
        {nations.length > 1 && (
          <select
            value={shown}
            onChange={(e) => {
              setNation(e.target.value);
              setRound(null);
            }}
            aria-label="Nation"
          >
            {nations.map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        )}
      </header>
      <InHeader>
      <div className="tabs header-tabs" role="tablist">
        {list.map(([c, i]) => (
          <button key={c.competition_id} className={selIndex === i ? "active" : ""} onClick={() => { setSel(i); setRound(null); }}>
            {c.level > 0 && <EuroBadge level={c.level} size={18} />}
            {c.name}
            {c.user_alive && <span className="badge alive">in</span>}
          </button>
        ))}
      </div>
      </InHeader>
      {cup && (
        <>
          {cup.level > 0 && (
            <div className="euro-head">
              <EuroBadge level={cup.level} size={56} />
              <div>
                <h2>{cup.name}</h2>
                {cup.user_path && <p className="strong">{cup.user_path}</p>}
              </div>
            </div>
          )}
          {cup.level === 0 && cup.user_path && <p className="strong">{cup.user_path}</p>}
          <p className="muted">{cup.format}</p>
          {cup.final_venue && <p className="muted small">Final: {cup.final_venue}.</p>}
          {cup.winner && (
            <p className="big">
              Winner: <ClubLink id={cup.winner_id} name={cup.winner} />
            </p>
          )}
          {cup.level > 0 && (
            <div className="tabs">
              {(["rounds", "league", "ranking", "club_ranking"] as const).map((t) => (
                <button key={t} className={euroTab === t ? "active" : ""} onClick={() => setEuroTab(t)}>
                  {t === "rounds" ? "Matches" : t === "league" ? "League phase" : t === "ranking" ? "Association ranking" : "Club ranking"}
                </button>
              ))}
            </div>
          )}
          {cup.level > 0 && euroTab === "league" && (cup.league.length > 0 ? <LeaguePhase cup={cup} clubId={clubId} /> : <p className="muted">The league phase is drawn once the play-off round is over.</p>)}
          {cup.level > 0 && euroTab === "ranking" && <Ranking cup={cup} />}
          {cup.level > 0 && euroTab === "club_ranking" && <ClubRanking cup={cup} clubId={clubId} />}
          {(cup.level === 0 || euroTab === "rounds") && (<>
          {!cup.winner && nextDraw && cup.rounds.every((rd) => rd.fixtures.length === 0) && (
            <p className="muted">First round played on {niceDate(nextDraw.date)}.</p>
          )}
          <div className="chips">
            {cup.rounds.map((rd, i) => (
              <button key={i} className={`chip ${i === (round ?? latest) ? "active" : ""}`} onClick={() => setRound(i)}>
                {rd.name}
                <small>{niceDate(rd.date, false)}</small>
              </button>
            ))}
          </div>
          {cup.continental && cup.groups.length > 0 && <Groups cup={cup} clubId={clubId} />}
          {r &&
            (r.fixtures.length > 0 ? (
              <FixtureList rows={r.fixtures} clubId={clubId} showCompetition={false} />
            ) : (
              <p className="muted">
                {cup.continental
                  ? "Not drawn yet. Each round is drawn as soon as the stage before it is over."
                  : "Not drawn yet. Ties are drawn about five weeks before the round is played."}
              </p>
            ))}
          </>)}
        </>
      )}
      {cups.length === 0 && <p className="muted">No cups this season.</p>}
    </>
  );
}
