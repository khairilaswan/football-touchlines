import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, money, niceDate, ordinal } from "../api";
import type { CareerHeader, Id, Seat, WorldSummary } from "../types";
import Crest from "../components/Crest";
import Face from "../components/Face";
import Kit from "../components/Kit";
import Icon from "../ui/icons";
import AiSetup from "./AiSetup";
import { introApi } from "./api";
import type { Background, ClubChoice, Gender, LeagueChoice, Profile } from "./types";
import { BACKGROUNDS } from "./types";
import {
  DEFAULT_WORLD_DB,
  WORLD_CHOICES,
  worldBusyLabel,
  worldSummaryHeadline,
  type DbKind,
} from "./worldOptions";
import {
  DEFAULT_EARLY_ACCESS_ROLE,
  EARLY_ACCESS_ROLES,
  roleToSeat,
  selectRole,
  type RoleKey,
} from "./roleOptions";
import {
  CHALLENGE_PRESETS,
  applyLeaguePreset,
  calculateAge,
  canAdvanceStep,
  computeSimLoad,
  filterAndSortClubs,
  validateProfile,
  type ChallengePreset,
  type ClubSort,
  type LeaguePreset,
} from "./wizardLogic";
import "./intro.css";

const WIZARD_STEPS = [
  { id: "club", label: "Club & World", sub: "Pick your dugout" },
  { id: "profile", label: "Manager Profile", sub: "Identity & role" },
  { id: "sign", label: "Leagues, AI & Sign", sub: "Final terms" },
] as const;

const SOON_ROLES = [
  "Director of football",
  "First-team coach",
  "Chief scout",
  "Head physio",
  "Performance analyst",
  "Footballer",
  "Agent",
  "Journalist",
];

const GENDERS: [Gender, string][] = [
  ["male", "Man"],
  ["female", "Woman"],
  ["non_binary", "Non-binary"],
  ["unsaid", "Prefer not to say"],
];

const HAIR_STYLES = [
  "Short crop", "Buzz cut", "Crew cut", "Side parting", "Quiff", "Curly top", "Fade", "Shaved",
  "Messy fringe", "Afro", "Locs", "Twists", "Braids", "Receding", "Slicked back", "Long tied back", "Man bun",
];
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

/** Streamlined 3-step Contract Signing wizard with live Manager Contract Dossier. */
export default function NewGameWizard({
  onCancel,
  onStarted,
}: {
  onCancel: () => void;
  onStarted: (h: CareerHeader, summary: WorldSummary, tour: boolean) => void;
}) {
  const [step, setStep] = useState(0);
  const [maxStep, setMaxStep] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  // World & leagues
  const [db, setDb] = useState<DbKind>(DEFAULT_WORLD_DB);
  const [seed, setSeed] = useState("");
  const [world, setWorld] = useState<WorldSummary | null>(null);
  const [builtFrom, setBuiltFrom] = useState<string | null>(null);
  const [leagues, setLeagues] = useState<LeagueChoice[]>([]);
  const [active, setActive] = useState<Set<Id>>(new Set());

  // Club browser
  const [clubs, setClubs] = useState<ClubChoice[]>([]);
  const [club, setClub] = useState<Id | null>(null);
  const [leagueFilter, setLeagueFilter] = useState<Id | "all">("all");
  const [challenge, setChallenge] = useState<ChallengePreset>("all");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<ClubSort>("reputation");

  // Manager profile & Early Access role
  const [role, setRole] = useState<RoleKey>(DEFAULT_EARLY_ACCESS_ROLE);
  const [profile, setProfile] = useState<Profile>(() => blankProfile(null));

  // AI settings bridge for Step 3
  const aiSaveRef = useRef<(() => Promise<boolean>) | null>(null);
  const [aiSummary, setAiSummary] = useState<string>("Configured in Step 3");

  // Loading & tour
  const [phase, setPhase] = useState<"wizard" | "loading" | "tour">("wizard");
  const [tip, setTip] = useState(0);
  const [started, setStarted] = useState<CareerHeader | null>(null);

  const today = world?.start_date ?? null;
  const chosen = clubs.find((c) => c.id === club) ?? null;

  const loadWorldSource = useCallback(
    async (kind: DbKind, seedInput?: string) => {
      const targetSeed = seedInput ?? seed;
      const targetKey = kind === "seed" ? `seed-${targetSeed}` : kind;
      if (kind !== "pack" && world && builtFrom === targetKey) return;

      setBusy(worldBusyLabel(kind));
      setError(null);
      try {
        let summary: WorldSummary;
        if (kind === "main") {
          summary = await api.loadMainDatabase();
        } else if (kind === "pack") {
          const r = await api.importPack();
          if (!r) throw new Error("No file chosen.");
          summary = r.summary;
        } else {
          const num = Number(targetSeed);
          if (targetSeed.trim() === "" || !Number.isInteger(num)) {
            throw new Error("Enter a valid numeric world seed.");
          }
          summary = await api.generateWorld(num);
        }
        const ls = await introApi.leagues();
        const defaultActive = applyLeaguePreset(ls, "recommended");
        setWorld(summary);
        setBuiltFrom(targetKey);
        setLeagues(ls);
        setActive(defaultActive);
        setLeagueFilter("all");
        setChallenge("all");
        setClub(null);
        setProfile((p) => (p.first_name ? p : { ...blankProfile(summary.start_date), look: p.look }));
      } catch (e) {
        setError(String(e));
      } finally {
        setBusy(null);
      }
    },
    [builtFrom, seed, world],
  );

  // Auto-load the main 2026/27 database immediately on entry so players land straight in club selection.
  useEffect(() => {
    void loadWorldSource("main");
    api
      .aiSettings()
      .then((s) => {
        const c = s.config;
        const p = s.catalogue.providers.find((x) => x.id === c.provider);
        setAiSummary(
          c.mode === "off"
            ? "Classic written lines (no AI)"
            : c.mode === "local"
              ? `Local built-in (${c.local_model ?? "model"})`
              : `${p?.name ?? c.provider} · ${c.quick_model}`,
        );
      })
      .catch(() => setAiSummary("Classic written lines"));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // Load clubs for all playable leagues in Step 1 so the player can pick any playable club freely;
  // picking a club automatically activates its league.
  const playableLeagueIds = useMemo(
    () => leagues.filter((l) => l.playable).map((l) => l.id),
    [leagues],
  );

  useEffect(() => {
    if (!world || playableLeagueIds.length === 0) return;
    introApi
      .clubs(playableLeagueIds)
      .then((list) => {
        setClubs(list);
        setClub((prev) => {
          if (prev !== null && list.some((x) => x.id === prev)) return prev;
          return list[0]?.id ?? null;
        });
      })
      .catch((e) => setError(String(e)));
  }, [world, playableLeagueIds]);

  // Ensure the selected club's league is always active.
  useEffect(() => {
    if (!chosen) return;
    setActive((prev) => {
      if (prev.has(chosen.competition_id)) return prev;
      const next = new Set(prev);
      next.add(chosen.competition_id);
      return next;
    });
  }, [chosen]);

  useEffect(() => {
    if (phase !== "loading") return;
    const t = window.setInterval(() => setTip((n) => (n + 1) % TIPS.length), 3500);
    return () => window.clearInterval(t);
  }, [phase]);

  const nations = useMemo(() => {
    const out: { code: string; name: string; rows: LeagueChoice[] }[] = [];
    for (const l of leagues) {
      let n = out.find((x) => x.code === l.nation);
      if (!n) out.push((n = { code: l.nation, name: l.nation_name, rows: [] }));
      n.rows.push(l);
    }
    return out;
  }, [leagues]);

  const activeRows = useMemo(() => leagues.filter((l) => active.has(l.id)), [leagues, active]);
  const simLoad = useMemo(() => computeSimLoad(activeRows, leagues), [activeRows, leagues]);
  const playableOn = activeRows.some((l) => l.playable);

  const toggleLeagues = (ids: Id[], on: boolean) =>
    setActive((s) => {
      const next = new Set(s);
      for (const id of ids) {
        if (!on && chosen && id === chosen.competition_id) continue;
        if (on) next.add(id);
        else next.delete(id);
      }
      return next;
    });

  const shownClubs = useMemo(
    () => filterAndSortClubs(clubs, { league: leagueFilter, query, challenge, sort }),
    [clubs, leagueFilter, query, challenge, sort],
  );

  const profileError = useMemo(() => validateProfile(profile, today), [profile, today]);
  const managerAge = calculateAge(profile.birth_date, today);
  const fullName = `${profile.first_name.trim()} ${profile.last_name.trim()}`.trim();
  const seat = (): Seat => roleToSeat(role);

  const validationState = {
    hasWorld: Boolean(world),
    hasClub: chosen !== null,
    profileError,
    hasPlayableLeague: playableOn,
  };

  const stepCheck = canAdvanceStep(step, validationState);
  const canSignContract = canAdvanceStep(2, validationState).valid;
  const stepDone = [
    Boolean(world && chosen),
    profileError === null,
    playableOn && maxStep >= 2,
  ];

  const goToStep = (nextStep: number) => {
    setError(null);
    setStep(nextStep);
    setMaxStep((m) => Math.max(m, nextStep));
    window.scrollTo({ top: 0, behavior: "instant" as ScrollBehavior });
  };

  const handleDbSwitch = (kind: DbKind) => {
    setDb(kind);
    setError(null);
    if (kind === "main") {
      void loadWorldSource("main");
    }
  };

  const handleAiSaveReady = useCallback((saveFn: () => Promise<boolean>, summary: string) => {
    aiSaveRef.current = saveFn;
    setAiSummary(summary);
  }, []);

  const signContract = async () => {
    if (!chosen || !world || !canSignContract) return;
    setError(null);
    if (aiSaveRef.current) {
      const saved = await aiSaveRef.current();
      if (!saved) return;
    }
    setPhase("loading");
    try {
      const p: Profile = { ...profile, nationality: profile.nationality.trim() || profile.birth_country };
      const finalActive = new Set(active);
      finalActive.add(chosen.competition_id);
      const [h] = await Promise.all([
        introApi.start(chosen.id, seat(), p, [...finalActive]),
        new Promise((r) => window.setTimeout(r, 2200)),
      ]);
      setStarted(h);
      setPhase("tour");
    } catch (e) {
      setError(String(e));
      setPhase("wizard");
    }
  };

  if (phase === "loading" || (phase === "tour" && started)) {
    return (
      <main className="stage-screen stage-loading" data-screen={phase === "loading" ? "career-loading" : "career-welcome"}>
        <div className="stage-bg" aria-hidden="true">
          <img src="/v2/stadium.jpg" alt="" className="stage-photo is-active" />
          <div className="stage-scrim stage-scrim-dense" />
        </div>
        <div className="loading-card">
          {phase === "loading" ? (
            <>
              {chosen && (
                <Crest
                  seed={chosen.kit.crest}
                  primary={chosen.kit.primary}
                  secondary={chosen.kit.secondary}
                  code={chosen.kit.code}
                  size={96}
                />
              )}
              <div className="stage-kicker">
                <span>Contract Signed</span>
                <span aria-hidden="true">·</span>
                <span>{chosen?.name}</span>
              </div>
              <h1>Setting up your first season</h1>
              <p className="stage-lead">Drawing fixtures, briefing the backroom staff and preparing your inbox…</p>
              <div className="spinner" aria-hidden="true" />
              <p className="tip" key={tip}>
                <strong>Touchline tip.</strong> {TIPS[tip]}
              </p>
            </>
          ) : (
            started &&
            world && (
              <>
                <Face
                  look={{ ...profile.look, build: "athletic" }}
                  size={112}
                  shirt={chosen?.kit.primary}
                  collar={chosen?.kit.secondary}
                />
                <div className="stage-kicker">
                  <span>First Day at the Club</span>
                  <span aria-hidden="true">·</span>
                  <span>{started.club}</span>
                </div>
                <h1>Welcome to {started.club}, {profile.first_name}</h1>
                <p className="stage-lead">
                  Your assistant is waiting outside your office to walk you through your first morning. It takes a minute.
                </p>
                <div className="row tight">
                  <button type="button" onClick={() => onStarted(started, world, true)}>
                    Show me around
                  </button>
                  <button type="button" className="secondary" onClick={() => onStarted(started, world, false)}>
                    Skip the tour
                  </button>
                </div>
              </>
            )
          )}
        </div>
      </main>
    );
  }

  const back = () => {
    setError(null);
    if (step === 0) onCancel();
    else goToStep(step - 1);
  };

  const next = () => {
    if (!stepCheck.valid) return;
    goToStep(Math.min(2, step + 1));
  };

  const seedValid = seed.trim() !== "" && Number.isInteger(Number(seed));

  return (
    <main className="wizard-screen" data-screen="contract-wizard">
      <header className="wizard-banner">
        <div className="wizard-banner-bg" aria-hidden="true">
          <img src="/v2/office.jpg" alt="" />
          <div className="wizard-banner-scrim" />
        </div>
        <div className="wizard-banner-inner">
          <div className="wizard-banner-top">
            <button type="button" className="stage-back-btn" disabled={busy !== null} onClick={onCancel}>
              ← Title screen
            </button>
            <div className="wizard-banner-title">
              <div className="stage-kicker">
                <span>New Career</span>
                <span aria-hidden="true">·</span>
                <span>Early Access Manager</span>
              </div>
              <h1>Contract Signing</h1>
            </div>
          </div>

          <nav className="wizard-stepper" aria-label="Contract steps">
            {WIZARD_STEPS.map((s, idx) => {
              const isCurrent = idx === step;
              const isDone = stepDone[idx] && idx !== step;
              const canJump = busy === null && (idx === 0 || (idx === 1 && Boolean(world && chosen)) || (idx === 2 && Boolean(world && chosen)));
              return (
                <button
                  key={s.id}
                  type="button"
                  className={`wizard-step ${isCurrent ? "is-current" : ""} ${isDone ? "is-done" : ""}`}
                  aria-current={isCurrent ? "step" : undefined}
                  disabled={!canJump}
                  onClick={() => goToStep(idx)}
                >
                  <span className="wizard-step-num">{isDone ? "✓" : idx + 1}</span>
                  <span className="wizard-step-text">
                    <strong>{s.label}</strong>
                    <small>{s.sub}</small>
                  </span>
                </button>
              );
            })}
          </nav>
        </div>
      </header>

      <div className="wizard-workspace">
        <section className="wizard-main" aria-label={WIZARD_STEPS[step].label}>
          {step === 0 && (
            <div className="wizard-section">
              <div className="world-source-bar">
                <div className="world-source-head">
                  <div>
                    <h2>1. Choose your club</h2>
                    <p className="muted small">
                      {world
                        ? `${worldSummaryHeadline(db, world.seed, niceDate(world.start_date))} · ${world.clubs.toLocaleString()} clubs · ${world.players.toLocaleString()} players`
                        : busy || "Preparing the 2026/27 football world…"}
                    </p>
                  </div>
                  <div className="world-source-seg" role="group" aria-label="World database source">
                    {WORLD_CHOICES.map((opt) => (
                      <button
                        key={opt.key}
                        type="button"
                        className={`seg-btn ${db === opt.key ? "is-active" : ""}`}
                        aria-pressed={db === opt.key}
                        disabled={busy !== null}
                        onClick={() => handleDbSwitch(opt.key)}
                      >
                        {opt.key === "main" ? "2026/27 DB" : opt.key === "seed" ? "Custom seed" : "World pack"}
                      </button>
                    ))}
                  </div>
                </div>

                {db === "seed" && (
                  <div className="world-source-inline">
                    <label className="field grow">
                      <span className="small muted">Fictional world seed</span>
                      <input
                        placeholder="Enter a number, e.g. 2026"
                        inputMode="numeric"
                        value={seed}
                        onChange={(e) => setSeed(e.target.value.replace(/[^0-9]/g, ""))}
                      />
                    </label>
                    <button
                      type="button"
                      disabled={busy !== null || !seedValid}
                      onClick={() => void loadWorldSource("seed", seed)}
                    >
                      {busy ? "Building…" : "Build world"}
                    </button>
                  </div>
                )}

                {db === "pack" && (
                  <div className="world-source-inline">
                    <span className="small muted">Load a custom <code>.json</code> or <code>.rar</code> database exported from the editor.</span>
                    <button
                      type="button"
                      disabled={busy !== null}
                      onClick={() => void loadWorldSource("pack")}
                    >
                      {busy ? "Importing…" : "Choose pack file…"}
                    </button>
                  </div>
                )}
              </div>

              <div className="challenge-strip" role="group" aria-label="Challenge presets">
                {CHALLENGE_PRESETS.map((p) => (
                  <button
                    key={p.key}
                    type="button"
                    className={`challenge-btn ${challenge === p.key ? "is-active" : ""}`}
                    aria-pressed={challenge === p.key}
                    title={p.hint}
                    onClick={() => setChallenge(p.key)}
                  >
                    {p.label}
                  </button>
                ))}
                <button
                  type="button"
                  className="secondary small surprise-btn"
                  disabled={shownClubs.length === 0}
                  onClick={() => {
                    const pickOne = shownClubs[Math.floor(Math.random() * shownClubs.length)];
                    if (pickOne) setClub(pickOne.id);
                  }}
                >
                  Surprise me
                </button>
              </div>

              <div className="club-filter-bar">
                <select
                  value={leagueFilter}
                  onChange={(e) => setLeagueFilter(e.target.value === "all" ? "all" : Number(e.target.value))}
                  aria-label="Filter by league"
                >
                  <option value="all">All playable leagues</option>
                  {leagues
                    .filter((l) => l.playable)
                    .map((l) => (
                      <option key={l.id} value={l.id}>
                        {l.name} ({l.nation_name})
                      </option>
                    ))}
                </select>
                <input
                  type="search"
                  aria-label="Search clubs or towns"
                  placeholder="Search clubs, towns or leagues…"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
                <select value={sort} onChange={(e) => setSort(e.target.value as ClubSort)} aria-label="Sort clubs">
                  <option value="reputation">Biggest reputation</option>
                  <option value="strength">Strongest squad</option>
                  <option value="budget">Biggest budget</option>
                  <option value="name">Club name A–Z</option>
                </select>
                <span className="small muted club-count">{shownClubs.length} clubs</span>
              </div>

              {busy && clubs.length === 0 ? (
                <div className="wizard-empty-card">
                  <div className="spinner" aria-hidden="true" />
                  <p className="muted">{busy}</p>
                </div>
              ) : (
                <div className="club-browser-grid">
                  <ul className="club-list-v2" aria-label="Available clubs">
                    {shownClubs.length === 0 ? (
                      <li className="club-list-empty">
                        <p className="muted small">No clubs match your current filters.</p>
                        <button
                          type="button"
                          className="secondary small"
                          onClick={() => {
                            setLeagueFilter("all");
                            setChallenge("all");
                            setQuery("");
                          }}
                        >
                          Reset filters
                        </button>
                      </li>
                    ) : (
                      shownClubs.map((c) => {
                        const isSelected = club === c.id;
                        return (
                          <li key={c.id}>
                            <button
                              type="button"
                              className={`club-row-v2 ${isSelected ? "is-selected" : ""}`}
                              aria-pressed={isSelected}
                              onClick={() => setClub(c.id)}
                            >
                              <Crest
                                seed={c.kit.crest}
                                primary={c.kit.primary}
                                secondary={c.kit.secondary}
                                code={c.kit.code}
                                size={30}
                              />
                              <span className="club-row-info">
                                <strong>{c.name}</strong>
                                <small className="muted">
                                  {c.competition} · Forecast {ordinal(c.expected_position)}
                                </small>
                              </span>
                              <span className="club-row-nums">
                                <strong className="num">{money(c.transfer_budget)}</strong>
                                <small className="muted num">OVR {c.squad_strength}</small>
                              </span>
                            </button>
                          </li>
                        );
                      })
                    )}
                  </ul>

                  <div className="club-dossier-card">
                    {chosen ? (
                      <>
                        <div className="club-dossier-head">
                          <div className="club-dossier-marks">
                            <Crest
                              seed={chosen.kit.crest}
                              primary={chosen.kit.primary}
                              secondary={chosen.kit.secondary}
                              code={chosen.kit.code}
                              size={54}
                            />
                            <Kit
                              primary={chosen.kit.primary}
                              secondary={chosen.kit.secondary}
                              pattern={chosen.kit.pattern}
                              size={44}
                            />
                          </div>
                          <div>
                            <span className="dossier-kicker">
                              {chosen.competition} · {chosen.nation_name}
                            </span>
                            <h3>{chosen.name}</h3>
                            <p className="small muted">
                              {chosen.stadium} ({chosen.capacity.toLocaleString()} seats) · {chosen.town}
                            </p>
                          </div>
                        </div>

                        <div className="club-expectation-box">
                          <span className="dossier-kicker">Board expectation</span>
                          <strong>
                            {chosen.expectation} · Forecast {ordinal(chosen.expected_position)} of {chosen.league_size}
                          </strong>
                        </div>

                        <dl className="club-dossier-metrics">
                          <div>
                            <dt>Squad strength</dt>
                            <dd className="num">
                              <span className="track inline">
                                <span className="fill" style={{ width: `${chosen.squad_strength}%` }} />
                              </span>{" "}
                              {chosen.squad_strength}/100
                            </dd>
                          </div>
                          <div>
                            <dt>Club reputation</dt>
                            <dd className="num">{chosen.reputation}/100</dd>
                          </div>
                          <div>
                            <dt>Transfer budget</dt>
                            <dd className="num">{money(chosen.transfer_budget)}</dd>
                          </div>
                          <div>
                            <dt>Wage budget</dt>
                            <dd className="num">{money(chosen.wage_budget)}/wk</dd>
                          </div>
                          <div>
                            <dt>Squad value</dt>
                            <dd className="num">{money(chosen.squad_value)}</dd>
                          </div>
                          <div>
                            <dt>Club balance</dt>
                            <dd className={`num ${chosen.balance < 0 ? "negative" : ""}`}>{money(chosen.balance)}</dd>
                          </div>
                        </dl>
                      </>
                    ) : (
                      <div className="wizard-empty-card">
                        <p className="muted">Pick a club to inspect the squad, finances, stadium and board expectations.</p>
                      </div>
                    )}
                  </div>
                </div>
              )}
            </div>
          )}

          {step === 1 && (
            <div className="wizard-section">
              <div className="section-intro">
                <h2>2. Manager profile &amp; role</h2>
                <p className="muted small">Create the face and background the dressing room, board and press will know you by.</p>
              </div>

              <div className="profile-studio-card">
                <div className="profile-form">
                  <div className="avatar-col">
                    <div className="avatar-stage">
                      <Face
                        look={{ ...profile.look, build: "athletic" }}
                        size={136}
                        shirt={chosen?.kit.primary}
                        collar={chosen?.kit.secondary}
                      />
                    </div>
                    <button
                      type="button"
                      className="secondary small"
                      onClick={() => setProfile({ ...profile, look: shuffleLook() })}
                    >
                      Shuffle appearance
                    </button>
                    <label className="field">
                      <span>Skin tone</span>
                      <input
                        type="range"
                        min={1}
                        max={6}
                        value={profile.look.skin_tone}
                        onChange={(e) => setProfile({ ...profile, look: { ...profile.look, skin_tone: Number(e.target.value) } })}
                      />
                    </label>
                    <label className="field">
                      <span>Hair style</span>
                      <select
                        value={profile.look.hair_style}
                        onChange={(e) => setProfile({ ...profile, look: { ...profile.look, hair_style: e.target.value } })}
                      >
                        {HAIR_STYLES.map((h) => (
                          <option key={h}>{h}</option>
                        ))}
                      </select>
                    </label>
                    <label className="field">
                      <span>Hair colour</span>
                      <select
                        value={profile.look.hair_colour}
                        onChange={(e) => setProfile({ ...profile, look: { ...profile.look, hair_colour: e.target.value } })}
                      >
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
                        <input
                          autoFocus
                          maxLength={40}
                          placeholder="e.g. Alex"
                          value={profile.first_name}
                          onChange={(e) => setProfile({ ...profile, first_name: e.target.value })}
                        />
                      </label>
                      <label className="field">
                        <span>Last name</span>
                        <input
                          maxLength={40}
                          placeholder="e.g. Morgan"
                          value={profile.last_name}
                          onChange={(e) => setProfile({ ...profile, last_name: e.target.value })}
                        />
                      </label>
                    </div>

                    <div className="field-row">
                      <label className="field">
                        <span>Date of birth</span>
                        <input
                          type="date"
                          value={profile.birth_date ?? ""}
                          onChange={(e) => setProfile({ ...profile, birth_date: e.target.value || null })}
                        />
                      </label>
                      <label className="field">
                        <span>Gender</span>
                        <select
                          value={profile.gender}
                          onChange={(e) => setProfile({ ...profile, gender: e.target.value as Gender })}
                        >
                          {GENDERS.map(([k, t]) => (
                            <option key={k} value={k}>
                              {t}
                            </option>
                          ))}
                        </select>
                      </label>
                      {managerAge !== null && (
                        <span className="small muted age">Age {managerAge} at kick-off</span>
                      )}
                    </div>

                    <div className="field-row">
                      <label className="field">
                        <span>Birth city or town</span>
                        <input
                          maxLength={60}
                          placeholder="e.g. Leeds"
                          value={profile.birth_city}
                          onChange={(e) => setProfile({ ...profile, birth_city: e.target.value })}
                        />
                      </label>
                      <label className="field">
                        <span>Country</span>
                        <input
                          list="intro-countries"
                          maxLength={60}
                          value={profile.birth_country}
                          onChange={(e) => setProfile({ ...profile, birth_country: e.target.value })}
                        />
                      </label>
                      <label className="field">
                        <span>Nationality</span>
                        <input
                          list="intro-countries"
                          maxLength={60}
                          placeholder={profile.birth_country || "Same as birth"}
                          value={profile.nationality}
                          onChange={(e) => setProfile({ ...profile, nationality: e.target.value })}
                        />
                      </label>
                      <datalist id="intro-countries">
                        {COUNTRIES.map((c) => (
                          <option key={c} value={c} />
                        ))}
                      </datalist>
                    </div>

                    <div className="subsection-head">
                      <h3>Coaching background</h3>
                      <span className="small muted">Sets your starting reputation and how players &amp; board view you</span>
                    </div>
                    <div className="choice-grid two">
                      {BACKGROUNDS.map((b) => (
                        <button
                          key={b.key}
                          type="button"
                          className={`choice ${profile.background === b.key ? "active" : ""}`}
                          onClick={() => setProfile({ ...profile, background: b.key as Background })}
                          aria-pressed={profile.background === b.key}
                        >
                          <strong>{b.title}</strong>
                          <span className="small muted">{b.body}</span>
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              </div>

              <div className="role-panel-card">
                <div className="subsection-head">
                  <h3>Club role · Early Access</h3>
                  <span className="small muted">Only Manager is playable in Early Access — Owner and additional roles unlock in future updates.</span>
                </div>
                <div className="choice-grid three">
                  {EARLY_ACCESS_ROLES.map((r) => {
                    const selected = r.available && role === r.key;
                    return (
                      <button
                        key={r.key}
                        type="button"
                        className={`choice ${selected ? "active" : ""} ${r.available ? "" : "disabled"}`}
                        disabled={!r.available}
                        aria-disabled={!r.available}
                        aria-pressed={selected}
                        data-tip={r.tip}
                        onClick={() => r.available && setRole((cur) => selectRole(cur, r.key))}
                      >
                        <strong>{r.title}</strong>
                        <span className="small muted">{r.body}</span>
                        {!r.available && r.badge && <span className="role-locked-note">{r.badge}</span>}
                      </button>
                    );
                  })}
                </div>
                <div className="soon-strip" aria-label="Upcoming roles">
                  <span className="small muted">More roles coming later:</span>
                  <span className="small muted soon-inline-list">{SOON_ROLES.join(" · ")}</span>
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="wizard-section">
              <div className="section-intro">
                <h2>3. Leagues, AI &amp; final terms</h2>
                <p className="muted small">
                  Tune how deeply the football world simulates and how players, agents and reporters speak to you.
                </p>
              </div>

              <section className="wizard-panel-card">
                <div className="panel-card-head">
                  <div>
                    <h3>Simulation scope</h3>
                    <p className="small muted">
                      Active leagues run full transfers, scouting and detailed stats. Other leagues simulate lightly in the background.
                    </p>
                  </div>
                  <div className="world-source-seg" role="group" aria-label="League presets">
                    {(
                      [
                        ["recommended", "Recommended"],
                        ["top_tiers", "Top tiers"],
                        ["all", "All leagues"],
                      ] as [LeaguePreset, string][]
                    ).map(([preset, label]) => (
                      <button
                        key={preset}
                        type="button"
                        className="seg-btn"
                        onClick={() => setActive(applyLeaguePreset(leagues, preset, chosen?.competition_id))}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="sim-load-bar">
                  <div className="sim-load-meta">
                    <strong>Speed: {simLoad.speedLabel}</strong>
                    <span className="small muted num">
                      {simLoad.activeCount} of {simLoad.totalCount} leagues · {simLoad.activePlayers.toLocaleString()} of {simLoad.totalPlayers.toLocaleString()} players in full detail
                    </span>
                  </div>
                  <span className="track">
                    <span className="fill" style={{ width: `${simLoad.pct}%` }} />
                  </span>
                </div>

                <div className="nation-grid">
                  {nations.map((n) => {
                    const ids = n.rows.map((r) => r.id);
                    const onCount = ids.filter((id) => active.has(id)).length;
                    return (
                      <div key={n.code} className="card nation-card">
                        <label className="check nation-head">
                          <input
                            type="checkbox"
                            checked={onCount === ids.length}
                            ref={(el) => {
                              if (el) el.indeterminate = onCount > 0 && onCount < ids.length;
                            }}
                            onChange={(e) => toggleLeagues(ids, e.target.checked)}
                          />
                          <strong>{n.name}</strong>
                          {n.rows.some((r) => r.default_on) && <span className="small muted">· Recommended</span>}
                        </label>
                        <ul className="plain">
                          {n.rows.map((l) => {
                            const lockedByClub = chosen?.competition_id === l.id;
                            return (
                              <li key={l.id}>
                                <label className="check">
                                  <input
                                    type="checkbox"
                                    checked={active.has(l.id)}
                                    disabled={lockedByClub}
                                    onChange={(e) => toggleLeagues([l.id], e.target.checked)}
                                  />
                                  <span>
                                    {l.name}
                                    <span className="small muted">
                                      {" "}
                                      · {l.clubs} clubs
                                      {lockedByClub ? " · Your club's league" : l.playable ? "" : " · background only"}
                                    </span>
                                  </span>
                                </label>
                              </li>
                            );
                          })}
                        </ul>
                      </div>
                    );
                  })}
                </div>
                {!playableOn && <p className="error small">Keep at least one playable league active.</p>}
              </section>

              <section className="wizard-panel-card">
                <div className="panel-card-head">
                  <div>
                    <h3>AI conversations</h3>
                    <p className="small muted">
                      Optional AI wording for players, staff, agents and press. Simulation rules always decide outcomes; the game is fully playable without AI.
                    </p>
                  </div>
                </div>
                <AiSetup
                  embedded
                  name={fullName || undefined}
                  onDone={() => {}}
                  onSaveReady={handleAiSaveReady}
                />
              </section>
            </div>
          )}

          {error && <p className="error" role="alert">{error}</p>}

          <footer className="wizard-foot-bar">
            <button type="button" className="secondary" onClick={back} disabled={busy !== null}>
              {step === 0 ? "Cancel" : "← Back"}
            </button>
            <div className="wizard-foot-right">
              {!stepCheck.valid && stepCheck.reason && (
                <span className="small muted">{stepCheck.reason}</span>
              )}
              {step < 2 ? (
                <button type="button" onClick={next} disabled={!stepCheck.valid || busy !== null}>
                  Continue to {WIZARD_STEPS[step + 1].label} →
                </button>
              ) : (
                <button type="button" onClick={signContract} disabled={!canSignContract || busy !== null}>
                  Sign contract &amp; start season →
                </button>
              )}
            </div>
          </footer>
        </section>

        <aside
          className="contract-rail"
          aria-label="Live contract dossier"
          style={chosen ? ({ "--club-accent": chosen.kit.primary } as React.CSSProperties) : undefined}
        >
          <div className="contract-rail-head">
            <span className="dossier-kicker">Manager Contract Dossier</span>
            {chosen ? (
              <div className="contract-club-lockup">
                <Crest
                  seed={chosen.kit.crest}
                  primary={chosen.kit.primary}
                  secondary={chosen.kit.secondary}
                  code={chosen.kit.code}
                  size={44}
                />
                <div>
                  <strong>{chosen.name}</strong>
                  <span className="small muted">{chosen.competition}</span>
                </div>
              </div>
            ) : (
              <p className="small muted">Select a club in Step 1 to draft your contract offer.</p>
            )}
          </div>

          <div className="contract-manager-row">
            <Face
              look={{ ...profile.look, build: "athletic" }}
              size={54}
              shirt={chosen?.kit.primary}
              collar={chosen?.kit.secondary}
            />
            <div>
              <strong>{fullName || "Unnamed Manager"}</strong>
              <span className="small muted">
                First-Team Manager · {BACKGROUNDS.find((b) => b.key === profile.background)?.title}
              </span>
              {managerAge !== null && (
                <span className="small muted">
                  Age {managerAge}
                  {profile.birth_country ? ` · ${profile.birth_country}` : ""}
                </span>
              )}
            </div>
          </div>

          <dl className="contract-terms">
            <div>
              <dt>Board objective</dt>
              <dd>{chosen ? chosen.expectation : "—"}</dd>
            </div>
            <div>
              <dt>Transfer budget</dt>
              <dd className="num">{chosen ? money(chosen.transfer_budget) : "—"}</dd>
            </div>
            <div>
              <dt>Season kick-off</dt>
              <dd>{world ? niceDate(world.start_date) : "—"}</dd>
            </div>
            <div>
              <dt>Active world</dt>
              <dd className="num">
                {leagues.length > 0 ? `${simLoad.activeCount} leagues · ${simLoad.speedLabel}` : "—"}
              </dd>
            </div>
            <div>
              <dt>Conversations</dt>
              <dd>{aiSummary}</dd>
            </div>
          </dl>

          <div className="contract-checklist">
            {WIZARD_STEPS.map((s, idx) => (
              <button
                key={s.id}
                type="button"
                className={`checklist-row ${stepDone[idx] ? "is-ready" : ""} ${idx === step ? "is-current" : ""}`}
                disabled={idx > 0 && !world}
                onClick={() => goToStep(idx)}
              >
                <span className="checklist-mark" aria-hidden="true">
                  {stepDone[idx] ? "✓" : idx + 1}
                </span>
                <span>{s.label}</span>
                <Icon name="editor" size={13} />
              </button>
            ))}
          </div>

          <button
            type="button"
            className="contract-sign-btn"
            disabled={!canSignContract || busy !== null}
            onClick={signContract}
          >
            {canSignContract ? "Sign contract & start season →" : "Complete all 3 steps to sign"}
          </button>
        </aside>
      </div>
    </main>
  );
}
