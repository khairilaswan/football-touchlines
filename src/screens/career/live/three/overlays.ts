import * as T from "three";
import type { Id, MatchPlayer, TapeHighlight } from "../../../../types";
import { drawShoutBubble, drawSpeech } from "../pitchDraw";
import { hull, type Pt } from "../teamShape";
import type { OffsideMark } from "../commentary";
import type { MatchActors, MatchFrame, tacticalFrame } from "../matchFrame";
import { paintHeat } from "../Heatmap";

export type ViewOptions = {
  warming?: Id[];
  clip?: { from: number; to: number; label?: string };
  recorded?: boolean;
  intro?: number;
  /** Pre-match broadcast sequence override: empty stadium pan or full walkout + huddle. */
  introMode?: "stadium_pan" | "walkout";
  /** Hide the 2D canvas TV lower-third when the V4 HTML broadcast overlay is active. */
  hideBroadcastCard?: boolean;
  replaySpeed?: number;
  width: number;
  height: number;
  names: "auto" | "off" | "all";
  side?: number;
  offside?: OffsideMark;
  offsideView?: "off" | "attacking" | "both";
  tactics?: ReturnType<typeof tacticalFrame>;
  blockLabels?: boolean;
  trails?: boolean;
  heat?: Float32Array | null;
  focus?: TapeHighlight | null;
  bubble?: Map<number, { alpha: number; glyph: string }>;
  speech?: { id: Id; text: string; until: number }[];
};

// Heat is a ground decal. The other overlays are projected onto the same
// CSS pixel plane as click-to-order, independently of GPU resolution.
export function heatLayer(scene: T.Scene, L: number, W: number) {
  const canvas = document.createElement("canvas");
  canvas.width = 840;
  canvas.height = 560;
  const map = new T.CanvasTexture(canvas);
  map.colorSpace = T.SRGBColorSpace;
  const plane = new T.Mesh(new T.PlaneGeometry(L, W), new T.MeshBasicMaterial({ map, transparent: true, depthWrite: false }));
  plane.position.set(L / 2, 0.009, W / 2);
  plane.rotation.x = -Math.PI / 2;
  scene.add(plane);
  let last: Float32Array | undefined,
    flipped = false;
  return (grid: ViewOptions["heat"], flip: boolean) => {
    plane.visible = !!grid;
    if (!grid || (last === grid && flipped === flip)) return;
    const ctx = canvas.getContext("2d")!;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    paintHeat(ctx, grid, canvas.width / L, canvas.height / W, 0, 0, L, W, flip);
    map.needsUpdate = true;
    last = grid;
    flipped = flip;
  };
}
export function drawOverlays(
  g: CanvasRenderingContext2D,
  camera: T.Camera,
  f: MatchFrame,
  actors: MatchActors,
  options: ViewOptions,
  people: Map<Id, MatchPlayer>,
  colours: string[],
  excludeSlot?: number | null,
) {
  const { width, height, names, side, offside, offsideView, tactics, focus } = options;
  const { coords, slots, W, L, bm, bym, carrierIdx, at, fx, fy, f0, fps } = f;
  const point = new T.Vector3();
  function project(x: number, z: number, y = 0): Pt {
    // A close camera can sit inside a block. Keep its far vertices on
    // the correct side of the screen when they pass behind the lens.
    point.set(x, y, z).applyMatrix4(camera.matrixWorldInverse);
    point.z = Math.min(-0.1, point.z);
    point.applyMatrix4(camera.projectionMatrix);
    return [((1 + point.x) * width) / 2, ((1 - point.y) * height) / 2];
  }
  function stroke(points: Pt[], color: string, fill = false) {
    if (points.length < 2) return;
    g.save();
    g.strokeStyle = color;
    g.lineWidth = 1.6;
    g.beginPath();
    points.forEach(([x, y]) => g.lineTo(x, y));
    if (fill) {
      g.closePath();
      g.globalAlpha = 0.15;
      g.fillStyle = color;
      g.fill();
      g.globalAlpha = 0.9;
    }
    g.stroke();
    g.restore();
  }
  function label(text: string, x: number, y: number, accent = false) {
    g.font = "600 11px system-ui,sans-serif";
    g.textAlign = "center";
    g.textBaseline = "middle";
    const w = g.measureText(text).width + 12;
    g.fillStyle = accent ? "#fff" : "rgba(5,14,26,.76)";
    g.beginPath();
    g.roundRect(x - w / 2, y - 9, w, 18, 4);
    g.fill();
    g.fillStyle = accent ? "#0d1623" : "#fff";
    g.fillText(text, x, y);
  }
  g.save();
  g.clearRect(0, 0, width, height);
  if (tactics) {
    g.setLineDash([6, 4]);
    tactics.lines.forEach((x, team) => {
      if (x !== null) stroke([project(x, 0), project(x, W)], colours[team]);
    });
    for (const { from, to, colour } of tactics.links) {
      stroke([project(from.xm, from.ym), project(to.xm, to.ym)], colour);
    }
    g.setLineDash([]);
    for (const { shape, colour } of tactics.blocks) {
      stroke(
        hull(shape.pts).map(([x, z]) => project(x, z)),
        colour,
        true,
      );
      if (options.blockLabels)
        label(
          `Line ${Math.round(shape.lineHeight)} m · ${Math.round(shape.length)} × ${Math.round(shape.width)} m`,
          ...project(shape.line, W / 2),
        );
    }
  }
  if (options.trails) {
    g.globalAlpha = 0.58;
    for (let i = -1; i < 22; i++) {
      const path: Pt[] = [],
        k = i === -1 ? 0 : 3 + i * 2;
      for (let j = f0; j >= Math.max(0, f0 - 4 * fps); j -= Math.max(1, Math.round(fps / 2))) {
        if (at(j, k) < 0 && at(j, k + 1) < 0) break;
        path.push(project(fx(at(j, k) / 10), fy(at(j, k + 1) / 10)));
      }
      stroke(path, i < 0 ? "white" : colours[i < 11 ? 0 : 1]);
    }
    g.globalAlpha = 1;
  }
  if (offside && f.viewFrame >= offside.pass - fps * 0.5) {
    const x = fx(offside.line);
    stroke([project(x, 0), project(x, W)], "#ffe221");
    const k = slots.indexOf(offside.player);
    const pass = clampFrame(offside.pass, f.total);
    if (k >= 0) {
      const px = fx(at(pass, 3 + k * 2) / 10),
        pz = fy(at(pass, 4 + k * 2) / 10);
      stroke([project(x, pz), project(px, pz)], "#ff3232");
      label("Offside", ...project(px, pz, 2.5));
    }
  } else if (offsideView && offsideView !== "off" && !offside) {
    const team = f.possession.team ?? (bm >= L / 2 ? actors.leftDefTeam : actors.rightDefTeam);
    for (const right of [false, true]) {
      if (offsideView !== "both" && right !== (team === actors.leftDefTeam)) continue;
      const line = right ? Math.max(bm, actors.rightOffsideLineX, L / 2) : Math.min(bm, actors.leftOffsideLineX, L / 2);
      const colour = right ? "#ffda23" : "#61c8ff";
      stroke([project(line, 0), project(line, W)], colour);
      for (const p of coords)
        if (p && !p.gk && p.team === (right ? actors.leftDefTeam : actors.rightDefTeam) && (p.xm - line) * (right ? 1 : -1) > 0.15) {
          g.strokeStyle = colour;
          g.beginPath();
          g.ellipse(...project(p.xm, p.ym), 9, 4, 0, 0, Math.PI * 2);
          g.stroke();
        }
    }
  }
  if (focus) {
    const line: Pt[] = [];
    for (const id of [focus.actor_id, focus.target_id]) {
      if (id == null) continue;
      const p = coords[slots.indexOf(id)];
      if (!p) continue;
      const pt = project(p.xm, p.ym);
      line.push(pt);
      g.strokeStyle = id === focus.actor_id ? "#38d9a9" : "#facc15";
      g.beginPath();
      g.ellipse(...pt, 13, 6, 0, 0, Math.PI * 2);
      g.stroke();
    }
    g.setLineDash([5, 4]);
    stroke(line, "#facc15");
    g.setLineDash([]);
  }
  const hits: { id: Id; x: number; y: number; r: number }[] = [];
  const labels: { x: number; y: number }[] = [];
  for (let index = -1; index < 22; index++) {
    const i = index === -1 ? carrierIdx : index;
    if (i < 0 || (index >= 0 && i === carrierIdx) || (excludeSlot != null && i === excludeSlot)) continue;
    const p = coords[i];
    if (!p) continue;
    const [x, y] = project(p.xm, p.ym, 0.95);
    if (Math.abs(point.z) > 1 || x < 0 || x > width || y < 0 || y > height) continue;
    const top = project(p.xm, p.ym, 1.95 + (actors.jumps.get(i) ?? 0))[1];
    const id = slots[i],
      person = people.get(id);
    if (side === p.team) hits.push({ id, x, y, r: Math.max(10, y - top) });
    const b = options.bubble?.get(i);
    const speech = options.speech?.find((s) => s.id === id && s.until > performance.now());
    if (speech) drawSpeech(g, x, top, 8, speech.text, width);
    else if (b) drawShoutBubble(g, x, top, 8, b.glyph, b.alpha);
    else if (person && names !== "off" && (names === "all" || i === carrierIdx || Math.hypot(bm - p.xm, bym - p.ym) < 7)) {
      if (names === "auto" && labels.some((l) => Math.abs(l.x - x) < 68 && Math.abs(l.y - top) < 19)) continue;
      labels.push({ x, y: top });
      label(person.name.split(" ").pop()!, x, top - 11, i === carrierIdx);
    }
  }
  g.restore();
  return hits;
}
function clampFrame(f: number, total: number) {
  return Math.max(0, Math.min(total - 1, Math.floor(f)));
}
