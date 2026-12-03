import { useEffect, useRef, useState } from "react";
import { studioApi } from "./api";
import { crestPng, facePng } from "./art";
import type { StudioView } from "./types";

type CardPreset = "clean" | "spotlight" | "signing" | "matchday" | "card";
type AspectKey = "1:1" | "4:5" | "16:9";

const ASPECTS: Record<AspectKey, { label: string; w: number; h: number }> = {
  "1:1": { label: "1:1", w: 768, h: 768 },
  "4:5": { label: "4:5", w: 768, h: 960 },
  "16:9": { label: "16:9", w: 1280, h: 720 },
};

function defaultAspectForKind(kind: string, view: StudioView): AspectKey {
  const p = view.presets.find((x) => x.key === kind);
  if (!p) return "1:1";
  if (p.width > p.height) return "16:9";
  if (p.height > p.width) return "4:5";
  return "1:1";
}

function parseHexRgb(color: string): [number, number, number] | null {
  const h = color.trim().replace(/^#/, "");
  if (h.length === 3 && /^[0-9a-f]{3}$/i.test(h)) {
    return [parseInt(h[0] + h[0], 16), parseInt(h[1] + h[1], 16), parseInt(h[2] + h[2], 16)];
  }
  if (h.length === 6 && /^[0-9a-f]{6}$/i.test(h)) {
    return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];
  }
  return null;
}

function withAlpha(color: string, alpha: number): string {
  const rgb = parseHexRgb(color);
  return rgb ? `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${alpha})` : `rgba(29, 78, 216, ${alpha})`;
}

function contrastText(bg: string): string {
  const rgb = parseHexRgb(bg);
  if (!rgb) return "#ffffff";
  const lum = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255;
  return lum > 0.68 ? "#0f172a" : "#ffffff";
}

/**
 * 100% offline HTML5 Canvas photo editor and football graphic composer.
 * Supports aspect ratio presets (1:1, 4:5, 16:9), direct drag-to-pan + wheel zoom,
 * club crest stamping, and 5 football card/poster templates with zero GPU needed.
 */
export default function CanvasEditor({
  view,
  sourceUrl,
  isClub,
  busy,
  onSave,
}: {
  view: StudioView;
  sourceUrl: string | null;
  isClub: boolean;
  busy: boolean;
  onSave: (kind: string, dataUrl: string) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const crestImgRef = useRef<HTMLImageElement | null>(null);
  const dragRef = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);

  const [loadedSrc, setLoadedSrc] = useState<string | null>(null);
  const [crestReady, setCrestReady] = useState(0);
  const [customFile, setCustomFile] = useState<string | null>(null);

  const initialKind = view.presets[0]?.key ?? (isClub ? "crest" : "portrait");
  const [saveKind, setSaveKind] = useState<string>(initialKind);
  const [aspect, setAspect] = useState<AspectKey>(() => defaultAspectForKind(initialKind, view));
  const [zoom, setZoom] = useState(1);
  const [panX, setPanX] = useState(0);
  const [panY, setPanY] = useState(0);
  const [rotate, setRotate] = useState(0);
  const [brightness, setBrightness] = useState(100);
  const [contrast, setContrast] = useState(105);
  const [saturation, setSaturation] = useState(105);
  const [clubTint, setClubTint] = useState(false);
  const [showCrest, setShowCrest] = useState(true);
  const [preset, setPreset] = useState<CardPreset>("clean");
  const [headline, setHeadline] = useState("");
  const [dragging, setDragging] = useState(false);

  const primary = view.club?.home.primary ?? "#1d4ed8";
  const secondary = view.club?.home.secondary ?? "#f8fafc";
  const { w: W, h: H } = ASPECTS[aspect];

  // Load main subject image
  useEffect(() => {
    let alive = true;
    const load = async () => {
      let url = customFile ?? sourceUrl;
      if (!url) {
        if (isClub && view.club) {
          url = await crestPng(view.club).catch(() => null);
        } else if (view.look) {
          url = await facePng(view.look, primary, secondary).catch(() => null);
        }
      }
      if (!alive) return;
      if (!url) {
        imgRef.current = null;
        setLoadedSrc(null);
        return;
      }
      const img = new Image();
      img.crossOrigin = "anonymous";
      img.onload = () => {
        if (!alive) return;
        imgRef.current = img;
        setLoadedSrc(url);
      };
      img.src = url;
    };
    load();
    return () => {
      alive = false;
    };
  }, [customFile, sourceUrl, isClub, view.club, view.look, primary, secondary]);

  // Load club crest (chosen studio crest or drawn crest) for optional badge stamp
  useEffect(() => {
    if (!view.club) {
      crestImgRef.current = null;
      return;
    }
    let alive = true;
    const loadCrest = async () => {
      const art = await studioApi.art({ kind: "club", id: view.club!.id }, "crest", false).catch(() => null);
      const url = art?.url ?? (await crestPng(view.club!).catch(() => null));
      if (!alive || !url) return;
      const img = new Image();
      img.crossOrigin = "anonymous";
      img.onload = () => {
        if (!alive) return;
        crestImgRef.current = img;
        setCrestReady((n) => n + 1);
      };
      img.src = url;
    };
    loadCrest();
    return () => {
      alive = false;
    };
  }, [view.club]);

  // Render preview canvas whenever controls change
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, W, H);

    // Background gradient
    const bg = ctx.createLinearGradient(0, 0, W, H);
    if (clubTint || preset !== "clean") {
      bg.addColorStop(0, primary);
      bg.addColorStop(0.62, "#0f172a");
      bg.addColorStop(1, "#020617");
    } else {
      bg.addColorStop(0, "#111827");
      bg.addColorStop(1, "#090d16");
    }
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, W, H);

    // Subtle diagonal club stripe accent on poster modes
    if (preset !== "clean") {
      ctx.save();
      ctx.globalAlpha = preset === "matchday" ? 0.22 : 0.14;
      ctx.fillStyle = secondary;
      ctx.beginPath();
      ctx.moveTo(W * 0.62, 0);
      ctx.lineTo(W, 0);
      ctx.lineTo(W * 0.45, H);
      ctx.lineTo(W * 0.15, H);
      ctx.closePath();
      ctx.fill();
      ctx.restore();
    }

    // Subject image with filters + transform
    const img = imgRef.current;
    if (img && img.naturalWidth > 0) {
      ctx.save();
      ctx.filter = `brightness(${brightness}%) contrast(${contrast}%) saturate(${saturation}%)`;
      ctx.translate(W / 2 + (panX / 100) * W * 0.45, H / 2 + (panY / 100) * H * 0.45);
      ctx.rotate((rotate * Math.PI) / 180);
      const scale = Math.max(W / img.naturalWidth, H / img.naturalHeight) * zoom;
      const dw = img.naturalWidth * scale;
      const dh = img.naturalHeight * scale;
      ctx.drawImage(img, -dw / 2, -dh / 2, dw, dh);
      ctx.restore();
    }

    // Optional club atmosphere vignette
    if (clubTint) {
      const vig = ctx.createRadialGradient(W / 2, H * 0.42, Math.min(W, H) * 0.18, W / 2, H / 2, Math.max(W, H) * 0.72);
      vig.addColorStop(0, "rgba(0,0,0,0)");
      vig.addColorStop(1, withAlpha(primary, 0.42));
      ctx.fillStyle = vig;
      ctx.fillRect(0, 0, W, H);
    }

    const scaleU = Math.min(W, H) / 768;

    // Trading card frame
    if (preset === "card") {
      const pad = Math.round(24 * scaleU);
      const foot = ctx.createLinearGradient(0, H * 0.56, 0, H);
      foot.addColorStop(0, "rgba(2,6,23,0)");
      foot.addColorStop(0.55, "rgba(2,6,23,0.78)");
      foot.addColorStop(1, "rgba(2,6,23,0.97)");
      ctx.fillStyle = foot;
      ctx.fillRect(0, H * 0.56, W, H * 0.44);

      // Outer metallic/club border
      ctx.strokeStyle = secondary;
      ctx.lineWidth = Math.max(4, Math.round(8 * scaleU));
      ctx.strokeRect(pad, pad, W - pad * 2, H - pad * 2);
      ctx.strokeStyle = primary;
      ctx.lineWidth = Math.max(2, Math.round(4 * scaleU));
      ctx.strokeRect(pad + 8 * scaleU, pad + 8 * scaleU, W - (pad + 8 * scaleU) * 2, H - (pad + 8 * scaleU) * 2);

      const tag = (headline.trim() || view.role || "FIRST TEAM").toUpperCase();
      ctx.font = `800 ${Math.round(20 * scaleU)}px system-ui, -apple-system, sans-serif`;
      const tw = Math.min(ctx.measureText(tag).width, W - 140 * scaleU);
      ctx.fillStyle = primary;
      ctx.fillRect(pad + 20 * scaleU, pad + 20 * scaleU, tw + 30 * scaleU, 38 * scaleU);
      ctx.fillStyle = contrastText(primary);
      ctx.textBaseline = "middle";
      ctx.fillText(tag, pad + 35 * scaleU, pad + 39 * scaleU, W - 140 * scaleU);

      ctx.fillStyle = "#ffffff";
      ctx.textBaseline = "alphabetic";
      const displayName = view.name.toUpperCase();
      const maxW = W - (pad + 28 * scaleU) * 2;
      let fontSize = Math.round(50 * scaleU);
      ctx.font = `900 ${fontSize}px system-ui, -apple-system, sans-serif`;
      while (fontSize > 24 && ctx.measureText(displayName).width > maxW) {
        fontSize -= 3;
        ctx.font = `900 ${fontSize}px system-ui, -apple-system, sans-serif`;
      }
      ctx.fillText(displayName, pad + 24 * scaleU, H - pad - 56 * scaleU, maxW);
      const sub = [view.club?.name, view.role].filter(Boolean).join(" · ").toUpperCase();
      ctx.fillStyle = "rgba(226, 232, 240, 0.88)";
      ctx.font = `700 ${Math.round(20 * scaleU)}px system-ui, -apple-system, sans-serif`;
      ctx.fillText(sub, pad + 24 * scaleU, H - pad - 22 * scaleU, maxW);
    }

    // Poster overlays (Spotlight, Signing, Matchday)
    if (preset === "spotlight" || preset === "signing" || preset === "matchday") {
      const foot = ctx.createLinearGradient(0, H * 0.48, 0, H);
      foot.addColorStop(0, "rgba(2,6,23,0)");
      foot.addColorStop(0.55, "rgba(2,6,23,0.74)");
      foot.addColorStop(1, "rgba(2,6,23,0.96)");
      ctx.fillStyle = foot;
      ctx.fillRect(0, H * 0.48, W, H * 0.52);

      // Top club trim bar
      ctx.fillStyle = primary;
      ctx.fillRect(0, 0, W, Math.round(14 * scaleU));
      ctx.fillStyle = secondary;
      ctx.fillRect(0, Math.round(14 * scaleU), W, Math.round(4 * scaleU));

      // Top-left badge pill
      const defaultBadge = preset === "signing" ? "OFFICIAL SIGNING" : preset === "matchday" ? "MATCHDAY" : "MATCHDAY SPOTLIGHT";
      const badgeText = (headline.trim() || defaultBadge).toUpperCase();
      ctx.font = `800 ${Math.round(22 * scaleU)}px system-ui, -apple-system, sans-serif`;
      const tw = Math.min(ctx.measureText(badgeText).width, W - 180 * scaleU);
      ctx.fillStyle = primary;
      ctx.fillRect(36 * scaleU, 42 * scaleU, tw + 34 * scaleU, 42 * scaleU);
      ctx.fillStyle = contrastText(primary);
      ctx.textBaseline = "middle";
      ctx.fillText(badgeText, 53 * scaleU, 63 * scaleU, W - 180 * scaleU);

      // Bottom accent bar
      ctx.fillStyle = secondary;
      ctx.fillRect(36 * scaleU, H - 150 * scaleU, 72 * scaleU, 6 * scaleU);

      // Subject name
      ctx.fillStyle = "#ffffff";
      ctx.textBaseline = "alphabetic";
      const displayName = (preset === "matchday" && view.club ? view.club.name : view.name).toUpperCase();
      const maxW = W - 72 * scaleU;
      let fontSize = Math.round(54 * scaleU);
      ctx.font = `900 ${fontSize}px system-ui, -apple-system, sans-serif`;
      while (fontSize > 26 && ctx.measureText(displayName).width > maxW) {
        fontSize -= 3;
        ctx.font = `900 ${fontSize}px system-ui, -apple-system, sans-serif`;
      }
      ctx.fillText(displayName, 36 * scaleU, H - 82 * scaleU, maxW);

      const sub = [view.club?.name, view.role].filter(Boolean).join(" · ").toUpperCase();
      ctx.fillStyle = "rgba(226, 232, 240, 0.88)";
      ctx.font = `700 ${Math.round(21 * scaleU)}px system-ui, -apple-system, sans-serif`;
      ctx.fillText(sub, 36 * scaleU, H - 42 * scaleU, maxW);
    }

    // Optional top-right club crest watermark/stamp on graphic templates
    const crest = crestImgRef.current;
    if (showCrest && preset !== "clean" && crest && crest.naturalWidth > 0) {
      const box = Math.round(92 * scaleU);
      const margin = Math.round(36 * scaleU);
      const scale = Math.min(box / crest.naturalWidth, box / crest.naturalHeight);
      const cw = crest.naturalWidth * scale;
      const ch = crest.naturalHeight * scale;
      ctx.save();
      ctx.shadowColor = "rgba(0,0,0,0.55)";
      ctx.shadowBlur = 12 * scaleU;
      ctx.drawImage(crest, W - margin - cw, margin + 6 * scaleU, cw, ch);
      ctx.restore();
    }
  }, [
    loadedSrc,
    crestReady,
    W,
    H,
    zoom,
    panX,
    panY,
    rotate,
    brightness,
    contrast,
    saturation,
    clubTint,
    showCrest,
    preset,
    headline,
    primary,
    secondary,
    view.name,
    view.club,
    view.role,
  ]);

  const reset = () => {
    setCustomFile(null);
    setZoom(1);
    setPanX(0);
    setPanY(0);
    setRotate(0);
    setBrightness(100);
    setContrast(105);
    setSaturation(105);
    setClubTint(false);
    setShowCrest(true);
    setPreset("clean");
    setHeadline("");
  };

  const handleSave = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    onSave(saveKind, canvas.toDataURL("image/png"));
  };

  const pickFile = (file: File | undefined) => {
    if (!file) return;
    const r = new FileReader();
    r.onload = () => setCustomFile(String(r.result));
    r.readAsDataURL(file);
  };

  const onPointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = { x: e.clientX, y: e.clientY, panX, panY };
    setDragging(true);
  };
  const onPointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!dragRef.current) return;
    const rect = e.currentTarget.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const dx = ((e.clientX - dragRef.current.x) / rect.width) * 180;
    const dy = ((e.clientY - dragRef.current.y) / rect.height) * 180;
    setPanX(Math.max(-50, Math.min(50, Math.round(dragRef.current.panX + dx))));
    setPanY(Math.max(-50, Math.min(50, Math.round(dragRef.current.panY + dy))));
  };
  const onPointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (dragRef.current) {
      e.currentTarget.releasePointerCapture(e.pointerId);
      dragRef.current = null;
      setDragging(false);
    }
  };

  return (
    <div className="canvas-editor">
      <div className="canvas-editor-preview-wrap">
        <canvas
          ref={canvasRef}
          width={W}
          height={H}
          className={`canvas-editor-preview ${dragging ? "grabbing" : ""}`}
          style={{ aspectRatio: `${W} / ${H}` }}
          title="Drag to pan · Scroll to zoom"
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerUp}
          onWheel={(e) => {
            e.preventDefault();
            setZoom((z) => Math.max(0.6, Math.min(2.2, Number((z - Math.sign(e.deltaY) * 0.06).toFixed(2)))));
          }}
        />
        <span className="canvas-editor-tip">Drag image to pan · Scroll to zoom</span>
      </div>

      <div className="canvas-editor-controls">
        <div className="canvas-editor-row">
          <label className="small muted">Frame</label>
          <div className="studio-seg">
            {(Object.keys(ASPECTS) as AspectKey[]).map((a) => (
              <button key={a} type="button" className={aspect === a ? "active" : ""} onClick={() => setAspect(a)}>
                {ASPECTS[a].label}
              </button>
            ))}
          </div>
        </div>

        <div className="canvas-editor-row">
          <label className="small muted">Template</label>
          <div className="studio-seg compact-seg">
            {(
              [
                ["clean", "Clean"],
                ["spotlight", "Spot"],
                ["signing", "Sign"],
                ["matchday", "Match"],
                ["card", "Card"],
              ] as [CardPreset, string][]
            ).map(([k, lbl]) => (
              <button key={k} type="button" className={preset === k ? "active" : ""} onClick={() => setPreset(k)}>
                {lbl}
              </button>
            ))}
          </div>
        </div>

        {preset !== "clean" && (
          <input
            className="studio-input"
            placeholder={preset === "signing" ? "Banner text (default: OFFICIAL SIGNING)" : preset === "card" ? "Role badge (default: player role)" : "Banner text"}
            value={headline}
            maxLength={40}
            onChange={(e) => setHeadline(e.target.value)}
          />
        )}

        <div className="canvas-editor-sliders">
          <label>
            <span>Zoom ({Math.round(zoom * 100)}%)</span>
            <input type="range" min={0.6} max={2.2} step={0.02} value={zoom} onChange={(e) => setZoom(Number(e.target.value))} />
          </label>
          <label>
            <span>Rotate ({rotate}°)</span>
            <input type="range" min={-30} max={30} step={1} value={rotate} onChange={(e) => setRotate(Number(e.target.value))} />
          </label>
          <label>
            <span>Brightness ({brightness}%)</span>
            <input type="range" min={60} max={150} step={2} value={brightness} onChange={(e) => setBrightness(Number(e.target.value))} />
          </label>
          <label>
            <span>Contrast ({contrast}%)</span>
            <input type="range" min={60} max={160} step={2} value={contrast} onChange={(e) => setContrast(Number(e.target.value))} />
          </label>
          <label>
            <span>Saturation ({saturation}%)</span>
            <input type="range" min={0} max={180} step={2} value={saturation} onChange={(e) => setSaturation(Number(e.target.value))} />
          </label>
        </div>

        <div className="row tight wrap">
          <label className="studio-browse-skip">
            <input type="checkbox" checked={clubTint} onChange={(e) => setClubTint(e.target.checked)} /> Club vignette
          </label>
          {preset !== "clean" && view.club && (
            <label className="studio-browse-skip">
              <input type="checkbox" checked={showCrest} onChange={(e) => setShowCrest(e.target.checked)} /> Club crest badge
            </label>
          )}
        </div>

        <div className="canvas-editor-row">
          <label className="small muted">Save as</label>
          <select
            className="studio-select"
            value={saveKind}
            onChange={(e) => {
              const next = e.target.value;
              setSaveKind(next);
              setAspect(defaultAspectForKind(next, view));
            }}
          >
            {view.presets.map((p) => (
              <option key={p.key} value={p.key}>
                {p.label}
              </option>
            ))}
            <option value="kickfeed">Kickfeed graphic</option>
          </select>
        </div>

        <div className="row tight wrap" style={{ marginTop: 4 }}>
          <label className="studio-link" style={{ cursor: "pointer" }}>
            Load local image…
            <input
              type="file"
              accept="image/png,image/jpeg,image/webp"
              hidden
              onChange={(e) => {
                pickFile(e.target.files?.[0]);
                e.target.value = "";
              }}
            />
          </label>
          <button type="button" className="studio-link" onClick={reset}>
            Reset
          </button>
        </div>

        <button type="button" className="studio-go" disabled={busy} onClick={handleSave}>
          Save graphic to gallery
        </button>
      </div>
    </div>
  );
}
