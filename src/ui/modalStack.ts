/**
 * Dynamic z-index stacking for modals and dialogs (Modal.tsx, ChatDialog.tsx).
 * Guarantees that any confirmation dialog, negotiation window, or player/NPC
 * profile opened from inside another modal always renders on top, while
 * keeping floating overlays (hover cards 2000, tooltips 2100, context menus 2200)
 * in a dedicated tier above all modals.
 */
let currentZ = 1000;

const BACKDROP_SELECTOR = ".modal-backdrop, .studio-backdrop:not(.studio-hidden)";

export function nextModalZ(): number {
  if (typeof document !== "undefined" && document.querySelectorAll(BACKDROP_SELECTOR).length === 0) {
    currentZ = 1000;
  }
  currentZ += 1;
  return currentZ;
}

/** True when `el` is the visually topmost modal/studio backdrop on screen. */
export function isTopBackdrop(el: HTMLElement | null): boolean {
  if (!el || typeof document === "undefined") return false;
  const dialogs = Array.from(document.querySelectorAll<HTMLElement>(BACKDROP_SELECTOR));
  if (dialogs.length === 0) return false;
  let top: HTMLElement = dialogs[0];
  let topZ = Number.parseInt(getComputedStyle(top).zIndex || "0", 10) || 0;
  for (let i = 1; i < dialogs.length; i++) {
    const d = dialogs[i];
    const z = Number.parseInt(getComputedStyle(d).zIndex || "0", 10) || 0;
    if (z >= topZ) {
      top = d;
      topZ = z;
    }
  }
  return top === el;
}
