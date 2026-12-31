import assert from "node:assert/strict";
import test from "node:test";
import { mowingDirection, turfBed } from "./turfBed";
import { trafficMap } from "./wear";

test("mowing alternates at the boxes and halfway on different pitch lengths", () => {
  for (const L of [90, 105, 120]) {
    assert.equal(mowingDirection(-1, L), 0);
    assert.equal(mowingDirection(L + 0.05, L), 0);
    for (const x of [5.5, 11, 16.5, L / 2, L - 16.5, L - 11, L - 5.5])
      assert.ok(mowingDirection(x - 0.01, L) * mowingDirection(x + 0.01, L) < 0);
  }
});

function field(weather: string, condition: number, surface?: string) {
  const bed = turfBed(105, 68, weather, condition, surface);
  const w = 192, h = 128, data = new Uint8Array(w * h * 4);
  bed.paint(data, w, h);
  function wear(x: number, z: number) {
    const u = Math.floor(((x + 8) / 121) * w), v = Math.floor(((76 - z) / 84) * h);
    return data[(v * w + u) * 4 + 1];
  }
  return { data, wear, height: bed.height };
}

test("goalmouth and spot wear respond to condition and ground construction", () => {
  const poor = field("clear", 16), good = field("clear", 89), hybrid = field("clear", 16, "hybrid");
  for (const x of [1, 11, 52.5, 94, 104]) {
    assert.ok(poor.wear(x, 34) > poor.wear(x, 14));
    assert.ok(poor.wear(x, 34) > hybrid.wear(x, 34));
    assert.ok(hybrid.wear(x, 34) > good.wear(x, 34));
  }
  const artificial = field("clear", 16, "artificial");
  assert.ok(artificial.data.every((b, i) => b === (i % 4 === 3 ? 128 : 0)));
  assert.ok(artificial.height < hybrid.height);
});

test("rain settles in repeatable patches, snow hides the cut and dry grass has no standing water", () => {
  const rain = field("rain", 40), dry = field("clear", 40), snow = field("snow", 40);
  assert.deepEqual(rain.data, field("rain", 40).data);
  assert.ok(rain.height < dry.height);
  const water = rain.data.filter((_, i) => i % 4 === 2);
  assert.ok(water.some((v) => v > 150) && water.some((v) => v === 0));
  assert.ok(dry.data.every((v, i) => i % 4 !== 2 || v === 0));
  assert.equal(snow.height, 0);
  assert.ok(snow.data.every((v, i) => i % 4 !== 3 || v === 128));
});

test("rewinding removes later footprints without disturbing the underlying pitch", () => {
  const traffic = trafficMap(105, 68, turfBed(105, 68, "rain", 45));
  const pixels = traffic.map.image.data;
  const start = pixels.slice();
  const frame = { periods: [], fps: 10, f0: 0, at: (_: number, k: number) => k === 3 ? 104 : k === 4 ? 400 : -1 };
  traffic.advance(frame);
  const first = pixels.slice();
  traffic.advance({ ...frame, f0: 600 });
  assert.ok(pixels.some((v, i) => v > first[i]));
  assert.ok(pixels.every((v, i) => i % 4 === 0 || v === start[i]));
  traffic.advance(frame);
  assert.deepEqual(pixels, first);
  traffic.map.dispose();
});
