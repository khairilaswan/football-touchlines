export type UiZoomMode = "auto" | "75" | "85" | "95" | "100" | "110" | "125";
export type DisplayMode = "maximized" | "fullscreen" | "windowed";

export const UI_ZOOM_OPTIONS: { id: UiZoomMode; label: string; description: string }[] = [
  { id: "auto", label: "Auto", description: "Automatically scales the interface below 1580×880 so every screen stays aligned on laptops and resized windows." },
  { id: "75", label: "75%", description: "Compact scale to fit maximum panels and tables on smaller screens." },
  { id: "85", label: "85%", description: "Slightly zoomed out — ideal for 13–14\" laptops at 125%–150% OS scaling." },
  { id: "95", label: "95%", description: "Subtle compact zoom with crisp readability." },
  { id: "100", label: "100%", description: "Native 1:1 scale designed for 1080p+ full-width desktop monitors." },
  { id: "110", label: "110%", description: "Larger text and controls for 1440p / 4K displays or comfortable viewing." },
  { id: "125", label: "125%", description: "Extra-large interface scale for high-DPI monitors and couch play." },
];

export const DISPLAY_MODE_OPTIONS: { id: DisplayMode; label: string; description: string }[] = [
  { id: "maximized", label: "Maximized", description: "Fills the desktop work area while keeping the taskbar and window controls reachable." },
  { id: "fullscreen", label: "Fullscreen (F11)", description: "True borderless fullscreen across the entire monitor. Press F11 anytime to toggle." },
  { id: "windowed", label: "Windowed", description: "Standard resizable desktop window with automatic interface scaling." },
];

export const FIXED_ZOOM_PRESETS: readonly Exclude<UiZoomMode, "auto">[] = ["75", "85", "95", "100", "110", "125"];

/** Comfortable unzoomed CSS viewport where the full topbar, bookmarks, and 3-column Tactics workspace breathe without clipping. */
export const AUTO_ZOOM_REF_WIDTH = 1580;
export const AUTO_ZOOM_REF_HEIGHT = 880;
export const MIN_AUTO_ZOOM = 0.72;
export const MAX_AUTO_ZOOM = 1.0;
export const MIN_MANUAL_ZOOM = 0.65;
export const MAX_MANUAL_ZOOM = 1.35;

export function isUiZoomMode(v: unknown): v is UiZoomMode {
  return typeof v === "string" && UI_ZOOM_OPTIONS.some((o) => o.id === v);
}

export function isDisplayMode(v: unknown): v is DisplayMode {
  return v === "maximized" || v === "fullscreen" || v === "windowed";
}

/**
 * Computes the proportional auto-zoom factor for a given unzoomed viewport size.
 * Returns 1.0 at or above 1580×880, scales down smoothly below that, and clamps at 0.72
 * so text remains legible on compact laptop screens.
 */
export function computeAutoZoom(viewportWidth: number, viewportHeight: number): number {
  if (!Number.isFinite(viewportWidth) || !Number.isFinite(viewportHeight) || viewportWidth <= 0 || viewportHeight <= 0) {
    return 1;
  }
  const widthRatio = viewportWidth / AUTO_ZOOM_REF_WIDTH;
  const heightRatio = viewportHeight / AUTO_ZOOM_REF_HEIGHT;
  const raw = Math.min(MAX_AUTO_ZOOM, widthRatio, heightRatio);
  const clamped = Math.max(MIN_AUTO_ZOOM, Math.min(MAX_AUTO_ZOOM, raw));
  return Math.round(clamped * 100) / 100;
}

/** Resolves the effective numeric zoom factor (e.g. 0.81 or 1.1) for a preference mode and viewport size. */
export function resolveUiZoom(mode: UiZoomMode, viewportWidth: number, viewportHeight: number): number {
  if (mode === "auto") {
    return computeAutoZoom(viewportWidth, viewportHeight);
  }
  const parsed = Number(mode) / 100;
  if (!Number.isFinite(parsed)) return 1;
  const clamped = Math.max(MIN_MANUAL_ZOOM, Math.min(MAX_MANUAL_ZOOM, parsed));
  return Math.round(clamped * 100) / 100;
}

/** Suppresses tiny sub-1.5% oscillations from scrollbar appearance/disappearance. */
export function shouldUpdateZoom(currentZoom: number, nextZoom: number, epsilon = 0.015): boolean {
  if (!Number.isFinite(currentZoom) || !Number.isFinite(nextZoom)) return true;
  if (nextZoom === 1 && currentZoom !== 1) return true;
  return Math.abs(currentZoom - nextZoom) >= epsilon;
}

/** Steps up or down through the fixed zoom presets (for Ctrl+/Ctrl- shortcuts). */
export function stepZoomPreset(currentMode: UiZoomMode, currentEffectiveZoom: number, direction: 1 | -1): Exclude<UiZoomMode, "auto"> {
  if (currentMode !== "auto") {
    const idx = FIXED_ZOOM_PRESETS.indexOf(currentMode);
    if (idx !== -1) {
      const nextIdx = Math.max(0, Math.min(FIXED_ZOOM_PRESETS.length - 1, idx + direction));
      return FIXED_ZOOM_PRESETS[nextIdx];
    }
  }
  const currentPct = Math.round(currentEffectiveZoom * 100);
  if (direction > 0) {
    const higher = FIXED_ZOOM_PRESETS.find((p) => Number(p) > currentPct);
    return higher ?? FIXED_ZOOM_PRESETS[FIXED_ZOOM_PRESETS.length - 1];
  }
  for (let i = FIXED_ZOOM_PRESETS.length - 1; i >= 0; i--) {
    if (Number(FIXED_ZOOM_PRESETS[i]) < currentPct) {
      return FIXED_ZOOM_PRESETS[i];
    }
  }
  return FIXED_ZOOM_PRESETS[0];
}

/** Computes the effective logical workspace dimensions at a given physical/CSS viewport size and zoom factor. */
export function computeLogicalViewport(viewportWidth: number, viewportHeight: number, zoom: number): { width: number; height: number } {
  const safeZoom = Number.isFinite(zoom) && zoom > 0 ? zoom : 1;
  return {
    width: Math.round(viewportWidth / safeZoom),
    height: Math.round(viewportHeight / safeZoom),
  };
}
