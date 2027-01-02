import { useCallback, useEffect, useMemo, useState } from "react";
import { api, money, niceDate, ordinal } from "../api";
import type { CareerHeader, Id, WorldSummary } from "../types";
import Crest from "../components/Crest";
import Face, { HAIR_COLOURS, HAIR_STYLES } from "../components/Face";
import Kit from "../components/Kit";
import Icon from "../ui/icons";
import { introApi } from "./api";
import LeaguesStep from "./LeaguesStep";
import ProfileStep, { type ManagerDraft } from "./ProfileStep";
import type { ClubChoice, LeagueChoice } from "./types";
import {
  DEFAULT_WORLD_DB,
  WORLD_CHOICES,
  worldBusyLabel,
  worldSummaryHeadline,
  type DbKind,
} from "./worldOptions";
import { DEFAULT_EARLY_ACCESS_ROLE, roleToSeat } from "./roleOptions";
import {
  DEFAULT_MANAGER_DOB,
  DEFAULT_MANAGER_GENDER,
  PEDIGREES,
  QUALIFICATIONS,
  buildBackendProfile,
  createDefaultDna,
} from "./managerProfile";
import { estimateGameSpeed, type MatchDetailPreset, type PcSpec } from "./leagueSetup";
import {
  CHALLENGE_PRESETS,
  applyLeaguePreset,
  calculateAge,
  canAdvanceStep,
  canSignContractNow,
  filterAndSortClubs,
  validateProfile,
  type ChallengePreset,
  type ClubSort,
} from "./wizardLogic";
import "./intro.css";

const WIZARD_STEPS = [
  { id: "club", label: "Club & World", sub: "Pick your dugout" },
  { id: "profile", label: "Manager Profile", sub: "Identity & DNA" },
  { id: "leagues", label: "World & Leagues", sub: "Active nations & speed" },
] as const;

const TIPS = [
  "Continue moves you through the day: meetings, training, then the match. Space does the same.",
  "Press Ctrl+K to jump to any screen by name; your assistant (Ctrl+J) can open screens, book meetings and summarise the news for you.",
  "Anyone in the game can be contacted: in person, by phone, through someone else, or through the press.",
  "Promises to players are remembered. Keep them, or the dressing room will know.",
  "The board's objectives live under Club, then Board. They matter more than the table in the first months.",
  "Press G then a letter to jump between screens; ? lists every shortcut.",
  "Active leagues are simulated in full; the rest still play every match, just more lightly.",
];

const INITIAL_HAIR_COLOURS = Object.keys(HAIR_COLOURS);

function createInitialDraft(): ManagerDraft {
  return {
    first_name: "",
    last_name: "",
    address_as: "",
    birth_date: DEFAULT_MANAGER_DOB,
    gender: DEFAULT_MANAGER_GENDER,
    birth_city: "",
    birth_country: "England",
    nationality: "",
    favourite_club_id: null,
    favourite_club_name: "",
    appearance: {
      skin_tone: 1 + Math.floor(Math.random() * 6),
      hair_style: HAIR_STYLES[Math.floor(Math.random() * HAIR_STYLES.length)],
      hair_colour: INITIAL_HAIR_COLOURS[Math.floor(Math.random() * INITIAL_HAIR_COLOURS.length)],
      build: "athletic",
      facial_hair: "none",
      attire: "suit",
      glasses: false,
      face_seed: Math.floor(Math.random() * 1e9),
      photo_data_url: null,
    },
    dna: createDefaultDna(),
  };
}

function defaultPcSpec(): PcSpec {
  const cpuThreads =
    typeof navigator !== "undefined" && typeof navigator.hardwareConcurrency === "number" && navigator.hardwareConcurrency > 0
      ? navigator.hardwareConcurrency
      : 8;
  return { ramGb: 16, cpuThreads, gpuName: null };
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
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  // World & leagues
  const [db, setDb] = useState<DbKind>(DEFAULT_WORLD_DB);
  const [seed, setSeed] = useState("");
  const [packName, setPackName] = useState<string | null>(null);
  const [world, setWorld] = useState<WorldSummary | null>(null);
  const [builtFrom, setBuiltFrom] = useState<string | null>(null);
  const [leagues, setLeagues] = useState<LeagueChoice[]>([]);
  const [active, setActive] = useState<Set<Id>>(new Set());
  const [matchDetail, setMatchDetail] = useState<MatchDetailPreset>("division_and_key_ties");

  // Club browser
  const [clubs, setClubs] = useState<ClubChoice[]>([]);
  const [club, setClub] = useState<Id | null>(null);
  const [leagueFilter, setLeagueFilter] = useState<Id | "all">("all");
  const [challenge, setChallenge] = useState<ChallengePreset>("all");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<ClubSort>("reputation");

  // Manager profile & detected PC hardware
  const [draft, setDraft] = useState<ManagerDraft>(() => createInitialDraft());
  const [pcSpec, setPcSpec] = useState<PcSpec>(() => defaultPcSpec());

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
          setPackName(null);
        } else if (kind === "pack") {
          const r = await api.importPack();
          if (!r) throw new Error("No file chosen.");
          summary = r.summary;
          setPackName(
            `${r.summary.clubs.toLocaleString()} clubs · ${r.summary.players.toLocaleString()} players${
              r.warnings.length > 0 ? ` (${r.warnings.length} warning${r.warnings.length === 1 ? "" : "s"})` : ""
            }`,
          );
        } else {
          const num = Number(targetSeed);
          if (targetSeed.trim() === "" || !Number.isInteger(num)) {
            throw new Error("Enter a valid numeric world seed.");
          }
          summary = await api.generateWorld(num);
          setPackName(null);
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
      } catch (e) {
        setError(String(e));
      } finally {
        setBusy(null);
      }
    },
    [builtFrom, seed, world],
  );

  // Load main 2026/27 world and detect PC hardware specs for league speed estimates.
  useEffect(() => {
    void loadWorldSource("main");
    api
      .aiSettings()
      .then((s) => {
        if (s?.hardware) {
          setPcSpec((prev) => ({
            ramGb: s.hardware.ram_gb > 0 ? Math.round(s.hardware.ram_gb) : prev.ramGb,
            cpuThreads: prev.cpuThreads,
            gpuName: s.hardware.gpu || null,
          }));
        }
      })
      .catch(() => {
        // Keep safe defaults when hardware probe is unavailable.
      });
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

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

  // Keep the chosen club's league active at all times.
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

  const speed = useMemo(
    () => estimateGameSpeed(leagues, active, pcSpec, matchDetail),
    [leagues, active, pcSpec, matchDetail],
  );
  const playableOn = useMemo(
    () => leagues.some((l) => active.has(l.id) && l.playable),
    [leagues, active],
  );

  const shownClubs = useMemo(
    () => filterAndSortClubs(clubs, { league: leagueFilter, query, challenge, sort }),
    [clubs, leagueFilter, query, challenge, sort],
  );

  const backendProfile = useMemo(() => buildBackendProfile(draft), [draft]);
  const profileError = useMemo(() => validateProfile(backendProfile, today), [backendProfile, today]);
  const managerAge = calculateAge(draft.birth_date, today);
  const fullName = `${draft.first_name.trim()} ${draft.last_name.trim()}`.trim();
  const greetingName = draft.address_as.trim() || draft.first_name.trim() || "Boss";
  const qualShort = QUALIFICATIONS.find((q) => q.id === draft.dna.qualification)?.short ?? "National";
  const pedigreeShort = PEDIGREES.find((p) => p.id === draft.dna.pedigree)?.short ?? "Domestic Pro";

  const validationState = {
    hasWorld: Boolean(world),
    hasClub: chosen !== null,
    profileError,
    hasPlayableLeague: playableOn,
  };

  const stepCheck = canAdvanceStep(step, validationState);
  const signGate = canSignContractNow(step, validationState);
  const stepDone = [
    Boolean(world && chosen),
    profileError === null,
    step === 2 && playableOn && Boolean(world && chosen) && profileError === null,
  ];

  const goToStep = (nextStep: number) => {
    setError(null);
    setStep(nextStep);
  };

  const handleDbSwitch = (kind: DbKind) => {
    setDb(kind);
    setError(null);
    if (kind === "main") {
      void loadWorldSource("main");
    }
  };

  const signContract = async () => {
    if (!chosen || !world || !signGate.allowed) return;
    setError(null);
    setPhase("loading");
    try {
      const finalActive = new Set(active);
      finalActive.add(chosen.competition_id);
      const [h] = await Promise.all([
        introApi.start(chosen.id, roleToSeat(DEFAULT_EARLY_ACCESS_ROLE), backendProfile, [...finalActive], matchDetail),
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
                  look={draft.appearance}
                  portrait={draft.appearance.photo_data_url}
                  size={112}
                  shirt={chosen?.kit.primary}
                  collar={chosen?.kit.secondary}
                />
                <div className="stage-kicker">
                  <span>First Day at the Club</span>
                  <span aria-hidden="true">·</span>
                  <span>{started.club}</span>
                </div>
                <h1>Welcome to {started.club}, {greetingName}</h1>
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
              ← Title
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
              const canJump =
                busy === null &&
                (idx === 0 || (idx === 1 && Boolean(world && chosen)) || (idx === 2 && Boolean(world && chosen)));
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
            <div className="wizard-section club-onepage">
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
                  <div className="world-source-drawer">
                    <div className="world-source-info">
                      <strong>Fictional World Generator</strong>
                      <p className="small muted">
                        Creates a brand-new football universe of fictional clubs, players, histories and rivalries from any number. Enter the same seed anytime to recreate or share the exact same world.
                      </p>
                    </div>
                    <div className="world-source-controls">
                      <input
                        aria-label="Fictional world seed"
                        placeholder="Enter a seed number, e.g. 2026"
                        inputMode="numeric"
                        value={seed}
                        onChange={(e) => setSeed(e.target.value.replace(/[^0-9]/g, ""))}
                      />
                      <button
                        type="button"
                        className="secondary"
                        disabled={busy !== null}
                        onClick={() => setSeed(String(100000 + Math.floor(Math.random() * 900000)))}
                      >
                        Random seed
                      </button>
                      <button
                        type="button"
                        disabled={busy !== null || !seedValid}
                        onClick={() => void loadWorldSource("seed", seed)}
                      >
                        {busy ? "Building…" : "Build world"}
                      </button>
                    </div>
                  </div>
                )}

                {db === "pack" && (
                  <div className="world-source-drawer">
                    <div className="world-source-info">
                      <strong>Custom Editor Database (.json / .rar)</strong>
                      <p className="small muted">
                        Import a community or custom-edited world pack exported from the World Editor. Replaces clubs, squads and leagues for this career without modifying the main 2026/27 database.
                        {packName ? ` Loaded: ${packName}.` : ""}
                      </p>
                    </div>
                    <div className="world-source-controls">
                      <button
                        type="button"
                        disabled={busy !== null}
                        onClick={() => void loadWorldSource("pack")}
                      >
                        {busy ? "Importing…" : "Choose pack file…"}
                      </button>
                    </div>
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
                                size={28}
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
                              size={52}
                            />
                            <Kit
                              primary={chosen.kit.primary}
                              secondary={chosen.kit.secondary}
                              pattern={chosen.kit.pattern}
                              details={chosen.kit.details}
                              size={42}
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
            <ProfileStep
              draft={draft}
              onChange={setDraft}
              clubs={clubs}
              chosenClub={chosen}
              seasonStart={today}
            />
          )}

          {step === 2 && (
            <LeaguesStep
              leagues={leagues}
              active={active}
              onChangeActive={setActive}
              matchDetail={matchDetail}
              onChangeMatchDetail={setMatchDetail}
              chosenClub={chosen}
              world={world}
              pcSpec={pcSpec}
              speed={speed}
            />
          )}

          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}

          <footer className="wizard-foot-bar">
            <button type="button" className="secondary" onClick={back} disabled={busy !== null}>
              {step === 0 ? "Cancel" : "← Back"}
            </button>
            <div className="wizard-foot-right">
              {!stepCheck.valid && stepCheck.reason && <span className="small muted">{stepCheck.reason}</span>}
              {step < 2 ? (
                <button type="button" onClick={next} disabled={!stepCheck.valid || busy !== null}>
                  Continue to {WIZARD_STEPS[step + 1].label} →
                </button>
              ) : (
                <span className="small muted">
                  {signGate.allowed
                    ? "All 3 steps complete — sign your contract in the dossier →"
                    : signGate.label}
                </span>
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
                  size={42}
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
              look={draft.appearance}
              portrait={draft.appearance.photo_data_url}
              size={52}
              shirt={chosen?.kit.primary}
              collar={chosen?.kit.secondary}
            />
            <div>
              <strong>{fullName || "Unnamed Manager"}</strong>
              <span className="small muted">
                {qualShort} · {pedigreeShort}
              </span>
              <span className="small muted">
                {managerAge !== null ? `Age ${managerAge}` : ""}
                {draft.address_as.trim()
                  ? `${managerAge !== null ? " · " : ""}"${draft.address_as.trim()}"`
                  : draft.birth_country
                    ? `${managerAge !== null ? " · " : ""}${draft.birth_country}`
                    : ""}
              </span>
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
            {draft.favourite_club_name && (
              <div>
                <dt>Favourite team</dt>
                <dd>{draft.favourite_club_name}</dd>
              </div>
            )}
            <div>
              <dt>Season kick-off</dt>
              <dd>{world ? niceDate(world.start_date) : "—"}</dd>
            </div>
            <div>
              <dt>World &amp; speed</dt>
              <dd className="num">
                {leagues.length > 0 ? `${speed.activeLeagues} leagues · ${speed.label}` : "—"}
              </dd>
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
            disabled={!signGate.allowed || busy !== null}
            onClick={signContract}
          >
            {signGate.label}
          </button>
        </aside>
      </div>
    </main>
  );
}
