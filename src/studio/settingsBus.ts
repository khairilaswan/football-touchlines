import { useCallback } from "react";

/** Asks whoever shows the studio settings (the career screen) to open them. */
export function openStudioSettings() {
  window.dispatchEvent(new CustomEvent("fsw-studio-settings"));
}

export function useStudioSettings() {
  return useCallback(openStudioSettings, []);
}

/** Opens the studio hub for a target from anywhere (the assistant, menus). */
export function openStudio(detail?: unknown) {
  window.dispatchEvent(new CustomEvent("fsw-studio-open", { detail }));
}

/** Opens the studio browser (search, filters and drawing in bulk). */
export function openBrowser() {
  window.dispatchEvent(new CustomEvent("fsw-studio-browse"));
}
