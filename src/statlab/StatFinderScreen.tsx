import { useEffect, useMemo, useState } from "react";
import Tabs from "../ui/Tabs";
import { statApi } from "./api";
import Finder from "./Finder";
import ImpactTab from "./ImpactTab";
import MatchLog from "./MatchLog";
import type { Insight, Query, SavedView, StatLabView } from "./types";
import { DEFAULT_QUERY } from "./types";
import "./statlab.css";

type Section = "insights" | "finder" | "impact" | "log";

const CATS = ["All", "Players", "Tactics", "Timing", "Venue", "Opposition", "Match flow", "Competition", "Team", "Form"];

/**
 * Stat Finder: notable facts found automatically, a question builder for
 * your own ("have we lost when X started?"), every player's record with and
 * without him, and the full match log.
 */
export default function StatFinderScreen({ refresh, onPlayer }: { refresh: number; onPlayer: (id: number) => void }) {
  const [view, setView] = useState<StatLabView | null>(null);
  const [error, setError] = useState("");
  const [section, setSection] = useState<Section>("insights");
  const [query, setQuery] = useState<Query>(DEFAULT_QUERY);

  useEffect(() => {
    let cancelled = false;
    statApi
      .view()
      .then((v) => {
        if (cancelled) return;
        setView(v);
        setError("");
      })
      .catch((e) => {
        if (cancelled) return;
        setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [refresh]);

  const open = (q: Query) => {
    setQuery({ ...DEFAULT_QUERY, ...q });
    setSection("finder");
  };
  const setSaved = (saved: SavedView[]) => setView((v) => (v ? { ...v, saved } : v));

  if (error) return <p className="error">{error}</p>;
  if (!view) return <p className="muted">Loading…</p>;

  return (
    <div className="sf">
      <Tabs
        header
        value={section}
        onChange={setSection}
        tabs={[
          ["insights", "Insights", view.insights.length || undefined, "Notable records the analysts found by themselves"],
          ["finder", "Stat Finder", undefined, "Build your own question with filters"],
          ["impact", "With and without", undefined, "Every player's record when he plays and when he doesn't"],
          ["log", "Match log", view.total || undefined, "Every match, searchable"],
        ]}
      />
      {view.total === 0 && (
        <section className="card sf-empty">
          <h3>No matches yet</h3>
          <p className="muted">Every match {view.club} plays is kept here in detail: line-ups, substitutions, goal minutes and shapes. Play a match and the analysts start finding patterns.</p>
        </section>
      )}
      {section === "insights" && <InsightsTab view={view} onOpen={open} onSaved={setSaved} />}
      {section === "finder" && <Finder view={view} query={query} setQuery={setQuery} onPlayer={onPlayer} onSaved={setSaved} />}
      {section === "impact" && <ImpactTab view={view} onOpen={open} onPlayer={onPlayer} />}
      {section === "log" && <MatchLog view={view} onPlayer={onPlayer} />}
    </div>
  );
}

function InsightsTab({ view, onOpen, onSaved }: { view: StatLabView; onOpen: (q: Query) => void; onSaved: (s: SavedView[]) => void }) {
  const [cat, setCat] = useState("All");
  const [tone, setTone] = useState<"all" | "good" | "bad">("all");
  const [text, setText] = useState("");
  const [pinned, setPinned] = useState<Set<string>>(new Set());
  const [saveErr, setSaveErr] = useState("");

  const counts = useMemo(() => {
    const m = new Map<string, number>();
    for (const i of view.insights) m.set(i.category, (m.get(i.category) ?? 0) + 1);
    return m;
  }, [view.insights]);

  const shown = view.insights.filter(
    (i) => (cat === "All" || i.category === cat) && (tone === "all" || i.tone === tone) && (!text.trim() || (i.headline + " " + i.detail).toLowerCase().includes(text.trim().toLowerCase())),
  );

  const pin = (i: Insight) => {
    statApi
      .save(i.headline.replace(/\.$/, ""), i.query)
      .then((s) => {
        onSaved(s);
        setPinned((p) => new Set(p).add(i.id));
        setSaveErr("");
      })
      .catch((e) => setSaveErr(String(e)));
  };
  const unpin = (id: number) =>
    statApi
      .unsave(id)
      .then((s) => {
        onSaved(s);
        setSaveErr("");
      })
      .catch((e) => setSaveErr(String(e)));

  return (
    <div className="sf-insights">
      {saveErr && <p className="error small">{saveErr}</p>}
      <div className="sf-summary">
        <div className="sf-tile">
          <span className="sf-tile-label">This season</span>
          <span className="sf-tile-num">{view.this_season}</span>
          <span className="muted small">matches recorded</span>
        </div>
        <div className="sf-tile">
          <span className="sf-tile-label">All seasons</span>
          <span className="sf-tile-num">{view.total}</span>
          <span className="muted small">in the book</span>
        </div>
        <div className="sf-tile">
          <span className="sf-tile-label">Notable records</span>
          <span className="sf-tile-num">{view.insights.length}</span>
          <span className="muted small">
            {view.insights.filter((i) => i.tone === "good").length} good, {view.insights.filter((i) => i.tone === "bad").length} worrying
          </span>
        </div>
        {view.no_lineups > 0 && (
          <p className="muted small sf-note" data-tip="These results were played before the Stat Finder existed. Questions about who played skip them; goals, venues and opponents still count.">
            {view.no_lineups} earlier {view.no_lineups === 1 ? "match has" : "matches have"} no line-up data.
          </p>
        )}
      </div>

      {view.saved.length > 0 && (
        <section className="card">
          <h3>My saved stats</h3>
          <div className="sf-saved">
            {view.saved.map((s) => (
              <div key={s.id} className={`sf-saved-row tone-${s.tone}`}>
                <div className="sf-saved-text">
                  <strong>{s.name}</strong>
                  <span>{s.headline}</span>
                </div>
                <button className="link" onClick={() => onOpen(s.query)}>
                  Open
                </button>
                <button className="link muted" onClick={() => unpin(s.id)} data-tip="Remove from saved stats">
                  Remove
                </button>
              </div>
            ))}
          </div>
        </section>
      )}

      <div className="sf-filterbar">
        <input className="sf-search" placeholder="Search insights: a player, “back five”, “first 15”…" value={text} onChange={(e) => setText(e.target.value)} />
        <div className="sf-seg" role="group" aria-label="Tone">
          {(
            [
              ["all", "All"],
              ["good", "Good news"],
              ["bad", "Worrying"],
            ] as const
          ).map(([k, l]) => (
            <button key={k} className={tone === k ? "on" : ""} onClick={() => setTone(k)}>
              {l}
            </button>
          ))}
        </div>
      </div>
      <div className="sf-chips">
        {CATS.filter((c) => c === "All" || counts.has(c)).map((c) => (
          <button key={c} className={cat === c ? "on" : ""} onClick={() => setCat(c)}>
            {c}
            <span className="muted">{c === "All" ? view.insights.length : counts.get(c)}</span>
          </button>
        ))}
      </div>

      {shown.length === 0 ? (
        <section className="card">
          <p className="muted">
            {view.insights.length === 0
              ? "No standout records yet. They appear once a few matches are played: perfect runs with a player, shapes that never concede early, and the like."
              : "No insights match these filters."}
          </p>
        </section>
      ) : (
        <div className="sf-grid">
          {shown.map((i) => (
            <article key={i.id} className={`sf-card tone-${i.tone}`}>
              <div className="sf-card-top">
                <span className="sf-cat">{i.category}</span>
                <span className="muted small">{i.n} matches</span>
              </div>
              <p className="sf-card-head">{i.headline}</p>
              {i.detail && <p className="muted small sf-card-detail">{i.detail}</p>}
              <div className="sf-card-foot">
                <button className="link" onClick={() => onOpen(i.query)}>
                  Open in Stat Finder →
                </button>
                <button className="link muted" disabled={pinned.has(i.id)} onClick={() => pin(i)} data-tip="Keep this stat on top of the Insights tab; it updates after every match">
                  {pinned.has(i.id) ? "Saved" : "Save"}
                </button>
              </div>
            </article>
          ))}
        </div>
      )}
    </div>
  );
}
