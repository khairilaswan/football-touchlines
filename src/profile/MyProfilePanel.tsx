import { useEffect, useState } from "react";
import { money, niceDate, ordinal } from "../api";
import type { CareerHeader } from "../types";
import type { Tab } from "../screens/career/CareerScreen";
import Face, { lookFromSeed } from "../components/Face";
import PortraitFrame from "../studio/PortraitFrame";
import Tabs from "../ui/Tabs";
import { introApi } from "../intro/api";
import type { MyProfile } from "../intro/types";
import "../intro/intro.css";

type View = "overview" | "career" | "people" | "money";

const GENDER: Record<string, string> = { male: "Man", female: "Woman", non_binary: "Non-binary", unsaid: "" };

function years(days: number) {
  if (days < 30) return `${days} ${days === 1 ? "day" : "days"}`;
  if (days < 365) return `${Math.floor(days / 30)} months`;
  const y = Math.floor(days / 365);
  return `${y} ${y === 1 ? "year" : "years"}`;
}

/** My Profile: you as a person in the game. */
export default function MyProfilePanel({ refresh, header, onTab }: { refresh: number; header: CareerHeader; onTab: (t: Tab) => void }) {
  const [p, setP] = useState<MyProfile | null>(null);
  const [view, setView] = useState<View>("overview");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    introApi
      .myProfile()
      .then(setP)
      .catch((e) => setError(String(e)));
  }, [refresh]);

  if (error) return <p className="error">{error}</p>;
  if (!p) return <p className="muted">Loading…</p>;

  const pr = p.profile;
  const look = pr.look.hair_style ? { ...pr.look, build: "athletic" } : { ...lookFromSeed(`me-${header.club_id}`) };
  const born = [pr.birth_city, pr.birth_country].filter(Boolean).join(", ");
  const conf = Math.round(p.board_confidence);

  return (
    <>
      <header className="page-head profile-head">
        <PortraitFrame target={{ kind: "user" }} width={88} label={p.name} fallback={<Face look={look} size={88} shirt={header.kit.primary} collar={header.kit.secondary} />} />
        <div>
          <h1 className="keep">{p.name}</h1>
          <p className="muted">
            {p.role} of {p.club} · {years(p.days_in_job)} in the job
          </p>
        </div>
      </header>
      <Tabs<View> header
        tabs={[
          ["overview", "Overview", undefined, "Bio and reputation"],
          ["career", "Career", p.trophies.length || undefined, "Clubs, seasons and trophies"],
          ["people", "Relationships", undefined, "How key people feel about you"],
          ["money", "Contract and money", undefined, "Your contract, job security and personal finances"],
        ]}
        value={view}
        onChange={setView}
      />

      {view === "overview" && (
        <div className="cards">
          <section className="card">
            <h3>Bio</h3>
            <dl className="facts">
              {p.age !== null && (
                <>
                  <dt>Age</dt>
                  <dd>
                    {p.age}
                    {pr.birth_date && <span className="muted small"> (born {niceDate(pr.birth_date)})</span>}
                  </dd>
                </>
              )}
              {GENDER[pr.gender] && (
                <>
                  <dt>Gender</dt>
                  <dd>{GENDER[pr.gender]}</dd>
                </>
              )}
              {born && (
                <>
                  <dt>Born in</dt>
                  <dd>{born}</dd>
                </>
              )}
              {(pr.nationality || pr.birth_country) && (
                <>
                  <dt>Nationality</dt>
                  <dd>{pr.nationality || pr.birth_country}</dd>
                </>
              )}
              <dt>Background</dt>
              <dd>{p.background}</dd>
            </dl>
            <p className="small muted">{p.before}</p>
          </section>
          <section className="card">
            <h3>Reputation</h3>
            <p className="big">{p.reputation_word}</p>
            <div className="meter-line">
              <span className="track">
                <span className="fill" style={{ width: `${p.reputation}%` }} />
              </span>
              <span className="num">{p.reputation}</span>
            </div>
            <p className="small muted">Grows with trophies, promotions and seasons in the game; falls with relegations.</p>
          </section>
          <section className="card">
            <h3>Honours</h3>
            {p.trophies.length === 0 ? (
              <p className="muted small">No trophies yet. {header.played === 0 ? "The season has not started." : ""}</p>
            ) : (
              <ul className="plain">
                {p.trophies.map((t, i) => (
                  <li key={i}>
                    🏆 {t.name} <span className="muted small">{t.year}/{String((t.year + 1) % 100).padStart(2, "0")}</span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      )}

      {view === "career" && (
        <section>
          <table className="grid">
            <thead>
              <tr>
                <th>Club</th>
                <th>Role</th>
                <th>From</th>
                <th>Season</th>
                <th>League</th>
                <th>Finish</th>
              </tr>
            </thead>
            <tbody>
              {p.stints.map((s, i) =>
                s.seasons.length === 0 ? (
                  <tr key={i}>
                    <td>{s.club}</td>
                    <td>{s.role}</td>
                    <td>{s.from ? niceDate(s.from, true) : ""}</td>
                    <td colSpan={3} className="muted">
                      First season under way
                    </td>
                  </tr>
                ) : (
                  s.seasons.map((x, j) => (
                    <tr key={`${i}-${j}`}>
                      <td>{j === 0 ? s.club : ""}</td>
                      <td>{j === 0 ? s.role : ""}</td>
                      <td>{j === 0 && s.from ? niceDate(s.from, true) : ""}</td>
                      <td>
                        {x.year}/{String((x.year + 1) % 100).padStart(2, "0")}
                      </td>
                      <td>{x.competition}</td>
                      <td>{ordinal(x.position)}</td>
                    </tr>
                  ))
                ),
              )}
            </tbody>
          </table>
          <p className="small muted">Before this job: {p.before}</p>
        </section>
      )}

      {view === "people" && (
        <section>
          <table className="grid">
            <thead>
              <tr>
                <th>Name</th>
                <th>Role</th>
                <th>Feeling</th>
                <th data-tip="How much they believe what you say">Trust</th>
                <th data-tip="How highly they rate you">Respect</th>
              </tr>
            </thead>
            <tbody>
              {p.bonds.map((b) => (
                <tr key={`${b.who.kind}-${b.who.id}`}>
                  <td>{b.name}</td>
                  <td className="muted">{b.role}</td>
                  <td>
                    <span className={`tag ${b.trust + b.respect < -10 ? "warn" : ""}`}>{b.word}</span>
                  </td>
                  <td className={b.trust < 0 ? "negative" : ""}>{b.trust}</td>
                  <td className={b.respect < 0 ? "negative" : ""}>{b.respect}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="small muted">
            Everyone you deal with forms a view of you. Talk to people from <button className="link small" onClick={() => onTab("contacts")}>Contacts</button>.
          </p>
        </section>
      )}

      {view === "money" && (
        <div className="cards">
          <section className="card">
            <h3>Contract</h3>
            {p.contract_until ? (
              <dl className="facts">
                <dt>Wage</dt>
                <dd>{money(p.wage_weekly)} a week</dd>
                <dt>Runs until</dt>
                <dd>{niceDate(p.contract_until)}</dd>
              </dl>
            ) : (
              <p className="small">{header.seat.owner ? "You own the club; you pay yourself nothing." : "No contract on record (career started before profiles)."}</p>
            )}
          </section>
          <section className="card">
            <h3>Job security</h3>
            <p className="big">{p.job_security}</p>
            {!header.seat.owner && (
              <div className="meter-line">
                <span className="muted small">Board confidence</span>
                <span className="track">
                  <span className={`fill ${conf < 25 ? "low" : conf < 60 ? "mid" : "high"}`} style={{ width: `${conf}%` }} />
                </span>
                <span className="num">{conf}</span>
              </div>
            )}
          </section>
          <section className="card">
            <h3>Personal finances</h3>
            <dl className="facts">
              <dt>Savings</dt>
              <dd>{money(p.savings)}</dd>
              {p.owner_wealth !== null && (
                <>
                  <dt>Money you can put into the club</dt>
                  <dd>{money(p.owner_wealth)}</dd>
                </>
              )}
            </dl>
            <p className="small muted">Savings are what you started with plus your pay so far. Spending them comes later.</p>
          </section>
        </div>
      )}
    </>
  );
}
