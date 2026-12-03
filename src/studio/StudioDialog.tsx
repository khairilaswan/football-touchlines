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
import { isTopBackdrop, nextModalZ } from "../ui/modalStack";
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

/** Computes the actual rendered pixels of an `object-fit: contain` image inside its element box. */
function renderedImageRect(img: HTMLImageElement): { left: number; top: number; width: number; height: number } {
  const box = img.getBoundingClientRect();
  const nw = img.naturalWidth;
  const nh = img.naturalHeight;
  if (!nw || !nh || !box.width || !box.height) return { left: box.left, top: box.top, width: box.width, height: box.height };
  const scale = Math.min(box.width / nw, box.height / nh);
  const rw = nw * scale;
  const rh = nh * scale;
  return {
    left: box.left + (box.width - rw) / 2,
    top: box.top + (box.height - rh) / 2,
    width: rw,
    height: rh,
  };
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
  const backdropRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLDivElement>(null);
  const dragDepth = useRef(0);
  const aliveRef = useRef(true);
  const [zIndex] = useState(() => nextModalZ());
  const [v, setV] = useState<StudioView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [mode, setMode] = useState<Mode>(initialMode ?? "create");
  const [kind, setKind] = useState<string>(initialKind ?? "");
  const [style, setStyle] = useState("photo");
  const [extra, setExtra] = useState("");
  const [lockedSeed, setLockedSeed] = useState<number | null>(null);
  const [customNeg, setCustomNeg] = useState("");
  const [count, setCount] = useState(1);
  const [recipe, setRecipe] = useState<string>("kit_home");
  const [selected, setSelected] = useState<string | null>(null);
  const [full, setFull] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [started, setStarted] = useState<number | null>(null);
  const [now, setNow] = useState(Date.now());
  const [filter, setFilter] = useState<string>("all");
  const [sortBy, setSortBy] = useState<"newest" | "starred" | "kind">("newest");
  const [multiMode, setMultiMode] = useState(false);
  const [multiPicked, setMultiPicked] = useState<Set<string>>(new Set());
  const [compare, setCompare] = useState(50);
  const [showCompare, setShowCompare] = useState(true);
  const [reframe, setReframe] = useState(false);
  const [focusBox, setFocusBox] = useState<{ left: number; top: number; width: number; height: number } | null>(null);
  const [info, setInfo] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [drag, setDrag] = useState(false);
  const [uploadKind, setUploadKind] = useState<string>("");
  const [quality, setQuality] = useState<ImageQuality>("standard");
  const fileInput = useRef<HTMLInputElement>(null);
  const key = targetKey(target);

  useEffect(() => {
    aliveRef.current = true;
    return () => {
      aliveRef.current = false;
    };
  }, []);

  const apply = useCallback(
    (next: StudioView, pick?: "newest") => {
      if (!aliveRef.current) return;
      setV(next);
      if (pick === "newest" && next.pictures[0]) setSelected(next.pictures[0].id);
      refreshArt(target);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [key],
  );

  useEffect(() => {
    let live = true;
    setFull({});
    setConfirmDelete(false);
    setMultiMode(false);
    setMultiPicked(new Set());
    setLockedSeed(null);
    studioApi
      .open(target)
      .then((x) => {
        if (!live) return;
        setV(x);
        setStyle(x.style || "photo");
        setQuality(x.quality || "standard");
        const opened = initialPicture ? x.pictures.find((p) => p.id === initialPicture) : undefined;
        const firstKind = x.presets[0]?.key || "portrait";
        setKind((k) => {
          if (opened && x.presets.some((p) => p.key === opened.kind)) return opened.kind;
          if (initialKind && x.presets.some((p) => p.key === initialKind)) return initialKind;
          if (k && x.presets.some((p) => p.key === k)) return k;
          return firstKind;
        });
        setUploadKind((k) => {
          if (initialKind && x.presets.some((p) => p.key === initialKind)) return initialKind;
          if (k && x.presets.some((p) => p.key === k)) return k;
          return firstKind;
        });
        setRecipe(x.recipes[0]?.key ?? "free");
        const chosenId =
          (initialPicture && x.pictures.some((p) => p.id === initialPicture) ? initialPicture : null) ??
          x.chosen.face ??
          x.chosen.crest ??
          x.chosen.logo ??
          x.chosen[initialKind ?? ""] ??
          x.pictures[0]?.id ??
          null;
        setSelected(chosenId);
        if (!x.engine.ready && !initialMode) setMode(x.pictures.length ? "quick" : "upload");
      })
      .catch((e) => live && setError(String(e)));
    // A picture for this target finished while the studio was closed and reopened: show it.
    const un = listen<StudioDone>("studio-done", (e) => {
      if (targetKey(e.payload.target) !== key || !e.payload.ok) return;
      const id = e.payload.picture;
      studioApi
        .open(target)
        .then((x) => {
          if (!live) return;
          setV(x);
          if (id) setSelected(id);
        })
        .catch(() => {});
    });
    const onSettingsChanged = () => {
      studioApi
        .open(target)
        .then((x) => {
          if (!live) return;
          setV(x);
          setStyle(x.style || "photo");
          setQuality(x.quality || "standard");
        })
        .catch(() => {});
    };
    window.addEventListener("fsw-studio-settings-changed", onSettingsChanged);
    return () => {
      live = false;
      window.removeEventListener("fsw-studio-settings-changed", onSettingsChanged);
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

  // A picture drawing in the background, here or for someone else.
  const job = useStudioJob();
  const mine = !!job && targetKey(job.target) === key;
  const working = !!busy || mine;

  useEffect(() => {
    if (!working) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [working]);

  // Reset per-selection UI state when changing selected picture.
  useEffect(() => {
    setConfirmDelete(false);
    setCompare(50);
    setShowCompare(true);
  }, [selected]);

  // The full-size picture for the stage (and its parent, to compare).
  const pic = v?.pictures.find((p) => p.id === selected) ?? null;
  const parent = pic?.parent ? v?.pictures.find((p) => p.id === pic.parent) ?? null : null;
  useEffect(() => {
    let live = true;
    for (const p of [pic, parent]) {
      if (p && !full[p.id]) {
        studioApi
          .image(target, p.id)
          .then((url) => live && setFull((f) => ({ ...f, [p.id]: url })))
          .catch(() => undefined);
      }
    }
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pic?.id, parent?.id]);

  // Keep the Reframe focus-dot aligned with the rendered `object-fit: contain` image bounds.
  const measureFocusBox = useCallback(() => {
    const wrap = canvasRef.current;
    const img = wrap?.querySelector<HTMLImageElement>("img.studio-main-img");
    if (!wrap || !img) {
      setFocusBox(null);
      return;
    }
    const wr = wrap.getBoundingClientRect();
    const ir = renderedImageRect(img);
    setFocusBox({ left: ir.left - wr.left, top: ir.top - wr.top, width: ir.width, height: ir.height });
  }, []);

  useEffect(() => {
    if (!reframe) {
      setFocusBox(null);
      return;
    }
    measureFocusBox();
    window.addEventListener("resize", measureFocusBox);
    return () => window.removeEventListener("resize", measureFocusBox);
  }, [reframe, pic?.id, full, measureFocusBox]);

  const run = async (label: string, task: () => Promise<StudioView>, pick?: "newest") => {
    setBusy(label);
    setStarted(Date.now());
    setError(null);
    try {
      apply(await task(), pick);
    } catch (e) {
      if (!aliveRef.current) return;
      // Stopped on purpose: not an error, just show what is there.
      if (String(e).includes("Cancelled")) studioApi.open(target).then((x) => apply(x)).catch(() => {});
      else setError(String(e));
    } finally {
      if (aliveRef.current) {
        setBusy(null);
        setStarted(null);
      }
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

  const generate = () =>
    v &&
    run(
      "Creating",
      () => studioApi.generate(target, kind, style, extra, count, quality, { seed: lockedSeed, negative: customNeg.trim() || null }),
      "newest",
    );
  const improve = (id: string) => run("Improving", () => studioApi.improve(target, id), "newest");
  const pickQuality = (q: ImageQuality) => {
    setQuality(q);
    studioApi.prefs({ quality: q }).catch(() => {});
  };
  const pickStyle = (s: string) => {
    setStyle(s);
    studioApi.prefs({ style: s }).catch(() => {});
  };

  /** The recipe's extra pictures: the club's chosen kit/crest via studio:// URL, or backend-rendered flat branded kit. */
  const refsFor = async (r: Recipe): Promise<string[]> => {
    if (!v?.club || r.refs.length === 0) return [];
    const club = v.club;
    const clubTarget: Target = { kind: "club", id: club.id };
    const lib = await studioApi.open(clubTarget).catch(() => null);
    const own = async (slot: string) => {
      const id = lib?.chosen[slot];
      return id ? studioApi.image(clubTarget, id).catch(() => null) : null;
    };
    const out: string[] = [];
    for (const ref of r.refs) {
      if (ref === "crest") {
        out.push((await own("crest")) ?? (await crestPng(club)));
      } else {
        const chosen = await own(ref);
        // `flat:<kind>` renders the high-res 2x-AA kit directly in Rust with real club crest + sponsor logos!
        out.push(chosen ?? (ref === "kit_home" || ref === "kit_away" || ref === "kit_third" || ref === "kit_keeper" || ref === "training_top" ? `flat:${ref}` : await kitPng(club, "home")));
      }
    }
    return out;
  };

  const edit = () => {
    if (!v || !recipeObj || busy) return;
    const fromFace = recipeObj.key === "to_life" || !pic;
    if (fromFace && !v.look) {
      setError("There is no drawn face to start from. Upload a photo first.");
      return;
    }
    run(
      "Editing",
      async () => {
        const sourceData = fromFace
          ? await facePng(v.look!, v.club?.home.primary ?? "#2b5d8a", v.club?.home.secondary ?? "#ffffff")
          : null;
        const refs = await refsFor(recipeObj);
        return studioApi.edit(target, {
          source: fromFace ? null : pic!.id,
          sourceData,
          recipe: recipeObj.key,
          extra,
          refs,
          kind: fromFace ? "portrait" : null,
          quality,
          seed: lockedSeed,
          negative: customNeg.trim() || null,
        });
      },
      "newest",
    );
  };

  // A picture over 1 MB waits here until the player agrees to shrink it.
  const [tooBig, setTooBig] = useState<{ name: string; size: number; data: string } | null>(null);
  const upload = async (file: File | undefined) => {
    if (!file || busy) return;
    if (!/^image\/(png|jpe?g|webp)$/.test(file.type)) return setError("Use a PNG, JPEG or WebP picture.");
    if (file.size > 25 * 1024 * 1024) return setError("That picture is too big to read (25 MB at most).");
    try {
      const data = await readFile(file);
      if (file.size > MAX_STORED) {
        setTooBig({ name: file.name, size: file.size, data });
        return;
      }
      run("Uploading", () => studioApi.upload(target, uploadKind || "portrait", data), "newest");
    } catch (e) {
      setError(String(e));
    }
  };
  const shrinkAndUpload = () => {
    if (!tooBig) return;
    const data = tooBig.data;
    setTooBig(null);
    run("Shrinking and uploading", () => studioApi.upload(target, uploadKind || "portrait", data, true), "newest");
  };

  const pictures = useMemo(() => {
    if (!v) return [];
    const list = v.pictures.filter((p) => filter === "all" || p.kind === filter || (filter === "starred" && p.favourite));
    if (sortBy === "newest") return list;
    return [...list].sort((a, b) => {
      if (sortBy === "starred") return Number(b.favourite) - Number(a.favourite) || b.created - a.created;
      return a.kind.localeCompare(b.kind) || b.created - a.created;
    });
  }, [v, filter, sortBy]);
  const kindsInGallery = useMemo(() => (v ? Array.from(new Set(v.pictures.map((p) => p.kind))) : []), [v]);
  useEffect(() => {
    if (!v || filter === "all") return;
    if (filter === "starred" && !v.pictures.some((p) => p.favourite)) setFilter("all");
    else if (filter !== "starred" && !v.pictures.some((p) => p.kind === filter)) setFilter("all");
  }, [v, filter]);

  // Keyboard shortcuts: Escape closes, arrows step gallery, F stars, C compares, R reframes, I info.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (hidden || e.defaultPrevented || !isTopBackdrop(backdropRef.current)) return;
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        if (multiMode) {
          setMultiMode(false);
          setMultiPicked(new Set());
        } else if (info) setInfo(false);
        else close();
        return;
      }
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (e.target as HTMLElement | null)?.isContentEditable) return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      if ((e.key === "ArrowLeft" || e.key === "ArrowRight") && pictures.length > 1) {
        e.preventDefault();
        const idx = pictures.findIndex((p) => p.id === selected);
        const nextIdx = e.key === "ArrowRight" ? (idx + 1) % pictures.length : (idx <= 0 ? pictures.length - 1 : idx - 1);
        setSelected(pictures[nextIdx].id);
      } else if (e.key.toLowerCase() === "f" && pic) {
        e.preventDefault();
        studioApi.update(target, pic.id, { favourite: !pic.favourite }).then((x) => apply(x)).catch((err) => setError(String(err)));
      } else if (e.key.toLowerCase() === "c" && parent) {
        e.preventDefault();
        setReframe(false);
        setShowCompare((c) => !c);
      } else if (e.key.toLowerCase() === "r" && !isClub && pic) {
        e.preventDefault();
        setReframe((r) => !r);
      } else if (e.key.toLowerCase() === "i" && pic) {
        e.preventDefault();
        setInfo((x) => !x);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [close, info, hidden, multiMode, pictures, selected, pic?.id, pic?.favourite, parent?.id, isClub, apply, key]);

  const slotsByPic = useMemo(() => {
    const m = new Map<string, string[]>();
    if (!v) return m;
    for (const [slot, id] of Object.entries(v.chosen)) {
      const list = m.get(id);
      if (list) list.push(slot);
      else m.set(id, [slot]);
    }
    return m;
  }, [v]);
  const slotsOf = (id: string) => slotsByPic.get(id) ?? [];
  const elapsed = mine && job ? Math.max(0, Math.round(now / 1000 - job.started)) : started ? Math.max(0, Math.round((now - started) / 1000)) : 0;
  const tip = TIPS[Math.floor(elapsed / 6) % TIPS.length];

  if (!v) {
    return createPortal(
      <div ref={backdropRef} className="studio-backdrop" style={{ zIndex }} onMouseDown={(e) => e.target === e.currentTarget && close()}>
        <div className="studio studio-loading">
          {error ? (
            <>
              <p className="error">{error}</p>
              <button className="studio-link" onClick={close}>
                Close
              </button>
            </>
          ) : (
            <div className="studio-spinner" />
          )}
        </div>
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

  const headThumbId = v.chosen.face ?? v.chosen.crest ?? v.chosen.logo ?? null;
  const headThumb = headThumbId ? v.pictures.find((p) => p.id === headThumbId)?.thumb ?? null : null;
  const stageImg = pic ? full[pic.id] ?? pic.thumb : null;
  const parentImg = parent ? full[parent.id] ?? parent.thumb : null;
  const comparing = !!parentImg && showCompare && !reframe;
  const myPresetSlot = pic ? v.presets.find((p) => p.key === pic.kind)?.slot : undefined;
  const canImprove = !!pic && pic.source === "generated" && pic.kind !== "kickfeed" && pic.model !== "The game's kit drawing";

  return createPortal(
    <div ref={backdropRef} className={`studio-backdrop ${hidden ? "studio-hidden" : ""}`} style={{ zIndex }} aria-hidden={hidden} onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div
        className={`studio ${drag ? "dragging" : ""}`}
        role="dialog"
        aria-label={`Image studio: ${v.name}`}
        style={v.club ? ({ "--studio-club": v.club.home.primary, "--studio-club-2": v.club.home.secondary } as React.CSSProperties) : undefined}
        onDragEnter={(e) => {
          if (!e.dataTransfer.types.includes("Files")) return;
          e.preventDefault();
          dragDepth.current += 1;
          setDrag(true);
        }}
        onDragOver={(e) => {
          if (!e.dataTransfer.types.includes("Files")) return;
          e.preventDefault();
        }}
        onDragLeave={(e) => {
          if (!e.dataTransfer.types.includes("Files")) return;
          dragDepth.current = Math.max(0, dragDepth.current - 1);
          if (dragDepth.current === 0) setDrag(false);
        }}
        onDrop={(e) => {
          e.preventDefault();
          dragDepth.current = 0;
          setDrag(false);
          const file = e.dataTransfer.files?.[0];
          if (!file) return;
          setMode("upload");
          upload(file);
        }}
      >
        <header className="studio-head">
          <div className="studio-who">
            <div className="studio-avatar">{headThumb ? <img src={headThumb} alt="" /> : fallback}</div>
            <div>
              <div className="studio-eyebrow">Image studio</div>
              <h2>{v.name}</h2>
              <div className="studio-sub">
                {v.role}
                {v.club && !isClub ? ` · ${v.club.name}` : ""}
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
              ref={canvasRef}
              className={`studio-canvas ${reframe ? "reframe" : ""} ${pic && pic.width > pic.height ? "wide" : ""}`}
              onClick={(e) => {
                if (!reframe || !pic) return;
                const img = (e.currentTarget as HTMLElement).querySelector<HTMLImageElement>("img.studio-main-img");
                if (!img) return;
                const r = renderedImageRect(img);
                if (!r.width || !r.height) return;
                const fx = Math.round(((e.clientX - r.left) / r.width) * 100);
                const fy = Math.round(((e.clientY - r.top) / r.height) * 100);
                studioApi
                  .update(target, pic.id, { focus: [Math.max(0, Math.min(100, fx)), Math.max(0, Math.min(100, fy))] })
                  .then((x) => apply(x))
                  .catch((err) => setError(String(err)));
              }}
            >
              {stageImg ? (
                comparing ? (
                  <div className="studio-compare" style={{ "--split": `${compare}%` } as React.CSSProperties}>
                    <img src={parentImg!} alt="Before" className="before" />
                    <img src={stageImg} alt={kindLabel(v, pic!.kind)} className="after" />
                    <div className="studio-compare-divider" aria-hidden="true">
                      <span />
                    </div>
                    <input type="range" min={0} max={100} value={compare} onChange={(e) => setCompare(Number(e.target.value))} aria-label="Compare before and after" />
                    <span className="studio-tag left">Before</span>
                    <span className="studio-tag right">After</span>
                  </div>
                ) : (
                  <img src={stageImg} alt={kindLabel(v, pic!.kind)} className="studio-main-img" onLoad={measureFocusBox} />
                )
              ) : (
                <div className="studio-empty">
                  <div className="studio-empty-art">{fallback}</div>
                  <h3>No pictures yet</h3>
                  <p>{isSponsor ? "Create the company's logo, or upload one. It goes on kits, boards and the stadium." : isClub ? "Create a crest, kits and your ground, or upload the club's own." : "Create a portrait, bring the drawn face to life, or upload a photo."}</p>
                </div>
              )}
              {reframe && pic && focusBox && (
                <i
                  className="studio-focus"
                  style={{
                    left: `${focusBox.left + (pic.focus[0] / 100) * focusBox.width}px`,
                    top: `${focusBox.top + (pic.focus[1] / 100) * focusBox.height}px`,
                  }}
                />
              )}
              {reframe && pic && stageImg && (
                <div className="studio-crop-previews" onClick={(e) => e.stopPropagation()}>
                  <div className="studio-crop-item">
                    <div className="studio-crop-box sq">
                      <img src={stageImg} alt="" style={{ objectPosition: `${pic.focus[0]}% ${pic.focus[1]}%` }} />
                    </div>
                    <span>1:1</span>
                  </div>
                  <div className="studio-crop-item">
                    <div className="studio-crop-box tall">
                      <img src={stageImg} alt="" style={{ objectPosition: `${pic.focus[0]}% ${pic.focus[1]}%` }} />
                    </div>
                    <span>4:5</span>
                  </div>
                  <div className="studio-crop-item">
                    <div className="studio-crop-box wide">
                      <img src={stageImg} alt="" style={{ objectPosition: `${pic.focus[0]}% ${pic.focus[1]}%` }} />
                    </div>
                    <span>16:9</span>
                  </div>
                </div>
              )}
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
                        <button
                          key={slot}
                          className="studio-primary-sm"
                          onClick={() => studioApi.choose(target, slot, pic.id).then((x) => apply(x)).catch((e) => setError(String(e)))}
                        >
                          Use as {label.toLowerCase()}
                        </button>
                      ),
                    )}
                  {isClub && myPresetSlot && v.chosen[myPresetSlot] !== pic.id && (
                    <button
                      className="studio-primary-sm"
                      onClick={() => studioApi.choose(target, myPresetSlot, pic.id).then((x) => apply(x)).catch((e) => setError(String(e)))}
                    >
                      Use as {slotLabel(v, myPresetSlot).toLowerCase()}
                    </button>
                  )}
                  {isClub && v.slots.length > 1 && (
                    <select
                      className="studio-select"
                      value=""
                      onChange={(e) => e.target.value && studioApi.choose(target, e.target.value, pic.id).then((x) => apply(x)).catch((err) => setError(String(err)))}
                      aria-label="Use as"
                    >
                      <option value="">Use as…</option>
                      {v.slots.map(([s, l]) => (
                        <option key={s} value={s}>
                          {v.chosen[s] === pic.id ? `✓ ${l}` : l}
                        </option>
                      ))}
                    </select>
                  )}
                  {parentImg && (
                    <button
                      className={`studio-icon-btn ${comparing ? "on" : ""}`}
                      onClick={() => {
                        setReframe(false);
                        setShowCompare((c) => !c);
                      }}
                      data-tip={comparing ? "Hide before/after slider (C)" : "Compare with parent picture (C)"}
                      aria-label="Compare before and after"
                    >
                      <StudioIcon name="layers" />
                    </button>
                  )}
                  <button
                    className={`studio-icon-btn ${pic.favourite ? "on" : ""}`}
                    onClick={() => studioApi.update(target, pic.id, { favourite: !pic.favourite }).then((x) => apply(x)).catch((e) => setError(String(e)))}
                    data-tip={pic.favourite ? "Starred: kept forever (F)" : "Star: keep it forever (F)"}
                    aria-label="Star"
                  >
                    <StudioIcon name="star" />
                  </button>
                  {!isClub && (
                    <button
                      className={`studio-icon-btn ${reframe ? "on" : ""}`}
                      onClick={() => setReframe((r) => !r)}
                      data-tip="Reframe: click the picture where the face should be centred (R)"
                      aria-label="Reframe"
                    >
                      <StudioIcon name="focus" />
                    </button>
                  )}
                  {canImprove && (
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
                  <button className={`studio-icon-btn ${info ? "on" : ""}`} onClick={() => setInfo((i) => !i)} data-tip="How it was made (I)" aria-label="Details">
                    <StudioIcon name="info" />
                  </button>
                  {confirmDelete ? (
                    <>
                      <button
                        className="studio-primary-sm studio-danger-btn"
                        onClick={() => {
                          const removedId = pic.id;
                          const next = v.pictures.find((p) => p.id !== removedId)?.id ?? null;
                          setConfirmDelete(false);
                          studioApi
                            .remove(target, removedId)
                            .then((x) => {
                              setFull((f) => {
                                const copy = { ...f };
                                delete copy[removedId];
                                return copy;
                              });
                              apply(x);
                              setSelected(next);
                            })
                            .catch((e) => setError(String(e)));
                        }}
                      >
                        Delete?
                      </button>
                      <button className="studio-icon-btn" onClick={() => setConfirmDelete(false)} aria-label="Cancel delete" data-tip="Cancel">
                        <StudioIcon name="close" />
                      </button>
                    </>
                  ) : (
                    <button
                      className="studio-icon-btn studio-danger"
                      onClick={() => setConfirmDelete(true)}
                      data-tip="Delete this picture"
                      aria-label="Delete"
                    >
                      <StudioIcon name="trash" />
                    </button>
                  )}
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
                      <dd className="studio-seed-row">
                        <span>{pic.seed}</span>
                        <button
                          type="button"
                          className="studio-link small"
                          onClick={() => {
                            setLockedSeed(pic.seed);
                            if (v.presets.some((pr) => pr.key === pic.kind)) setKind(pic.kind);
                            setMode("create");
                          }}
                        >
                          Remix with this seed
                        </button>
                      </dd>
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
                    <button key={s.key} className={`studio-style s-${s.key} ${style === s.key ? "active" : ""}`} onClick={() => pickStyle(s.key)}>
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
                <SeedControls lockedSeed={lockedSeed} setLockedSeed={setLockedSeed} customNeg={customNeg} setCustomNeg={setCustomNeg} />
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
                        {r === "crest"
                          ? `${v.club!.name} crest`
                          : r === "kit_home"
                          ? "Home kit"
                          : r === "kit_away"
                          ? "Away kit"
                          : r === "kit_third"
                          ? "Third kit"
                          : r === "kit_keeper"
                          ? "Goalkeeper kit"
                          : "Training top"}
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
                <SeedControls lockedSeed={lockedSeed} setLockedSeed={setLockedSeed} customNeg={customNeg} setCustomNeg={setCustomNeg} />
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
          <div className="studio-gallery-bar">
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
            {v.pictures.length > 1 && (
              <div className="studio-gallery-tools">
                <select
                  className="studio-select studio-sort-select"
                  value={sortBy}
                  onChange={(e) => setSortBy(e.target.value as "newest" | "starred" | "kind")}
                  aria-label="Sort gallery"
                >
                  <option value="newest">Newest</option>
                  <option value="starred">Starred first</option>
                  <option value="kind">By kind</option>
                </select>
                {multiMode ? (
                  <>
                    <button
                      type="button"
                      className="studio-primary-sm studio-danger-btn"
                      disabled={multiPicked.size === 0}
                      onClick={() => {
                        const ids = Array.from(multiPicked);
                        setMultiMode(false);
                        setMultiPicked(new Set());
                        studioApi
                          .removeMany(target, ids)
                          .then((x) => {
                            setFull((f) => {
                              const copy = { ...f };
                              for (const id of ids) delete copy[id];
                              return copy;
                            });
                            apply(x);
                            if (selected && ids.includes(selected)) {
                              setSelected(x.pictures[0]?.id ?? null);
                            }
                          })
                          .catch((e) => setError(String(e)));
                      }}
                    >
                      Delete ({multiPicked.size})
                    </button>
                    <button
                      type="button"
                      className="studio-link small"
                      onClick={() => {
                        setMultiMode(false);
                        setMultiPicked(new Set());
                      }}
                    >
                      Cancel
                    </button>
                  </>
                ) : (
                  <button type="button" className="studio-link small" onClick={() => setMultiMode(true)}>
                    Select
                  </button>
                )}
              </div>
            )}
          </div>
          <div className="studio-strip">
            {working && (
              <div className="studio-thumb pending">
                <div className="studio-shimmer" />
              </div>
            )}
            {pictures.map((p) => {
              const checked = multiPicked.has(p.id);
              return (
                <button
                  key={p.id}
                  className={`studio-thumb ${p.id === selected && !multiMode ? "active" : ""} ${multiMode && checked ? "picked" : ""}`}
                  onClick={() => {
                    if (multiMode) {
                      setMultiPicked((s) => {
                        const n = new Set(s);
                        if (n.has(p.id)) n.delete(p.id);
                        else n.add(p.id);
                        return n;
                      });
                    } else {
                      setSelected(p.id);
                    }
                  }}
                  title={kindLabel(v, p.kind)}
                >
                  {p.thumb ? <img src={p.thumb} alt="" loading="lazy" style={{ objectPosition: `${p.focus[0]}% ${p.focus[1]}%` }} /> : <span />}
                  {multiMode && <i className={`studio-pick-check ${checked ? "on" : ""}`}>{checked ? "✓" : ""}</i>}
                  {slotsOf(p.id).length > 0 && <i className="studio-badge">{slotsOf(p.id).map((s) => slotLabel(v, s)).join(", ")}</i>}
                  {p.favourite && <i className="studio-star">★</i>}
                </button>
              );
            })}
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

/** Per-picture seed lock and custom negative prompt controls. */
function SeedControls({
  lockedSeed,
  setLockedSeed,
  customNeg,
  setCustomNeg,
}: {
  lockedSeed: number | null;
  setLockedSeed: (s: number | null) => void;
  customNeg: string;
  setCustomNeg: (v: string) => void;
}) {
  return (
    <details className="studio-seed-box" open={lockedSeed !== null || customNeg.length > 0}>
      <summary>
        <span>Seed &amp; avoid</span>
        {lockedSeed !== null && <em className="studio-seed-pill">#{lockedSeed}</em>}
      </summary>
      <div className="studio-seed-fields">
        <div className="studio-seed-input-row">
          <input
            type="number"
            min={0}
            max={4294967295}
            className="studio-input"
            placeholder="Random seed"
            value={lockedSeed ?? ""}
            onChange={(e) => {
              const raw = e.target.value.trim();
              if (!raw) setLockedSeed(null);
              else {
                const n = Number(raw);
                if (Number.isFinite(n) && n >= 0) setLockedSeed(Math.floor(n) >>> 0);
              }
            }}
          />
          {lockedSeed !== null && (
            <button type="button" className="studio-link small" onClick={() => setLockedSeed(null)}>
              Unlock
            </button>
          )}
        </div>
        <input
          type="text"
          className="studio-input"
          placeholder="Extra things to avoid (optional, e.g. beard, hat)"
          maxLength={200}
          value={customNeg}
          onChange={(e) => setCustomNeg(e.target.value)}
        />
      </div>
    </details>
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
