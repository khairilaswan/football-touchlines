import * as T from "three";
import { looks } from "../city/looks";
import { Structure, pale, steel } from "../facilities/estate/architecture";
import { mast } from "../facilities/estate/grounds";
import type { palette } from "../facilities/estate/materials";
import { dugout, fence } from "../facilities/estate/props";
import { goal } from "../facilities/estate/training";
import type { TreeSpot } from "../facilities/estate/trees";
import { lucky } from "./shapes";
import type { HomePlan } from "./plans";
import type { HomeView } from "./types";

/** The office is one floor up. */
export const upstairs = 4.3;

/** What the manager sees from the office: the training pitch. The lawn is at 0 and +z goes away from the window. */
export function trainingView(home: Pick<HomeView, "style" | "seed" | "kit">, { half }: HomePlan) {
  const look = looks[home.style],
    luck = lucky(home.seed),
    [long, wide] = [100, 64],
    near = half.z + 11,
    far = near + wide,
    middle = near + wide / 2,
    ground = 0.135,
    trees: TreeSpot[] = [];
  const tree = (x: number, z: number, r: number) => trees.push({ x, z, r, y: 0, kind: look.trees[Math.floor(luck() * look.trees.length)] });
  for (let i = 0; i < 16; i++) tree(-76 + i * 10 + luck() * 4, far + 17 + luck() * 9, 2.6 + luck() * 1.9);
  for (let i = 0; i < 14; i++) tree(-84 + i * 12.5 + luck() * 5, far + 31 + luck() * 8, 3.6 + luck() * 1.8);
  for (const e of [-1, 1]) for (let i = 0; i < 5; i++) tree(e * (long / 2 + 17 + luck() * 6), near + 4 + i * 14 + luck() * 4, 2.4 + luck() * 1.6);

  function build(site: T.Scene, surfaces: ReturnType<typeof palette>) {
    const s = new Structure(surfaces, 0.08),
      { box, use } = s;
    s.noShadow(() => {
      use("lawn");
      box(0, -0.1, middle, 320, 0.2, 260, look.lawn);
      // Mown in bands across the pitch
      for (let i = 0; i < 20; i++) box((i - 9.5) * 5.4, 0.06, middle, 5.4, 0.15, wide + 7, i % 2 ? 0x48602a : 0x587236);
      use("paving");
      box(0, 0.03, half.z + 2.5, 130, 0.1, 5, 0xb5b0a5);
    });
    const mark = (x: number, z: number, w: number, d: number) => s.mark(x, ground + 0.012, z, w, d, pale, 0),
      // Lines get wider with the distance, or the picture shows only dashes of them.
      bold = (away: number) => Math.max(0.16, Math.min(1.1, away * away * 3.2e-4));
    for (const e of [-1, 1]) {
      const end = (e * long) / 2;
      mark(0, middle + (e * wide) / 2, long, bold(middle + (e * wide) / 2));
      mark(end, middle, bold(end), wide);
      for (const [deep, span] of [[16.5, 40.3], [5.5, 18.3]]) {
        mark(end - e * deep, middle, bold(end - e * deep), span);
        for (const z of [middle - span / 2, middle + span / 2]) mark(end - (e * deep) / 2, z, deep, bold(z));
      }
      s.turned(end, middle, -e * (Math.PI / 2), () => goal(s, 0, 0, 7.32, 2.44, 2, pale));
      dugout(s, e * 11, ground - 0.03, far + 3, 8, home.kit.primary, true);
      mast(s, e * 40, far + 6, 15);
      fence(s, [e * (long / 2 + 9), near - 2], [e * (long / 2 + 9), far + 8], 0, 3, steel, 5);
    }
    mark(0, middle, bold(0), wide);
    for (let i = 0; i < 48; i++) {
      const a = (i / 48) * Math.PI * 2;
      s.mark(Math.cos(a) * 9.15, ground + 0.012, middle + Math.sin(a) * 9.15, 0.4, 1.23, pale, 0, -a);
    }
    fence(s, [-long / 2 - 9, far + 8], [long / 2 + 9, far + 8], 0, 3, steel, 5);
    s.hedge({ x: 0, y: 1.1, z: far + 10.5, width: long + 24, height: 2.2, depth: 1.1, colour: 0x3a5528 });
    // Boards along the far side in the colours of the club
    for (let i = 0; i < 9; i++) {
      const x = (i - 4) * 6.2;
      if (Math.abs(Math.abs(x) - 11) < 7) continue;
      use("paint");
      box(x, 0.62, far + 4.4, 6, 0.95, 0.1, i % 2 ? home.kit.secondary : home.kit.primary);
    }
    s.finish(site);
  }
  // The sides are where the trees begin, so that the view shifts as it should.
  return { trees, build, around: { low: new T.Vector3(-long / 2 - 20, -upstairs, -far - 20), high: new T.Vector3(long / 2 + 20, 40, half.z) } };
}
