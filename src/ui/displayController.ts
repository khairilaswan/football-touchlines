import { useEffect, useState } from "react";
import { inDesktop } from "../api";
import {
  type DisplayMode,
  type UiZoomMode,
  computeLogicalViewport,
  resolveUiZoom,
  shouldUpdateZoom,
  stepZoomPreset,
} from "./displayScale";

export interface DisplayZoomState {
  mode: UiZoomMode;
  effectiveZoom: number;
  viewportWidth: number;
  viewportHeight: number;
  logicalWidth: number;
  logicalHeight: number;
  engine: "tauri" | "css";
}

let currentZoomMode: UiZoomMode = "auto";
let currentDisplayMode: DisplayMode = "maximized";
let appliedZoom = 1;
let activeEngine: "tauri" | "css" = "css";
let lastState: DisplayZoomState = {
  mode: "auto",
  effectiveZoom: 1,
  viewportWidth: typeof window !== "undefined" ? window.innerWidth : 1580,
  viewportHeight: typeof window !== "undefined" ? window.innerHeight : 880,
  logicalWidth: typeof window !== "undefined" ? window.innerWidth : 1580,
  logicalHeight: typeof window !== "undefined" ? window.innerHeight : 880,
  engine: "css",
};

const stateListeners = new Set<(s: DisplayZoomState) => void>();
let initialized = false;
let resizeTimer: number | undefined;
let applyingDisplayMode = false;
let onExternalPrefsChange: ((patch: { uiZoom?: UiZoomMode; displayMode?: DisplayMode }) => void) | null = null;

function emitState(next: DisplayZoomState) {
  lastState = next;
  stateListeners.forEach((fn) => fn(next));
}

/** Returns the active CSS zoom factor (1 when using Tauri native webview zoom, or the active CSS zoom in browser mode). */
export function getActiveCssZoom(): number {
  return activeEngine === "css" ? appliedZoom : 1;
}

export function getDisplayZoomState(): DisplayZoomState {
  return lastState;
}

export function useDisplayZoomState(): DisplayZoomState {
  const [state, setState] = useState<DisplayZoomState>(getDisplayZoomState);
  useEffect(() => {
    stateListeners.add(setState);
    setState(getDisplayZoomState());
    return () => {
      stateListeners.delete(setState);
    };
  }, []);
  return state;
}

/** Measures the unzoomed logical viewport dimensions (immune to Tauri webview zoom feedback loops). */
async function measureUnzoomedViewport(): Promise<{ width: number; height: number }> {
  if (typeof window === "undefined") {
    return { width: 1580, height: 880 };
  }
  if (inDesktop) {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();
      const [size, dpr] = await Promise.all([win.innerSize(), win.scaleFactor()]);
      if (size.width > 0 && size.height > 0 && dpr > 0) {
        return {
          width: Math.round(size.width / dpr),
          height: Math.round(size.height / dpr),
        };
      }
    } catch {
      // Fallback to unzoomed estimate below.
    }
    const factor = activeEngine === "tauri" ? appliedZoom : 1;
    return {
      width: Math.round(window.innerWidth * factor),
      height: Math.round(window.innerHeight * factor),
    };
  }
  return {
    width: window.innerWidth,
    height: window.innerHeight,
  };
}

function applyCssZoom(zoom: number) {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.style.setProperty("--ui-zoom", String(zoom));
  root.style.setProperty("--app-vh", zoom === 1 ? "100vh" : `calc(100vh / ${zoom})`);
  root.style.zoom = zoom === 1 ? "" : String(zoom);
  root.dataset.uiZoom = String(Math.round(zoom * 100));
  root.dataset.uiZoomEngine = "css";
  activeEngine = "css";
}

function clearCssZoom() {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.style.setProperty("--ui-zoom", "1");
  root.style.setProperty("--app-vh", "100vh");
  root.style.zoom = "";
  root.dataset.uiZoomEngine = "tauri";
}

export async function syncUiZoom(force = false): Promise<void> {
  if (typeof window === "undefined") return;
  const { width, height } = await measureUnzoomedViewport();
  const nextZoom = resolveUiZoom(currentZoomMode, width, height);
  const logical = computeLogicalViewport(width, height, nextZoom);

  if (!force && !shouldUpdateZoom(appliedZoom, nextZoom)) {
    emitState({
      mode: currentZoomMode,
      effectiveZoom: appliedZoom,
      viewportWidth: width,
      viewportHeight: height,
      logicalWidth: computeLogicalViewport(width, height, appliedZoom).width,
      logicalHeight: computeLogicalViewport(width, height, appliedZoom).height,
      engine: activeEngine,
    });
    return;
  }

  if (inDesktop) {
    try {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      clearCssZoom();
      await getCurrentWebview().setZoom(nextZoom);
      appliedZoom = nextZoom;
      activeEngine = "tauri";
      document.documentElement.dataset.uiZoom = String(Math.round(nextZoom * 100));
      document.documentElement.dataset.uiZoomEngine = "tauri";
    } catch {
      applyCssZoom(nextZoom);
      appliedZoom = nextZoom;
    }
  } else {
    applyCssZoom(nextZoom);
    appliedZoom = nextZoom;
  }

  emitState({
    mode: currentZoomMode,
    effectiveZoom: appliedZoom,
    viewportWidth: width,
    viewportHeight: height,
    logicalWidth: logical.width,
    logicalHeight: logical.height,
    engine: activeEngine,
  });
}

export async function applyDisplayMode(mode: DisplayMode): Promise<void> {
  currentDisplayMode = mode;
  if (typeof document !== "undefined") {
    document.documentElement.dataset.displayMode = mode;
  }
  if (typeof window === "undefined") return;

  if (inDesktop) {
    if (applyingDisplayMode) return;
    applyingDisplayMode = true;
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();
      if (mode === "fullscreen") {
        await win.setFullscreen(true);
      } else if (mode === "maximized") {
        const fs = await win.isFullscreen();
        if (fs) await win.setFullscreen(false);
        const max = await win.isMaximized();
        if (!max) await win.maximize();
      } else {
        const fs = await win.isFullscreen();
        if (fs) await win.setFullscreen(false);
        const max = await win.isMaximized();
        if (max) await win.unmaximize();
      }
    } catch {
      // Ignore if window state transition is unavailable in this environment.
    } finally {
      applyingDisplayMode = false;
      window.setTimeout(() => void syncUiZoom(true), 80);
    }
    return;
  }

  // Browser environment: support Fullscreen API on user-initiated changes.
  try {
    if (mode === "fullscreen") {
      if (!document.fullscreenElement && document.documentElement.requestFullscreen) {
        await document.documentElement.requestFullscreen();
      }
    } else if (document.fullscreenElement && document.exitFullscreen) {
      await document.exitFullscreen();
    }
  } catch {
    // Browsers block requestFullscreen outside direct user gestures; fail silently on boot.
  }
}

export async function toggleFullscreenShortcut(): Promise<void> {
  const next: DisplayMode = currentDisplayMode === "fullscreen" ? "maximized" : "fullscreen";
  await applyDisplayMode(next);
  onExternalPrefsChange?.({ displayMode: next });
}

export function setDisplayPrefs(
  zoomMode: UiZoomMode,
  displayMode: DisplayMode,
  options?: { applyWindowMode?: boolean },
) {
  const zoomChanged = zoomMode !== currentZoomMode;
  const displayChanged = displayMode !== currentDisplayMode;
  currentZoomMode = zoomMode;
  currentDisplayMode = displayMode;
  if (typeof document !== "undefined") {
    document.documentElement.dataset.uiZoomMode = zoomMode;
    document.documentElement.dataset.displayMode = displayMode;
  }
  if (options?.applyWindowMode && displayChanged) {
    void applyDisplayMode(displayMode);
  }
  void syncUiZoom(zoomChanged);
}

export function initDisplayController(
  initialZoomMode: UiZoomMode,
  initialDisplayMode: DisplayMode,
  onPatchPrefs?: (patch: { uiZoom?: UiZoomMode; displayMode?: DisplayMode }) => void,
) {
  currentZoomMode = initialZoomMode;
  currentDisplayMode = initialDisplayMode;
  onExternalPrefsChange = onPatchPrefs ?? null;

  if (typeof document !== "undefined") {
    document.documentElement.dataset.uiZoomMode = initialZoomMode;
    document.documentElement.dataset.displayMode = initialDisplayMode;
  }

  if (initialized || typeof window === "undefined") {
    void syncUiZoom(true);
    return;
  }
  initialized = true;

  // Apply initial zoom synchronously in browser mode so first paint is never oversized.
  if (!inDesktop) {
    const initialZoom = resolveUiZoom(initialZoomMode, window.innerWidth, window.innerHeight);
    applyCssZoom(initialZoom);
    appliedZoom = initialZoom;
    const logical = computeLogicalViewport(window.innerWidth, window.innerHeight, initialZoom);
    emitState({
      mode: initialZoomMode,
      effectiveZoom: initialZoom,
      viewportWidth: window.innerWidth,
      viewportHeight: window.innerHeight,
      logicalWidth: logical.width,
      logicalHeight: logical.height,
      engine: "css",
    });
  } else {
    // In desktop mode, apply saved display mode (maximized/fullscreen/windowed) and webview zoom.
    void applyDisplayMode(initialDisplayMode);
    void syncUiZoom(true);
  }

  const scheduleSync = () => {
    window.clearTimeout(resizeTimer);
    resizeTimer = window.setTimeout(() => {
      void syncUiZoom(false);
    }, 60);
  };

  window.addEventListener("resize", scheduleSync);

  // Sync displayMode if the user presses Esc out of browser fullscreen.
  document.addEventListener("fullscreenchange", () => {
    if (inDesktop) return;
    const isFs = Boolean(document.fullscreenElement);
    if (!isFs && currentDisplayMode === "fullscreen") {
      currentDisplayMode = "maximized";
      document.documentElement.dataset.displayMode = "maximized";
      onExternalPrefsChange?.({ displayMode: "maximized" });
    }
    scheduleSync();
  });

  // Global display shortcuts: F11 for Fullscreen, Ctrl/Cmd +/-/0 for Interface Zoom.
  window.addEventListener("keydown", (e) => {
    if (e.key === "F11") {
      e.preventDefault();
      void toggleFullscreenShortcut();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && !e.altKey) {
      if (e.key === "=" || e.key === "+") {
        e.preventDefault();
        const next = stepZoomPreset(currentZoomMode, appliedZoom, 1);
        currentZoomMode = next;
        void syncUiZoom(true);
        onExternalPrefsChange?.({ uiZoom: next });
      } else if (e.key === "-") {
        e.preventDefault();
        const next = stepZoomPreset(currentZoomMode, appliedZoom, -1);
        currentZoomMode = next;
        void syncUiZoom(true);
        onExternalPrefsChange?.({ uiZoom: next });
      } else if (e.key === "0") {
        e.preventDefault();
        currentZoomMode = "auto";
        void syncUiZoom(true);
        onExternalPrefsChange?.({ uiZoom: "auto" });
      }
    }
  });
}
