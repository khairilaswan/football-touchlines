import type { Id, Who } from "../types";
import { COMMON_WORDS } from "./commonWords";

export type NameKind = Exclude<Who["kind"], "user"> | "club" | "nation";

export interface NameRef {
  name: string;
  kind: NameKind;
  id: Id;
  detail: string;
  aliases: string[];
  code: string | null;
  local: boolean;
}

export const nameKey = (kind: string, id: Id) => `${kind}:${id}`;

export interface Candidate {
  info: NameRef;
  canonical: boolean;
  code?: string;
}

export interface NameNode {
  next: Map<string, NameNode>;
  candidates: Candidate[];
}

export interface NameIndexData {
  root: NameNode;
  targets: Map<string, NameRef>;
}

export interface WordToken {
  key: string;
  start: number;
  end: number;
}

export type Match = { start: number; end: number; info: NameRef };

export function createEmptyIndex(): NameIndexData {
  return { root: node(), targets: new Map() };
}

function node(): NameNode {
  return { next: new Map(), candidates: [] };
}

function isAscii(text: string): boolean {
  for (let i = 0; i < text.length; i++) {
    if (text.charCodeAt(i) >= 128) return false;
  }
  return true;
}

function isAsciiAlnum(c: number): boolean {
  return (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122);
}

/**
 * Unicode-accurate tokenizer with a fast ASCII path (~4-5x faster on the
 * ~95% of entity names that contain no diacritics).
 */
export function words(text: string): WordToken[] {
  if (isAscii(text)) {
    const out: WordToken[] = [];
    const len = text.length;
    let i = 0;
    while (i < len) {
      while (i < len && !isAsciiAlnum(text.charCodeAt(i))) i++;
      if (i >= len) break;
      const start = i;
      while (i < len) {
        const c = text.charCodeAt(i);
        if (isAsciiAlnum(c)) {
          i++;
        } else if ((c === 39 || c === 45) && i + 1 < len && isAsciiAlnum(text.charCodeAt(i + 1))) {
          i++;
        } else {
          break;
        }
      }
      out.push({ key: text.slice(start, i).toLowerCase(), start, end: i });
    }
    return out;
  }
  return wordsUnicode(text);
}

/** Reference Unicode tokenizer (used directly for non-ASCII strings and in tests). */
export function wordsUnicode(text: string): WordToken[] {
  return Array.from(text.matchAll(/[\p{L}\p{M}\p{N}]+(?:['’‐‑-][\p{L}\p{M}\p{N}]+)*/gu), (m) => {
    const word = m[0];
    const key = word.normalize("NFD").replace(/\p{M}/gu, "").replace(/’/g, "'").replace(/\p{Pd}/gu, "-").toLowerCase();
    return { key, start: m.index, end: m.index + word.length };
  });
}

function addLabel(root: NameNode, label: string, candidate: Candidate): void {
  const tokens = words(label);
  if (!tokens.length || (!candidate.canonical && !candidate.code && label.trim().length < 2)) return;
  let at = root;
  for (let i = 0; i < tokens.length; i++) {
    const key = tokens[i].key;
    let next = at.next.get(key);
    if (!next) {
      next = node();
      at.next.set(key, next);
    }
    at = next;
  }
  at.candidates.push(candidate);
}

export function addNameRef(index: NameIndexData, info: NameRef): void {
  index.targets.set(nameKey(info.kind, info.id), info);
  addLabel(index.root, info.name, { info, canonical: true });
  const aliases = info.aliases;
  if (aliases && aliases.length) {
    for (let i = 0; i < aliases.length; i++) {
      const alias = aliases[i];
      if (alias) addLabel(index.root, alias, { info, canonical: false });
    }
  }
  if (info.code) {
    addLabel(index.root, info.code, { info, canonical: false, code: info.code.toUpperCase() });
  }
}

export function makeIndex(names: NameRef[]): NameIndexData {
  const index = createEmptyIndex();
  for (let i = 0; i < names.length; i++) {
    addNameRef(index, names[i]);
  }
  return index;
}

/**
 * Reorders a directory so local club members, clubs and nations are indexed
 * in the very first slice (making common mentions work immediately while
 * remaining world entities finish indexing in background idle slices).
 */
export function prioritizeNames(names: NameRef[]): NameRef[] {
  const high: NameRef[] = [];
  const rest: NameRef[] = [];
  for (let i = 0; i < names.length; i++) {
    const n = names[i];
    if (n.local || n.kind === "club" || n.kind === "nation") {
      high.push(n);
    } else {
      rest.push(n);
    }
  }
  return high.length && rest.length ? high.concat(rest) : names;
}

/**
 * Processes entries from `names[cursor..]` into `index` until either the list
 * ends or `budgetMs` milliseconds have elapsed. Checks the clock every 64
 * entries to avoid timer overhead.
 */
export function indexSlice(
  index: NameIndexData,
  names: NameRef[],
  cursor: number,
  budgetMs: number,
  now: () => number = () => (typeof performance !== "undefined" ? performance.now() : Date.now()),
): { cursor: number; elapsedMs: number } {
  const start = now();
  let i = cursor;
  const len = names.length;
  while (i < len) {
    addNameRef(index, names[i]);
    i++;
    if ((i & 63) === 0 && now() - start >= budgetMs) {
      break;
    }
  }
  return { cursor: i, elapsedMs: now() - start };
}

/**
 * Fast FNV-1a signature over the entity list so redundant career refreshes
 * with unchanged entity rosters skip rebuilding the trie completely.
 */
export function namesSignature(names: NameRef[]): string {
  let h1 = 0x811c9dc5;
  let h2 = 0x9e3779b9;
  const mix = (v: number) => {
    h1 ^= v;
    h1 = Math.imul(h1, 0x01000193);
    h2 ^= v + 0x9e3779b9;
    h2 = Math.imul(h2, 0x85ebca6b);
  };
  const mixStr = (s: string) => {
    mix(s.length);
    for (let i = 0; i < s.length; i++) mix(s.charCodeAt(i));
  };
  mix(names.length);
  for (let i = 0; i < names.length; i++) {
    const n = names[i];
    mix(n.id);
    mix(n.local ? 1 : 0);
    mixStr(n.kind);
    mixStr(n.name);
    if (n.code) mixStr(n.code);
    if (n.aliases?.length) mix(n.aliases.length);
  }
  return `${names.length}:${(h1 >>> 0).toString(36)}:${(h2 >>> 0).toString(36)}`;
}

const capitalised = (s: string) => /^\p{Lu}/u.test(s);
const plainKey = (s: string) =>
  (isAscii(s) ? s.toLowerCase() : s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase()).replace(/'s$/, "");

/**
 * A single word ("Smith", "Adam", "Rovers") is only a mention when it
 * clearly means someone: it is capitalised, not an everyday word at the
 * start of a sentence, and it points at someone already in the
 * conversation, named in full earlier on, or at the player's own club.
 */
function lonelyWord(candidates: Candidate[], spelling: string, sentenceStart: boolean, preferred?: ReadonlySet<string>): NameRef | undefined {
  const coded = candidates.find((c) => c.code && spelling === c.code);
  if (coded) return coded.info;
  if (!capitalised(spelling)) return;
  const key = plainKey(spelling);
  const common = COMMON_WORDS.has(key);
  if (common && sentenceStart) return;
  const infos = [...new Set(candidates.map((c) => c.info))];
  const inChat = infos.filter((n) => preferred?.has(nameKey(n.kind, n.id)));
  if (inChat.length === 1) return inChat[0];
  if (inChat.length > 1 || common) return;
  const canon = candidates.filter((c) => c.canonical).map((c) => c.info);
  if (canon.length === 1 && (canon[0].kind === "club" || canon[0].kind === "nation")) return canon[0];
  const local = infos.filter((n) => n.local && n.kind !== "nation");
  if (local.length === 1 && spelling.length > 2) return local[0];
}

function resolve(candidates: Candidate[], spelling: string, preferred?: ReadonlySet<string>) {
  const canonical = candidates.filter((c) => c.canonical);
  const usable = canonical.length ? canonical : candidates.filter((c) => (c.code ? spelling === c.code : spelling.length > 2 || capitalised(spelling)));
  const names = [...new Set(usable.map((c) => c.info))];
  if (names.length <= 1) return names[0];
  const inChat = names.filter((n) => preferred?.has(nameKey(n.kind, n.id)));
  if (inChat.length === 1) return inChat[0];
  if (!inChat.length) {
    const local = names.filter((n) => n.local);
    if (local.length === 1) return local[0];
  }
}

/** Every name found in a text, longest first at each position. */
export function findNames(root: NameNode, text: string, preferred?: ReadonlySet<string>): Match[] {
  const tokens = words(text);
  const out: Match[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const { start } = tokens[i];
    let at: NameNode | undefined = root;
    let match: { end: number; index: number; candidates: Candidate[] } | undefined;
    for (let j = i; at; j++) {
      const { key, end } = tokens[j];
      if (key.endsWith("'s")) {
        const possessive = at.next.get(key.slice(0, -2));
        if (possessive?.candidates.length) match = { end: end - 2, index: j, candidates: possessive.candidates };
      }
      at = at.next.get(key);
      if (!at) break;
      if (at.candidates.length) match = { end, index: j, candidates: at.candidates };
      const next = tokens[j + 1];
      if (!next) break;
      const gap = text.slice(end, next.start);
      // Also allow "X. Alonso" to match the indexed "X Alonso".
      if (!/^\s+$/.test(gap) && !(key.length === 1 && /^\.\s*$/.test(gap))) break;
    }
    if (!match) continue;
    const spelling = text.slice(start, match.end);
    const info =
      match.index === i
        ? lonelyWord(match.candidates, spelling, /(^|[.!?:;"“‘(\n])\s*$/.test(text.slice(0, start)), preferred)
        : resolve(match.candidates, spelling, preferred);
    if (!info) continue;
    i = match.index;
    out.push({ start, end: match.end, info });
  }
  return out;
}

/**
 * Adds everyone named in full (two words or more) in these texts to `keys`,
 * so that later in the same conversation "Smith" means that Smith.
 */
export function addNamedInFull(index: NameIndexData, keys: Set<string>, texts: string[]) {
  if (!index.root.next.size) return keys;
  for (const t of texts) {
    for (const m of findNames(index.root, t, keys)) {
      if (/\s/.test(t.slice(m.start, m.end).trim())) keys.add(nameKey(m.info.kind, m.info.id));
    }
  }
  return keys;
}

/**
 * The person a speaker's name belongs to ("Name" or "Name · Outlet"), when
 * the whole name points at exactly one person; null otherwise. `preferred`
 * settles names shared by several people, as in chat text.
 */
export function whoByName(index: NameIndexData, name: string | null | undefined, preferred?: ReadonlySet<string>): Who | null {
  if (!name || !index.root.next.size) return null;
  const plain = name.split(" · ")[0].trim();
  const found = findNames(index.root, plain, preferred);
  const m = found.length === 1 ? found[0] : undefined;
  if (!m || m.start > 0 || plain.slice(m.end).trim() || m.info.kind === "club" || m.info.kind === "nation") return null;
  return { kind: m.info.kind, id: m.info.id } as Who;
}
