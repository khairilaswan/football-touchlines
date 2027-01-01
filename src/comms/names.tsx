import { createContext, type ReactNode, useContext, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { EntityLink, clearEntityCards } from "../ui/EntityCard";
import { perf } from "../speed/perf";
import {
  addNamedInFull,
  createEmptyIndex,
  findNames,
  indexSlice,
  nameKey,
  namesSignature,
  prioritizeNames,
  whoByName,
  type NameIndexData,
  type NameRef,
} from "./namesCore";

export { nameKey, addNamedInFull, whoByName };

const NameIndex = createContext<NameIndexData>(createEmptyIndex());

const SLICE_BUDGET_MS = 6;
const SYNC_THRESHOLD = 400;

/** One directory per career, refreshed when career data changes. */
export function NameIndexProvider({ refresh, children }: { refresh: number; children: ReactNode }) {
  const [index, setIndex] = useState<NameIndexData>(() => createEmptyIndex());
  const lastSigRef = useRef<string>("");

  useEffect(() => {
    let live = true;
    let sliceTimer: ReturnType<typeof setTimeout> | null = null;
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;

    const startFetch = () => {
      clearEntityCards();
      invoke<NameRef[]>("talk_names")
        .then((result) => {
          if (!live) return;
          const sig = namesSignature(result);
          if (sig === lastSigRef.current) return;
          lastSigRef.current = sig;

          if (!result.length) {
            setIndex(createEmptyIndex());
            return;
          }

          if (result.length <= SYNC_THRESHOLD) {
            const built = perf.measureSync(
              "names.makeIndex",
              () => {
                const idx = createEmptyIndex();
                indexSlice(idx, result, 0, Number.POSITIVE_INFINITY);
                return idx;
              },
              `${result.length} entries, 1 slice`,
            );
            if (live) setIndex(built);
            return;
          }

          // Prioritize local squad/staff, clubs and nations so common mentions resolve in slice 1,
          // then yield to the event loop every ~6ms so the UI never freezes on large worlds.
          const ordered = prioritizeNames(result);
          const building = createEmptyIndex();
          let cursor = 0;
          let totalWorkMs = 0;
          let slices = 0;

          const runSlice = () => {
            if (!live) return;
            const { cursor: nextCursor, elapsedMs } = indexSlice(building, ordered, cursor, SLICE_BUDGET_MS);
            cursor = nextCursor;
            totalWorkMs += elapsedMs;
            slices += 1;

            if (cursor < ordered.length) {
              if (slices === 1) {
                setIndex({ root: building.root, targets: building.targets });
              }
              sliceTimer = setTimeout(runSlice, 0);
            } else {
              perf.recordSpan("names.makeIndex", totalWorkMs, `${ordered.length} entries, ${slices} slices`);
              setIndex({ root: building.root, targets: building.targets });
            }
          };

          runSlice();
        })
        .catch(() => {});
    };

    // Let the first career frame paint cleanly before fetching/indexing 16k+ world names,
    // and coalesce back-to-back refresh increments.
    debounceTimer = setTimeout(startFetch, refresh === 0 ? 350 : 40);

    return () => {
      live = false;
      if (debounceTimer !== null) clearTimeout(debounceTimer);
      if (sliceTimer !== null) clearTimeout(sliceTimer);
    };
  }, [refresh]);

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
