import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { studioApi } from "./api";
import { StudioIcon } from "./icons";
import { useStudioJob } from "./jobs";
import type { BrowseFilters, BrowseFound, BrowseWho, BulkPlan, Target } from "./types";
import { targetKey } from "./types";
import type { Id, ImageQuality } from "../types";
import "./studio.css";

const WHO: [BrowseWho, string][] = [
  ["players", "Players"],
  ["staff", "Staff"],
  ["clubs", "Clubs"],
];

const QUALITIES: [ImageQuality, string][] = [
  ["draft", "Draft"],
  ["standard", "Standard"],
  ["high", "High"],
];

/**
 * The studio's browser: find players, staff and clubs by name, club,
 * league and nationality, open one in the studio, or tick many and draw
 * the same kinds of picture for all of them in the background.
 */
export default function StudioBrowser({ onClose, onOpen }: { onClose: () => void; onOpen: (t: Target) => void }) {
  const [who, setWho] = useState<BrowseWho>("players");
  const [text, setText] = useState("");
  const [league, setLeague] = useState<Id | null>(null);
  const [club, setClub] = useState<Id | null>(null);
  const [nation, setNation] = useState<string | null>(null);
  const [filters, setFilters] = useState<BrowseFilters | null>(null);
  const [found, setFound] = useState<BrowseFound | null>(null);
  const [picked, setPicked] = useState<Map<string, Target>>(new Map());
  const [kindOpts, setKindOpts] = useState<{ key: string; label: string }[]>([]);
  const [kinds, setKinds] = useState<Set<string>>(new Set());
  const [quality, setQuality] = useState<ImageQuality>("standard");
  const [skipDone, setSkipDone] = useState(true);
  const [plan, setPlan] = useState<BulkPlan | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const job = useStudioJob();

  useEffect(() => {
    studioApi.filters().then(setFilters).catch((e) => setError(String(e)));
    studioApi.open({ kind: "user" }).then((v) => setQuality(v.quality)).catch(() => {});
  }, []);

  // A new list: new kinds (portrait first for people, crest first for clubs), nothing ticked.
  useEffect(() => {
    setPicked(new Map());
    studioApi
      .kinds(who)
      .then((k) => {
        setKindOpts(k);
        setKinds(new Set(k.slice(0, 1).map((x) => x.key)));
      })
      .catch((e) => setError(String(e)));
  }, [who]);

  // Search as the player types, and again as new pictures come in.
  const [fresh, setFresh] = useState(0);
  useEffect(() => {
    let t: ReturnType<typeof setTimeout> | undefined;
    const un = listen("studio-changed", () => {
      clearTimeout(t);
      t = setTimeout(() => setFresh((n) => n + 1), 800);
    });
    return () => {
      clearTimeout(t);
      un.then((f) => f());
    };
  }, []);
  useEffect(() => {
    const t = setTimeout(() => {
      studioApi
        .search({ who, text, club, league, nation })
        .then(setFound)
        .catch((e) => setError(String(e)));
    }, 200);
    return () => clearTimeout(t);
  }, [who, text, club, league, nation, fresh]);

  const targets = useMemo(() => Array.from(picked.values()), [picked]);
  useEffect(() => {
    if (!targets.length || !kinds.size) return setPlan(null);
    studioApi
      .bulkPlan({ targets, kinds: Array.from(kinds), quality, style: null, skip_done: skipDone })
      .then(setPlan)
      .catch(() => setPlan(null));
  }, [targets, kinds, skipDone, quality]);

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", k, true);
    return () => window.removeEventListener("keydown", k, true);
  }, [onClose]);

  const clubs = useMemo(() => (filters ? filters.clubs.filter((c) => league === null || c.league === league) : []), [filters, league]);
  const rows = found?.rows ?? [];
  const allShown = rows.length > 0 && rows.every((r) => picked.has(targetKey(r.target)));
  const toggle = (t: Target) =>
    setPicked((m) => {
      const n = new Map(m);
      const k = targetKey(t);
      if (n.has(k)) n.delete(k);
      else n.set(k, t);
      return n;
    });
  const toggleShown = () =>
    setPicked((m) => {
      const n = new Map(m);
      for (const r of rows) {
        if (allShown) n.delete(targetKey(r.target));
        else n.set(targetKey(r.target), r.target);
      }
      return n;
    });
  const toggleKind = (k: string) =>
    setKinds((s) => {
      const n = new Set(s);
      if (n.has(k)) n.delete(k);
      else n.add(k);
      return n;
    });
  const start = async () => {
    setError(null);
    try {
      const r = await studioApi.bulk({ targets, kinds: Array.from(kinds), quality, style: null, skip_done: skipDone });
      setNote(
        r.count
          ? `Drawing ${r.count} picture${r.count === 1 ? "" : "s"} in the background, one after another. The corner card shows each one, with Cancel. You can close this and keep playing.`
          : "Nothing to draw: they all have these pictures already.",
      );
      setPicked(new Map());
    } catch (e) {
      setError(String(e));
    }
  };
  const est = plan ? Math.round((plan.count * (quality === "draft" ? 0.4 : quality === "high" ? 2.5 : 1.2)) / 1) : 0;

  return (
    <div className="studio-backdrop studio-browse-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="studio studio-browser" role="dialog" aria-label="Image studio browser">
        <header className="studio-head">
          <div className="studio-who">
            <div className="studio-browse-mark">
              <StudioIcon name="search" size={24} />
            </div>
            <div>
              <div className="studio-eyebrow">Image studio</div>
              <h2>Browse and draw in bulk</h2>
              <div className="studio-sub">Find anyone or any club, open them in the studio, or tick many and draw their pictures in one go.</div>
            </div>
          </div>
          <div className="studio-head-right">
            <button className="studio-icon-btn" onClick={onClose} aria-label="Close">
              <StudioIcon name="close" />
            </button>
          </div>
        </header>

        <div className="studio-browse-body">
          <section className="studio-browse-list">
            <div className="studio-browse-filters">
              <div className="studio-seg">
                {WHO.map(([k, label]) => (
                  <button key={k} className={who === k ? "active" : ""} onClick={() => setWho(k)}>
                    {label}
                  </button>
                ))}
              </div>
              <input className="studio-input" placeholder="Search by name" value={text} onChange={(e) => setText(e.target.value)} autoFocus />
              <select
                className="studio-select"
                value={league ?? ""}
                onChange={(e) => {
                  setLeague(e.target.value ? Number(e.target.value) : null);
                  setClub(null);
                }}
                aria-label="League"
              >
                <option value="">Every league</option>
                {filters?.leagues.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name} ({l.parent})
                  </option>
                ))}
              </select>
              {who !== "clubs" && (
                <select className="studio-select" value={club ?? ""} onChange={(e) => setClub(e.target.value ? Number(e.target.value) : null)} aria-label="Club">
                  <option value="">Every club</option>
                  {clubs.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              )}
              <select className="studio-select" value={nation ?? ""} onChange={(e) => setNation(e.target.value || null)} aria-label="Nationality">
                <option value="">{who === "clubs" ? "Every country" : "Every nationality"}</option>
                {filters?.nations.map((n) => (
                  <option key={n.code} value={n.code}>
                    {n.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="studio-browse-count">
              <label>
                <input type="checkbox" checked={allShown} onChange={toggleShown} disabled={!rows.length} /> Tick all shown
              </label>
              <span>
                {found ? (found.total > rows.length ? `Showing ${rows.length} of ${found.total}. Narrow the search to see the rest.` : `${found.total} found`) : "Searching…"}
              </span>
            </div>

            <div className="studio-browse-rows">
              {rows.map((r) => {
                const k = targetKey(r.target);
                return (
                  <div key={k} className={`studio-browse-row ${picked.has(k) ? "on" : ""}`} onClick={() => toggle(r.target)}>
                    <input type="checkbox" checked={picked.has(k)} onChange={() => toggle(r.target)} onClick={(e) => e.stopPropagation()} aria-label={`Tick ${r.name}`} />
                    <span className="studio-browse-thumb">{r.thumb ? <img src={r.thumb} alt="" /> : <i>{r.name.split(" ").map((w) => w[0]).slice(0, 2).join("")}</i>}</span>
                    <span className="studio-browse-name">
                      <strong>{r.name}</strong>
                      <small>
                        {r.detail} · {r.nation}
                      </small>
                    </span>
                    <span className="studio-browse-pics">{r.pictures ? `${r.pictures} picture${r.pictures === 1 ? "" : "s"}` : "No pictures"}</span>
                    <button
                      className="studio-job-btn"
                      onClick={(e) => {
                        e.stopPropagation();
                        onOpen(r.target);
                      }}
                    >
                      Open
                    </button>
                  </div>
                );
              })}
              {found && !rows.length && <p className="studio-hint">Nobody matches. Try fewer filters.</p>}
            </div>
          </section>

          <aside className="studio-browse-side">
            <h4>Draw for the ticked ones</h4>
            <p className="studio-hint">
              {picked.size ? `${picked.size} ticked.` : "Tick people or clubs on the left."}{" "}
              {who === "clubs"
                ? "Each club's colours and name go into every picture."
                : "Everyone's own profile picture is used as their likeness when the engine can take a reference picture."}
            </p>
            <h4>Pictures</h4>
            <div className="studio-browse-kinds">
              {kindOpts.map((k) => (
                <label key={k.key} className={kinds.has(k.key) ? "on" : ""}>
                  <input type="checkbox" checked={kinds.has(k.key)} onChange={() => toggleKind(k.key)} /> {k.label}
                </label>
              ))}
            </div>
            <div className="studio-quality">
              <span>Quality</span>
              <div className="studio-seg">
                {QUALITIES.map(([k, label]) => (
                  <button key={k} className={quality === k ? "active" : ""} onClick={() => setQuality(k)}>
                    {label}
                  </button>
                ))}
              </div>
            </div>
            <label className="studio-browse-skip">
              <input type="checkbox" checked={skipDone} onChange={(e) => setSkipDone(e.target.checked)} /> Skip pictures they already have
            </label>
            {plan && (
              <p className="studio-hint">
                {plan.count} picture{plan.count === 1 ? "" : "s"} to draw
                {plan.skipped ? `, ${plan.skipped} skipped because they have one` : ""}
                {plan.capped ? `, ${plan.capped} left for another run (400 at most at once)` : ""}.{" "}
                {plan.count > 0 && `On a 16 GB card that is roughly ${est < 60 ? est <= 1 ? "a minute" : `${est} minutes` : `${(est / 60).toFixed(1)} hours`}.`}
              </p>
            )}
            <button className="studio-go" disabled={!plan?.count || !!job} onClick={start}>
              <StudioIcon name="layers" size={18} />
              {job ? "The studio is drawing (see the corner card)" : plan?.count ? `Draw ${plan.count} picture${plan.count === 1 ? "" : "s"}` : "Draw"}
            </button>
            {note && <p className="studio-note">{note}</p>}
            {error && <p className="studio-error">{error}</p>}
          </aside>
        </div>
      </div>
    </div>
  );
}
