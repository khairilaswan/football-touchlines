import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { listen } from "@tauri-apps/api/event";
import { studioApi } from "./api";
import { refreshArt } from "./art";
import { StudioIcon } from "./icons";
import { useStudioJob } from "./jobs";
import type { BrowseFilters, BrowseFound, BrowseWho, BulkPlan, Target } from "./types";
import { targetKey } from "./types";
import type { Id, ImageQuality } from "../types";
import { isTopBackdrop, nextModalZ } from "../ui/modalStack";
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

const QUICK_BATCHES: {
  key: "starting_xi" | "full_squad" | "staff" | "league_crests" | "club_kits" | "club_brand";
  label: string;
  tip: string;
}[] = [
  { key: "starting_xi", label: "Starting XI", tip: "Draw portraits for your current starting XI (skips anyone who already has one)" },
  { key: "full_squad", label: "Full Squad", tip: "Draw portraits for every senior player at your club" },
  { key: "staff", label: "Coaching Staff", tip: "Draw portraits for your club's staff" },
  { key: "club_kits", label: "Club Kits", tip: "Draw all 5 club kits (home, away, third, keeper, training) with your crest & sponsors" },
  { key: "club_brand", label: "Club Brand", tip: "Draw your club's crest, stadium exterior, interior, and matchday poster" },
  { key: "league_crests", label: "League Crests", tip: "Draw crests for every club in your division" },
];

const BULK_STYLES: [string, string][] = [
  ["", "Default style"],
  ["photo", "Photo"],
  ["editorial", "Editorial"],
  ["card", "Trading card"],
  ["painted", "Oil painting"],
  ["comic", "Comic"],
  ["retro", "Retro"],
];

function fmtBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function readAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result));
    r.onerror = () => reject(new Error(`Could not read ${file.name}`));
    r.readAsDataURL(file);
  });
}

/**
 * The studio's browser: find players, staff and clubs by name, club,
 * league, nationality and art coverage; open one in the studio, or tick
 * many and draw the same kinds of picture for all of them in the background.
 */
export default function StudioBrowser({ onClose, onOpen }: { onClose: () => void; onOpen: (t: Target) => void }) {
  const backdropRef = useRef<HTMLDivElement>(null);
  const [zIndex] = useState(() => nextModalZ());
  const [who, setWho] = useState<BrowseWho>("players");
  const [text, setText] = useState("");
  const [league, setLeague] = useState<Id | null>(null);
  const [club, setClub] = useState<Id | null>(null);
  const [nation, setNation] = useState<string | null>(null);
  const [artFilter, setArtFilter] = useState<"all" | "missing" | "done">("all");
  const [filters, setFilters] = useState<BrowseFilters | null>(null);
  const [found, setFound] = useState<BrowseFound | null>(null);
  const [picked, setPicked] = useState<Map<string, Target>>(new Map());
  const [kindOpts, setKindOpts] = useState<{ key: string; label: string }[]>([]);
  const [kinds, setKinds] = useState<Set<string>>(new Set());
  const [quality, setQuality] = useState<ImageQuality>("standard");
  const [bulkStyle, setBulkStyle] = useState<string>("");
  const [skipDone, setSkipDone] = useState(true);
  const [plan, setPlan] = useState<BulkPlan | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [storage, setStorage] = useState<{
    total_bytes: number;
    total_pictures: number;
    starred_pictures: number;
    prunable_drafts: number;
    prunable_bytes: number;
    targets_count: number;
  } | null>(null);
  const [confirmPrune, setConfirmPrune] = useState(false);
  const [importMode, setImportMode] = useState<"auto" | "faces" | "crests">("auto");
  const [busyTool, setBusyTool] = useState<string | null>(null);
  const packInput = useRef<HTMLInputElement>(null);
  const job = useStudioJob();

  const reloadStorage = () => {
    studioApi.storageInfo().then(setStorage).catch(() => {});
  };

  useEffect(() => {
    let alive = true;
    studioApi.filters().then((f) => alive && setFilters(f)).catch((e) => alive && setError(String(e)));
    studioApi.open({ kind: "user" }).then((v) => alive && setQuality(v.quality)).catch(() => {});
    reloadStorage();
    return () => {
      alive = false;
    };
  }, []);

  // A new list: new kinds (portrait first for people, crest first for clubs), nothing ticked.
  useEffect(() => {
    let alive = true;
    setPicked(new Map());
    studioApi
      .kinds(who)
      .then((k) => {
        if (!alive) return;
        setKindOpts(k);
        setKinds(new Set(k.slice(0, 1).map((x) => x.key)));
      })
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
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
    let alive = true;
    const t = setTimeout(() => {
      const has_art = artFilter === "all" ? null : artFilter === "done";
      studioApi
        .search({ who, text, club, league, nation, has_art })
        .then((res) => alive && setFound(res))
        .catch((e) => alive && setError(String(e)));
    }, 180);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [who, text, club, league, nation, artFilter, fresh]);

  const targets = useMemo(() => Array.from(picked.values()), [picked]);
  useEffect(() => {
    if (!targets.length || !kinds.size) {
      setPlan(null);
      return;
    }
    let alive = true;
    studioApi
      .bulkPlan({ targets, kinds: Array.from(kinds), quality, style: bulkStyle || null, skip_done: skipDone })
      .then((res) => alive && setPlan(res))
      .catch(() => alive && setPlan(null));
    return () => {
      alive = false;
    };
  }, [targets, kinds, skipDone, quality, bulkStyle]);

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.defaultPrevented && isTopBackdrop(backdropRef.current)) {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", k, true);
    return () => window.removeEventListener("keydown", k, true);
  }, [onClose]);

  const clubs = useMemo(() => (filters ? filters.clubs.filter((c) => league === null || c.league === league) : []), [filters, league]);
  const rows = found?.rows ?? [];
  const allShown = rows.length > 0 && rows.every((r) => picked.has(targetKey(r.target)));
  const coveragePct = found && found.total_all > 0 ? Math.round((found.with_art / found.total_all) * 100) : 0;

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
      const r = await studioApi.bulk({ targets, kinds: Array.from(kinds), quality, style: bulkStyle || null, skip_done: skipDone });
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

  const runQuickBatch = async (
    preset: "starting_xi" | "full_squad" | "staff" | "league_crests" | "club_kits" | "club_brand",
    label: string,
  ) => {
    setError(null);
    setBusyTool(preset);
    try {
      const r = await studioApi.quickBatch(preset, { skipDone, quality, style: bulkStyle || null });
      setNote(
        r.count
          ? `${label}: queued ${r.count} picture${r.count === 1 ? "" : "s"} in the background${r.skipped ? ` (${r.skipped} already done)` : ""}.`
          : `${label}: everything in this batch already has a picture.`,
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusyTool(null);
    }
  };

  const runBulkImport = async (fileList: FileList | null) => {
    if (!fileList || fileList.length === 0) return;
    const files = Array.from(fileList).filter((f) => /^image\/(png|jpe?g|webp)$/i.test(f.type));
    if (files.length === 0) {
      setError("Select PNG, JPEG or WebP images named after player/club names or IDs.");
      return;
    }
    setError(null);
    setBusyTool("import");
    let imported = 0;
    let skipped = 0;
    const sampleDetails: string[] = [];
    try {
      // Batch 10 images per IPC call to keep payloads snappy
      for (let i = 0; i < files.length; i += 10) {
        const chunk = files.slice(i, i + 10);
        const items = await Promise.all(
          chunk.map(async (f) => ({
            filename: f.name,
            data_url: await readAsDataUrl(f),
          })),
        );
        const res = await studioApi.bulkImport(items, importMode);
        imported += res.imported;
        skipped += res.skipped;
        if (sampleDetails.length < 6) {
          sampleDetails.push(...res.details.slice(0, 6 - sampleDetails.length));
        }
      }
      refreshArt();
      setFresh((n) => n + 1);
      reloadStorage();
      setNote(
        `Pack import complete: ${imported} matched & applied, ${skipped} skipped.${
          sampleDetails.length ? ` (${sampleDetails.slice(0, 4).join(" · ")})` : ""
        }`,
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusyTool(null);
    }
  };

  const runPrune = async () => {
    setError(null);
    setBusyTool("prune");
    try {
      const res = await studioApi.pruneDrafts();
      reloadStorage();
      setFresh((n) => n + 1);
      setNote(
        res.removed_pictures > 0
          ? `Pruned ${res.removed_pictures} unused unstarred draft${res.removed_pictures === 1 ? "" : "s"}, freeing ${fmtBytes(res.freed_bytes)}.`
          : "No unused unstarred drafts to prune.",
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusyTool(null);
    }
  };

  const est = plan ? Math.round((plan.count * (quality === "draft" ? 0.4 : quality === "high" ? 2.5 : 1.2)) / 1) : 0;

  return createPortal(
    <div ref={backdropRef} className="studio-backdrop studio-browse-backdrop" style={{ zIndex }} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="studio studio-browser" role="dialog" aria-label="Image studio browser">
        <header className="studio-head">
          <div className="studio-who">
            <div className="studio-browse-mark">
              <StudioIcon name="search" size={24} />
            </div>
            <div>
              <div className="studio-eyebrow">Image studio</div>
              <h2>Browse, batch & import</h2>
              <div className="studio-sub">Find anyone or any club, filter missing art, queue one-click career batches, import packs, or prune drafts.</div>
            </div>
          </div>
          <div className="studio-head-right">
            <button className="studio-icon-btn" onClick={onClose} aria-label="Close">
              <StudioIcon name="close" />
            </button>
          </div>
        </header>

        <div className="studio-quick-bar">
          <div className="studio-quick-group">
            <span className="studio-quick-label">Quick batch:</span>
            {QUICK_BATCHES.map((b) => (
              <button
                key={b.key}
                type="button"
                className="studio-job-btn"
                disabled={!!job || !!busyTool}
                data-tip={b.tip}
                onClick={() => runQuickBatch(b.key, b.label)}
              >
                <StudioIcon name="sparkle" size={13} /> {b.label}
              </button>
            ))}
          </div>
          {storage && (
            <div className="studio-storage-strip">
              <span>
                <strong>{storage.total_pictures}</strong> pics ({fmtBytes(storage.total_bytes)}) · {storage.starred_pictures} ★
              </span>
              {storage.prunable_drafts > 0 &&
                (confirmPrune ? (
                  <>
                    <button
                      type="button"
                      className="studio-job-btn danger"
                      disabled={!!busyTool}
                      onClick={() => {
                        setConfirmPrune(false);
                        runPrune();
                      }}
                    >
                      Confirm prune ({storage.prunable_drafts})
                    </button>
                    <button type="button" className="studio-job-btn" onClick={() => setConfirmPrune(false)}>
                      Cancel
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    className="studio-job-btn"
                    disabled={!!busyTool}
                    data-tip={`Delete ${storage.prunable_drafts} unstarred unused drafts (${fmtBytes(storage.prunable_bytes)})`}
                    onClick={() => setConfirmPrune(true)}
                  >
                    <StudioIcon name="trash" size={13} /> Prune {storage.prunable_drafts} drafts ({fmtBytes(storage.prunable_bytes)})
                  </button>
                ))}
            </div>
          )}
        </div>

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
              <div className="studio-seg">
                {(
                  [
                    ["all", "All"],
                    ["missing", "Missing art"],
                    ["done", "Has art"],
                  ] as const
                ).map(([k, label]) => (
                  <button key={k} className={artFilter === k ? "active" : ""} onClick={() => setArtFilter(k)}>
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
              {found && found.total_all > 0 && (
                <div className="studio-coverage">
                  <span>
                    Coverage: <strong>{found.with_art}</strong> / {found.total_all} ({coveragePct}%)
                  </span>
                  <div className="studio-coverage-bar" aria-hidden="true">
                    <i style={{ width: `${coveragePct}%` }} />
                  </div>
                </div>
              )}
              <span>
                {found ? (found.total > rows.length ? `Showing ${rows.length} of ${found.total}` : `${found.total} shown`) : "Searching…"}
              </span>
            </div>

            <div className="studio-browse-rows">
              {rows.map((r) => {
                const k = targetKey(r.target);
                return (
                  <div key={k} className={`studio-browse-row ${picked.has(k) ? "on" : ""}`} onClick={() => toggle(r.target)}>
                    <input type="checkbox" checked={picked.has(k)} onChange={() => toggle(r.target)} onClick={(e) => e.stopPropagation()} aria-label={`Tick ${r.name}`} />
                    <span className="studio-browse-thumb">{r.thumb ? <img src={r.thumb} alt="" loading="lazy" /> : <i>{r.name.split(" ").map((w) => w[0]).slice(0, 2).join("")}</i>}</span>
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
              <span>Style</span>
              <select className="studio-select" value={bulkStyle} onChange={(e) => setBulkStyle(e.target.value)} aria-label="Bulk art style">
                {BULK_STYLES.map(([k, lbl]) => (
                  <option key={k || "default"} value={k}>
                    {lbl}
                  </option>
                ))}
              </select>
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

            <div className="studio-pack-box">
              <h4>Import Facepack / Logopack</h4>
              <p className="studio-hint">
                Select multiple PNG/JPG/WebP files named by player name, club name, club code, or ID (e.g. <code>John_Smith.png</code> or <code>42.png</code>). Automatically assigned!
              </p>
              <div className="studio-seg" style={{ marginBottom: 8 }}>
                {(
                  [
                    ["auto", "Auto"],
                    ["faces", "Faces"],
                    ["crests", "Crests"],
                  ] as ["auto" | "faces" | "crests", string][]
                ).map(([m, lbl]) => (
                  <button key={m} type="button" className={importMode === m ? "active" : ""} onClick={() => setImportMode(m)}>
                    {lbl}
                  </button>
                ))}
              </div>
              <button
                type="button"
                className="studio-job-btn wide"
                disabled={!!busyTool}
                onClick={() => packInput.current?.click()}
              >
                <StudioIcon name="upload" size={14} /> {busyTool === "import" ? "Importing pack…" : "Choose pack images…"}
              </button>
              <input
                ref={packInput}
                type="file"
                multiple
                accept="image/png,image/jpeg,image/webp"
                hidden
                onChange={(e) => {
                  runBulkImport(e.target.files);
                  e.target.value = "";
                }}
              />
            </div>

            {note && <p className="studio-note">{note}</p>}
            {error && <p className="studio-error">{error}</p>}
          </aside>
        </div>
      </div>
    </div>,
    document.body,
  );
}
