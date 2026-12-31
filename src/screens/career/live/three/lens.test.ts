import { expect, test } from "bun:test";
import * as T from "three";
import { broadcastLens } from "./lens";
import { presets, type Quality } from "./quality";

/** Where the projection of the scene lies in each of some frames in motion, in pixels off the middle. */
function nudges(quality: Quality, supported: number[]) {
  const camera = new T.PerspectiveCamera(40, 1.5, 0.1, 100),
    found: number[] = [];
  camera.updateProjectionMatrix();
  const renderer = {
    capabilities: { maxSamples: 4 },
    extensions: { has: () => true },
    domElement: { width: 900, height: 600 },
    getContext: () => ({ getInternalformatParameter: () => supported }),
    setRenderTarget() {},
    render(o: T.Object3D) {
      if (o instanceof T.Scene) found.push(Math.hypot(camera.projectionMatrix.elements[8] * 450, camera.projectionMatrix.elements[9] * 300));
    },
  } as unknown as T.WebGLRenderer;
  const lens = broadcastLens(renderer, camera, presets[quality], undefined, { bloom: false, reach: [1, 1, 1, 1], frames: 8 });
  const scene = new T.Scene();
  for (let i = 0; i < 6; i++) lens.render(scene, "broadcast", 20, i ? 0.016 : -1, undefined, 0);
  lens.dispose();
  return found;
}

test("a view of the estate does not shake while something moves", () => {
  for (const quality of ["medium", "high", "ultra"] as const) expect(Math.max(...nudges(quality, [4])), quality).toBe(0);
  // A card without multisampling still needs the offsets against jagged edges.
  expect(Math.max(...nudges("medium", []))).toBeGreaterThan(0.1);
});
