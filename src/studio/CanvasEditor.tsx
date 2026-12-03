import { useEffect, useRef, useState } from "react";
import { crestPng, facePng } from "./art";
import type { StudioView } from "./types";

type CardPreset = "clean" | "spotlight" | "signing";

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
 * Runs instantly with zero GPU/AI model required, and saves straight into the gallery.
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
  const [loadedSrc, setLoadedSrc] = useState<string | null>(null);
  const [customFile, setCustomFile] = useState<string | null>(null);

  const [zoom, setZoom] = useState(1);
  const [panX, setPanX] = useState(0);
  const [panY, setPanY] = useState(0);
  const [rotate, setRotate] = useState(0);
  const [brightness, setBrightness] = useState(100);
  const [contrast, setContrast] = useState(105);
  const [saturation, setSaturation] = useState(105);
  const [clubTint, setClubTint] = useState(false);
  const [preset, setPreset] = useState<CardPreset>("clean");
  const [headline, setHeadline] = useState("");
  const [saveKind, setSaveKind] = useState<string>(view.presets[0]?.key ?? (isClub ? "crest" : "portrait"));

  const primary = view.club?.home.primary ?? "#1d4ed8";
  const secondary = view.club?.home.secondary ?? "#f8fafc";

  // Load best available image: user-picked file -> selected gallery image -> drawn face/crest fallback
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

  // Draw preview canvas whenever controls change
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const W = canvas.width;
    const H = canvas.height;
    ctx.clearRect(0, 0, W, H);

    // Background gradient (stadium dark or club-tinted)
    const bg = ctx.createLinearGradient(0, 0, W, H);
    if (clubTint || preset !== "clean") {
      bg.addColorStop(0, primary);
      bg.addColorStop(0.65, "#0f172a");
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
      ctx.globalAlpha = 0.14;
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

    // Draw subject image with filters + transform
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
      const vig = ctx.createRadialGradient(W / 2, H * 0.42, W * 0.18, W / 2, H / 2, W * 0.72);
      vig.addColorStop(0, "rgba(0,0,0,0)");
      vig.addColorStop(1, withAlpha(primary, 0.4));
      ctx.fillStyle = vig;
      ctx.fillRect(0, 0, W, H);
    }

    // Poster / Card overlays
    if (preset === "spotlight" || preset === "signing") {
      // Bottom fade for legible typography
      const foot = ctx.createLinearGradient(0, H * 0.52, 0, H);
      foot.addColorStop(0, "rgba(2,6,23,0)");
      foot.addColorStop(0.55, "rgba(2,6,23,0.72)");
      foot.addColorStop(1, "rgba(2,6,23,0.96)");
      ctx.fillStyle = foot;
      ctx.fillRect(0, H * 0.52, W, H * 0.48);

      // Top club trim bar
      ctx.fillStyle = primary;
      ctx.fillRect(0, 0, W, 14);
      ctx.fillStyle = secondary;
      ctx.fillRect(0, 14, W, 4);

      // Top-left badge pill
      const badgeText = (headline.trim() || (preset === "signing" ? "OFFICIAL SIGNING" : "MATCHDAY SPOTLIGHT")).toUpperCase();
      ctx.font = "800 22px system-ui, -apple-system, sans-serif";
      const tw = Math.min(ctx.measureText(badgeText).width, W - 106);
      ctx.fillStyle = primary;
      ctx.fillRect(36, 42, tw + 34, 42);
      ctx.fillStyle = contrastText(primary);
      ctx.textBaseline = "middle";
      ctx.fillText(badgeText, 53, 64, W - 106);

      // Bottom accent bar
      ctx.fillStyle = secondary;
      ctx.fillRect(36, H - 154, 68, 6);

      // Subject name
      ctx.fillStyle = "#ffffff";
      ctx.font = "900 54px system-ui, -apple-system, sans-serif";
      ctx.textBaseline = "alphabetic";
      const displayName = view.name.toUpperCase();
      const maxW = W - 72;
      let fontSize = 54;
      while (fontSize > 28 && ctx.measureText(displayName).width > maxW) {
        fontSize -= 3;
        ctx.font = `900 ${fontSize}px system-ui, -apple-system, sans-serif`;
      }
      ctx.fillText(displayName, 36, H - 84, maxW);

      // Club & role subtitle
      const sub = [view.club?.name, view.role].filter(Boolean).join(" · ").toUpperCase();
      ctx.fillStyle = "rgba(226, 232, 240, 0.88)";
      ctx.font = "700 22px system-ui, -apple-system, sans-serif";
      ctx.fillText(sub, 36, H - 44, maxW);
    }
  }, [loadedSrc, zoom, panX, panY, rotate, brightness, contrast, saturation, clubTint, preset, headline, primary, secondary, view.name, view.club, view.role]);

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
    setPreset("clean");
    setHeadline("");
  };

  const handleSave = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const dataUrl = canvas.toDataURL("image/png");
    onSave(saveKind, dataUrl);
  };

  const pickFile = (file: File | undefined) => {
    if (!file) return;
    const r = new FileReader();
    r.onload = () => setCustomFile(String(r.result));
    r.readAsDataURL(file);
  };

  return (
    <div className="canvas-editor">
      <div className="canvas-editor-preview-wrap">
        <canvas ref={canvasRef} width={768} height={768} className="canvas-editor-preview" />
      </div>

      <div className="canvas-editor-controls">
        <div className="canvas-editor-row">
          <label className="small muted">Card template</label>
          <div className="studio-seg">
            {(
              [
                ["clean", "Clean"],
                ["spotlight", "Spotlight"],
                ["signing", "Signing"],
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
            placeholder={preset === "signing" ? "Banner text (default: OFFICIAL SIGNING)" : "Banner text (default: MATCHDAY SPOTLIGHT)"}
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
            <span>Pan X ({panX})</span>
            <input type="range" min={-50} max={50} step={1} value={panX} onChange={(e) => setPanX(Number(e.target.value))} />
          </label>
          <label>
            <span>Pan Y ({panY})</span>
            <input type="range" min={-50} max={50} step={1} value={panY} onChange={(e) => setPanY(Number(e.target.value))} />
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

        <label className="studio-browse-skip" style={{ marginTop: 2 }}>
          <input type="checkbox" checked={clubTint} onChange={(e) => setClubTint(e.target.checked)} /> Club-colour stadium vignette
        </label>

        <div className="canvas-editor-row">
          <label className="small muted">Save as</label>
          <select className="studio-select" value={saveKind} onChange={(e) => setSaveKind(e.target.value)}>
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
