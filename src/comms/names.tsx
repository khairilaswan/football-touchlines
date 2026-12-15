import { createContext, type ReactNode, useContext, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { EntityLink, clearEntityCards } from "../ui/EntityCard";
import type { Id, Who } from "../types";
import { COMMON_WORDS } from "./commonWords";
import { perf } from "../speed/perf";

type NameKind = Exclude<Who["kind"], "user"> | "club" | "nation";

interface NameRef {
  name: string;
  kind: NameKind;
  id: Id;
  detail: string;
  aliases: string[];
  code: string | null;
  local: boolean;
}

export const nameKey = (kind: string, id: Id) => `${kind}:${id}`;

interface Candidate {
  info: NameRef;
  canonical: boolean;
  code?: string;
}

interface NameNode {
  next: Map<string, NameNode>;
  candidates: Candidate[];
}

function node(): NameNode {
  return { next: new Map(), candidates: [] };
}

function words(text: string) {
  return Array.from(text.matchAll(/[\p{L}\p{M}\p{N}]+(?:['’‐‑-][\p{L}\p{M}\p{N}]+)*/gu), (m) => {
    const word = m[0];
    const key = word.normalize("NFD").replace(/\p{M}/gu, "").replace(/’/g, "'").replace(/\p{Pd}/gu, "-").toLowerCase();
    return { key, start: m.index, end: m.index + word.length };
  });
}

function makeIndex(names: NameRef[]) {
  const root = node();
  const targets = new Map<string, NameRef>();
  const add = (label: string, candidate: Candidate) => {
    const tokens = words(label);
    if (!tokens.length || (!candidate.canonical && !candidate.code && label.trim().length < 2)) return;
    let at = root;
    for (const { key } of tokens) {
      let next = at.next.get(key);
      if (!next) at.next.set(key, (next = node()));
      at = next;
    }
    at.candidates.push(candidate);
  };
  for (const info of names) {
    targets.set(nameKey(info.kind, info.id), info);
    add(info.name, { info, canonical: true });
    for (const alias of info.aliases ?? []) add(alias, { info, canonical: false });
    if (info.code) add(info.code, { info, canonical: false, code: info.code.toUpperCase() });
  }
  return { root, targets };
}

const NameIndex = createContext(makeIndex([]));

/** One directory per career, refreshed when career data changes. */
export function NameIndexProvider({ refresh, children }: { refresh: number; children: ReactNode }) {
  const [names, setNames] = useState<NameRef[]>([]);
  useEffect(() => {
    let live = true;
    clearEntityCards();
    invoke<NameRef[]>("talk_names").then((result) => {
      if (live) setNames(result);
    }).catch(() => {});
    return () => { live = false; };
  }, [refresh]);
  const index = useMemo(
    () => (names.length ? perf.measureSync("names.makeIndex", () => makeIndex(names), `${names.length} entries`) : makeIndex(names)),
    [names],
  );
  return <NameIndex.Provider value={index}>{children}</NameIndex.Provider>;
}

export function useNameIndex() {
  return useContext(NameIndex);
}

export function NameMention({ info, text }: { info: NameRef; text: string }) {
  return (
    <EntityLink kind={info.kind} id={info.id} code={info.code} detail={info.detail}>
      {text}
    </EntityLink>
  );
}

const capitalised = (s: string) => /^\p{Lu}/u.test(s);
const plainKey = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/'s$/, "");

/**
 * A single word ("Smith", "Adam", "Rovers") is only a mention when it
 * clearly means someone: it is capitalised, not an everyday word at the
 * start of a sentence, and it points at someone already in the
 * conversation, named in full earlier on, or at the player's own club.
 * A surname that happens to belong to a stranger somewhere in the world is
 * left as plain text, which is what stopped random players being linked.
 */
function lonelyWord(candidates: Candidate[], spelling: string, sentenceStart: boolean, preferred?: ReadonlySet<string>): NameRef | undefined {
  const coded = candidates.find((c) => c.code && spelling === c.code);
  if (coded) return coded.info;
  if (!capitalised(spelling)) return;
  const key = plainKey(spelling);
  const common = COMMON_WORDS.has(key);
  if (common && sentenceStart) return;
  const infos = [...new Set(candidates.map((c) => c.info))];
  // Someone in this chat, or named in full earlier, wins.
  const inChat = infos.filter((n) => preferred?.has(nameKey(n.kind, n.id)));
  if (inChat.length === 1) return inChat[0];
  if (inChat.length > 1 || common) return;
  // A one-word club or nation name ("Arsenal", "England") stands on its own.
  const canon = candidates.filter((c) => c.canonical).map((c) => c.info);
  if (canon.length === 1 && (canon[0].kind === "club" || canon[0].kind === "nation")) return canon[0];
  // Otherwise only the player's own people and club, and only if there is one.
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

type Match = { start: number; end: number; info: NameRef };

/** Every name found in a text, longest first at each position. */
function findNames(root: NameNode, text: string, preferred?: ReadonlySet<string>): Match[] {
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
export function addNamedInFull(index: ReturnType<typeof makeIndex>, keys: Set<string>, texts: string[]) {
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
export function whoByName(index: ReturnType<typeof makeIndex>, name: string | null | undefined, preferred?: ReadonlySet<string>): Who | null {
  if (!name || !index.root.next.size) return null;
  const plain = name.split(" · ")[0].trim();
  const found = findNames(index.root, plain, preferred);
  const m = found.length === 1 ? found[0] : undefined;
  if (!m || m.start > 0 || plain.slice(m.end).trim() || m.info.kind === "club" || m.info.kind === "nation") return null;
  return { kind: m.info.kind, id: m.info.id } as Who;
}

/** Find the longest whole name at each position, keeping the original spelling. */
export function LinkNames({ text, preferred }: { text: string; preferred?: ReadonlySet<string> }) {
  const { root } = useNameIndex();
  if (!root.next.size || !text) return <>{text}</>;
  const out: ReactNode[] = [];
  let last = 0;
  for (const m of findNames(root, text, preferred)) {
    if (m.start > last) out.push(text.slice(last, m.start));
    out.push(<NameMention key={m.start} info={m.info} text={text.slice(m.start, m.end)} />);
    last = m.end;
  }
  if (last < text.length) out.push(text.slice(last));
  return <>{out}</>;
}

/**
 * Any text in the game with its names made into hover cards: players,
 * staff, the board, owners, agents, clubs and nations. `context` is who the
 * text is about, so a lone first name or surname links to them.
 */
export function RichText({ text, context }: { text: string; context?: ReadonlySet<string> }) {
  const index = useNameIndex();
  const keys = useMemo(() => addNamedInFull(index, new Set(context ?? []), [text]), [index, text, context]);
  return <LinkNames text={text} preferred={keys} />;
}
