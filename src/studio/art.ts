import { createElement, useEffect, useState } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { listen } from "@tauri-apps/api/event";
import Crest from "../components/Crest";
import Kit from "../components/Kit";
import Face, { type FaceLook } from "../components/Face";
import { studioApi } from "./api";
import { targetKey, type StudioClub, type StudioLook, type Target } from "./types";

// ------------------------------------------------ chosen art, cached

export interface Art {
  url: string;
  focus: [number, number];
}

const cache = new Map<string, Promise<Art | null>>();
const subscribers = new Set<(changedKey?: string) => void>();
let listening = false;

function evict(changedKey?: string) {
  if (!changedKey) {
    cache.clear();
  } else {
    const prefix = `${changedKey}/`;
    for (const k of cache.keys()) {
      if (k.startsWith(prefix)) cache.delete(k);
    }
  }
  subscribers.forEach((f) => f(changedKey));
}

function startListening() {
  if (listening) return;
  listening = true;
  listen<Target | null | undefined>("studio-changed", (e) => {
    const p = e.payload;
    const changed = p && typeof p === "object" && "kind" in p ? targetKey(p) : undefined;
    evict(changed);
  }).catch(() => {
    listening = false;
  });
}

/** Forgets cached art (for one target, or everything when omitted). */
export function refreshArt(target?: Target) {
  evict(target ? targetKey(target) : undefined);
}

function fetchArt(target: Target, slot: string, full: boolean): Promise<Art | null> {
  const key = `${targetKey(target)}/${slot}/${full ? "full" : "thumb"}`;
  let p = cache.get(key);
  if (!p) {
    p = studioApi.art(target, slot, full).catch(() => null);
    cache.set(key, p);
  }
  return p;
}

/**
 * The studio picture in a slot (a person's "face" or "banner", a club's
 * "crest", "kit_home", "stadium"...), or null to fall back to drawn art.
 */
export function useStudioArt(target: Target | null, slot: string, full = false): Art | null {
  const [url, setUrl] = useState<Art | null>(null);
  const [tick, setTick] = useState(0);
  const key = target ? targetKey(target) : "";
  useEffect(() => {
    startListening();
    const f = (changedKey?: string) => {
      if (!changedKey || changedKey === key) setTick((t) => t + 1);
    };
    subscribers.add(f);
    return () => {
      subscribers.delete(f);
    };
  }, [key]);
  useEffect(() => {
    if (!target) {
      setUrl(null);
      return;
    }
    let live = true;
    setUrl(null);
    fetchArt(target, slot, full).then((u) => live && setUrl(u));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, slot, tick, full]);
  return url;
}

// ------------------------------------------- drawn art to a PNG for edits

/** Draws an SVG string onto a canvas and returns a PNG data URL. */
export function svgToPng(svg: string, width: number, height: number, background = "#ffffff"): Promise<string> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    const src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    img.onload = () => {
      const c = document.createElement("canvas");
      c.width = width;
      c.height = height;
      const g = c.getContext("2d");
      if (!g) return reject(new Error("No canvas"));
      g.fillStyle = background;
      g.fillRect(0, 0, width, height);
      // Keep the drawing's shape, centred with a margin.
      const s = Math.min((width * 0.86) / img.width, (height * 0.86) / img.height);
      const w = img.width * s;
      const h = img.height * s;
      g.drawImage(img, (width - w) / 2, (height - h) / 2, w, h);
      resolve(c.toDataURL("image/png"));
    };
    img.onerror = () => reject(new Error("Could not draw the picture"));
    img.src = src;
  });
}

function markup(el: ReturnType<typeof createElement>) {
  const s = renderToStaticMarkup(el);
  return s.includes("xmlns=") ? s : s.replace("<svg", '<svg xmlns="http://www.w3.org/2000/svg"');
}

export function kitPng(club: StudioClub, which: "home" | "away") {
  const k = club[which];
  return svgToPng(markup(createElement(Kit, { primary: k.primary, secondary: k.secondary, pattern: k.pattern, details: k.details, size: 400 })), 768, 768);
}

type DrawnCrest = Pick<StudioClub, "crest" | "code"> & { home: Pick<StudioClub["home"], "primary" | "secondary"> };
const drawnCrest = ({ crest, code, home }: DrawnCrest) =>
  markup(createElement(Crest, { seed: crest, primary: home.primary, secondary: home.secondary, code, size: 400 }));

/** The drawn crest of the flat screens as the address of an SVG picture. */
export const crestSvg = (club: DrawnCrest) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(drawnCrest(club))}`;

export function crestPng(club: StudioClub) {
  return svgToPng(drawnCrest(club), 768, 768);
}

export function facePng(look: StudioLook, shirt: string, collar: string) {
  return svgToPng(markup(createElement(Face, { look: look as FaceLook, shirt, collar, size: 400 })), 832, 1024, "#e9ece8");
}
