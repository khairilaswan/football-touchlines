import { useEffect, useMemo, useState } from "react";
import Crest from "../components/Crest";
import Flag from "../intl/Flag";
import { ClubLink, CompetitionLink } from "../ui/GameNav";
import { EntityLink } from "../ui/EntityCard";
import { pagesApi } from "./api";
import {
  filterAndSortJobSecurity,
  financeTone,
  jobStatusTone,
  ordinalPos,
  reputationToHalfStars,
  type JobSecurityFilter,
  type JobSecurityRow,
  type JobSecuritySortKey,
  type JobSecurityView as JobSecurityData,
  type SortDir,
} from "./jobSecurityHelpers";
import "./jobsecurity.css";

function ClubStars({ reputation }: { reputation: number }) {
  const halfSteps = reputationToHalfStars(reputation);
  const full = Math.floor(halfSteps / 2);
  const hasHalf = halfSteps % 2 === 1;
  const empty = 5 - full - (hasHalf ? 1 : 0);
  const label = `${(halfSteps / 2).toFixed(1)} out of 5 stars (rep ${reputation})`;
  return (
    <span className="js-stars" role="img" aria-label={label} title={label}>
      {Array.from({ length: full }).map((_, i) => (
        <svg key={`f-${i}`} viewBox="0 0 16 16" className="js-star is-full" aria-hidden="true">
          <path d="M8 1.3l2.06 4.18 4.61.67-3.34 3.25.79 4.59L8 11.82 3.88 13.99l.79-4.59L1.33 6.15l4.61-.67L8 1.3z" />
        </svg>
      ))}
      {hasHalf && (
        <svg viewBox="0 0 16 16" className="js-star is-half" aria-hidden="true">
          <defs>
            <linearGradient id={`js-half-${reputation}`} x1="0%" y1="0%" x2="100%" y2="0%">
              <stop offset="50%" stopColor="currentColor" />
              <stop offset="50%" stopColor="rgba(148,163,184,0.28)" />
            </linearGradient>
          </defs>
          <path
            fill={`url(#js-half-${reputation})`}
            d="M8 1.3l2.06 4.18 4.61.67-3.34 3.25.79 4.59L8 11.82 3.88 13.99l.79-4.59L1.33 6.15l4.61-.67L8 1.3z"
          />
        </svg>
      )}
      {Array.from({ length: empty }).map((_, i) => (
        <svg key={`e-${i}`} viewBox="0 0 16 16" className="js-star is-empty" aria-hidden="true">
          <path d="M8 1.3l2.06 4.18 4.61.67-3.34 3.25.79 4.59L8 11.82 3.88 13.99l.79-4.59L1.33 6.15l4.61-.67L8 1.3z" />
        </svg>
      ))}
    </span>
  );
}

function FormSparkline({ form }: { form: string[] }) {
  if (!form || form.length === 0) {
    return (
      <span className="js-form js-form-empty" title="No league matches played yet" aria-label="No recent form">
        {Array.from({ length: 5 }).map((_, i) => (
          <i key={i} className="js-form-dot" />
        ))}
      </span>
    );
  }
  const padded = form.slice(-5);
  return (
    <span className="js-form" title={`Last ${padded.length}: ${padded.join("-")}`} aria-label={`Form ${padded.join(" ")}`}>
      {padded.map((ch, i) => {
        const up = ch.toUpperCase();
        const cls = up === "W" ? "is-win" : up === "L" ? "is-loss" : "is-draw";
        return <i key={i} className={`js-form-bar ${cls}`} />;
      })}
    </span>
  );
}

function CoachSilhouette() {
  return (
    <svg className="js-coach-icon" viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="5.2" r="2.7" />
      <path d="M3 13.6c.4-2.5 2.4-4 5-4s4.6 1.5 5 4H3z" />
    </svg>
  );
}

export interface JobSecurityViewProps {
  refresh?: number;
  initialData?: JobSecurityData;
  onApply?: (clubId: number) => Promise<void> | void;
  busy?: boolean;
}

const STATUS_OPTIONS = [
  "Vacant",
  "Precarious",
  "Very Insecure",
  "Insecure",
  "Stable",
  "Secure",
  "Very Secure",
  "Untouchable",
];

export default function JobSecurityView({ refresh = 0, initialData, onApply, busy }: JobSecurityViewProps) {
  const [data, setData] = useState<JobSecurityData | null>(initialData ?? null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<JobSecurityFilter>({
    search: "",
    nation: "",
    division: "",
    status: "",
    onlyWatchlist: false,
  });
  const [sortKey, setSortKey] = useState<JobSecuritySortKey>("status");
  const [sortDir, setSortDir] = useState<SortDir>("asc");

  useEffect(() => {
    if (initialData) {
      setData(initialData);
      return;
    }
    let live = true;
    pagesApi
      .jobSecurity()
      .then((res) => {
        if (live) {
          setData(res);
          setError(null);
        }
      })
      .catch((e) => {
        if (live) setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [refresh, initialData]);

  const nations = useMemo(() => {
    if (!data) return [] as { code: string; name: string }[];
    const seen = new Map<string, string>();
    for (const r of data.rows) {
      if (r.nation && !seen.has(r.nation)) seen.set(r.nation, r.nation_name || r.nation);
    }
    return [...seen.entries()]
      .map(([code, name]) => ({ code, name }))
      .sort((a, b) => a.name.localeCompare(b.name));
  }, [data]);

  const divisions = useMemo(() => {
    if (!data) return [] as string[];
    const set = new Set<string>();
    for (const r of data.rows) {
      if (!filter.nation || r.nation === filter.nation) set.add(r.division);
    }
    return [...set].sort((a, b) => a.localeCompare(b));
  }, [data, filter.nation]);

  const rows = useMemo(() => {
    if (!data) return [] as JobSecurityRow[];
    return filterAndSortJobSecurity(data.rows, filter, sortKey, sortDir);
  }, [data, filter, sortKey, sortDir]);

  const toggleSort = (key: JobSecuritySortKey) => {
    if (sortKey === key) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(key);
      setSortDir(key === "rating" || key === "finances" ? "desc" : "asc");
    }
  };

  const sortArrow = (key: JobSecuritySortKey) =>
    sortKey === key ? (sortDir === "asc" ? " ▲" : " ▼") : "";

  if (error && !data) return <p className="error">{error}</p>;
  if (!data) return <p className="muted">Loading worldwide job security…</p>;

  const hasFilters = Boolean(filter.search || filter.nation || filter.division || filter.status || filter.onlyWatchlist);

  return (
    <section className="js-panel" aria-label="Worldwide Job Security">
      <div className="js-pulse-strip">
        <div className="js-pulse-stat">
          <span className="js-pulse-label">Open vacancies</span>
          <strong className={`js-pulse-val ${data.open_vacancies > 0 ? "tone-vacant" : ""}`}>
            {data.open_vacancies}
          </strong>
          <span className="js-pulse-sub">Available manager seats worldwide</span>
        </div>
        <div className="js-pulse-stat">
          <span className="js-pulse-label">Under pressure</span>
          <strong className={`js-pulse-val ${data.under_pressure > 0 ? "tone-warn" : ""}`}>
            {data.under_pressure}
          </strong>
          <span className="js-pulse-sub">Boards losing patience (&lt;36% trust)</span>
        </div>
        <div className="js-pulse-stat">
          <span className="js-pulse-label">Your job security</span>
          <strong className={`js-pulse-val tone-${jobStatusTone(data.my_status)}`}>
            {data.my_status}
          </strong>
          <span className="js-pulse-sub">Board confidence {Math.round(data.my_confidence)}%</span>
        </div>
      </div>

      <div className="js-toolbar">
        <input
          type="search"
          className="js-search"
          placeholder="Search coach, club or division…"
          aria-label="Search coach, club or division"
          value={filter.search}
          onChange={(e) => setFilter((f) => ({ ...f, search: e.target.value }))}
        />
        <select
          className="js-select"
          aria-label="Filter by nation"
          value={filter.nation}
          onChange={(e) => setFilter((f) => ({ ...f, nation: e.target.value, division: "" }))}
        >
          <option value="">All nations</option>
          {nations.map((n) => (
            <option key={n.code} value={n.code}>
              {n.name} ({n.code})
            </option>
          ))}
        </select>
        <select
          className="js-select"
          aria-label="Filter by division"
          value={filter.division}
          onChange={(e) => setFilter((f) => ({ ...f, division: e.target.value }))}
        >
          <option value="">All divisions</option>
          {divisions.map((d) => (
            <option key={d} value={d}>
              {d}
            </option>
          ))}
        </select>
        <select
          className="js-select"
          aria-label="Filter by job status"
          value={filter.status}
          onChange={(e) => setFilter((f) => ({ ...f, status: e.target.value }))}
        >
          <option value="">All statuses</option>
          {STATUS_OPTIONS.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
        <label className="js-check">
          <input
            type="checkbox"
            checked={filter.onlyWatchlist}
            onChange={(e) => setFilter((f) => ({ ...f, onlyWatchlist: e.target.checked }))}
          />
          <span>Vacant &amp; insecure only</span>
        </label>
        <span className="js-count">
          {rows.length} of {data.rows.length} clubs
        </span>
        {hasFilters && (
          <button
            type="button"
            className="link small"
            onClick={() =>
              setFilter({ search: "", nation: "", division: "", status: "", onlyWatchlist: false })
            }
          >
            Reset
          </button>
        )}
      </div>

      <div className="js-table-wrap">
        <table className="js-table">
          <thead>
            <tr>
              <th>
                <button type="button" className="js-th-btn" onClick={() => toggleSort("manager")}>
                  Current Head Coach{sortArrow("manager")}
                </button>
              </th>
              <th>
                <button type="button" className="js-th-btn" onClick={() => toggleSort("club")}>
                  Team{sortArrow("club")}
                </button>
              </th>
              <th>
                <button type="button" className="js-th-btn" onClick={() => toggleSort("rating")}>
                  Club Rating{sortArrow("rating")}
                </button>
              </th>
              <th>
                <button type="button" className="js-th-btn" onClick={() => toggleSort("nation")}>
                  Nation{sortArrow("nation")}
                </button>
              </th>
              <th>
                <button type="button" className="js-th-btn" onClick={() => toggleSort("division")}>
                  Division{sortArrow("division")}
                </button>
              </th>
              <th className="js-num">
                <button type="button" className="js-th-btn" onClick={() => toggleSort("position")}>
                  Position{sortArrow("position")}
                </button>
              </th>
              <th>Form</th>
              <th>
                <button type="button" className="js-th-btn" onClick={() => toggleSort("status")}>
                  Job Status{sortArrow("status")}
                </button>
              </th>
              <th>
                <button type="button" className="js-th-btn" onClick={() => toggleSort("finances")}>
                  Finances{sortArrow("finances")}
                </button>
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.length === 0 ? (
              <tr>
                <td colSpan={9} className="js-empty">
                  No clubs match the active filters.
                </td>
              </tr>
            ) : (
              rows.map((r) => {
                const statusTone = jobStatusTone(r.status);
                const finTone = financeTone(r.finances);
                return (
                  <tr
                    key={r.club_id}
                    className={`js-row ${r.is_mine ? "is-mine" : ""} ${r.open_vacancy ? "is-vacant" : ""}`}
                  >
                    <td className="js-coach-cell">
                      <span className="js-coach-wrap">
                        <CoachSilhouette />
                        {r.open_vacancy ? (
                          <span className="js-vacant-text">Vacant</span>
                        ) : r.manager_id ? (
                          <EntityLink kind="staff" id={r.manager_id}>
                            {r.manager_name}
                          </EntityLink>
                        ) : (
                          <span className={r.is_mine ? "js-mine-name" : ""}>
                            {r.manager_name}
                            {r.is_mine ? " (You)" : ""}
                          </span>
                        )}
                      </span>
                    </td>
                    <td className="js-club-cell">
                      <span className="js-club-wrap">
                        <Crest
                          seed={r.kit.crest}
                          primary={r.kit.primary}
                          secondary={r.kit.secondary}
                          code={r.kit.code}
                          size={20}
                        />
                        <ClubLink id={r.club_id} name={r.club} />
                      </span>
                    </td>
                    <td>
                      <ClubStars reputation={r.reputation} />
                    </td>
                    <td className="js-nation-cell" title={r.nation_name}>
                      <span className="js-nation-wrap">
                        <Flag code={r.nation} size={15} title={r.nation_name} />
                        <span>{r.nation}</span>
                      </span>
                    </td>
                    <td className="js-div-cell">
                      <CompetitionLink id={r.competition_id} name={r.division} />
                    </td>
                    <td className="js-num js-pos-cell">{ordinalPos(r.position)}</td>
                    <td>
                      <FormSparkline form={r.form} />
                    </td>
                    <td className="js-status-cell">
                      <span className={`js-status-text tone-${statusTone}`}>{r.status}</span>
                      {r.open_vacancy && onApply && !r.applied && (
                        <button
                          type="button"
                          className="js-apply-btn"
                          disabled={busy}
                          onClick={() => void onApply(r.club_id)}
                        >
                          Apply
                        </button>
                      )}
                      {r.open_vacancy && r.applied && (
                        <span className="js-applied-note">Applied</span>
                      )}
                    </td>
                    <td className={`js-fin-cell tone-${finTone}`}>{r.finances}</td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>
    </section>
  );
}
