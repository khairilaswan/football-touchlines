import { useEffect, useMemo, useState } from "react";
import { api } from "../../api";
import type { CompetitionHubEntry, CompetitionsHubView, Id } from "../../types";
import Tabs from "../../ui/Tabs";
import Flag from "../../intl/Flag";
import EuroBadge from "../../ui/EuroBadge";
import { useFollows } from "../../ui/FollowStore";
import { usePrefs } from "../../ui/prefs";
import { useCareerModule } from "../../layout/context";
import CompetitionsCardsV3 from "./CompetitionsCardsV3";

type MainCat = "club" | "nation";
type ClubSub = "domestic" | "continental" | "global" | "other";
type NationSub = "continental" | "world" | "other";

function HubCard({
  entry,
  onOpen,
}: {
  entry: CompetitionHubEntry;
  onOpen: (id: Id | null, intlKey: string | null) => void;
}) {
  const follows = useFollows();
  const followId =
    entry.competition_id ??
    (entry.intl_key ? Array.from(entry.intl_key).reduce((acc, ch) => acc * 31 + ch.charCodeAt(0), 7) : null);
  const followed = followId !== null && follows.has("competition", followId);

  return (
    <div
      className={`comp-hub-card ${entry.user_in ? "user-in" : ""}`}
      role="button"
      tabIndex={0}
      onClick={() => onOpen(entry.competition_id, entry.intl_key)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onOpen(entry.competition_id, entry.intl_key);
        }
      }}
    >
      <div className="row spread tight">
        <div className="row tight">
          {entry.level > 0 && entry.kind === "continental" ? (
            <EuroBadge level={entry.level} size={34} />
          ) : entry.nation && entry.nation !== "EUR" && entry.nation !== "INT" ? (
            <Flag code={entry.nation} size={24} />
          ) : (
            <span className="comp-hub-icon" aria-hidden="true">
              {entry.kind === "global" || entry.nation === "INT" ? "🌍" : entry.kind === "friendly" ? "🤝" : "🏆"}
            </span>
          )}
          <div>
            <strong>{entry.name}</strong>
            <div className="muted small">{entry.subtitle}</div>
          </div>
        </div>
        {followId !== null && (
          <button
            type="button"
            className="link small"
            title={followed ? "Unfollow competition" : "Follow competition"}
            onClick={(e) => {
              e.stopPropagation();
              follows.toggle("competition", followId, entry.name);
            }}
          >
            {followed ? "★" : "☆"}
          </button>
        )}
      </div>
      <div className="row spread muted small" style={{ marginTop: 8 }}>
        <span>
          {entry.holder ? `Holders: ${entry.holder}` : entry.nation_name}
        </span>
        <span className="row tight">
          {entry.user_in && <span className="tag good">Active</span>}
          {entry.matches_played > 0 && <span>{entry.matches_played} played</span>}
          <span className="link">Open →</span>
        </span>
      </div>
    </div>
  );
}

/**
 * Categorized Competitions Menu:
 *  - Club Competitions: Domestic (Leagues & Cups), Continental (Supereuro, Premieuro, Segundoeuro, Supereuro Cup),
 *    Global (World Club Championship), and Other (Friendlies & Testimonials).
 *  - Nation Competitions: Continental (Euro Crown, Euro Nations Series), World (Globe Cup & Qualifiers), and Friendlies.
 */
export default function CompetitionsHub({
  refresh,
  onOpenCompetition,
}: {
  refresh: number;
  onOpenCompetition: (id: Id | null, intlKey: string | null) => void;
}) {
  const [prefs] = usePrefs();
  const careerCtx = useCareerModule();
  const [hub, setHub] = useState<CompetitionsHubView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [v3Mode, setV3Mode] = useState<"cards" | "browse">("cards");
  const [main, setMain] = useState<MainCat>("club");
  const [clubSub, setClubSub] = useState<ClubSub>("continental");
  const [nationSub, setNationSub] = useState<NationSub>("continental");
  const [nationFilter, setNationFilter] = useState<string>("all");
  const [search, setSearch] = useState("");

  useEffect(() => {
    api
      .competitionsHub()
      .then((h) => {
        setHub(h);
        setNationFilter((prev) => (prev === "all" && h.own_nation ? h.own_nation : prev));
      })
      .catch((e) => setError(String(e)));
  }, [refresh]);

  const domesticNations = useMemo(() => {
    if (!hub) return [];
    const seen = new Map<string, string>();
    for (const e of hub.club_domestic) {
      if (!seen.has(e.nation)) seen.set(e.nation, e.nation_name);
    }
    return Array.from(seen.entries());
  }, [hub]);

  if (error) return <p className="error">{error}</p>;
  if (!hub) return <p className="muted">Loading competitions…</p>;

  const isV3Cards = (prefs.uiVersion === "v3" || prefs.uiVersion === "v4") && !!careerCtx?.header;
  const allEntries = [
    ...hub.club_domestic,
    ...hub.club_continental,
    ...hub.club_global,
    ...hub.club_other,
  ];

  if (isV3Cards && v3Mode === "cards") {
    return (
      <div className="stack">
        <div className="v3-comp-bar">
          <div className="v3-scale-seg v3-seg-two" role="tablist" aria-label="Competitions view">
            <button type="button" className="active" onClick={() => setV3Mode("cards")}>
              Active Competition Cards
            </button>
            <button type="button" onClick={() => setV3Mode("browse")}>
              All World Competitions
            </button>
          </div>
        </div>
        <CompetitionsCardsV3
          header={careerCtx.header}
          entries={allEntries}
          refresh={refresh}
          onOpenCompetition={onOpenCompetition}
        />
      </div>
    );
  }

  const q = search.trim().toLowerCase();
  const filterEntries = (list: CompetitionHubEntry[]) =>
    list.filter((e) => !q || e.name.toLowerCase().includes(q) || e.nation_name.toLowerCase().includes(q) || e.subtitle.toLowerCase().includes(q));

  const domesticShown = filterEntries(
    hub.club_domestic.filter((e) => nationFilter === "all" || e.nation === nationFilter),
  );
  const domesticLeagues = domesticShown.filter((e) => e.kind === "league");
  const domesticCups = domesticShown.filter((e) => e.kind === "cup");

  return (
    <div className="stack">
      {isV3Cards && (
        <div className="v3-comp-bar">
          <div className="v3-scale-seg v3-seg-two" role="tablist" aria-label="Competitions view">
            <button type="button" onClick={() => setV3Mode("cards")}>
              Active Competition Cards
            </button>
            <button type="button" className="active" onClick={() => setV3Mode("browse")}>
              All World Competitions
            </button>
          </div>
        </div>
      )}
      <header className="page-head spread">
        <div>
          <h1>Competitions</h1>
          <p className="muted small">
            Browse every club and international competition — click any competition to open its dedicated full page.
          </p>
        </div>
        <input
          type="search"
          placeholder="Filter competitions…"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          style={{ width: 220 }}
        />
      </header>

      <Tabs
        tabs={[
          ["club", "Club Competitions", hub.club_domestic.length + hub.club_continental.length + hub.club_global.length + hub.club_other.length],
          ["nation", "International & Nation Competitions", hub.nation_continental.length + hub.nation_world.length + hub.nation_other.length],
        ]}
        value={main}
        onChange={(v) => setMain(v as MainCat)}
      />

      {main === "club" && (
        <div className="stack">
          <div className="row tight">
            {(
              [
                ["domestic", `Domestic (${hub.club_domestic.length})`],
                ["continental", `Continental (${hub.club_continental.length})`],
                ["global", `World / Global (${hub.club_global.length})`],
                ["other", `Other & Friendlies (${hub.club_other.length})`],
              ] as [ClubSub, string][]
            ).map(([k, lbl]) => (
              <button key={k} type="button" className={`chip ${clubSub === k ? "active" : ""}`} onClick={() => setClubSub(k)}>
                {lbl}
              </button>
            ))}
          </div>

          {clubSub === "domestic" && (
            <div className="stack">
              <div className="row tight">
                <button type="button" className={`chip small ${nationFilter === "all" ? "active" : ""}`} onClick={() => setNationFilter("all")}>
                  All Nations
                </button>
                {domesticNations.map(([code, nName]) => (
                  <button
                    key={code}
                    type="button"
                    className={`chip small ${nationFilter === code ? "active" : ""}`}
                    onClick={() => setNationFilter(code)}
                  >
                    <Flag code={code} size={12} /> {nName}
                  </button>
                ))}
              </div>
              {domesticLeagues.length > 0 && (
                <section className="stack">
                  <h3>Domestic Leagues</h3>
                  <div className="comp-hub-grid">
                    {domesticLeagues.map((e) => (
                      <HubCard key={`l-${e.competition_id}`} entry={e} onOpen={onOpenCompetition} />
                    ))}
                  </div>
                </section>
              )}
              {domesticCups.length > 0 && (
                <section className="stack">
                  <h3>Domestic Cups</h3>
                  <div className="comp-hub-grid">
                    {domesticCups.map((e) => (
                      <HubCard key={`c-${e.competition_id}`} entry={e} onOpen={onOpenCompetition} />
                    ))}
                  </div>
                </section>
              )}
            </div>
          )}

          {clubSub === "continental" && (
            <section className="stack">
              <h3>Continental Club Competitions</h3>
              <p className="muted small">The club cups of Europe, South America, Asia, Africa and North America.</p>
              <div className="comp-hub-grid">
                {filterEntries(hub.club_continental).map((e) => (
                  <HubCard key={`eu-${e.competition_id}`} entry={e} onOpen={onOpenCompetition} />
                ))}
              </div>
            </section>
          )}

          {clubSub === "global" && (
            <section className="stack">
              <h3>World Club Competitions</h3>
              <div className="comp-hub-grid">
                {filterEntries(hub.club_global).map((e) => (
                  <HubCard key={`gl-${e.intl_key}`} entry={e} onOpen={onOpenCompetition} />
                ))}
              </div>
            </section>
          )}

          {clubSub === "other" && (
            <section className="stack">
              <h3>Friendlies, Testimonials & Exhibitions</h3>
              <div className="comp-hub-grid">
                {filterEntries(hub.club_other).map((e) => (
                  <HubCard key={`ot-${e.intl_key}`} entry={e} onOpen={onOpenCompetition} />
                ))}
              </div>
            </section>
          )}
        </div>
      )}

      {main === "nation" && (
        <div className="stack">
          <div className="row tight">
            {(
              [
                ["continental", `Continental (${hub.nation_continental.length})`],
                ["world", `World (${hub.nation_world.length})`],
                ["other", `Friendlies (${hub.nation_other.length})`],
              ] as [NationSub, string][]
            ).map(([k, lbl]) => (
              <button key={k} type="button" className={`chip ${nationSub === k ? "active" : ""}`} onClick={() => setNationSub(k)}>
                {lbl}
              </button>
            ))}
          </div>

          {nationSub === "continental" && (
            <section className="stack">
              <h3>Continental National Competitions</h3>
              <p className="muted small">Every continent&apos;s championship, the Euro Nations Series and continental qualifying.</p>
              <div className="comp-hub-grid">
                {filterEntries(hub.nation_continental).map((e) => (
                  <HubCard key={`nc-${e.intl_key}`} entry={e} onOpen={onOpenCompetition} />
                ))}
              </div>
            </section>
          )}

          {nationSub === "world" && (
            <section className="stack">
              <h3>World National Competitions</h3>
              <p className="muted small">The Globe Cup and worldwide confederation qualifying campaigns.</p>
              <div className="comp-hub-grid">
                {filterEntries(hub.nation_world).map((e) => (
                  <HubCard key={`nw-${e.intl_key}`} entry={e} onOpen={onOpenCompetition} />
                ))}
              </div>
            </section>
          )}

          {nationSub === "other" && (
            <section className="stack">
              <h3>International Friendlies</h3>
              <div className="comp-hub-grid">
                {filterEntries(hub.nation_other).map((e) => (
                  <HubCard key={`no-${e.intl_key}`} entry={e} onOpen={onOpenCompetition} />
                ))}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
