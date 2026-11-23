import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { listen } from "@tauri-apps/api/event";
import Crest from "../components/Crest";
import Face, { type FaceLook } from "../components/Face";
import { studioApi } from "./api";
import { crestPng, facePng, kitPng, refreshArt } from "./art";
import { StudioIcon } from "./icons";
import { jobPercent, jobStatus, useStudioJob } from "./jobs";
import { minimised, setMinimised, useStudioMinimised } from "./ui";
import { openBrowser } from "./settingsBus";
import type { ImageQuality } from "../types";
import { targetKey, type Recipe, type StudioDone, type StudioView, type Target } from "./types";
import CanvasEditor from "./CanvasEditor";
import "./studio.css";

type Mode = "create" | "edit" | "quick" | "upload";

const PROMPT_CHIPS_PERSON = [
  "stadium floodlights",
  "rainy night match",
  "captain's armband",
  "muddy kit",
  "training ground",
  "dressing room",
  "trophy celebration",
  "tunnel walkout",
];

const PROMPT_CHIPS_CLUB = [
  "classic shield",
  "gold trim",
  "minimalist vector",
  "est. 1892",
  "night floodlights",
  "packed stands",
  "rain-slick pitch",
];

const SOURCE_LABEL: Record<string, string> = { generated: "Generated", edited: "Edited", uploaded: "Uploaded" };

/** "Profile picture" etc. for a slot key. */
function slotLabel(v: StudioView, slot: string) {
  return v.slots.find(([k]) => k === slot)?.[1] ?? slot;
}

function kindLabel(v: StudioView, kind: string) {
  return v.presets.find((p) => p.key === kind)?.label ?? (kind === "edit" ? "Edit" : kind === "upload" ? "Upload" : kind === "kickfeed" ? "Kickfeed photo" : kind);
}

function readFile(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result));
    r.onerror = () => reject(new Error("Could not read that file."));
    r.readAsDataURL(file);
  });
}

const QUALITIES: { key: ImageQuality; label: string; hint: string }[] = [
  { key: "draft", label: "Draft", hint: "Smaller and fewer steps: about 4 times faster. Good for trying ideas." },
  { key: "standard", label: "Standard", hint: "The usual size and detail." },
  { key: "high", label: "High", hint: "Bigger and more steps: about twice as long. For pictures you keep." },
];

/** Biggest stored picture (the studio shrinks bigger ones, after asking). */
const MAX_STORED = 1024 * 1024;

const TIPS = [
  "Tip: edits keep the face. Try “Club home kit” on any photo you upload.",
  "Tip: star a picture to keep it forever; the gallery holds 48.",
  "Tip: click the picture with Reframe on to choose where faces are centred.",
  "Tip: on a 16 GB card, Qwen-Image-Edit-2511 Q4_K_M takes about a minute a picture.",
  "Tip: add details such as “rain, muddy kit” or “grinning, gold chain”.",
];

/**
 * The image studio for one person or club: generate, edit or upload
 * pictures, keep a gallery and choose which picture is used where.
 */
export default function StudioDialog({
  target,
  onClose,
  initialKind,
  initialMode,
  initialPicture,
  onSettings,
}: {
  target: Target;
  onClose: () => void;
  /** Open on this picture kind (such as "crest" or "kit_home"). */
  initialKind?: string;
  initialMode?: Mode;
  /** Show this picture first (such as one just finished in the background). */
  initialPicture?: string | null;
  /** Opens the studio settings (engines and models). */
  onSettings?: () => void;
}) {
  const [v, setV] = useState<StudioView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [mode, setMode] = useState<Mode>(initialMode ?? "create");
  const [kind, setKind] = useState<string>(initialKind ?? "");
  const [style, setStyle] = useState("photo");
  const [extra, setExtra] = useState("");
  const [count, setCount] = useState(1);
  const [recipe, setRecipe] = useState<string>("kit_home");
  const [selected, setSelected] = useState<string | null>(null);
  const [full, setFull] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [started, setStarted] = useState<number | null>(null);
  const [now, setNow] = useState(Date.now());
  const [filter, setFilter] = useState<string>("all");
  const [compare, setCompare] = useState(50);
  const [reframe, setReframe] = useState(false);
  const [info, setInfo] = useState(false);
  const [drag, setDrag] = useState(false);
  const [uploadKind, setUploadKind] = useState<string>("");
  const [quality, setQuality] = useState<ImageQuality>("standard");
  const fileInput = useRef<HTMLInputElement>(null);
  const key = targetKey(target);

  const apply = useCallback((next: StudioView, pick?: "newest") => {
    setV(next);
    if (pick === "newest" && next.pictures[0]) setSelected(next.pictures[0].id);
    refreshArt();
  }, []);

  useEffect(() => {
    studioApi
      .open(target)
      .then((x) => {
        setV(x);
        setStyle(x.style || "photo");
        setQuality(x.quality || "standard");
        const opened = initialPicture ? x.pictures.find((p) => p.id === initialPicture) : undefined;
        setKind((k) => (opened && x.presets.some((p) => p.key === opened.kind) ? opened.kind : k || x.presets[0]?.key || "portrait"));
        setUploadKind((k) => k || initialKind || x.presets[0]?.key || "portrait");
        setRecipe(x.recipes[0]?.key ?? "free");
        const face =
          (initialPicture && x.pictures.some((p) => p.id === initialPicture) ? initialPicture : null) ??
          x.chosen.face ??
          x.chosen[initialKind ?? ""] ??
          x.pictures[0]?.id ??
          null;
        setSelected(face);
        if (!x.engine.ready && !initialMode) setMode(x.pictures.length ? "edit" : "upload");
      })
      .catch((e) => setError(String(e)));
    // A picture for this target finished while the studio was closed and
    // reopened: show it.
    const un = listen<StudioDone>("studio-done", (e) => {
      if (targetKey(e.payload.target) !== key || !e.payload.ok) return;
      const id = e.payload.picture;
      studioApi
        .open(target)
        .then((x) => {
          setV(x);
          if (id) setSelected(id);
        })
        .catch(() => {});
    });
    return () => {
      un.then((f) => f());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  // Tucked into the corner: stay mounted (so nothing is lost) but hidden.
  const mini = useStudioMinimised();
  const hidden = !!mini && mini.key === key;
  const close = useCallback(() => {
    if (minimised()?.key === key) setMinimised(null);
    onClose();
  }, [onClose, key]);
  useEffect(
    () => () => {
      if (minimised()?.key === key) setMinimised(null);
    },
    [key],
  );

  // Escape closes, unless something else is busy with it.
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (hidden) return;
      if (e.key === "Escape" && !e.defaultPrevented) {
        // The studio sits over other dialogs: only it closes.
        e.preventDefault();
        e.stopPropagation();
        if (info) setInfo(false);
        else close();
      }
    };
    window.addEventListener("keydown", k, true);
    return () => window.removeEventListener("keydown", k, true);
  }, [close, info, hidden]);

  // A picture drawing in the background, here or for someone else.
  const job = useStudioJob();
  const mine = !!job && targetKey(job.target) === key;
  const working = !!busy || mine;

  useEffect(() => {
    if (!working) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [working]);

  // The full-size picture for the stage (and its parent, to compare).
  const pic = v?.pictures.find((p) => p.id === selected) ?? null;
  const parent = pic?.parent ? v?.pictures.find((p) => p.id === pic.parent) ?? null : null;
  useEffect(() => {
    for (const p of [pic, parent]) {
      if (p && !full[p.id]) {
        studioApi
          .image(target, p.id)
          .then((url) => setFull((f) => ({ ...f, [p.id]: url })))
          .catch(() => undefined);
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pic?.id, parent?.id]);

  const run = async (label: string, task: () => Promise<StudioView>, pick?: "newest") => {
    setBusy(label);
    setStarted(Date.now());
    setError(null);
    try {
      apply(await task(), pick);
    } catch (e) {
      // Stopped on purpose: not an error, just show what is there.
      if (String(e).includes("Cancelled")) studioApi.open(target).then((x) => apply(x)).catch(() => {});
      else setError(String(e));
    } finally {
      setBusy(null);
      setStarted(null);
    }
  };

  // Clubs and companies: pictures of things, not of a person.
  const isSponsor = target.kind === "sponsor";
  const isClub = target.kind === "club" || isSponsor;
  const preset = v?.presets.find((p) => p.key === kind);
  const recipeObj: Recipe | undefined = v?.recipes.find((r) => r.key === recipe);
  // One picture at a time across the game: wait for any other to finish.
  const canGenerate = !!v?.engine.ready && !job;
  const canEdit = !!v?.engine.ready && !!v?.engine.can_edit && !job;

  const generate = () => v && run("Creating", () => studioApi.generate(target, kind, style, extra, count, quality), "newest");
  const improve = (id: string) => run("Improving", () => studioApi.improve(target, id), "newest");
  const pickQuality = (q: ImageQuality) => {
    setQuality(q);
    studioApi.prefs({ quality: q }).catch(() => {});
  };

  /** The recipe's extra pictures: the club's own kit and crest if chosen in the studio, else the drawn ones. */
  const refsFor = async (r: Recipe): Promise<string[]> => {
    if (!v?.club) return [];
    const club = v.club;
    const clubTarget: Target = { kind: "club", id: club.id };
    const own = async (slot: string) => {
      const lib = await studioApi.open(clubTarget).catch(() => null);
      const id = lib?.chosen[slot];
      return id ? studioApi.image(clubTarget, id).catch(() => null) : null;
    };
    const out: string[] = [];
    for (const ref of r.refs) {
      if (ref === "crest") out.push((await own("crest")) ?? (await crestPng(club)));
      else out.push((await own(ref)) ?? (await kitPng(club, ref === "kit_home" ? "home" : "away")));
    }
    return out;
  };

  const edit = async () => {
    if (!v || !recipeObj) return;
    const fromFace = recipeObj.key === "to_life" || !pic;
    let sourceData: string | null = null;
    if (fromFace) {
      if (!v.look) return setError("There is no drawn face to start from. Upload a photo first.");
      sourceData = await facePng(v.look, v.club?.home.primary ?? "#2b5d8a", v.club?.home.secondary ?? "#ffffff");
    }
    const refs = await refsFor(recipeObj);
    run(
      "Editing",
      () =>
        studioApi.edit(target, {
          source: fromFace ? null : pic!.id,
          sourceData,
          recipe: recipeObj.key,
          extra,
          refs,
          kind: fromFace ? "portrait" : null,
          quality,
        }),
      "newest",
    );
  };

  // A picture over 1 MB waits here until the player agrees to shrink it.
  const [tooBig, setTooBig] = useState<{ name: string; size: number; data: string } | null>(null);
  const upload = async (file: File | undefined) => {
    if (!file) return;
    if (!/^image\/(png|jpe?g|webp)$/.test(file.type)) return setError("Use a PNG, JPEG or WebP picture.");
    if (file.size > 25 * 1024 * 1024) return setError("That picture is too big to read (25 MB at most).");
    const data = await readFile(file);
    if (file.size > MAX_STORED) {
      setTooBig({ name: file.name, size: file.size, data });
      return;
    }
    run("Uploading", () => studioApi.upload(target, uploadKind || "portrait", data), "newest");
  };
  const shrinkAndUpload = () => {
    if (!tooBig) return;
    const data = tooBig.data;
    setTooBig(null);
    run("Shrinking and uploading", () => studioApi.upload(target, uploadKind || "portrait", data, true), "newest");
  };

  const pictures = useMemo(() => (v ? v.pictures.filter((p) => filter === "all" || p.kind === filter || (filter === "starred" && p.favourite)) : []), [v, filter]);
  const kindsInGallery = useMemo(() => (v ? Array.from(new Set(v.pictures.map((p) => p.kind))) : []), [v]);
  const slotsOf = (id: string) => (v ? Object.entries(v.chosen).filter(([, x]) => x === id).map(([s]) => s) : []);
  const elapsed = mine && job ? Math.max(0, Math.round(now / 1000 - job.started)) : started ? Math.max(0, Math.round((now - started) / 1000)) : 0;
  const tip = TIPS[Math.floor(elapsed / 6) % TIPS.length];

  if (!v) {
    return createPortal(
      <div className="studio-backdrop">
        <div className="studio studio-loading">{error ? <p className="error">{error}</p> : <div className="studio-spinner" />}</div>
      </div>,
      document.body,
    );
  }

  const fallback = isSponsor ? (
    <div className="studio-initials">{v.name.split(" ").map((w) => w[0]).slice(0, 2).join("")}</div>
  ) : isClub ? (
    v.club && <Crest seed={v.club.crest} primary={v.club.home.primary} secondary={v.club.home.secondary} code={v.club.code} size={180} />
  ) : v.look ? (
    <Face look={v.look as FaceLook} shirt={v.club?.home.primary} collar={v.club?.home.secondary} size={180} />
  ) : (
    <div className="studio-initials">{v.name.split(" ").map((w) => w[0]).slice(0, 2).join("")}</div>
  );

  const stageImg = pic ? full[pic.id] ?? pic.thumb : null;
  const parentImg = parent ? full[parent.id] ?? parent.thumb : null;
  const myPresetSlot = pic ? v.presets.find((p) => p.key === pic.kind)?.slot : undefined;

  return createPortal(
    <div className={`studio-backdrop ${hidden ? "studio-hidden" : ""}`} aria-hidden={hidden} onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div
        className={`studio ${drag ? "dragging" : ""}`}
        role="dialog"
        aria-label={`Image studio: ${v.name}`}
        style={v.club ? ({ "--studio-club": v.club.home.primary, "--studio-club-2": v.club.home.secondary } as React.CSSProperties) : undefined}
        onDragOver={(e) => {
          e.preventDefault();
          setDrag(true);
        }}
        onDragLeave={(e) => e.currentTarget === e.target && setDrag(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDrag(false);
          setMode("upload");
          upload(e.dataTransfer.files[0]);
        }}
      >
        <header className="studio-head">
          <div className="studio-who">
            <div className="studio-avatar">{v.chosen.face || v.chosen.crest ? <img src={v.pictures.find((p) => p.id === (v.chosen.face ?? v.chosen.crest))?.thumb ?? ""} alt="" /> : fallback}</div>
            <div>
              <div className="studio-eyebrow">Image studio</div>
              <h2>{v.name}</h2>
              <div className="studio-sub">
                {v.role}
                {v.club && !isClub ? ` · ${v.club.name}` : isSponsor ? ` · ${v.role}` : ""}
              </div>
            </div>
          </div>
          <div className="studio-head-right">
            <button className={`studio-engine ${v.engine.ready ? "ready" : "off"}`} onClick={onSettings} data-tip={v.engine.hint ?? "How pictures are drawn. Click to change."}>
              <i className="dot" />
              <span>{v.engine.label}</span>
              {v.engine.ready && v.engine.can_edit && <em>edits</em>}
            </button>
            <button className="studio-icon-btn" onClick={() => openBrowser()} aria-label="Browse" data-tip="Browse: find players, staff and clubs, and draw pictures for many at once">
              <StudioIcon name="search" />
            </button>
            {onSettings && (
              <button className="studio-icon-btn" onClick={onSettings} aria-label="Studio settings" data-tip="Studio settings: engines and models">
                <StudioIcon name="settings" />
              </button>
            )}
            <button className="studio-icon-btn" onClick={() => setMinimised(target, v.name)} aria-label="Minimise" data-tip="Minimise: keep playing, the studio waits in the corner">
              <StudioIcon name="minimise" />
            </button>
            <button className="studio-icon-btn" onClick={close} aria-label="Close">
              <StudioIcon name="close" />
            </button>
          </div>
        </header>

        <div className="studio-body">
          {/* ------------------------------------------------ the stage */}
          <section className="studio-stage">
            <div
              className={`studio-canvas ${reframe ? "reframe" : ""} ${pic && pic.width > pic.height ? "wide" : ""}`}
              onClick={(e) => {
                if (!reframe || !pic) return;
                const r = (e.currentTarget as HTMLElement).querySelector("img")?.getBoundingClientRect();
                if (!r) return;
                const fx = Math.round(((e.clientX - r.left) / r.width) * 100);
                const fy = Math.round(((e.clientY - r.top) / r.height) * 100);
                studioApi.update(target, pic.id, { focus: [Math.max(0, Math.min(100, fx)), Math.max(0, Math.min(100, fy))] }).then((x) => apply(x));
              }}
            >
              {stageImg ? (
                parentImg ? (
                  <div className="studio-compare" style={{ "--split": `${compare}%` } as React.CSSProperties}>
                    <img src={parentImg} alt="Before" className="before" />
                    <img src={stageImg} alt={kindLabel(v, pic!.kind)} className="after" />
                    <input type="range" min={0} max={100} value={compare} onChange={(e) => setCompare(Number(e.target.value))} aria-label="Compare before and after" />
                    <span className="studio-tag left">Before</span>
                    <span className="studio-tag right">After</span>
                  </div>
                ) : (
                  <img src={stageImg} alt={kindLabel(v, pic!.kind)} className="studio-main-img" />
                )
              ) : (
                <div className="studio-empty">
                  <div className="studio-empty-art">{fallback}</div>
                  <h3>No pictures yet</h3>
                  <p>{isSponsor ? "Create the company's logo, or upload one. It goes on kits, boards and the stadium." : isClub ? "Create a crest, kits and your ground, or upload the club's own." : "Create a portrait, bring the drawn face to life, or upload a photo."}</p>
                </div>
              )}
              {reframe && pic && <i className="studio-focus" style={{ left: `${pic.focus[0]}%`, top: `${pic.focus[1]}%` }} />}
              {working && (
                <div className="studio-working">
                  <div className="studio-shimmer" />
                  <div className="studio-working-text">
                    <strong>{mine && job ? `${job.what}…` : `${busy}…`}</strong>
                    {mine && job && (
                      <div className="studio-working-bar">
                        <i style={{ width: `${jobPercent(job)}%` }} />
                      </div>
                    )}
                    <span>
                      {mine && job ? `${jobStatus(job)} · ` : ""}
                      {elapsed}s
                    </span>
                    {mine && <small className="studio-working-free">You can minimise or close the studio and keep playing. The game tells you when it is ready.</small>}
                    {mine && (
                      <button className="studio-cancel" onClick={() => studioApi.cancel()}>
                        <StudioIcon name="stop" size={13} /> Cancel
                      </button>
                    )}
                    <small>{tip}</small>
                  </div>
                </div>
              )}
            </div>

            {pic && (
              <div className="studio-actions">
                <div className="studio-meta">
                  <span className={`studio-chip src-${pic.source}`}>{SOURCE_LABEL[pic.source]}</span>
                  <span className="studio-chip">{kindLabel(v, pic.kind)}</span>
                  {slotsOf(pic.id).map((s) => (
                    <span key={s} className="studio-chip in-use">
                      <StudioIcon name="check" size={12} /> {slotLabel(v, s)}
                    </span>
                  ))}
                </div>
                <div className="studio-buttons">
                  {!isClub &&
                    v.slots.map(([slot, label]) =>
                      v.chosen[slot] === pic.id ? null : (
                        <button key={slot} className="studio-primary-sm" onClick={() => studioApi.choose(target, slot, pic.id).then((x) => apply(x))}>
                          Use as {label.toLowerCase()}
                        </button>
                      ),
                    )}
                  {isClub && myPresetSlot && v.chosen[myPresetSlot] !== pic.id && (
                    <button className="studio-primary-sm" onClick={() => studioApi.choose(target, myPresetSlot, pic.id).then((x) => apply(x))}>
                      Use as {slotLabel(v, myPresetSlot).toLowerCase()}
                    </button>
                  )}
                  {isClub && (
                    <select className="studio-select" value="" onChange={(e) => e.target.value && studioApi.choose(target, e.target.value, pic.id).then((x) => apply(x))} aria-label="Use as">
                      <option value="">Use as…</option>
                      {v.slots.map(([s, l]) => (
                        <option key={s} value={s}>
                          {l}
                        </option>
                      ))}
                    </select>
                  )}
                  <button
                    className={`studio-icon-btn ${pic.favourite ? "on" : ""}`}
                    onClick={() => studioApi.update(target, pic.id, { favourite: !pic.favourite }).then((x) => apply(x))}
                    data-tip={pic.favourite ? "Starred: kept forever" : "Star: keep it forever"}
                    aria-label="Star"
                  >
                    <StudioIcon name="star" />
                  </button>
                  {!isClub && (
                    <button className={`studio-icon-btn ${reframe ? "on" : ""}`} onClick={() => setReframe((r) => !r)} data-tip="Reframe: click the picture where the face should be centred" aria-label="Reframe">
                      <StudioIcon name="focus" />
                    </button>
                  )}
                  {pic.source === "generated" && (
                    <button
                      className="studio-icon-btn"
                      disabled={!canGenerate || !!busy}
                      onClick={() => improve(pic.id)}
                      data-tip="Improve: draw this again in high quality (same picture, bigger and sharper)"
                      aria-label="Improve"
                    >
                      <StudioIcon name="bolt" />
                    </button>
                  )}
                  <button className="studio-icon-btn" onClick={() => setMode("edit")} data-tip="Edit this picture" aria-label="Edit">
                    <StudioIcon name="wand" />
                  </button>
                  <button className="studio-icon-btn" onClick={() => studioApi.exportCopy(target, pic.id).catch((e) => setError(String(e)))} data-tip="Save a copy to your PC" aria-label="Save a copy">
                    <StudioIcon name="download" />
                  </button>
                  <button className={`studio-icon-btn ${info ? "on" : ""}`} onClick={() => setInfo((i) => !i)} data-tip="How it was made" aria-label="Details">
                    <StudioIcon name="info" />
                  </button>
                  <button
                    className="studio-icon-btn studio-danger"
                    onClick={() => {
                      const next = v.pictures.find((p) => p.id !== pic.id)?.id ?? null;
                      studioApi.remove(target, pic.id).then((x) => {
                        apply(x);
                        setSelected(next);
                      });
                    }}
                    data-tip="Delete this picture"
                    aria-label="Delete"
                  >
                    <StudioIcon name="trash" />
                  </button>
                </div>
              </div>
            )}
            {info && pic && (
              <div className="studio-info">
                <dl>
                  <dt>Made with</dt>
                  <dd>{pic.model || "—"}</dd>
                  <dt>Size</dt>
                  <dd>
                    {pic.width} × {pic.height}
                  </dd>
                  {pic.seed > 0 && (
                    <>
                      <dt>Seed</dt>
                      <dd>{pic.seed}</dd>
                    </>
                  )}
                  <dt>Created</dt>
                  <dd>{new Date(pic.created * 1000).toLocaleString()}</dd>
                </dl>
                {pic.prompt && <p className="studio-prompt">{pic.prompt}</p>}
              </div>
            )}
          </section>

          {/* ------------------------------------------------ the controls */}
          <aside className="studio-panel">
            <div className="studio-tabs" role="tablist">
              {(["create", "edit", "quick", "upload"] as Mode[]).map((m) => (
                <button key={m} role="tab" aria-selected={mode === m} className={mode === m ? "active" : ""} onClick={() => setMode(m)}>
                  <StudioIcon name={m === "create" ? "sparkle" : m === "edit" ? "wand" : m === "quick" ? "camera" : "upload"} size={15} />
                  {m === "create" ? "Create" : m === "edit" ? "Edit" : m === "quick" ? "Quick" : "Upload"}
                </button>
              ))}
            </div>

            {mode === "create" && (
              <div className="studio-pane">
                <h4>What to make</h4>
                <div className={`studio-kinds ${v.presets.length > 8 ? "many" : ""}`}>
                  {v.presets.map((p) => (
                    <button key={p.key} className={`studio-kind ${kind === p.key ? "active" : ""}`} onClick={() => setKind(p.key)} data-tip={p.hint}>
                      <StudioIcon name={p.icon} size={20} />
                      <span>{p.label}</span>
                    </button>
                  ))}
                </div>
                {preset && <p className="studio-hint">{preset.hint}</p>}
                <h4>Style</h4>
                <div className="studio-styles">
                  {v.styles.map((s) => (
                    <button key={s.key} className={`studio-style s-${s.key} ${style === s.key ? "active" : ""}`} onClick={() => setStyle(s.key)}>
                      {s.label}
                    </button>
                  ))}
                </div>
                <h4>Add details</h4>
                <textarea
                  className="studio-text"
                  rows={3}
                  value={extra}
                  maxLength={300}
                  placeholder={isClub ? "e.g. a lion holding a ball, gold trim, est. 1892" : "e.g. rain falling, muddy kit, determined stare"}
                  onChange={(e) => setExtra(e.target.value)}
                />
                <div className="studio-prompt-chips">
                  {(isClub ? PROMPT_CHIPS_CLUB : PROMPT_CHIPS_PERSON).map((chip) => {
                    const active = extra.toLowerCase().includes(chip.toLowerCase());
                    return (
                      <button
                        key={chip}
                        type="button"
                        className={`studio-prompt-chip ${active ? "active" : ""}`}
                        onClick={() => {
                          if (active) {
                            const next = extra
                              .split(",")
                              .map((s) => s.trim())
                              .filter((s) => s && s.toLowerCase() !== chip.toLowerCase())
                              .join(", ");
                            setExtra(next);
                          } else {
                            setExtra((cur) => (cur.trim() ? `${cur.trim().replace(/,\s*$/, "")}, ${chip}` : chip).slice(0, 300));
                          }
                        }}
                      >
                        {active ? "✓ " : "+ "}
                        {chip}
                      </button>
                    );
                  })}
                </div>
                <h4>Variations</h4>
                <div className="studio-seg">
                  {[1, 2, 3, 4].map((n) => (
                    <button key={n} className={count === n ? "active" : ""} onClick={() => setCount(n)}>
                      {n}
                    </button>
                  ))}
                </div>
              </div>
            )}
            {mode === "create" && (
              <div className="studio-pane-foot">
                {!v.engine.ready ? <EngineNote v={v} onSettings={onSettings} /> : job && <JobNote job={job} mine={mine} />}
                <QualityPicker quality={quality} custom={v.custom} onPick={pickQuality} onSettings={onSettings} />
                <button className="studio-go" disabled={!canGenerate || !!busy} onClick={generate}>
                  <StudioIcon name="sparkle" />
                  {count > 1 ? `Create ${count} pictures` : `Create ${preset?.label.toLowerCase() ?? "picture"}`}
                </button>
              </div>
            )}

            {mode === "edit" && (
              <div className="studio-pane">
                <h4>Edit {pic ? "this picture" : "the drawn face"}</h4>
                <div className="studio-recipes">
                  {v.recipes.map((r) => (
                    <button key={r.key} className={`studio-recipe ${recipe === r.key ? "active" : ""}`} onClick={() => setRecipe(r.key)}>
                      <StudioIcon name={r.icon} size={18} />
                      <div>
                        <strong>{r.label}</strong>
                        <small>{r.hint}</small>
                      </div>
                    </button>
                  ))}
                </div>
                {recipeObj && recipeObj.refs.length > 0 && v.club && (
                  <div className="studio-refs">
                    <span>Uses</span>
                    {recipeObj.refs.map((r) => (
                      <span key={r} className="studio-chip">
                        {r === "crest" ? `${v.club!.name} crest` : r === "kit_home" ? "Home kit" : "Away kit"}
                      </span>
                    ))}
                    {v.club.sponsor && recipeObj.refs.some((r) => r !== "crest") && <span className="studio-chip">Sponsor: {v.club.sponsor}</span>}
                  </div>
                )}
                <h4>{recipe === "free" ? "Describe the change" : "Anything else?"}</h4>
                <textarea
                  className="studio-text"
                  rows={3}
                  value={extra}
                  maxLength={300}
                  placeholder={recipe === "free" ? "e.g. give him a winter coat and a club scarf" : "Optional, e.g. captain's armband"}
                  onChange={(e) => setExtra(e.target.value)}
                />
                <div className="studio-prompt-chips">
                  {(isClub ? PROMPT_CHIPS_CLUB : PROMPT_CHIPS_PERSON).slice(0, 6).map((chip) => {
                    const active = extra.toLowerCase().includes(chip.toLowerCase());
                    return (
                      <button
                        key={chip}
                        type="button"
                        className={`studio-prompt-chip ${active ? "active" : ""}`}
                        onClick={() => {
                          if (active) {
                            const next = extra
                              .split(",")
                              .map((s) => s.trim())
                              .filter((s) => s && s.toLowerCase() !== chip.toLowerCase())
                              .join(", ");
                            setExtra(next);
                          } else {
                            setExtra((cur) => (cur.trim() ? `${cur.trim().replace(/,\s*$/, "")}, ${chip}` : chip).slice(0, 300));
                          }
                        }}
                      >
                        {active ? "✓ " : "+ "}
                        {chip}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
            {mode === "edit" && (
              <div className="studio-pane-foot">
                {!(v.engine.ready && v.engine.can_edit) ? <EngineNote v={v} onSettings={onSettings} edit /> : job && <JobNote job={job} mine={mine} />}
                <QualityPicker quality={quality} custom={v.custom} onPick={pickQuality} onSettings={onSettings} />
                <button className="studio-go" disabled={!canEdit || !!busy || (recipe === "free" && !extra.trim()) || (!pic && recipe !== "to_life" && !v.look)} onClick={edit}>
                  <StudioIcon name="wand" />
                  {recipeObj?.key === "to_life" ? "Bring to life" : "Apply edit"}
                </button>
              </div>
            )}

            {mode === "quick" && (
              <div className="studio-pane">
                <h4>Offline Canvas Editor & Poster Maker</h4>
                <p className="studio-hint" style={{ marginBottom: 8 }}>
                  Instant crop, rotate, colour grade & matchday graphic overlays — works 100% offline with zero GPU needed.
                </p>
                <CanvasEditor
                  view={v}
                  sourceUrl={stageImg}
                  isClub={isClub}
                  busy={!!busy}
                  onSave={(saveKind, dataUrl) => run("Saving graphic", () => studioApi.upload(target, saveKind, dataUrl, true), "newest")}
                />
              </div>
            )}

            {mode === "upload" && (
              <div className="studio-pane">
                <h4>This picture is a</h4>
                <select className="studio-select wide" value={uploadKind} onChange={(e) => setUploadKind(e.target.value)}>
                  {v.presets.map((p) => (
                    <option key={p.key} value={p.key}>
                      {p.label}
                    </option>
                  ))}
                </select>
                <button className="studio-drop" onClick={() => fileInput.current?.click()} disabled={!!busy}>
                  <StudioIcon name="upload" size={34} />
                  <strong>Drop a picture here</strong>
                  <span>or click to choose one · PNG, JPEG or WebP · pictures over 1 MB are shrunk to fit, if you agree</span>
                </button>
                {tooBig && (
                  <div className="studio-note studio-shrink" role="alertdialog" aria-label="Shrink the picture?">
                    <p>
                      <strong>{tooBig.name}</strong> is {(tooBig.size / 1048576).toFixed(1)} MB. Pictures are kept at 1 MB at most. Shrink it to fit? Photos become a high quality JPEG, and
                      pictures with see-through parts stay PNG and get smaller.
                    </p>
                    <div className="studio-shrink-acts">
                      <button className="studio-go small" onClick={shrinkAndUpload} disabled={!!busy}>
                        Shrink and upload
                      </button>
                      <button className="studio-link" onClick={() => setTooBig(null)}>
                        Cancel
                      </button>
                    </div>
                  </div>
                )}
                <input
                  ref={fileInput}
                  type="file"
                  accept="image/png,image/jpeg,image/webp"
                  hidden
                  onChange={(e) => {
                    upload(e.target.files?.[0]);
                    e.target.value = "";
                  }}
                />
                <p className="studio-hint">
                  {isSponsor
                    ? "A logo on a plain white or see-through background works best: the white is taken out when it goes on a kit."
                    : isClub
                    ? "Your own crest, kit photos, stadium shots and facility pictures. Big pictures are scaled to 2048 px and 1 MB."
                    : "A photo or drawing of this person. Then use Edit to put them in your kit, at your stadium or lifting a trophy."}
                </p>
              </div>
            )}
            {error && <p className="studio-error">{error}</p>}
          </aside>
        </div>

        {/* ------------------------------------------------ gallery */}
        <footer className="studio-gallery">
          <div className="studio-filters">
            <button className={filter === "all" ? "active" : ""} onClick={() => setFilter("all")}>
              All <em>{v.pictures.length}</em>
            </button>
            {v.pictures.some((p) => p.favourite) && (
              <button className={filter === "starred" ? "active" : ""} onClick={() => setFilter("starred")}>
                Starred
              </button>
            )}
            {kindsInGallery.map((k) => (
              <button key={k} className={filter === k ? "active" : ""} onClick={() => setFilter(k)}>
                {kindLabel(v, k)}
              </button>
            ))}
          </div>
          <div className="studio-strip">
            {working && (
              <div className="studio-thumb pending">
                <div className="studio-shimmer" />
              </div>
            )}
            {pictures.map((p) => (
              <button key={p.id} className={`studio-thumb ${p.id === selected ? "active" : ""}`} onClick={() => setSelected(p.id)} title={kindLabel(v, p.kind)}>
                {p.thumb ? <img src={p.thumb} alt="" style={{ objectPosition: `${p.focus[0]}% ${p.focus[1]}%` }} /> : <span />}
                {slotsOf(p.id).length > 0 && <i className="studio-badge">{slotsOf(p.id).map((s) => slotLabel(v, s)).join(", ")}</i>}
                {p.favourite && <i className="studio-star">★</i>}
              </button>
            ))}
            {!working && pictures.length === 0 && <p className="studio-strip-empty">Your pictures will appear here.</p>}
          </div>
        </footer>
        {drag && (
          <div className="studio-dropveil">
            <StudioIcon name="upload" size={48} />
            <strong>Drop to add to {v.name}'s gallery</strong>
          </div>
        )}
      </div>
    </div>,
    document.body,
  );
}

/** Draft, Standard or High: how big and how many steps. */
function QualityPicker({ quality, custom, onPick, onSettings }: { quality: ImageQuality; custom: boolean; onPick: (q: ImageQuality) => void; onSettings?: () => void }) {
  return (
    <div className="studio-quality">
      <span>Quality</span>
      <div className="studio-seg">
        {QUALITIES.map((q) => (
          <button key={q.key} className={quality === q.key ? "active" : ""} onClick={() => onPick(q.key)} data-tip={q.hint}>
            {q.label}
          </button>
        ))}
      </div>
      {custom && (
        <button className="studio-link small" onClick={onSettings} data-tip="Advanced settings are on: they change size, steps and more on top of this">
          + advanced settings
        </button>
      )}
    </div>
  );
}

/** Shown under the button while a picture is drawing. */
function JobNote({ job, mine }: { job: NonNullable<ReturnType<typeof useStudioJob>>; mine: boolean }) {
  return (
    <div className="studio-note job">
      <p>
        {mine ? `Drawing ${job.what.toLowerCase()} (${jobPercent(job)}%).` : `Drawing ${job.what.toLowerCase()} for ${job.name} (${jobPercent(job)}%).`} You can make the next
        picture when it is done.
      </p>
      {!mine && (
        <button className="studio-link" onClick={() => studioApi.cancel()}>
          Cancel it
        </button>
      )}
    </div>
  );
}

function EngineNote({ v, onSettings, edit }: { v: StudioView; onSettings?: () => void; edit?: boolean }) {
  const text =
    v.engine.hint ??
    (edit && !v.engine.can_edit ? "Edits need an edit model such as Qwen-Image-Edit-2511. The plain models on this PC can only create new pictures." : null);
  if (!text) return null;
  return (
    <div className="studio-note">
      <p>{text}</p>
      {onSettings && (
        <button className="studio-link" onClick={onSettings}>
          Open studio settings
        </button>
      )}
    </div>
  );
}
