import test from "node:test";
import assert from "node:assert/strict";
import {
  V4_COLORS,
  V4_LAYOUTS,
  builtinThemeDefaults,
  loadPrefs,
  resolveEffectiveLayout,
  sanitizeDevThemeDefaults,
  sanitizePrefs,
} from "./prefs";

test("Theme V4 exposes 6 broadcast studio colour packs and 4 layouts", () => {
  assert.equal(V4_COLORS.length, 6);
  assert.deepEqual(
    V4_COLORS.map((c) => c.id),
    ["prime-volt", "ucl-electric", "derby-inferno", "pitch-emerald", "copa-sunset", "platinum-studio"],
  );

  assert.equal(V4_LAYOUTS.length, 4);
  assert.deepEqual(
    V4_LAYOUTS.map((l) => l.id),
    ["portal", "telemetry", "bento", "sidebar"],
  );
});

test("V4 effective shell layout maps sidebar to classic and other 3 layouts to topbar", () => {
  const base = loadPrefs();
  assert.equal(resolveEffectiveLayout({ ...base, uiVersion: "v4", v4Layout: "portal" }), "topbar");
  assert.equal(resolveEffectiveLayout({ ...base, uiVersion: "v4", v4Layout: "telemetry" }), "topbar");
  assert.equal(resolveEffectiveLayout({ ...base, uiVersion: "v4", v4Layout: "bento" }), "topbar");
  assert.equal(resolveEffectiveLayout({ ...base, uiVersion: "v4", v4Layout: "sidebar" }), "classic");
});

test("sanitizePrefs and sanitizeDevThemeDefaults validate V4 fields and fall back safely", () => {
  const defaults = builtinThemeDefaults();
  const valid = sanitizeDevThemeDefaults(
    { uiVersion: "v4", v4Color: "copa-sunset", v4Layout: "bento", v4Scaling: "detailed" },
    defaults,
  );
  assert.equal(valid.uiVersion, "v4");
  assert.equal(valid.v4Color, "copa-sunset");
  assert.equal(valid.v4Layout, "bento");
  assert.equal(valid.v4Scaling, "detailed");

  const fallback = loadPrefs();
  const invalid = sanitizePrefs(
    {
      // @ts-expect-error testing runtime fallback for invalid persisted string
      uiVersion: "v99",
      // @ts-expect-error testing runtime fallback for invalid color
      v4Color: "neon-invalid",
      // @ts-expect-error testing runtime fallback for invalid layout
      v4Layout: "floating",
    },
    fallback,
  );
  assert.equal(invalid.uiVersion, fallback.uiVersion);
  assert.equal(invalid.v4Color, fallback.v4Color);
  assert.equal(invalid.v4Layout, fallback.v4Layout);
});

test("colourVision defaults to standard and keeps only known values", () => {
  const fallback = loadPrefs();
  assert.equal(fallback.colourVision, "standard");
  assert.equal(sanitizePrefs({ colourVision: "red-green" }, fallback).colourVision, "red-green");
  // @ts-expect-error testing runtime fallback for an unknown stored value
  assert.equal(sanitizePrefs({ colourVision: "tritan" }, fallback).colourVision, "standard");
});
