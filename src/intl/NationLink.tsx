import type { MouseEvent, ReactNode } from "react";
import Flag from "./Flag";
import "./intl.css";

/** Arguments waiting for a page that is about to open (see `openPage`). */
const waiting: Record<string, Record<string, unknown>> = {};

/** Takes the arguments left for a page by `openPage`, once. */
export function takePageArgs(key: string): Record<string, unknown> | null {
  const a = waiting[key];
  delete waiting[key];
  return a ?? null;
}

/**
 * Opens one of the core's pages with what it should show ("nation": "FRA").
 * The page picks the arguments up when it opens, or at once when it is
 * already open.
 */
export function openPage(key: string, args: Record<string, unknown>) {
  waiting[key] = args;
  window.dispatchEvent(new CustomEvent("fsw-go", { detail: `page:${key}` }));
  window.dispatchEvent(new CustomEvent("fsw-page-args", { detail: { key } }));
}

/** A national team's flag and name; a click opens its page. */
export function NationLink({ code, name, flag = true, className }: { code: string; name: ReactNode; flag?: boolean; className?: string }) {
  const open = (e: MouseEvent) => {
    e.stopPropagation();
    openPage("international", { nation: code });
  };
  return (
    <button
      type="button"
      className={`link inline nation-link ${className ?? ""}`}
      data-ctx-nation={code}
      data-ctx-label={typeof name === "string" ? name : code}
      onClick={open}
      data-tip="National team: squad, head coach, results and ranking"
    >
      {flag && <Flag code={code} size={12} />}
      <span>{name}</span>
    </button>
  );
}
