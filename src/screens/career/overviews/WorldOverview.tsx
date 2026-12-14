import { useEffect, useMemo, useState } from "react";
import { api } from "../../../api";
import Flag from "../../../intl/Flag";
import type { CareerHeader, CompetitionHubEntry, CompetitionsHubView, CupView, Id } from "../../../types";
import EuroBadge from "../../../ui/EuroBadge";
import { useFollows } from "../../../ui/FollowStore";
import CompetitionPage from "../CompetitionPage";
import type { Tab } from "../CareerScreen";
import { OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

type MajorTab = "nation" | "club_cont" | "club_global";

function followIdOf(entry: CompetitionHubEntry): number | null {
  if (entry.competition_id !== null) return entry.competition_id;
  if (entry.intl_key) {
    return Array.from(entry.intl_key).reduce((acc, ch) => acc * 31 + ch.charCodeAt(0), 7);
  }
  return null;
}

export default function WorldOverview({
  header,
  refresh,
  onTab,
}: {
  header: CareerHeader;
  refresh: number;
  onTab: (t: Tab) => void;
}) {
  const follows = useFollows();
  const [hub, setHub] = useState<CompetitionsHubView | null>(null);
  const [cups, setCups] = useState<CupView[]>([]);
  const [nationFilter, setNationFilter] = useState<string>("all");
  const [majorTab, setMajorTab] = useState<MajorTab>("nation");
  const [selectedComp, setSelectedComp] = useState<{ id: Id | null; intlKey: string | null } | null>(null);

  useEffect(() => {
    let live = true;
    api.competitionsHub().then((v) => live && setHub(v)).catch(() => live && setHub(null));
    api.cups(null).then((v) => live && setCups(v)).catch(() => live && setCups([]));
    return () => {
      live = false;
    };
  }, [refresh, header.club_id]);

  // Domestic competitions from OTHER nations (excluding user's own nation when others exist).
  const foreignDomestic = useMemo(() => {
    if (!hub) return [];
    const others = hub.club_domestic.filter((e) => e.nation && e.nation !== hub.own_nation);
    return others.length > 0 ? others : hub.club_domestic;
  }, [hub]);

  const foreignNations = useMemo(() => {
    const map = new Map<string, { code: string; name: string; count: number }>();
    for (const e of foreignDomestic) {
      const prev = map.get(e.nation);
      if (prev) prev.count += 1;
      else map.set(e.nation, { code: e.nation, name: e.nation_name || e.nation, count: 1 });
    }
    return [...map.values()].sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
  }, [foreignDomestic]);

  const visibleDomestic = useMemo(() => {
    if (nationFilter === "followed") {
      return foreignDomestic.filter((e) => {
        const fid = followIdOf(e);
        return fid !== null && follows.has("competition", fid);
      });
    }
    if (nationFilter === "all") {
      // Show top tiers first across foreign nations for a clean overview.
      return [...foreignDomestic]
        .sort((a, b) => (a.tier ?? 99) - (b.tier ?? 99) || a.nation_name.localeCompare(b.nation_name))
        .slice(0, 10);
    }
    return foreignDomestic.filter((e) => e.nation === nationFilter);
  }, [foreignDomestic, nationFilter, follows]);

  const continentalAndWorldNations = useMemo(
    () => [...(hub?.nation_world ?? []), ...(hub?.nation_continental ?? [])],
    [hub],
  );

  const clubContinental = useMemo(() => hub?.club_continental ?? [], [hub]);
  const clubGlobal = useMemo(() => hub?.club_global ?? [], [hub]);

  const otherCompetitions = useMemo(
    () => [...(hub?.nation_other ?? []), ...(hub?.club_other ?? [])],
    [hub],
  );

  const shownMajor = useMemo(() => {
    if (majorTab === "nation") return continentalAndWorldNations;
    if (majorTab === "club_cont") return clubContinental;
    return clubGlobal;
  }, [majorTab, continentalAndWorldNations, clubContinental, clubGlobal]);

  const nationRankings = useMemo(() => {
    const withRank = cups.find((c) => c.ranking && c.ranking.length > 0);
    return withRank?.ranking.slice(0, 6) ?? [];
  }, [cups]);

  const kpis: OverviewKpiItem[] = useMemo(
    () => [
      {
        id: "foreign-comps",
        label: "Other Nations' Comps",
        value: `${foreignDomestic.length}`,
        sub: `${foreignNations.length} nations tracked globally`,
        tone: "volt",
        targetTab: "competitions",
      },
      {
        id: "world-intl",
        label: "World Cup & Continental",
        value: `${continentalAndWorldNations.length}`,
        sub: "National team tournaments & qualifiers",
        tone: "cyan",
        targetTab: "page:international",
      },
      {
        id: "cont-club",
        label: "Continental & Global Club",
        value: `${clubContinental.length + clubGlobal.length}`,
        sub: "European & World Club trophies",
        tone: "gold",
        targetTab: "cups",
      },
      {
        id: "other-comps",
        label: "Other Competitions",
        value: `${otherCompetitions.length}`,
        sub: "Friendlies, testimonials & special cups",
        tone: "crimson",
        targetTab: "page:world",
      },
    ],
    [foreignDomestic.length, foreignNations.length, continentalAndWorldNations.length, clubContinental.length, clubGlobal.length, otherCompetitions.length],
  );

  if (selectedComp) {
    return (
      <CompetitionPage
        competitionId={selectedComp.id}
        intlKey={selectedComp.intlKey}
        clubId={header.club_id}
        onBack={() => setSelectedComp(null)}
      />
    );
  }

  return (
    <div className="v4-portal v4-overview-page">
      {/* ==================== 1. WORLD FOOTBALL ATLAS HERO ==================== */}
      <OverviewHero
        ariaLabel="World Overview"
        kicker={`SEASON ${header.season}/${String((header.season + 1) % 100).padStart(2, "0")} · GLOBAL FOOTBALL ATLAS`}
        title="World Overview"
        subtitle="Other nations' domestic leagues & cups, continental & World Cup tournaments, global club competitions, rankings and awards"
        ribbon={`${foreignNations.length} NATIONS · GLOBAL HUB`}
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("page:international")}>
              International Hub
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("page:awards")}>
              World Awards
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("page:world")}>
              World Hub &amp; Holiday
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("competitions")}>
              All Competitions
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="World competitions KPIs" />
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: OTHER NATIONS + CONTINENTAL & WORLD CUP ==================== */}
      <div className="v4-portal-split is-even">
        <section className="v4-glass-panel" aria-label="Other nations competitions">
          <header className="v4-panel-head">
            <h3>Other Nations&apos; Competitions</h3>
            <button type="button" className="link small" onClick={() => onTab("competitions")}>
              Full Browser →
            </button>
          </header>

          {foreignNations.length > 0 && (
            <div className="v4-ov-nation-bar" role="tablist" aria-label="Filter by nation">
              <button
                type="button"
                className={`v4-ov-nation-chip ${nationFilter === "all" ? "active" : ""}`}
                onClick={() => setNationFilter("all")}
              >
                Top Leagues
              </button>
              <button
                type="button"
                className={`v4-ov-nation-chip ${nationFilter === "followed" ? "active" : ""}`}
                onClick={() => setNationFilter("followed")}
              >
                ★ Followed
              </button>
              {foreignNations.slice(0, 7).map((n) => (
                <button
                  key={n.code}
                  type="button"
                  className={`v4-ov-nation-chip ${nationFilter === n.code ? "active" : ""}`}
                  onClick={() => setNationFilter(n.code)}
                >
                  <Flag code={n.code} size={14} />
                  <span>{n.name}</span>
                </button>
              ))}
            </div>
          )}

          {visibleDomestic.length === 0 ? (
            <p className="muted small">
              {nationFilter === "followed"
                ? "No foreign competitions starred yet. Follow leagues in the Competitions browser to pin them here."
                : "Other nations' domestic competitions will appear once world leagues load."}
            </p>
          ) : (
            <div className="v4-ov-card-grid">
              {visibleDomestic.map((entry) => (
                <button
                  key={`${entry.competition_id ?? ""}-${entry.nation}-${entry.name}`}
                  type="button"
                  className="v4-ov-comp-card"
                  onClick={() => setSelectedComp({ id: entry.competition_id, intlKey: entry.intl_key })}
                >
                  <div className="v4-ov-comp-top">
                    <Flag code={entry.nation} size={22} />
                    <div style={{ minWidth: 0 }}>
                      <strong>{entry.name}</strong>
                      <span className="v4-ov-row-sub">{entry.nation_name} · {entry.subtitle}</span>
                    </div>
                  </div>
                  <div className="v4-ov-comp-meta">
                    <span>{entry.holder ? `Holders: ${entry.holder}` : entry.kind}</span>
                    <span className="link">Open →</span>
                  </div>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="v4-glass-panel" aria-label="Continental and World Cup competitions">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Continental &amp; World Cup</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="Major tournament type">
                <button
                  type="button"
                  className={majorTab === "nation" ? "active" : ""}
                  onClick={() => setMajorTab("nation")}
                >
                  World &amp; Intl ({continentalAndWorldNations.length})
                </button>
                <button
                  type="button"
                  className={majorTab === "club_cont" ? "active" : ""}
                  onClick={() => setMajorTab("club_cont")}
                >
                  Continental ({clubContinental.length})
                </button>
                <button
                  type="button"
                  className={majorTab === "club_global" ? "active" : ""}
                  onClick={() => setMajorTab("club_global")}
                >
                  Global Club ({clubGlobal.length})
                </button>
              </div>
            </div>
            <button type="button" className="link small" onClick={() => onTab("page:international")}>
              International →
            </button>
          </header>

          {shownMajor.length === 0 ? (
            <p className="muted small">No tournaments listed in this tier right now.</p>
          ) : (
            <div className="v4-ov-list">
              {shownMajor.map((entry) => (
                <button
                  key={`${entry.competition_id ?? ""}-${entry.intl_key ?? entry.name}`}
                  type="button"
                  className={`v4-ov-row ${entry.user_in ? "is-mine" : ""}`}
                  onClick={() => setSelectedComp({ id: entry.competition_id, intlKey: entry.intl_key })}
                >
                  <div className="v4-ov-row-main">
                    {entry.level > 0 && entry.kind === "continental" ? (
                      <EuroBadge level={entry.level} size={28} />
                    ) : entry.nation && entry.nation !== "EUR" && entry.nation !== "INT" ? (
                      <Flag code={entry.nation} size={20} />
                    ) : (
                      <span aria-hidden="true" style={{ fontSize: 18 }}>🌍</span>
                    )}
                    <div className="v4-ov-row-text">
                      <span className="v4-ov-row-title">{entry.name}</span>
                      <span className="v4-ov-row-sub">
                        {entry.subtitle}{entry.holder ? ` · Holders: ${entry.holder}` : ""}
                      </span>
                    </div>
                  </div>
                  <div className="v4-ov-row-right">
                    {entry.user_in && <span className="v4-ov-pill tone-volt">Club In</span>}
                    <span className="v4-ov-pill tone-cyan">Open →</span>
                  </div>
                </button>
              ))}
            </div>
          )}
        </section>
      </div>

      {/* ==================== 3. LOWER BROADCAST RAIL ==================== */}
      <div className="v4-lower-grid">
        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Other Competitions</h3>
            <button type="button" className="link small" onClick={() => onTab("competitions")}>
              Explore →
            </button>
          </header>
          {otherCompetitions.length === 0 ? (
            <p className="muted small">Friendlies, testimonials, and exhibition tournaments appear here.</p>
          ) : (
            <div className="v4-ov-list">
              {otherCompetitions.slice(0, 5).map((entry) => (
                <button
                  key={`${entry.competition_id ?? ""}-${entry.intl_key ?? entry.name}`}
                  type="button"
                  className="v4-ov-row"
                  onClick={() => setSelectedComp({ id: entry.competition_id, intlKey: entry.intl_key })}
                >
                  <div className="v4-ov-row-text">
                    <span className="v4-ov-row-title">{entry.name}</span>
                    <span className="v4-ov-row-sub">{entry.subtitle || entry.nation_name}</span>
                  </div>
                  <span className="v4-ov-pill">Open</span>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Nation Coefficients</h3>
            <button type="button" className="link small" onClick={() => onTab("page:awards")}>
              Awards →
            </button>
          </header>
          {nationRankings.length === 0 ? (
            <p className="muted small">Continental nation rankings &amp; European slots will display once European football is underway.</p>
          ) : (
            <div className="v4-ov-list">
              {nationRankings.map((rk) => (
                <div key={rk.code} className="v4-ov-row">
                  <div className="v4-ov-row-main">
                    <span className="v4-ov-pos-badge">#{rk.rank}</span>
                    <Flag code={rk.code} size={18} />
                    <div className="v4-ov-row-text">
                      <span className="v4-ov-row-title">{rk.name}</span>
                      <span className="v4-ov-row-sub">{rk.places}</span>
                    </div>
                  </div>
                  <span className="v4-ov-pill tone-gold">{rk.coefficient.toFixed(2)}</span>
                </div>
              ))}
            </div>
          )}
        </section>

        <OverviewShortcuts
          title="World Shortcuts"
          actionLabel="World Hub"
          actionTab="page:world"
          onTab={onTab}
          items={[
            { label: "International", sub: "World Cup & national teams", targetTab: "page:international" },
            { label: "Awards", sub: "Global honours & Ballon d'Or", targetTab: "page:awards" },
            { label: "Companies", sub: "Sponsors & kit makers", targetTab: "companies" },
            { label: "World Hub", sub: "Holiday, rules & game speed", targetTab: "page:world" },
          ]}
        />
      </div>
    </div>
  );
}
