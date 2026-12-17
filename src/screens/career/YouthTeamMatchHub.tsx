import { useEffect, useMemo, useState } from "react";
import Crest from "../../components/Crest";
import { openPage } from "../../intl/NationLink";
import PagePanel from "../../pages/PagePanel";
import { pagesApi } from "../../pages/api";
import type { YouthCompsHubView } from "../../pages/youthCompsHelpers";
import { ClubLink, PlayerLink } from "../../ui/GameNav";
import { buildYouthMatchHubModel } from "./youthMatchHubHelpers";
import "../../pages/youthcomps.css";

type MatchHubSubTab = "hub" | "movement" | "staff";

function ordinal(pos: number): string {
  const m100 = pos % 100;
  if (m100 >= 11 && m100 <= 13) return `${pos}th`;
  switch (pos % 10) {
    case 1:
      return `${pos}st`;
    case 2:
      return `${pos}nd`;
    case 3:
      return `${pos}rd`;
    default:
      return `${pos}th`;
  }
}

function FormDots({ form }: { form: string[] }) {
  if (!form || form.length === 0) {
    return (
      <span className="yc-form yc-form-empty" aria-label="No matches played">
        <i />
        <i />
        <i />
        <i />
        <i />
      </span>
    );
  }
  return (
    <span className="yc-form" title={`Form: ${form.slice(-5).join("-")}`} aria-label={`Form ${form.slice(-5).join(" ")}`}>
      {form.slice(-5).map((ch, idx) => {
        const up = ch.toUpperCase();
        const cls = up === "W" ? "is-w" : up === "L" ? "is-l" : "is-d";
        return <i key={idx} className={cls} />;
      })}
    </span>
  );
}

/**
 * Broadcast V4 2-column Match Hub for U21 / Reserves and U18 Squad ("Fixtures & Table").
 * Left column: compact divisional league table with club crests, form dots, playoff cutoff,
 * and quick jump to Youth Competitions.
 * Right column: Next Match Hero Card (with inline Attend Next Match checkbox), Upcoming
 * Fixtures, Recent Results, and Top Academy Performers.
 */
export default function YouthTeamMatchHub({
  team,
  refresh,
  attendNext,
  delegated,
  busy,
  onToggleAttend,
  onChange,
  onOpenComps,
  initialHubData,
}: {
  team: "reserve" | "youth";
  refresh: number;
  attendNext: boolean;
  delegated: boolean;
  busy?: boolean;
  onToggleAttend: () => void;
  onChange: () => void | Promise<void>;
  onOpenComps?: () => void;
  initialHubData?: YouthCompsHubView;
}) {
  const [subTab, setSubTab] = useState<MatchHubSubTab>("hub");
  const [hub, setHub] = useState<YouthCompsHubView | null>(initialHubData ?? null);
  const [loading, setLoading] = useState(!initialHubData);

  const isU21 = team === "reserve";
  const pageKey = isU21 ? "u21" : "u18";
  const teamShort = isU21 ? "U21" : "U18";

  useEffect(() => {
    if (initialHubData) {
      setHub(initialHubData);
      setLoading(false);
      return;
    }
    let live = true;
    setLoading(true);
    pagesApi
      .youthCompsHub()
      .then((data) => {
        if (live) {
          setHub(data);
          setLoading(false);
        }
      })
      .catch(() => {
        if (live) setLoading(false);
      });
    return () => {
      live = false;
    };
  }, [refresh, initialHubData]);

  const model = useMemo(() => buildYouthMatchHubModel(hub, team), [hub, team]);

  const handleOpenYouthComps = () => {
    if (onOpenComps) {
      onOpenComps();
    } else {
      openPage("youth_comps", {});
    }
  };

  return (
    <div className="ymh-root">
      <div className="ymh-subtabs">
        <div className="ymh-subtabs-list" role="tablist" aria-label={`${teamShort} match hub sections`}>
          <button
            type="button"
            role="tab"
            aria-selected={subTab === "hub"}
            className={`ymh-subtab-btn ${subTab === "hub" ? "active" : ""}`}
            onClick={() => setSubTab("hub")}
          >
            Match Hub & Table
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={subTab === "movement"}
            className={`ymh-subtab-btn ${subTab === "movement" ? "active" : ""}`}
            onClick={() => setSubTab("movement")}
          >
            {isU21 ? "Availability & Movement" : "Movement & Contracts"}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={subTab === "staff"}
            className={`ymh-subtab-btn ${subTab === "staff" ? "active" : ""}`}
            onClick={() => setSubTab("staff")}
          >
            Coaching Staff
          </button>
        </div>

        <button type="button" className="ymh-link-btn" onClick={handleOpenYouthComps}>
          Open Youth Competitions →
        </button>
      </div>

      {subTab === "hub" && (
        <>
          {loading && !model.comp ? (
            <div className="ymh-card" style={{ padding: 20 }}>
              <p className="muted small" style={{ margin: 0 }}>
                Loading {teamShort} divisional table & fixtures…
              </p>
            </div>
          ) : !model.comp ? (
            initialHubData ? (
              <div className="ymh-card" style={{ padding: 20 }}>
                <p className="muted small" style={{ margin: 0 }}>
                  No {teamShort} divisional campaign active yet.
                </p>
              </div>
            ) : (
              <PagePanel key={`pg-fallback-${pageKey}`} pageKey={pageKey} refresh={refresh} onChange={onChange} embedded onlyTab="fixtures" />
            )
          ) : (
            <div className="ymh-grid">
              {/* LEFT COLUMN: Divisional League Table */}
              <section className="ymh-card" aria-label={`${model.comp.name} league table`}>
                <div className="ymh-card-head">
                  <div>
                    <h3 className="ymh-card-title">{model.comp.name}</h3>
                    <span className="ymh-card-meta">
                      {model.comp.age} · {model.comp.stage_label}
                      {model.comp.playoff > 0 ? ` · Top ${model.comp.playoff} play-offs` : ""}
                    </span>
                  </div>
                  <button type="button" className="ymh-link-btn" onClick={handleOpenYouthComps}>
                    Full Hub →
                  </button>
                </div>

                {model.standing && (
                  <div className="ymh-kpi-strip">
                    <div className="ymh-kpi">
                      <span className="ymh-kpi-lbl">Position</span>
                      <span className="ymh-kpi-val">
                        {ordinal(model.standing.position)} · {model.standing.points} pts
                      </span>
                    </div>
                    <div className="ymh-kpi">
                      <span className="ymh-kpi-lbl">Record</span>
                      <span className="ymh-kpi-val">
                        {model.standing.won}W – {model.standing.drawn}D – {model.standing.lost}L
                      </span>
                    </div>
                    <div className="ymh-kpi">
                      <span className="ymh-kpi-lbl">Touchline</span>
                      <span className="ymh-kpi-val">
                        {attendNext ? "Attending next" : delegated ? `${teamShort} Coach` : "Manager-led"}
                      </span>
                    </div>
                  </div>
                )}

                {model.group && (
                  <div className="yc-table-wrap">
                    <table className="yc-table is-compact">
                      <thead>
                        <tr>
                          <th className="yc-num yc-col-pos">#</th>
                          <th>Club</th>
                          <th className="yc-num">P</th>
                          <th className="yc-num">W</th>
                          <th className="yc-num">D</th>
                          <th className="yc-num">L</th>
                          <th className="yc-num">GD</th>
                          <th className="yc-num">Pts</th>
                          <th className="yc-col-form">Form</th>
                        </tr>
                      </thead>
                      <tbody>
                        {model.group.rows.map((r) => {
                          const isCutoff =
                            model.comp!.playoff > 0 &&
                            r.position === model.comp!.playoff &&
                            r.position < model.group!.rows.length;
                          return (
                            <tr
                              key={r.club_id}
                              className={`yc-tr ${r.is_mine ? "is-mine" : ""} ${r.in_playoff ? "is-playoff" : ""} ${isCutoff ? "is-cutoff" : ""}`}
                            >
                              <td className="yc-num yc-pos-cell">
                                <span className="yc-pos-num">{r.position}</span>
                              </td>
                              <td className="yc-team-cell">
                                <span className="yc-team-wrap">
                                  <Crest
                                    seed={r.kit.crest}
                                    primary={r.kit.primary}
                                    secondary={r.kit.secondary}
                                    code={r.kit.code}
                                    size={18}
                                  />
                                  <ClubLink id={r.club_id} name={r.team} />
                                </span>
                              </td>
                              <td className="yc-num">{r.played}</td>
                              <td className="yc-num">{r.won}</td>
                              <td className="yc-num">{r.drawn}</td>
                              <td className="yc-num">{r.lost}</td>
                              <td className={`yc-num ${r.gd > 0 ? "tone-pos" : r.gd < 0 ? "tone-neg" : ""}`}>
                                {r.gd > 0 ? `+${r.gd}` : r.gd}
                              </td>
                              <td className="yc-num yc-pts">{r.points}</td>
                              <td className="yc-col-form">
                                <FormDots form={r.form} />
                              </td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                )}
              </section>

              {/* RIGHT COLUMN: Next Match Hero + Upcoming + Recent Results + Top Performers */}
              <div className="ymh-right-stack">
                {/* 1. Next Match Hero Card */}
                <section className="ymh-card ymh-next-hero" aria-label={`Next ${teamShort} match`}>
                  <div className="ymh-next-kicker">
                    <strong>Next {teamShort} Match</strong>
                    <span>
                      {model.nextMatch ? `${model.nextMatch.roundLabel} · ${model.nextMatch.date}` : "Schedule pending"}
                    </span>
                  </div>

                  {model.nextMatch ? (
                    <>
                      <div className="ymh-next-matchup">
                        <div className="ymh-next-side">
                          <Crest
                            seed={(model.nextMatch.isHome ? model.nextMatch.myKit : model.nextMatch.opponentKit).crest}
                            primary={(model.nextMatch.isHome ? model.nextMatch.myKit : model.nextMatch.opponentKit).primary}
                            secondary={(model.nextMatch.isHome ? model.nextMatch.myKit : model.nextMatch.opponentKit).secondary}
                            code={(model.nextMatch.isHome ? model.nextMatch.myKit : model.nextMatch.opponentKit).code}
                            size={30}
                          />
                          <span className="ymh-next-club">
                            <ClubLink
                              id={model.nextMatch.isHome ? model.nextMatch.myClubId : model.nextMatch.opponentId}
                              name={model.nextMatch.isHome ? model.nextMatch.myName : model.nextMatch.opponentName}
                            />
                          </span>
                        </div>
                        <span className="ymh-next-vs">VS</span>
                        <div className="ymh-next-side is-away">
                          <span className="ymh-next-club">
                            <ClubLink
                              id={model.nextMatch.isHome ? model.nextMatch.opponentId : model.nextMatch.myClubId}
                              name={model.nextMatch.isHome ? model.nextMatch.opponentName : model.nextMatch.myName}
                            />
                          </span>
                          <Crest
                            seed={(model.nextMatch.isHome ? model.nextMatch.opponentKit : model.nextMatch.myKit).crest}
                            primary={(model.nextMatch.isHome ? model.nextMatch.opponentKit : model.nextMatch.myKit).primary}
                            secondary={(model.nextMatch.isHome ? model.nextMatch.opponentKit : model.nextMatch.myKit).secondary}
                            code={(model.nextMatch.isHome ? model.nextMatch.opponentKit : model.nextMatch.myKit).code}
                            size={30}
                          />
                        </div>
                      </div>

                      <div className="ymh-next-foot">
                        <label className={`yth-check ${busy ? "is-disabled" : ""}`}>
                          <input
                            type="checkbox"
                            checked={attendNext}
                            disabled={busy}
                            onChange={onToggleAttend}
                          />
                          <span>Attend next {teamShort} match</span>
                        </label>
                        <span className="ymh-card-meta">
                          {model.nextMatch.isHome ? "Home venue" : "Away fixture"}
                        </span>
                      </div>
                    </>
                  ) : (
                    <p className="muted small" style={{ margin: 0 }}>
                      No upcoming {teamShort} fixtures scheduled in this phase.
                    </p>
                  )}
                </section>

                {/* 2. Upcoming Fixtures */}
                <section className="ymh-card" aria-label={`Upcoming ${teamShort} fixtures`}>
                  <div className="ymh-card-head">
                    <h3 className="ymh-card-title">Upcoming Fixtures</h3>
                    <span className="ymh-card-meta">{model.upcoming.length} scheduled</span>
                  </div>
                  {model.upcoming.length === 0 ? (
                    <p className="muted small" style={{ padding: "12px 14px", margin: 0 }}>
                      No upcoming fixtures.
                    </p>
                  ) : (
                    <div className="ymh-list">
                      {model.upcoming.slice(0, 5).map((f) => {
                        const myId = model.standing?.club_id;
                        const isHome = myId !== undefined ? f.home_id === myId : true;
                        const oppId = isHome ? f.away_id : f.home_id;
                        const oppName = isHome ? f.away_name : f.home_name;
                        const oppKit = isHome ? f.away_kit : f.home_kit;
                        return (
                          <div key={f.id} className="ymh-fix-row">
                            <span className="ymh-fix-date">{f.date}</span>
                            <span className={`ymh-ha ${isHome ? "is-home" : ""}`}>{isHome ? "H" : "A"}</span>
                            <span className="ymh-opp">
                              <Crest seed={oppKit.crest} primary={oppKit.primary} secondary={oppKit.secondary} code={oppKit.code} size={16} />
                              <span className="ymh-opp-name">
                                <ClubLink id={oppId} name={oppName} />
                              </span>
                            </span>
                            <span className="ymh-card-meta">{f.round_label}</span>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </section>

                {/* 3. Recent Results */}
                <section className="ymh-card" aria-label={`Recent ${teamShort} results`}>
                  <div className="ymh-card-head">
                    <h3 className="ymh-card-title">Recent Results</h3>
                    <span className="ymh-card-meta">Last {model.recent.length}</span>
                  </div>
                  {model.recent.length === 0 ? (
                    <p className="muted small" style={{ padding: "12px 14px", margin: 0 }}>
                      No {teamShort} matches played yet this season.
                    </p>
                  ) : (
                    <div className="ymh-list">
                      {model.recent.slice(0, 5).map((r) => (
                        <div key={r.fixtureId} className="ymh-fix-row">
                          <span className="ymh-fix-date">{r.date}</span>
                          <span className={`ymh-ha ${r.isHome ? "is-home" : ""}`}>{r.isHome ? "H" : "A"}</span>
                          <span className="ymh-opp">
                            <Crest
                              seed={r.opponentKit.crest}
                              primary={r.opponentKit.primary}
                              secondary={r.opponentKit.secondary}
                              code={r.opponentKit.code}
                              size={16}
                            />
                            <span className="ymh-opp-name">
                              <ClubLink id={r.opponentId} name={r.opponentName} />
                            </span>
                          </span>
                          <span className={`ymh-score-tag is-${r.outcome.toLowerCase()}`}>
                            {r.outcome} {r.goalsFor}–{r.goalsAgainst}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}
                </section>

                {/* 4. Top Academy Performers */}
                {model.topPerformers.length > 0 && (
                  <section className="ymh-card" aria-label={`Top ${teamShort} performers`}>
                    <div className="ymh-card-head">
                      <h3 className="ymh-card-title">Top Academy Performers</h3>
                      <span className="ymh-card-meta">Apps · G/A · Rating</span>
                    </div>
                    <div className="ymh-list">
                      {model.topPerformers.map((p) => (
                        <div key={p.player_id} className="ymh-perf-row">
                          <span className="ymh-perf-name">
                            <PlayerLink id={p.player_id} name={p.player_name} />
                          </span>
                          <span className="ymh-perf-pos">{p.position}</span>
                          <span className="ymh-perf-num">
                            {p.goals}G {p.assists}A
                          </span>
                          <span className="ymh-perf-rat">{p.avg_rating !== null ? p.avg_rating.toFixed(2) : "—"}</span>
                        </div>
                      ))}
                    </div>
                  </section>
                )}
              </div>
            </div>
          )}
        </>
      )}

      {subTab === "movement" && (
        initialHubData ? (
          <div className="ymh-card" style={{ padding: 16 }}>
            <h3 className="ymh-card-title" style={{ marginBottom: 8 }}>
              {isU21 ? "Senior Availability & Squad Movement" : "U18 Movement & Scholarships"}
            </h3>
            <p className="muted small" style={{ margin: 0 }}>
              {isU21
                ? "Promote U21 players to the First Team, drop U18 prospects up, or make senior players returning from injury available for U21 match sharpness."
                : "Offer youth scholarships, promote standout 17–18 year olds to the U21s, and review expiring youth contracts."}
            </p>
          </div>
        ) : (
          <PagePanel key={`pg-mov-${pageKey}`} pageKey={pageKey} refresh={refresh} onChange={onChange} embedded onlyTab="squad" />
        )
      )}

      {subTab === "staff" && (
        initialHubData ? (
          <div className="ymh-card" style={{ padding: 16 }}>
            <h3 className="ymh-card-title" style={{ marginBottom: 8 }}>
              {teamShort} Coaching Staff
            </h3>
            <p className="muted small" style={{ margin: 0 }}>
              Head of Youth Development, {teamShort} Head Coach, and Youth Fitness & Goalkeeping coaches overseeing daily sessions and delegated matchdays.
            </p>
          </div>
        ) : (
          <PagePanel key={`pg-staff-${pageKey}`} pageKey={pageKey} refresh={refresh} onChange={onChange} embedded onlyTab="staff" />
        )
      )}
    </div>
  );
}
