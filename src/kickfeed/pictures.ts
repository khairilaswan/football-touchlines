/**
 * Kickfeed pictures already loaded this session, by post id. Post ids start
 * at 1 in every career, so the cache belongs to one career and is emptied
 * when another is opened. It keeps the most recent pictures only.
 */
const MAX = 60;
let owner = "";
const photos = new Map<number, string>();
const uploads = new Map<number, string>();

/** Call with the open career's id: a different career empties the cache. */
export function kickfeedPicturesFor(career: string) {
  if (career !== owner) {
    owner = career;
    photos.clear();
    uploads.clear();
  }
}

function remember(m: Map<number, string>, id: number, url: string) {
  m.delete(id);
  m.set(id, url);
  while (m.size > MAX) {
    const oldest = m.keys().next().value;
    if (oldest === undefined) break;
    m.delete(oldest);
  }
}

export const photoCache = {
  get: (id: number) => photos.get(id),
  has: (id: number) => photos.has(id),
  set: (id: number, url: string) => remember(photos, id, url),
};

export const uploadCache = {
  get: (id: number) => uploads.get(id),
  has: (id: number) => uploads.has(id),
  set: (id: number, url: string) => remember(uploads, id, url),
};
