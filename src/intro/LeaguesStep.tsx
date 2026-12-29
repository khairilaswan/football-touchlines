import { useEffect, useMemo, useRef, useState } from "react";
import { niceDate } from "../api";
import Flag from "../intl/Flag";
import type { Id, WorldSummary } from "../types";
import type { ClubChoice, LeagueChoice } from "./types";
import {
  addNationToActive,
  buildActiveNationRows,
  filterNationGroups,
  groupLeaguesByNation,
  MATCH_DETAIL_OPTIONS,
  removeNationFromActive,
  setNationDepth,
  type MatchDetailPreset,
  type PcSpec,
  type SpeedEstimate,
} from "./leagueSetup";
import { applyLeaguePreset, type LeaguePreset } from "./wizardLogic";

export default function LeaguesStep({
  leagues,
  active,
  onChangeActive,
  matchDetail,
  onChangeMatchDetail,
  chosenClub,
  world,
  pcSpec,
  speed,
}: {
  leagues: LeagueChoice[];
  active: Set<Id>;
  onChangeActive: (next: Set<Id>) => void;
  matchDetail: MatchDetailPreset;
  onChangeMatchDetail: (next: MatchDetailPreset) => void;
  chosenClub: ClubChoice | null;
  world: WorldSummary | null;
  pcSpec: PcSpec;
  speed: SpeedEstimate;
}) {
  const [pickerOpen, setPickerOpen] = useState(false);
  const [nationQuery, setNationQuery] = useState("");
  const pickerRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const clubLeagueId = chosenClub?.competition_id ?? null;

  const nationGroups = useMemo(() => groupLeaguesByNation(leagues), [leagues]);

  const activeRows = useMemo(
    () => buildActiveNationRows(nationGroups, active, clubLeagueId),
    [nationGroups, active, clubLeagueId],
  );

  const activeNationCodes = useMemo(() => new Set(activeRows.map((r) => r.code)), [activeRows]);

  const inactiveNations = useMemo(
    () =>
      nationGroups
        .filter((g) => !activeNationCodes.has(g.code))
        .sort((a, b) => a.name.localeCompare(b.name)),
    [nationGroups, activeNationCodes],
  );

  const filteredInactiveNations = useMemo(
    () => filterNationGroups(inactiveNations, nationQuery),
    [inactiveNations, nationQuery],
  );

  // Close searchable nation picker on outside click or Escape
  useEffect(() => {
    if (!pickerOpen) return;
    searchInputRef.current?.focus();
    const onDocClick = (e: MouseEvent) => {
      if (pickerRef.current && !pickerRef.current.contains(e.target as Node)) {
        setPickerOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPickerOpen(false);
    };
    document.addEventListener("mousedown", onDocClick);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocClick);
      document.removeEventListener("keydown", onKey);
    };
  }, [pickerOpen]);

  // Auto-close picker if all nations have been added
  useEffect(() => {
    if (pickerOpen && inactiveNations.length === 0) {
      setPickerOpen(false);
    }
  }, [pickerOpen, inactiveNations.length]);

  const playableOn = useMemo(
    () => leagues.some((l) => active.has(l.id) && l.playable),
    [leagues, active],
  );

  const handleAddNation = (code: string) => {
    const group = nationGroups.find((g) => g.code === code);
    if (!group) return;
    onChangeActive(addNationToActive(active, group));
  };

  const handleDepthChange = (code: string, depth: number) => {
    const group = nationGroups.find((g) => g.code === code);
    if (!group) return;
    onChangeActive(setNationDepth(active, group, depth, clubLeagueId));
  };

  const handleRemoveNation = (code: string) => {
    const group = nationGroups.find((g) => g.code === code);
    if (!group) return;
    onChangeActive(removeNationFromActive(active, group, clubLeagueId));
  };

  const speedToneClass =
    speed.stars >= 4 ? "is-fast" : speed.stars === 3 ? "is-balanced" : "is-heavy";

  return (
    <div className="wizard-section leagues-onepage">
      <div className="leagues-workspace">
        {/* Left: Clean dropdown-based Active Nations & Leagues table */}
        <section className="leagues-panel" aria-label="Active nations and leagues">
          <div className="leagues-toolbar">
            <div className="leagues-toolbar-left">
              <div className="nation-picker-wrap" ref={pickerRef}>
                <button
                  type="button"
                  className="secondary nation-picker-trigger"
                  aria-expanded={pickerOpen}
                  aria-haspopup="dialog"
                  disabled={inactiveNations.length === 0}
                  onClick={() => {
                    setPickerOpen((v) => !v);
                    setNationQuery("");
                  }}
                >
                  <span>
                    {inactiveNations.length > 0
                      ? `+ Add nation (${inactiveNations.length} available)`
                      : "All nations active"}
                  </span>
                  <span className="picker-caret" aria-hidden="true">▾</span>
                </button>

                {pickerOpen && (
                  <div className="nation-picker-popover" role="dialog" aria-label="Search and add nations">
                    <div className="nation-picker-search">
                      <input
                        ref={searchInputRef}
                        type="search"
                        aria-label="Search nations or leagues"
                        placeholder="Search nation or league (e.g. Brazil, La Liga)…"
                        value={nationQuery}
                        onChange={(e) => setNationQuery(e.target.value)}
                      />
                      <button
                        type="button"
                        className="secondary small"
                        onClick={() => setPickerOpen(false)}
                      >
                        Done
                      </button>
                    </div>

                    <ul className="nation-picker-list" aria-label="Available nations">
                      {filteredInactiveNations.length === 0 ? (
                        <li className="nation-picker-empty small muted">
                          No inactive nations match "{nationQuery}".
                        </li>
                      ) : (
                        filteredInactiveNations.map((g) => {
                          const totalP = g.leagues.reduce((s, l) => s + l.players, 0);
                          return (
                            <li key={g.code}>
                              <button
                                type="button"
                                className="nation-picker-row"
                                onClick={() => handleAddNation(g.code)}
                              >
                                <Flag code={g.code} size={16} title={g.name} />
                                <span className="nation-picker-info">
                                  <strong>{g.name}</strong>
                                  <small className="muted">
                                    {g.leagues.length} {g.leagues.length === 1 ? "tier" : "tiers"}
                                    {g.leagues[0] ? ` · ${g.leagues[0].name}` : ""}
                                  </small>
                                </span>
                                <span className="nation-picker-meta">
                                  <span className="small muted num">{totalP.toLocaleString()}</span>
                                  <span className="nation-picker-add">+ Add</span>
                                </span>
                              </button>
                            </li>
                          );
                        })
                      )}
                    </ul>
                  </div>
                )}
              </div>

              <span className="small muted num leagues-count-summary">
                {speed.activeNations} {speed.activeNations === 1 ? "nation" : "nations"} · {speed.activeLeagues} of {speed.totalLeagues} leagues
              </span>
            </div>

            <div className="world-source-seg compact-seg" role="group" aria-label="Quick league presets">
              {(
                [
                  ["recommended", "Recommended", "England, Spain, Italy, Germany & France (all tiers)"],
                  ["top_tiers", "Top tiers", "Top division of every nation"],
                  ["all", "All nations", "Every nation and tier in the database"],
                ] as [LeaguePreset, string, string][]
              ).map(([preset, label, tip]) => (
                <button
                  key={preset}
                  type="button"
                  className="seg-btn"
                  title={tip}
                  onClick={() => onChangeActive(applyLeaguePreset(leagues, preset, clubLeagueId ?? undefined))}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="leagues-table-wrap">
            <table className="leagues-table">
              <thead>
                <tr>
                  <th scope="col">Nation</th>
                  <th scope="col">Lowest active tier</th>
                  <th scope="col">Simulation mode</th>
                  <th scope="col" className="num">Players</th>
                  <th scope="col" className="action-col">
                    <span className="sr-only">Remove nation</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {activeRows.map((row) => {
                  const clubTierIdx =
                    clubLeagueId !== null
                      ? row.leagues.findIndex((l) => l.id === clubLeagueId)
                      : -1;
                  return (
                    <tr key={row.code} className={row.lockedByClub ? "is-club-nation" : ""}>
                      <td>
                        <div className="nation-cell-row">
                          <Flag code={row.code} size={18} title={row.name} />
                          <div className="nation-cell">
                            <strong>{row.name}</strong>
                            {row.lockedByClub && (
                              <span className="small muted">Your club ({chosenClub?.name})</span>
                            )}
                          </div>
                        </div>
                      </td>

                      <td>
                        <select
                          aria-label={`Lowest active tier for ${row.name}`}
                          className="league-row-select"
                          value={row.depth}
                          onChange={(e) => handleDepthChange(row.code, Number(e.target.value))}
                        >
                          {row.leagues.map((l, idx) => {
                            const optionDepth = idx + 1;
                            const tooShallow = clubTierIdx >= 0 && idx < clubTierIdx;
                            const tierLabel =
                              idx === 0 ? `${l.name} only` : `${l.name} & above (${optionDepth} tiers)`;
                            return (
                              <option key={l.id} value={optionDepth} disabled={tooShallow}>
                                {tierLabel}
                              </option>
                            );
                          })}
                        </select>
                      </td>

                      <td>
                        <select
                          aria-label={`Simulation mode for ${row.name}`}
                          className="league-row-select"
                          value="full"
                          disabled={row.lockedByClub}
                          onChange={(e) => {
                            if (e.target.value === "background") {
                              handleRemoveNation(row.code);
                            }
                          }}
                        >
                          <option value="full">
                            {row.playable ? "Playable (Full detail)" : "View-only (Full detail)"}
                          </option>
                          {!row.lockedByClub && (
                            <option value="background">Background (Light sim)</option>
                          )}
                        </select>
                      </td>

                      <td className="num muted">{row.activePlayers.toLocaleString()}</td>

                      <td className="action-col">
                        <button
                          type="button"
                          className="nation-remove-btn"
                          disabled={row.lockedByClub}
                          title={
                            row.lockedByClub
                              ? "Cannot remove your selected club's nation"
                              : `Move ${row.name} to background simulation`
                          }
                          aria-label={`Remove ${row.name}`}
                          onClick={() => handleRemoveNation(row.code)}
                        >
                          ×
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          {!playableOn && (
            <p className="error small">Keep at least one playable league active to start your career.</p>
          )}
        </section>

        {/* Right: PC-Spec-Aware Estimated Game Speed Panel */}
        <section className="speed-panel" aria-label="Estimated game speed and PC hardware">
          <div className="speed-block">
            <span className="dossier-kicker">Approximate player count</span>
            <div className="speed-big-num num">{speed.activePlayers.toLocaleString()}</div>
            <p className="small muted num">
              Full detail · {speed.totalPlayers.toLocaleString()} total in world
            </p>
          </div>

          <div className="speed-block speed-rating-block">
            <div className="speed-rating-head">
              <span className="dossier-kicker">Estimated game speed</span>
              <strong className={`speed-label ${speedToneClass}`}>{speed.label}</strong>
            </div>

            <div
              className="speed-bars"
              role="img"
              aria-label={`Estimated speed ${speed.stars} out of 5: ${speed.label}`}
            >
              {[1, 2, 3, 4, 5].map((n) => (
                <span
                  key={n}
                  className={`speed-bar ${n <= speed.stars ? `is-filled ${speedToneClass}` : ""}`}
                />
              ))}
            </div>

            <p className="small muted speed-detail">{speed.detail}</p>
          </div>

          <fieldset className="speed-block match-detail-fieldset">
            <legend className="dossier-kicker">Match engine detail (AI matches)</legend>
            <div className="match-detail-options">
              {MATCH_DETAIL_OPTIONS.map((opt) => {
                const inputId = `match-detail-${opt.value}`;
                const hintId = `match-detail-hint-${opt.value}`;
                const selected = matchDetail === opt.value;
                return (
                  <label
                    key={opt.value}
                    htmlFor={inputId}
                    className={`match-detail-option ${selected ? "is-selected" : ""}`}
                  >
                    <input
                      id={inputId}
                      type="radio"
                      name="match_detail"
                      value={opt.value}
                      checked={selected}
                      aria-describedby={hintId}
                      onChange={() => onChangeMatchDetail(opt.value)}
                    />
                    <span className="match-detail-copy">
                      <strong>{opt.label}</strong>
                      <span id={hintId} className="small muted">
                        {opt.hint}
                      </span>
                    </span>
                  </label>
                );
              })}
            </div>
            <p className="small muted">
              Fine-tune any league, cup or knockout round anytime under World → Game speed &amp; detail level.
            </p>
          </fieldset>

          <div className="speed-block">
            <span className="dossier-kicker">Detected PC hardware</span>
            <dl className="pc-spec-list">
              <div>
                <dt>Memory</dt>
                <dd className="num">{pcSpec.ramGb} GB RAM</dd>
              </div>
              <div>
                <dt>Processor</dt>
                <dd className="num">{pcSpec.cpuThreads} CPU threads</dd>
              </div>
              <div>
                <dt>Graphics</dt>
                <dd>{pcSpec.gpuName || "Standard / Integrated"}</dd>
              </div>
            </dl>
          </div>

          <div className="speed-block speed-kickoff-block">
            <span className="dossier-kicker">Season start date</span>
            <strong>{world ? niceDate(world.start_date) : "—"}</strong>
            <span className="small muted">
              Unselected nations run lightly in the background with minimal speed impact.
            </span>
          </div>
        </section>
      </div>
    </div>
  );
}
