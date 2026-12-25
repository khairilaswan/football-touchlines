import * as T from "three";

/** The site in groups. A new build takes over those that would look the same, with all that they hold on the graphics card. */
export class Parts {
  private readonly groups = new Map<string, { key: unknown; root: T.Group }>();
  /** What the site does not show any more. Free it after the next picture: until then the new materials can take over its shaders. */
  readonly old = new T.Group();
  constructor(readonly site: T.Scene) {}

  /** The group of this name. `make` fills a new one if `key` has changed, so the key has to hold all that `make` depends on. */
  readonly group = (name: string, key: unknown, make: (root: T.Group) => void) => {
    const last = this.groups.get(name),
      same = last && last.key === key,
      root = same ? last.root : new T.Group();
    // Also moves a group that stays to the end, so that the order never depends on earlier edits.
    this.site.add(root);
    if (same) return root;
    make(root);
    if (last) this.old.add(last.root);
    this.groups.set(name, { key, root });
    return root;
  };
  /** Take away all groups but these. */
  only(names: string[]) {
    for (const [name, { root }] of this.groups)
      if (!names.includes(name)) {
        this.old.add(root);
        this.groups.delete(name);
      }
  }
}
