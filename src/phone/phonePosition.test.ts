import test from "node:test";
import assert from "node:assert/strict";
import {
  PHONE_FAB_STORAGE_KEY,
  clampPhoneFabPosition,
  hasExceededPhoneDragThreshold,
  loadStoredPhoneFabPosition,
  parseStoredPhoneFabPosition,
  saveStoredPhoneFabPosition,
} from "./phonePosition";

test("clampPhoneFabPosition keeps the phone button inside viewport bounds with margin", () => {
  const el = { width: 118, height: 40 };
  const vp = { width: 1440, height: 900 };

  assert.deepEqual(clampPhoneFabPosition({ x: -120, y: -40 }, el, vp), { x: 12, y: 12 });
  assert.deepEqual(clampPhoneFabPosition({ x: 2000, y: 1200 }, el, vp), {
    x: 1440 - 118 - 12,
    y: 900 - 40 - 12,
  });
  assert.deepEqual(clampPhoneFabPosition({ x: 320.4, y: 180.7 }, el, vp), { x: 320, y: 181 });
});

test("hasExceededPhoneDragThreshold distinguishes clicks from drags", () => {
  assert.equal(hasExceededPhoneDragThreshold({ x: 100, y: 100 }, { x: 102, y: 102 }), false);
  assert.equal(hasExceededPhoneDragThreshold({ x: 100, y: 100 }, { x: 105, y: 100 }), true);
  assert.equal(hasExceededPhoneDragThreshold({ x: 100, y: 100 }, { x: 96, y: 97 }), true);
});

test("storage helpers round-trip valid positions and ignore invalid payloads", () => {
  const store = new Map<string, string>();
  const mockStorage = {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => {
      store.set(k, v);
    },
    removeItem: (k: string) => {
      store.delete(k);
    },
  };

  assert.equal(loadStoredPhoneFabPosition(mockStorage), null);

  saveStoredPhoneFabPosition({ x: 245.6, y: 88.2 }, mockStorage);
  assert.deepEqual(loadStoredPhoneFabPosition(mockStorage), { x: 246, y: 88 });

  store.set(PHONE_FAB_STORAGE_KEY, "{bad json");
  assert.equal(loadStoredPhoneFabPosition(mockStorage), null);
  assert.equal(parseStoredPhoneFabPosition(JSON.stringify({ x: "nope", y: 10 })), null);
  assert.equal(parseStoredPhoneFabPosition(JSON.stringify({ x: NaN, y: 10 })), null);

  saveStoredPhoneFabPosition(null, mockStorage);
  assert.equal(store.has(PHONE_FAB_STORAGE_KEY), false);
});
