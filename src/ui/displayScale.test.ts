import test from "node:test";
import assert from "node:assert/strict";
import {
  AUTO_ZOOM_REF_HEIGHT,
  AUTO_ZOOM_REF_WIDTH,
  MIN_AUTO_ZOOM,
  computeAutoZoom,
  computeLogicalViewport,
  isDisplayMode,
  isUiZoomMode,
  resolveUiZoom,
  shouldUpdateZoom,
  stepZoomPreset,
} from "./displayScale";

test("computeAutoZoom stays 1.0 on full-size desktop screens", () => {
  assert.equal(computeAutoZoom(1920, 1080), 1);
  assert.equal(computeAutoZoom(2560, 1440), 1);
  assert.equal(computeAutoZoom(AUTO_ZOOM_REF_WIDTH, AUTO_ZOOM_REF_HEIGHT), 1);
});

test("computeAutoZoom scales down proportionally for 1280x800 default window", () => {
  const z = computeAutoZoom(1280, 800);
  assert.equal(z, 0.81);
  const logical = computeLogicalViewport(1280, 800, z);
  assert.ok(logical.width >= 1575, `expected logical width >= 1575, got ${logical.width}`);
  assert.ok(logical.height >= 980, `expected logical height >= 980, got ${logical.height}`);
});

test("computeAutoZoom scales down on short laptop viewports (1536x760)", () => {
  const z = computeAutoZoom(1536, 760);
  assert.equal(z, 0.86);
});

test("computeAutoZoom clamps at MIN_AUTO_ZOOM on very small windows", () => {
  assert.equal(computeAutoZoom(1024, 640), MIN_AUTO_ZOOM);
  assert.equal(computeAutoZoom(800, 600), MIN_AUTO_ZOOM);
});

test("computeAutoZoom guards invalid dimensions", () => {
  assert.equal(computeAutoZoom(0, 800), 1);
  assert.equal(computeAutoZoom(-100, 800), 1);
  assert.equal(computeAutoZoom(Number.NaN, 800), 1);
});

test("resolveUiZoom supports both auto and fixed percentages", () => {
  assert.equal(resolveUiZoom("auto", 1280, 800), 0.81);
  assert.equal(resolveUiZoom("auto", 1920, 1080), 1);
  assert.equal(resolveUiZoom("75", 1920, 1080), 0.75);
  assert.equal(resolveUiZoom("85", 1920, 1080), 0.85);
  assert.equal(resolveUiZoom("95", 1920, 1080), 0.95);
  assert.equal(resolveUiZoom("100", 1280, 800), 1);
  assert.equal(resolveUiZoom("110", 1280, 800), 1.1);
  assert.equal(resolveUiZoom("125", 1920, 1080), 1.25);
});

test("shouldUpdateZoom ignores sub-threshold noise but snaps cleanly to 1.0", () => {
  assert.equal(shouldUpdateZoom(0.81, 0.82), false);
  assert.equal(shouldUpdateZoom(0.81, 0.83), true);
  assert.equal(shouldUpdateZoom(0.99, 1.0), true);
  assert.equal(shouldUpdateZoom(1.0, 1.0), false);
});

test("stepZoomPreset steps smoothly from both auto and fixed modes", () => {
  assert.equal(stepZoomPreset("auto", 0.81, 1), "85");
  assert.equal(stepZoomPreset("auto", 0.81, -1), "75");
  assert.equal(stepZoomPreset("100", 1.0, 1), "110");
  assert.equal(stepZoomPreset("100", 1.0, -1), "95");
  assert.equal(stepZoomPreset("125", 1.25, 1), "125");
  assert.equal(stepZoomPreset("75", 0.75, -1), "75");
});

test("validators recognize valid modes", () => {
  assert.equal(isUiZoomMode("auto"), true);
  assert.equal(isUiZoomMode("85"), true);
  assert.equal(isUiZoomMode("999"), false);
  assert.equal(isDisplayMode("maximized"), true);
  assert.equal(isDisplayMode("fullscreen"), true);
  assert.equal(isDisplayMode("windowed"), true);
  assert.equal(isDisplayMode("borderless"), false);
});
