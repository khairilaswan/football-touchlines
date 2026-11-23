import { useEffect, useRef, useState } from "react";
import type { Tab } from "../screens/career/CareerScreen";
import { GO_KEYS, typing } from "./keys";

export interface CareerKeyActions {
  proceed: () => void;
  save: () => void;
  saves: () => void;
  back: () => void;
  forward: () => void;
  go: (tab: Tab) => void;
  help: () => void;
  options: () => void;
  /** Go to: find any screen by name (Ctrl+K). */
  find: () => void;
}

/**
 * Game-wide keys for the career screen. Off while `enabled` is false (a match
 * or another full-screen view is up). Keys that only make sense with no
 * dialog open (Space, Backspace, G) wait until dialogs are closed; Ctrl keys
 * work everywhere. Returns true while G waits for its letter.
 */
export function useCareerKeys(enabled: boolean, screens: Tab[], actions: CareerKeyActions): boolean {
  const ref = useRef({ actions, screens, enabled });
  ref.current = { actions, screens, enabled };
  const [pending, setPending] = useState(false);
  const pendingRef = useRef<number | null>(null);

  useEffect(() => {
    const stopPending = () => {
      if (pendingRef.current !== null) window.clearTimeout(pendingRef.current);
      pendingRef.current = null;
      setPending(false);
    };
    const onKey = (e: KeyboardEvent) => {
      const { actions: a, screens: s, enabled: on } = ref.current;
      if (!on || e.defaultPrevented) return;
      const ctrl = e.ctrlKey || e.metaKey;
      const k = e.key;
      if (ctrl && !e.altKey && k.toLowerCase() === "s") {
        e.preventDefault();
        if (e.shiftKey) a.saves();
        else a.save();
        return;
      }
      if (ctrl && k === ",") {
        e.preventDefault();
        a.options();
        return;
      }
      if (ctrl && !e.altKey && !e.shiftKey && k.toLowerCase() === "k") {
        e.preventDefault();
        a.find();
        return;
      }
      if (ctrl || typing(e)) return;
      const dialog = !!document.querySelector(".modal-backdrop, .drawer-backdrop");
      if (e.altKey && k === "ArrowLeft") {
        e.preventDefault();
        a.back();
        return;
      }
      if (e.altKey && k === "ArrowRight") {
        e.preventDefault();
        a.forward();
        return;
      }
      if (e.altKey) return;
      if (pendingRef.current !== null) {
        stopPending();
        const tab = GO_KEYS.find(([key]) => key === k.toLowerCase())?.[1];
        if (tab && s.includes(tab)) {
          e.preventDefault();
          a.go(tab);
        }
        return;
      }
      if (k === "?") {
        e.preventDefault();
        a.help();
        return;
      }
      if (dialog) return;
      if (k === " " || k === "Spacebar") {
        e.preventDefault();
        (document.activeElement as HTMLElement | null)?.blur?.();
        a.proceed();
      } else if (k === "Backspace") {
        e.preventDefault();
        a.back();
      } else if (k === "g" || k === "G") {
        e.preventDefault();
        setPending(true);
        pendingRef.current = window.setTimeout(stopPending, 1500);
      }
    };
    // Mouse back and forward buttons.
    const onMouse = (e: MouseEvent) => {
      if (!ref.current.enabled) return;
      if (e.button === 3) {
        e.preventDefault();
        ref.current.actions.back();
      } else if (e.button === 4) {
        e.preventDefault();
        ref.current.actions.forward();
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mouseup", onMouse);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mouseup", onMouse);
      stopPending();
    };
  }, []);
  return pending;
}
