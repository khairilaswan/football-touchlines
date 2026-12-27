import { useEffect, useMemo, useState } from "react";
import Modal from "../ui/Modal";
import { niceDate } from "../api";
import { introApi } from "../intro/api";
import type { ClubChoice, LeagueChoice, RetirementSummary } from "../intro/types";
import type { CareerHeader } from "../types";
import "./profileActions.css";

/**
 * Shown after a manager retires (or when launching "Start New Manager in This World"
 * from Spectator Mode). Offers three paths:
 * 1) Continue Watching (Spectator Mode)
 * 2) Start New Manager in Same World (preserving date, history, Elo, and living world)
 * 3) Return to Main Menu
 */
export default function RetireLegacyModal({
  summary,
  initialStep = "legacy",
  currentDate,
  onContinueSpectator,
  onStartedNewManager,
  onMainMenu,
  onClose,
}: {
  summary?: RetirementSummary | null;
  initialStep?: "legacy" | "new_manager";
  currentDate: string;
  onContinueSpectator: () => void;
  onStartedNewManager: (header: CareerHeader) => void;
  onMainMenu: () => void;
  onClose: () => void;
}) {
  const [step, setStep] = useState<"legacy" | "new_manager">(initialStep);
  const [leagues, setLeagues] = useState<LeagueChoice[]>([]);
  const [selectedLeague, setSelectedLeague] = useState<number | "all">("all");
  const [clubs, setClubs] = useState<ClubChoice[]>([]);
  const [clubQuery, setClubQuery] = useState("");
  const [pickedClub, setPickedClub] = useState<number | null>(null);
  const [firstName, setFirstName] = useState("");
  const [lastName, setLastName] = useState("");
  const [loadingClubs, setLoadingClubs] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (step !== "new_manager") return;
    let alive = true;
    setLoadingClubs(true);
    setError(null);
    introApi
      .leagues()
      .then((ls) => {
        if (!alive) return;
        const playable = ls.filter((l) => l.playable);
        setLeagues(playable);
        const ids = playable.map((l) => l.id);
        return introApi.clubs(ids);
      })
      .then((cs) => {
        if (!alive || !cs) return;
        setClubs(cs);
        if (cs.length > 0 && pickedClub === null) {
          setPickedClub(cs[0].id);
        }
      })
      .catch((e) => {
        if (alive) setError(String(e));
      })
      .finally(() => {
        if (alive) setLoadingClubs(false);
      });
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  const visibleClubs = useMemo(() => {
    const q = clubQuery.trim().toLowerCase();
    return clubs
      .filter((c) => {
        if (selectedLeague !== "all" && c.competition_id !== selectedLeague) return false;
        if (q && !c.name.toLowerCase().includes(q) && !c.competition.toLowerCase().includes(q) && !c.nation_name.toLowerCase().includes(q)) {
          return false;
        }
        return true;
      })
      .slice(0, 60);
  }, [clubs, selectedLeague, clubQuery]);

  const handleStartNewManager = async () => {
    if (pickedClub === null || submitting) return;
    setSubmitting(true);
    setError(null);
    try {
      const nextHeader = await introApi.startNewManager(
        pickedClub,
        firstName.trim() || null,
        lastName.trim() || null,
      );
      onStartedNewManager(nextHeader);
    } catch (e) {
      setError(String(e));
      setSubmitting(false);
    }
  };

  return (
    <Modal
      title={step === "legacy" ? "Retirement & Career Legacy" : "Start New Manager in Same World"}
      onClose={onClose}
      size="wide"
    >
      {step === "legacy" ? (
        <div className="car-legacy-wrap">
          <div className="car-legacy-hero">
            <span className="car-legacy-kicker">Official Retirement · {niceDate(summary?.date ?? currentDate)}</span>
            <h2>{summary?.name ?? "Your Career"}</h2>
            <p className="muted">
              {summary
                ? `${summary.role}${summary.club ? ` · Last club: ${summary.club}` : ""} · ${summary.reputation_word} (${summary.reputation}/100)`
                : "You have stepped away from management into Spectator Mode."}
            </p>
          </div>

          {summary && (
            <div className="car-legacy-stats">
              <div className="car-legacy-stat">
                <span className="muted small">Seasons</span>
                <strong>{summary.seasons_managed}</strong>
              </div>
              <div className="car-legacy-stat">
                <span className="muted small">Clubs Managed</span>
                <strong>{summary.clubs_managed}</strong>
              </div>
              <div className="car-legacy-stat">
                <span className="muted small">Trophies</span>
                <strong>{summary.trophies.length}</strong>
              </div>
              <div className="car-legacy-stat">
                <span className="muted small">Final Standing</span>
                <strong>{summary.reputation}</strong>
              </div>
            </div>
          )}

          {summary && summary.trophies.length > 0 && (
            <div className="card">
              <h4 style={{ margin: "0 0 6px" }}>Honours Won</h4>
              <ul className="plain small">
                {summary.trophies.map((t, i) => (
                  <li key={i}>
                    🏆 {t.name} ({t.year}/{String((t.year + 1) % 100).padStart(2, "0")})
                  </li>
                ))}
              </ul>
            </div>
          )}

          <div className="car-legacy-choices">
            <button type="button" className="car-legacy-choice is-primary" onClick={onContinueSpectator}>
              <strong>Continue Watching (Spectator Mode)</strong>
              <span className="small muted">Stay in this world, simulate forward via Holiday or Continue, and watch clubs and players evolve.</span>
            </button>
            <button type="button" className="car-legacy-choice" onClick={() => setStep("new_manager")}>
              <strong>Start New Manager in Same World</strong>
              <span className="small muted">Create a fresh manager at any playable club while keeping today&apos;s date ({niceDate(currentDate)}), all past seasons, records, and league history.</span>
            </button>
            <button type="button" className="car-legacy-choice" onClick={onMainMenu}>
              <strong>Return to Main Menu</strong>
              <span className="small muted">Leave this save and head back to the title screen.</span>
            </button>
          </div>
        </div>
      ) : (
        <div className="car-newmgr-wrap">
          <p className="muted small">
            Take over any playable club on <strong>{niceDate(currentDate)}</strong> in this living world. All league history, trophies, Club Elo, and player careers remain intact.
          </p>

          <div className="car-newmgr-name-grid">
            <label className="field">
              <span className="small muted">New Manager First Name (optional)</span>
              <input
                value={firstName}
                onChange={(e) => setFirstName(e.target.value)}
                placeholder="Keep current or enter new first name"
                maxLength={40}
              />
            </label>
            <label className="field">
              <span className="small muted">Last Name (optional)</span>
              <input
                value={lastName}
                onChange={(e) => setLastName(e.target.value)}
                placeholder="Keep current or enter new last name"
                maxLength={40}
              />
            </label>
          </div>

          <div className="row tight wrap">
            <input
              className="grow"
              placeholder="Search club, league, or country…"
              value={clubQuery}
              onChange={(e) => setClubQuery(e.target.value)}
              aria-label="Search clubs"
            />
            <select
              value={selectedLeague === "all" ? "all" : String(selectedLeague)}
              onChange={(e) => setSelectedLeague(e.target.value === "all" ? "all" : Number(e.target.value))}
              aria-label="Filter by league"
            >
              <option value="all">All playable leagues ({leagues.length})</option>
              {leagues.map((l) => (
                <option key={l.id} value={l.id}>
                  {l.nation_name} — {l.name}
                </option>
              ))}
            </select>
          </div>

          {error && <p className="error small">{error}</p>}

          {loadingClubs ? (
            <p className="muted small">Loading clubs in this world…</p>
          ) : (
            <div className="car-club-list" role="radiogroup" aria-label="Select a club">
              {visibleClubs.map((c) => {
                const active = pickedClub === c.id;
                return (
                  <button
                    key={c.id}
                    type="button"
                    role="radio"
                    aria-checked={active}
                    className={`car-club-row ${active ? "is-picked" : ""}`}
                    onClick={() => setPickedClub(c.id)}
                  >
                    <span className="car-club-swatch" style={{ background: c.kit.primary, borderColor: c.kit.secondary }} aria-hidden />
                    <span className="car-club-main">
                      <strong>{c.name}</strong>
                      <span className="small muted">
                        {c.competition} · {c.nation_name}
                      </span>
                    </span>
                    <span className="car-club-meta small muted">
                      Squad {c.squad_strength} · {c.expectation}
                    </span>
                  </button>
                );
              })}
              {visibleClubs.length === 0 && <p className="muted small">No clubs match your search.</p>}
            </div>
          )}

          <div className="row spread" style={{ marginTop: 6 }}>
            {summary ? (
              <button type="button" className="secondary" onClick={() => setStep("legacy")} disabled={submitting}>
                ← Back to Legacy
              </button>
            ) : (
              <button type="button" className="secondary" onClick={onClose} disabled={submitting}>
                Cancel
              </button>
            )}
            <button
              type="button"
              className="primary"
              disabled={pickedClub === null || submitting}
              onClick={handleStartNewManager}
            >
              {submitting ? "Appointing…" : "Take Charge in This World"}
            </button>
          </div>
        </div>
      )}
    </Modal>
  );
}
