/**
 * Smart table-header sorting engine used globally across Football Simworld.
 *
 * Parses domain values cleanly (numbers, currency £52.0M / £40k, percentages,
 * signed deltas +12 / -3, ISO & short calendar dates, football positions,
 * star ratings, and natural text) and attaches click-to-sort behavior to any
 * standard data <table> whose headers don't already manage their own React sort.
 */

export type SortDirection = "asc" | "desc";

export interface ParsedSortKey {
  kind: "empty" | "number" | "text";
  num: number;
  text: string;
}

const POSITION_RANK: Record<string, number> = {
  GK: 1,
  LB: 2,
  LWB: 3,
  LCB: 4,
  CB: 5,
  RCB: 6,
  RB: 7,
  RWB: 8,
  DM: 9,
  CDM: 9,
  LDM: 9,
  RDM: 9,
  LM: 10,
  LCM: 11,
  CM: 12,
  RCM: 13,
  RM: 14,
  AM: 15,
  CAM: 15,
  LAM: 15,
  RAM: 15,
  LW: 16,
  RW: 17,
  LF: 18,
  CF: 19,
  RF: 20,
  ST: 21,
  LS: 21,
  RS: 21,
};

const MONTH_INDEX: Record<string, number> = {
  jan: 1,
  feb: 2,
  mar: 3,
  apr: 4,
  may: 5,
  jun: 6,
  jul: 7,
  aug: 8,
  sep: 9,
  oct: 10,
  nov: 11,
  dec: 12,
};

/** Parse a table cell's visible text (or explicit data-sort value) into a comparable key. */
export function parseSortValue(raw: string): ParsedSortKey {
  const trimmed = raw.replace(/\s+/g, " ").trim();
  if (!trimmed || trimmed === "—" || trimmed === "-" || trimmed === "–" || trimmed === "N/A") {
    return { kind: "empty", num: 0, text: "" };
  }

  // 1. Star ratings (e.g. "★★★★☆" or "★★★½")
  if (/^[★☆½\s]+$/.test(trimmed) && trimmed.includes("★")) {
    const full = (trimmed.match(/★/g) ?? []).length;
    const half = trimmed.includes("½") ? 0.5 : 0;
    return { kind: "number", num: full + half, text: trimmed };
  }

  // 2. ISO date YYYY-MM-DD (optionally with trailing time)
  const iso = trimmed.match(/^(\d{4})-(\d{2})-(\d{2})/);
  if (iso) {
    const stamp = Date.UTC(Number(iso[1]), Number(iso[2]) - 1, Number(iso[3]));
    return { kind: "number", num: stamp, text: trimmed };
  }

  // 3. Short calendar date like "Thu 2 Jul 2026" or "17 Aug 2026" or "2 Jul"
  const cal = trimmed.match(/^(?:[A-Za-z]{3}\s+)?(\d{1,2})\s+([A-Za-z]{3})(?:\s+(\d{4}))?/);
  if (cal) {
    const m = MONTH_INDEX[cal[2].toLowerCase()];
    if (m) {
      const yr = cal[3] ? Number(cal[3]) : 2026;
      const stamp = Date.UTC(yr, m - 1, Number(cal[1]));
      return { kind: "number", num: stamp, text: trimmed };
    }
  }

  // 4. Football position codes (exact single token like "GK", "CB", "ST")
  const upper = trimmed.toUpperCase();
  if (upper in POSITION_RANK) {
    return { kind: "number", num: POSITION_RANK[upper], text: upper };
  }

  // 5. Currency / scaled numbers: "£52.0M", "-£40k/wk", "€1.4B", "$850K", "12,500"
  const money = trimmed.match(/^([+-])?\s*[£€$]?\s*([+-])?(\d+(?:,\d{3})*(?:\.\d+)?)\s*([kKmMbB])?(?:\s*(?:\/wk|\/yr|p\/w|%|yrs?|yr|m|min|pts?|g|a))?(?:\s*[→↑↓])?$/i);
  if (money) {
    const sign = money[1] === "-" || money[2] === "-" ? -1 : 1;
    const base = Number(money[3].replace(/,/g, ""));
    if (!Number.isNaN(base)) {
      const suffix = (money[4] ?? "").toLowerCase();
      const mult = suffix === "b" ? 1e9 : suffix === "m" ? 1e6 : suffix === "k" ? 1e3 : 1;
      return { kind: "number", num: sign * base * mult, text: trimmed };
    }
  }

  // 6. Leading rank/ordinal like "1st", "2nd", "3rd", "#6", "14th"
  const ord = trimmed.match(/^#?(\d+)(?:st|nd|rd|th)?$/i);
  if (ord) {
    return { kind: "number", num: Number(ord[1]), text: trimmed };
  }

  // 7. Leading signed integer with trend arrow like "+3 →" or "-12 ↓"
  const signedLead = trimmed.match(/^([+-]?\d+(?:\.\d+)?)\s*[→↑↓+-]*$/);
  if (signedLead) {
    return { kind: "number", num: Number(signedLead[1]), text: trimmed };
  }

  // 8. Goals-for / goals-against pair like "14-8" -> sort by goal difference, then goals scored
  const gfga = trimmed.match(/^(\d+)\s*[-:]\s*(\d+)$/);
  if (gfga) {
    const gf = Number(gfga[1]);
    const ga = Number(gfga[2]);
    return { kind: "number", num: (gf - ga) * 1000 + gf, text: trimmed };
  }

  return { kind: "text", num: 0, text: trimmed.toLowerCase() };
}

/** Compare two parsed sort keys, always pushing empty/dash values to the bottom. */
export function compareSortKeys(a: ParsedSortKey, b: ParsedSortKey, dir: SortDirection): number {
  if (a.kind === "empty" && b.kind === "empty") return 0;
  if (a.kind === "empty") return 1;
  if (b.kind === "empty") return -1;

  const mult = dir === "asc" ? 1 : -1;
  if (a.kind === "number" && b.kind === "number") {
    if (a.num !== b.num) return (a.num - b.num) * mult;
    return a.text.localeCompare(b.text, undefined, { numeric: true }) * mult;
  }
  return a.text.localeCompare(b.text, undefined, { numeric: true, sensitivity: "base" }) * mult;
}

/** Default initial direction for a column: numbers sort descending first, text sorts ascending. */
export function inferInitialDirection(samples: ParsedSortKey[]): SortDirection {
  let nums = 0;
  let texts = 0;
  for (const s of samples) {
    if (s.kind === "number") nums += 1;
    else if (s.kind === "text") texts += 1;
  }
  return nums > texts ? "desc" : "asc";
}

const SKIP_TABLE_CLASSES = [
  "plan-grid",
  "hourly-grid",
  "season-hourly-grid",
  "calendar-grid",
  "no-sort",
];

function shouldSkipTable(table: HTMLTableElement): boolean {
  if (table.dataset.noSort === "true" || table.dataset.sortMode === "custom") return true;
  for (const cls of SKIP_TABLE_CLASSES) {
    if (table.classList.contains(cls)) return true;
  }
  const thead = table.tHead;
  if (!thead || thead.rows.length !== 1) return true;
  const tbody = table.tBodies[0];
  if (!tbody || tbody.rows.length < 2) return true;
  // Skip tables with multi-row-span complex bodies
  for (const row of Array.from(tbody.rows)) {
    if (row.cells.length !== thead.rows[0].cells.length) return true;
  }
  return false;
}

function hasCustomClickHandler(el: HTMLElement): boolean {
  // React 18 attaches __reactProps$<id> with onClick when a component wires its own handler.
  const keys = Object.keys(el);
  for (const k of keys) {
    if (k.startsWith("__reactProps$")) {
      const props = (el as unknown as Record<string, Record<string, unknown>>)[k];
      if (props && typeof props.onClick === "function") return true;
    }
  }
  return Boolean(el.querySelector("button, a, input, select"));
}

function getHeaderCell(target: EventTarget | null): HTMLTableCellElement | null {
  if (!(target instanceof HTMLElement)) return null;
  const th = target.closest("th");
  if (!th) return null;
  const tr = th.parentElement;
  if (!tr || tr.parentElement?.tagName !== "THEAD") return null;
  return th as HTMLTableCellElement;
}

function extractCellSortText(cell: HTMLTableCellElement): string {
  if (cell.dataset.sortValue !== undefined) return cell.dataset.sortValue;
  return cell.textContent ?? "";
}

function decorateTableHeaders(root: ParentNode) {
  const tables = root.querySelectorAll("table");
  for (const table of Array.from(tables)) {
    if (shouldSkipTable(table)) continue;
    const headerRow = table.tHead?.rows[0];
    if (!headerRow) continue;
    for (const cell of Array.from(headerRow.cells)) {
      const th = cell as HTMLTableCellElement;
      if (th.dataset.noSort === "true") continue;
      if (!th.textContent?.trim()) continue;
      if (hasCustomClickHandler(th)) continue;
      th.classList.add("fsw-auto-sort-th");
      if (!th.hasAttribute("aria-sort")) {
        th.setAttribute("aria-sort", "none");
      }
      if (!th.title) {
        th.title = "Click to sort";
      }
    }
  }
}

/**
 * Installs delegated click-to-sort behavior across all eligible HTML tables in the document.
 * Safe to mount once in App.tsx; returns a cleanup function.
 */
export function installGlobalTableSort(): () => void {
  if (typeof document === "undefined") return () => {};

  const handleClick = (event: MouseEvent) => {
    const th = getHeaderCell(event.target);
    if (!th) return;
    if (th.dataset.noSort === "true") return;
    if (!th.textContent?.trim()) return;
    if (hasCustomClickHandler(th)) return;

    const table = th.closest("table");
    if (!table || shouldSkipTable(table)) return;

    const headerRow = table.tHead?.rows[0];
    const tbody = table.tBodies[0];
    if (!headerRow || !tbody) return;

    const colIndex = Array.from(headerRow.cells).indexOf(th);
    if (colIndex < 0) return;

    const rows = Array.from(tbody.rows);
    const parsed = rows.map((row, idx) => ({
      row,
      idx,
      key: parseSortValue(extractCellSortText(row.cells[colIndex])),
    }));

    const prevCol = table.dataset.fswSortCol;
    const prevDir = table.dataset.fswSortDir as SortDirection | undefined;
    const nextDir: SortDirection =
      prevCol === String(colIndex) && prevDir
        ? prevDir === "asc"
          ? "desc"
          : "asc"
        : inferInitialDirection(parsed.map((p) => p.key));

    parsed.sort((a, b) => {
      const cmp = compareSortKeys(a.key, b.key, nextDir);
      return cmp !== 0 ? cmp : a.idx - b.idx;
    });

    const frag = document.createDocumentFragment();
    for (const item of parsed) {
      frag.appendChild(item.row);
    }
    tbody.appendChild(frag);

    table.dataset.fswSortCol = String(colIndex);
    table.dataset.fswSortDir = nextDir;

    for (const cell of Array.from(headerRow.cells)) {
      const h = cell as HTMLTableCellElement;
      h.classList.remove("is-sort-asc", "is-sort-desc");
      if (h.classList.contains("fsw-auto-sort-th")) {
        h.setAttribute("aria-sort", "none");
      }
    }
    th.classList.add("fsw-auto-sort-th", nextDir === "asc" ? "is-sort-asc" : "is-sort-desc");
    th.setAttribute("aria-sort", nextDir === "asc" ? "ascending" : "descending");
  };

  document.addEventListener("click", handleClick);
  decorateTableHeaders(document);

  let rafId = 0;
  const observer = new MutationObserver(() => {
    if (rafId) return;
    rafId = window.requestAnimationFrame(() => {
      rafId = 0;
      decorateTableHeaders(document);
    });
  });
  observer.observe(document.body, { childList: true, subtree: true });

  return () => {
    document.removeEventListener("click", handleClick);
    observer.disconnect();
    if (rafId) window.cancelAnimationFrame(rafId);
  };
}
