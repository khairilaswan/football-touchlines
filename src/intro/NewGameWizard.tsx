import { useEffect, useMemo, useState } from "react";
import { api, money, niceDate, ordinal } from "../api";
import type { CareerHeader, Id, Seat, WorldSummary } from "../types";
import Crest from "../components/Crest";
import Face from "../components/Face";
import AiSetup from "./AiSetup";
import { introApi } from "./api";
import type { Background, ClubChoice, Gender, LeagueChoice, Profile } from "./types";
import { BACKGROUNDS } from "./types";
import "./intro.css";

type RoleKey = "owner" | "manager" | "both";
type DbKind = "random" | "seed" | "pack";

const STEPS = ["World", "Role", "You", "Leagues", "Club", "AI", "Summary"] as const;

const ROLES: { key: RoleKey; title: string; body: string }[] = [
  { key: "manager", title: "Manager", body: "Pick the team, set the tactics and run training. The owner sets the budget, and the board can sack you." },
  { key: "owner", title: "Owner", body: "Set prices and budgets, invest your own money, and hire or fire the manager. The AI picks the team." },
  { key: "both", title: "Owner and manager", body: "Run everything: the money, the stadium and the team you pick every week. Nobody can sack you." },
];

const SOON = ["Director of football", "First-team coach", "Chief scout", "Head physio", "Performance analyst", "Footballer", "Agent", "Journalist"];

const GENDERS: [Gender, string][] = [
  ["male", "Man"],
  ["female", "Woman"],
  ["non_binary", "Non-binary"],
  ["unsaid", "Prefer not to say"],
];

const HAIR_STYLES = ["Short crop", "Buzz cut", "Crew cut", "Side parting", "Quiff", "Curly top", "Fade", "Shaved", "Messy fringe", "Afro", "Locs", "Twists", "Braids", "Receding", "Slicked back", "Long tied back", "Man bun"];
const HAIR_COLOURS = ["Brown", "Dark brown", "Black", "Light brown", "Blond", "Ginger", "Grey"];

const COUNTRIES = [
  "England", "Scotland", "Wales", "Northern Ireland", "Ireland", "France", "Germany", "Italy", "Spain", "Portugal", "Netherlands", "Belgium",
  "Denmark", "Norway", "Sweden", "Finland", "Poland", "Czechia", "Austria", "Switzerland", "Croatia", "Serbia", "Greece", "Turkey", "Ukraine",
  "United States", "Canada", "Mexico", "Brazil", "Argentina", "Uruguay", "Colombia", "Chile", "Nigeria", "Ghana", "Senegal", "Ivory Coast",
  "Cameroon", "Morocco", "Egypt", "South Africa", "Japan", "South Korea", "China", "India", "Malaysia", "Indonesia", "Australia", "New Zealand",
];

const TIPS = [
  "Continue moves you through the day: meetings, training, then the match. Space does the same.",
  "Press Ctrl+K to jump to any screen by name; your assistant (Ctrl+J) can open screens, book meetings and summarise the news for you.",
  "Anyone in the game can be contacted: in person, by phone, through someone else, or through the press.",
  "Promises to players are remembered. Keep them, or the dressing room will know.",
  "The board's objectives live under Club, then Board. They matter more than the table in the first months.",
  "Press G then a letter to jump between screens; ? lists every shortcut.",
  "Active leagues are simulated in full; the rest still play every match, just more lightly.",
];

const shuffleLook = () => ({
  skin_tone: 1 + Math.floor(Math.random() * 6),
  hair_style: HAIR_STYLES[Math.floor(Math.random() * HAIR_STYLES.length)],
  hair_colour: HAIR_COLOURS[Math.floor(Math.random() * HAIR_COLOURS.length)],
  face_seed: Math.floor(Math.random() * 1e9),
});

function blankProfile(start: string | null): Profile {
  const year = start ? Number(start.slice(0, 4)) : 2026;
  return {
    first_name: "",
    last_name: "",
    birth_date: `${year - 40}-03-15`,
    gender: "unsaid",
    birth_city: "",
    birth_country: "England",
    nationality: "",
    background: "newcomer",
    look: shuffleLook(),
  };
}

function age(birth: string | null, today: string | null): number | null {
  if (!birth || !today) return null;
  const [by, bm, bd] = birth.split("-").map(Number);
  const [ty, tm, td] = today.split("-").map(Number);
  return ty - by - (tm < bm || (tm === bm && td < bd) ? 1 : 0);
}

/** The new-game intro, step by step. Ends with a started career. */
export default function NewGameWizard({ onCancel, onStarted }: { onCancel: () => void; onStarted: (h: CareerHeader, summary: WorldSummary, tour: boolean) => void }) {
  const [step, setStep] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  // 1. World
  const [db, setDb] = useState<DbKind>("random");
  const [seed, setSeed] = useState("");
  const [world, setWorld] = useState<WorldSummary | null>(null);
  const [builtFrom, setBuiltFrom] = useState<string | null>(null);
  // 2. Role
  const [role, setRole] = useState<RoleKey>("manager");
  // 3. You
  const [profile, setProfile] = useState<Profile>(() => blankProfile(null));
  // 4. Leagues
  const [leagues, setLeagues] = useState<LeagueChoice[]>([]);
  const [active, setActive] = useState<Set<Id>>(new Set());
  // 5. Club
  const [clubs, setClubs] = useState<ClubChoice[]>([]);
  const [club, setClub] = useState<Id | null>(null);
  const [league, setLeague] = useState<Id | "all">("all");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<"reputation" | "strength" | "budget" | "name">("reputation");
  // 8. Loading
  const [phase, setPhase] = useState<"wizard" | "loading" | "tour">("wizard");
  const [tip, setTip] = useState(0);
  const [started, setStarted] = useState<CareerHeader | null>(null);

  const today = world?.start_date ?? null;
  const owner = role !== "manager";
  const chosen = clubs.find((c) => c.id === club) ?? null;

  useEffect(() => {
    if (phase !== "loading") return;
    const t = window.setInterval(() => setTip((n) => (n + 1) % TIPS.length), 3500);
    return () => window.clearInterval(t);
  }, [phase]);

  // The clubs on offer follow the active leagues.
  useEffect(() => {
    if (!world || active.size === 0) return;
    introApi
      .clubs([...active])
      .then((c) => {
        setClubs(c);
        if (club !== null && !c.some((x) => x.id === club)) setClub(null);
      })
      .catch((e) => setError(String(e)));
  }, [world, active]); // eslint-disable-line react-hooks/exhaustive-deps

  async function guard(label: string, task: () => Promise<void>) {
    setBusy(label);
    setError(null);
    try {
      await task();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  const dbKey = db === "seed" ? `seed-${seed}` : db;
  const seedValid = db !== "seed" || (seed.trim() !== "" && Number.isInteger(Number(seed)));

  /** Builds or imports the world, then loads its leagues. */
  const buildWorld = () =>
    guard(db === "pack" ? "Importing world…" : "Building the world…", async () => {
      if (!world || builtFrom !== dbKey || db === "pack") {
        let summary: WorldSummary;
        if (db === "pack") {
          const r = await api.importPack();
          if (!r) throw new Error("No file chosen.");
          summary = r.summary;
        } else {
          summary = await api.generateWorld(db === "seed" ? Number(seed) : null);
        }
        const ls = await introApi.leagues();
        setWorld(summary);
        setBuiltFrom(dbKey);
        setLeagues(ls);
        setActive(new Set(ls.filter((l) => l.default_on).map((l) => l.id)));
        setClub(null);
        if (!profile.first_name) setProfile((p) => ({ ...blankProfile(summary.start_date), look: p.look }));
      }
      setStep(1);
    });

  const nations = useMemo(() => {
    const out: { code: string; name: string; rows: LeagueChoice[] }[] = [];
    for (const l of leagues) {
      let n = out.find((x) => x.code === l.nation);
      if (!n) out.push((n = { code: l.nation, name: l.nation_name, rows: [] }));
      n.rows.push(l);
    }
    return out;
  }, [leagues]);

  const activeRows = leagues.filter((l) => active.has(l.id));
  const activePlayers = activeRows.reduce((n, l) => n + l.players, 0);
  const allPlayers = leagues.reduce((n, l) => n + l.players, 0);
  const playableOn = activeRows.some((l) => l.playable);
  const toggle = (ids: Id[], on: boolean) =>
    setActive((s) => {
      const next = new Set(s);
      ids.forEach((id) => (on ? next.add(id) : next.delete(id)));
      return next;
    });

  const shown = clubs
    .filter((c) => league === "all" || c.competition_id === league)
    .filter((c) => !query.trim() || `${c.name} ${c.town}`.toLowerCase().includes(query.trim().toLowerCase()))
    .sort((a, b) =>
      sort === "name"
        ? a.name.localeCompare(b.name)
        : sort === "strength"
          ? b.squad_strength - a.squad_strength
          : sort === "budget"
            ? b.transfer_budget - a.transfer_budget
            : b.reputation - a.reputation,
    );

  const profileError = (() => {
    if (!profile.first_name.trim() || !profile.last_name.trim()) return "Give your first and last name.";
    const a = age(profile.birth_date, today);
    if (a !== null && (a < 18 || a > 90)) return "You must be between 18 and 90 when the game starts.";
    return null;
  })();

  const seat = (): Seat => ({ owner: role !== "manager", manager: role !== "owner" });
  const fullName = `${profile.first_name.trim()} ${profile.last_name.trim()}`.trim();

  const start = async () => {
    if (!chosen || !world) return;
    setPhase("loading");
    setError(null);
    try {
      const p: Profile = { ...profile, nationality: profile.nationality.trim() || profile.birth_country };
      // Keep the loading screen up long enough to read a tip.
      const [h] = await Promise.all([introApi.start(chosen.id, seat(), p, [...active]), new Promise((r) => window.setTimeout(r, 2500))]);
      setStarted(h);
      setPhase("tour");
    } catch (e) {
      setError(String(e));
      setPhase("wizard");
    }
  };

  if (phase === "loading" || (phase === "tour" && started)) {
    return (
      <main className="intro loading-screen">
        {phase === "loading" ? (
          <>
            {chosen && <Crest seed={chosen.kit.crest} primary={chosen.kit.primary} secondary={chosen.kit.secondary} code={chosen.kit.code} size={96} />}
            <h1>Setting up your first season</h1>
            <p className="muted">Drawing fixtures, briefing the staff and filling your diary…</p>
            <div className="spinner" aria-hidden />
            <p className="tip" key={tip}>
              <strong>Tip.</strong> {TIPS[tip]}
            </p>
          </>
        ) : (
          started &&
          world && (
            <>
              <Face look={{ ...profile.look, build: "athletic" }} size={110} shirt={chosen?.kit.primary} collar={chosen?.kit.secondary} />
              <h1>Welcome to {started.club}, {profile.first_name}</h1>
              <p className="muted">Your assistant can show you around your first day. It takes a minute.</p>
              <div className="row tight">
                <button onClick={() => onStarted(started, world, true)}>Show me around</button>
                <button className="secondary" onClick={() => onStarted(started, world, false)}>
                  Skip the tour
                </button>
              </div>
            </>
          )
        )}
      </main>
    );
  }

  const next = () => {
    setError(null);
    setStep((s) => s + 1);
  };
  const back = () => {
    setError(null);
    if (step === 0) onCancel();
    else setStep((s) => s - 1);
  };
  const canNext = [seedValid, true, !profileError, playableOn, club !== null, true, true][step];

  return (
    <main className="intro">
      <header className="intro-head">
        <h1>New game</h1>
        <ol className="steps" aria-label="Steps">
          {STEPS.map((s, i) => (
            <li key={s} className={i === step ? "on" : i < step ? "done" : ""}>
              <button className="link" disabled={i > step || busy !== null} onClick={() => setStep(i)}>
                <span className="n">{i + 1}</span> {s}
              </button>
            </li>
          ))}
        </ol>
      </header>

      <section className="intro-body">
        {step === 0 && (
          <>
            <h2>Choose your world</h2>
            <p className="muted">Every world is fictional: invented clubs, players and competitions in real countries and towns.</p>
            <div className="choice-grid three">
              <button className={`choice ${db === "random" ? "active" : ""}`} onClick={() => setDb("random")} aria-pressed={db === "random"}>
                <strong>A brand-new world</strong>
                <span className="small muted">A fresh random world with England, Italy, Spain, Germany and France.</span>
              </button>
              <button className={`choice ${db === "seed" ? "active" : ""}`} onClick={() => setDb("seed")} aria-pressed={db === "seed"}>
                <strong>From a seed</strong>
                <span className="small muted">The same number always builds the same world. Share it with friends.</span>
              </button>
              <button className={`choice ${db === "pack" ? "active" : ""}`} onClick={() => setDb("pack")} aria-pressed={db === "pack"}>
                <strong>Load a database</strong>
                <span className="small muted">A world pack (.json) exported from the database editor, yours or someone else's.</span>
              </button>
            </div>
            {db === "seed" && (
              <label className="field">
                <span>Seed</span>
                <input autoFocus placeholder="For example 2026" inputMode="numeric" value={seed} onChange={(e) => setSeed(e.target.value.replace(/[^0-9]/g, ""))} />
              </label>
            )}
            {world && builtFrom === dbKey && db !== "pack" && <p className="small muted">Built: seed {world.seed}, {world.clubs} clubs, {world.players.toLocaleString()} players.</p>}
          </>
        )}

        {step === 1 && (
          <>
            <h2>Choose your role</h2>
            <p className="muted">Who are you at the club? This stays the same for the whole save.</p>
            <div className="choice-grid three">
              {ROLES.map((r) => (
                <button key={r.key} className={`choice ${role === r.key ? "active" : ""}`} onClick={() => setRole(r.key)} aria-pressed={role === r.key}>
                  <strong>{r.title}</strong>
                  <span className="small muted">{r.body}</span>
                </button>
              ))}
            </div>
            <h3 className="soon-head">More roles</h3>
            <div className="soon-list">
              {SOON.map((s) => (
                <span key={s} className="choice disabled" aria-disabled data-tip="Coming in a later update">
                  <strong>{s}</strong>
                  <span className="tag">Coming soon</span>
                </span>
              ))}
            </div>
          </>
        )}

        {step === 2 && (
          <>
            <h2>About you</h2>
            <div className="profile-form">
              <div className="avatar-col">
                <Face look={{ ...profile.look, build: "athletic" }} size={140} />
                <button className="secondary small" onClick={() => setProfile({ ...profile, look: shuffleLook() })}>
                  Shuffle face
                </button>
                <label className="field">
                  <span>Skin tone</span>
                  <input type="range" min={1} max={6} value={profile.look.skin_tone} onChange={(e) => setProfile({ ...profile, look: { ...profile.look, skin_tone: Number(e.target.value) } })} />
                </label>
                <label className="field">
                  <span>Hair</span>
                  <select value={profile.look.hair_style} onChange={(e) => setProfile({ ...profile, look: { ...profile.look, hair_style: e.target.value } })}>
                    {HAIR_STYLES.map((h) => (
                      <option key={h}>{h}</option>
                    ))}
                  </select>
                </label>
                <label className="field">
                  <span>Hair colour</span>
                  <select value={profile.look.hair_colour} onChange={(e) => setProfile({ ...profile, look: { ...profile.look, hair_colour: e.target.value } })}>
                    {HAIR_COLOURS.map((h) => (
                      <option key={h}>{h}</option>
                    ))}
                  </select>
                </label>
              </div>
              <div className="fields-col">
                <div className="field-row">
                  <label className="field">
                    <span>First name</span>
                    <input autoFocus maxLength={40} value={profile.first_name} onChange={(e) => setProfile({ ...profile, first_name: e.target.value })} />
                  </label>
                  <label className="field">
                    <span>Last name</span>
                    <input maxLength={40} value={profile.last_name} onChange={(e) => setProfile({ ...profile, last_name: e.target.value })} />
                  </label>
                </div>
                <div className="field-row">
                  <label className="field">
                    <span>Date of birth</span>
                    <input type="date" value={profile.birth_date ?? ""} onChange={(e) => setProfile({ ...profile, birth_date: e.target.value || null })} />
                  </label>
                  <label className="field">
                    <span>Gender</span>
                    <select value={profile.gender} onChange={(e) => setProfile({ ...profile, gender: e.target.value as Gender })}>
                      {GENDERS.map(([k, t]) => (
                        <option key={k} value={k}>
                          {t}
                        </option>
                      ))}
                    </select>
                  </label>
                  {age(profile.birth_date, today) !== null && <span className="small muted age">Age {age(profile.birth_date, today)} when the game starts</span>}
                </div>
                <div className="field-row">
                  <label className="field">
                    <span>Place of birth: city or town</span>
                    <input maxLength={60} placeholder="For example Leeds" value={profile.birth_city} onChange={(e) => setProfile({ ...profile, birth_city: e.target.value })} />
                  </label>
                  <label className="field">
                    <span>Country</span>
                    <input list="intro-countries" maxLength={60} value={profile.birth_country} onChange={(e) => setProfile({ ...profile, birth_country: e.target.value })} />
                  </label>
                  <label className="field">
                    <span>Nationality</span>
                    <input list="intro-countries" maxLength={60} placeholder={profile.birth_country || "Same as birth"} value={profile.nationality} onChange={(e) => setProfile({ ...profile, nationality: e.target.value })} />
                  </label>
                  <datalist id="intro-countries">
                    {COUNTRIES.map((c) => (
                      <option key={c} value={c} />
                    ))}
                  </datalist>
                </div>
                <h3>Background</h3>
                <div className="choice-grid two">
                  {BACKGROUNDS.map((b) => (
                    <button key={b.key} className={`choice ${profile.background === b.key ? "active" : ""}`} onClick={() => setProfile({ ...profile, background: b.key as Background })} aria-pressed={profile.background === b.key}>
                      <strong>{b.title}</strong>
                      <span className="small muted">{b.body}</span>
                    </button>
                  ))}
                </div>
                <p className="small muted">Your background sets your starting reputation and savings. More effects come later.</p>
              </div>
            </div>
          </>
        )}

        {step === 3 && (
          <>
            <h2>Active leagues</h2>
            <p>
              Active leagues are fully simulated, with every club's transfers, scouting and stats run in full detail. Other leagues still play every
              match in the background, more lightly.
            </p>
            <p className="small muted">
              Fewer active leagues run faster. Recommended: the leagues of the country you will play in. Your own club's league is always active.
            </p>
            <div className="row tight">
              <button className="secondary small" onClick={() => setActive(new Set(leagues.filter((l) => l.default_on).map((l) => l.id)))}>
                Recommended
              </button>
              <button className="secondary small" onClick={() => setActive(new Set(leagues.map((l) => l.id)))}>
                All leagues
              </button>
            </div>
            <div className="nation-grid">
              {nations.map((n) => {
                const ids = n.rows.map((r) => r.id);
                const on = ids.filter((id) => active.has(id)).length;
                return (
                  <div key={n.code} className="card nation-card">
                    <label className="check nation-head">
                      <input
                        type="checkbox"
                        checked={on === ids.length}
                        ref={(el) => el && (el.indeterminate = on > 0 && on < ids.length)}
                        onChange={(e) => toggle(ids, e.target.checked)}
                      />
                      <strong>{n.name}</strong>
                      {n.rows.some((r) => r.default_on) && <span className="tag">Recommended</span>}
                    </label>
                    <ul className="plain">
                      {n.rows.map((l) => (
                        <li key={l.id}>
                          <label className="check">
                            <input type="checkbox" checked={active.has(l.id)} onChange={(e) => toggle([l.id], e.target.checked)} />
                            <span>
                              {l.name}
                              <span className="small muted">
                                {" "}
                                · {l.clubs} clubs{l.playable ? "" : " · cannot be managed"}
                              </span>
                            </span>
                          </label>
                        </li>
                      ))}
                    </ul>
                  </div>
                );
              })}
            </div>
            <div className="meter-line">
              <span className="small">
                {activeRows.length} of {leagues.length} leagues active · {activePlayers.toLocaleString()} of {allPlayers.toLocaleString()} players simulated in full
              </span>
              <span className="track">
                <span className="fill" style={{ width: `${allPlayers ? (100 * activePlayers) / allPlayers : 0}%` }} />
              </span>
            </div>
            {!playableOn && <p className="error small">Pick at least one league whose clubs can be managed.</p>}
          </>
        )}

        {step === 4 && (
          <>
            <div className="row spread">
              <h2>Choose your club</h2>
              <button
                className="secondary"
                disabled={shown.length === 0}
                onClick={() => {
                  const pickOne = shown[Math.floor(Math.random() * shown.length)];
                  if (pickOne) setClub(pickOne.id);
                }}
              >
                Surprise me
              </button>
            </div>
            <div className="row tight wrap club-filters">
              <select value={league} onChange={(e) => setLeague(e.target.value === "all" ? "all" : Number(e.target.value))} aria-label="League">
                <option value="all">All active leagues</option>
                {activeRows
                  .filter((l) => l.playable)
                  .map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.name} ({l.nation_name})
                    </option>
                  ))}
              </select>
              <input placeholder="Search clubs or towns" value={query} onChange={(e) => setQuery(e.target.value)} />
              <select value={sort} onChange={(e) => setSort(e.target.value as typeof sort)} aria-label="Sort">
                <option value="reputation">Biggest first</option>
                <option value="strength">Strongest squad</option>
                <option value="budget">Biggest budget</option>
                <option value="name">Name</option>
              </select>
              <span className="small muted">{shown.length} clubs</span>
            </div>
            <div className="club-pick">
              <ul className="club-list">
                {shown.map((c) => (
                  <li key={c.id}>
                    <button className={`club-row ${club === c.id ? "active" : ""}`} onClick={() => setClub(c.id)} aria-pressed={club === c.id}>
                      <Crest seed={c.kit.crest} primary={c.kit.primary} secondary={c.kit.secondary} code={c.kit.code} size={28} />
                      <span className="grow">
                        <strong>{c.name}</strong>
                        <small className="muted">
                          {c.competition} · expected {ordinal(c.expected_position)}
                        </small>
                      </span>
                      <small className="muted">{owner ? money(c.price) : money(c.transfer_budget)}</small>
                    </button>
                  </li>
                ))}
              </ul>
              <div className="club-card card">
                {chosen ? (
                  <>
                    <div className="row tight">
                      <Crest seed={chosen.kit.crest} primary={chosen.kit.primary} secondary={chosen.kit.secondary} code={chosen.kit.code} size={56} />
                      <div>
                        <h3>{chosen.name}</h3>
                        <p className="small muted">
                          {chosen.town}, {chosen.nation_name} · {chosen.competition}
                        </p>
                      </div>
                    </div>
                    <dl className="facts">
                      <dt>The board expects</dt>
                      <dd>
                        {chosen.expectation} ({ordinal(chosen.expected_position)} of {chosen.league_size})
                      </dd>
                      <dt>Squad strength</dt>
                      <dd>
                        <span className="track inline">
                          <span className="fill" style={{ width: `${chosen.squad_strength}%` }} />
                        </span>{" "}
                        {chosen.squad_strength}
                      </dd>
                      <dt>Squad value</dt>
                      <dd>{money(chosen.squad_value)}</dd>
                      <dt>Transfer budget</dt>
                      <dd>{money(chosen.transfer_budget)}</dd>
                      <dt>Wage budget</dt>
                      <dd>{money(chosen.wage_budget)} a week</dd>
                      <dt>Stadium</dt>
                      <dd>
                        {chosen.stadium}, {chosen.capacity.toLocaleString()} seats
                      </dd>
                      <dt>Reputation</dt>
                      <dd>{chosen.reputation} / 100</dd>
                      {owner && (
                        <>
                          <dt>Bank balance</dt>
                          <dd className={chosen.balance < 0 ? "negative" : ""}>{money(chosen.balance)}</dd>
                          <dt>Your money for the club</dt>
                          <dd>{money(chosen.owner_wealth)}</dd>
                          <dt>Price to buy (estimate)</dt>
                          <dd>{money(chosen.price)}</dd>
                        </>
                      )}
                    </dl>
                  </>
                ) : (
                  <p className="muted">Pick a club to see the board's expectations, the budget, the stadium and the squad.</p>
                )}
              </div>
            </div>
          </>
        )}

        {step === 5 && (
          <>
            <h2>AI conversations</h2>
            <p className="muted">
              Players, staff, agents and reporters can answer in their own words with an AI model. The game's rules still decide what happens; the AI
              only words the reply. The game is fully playable without it.
            </p>
            <AiSetup name={fullName || undefined} onDone={next} onBack={back} />
          </>
        )}

        {step === 6 && world && (
          <>
            <h2>Ready to start</h2>
            <div className="summary-grid">
              <div className="card">
                <h3>
                  You <button className="link small" onClick={() => setStep(2)}>Edit</button>
                </h3>
                <div className="row tight">
                  <Face look={{ ...profile.look, build: "athletic" }} size={64} shirt={chosen?.kit.primary} collar={chosen?.kit.secondary} />
                  <div>
                    <strong>{fullName}</strong>
                    <p className="small muted">
                      {age(profile.birth_date, today) !== null && `${age(profile.birth_date, today)} · `}
                      {[profile.birth_city, profile.birth_country].filter(Boolean).join(", ")}
                      <br />
                      {BACKGROUNDS.find((b) => b.key === profile.background)?.title}
                    </p>
                  </div>
                </div>
              </div>
              <div className="card">
                <h3>
                  Role and club <button className="link small" onClick={() => setStep(4)}>Edit</button>
                </h3>
                {chosen && (
                  <div className="row tight">
                    <Crest seed={chosen.kit.crest} primary={chosen.kit.primary} secondary={chosen.kit.secondary} code={chosen.kit.code} size={40} />
                    <div>
                      <strong>{ROLES.find((r) => r.key === role)?.title}</strong> of <strong>{chosen.name}</strong>
                      <p className="small muted">
                        {chosen.competition}. The board expects: {chosen.expectation.toLowerCase()}.
                      </p>
                    </div>
                  </div>
                )}
              </div>
              <div className="card">
                <h3>
                  World <button className="link small" onClick={() => setStep(0)}>Edit</button>
                </h3>
                <p className="small">
                  Seed {world.seed} · starts {niceDate(world.start_date)}
                  <br />
                  {activeRows.length} active leagues ({activeRows.map((l) => l.name).slice(0, 4).join(", ")}
                  {activeRows.length > 4 ? "…" : ""})
                </p>
              </div>
              <div className="card">
                <h3>
                  AI <button className="link small" onClick={() => setStep(5)}>Edit</button>
                </h3>
                <AiSummary />
              </div>
            </div>
          </>
        )}
      </section>

      {error && <p className="error">{error}</p>}
      {step !== 5 && (
        <footer className="row spread wizard-foot">
          <button className="secondary" onClick={back} disabled={busy !== null}>
            {step === 0 ? "Cancel" : "Back"}
          </button>
          <span className="row tight">
            {busy && <span className="small muted">{busy}</span>}
            {step === 0 ? (
              <button onClick={buildWorld} disabled={busy !== null || !seedValid}>
                {db === "pack" ? "Choose file…" : world && builtFrom === dbKey ? "Next" : "Build world"}
              </button>
            ) : step === 6 ? (
              <button onClick={start} disabled={!chosen}>
                Start career
              </button>
            ) : (
              <button onClick={next} disabled={!canNext} data-tip={step === 2 && profileError ? profileError : undefined}>
                Next
              </button>
            )}
          </span>
        </footer>
      )}
    </main>
  );
}

function AiSummary() {
  const [text, setText] = useState("…");
  useEffect(() => {
    api
      .aiSettings()
      .then((s) => {
        const c = s.config;
        const p = s.catalogue.providers.find((x) => x.id === c.provider);
        setText(c.mode === "off" ? "No AI: classic written lines." : c.mode === "local" ? `Built-in engine, ${c.local_model ?? "model to pick"}.` : `${p?.name ?? c.provider}, ${c.quick_model}.`);
      })
      .catch(() => setText("Unknown"));
  }, []);
  return <p className="small">{text}</p>;
}
