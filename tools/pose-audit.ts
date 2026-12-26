// Headless pose measurement. Run as a separate Bun process. No WebGL,
// no simulation, and no image output. Only shirt printing needs a canvas.
import * as T from "three";
import { join } from "node:path";
import type { MatchMove, Replay, TeamSheet } from "../src/types";
import { decodeTrack } from "../src/replayCodec";
import { sampleMatch, stageMatch } from "../src/screens/career/live/matchFrame";
import { createOfficialsState } from "../src/screens/career/live/pitchDraw";
import { isStrike, moveFrame } from "../src/screens/career/live/tracking";
import { buildPlayers } from "../src/screens/career/live/three/players";
import { contactPoint } from "../src/screens/career/live/three/ik";
import { parseAthlete, PART, type AthleteMeta } from "../src/screens/career/live/three/athleteModel";
import data from "../src/screens/career/live/three/maps/athlete/athlete.json";

const [dir, n] = Bun.argv.slice(2);
if (!dir || !Number.isSafeInteger(+n) || +n < 1) throw Error("Usage: bun tools/pose-audit.ts REPLAY_DIR MATCH_COUNT");
const file = new URL("../src/screens/career/live/three/maps/athlete/athlete.bin", import.meta.url);
const meta = data as AthleteMeta;
const art = {
  meta,
  ...parseAthlete(meta, await Bun.file(file).arrayBuffer()),
  features: new T.Texture(),
  kit: new T.Texture(),
  skins: meta.skins.map(() => new T.Texture()),
};
const geometry = art.geometry(1, -1);
const boots = [...new Set(geometry.index!.array)].filter((i) => geometry.attributes.part.getX(i) === PART.boots);
if (!boots.length) throw Error("Missing boot vertices");
Object.assign(globalThis, { document: { createElement: () => ({ getContext: () => ({ clearRect() {} }) }) } });
// The realism export has slot ids but no team sheets. Use the game's
// own default identity for each id. No shirt printing or texture sampling.
const side = (kit_primary: string) => ({ starters: [], bench: [], kit_primary, kit_secondary: "#ffffff" }) as unknown as TeamSheet;
const players = buildPlayers(new T.Scene(), side("#001199"), side("#bb0000"), {} as HTMLImageElement, undefined, undefined, false, art);
const v = new T.Vector3(),
  ball = new T.Vector3();
const row = () => ({ contacts: 0, headAway: 0, hipsAway: 0, gapOver10cm: 0, gapMetres: 0 });
const totals = { fast: row(), slow: row(), firstTime: row() };

function measure(t: Replay, m: MatchMove, totals: ReturnType<typeof row>) {
  const at = moveFrame(m, t.fps);
  const state = createOfficialsState(t.pitch_length, t.pitch_width);
  // Warm up the rig before the reception. Both measurement instants
  // fall on exact samples, including contacts between 10 Hz frames.
  for (let k = -18; k <= 0; k++) {
    const f = sampleMatch(t, t.frames, t.periods, [], at + (k * t.fps) / 30, t)!;
    players.step(f, stageMatch(f, [], [], state), [], k === -18 ? -1 : 1 / 30);
    if (k !== -6 && k !== 0) continue;
    const mesh = players.models[m.slot];
    if (!mesh.visible) throw Error("Missing receiver");
    mesh.updateMatrixWorld(true);
    if (k === -6) {
      const p = f.coords[m.slot]!;
      const away = (bone: number) => {
        v.set(0, 0, 1).transformDirection(mesh.skeleton.bones[bone].matrixWorld);
        return v.x * (f.bm - p.xm) + v.z * (f.bym - p.ym) < 0;
      };
      if (away(0)) totals.hipsAway++;
      if (away(2)) totals.headAway++;
    } else {
      contactPoint(f, m, ball);
      let closest = Infinity;
      for (const index of boots) {
        mesh.getVertexPosition(index, v).applyMatrix4(mesh.matrixWorld);
        closest = Math.min(closest, v.distanceTo(ball));
      }
      if (!Number.isFinite(closest)) throw Error("Invalid pose");
      const gap = Math.max(0, closest - 0.119);
      totals.contacts++;
      totals.gapMetres += gap;
      if (gap > 0.1) totals.gapOver10cm++;
    }
  }
}

for (let i = 0; i < +n; i++) {
  const t = decodeTrack<Replay>(await Bun.file(join(dir, i * 7919 + 1 + ".json")).json());
  const groups: Record<keyof typeof totals, MatchMove[]> = { fast: [], slow: [], firstTime: [] };
  for (const m of t.moves ?? []) {
    if (!m.contact || m.contact[2] > 40 || m.slot % 11 === 0 || m.frame < 8 || (t.ball_state![m.frame - 1] & 3) !== 1) continue;
    if (m.kind !== "control" && !isStrike(m)) continue;
    const f = sampleMatch(t, t.frames, t.periods, [], moveFrame(m, t.fps) - 2, t)!;
    const p = f.coords[m.slot];
    if (!p || f.possession.phase !== "free") continue;
    groups[m.kind !== "control" ? "firstTime" : p.speed > 3 ? "fast" : "slow"].push(m);
  }
  for (const key of Object.keys(groups) as (keyof typeof totals)[]) {
    const list = groups[key],
      count = Math.min(list.length, 8);
    for (let j = 0; j < count; j++) measure(t, list[Math.floor(((j + 0.5) * list.length) / count)], totals[key]);
  }
}
console.log(JSON.stringify(totals, null, 2));
