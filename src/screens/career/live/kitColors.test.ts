import test from "node:test";
import assert from "node:assert/strict";
import { isPitchGreen, kitsClash, resolveAwayKit } from "./kitColors";

test("detects red vs crimson kit clash (Sunderland vs Chelsea red away)", () => {
  assert.equal(kitsClash("#dc2626", "#991b1b"), true);
  assert.equal(kitsClash("#e01122", "#b91c1c"), true);
  assert.equal(kitsClash("#d71920", "#a61c2c"), true);
});

test("does not flag distinct colours like red vs Chelsea blue or white", () => {
  assert.equal(kitsClash("#dc2626", "#034694"), false);
  assert.equal(kitsClash("#dc2626", "#ffffff"), false);
  assert.equal(kitsClash("#034694", "#facc15"), false);
});

test("detects white vs light grey and black vs dark navy clashes", () => {
  assert.equal(kitsClash("#ffffff", "#e5e7eb"), true);
  assert.equal(kitsClash("#111827", "#1f2937"), true);
});

test("identifies pitch grass greens", () => {
  assert.equal(isPitchGreen("#2e7d32"), true);
  assert.equal(isPitchGreen("#228b22"), true);
  assert.equal(isPitchGreen("#034694"), false);
  assert.equal(isPitchGreen("#f8fafc"), false);
});

test("resolveAwayKit keeps non-clashing away kit unchanged", () => {
  const res = resolveAwayKit("#dc2626", "#034694", "#ffffff");
  assert.deepEqual(res, { primary: "#034694", secondary: "#ffffff" });
});

test("resolveAwayKit switches to secondary when away primary clashes with home", () => {
  const res = resolveAwayKit("#dc2626", "#b91c1c", "#facc15");
  assert.equal(res.primary, "#facc15");
  assert.equal(kitsClash("#dc2626", res.primary), false);
});

test("resolveAwayKit falls back to high-contrast non-green kit when both primary and secondary clash or are green", () => {
  const bothRed = resolveAwayKit("#dc2626", "#b91c1c", "#ef4444");
  assert.equal(kitsClash("#dc2626", bothRed.primary), false);
  assert.equal(isPitchGreen(bothRed.primary), false);

  const greenSecondary = resolveAwayKit("#dc2626", "#b91c1c", "#2e7d32");
  assert.equal(kitsClash("#dc2626", greenSecondary.primary), false);
  assert.equal(isPitchGreen(greenSecondary.primary), false);
});
