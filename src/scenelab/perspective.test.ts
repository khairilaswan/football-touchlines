import test from "node:test";
import assert from "node:assert/strict";
import {
  computeHomography,
  homographyToCssMatrix3d,
  projectPoint,
  quadToCssMatrix3d,
  quadToSvgPoints,
  type Quad2D,
} from "./perspective.ts";

test("identity rectangle maps to identity homography and CSS matrix3d", () => {
  const quad: Quad2D = [
    { x: 0, y: 0 },
    { x: 400, y: 0 },
    { x: 400, y: 240 },
    { x: 0, y: 240 },
  ];
  const H = computeHomography(400, 240, quad);
  assert.ok(Math.abs(H[0] - 1) < 1e-9);
  assert.ok(Math.abs(H[4] - 1) < 1e-9);
  assert.ok(Math.abs(H[2]) < 1e-9);
  assert.ok(Math.abs(H[5]) < 1e-9);
  assert.equal(
    homographyToCssMatrix3d(H),
    "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)",
  );
});

test("arbitrary perspective wall quad projects all 4 corners accurately", () => {
  const srcW = 640;
  const srcH = 380;
  const dst: Quad2D = [
    { x: 78, y: 80 },
    { x: 470, y: 264 },
    { x: 470, y: 512 },
    { x: 78, y: 604 },
  ];
  const H = computeHomography(srcW, srcH, dst);
  const corners = [
    [0, 0, dst[0]],
    [srcW, 0, dst[1]],
    [srcW, srcH, dst[2]],
    [0, srcH, dst[3]],
  ] as const;

  for (const [sx, sy, expected] of corners) {
    const out = projectPoint(H, sx, sy);
    assert.ok(Math.abs(out.x - expected.x) < 1e-6, `x mismatch: ${out.x} vs ${expected.x}`);
    assert.ok(Math.abs(out.y - expected.y) < 1e-6, `y mismatch: ${out.y} vs ${expected.y}`);
  }

  const css = quadToCssMatrix3d(srcW, srcH, dst);
  assert.ok(css.startsWith("matrix3d(") && css.endsWith(")"));
  assert.equal(css.split(",").length, 16);
});

test("quadToSvgPoints formats clockwise polygon points", () => {
  const s = quadToSvgPoints([
    { x: 10, y: 20 },
    { x: 110, y: 30 },
    { x: 105, y: 90 },
    { x: 12, y: 85 },
  ]);
  assert.equal(s, "10.0,20.0 110.0,30.0 105.0,90.0 12.0,85.0");
});
