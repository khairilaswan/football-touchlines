import { useEffect, useState } from "react";

export type FollowKind = "player" | "club" | "competition";

export interface FollowEntry {
  kind: FollowKind;
  id: number;
  name: string;
}

const KEY = "fsw.follows.v1";
const subs = new Set<() => void>();

function read(): FollowEntry[] {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function write(list: FollowEntry[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    /* quota */
  }
  subs.forEach((f) => f());
}

export function isFollowed(kind: FollowKind, id: number): boolean {
  return read().some((x) => x.kind === kind && x.id === id);
}

export function toggleFollow(kind: FollowKind, id: number, name: string): boolean {
  const cur = read();
  const exists = cur.some((x) => x.kind === kind && x.id === id);
  if (exists) {
    write(cur.filter((x) => !(x.kind === kind && x.id === id)));
    return false;
  }
  write([...cur, { kind, id, name }]);
  return true;
}

export function useFollows() {
  const [list, setList] = useState<FollowEntry[]>(read);
  useEffect(() => {
    const fn = () => setList(read());
    subs.add(fn);
    return () => {
      subs.delete(fn);
    };
  }, []);
  return {
    list,
    has: (kind: FollowKind, id: number) => list.some((x) => x.kind === kind && x.id === id),
    toggle: (kind: FollowKind, id: number, name: string) => toggleFollow(kind, id, name),
    matchesText: (text: string) => {
      if (list.length === 0) return false;
      const low = text.toLowerCase();
      return list.some((x) => x.name && low.includes(x.name.toLowerCase()));
    },
  };
}
