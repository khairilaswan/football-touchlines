import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { money, niceDate, ordinal } from "../api";
import type { CareerHeader } from "../types";
import type { Tab } from "../screens/career/CareerScreen";
import Face, { lookFromSeed } from "../components/Face";
import PortraitFrame from "../studio/PortraitFrame";
import { forgetMe, MANAGER_SEED, myLook } from "../ui/me";
import Tabs from "../ui/Tabs";
import Modal from "../ui/Modal";
import { introApi } from "../intro/api";
import type { MyProfile, RetirementSummary } from "../intro/types";
import RetireLegacyModal from "./RetireLegacyModal";
import "../intro/intro.css";
import "./profileActions.css";

const LookEditor = lazy(() => import("../studio/looks/LookEditor"));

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
  const [notice, setNotice] = useState<string | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [confirmKind, setConfirmKind] = useState<"resign" | "retire" | null>(null);
  const [actionBusy, setActionBusy] = useState(false);
  const [legacyModal, setLegacyModal] = useState<{ summary: RetirementSummary | null; step: "legacy" | "new_manager" } | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const [styling, setStyling] = useState(false);

  useEffect(() => {
    introApi
      .myProfile()
      .then(setP)
      .catch((e) => setError(String(e)));
  }, [refresh]);

  useEffect(() => {
    if (!menuOpen) return;
    const onDocClick = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuOpen(false);
    };
    document.addEventListener("mousedown", onDocClick);
    window.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocClick);
      window.removeEventListener("keydown", onKey);
    };
  }, [menuOpen]);

  if (error && !p) return <p className="error">{error}</p>;
  if (!p) return <p className="muted">Loading…</p>;

  const pr = p.profile;
  const look = myLook(pr) ?? lookFromSeed(`me-${header.club_id}`);
  const born = [pr.birth_city, pr.birth_country].filter(Boolean).join(", ");
  const conf = Math.round(p.board_confidence);
  const isSpectator = Boolean(header.retired_spectator);
  const canResign = Boolean(header.seat.manager && !header.seat.owner && !header.out_of_work && !header.sacked);

  const syncHeader = (next: CareerHeader) => {
    if (typeof window !== "undefined") {
      window.dispatchEvent(new CustomEvent("fsw-career-header", { detail: next }));
    }
  };

  const exitToMainMenu = () => {
    if (typeof window !== "undefined") {
      window.dispatchEvent(new CustomEvent("fsw-career-exit"));
    }
  };

  const handleConfirmResign = async () => {
    if (actionBusy) return;
    setActionBusy(true);
    setError(null);
    try {
      const res = await introApi.resign();
      setConfirmKind(null);
      setNotice(res.message);
      syncHeader(res.header);
      onTab("page:jobs");
    } catch (e) {
      setError(String(e));
    } finally {
      setActionBusy(false);
    }
  };

  const handleConfirmRetire = async () => {
    if (actionBusy) return;
    setActionBusy(true);
    setError(null);
    try {
      const res = await introApi.retire();
      setConfirmKind(null);
      syncHeader(res.header);
      setLegacyModal({ summary: res.summary, step: "legacy" });
    } catch (e) {
      setError(String(e));
    } finally {
      setActionBusy(false);
    }
  };

  return (
    <>
      <header className="page-head profile-head">
        <PortraitFrame target={{ kind: "user" }} width={88} label={p.name} fallback={<Face look={look} size={88} shirt={header.kit.primary} collar={header.kit.secondary} />} />
        <div>
          <h1 className="keep">{p.name}</h1>
          <p className="muted">
            {isSpectator
              ? `Retired · Spectator Mode`
              : header.out_of_work
                ? `Unemployed Manager · Looking for next role`
                : `${p.role} of ${p.club} · ${years(p.days_in_job)} in the job`}
          </p>
        </div>
        <button type="button" className="secondary" onClick={() => setStyling(true)}>
          Change appearance
        </button>
        <div className="car-actions-menu" ref={menuRef}>
          <button
            type="button"
            className="secondary car-actions-trigger"
            aria-expanded={menuOpen}
            aria-haspopup="menu"
            onClick={() => setMenuOpen((o) => !o)}
          >
            Career Actions ▾
          </button>
          {menuOpen && (
            <div className="car-actions-pop" role="menu">
              <button
                type="button"
                role="menuitem"
                className="car-actions-item"
                onClick={() => {
                  setMenuOpen(false);
                  onTab("holiday");
                }}
              >
                <strong>{isSpectator ? "Simulate Forward / Holiday" : "Go on Holiday"}</strong>
                <span className="small muted">{isSpectator ? "Advance the living world" : "Leave staff in charge"}</span>
              </button>
              {isSpectator ? (
                <button
                  type="button"
                  role="menuitem"
                  className="car-actions-item"
                  onClick={() => {
                    setMenuOpen(false);
                    setLegacyModal({ summary: null, step: "new_manager" });
                  }}
                >
                  <strong>Start New Manager in Same World</strong>
                  <span className="small muted">Take charge of any club today</span>
                </button>
              ) : (
                <>
                  {canResign && (
                    <>
                      <div className="car-actions-sep" />
                      <button
                        type="button"
                        role="menuitem"
                        className="car-actions-item is-warn"
                        onClick={() => {
                          setMenuOpen(false);
                          setConfirmKind("resign");
                        }}
                      >
                        <strong>Resign from {p.club}</strong>
                        <span className="small muted">Leave your post &amp; enter the Job Centre</span>
                      </button>
                    </>
                  )}
                  <div className="car-actions-sep" />
                  <button
                    type="button"
                    role="menuitem"
                    className="car-actions-item is-danger"
                    onClick={() => {
                      setMenuOpen(false);
                      setConfirmKind("retire");
                    }}
                  >
                    <strong>Retire from Career</strong>
                    <span className="small muted">Watch as spectator or start new manager</span>
                  </button>
                </>
              )}
            </div>
          )}
        </div>
      </header>
      {notice && <div className="notice small">{notice}</div>}
      {error && <p className="error small">{error}</p>}
      <Tabs<View> header
        tabs={[
          ["overview", "Overview", undefined, "Bio and reputation"],
          ["career", "Career", p.trophies.length || undefined, "Clubs, seasons and trophies"],
          ["people", "Relationships", undefined, "How key people feel about you"],
          ["money", "Contract & Status", undefined, "Your contract, job security, personal finances, resign and retire"],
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
              <dt>{p.owner_wealth !== null ? "Private wealth" : "Savings"}</dt>
              <dd>{money(p.savings)}</dd>
            </dl>
            {p.money_log.length > 0 && (
              <ul className="plain money-log">
                {p.money_log.map((l, i) => (
                  <li key={i}>
                    <span>
                      {l.text}
                      <span className="small muted">{niceDate(l.date)}</span>
                    </span>
                    <span className={`num ${l.amount < 0 ? "negative" : ""}`}>{money(l.amount)}</span>
                  </li>
                ))}
              </ul>
            )}
            <p className="small muted">
              {p.owner_wealth !== null
                ? "Your own money, which you can also put into the club."
                : "What you started with plus your wages, less what you spend. You are paid every week you are in work."}
            </p>
          </section>

          <section className="card car-decisions-card">
            <h3>Career Decisions</h3>
            {isSpectator ? (
              <div className="car-decision-rows">
                <div className="car-decision-box">
                  <div>
                    <h4>Start New Manager in Same World</h4>
                    <p className="small muted">
                      Step back into the dugout with a brand-new manager at any playable club while keeping today&apos;s date, league history, and player records intact.
                    </p>
                  </div>
                  <div className="row tight">
                    <button type="button" className="primary small" onClick={() => setLegacyModal({ summary: null, step: "new_manager" })}>
                      Start New Manager
                    </button>
                  </div>
                </div>
                <div className="car-decision-box">
                  <div>
                    <h4>Return to Main Menu</h4>
                    <p className="small muted">Exit Spectator Mode and return to the title screen.</p>
                  </div>
                  <div className="row tight">
                    <button type="button" className="secondary small" onClick={exitToMainMenu}>
                      Main Menu
                    </button>
                  </div>
                </div>
              </div>
            ) : (
              <div className="car-decision-rows">
                <div className="car-decision-box">
                  <div>
                    <h4>Resign from {p.club}</h4>
                    <p className="small muted">
                      {canResign
                        ? `Step down from ${p.club} immediately. Your career continues — you can apply for vacancies in the Job Centre or go on holiday while waiting for offers.`
                        : header.seat.owner
                          ? "Club owners cannot resign as manager here."
                          : "You are already out of work — visit the Job Centre to apply for your next post."}
                    </p>
                  </div>
                  <div className="row tight">
                    <button
                      type="button"
                      className="small car-btn-warn"
                      disabled={!canResign}
                      onClick={() => setConfirmKind("resign")}
                    >
                      Resign from {p.club}
                    </button>
                  </div>
                </div>
                <div className="car-decision-box is-danger">
                  <div>
                    <h4>Retire from Career</h4>
                    <p className="small muted">
                      End this manager&apos;s career and view your Legacy Summary. Afterwards, you can keep watching the world in Spectator Mode or start a new manager in the same world.
                    </p>
                  </div>
                  <div className="row tight">
                    <button type="button" className="small car-btn-danger" onClick={() => setConfirmKind("retire")}>
                      Retire from Career
                    </button>
                  </div>
                </div>
              </div>
            )}
          </section>
        </div>
      )}

      {confirmKind === "resign" && (
        <Modal title={`Resign from ${p.club}?`} onClose={() => !actionBusy && setConfirmKind(null)}>
          <p>
            Are you sure you want to resign as manager of <strong>{p.club}</strong> today?
          </p>
          <p className="small muted">
            The board will accept your resignation immediately and appoint a replacement. Your career stays active — you&apos;ll be taken to the Job Centre where you can apply for open positions.
          </p>
          <div className="row" style={{ justifyContent: "flex-end", marginTop: 12 }}>
            <button type="button" className="secondary" disabled={actionBusy} onClick={() => setConfirmKind(null)}>
              Cancel
            </button>
            <button type="button" className="car-btn-warn" disabled={actionBusy} onClick={handleConfirmResign}>
              {actionBusy ? "Resigning…" : `Confirm Resignation`}
            </button>
          </div>
        </Modal>
      )}

      {confirmKind === "retire" && (
        <Modal title="Retire from Management?" onClose={() => !actionBusy && setConfirmKind(null)}>
          <p>
            Are you sure you want to retire <strong>{p.name}</strong> from management?
          </p>
          <p className="small muted">
            You will vacate your current post and record your final career legacy. You&apos;ll immediately be able to continue watching this living world in Spectator Mode or start a new manager in the same world.
          </p>
          <div className="row" style={{ justifyContent: "flex-end", marginTop: 12 }}>
            <button type="button" className="secondary" disabled={actionBusy} onClick={() => setConfirmKind(null)}>
              Cancel
            </button>
            <button type="button" className="car-btn-danger" disabled={actionBusy} onClick={handleConfirmRetire}>
              {actionBusy ? "Retiring…" : "Confirm Retirement"}
            </button>
          </div>
        </Modal>
      )}

      {styling && (
        <Suspense>
          <LookEditor
            name={p.name}
            role={isSpectator ? "Retired" : p.role}
            start={look}
            sitter={{ kind: "person", seed: MANAGER_SEED, sex: pr.gender === "female" ? "woman" : "man", club: { name: header.club, ...header.kit } }}
            onSave={async (next) => {
              setP(await introApi.saveMyLook({ ...next, face_seed: next.face_seed ?? 0 }));
              forgetMe();
              return "Your new look is saved.";
            }}
            onClose={() => setStyling(false)}
          />
        </Suspense>
      )}

      {legacyModal && (
        <RetireLegacyModal
          summary={legacyModal.summary}
          initialStep={legacyModal.step}
          currentDate={header.date}
          onContinueSpectator={() => {
            setLegacyModal(null);
            setNotice("You are now in Spectator Mode. Use Holiday or Continue to watch the world unfold.");
          }}
          onStartedNewManager={(nextHeader) => {
            setLegacyModal(null);
            syncHeader(nextHeader);
            onTab("home");
          }}
          onMainMenu={() => {
            setLegacyModal(null);
            exitToMainMenu();
          }}
          onClose={() => setLegacyModal(null)}
        />
      )}
    </>
  );
}
