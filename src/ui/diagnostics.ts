import { invoke } from "@tauri-apps/api/core";

/**
 * Local bug-report tools. The game writes a log and crash records to its own
 * data folder; nothing here sends anything over the network. The player copies
 * the report or opens the folder and decides what to share.
 */
export const diagnostics = {
  /** Version, system, the newest crash and the end of the log, ready to paste. */
  report: () => invoke<string>("diagnostics_report"),
  /** Where the log and crash records are kept. */
  folder: () => invoke<string>("diagnostics_folder"),
  /** Opens the log folder or the saves folder in the system file browser. */
  openFolder: (which: "logs" | "careers") => invoke<void>("diagnostics_open_folder", { which }),
  log: (level: "error" | "warn" | "info", message: string) => invoke<void>("diagnostics_log", { level, message }),
};

/** One line describing an error or a rejected promise, for the log. */
export function describeError(reason: unknown): string {
  if (reason instanceof Error) {
    const stack = reason.stack ? ` | ${reason.stack.split("\n").slice(1, 6).map((l) => l.trim()).join(" | ")}` : "";
    return `${reason.name}: ${reason.message}${stack}`;
  }
  if (typeof reason === "string") return reason;
  try {
    return JSON.stringify(reason) ?? String(reason);
  } catch {
    return String(reason);
  }
}

/** Sends a caught interface error to the log, never throwing itself. */
export function logUiError(context: string, reason: unknown) {
  try {
    diagnostics.log("error", `${context}: ${describeError(reason)}`).catch(() => {});
  } catch {
    // Outside the desktop app (tests, the browser preview) there is no log.
  }
}

let installed = false;

/** Logs uncaught errors and unhandled promise rejections from the interface. */
export function installUiErrorLog() {
  if (installed || typeof window === "undefined") return;
  installed = true;
  window.addEventListener("error", (e) => logUiError("uncaught error", e.error ?? e.message));
  window.addEventListener("unhandledrejection", (e) => logUiError("unhandled promise", e.reason));
}
