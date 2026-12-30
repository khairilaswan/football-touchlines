import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import { daylight, heavens } from "./daylight";
import { lights, shadowReach } from "./lighting";
import { broadcastLens, mixGrades, gradeFor } from "./lens";
import { presets, type Quality } from "./quality";
import { eveningOf } from "./sky";

const london = { nation: "ENG", latitude: 51.5, longitude: -0.12 };
const at = (date: string, kickoff: number, place = london, weather = "clear") => daylight({ visuals: { date, kickoff, place } }, weather);
const hour = (h: number, m = 0) => h * 60 + m;

/** The minute at which the upper edge of the sun goes under. */
function sunset(date: string, place = london) {
  const sky = heavens(date, place);
  for (let clock = 720; clock < 1440; clock++) if (sky(clock).altitude < -0.83) return clock;
  return Infinity;
}

test("the sun sets when almanacs say it does, on the clock of each country", () => {
  const madrid = { nation: "ESP", latitude: 40.4, longitude: -3.7 },
    rome = { nation: "ITA", latitude: 41.9, longitude: 12.5 },
    berlin = { nation: "GER", latitude: 52.5, longitude: 13.4 };
  for (const [date, place, expected] of [
    ["2026-12-21", london, hour(15, 53)],
    ["2026-06-21", london, hour(21, 21)],
    // Clocks change on the last Sundays of March and October.
    ["2026-03-28", london, hour(18, 24)],
    ["2026-03-29", london, hour(19, 26)],
    ["2026-10-24", london, hour(17, 47)],
    ["2026-10-25", london, hour(16, 45)],
    ["2026-12-21", madrid, hour(17, 51)],
    ["2026-06-21", rome, hour(20, 48)],
    ["2026-12-21", berlin, hour(15, 54)],
  ] as const)
    assert.ok(Math.abs(sunset(date, place) - expected) <= 6, `${date} ${place.nation}: ${sunset(date, place)} is not ${expected}`);
});

test("the moon is full opposite the sun and new beside it", () => {
  const apart = (date: string) => {
    const { sun, moon } = heavens(date, london)(hour(20));
    return sun[0] * moon[0] + sun[1] * moon[1] + sun[2] * moon[2];
  };
  assert.ok(apart("2026-12-24") < -0.95);
  assert.ok(apart("2027-01-07") > 0.95);
});

test("the lamps are on when a match ends in the dark, not after a set hour", () => {
  assert.equal(at("2026-05-02", hour(15)).floodlit, false);
  assert.equal(at("2026-12-19", hour(15)).floodlit, true);
  assert.equal(at("2026-08-15", hour(17, 30)).floodlit, false);
  assert.equal(at("2026-11-07", hour(17, 30)).floodlit, true);
  // A spring evening starts in the sun and ends under the lamps.
  const evening = at("2026-05-02", hour(19, 45));
  assert.equal(evening.floodlit, true);
  assert.ok(evening.above(evening.kickoff)!.altitude > 3);
  assert.ok(evening.above(evening.kickoff + 110)!.altitude < -6);
  // Clouds bring the lamps on sooner.
  assert.equal(at("2026-02-14", hour(14)).floodlit, false);
  assert.equal(at("2026-02-14", hour(14, 30), london, "rain").floodlit, true);
  // Explicit floodlights override (Match Lab).
  assert.equal(daylight({ visuals: { date: "2026-06-21", kickoff: hour(13), place: london, floodlights: "on" } }, "clear").floodlit, true);
  assert.equal(daylight({ visuals: { date: "2026-12-19", kickoff: hour(20), place: london, floodlights: "off" } }, "clear").floodlit, false);
  assert.equal(daylight({ visuals: { date: "2026-06-21", kickoff: hour(13), place: london, floodlights: "auto" } }, "clear").floodlit, false);
});

test("older recordings keep a day or a night", () => {
  assert.equal(daylight({ visuals: { kickoff: hour(20) } }, "clear").floodlit, true);
  assert.equal(daylight({ visuals: { kickoff: hour(15) } }, "clear").floodlit, false);
  assert.equal(daylight({ visuals: { kickoff: hour(20) } }, "clear").above(1200), undefined);
  assert.equal(daylight({ atmosphere: "electric" }, "clear").floodlit, true);
  assert.equal(daylight({}, "clear").floodlit, false);
  // A saved match has always known its date.
  const saved = daylight({ visuals: { kickoff: hour(15), supporter_nations: ["ENG", "ENG"] }, fixture: { date: "2025-12-20" } }, "clear");
  assert.equal(saved.floodlit, true);
});

test("the clock counts the break and finds the same light after a seek", () => {
  const day = at("2026-11-07", hour(15));
  const periods = [{ frame: 0 }, { frame: 28200 }];
  assert.equal(day.clock(periods, 10, 0), 900);
  assert.equal(day.clock(periods, 10, 18000), 930);
  assert.equal(day.clock(periods, 10, 28200), 900 + 47 + 15);
});

const renderer = { capabilities: { maxTextureSize: 16384 }, extensions: { has: () => true } } as unknown as T.WebGLRenderer;
function lit(quality: Quality, day: ReturnType<typeof daylight>, weather = "clear") {
  const scene = new T.Scene();
  const light = lights(scene, 105, 68, day, weather, presets[quality], renderer);
  const all: T.Light[] = [];
  scene.traverse((o) => {
    if (o instanceof T.Light) all.push(o);
  });
  return { scene, light, all, casting: all.filter((l) => l.castShadow) };
}

test("four banks throw shadows on High and Ultra, one light elsewhere", () => {
  const night = at("2026-11-24", hour(20));
  for (const quality of ["high", "ultra"] as const) {
    const { casting, all } = lit(quality, night);
    assert.equal(casting.length, 4);
    assert.ok(casting.every((l) => l instanceof T.SpotLight));
    assert.ok(all.length <= 8);
  }
  assert.equal(lit("medium", night).casting.length, 1);
  assert.equal(lit("low", night).casting.length, 0);
  assert.equal(lit("high", at("2026-05-02", hour(15))).casting.length, 2);
});

test("an uploaded ground lights its pitch from the four lamps nearest the corners", () => {
  const night = at("2026-11-24", hour(20));
  const from = (hung: [number, number, number][]) => {
    const scene = new T.Scene();
    return lights(scene, 105, 68, night, "clear", presets.high, renderer, hung).state.places;
  };
  const ring = [-20, 30, 75, 125].flatMap((x) => [-22, 90].map((z): [number, number, number] => [x, 40, z]));
  assert.deepEqual(from(ring), [ring[0], ring[1], ring[6], ring[7]]);
  // Two lamps cannot stand for four corners.
  assert.equal(from(ring.slice(0, 2))[0][1], 32);
});

test("dusk changes the strength of the lights and never their number", () => {
  const day = at("2026-05-02", hour(19, 45));
  for (const quality of ["low", "medium", "high"] as const) {
    const { light, all, casting } = lit(quality, day);
    const shape = () => all.map((l) => [l.visible, l.castShadow]);
    const first = shape();
    assert.ok(casting.length <= 5);
    let before = 0;
    for (let clock = day.kickoff; clock <= day.kickoff + 120; clock++) {
      light(clock);
      assert.deepEqual(shape(), first);
      const { sun, lamps, air } = light.state;
      // The sun goes as the lamps take over, with no jump from one minute to the next.
      if (before) assert.ok(lamps >= before && lamps - before < 0.03);
      before = lamps;
      assert.ok(all.every((l) => Number.isFinite(l.intensity) && l.intensity >= 0));
      if (clock > day.kickoff + 100) assert.ok(sun === 0 && air < 0.1);
    }
  }
});

test("the shadow of a lamp covers the ground that the camera shows", () => {
  const { light, casting } = lit("high", at("2026-11-24", hour(20)));
  const spot = new T.Vector3();
  for (const [x, z, half] of [
    [52, 34, 22],
    [96, 8, 22],
    [4, 60, 26],
    [52, 34, 60],
  ]) {
    light(1230, x, z, { x, z, half });
    for (const lamp of casting) {
      lamp.updateMatrixWorld();
      lamp.shadow!.updateMatrices(lamp);
      for (let turn = 0; turn < 8; turn++) {
        for (const height of [0, 1.9]) {
          spot.set(x + Math.cos((turn * Math.PI) / 4) * half * 0.85, height, z + Math.sin((turn * Math.PI) / 4) * half * 0.85);
          spot.applyMatrix4(lamp.shadow!.matrix);
          assert.ok(
            spot.toArray().every((v) => v > 0 && v < 1),
            `${[x, z, half]} ${turn}: ${spot.toArray()}`,
          );
        }
      }
    }
  }
  assert.deepEqual([5, 22, 26, 40, 90].map(shadowReach), [16, 28, 28, 44, 68]);
});

test("an evening fades evenly between the grades of day and night", () => {
  let air = 1;
  for (let altitude = 20; altitude >= -20; altitude--) {
    const now = eveningOf(altitude);
    assert.ok(now.air <= air && now.sun >= 0 && now.sun <= 1);
    air = now.air;
  }
  assert.equal(air, 0);
  const [night, day] = [gradeFor(true, "clear"), gradeFor(false, "clear")];
  assert.deepEqual(mixGrades(night, day, 0), night);
  assert.ok(Math.abs(mixGrades(night, day, 0.5).exposure - (night.exposure + day.exposure) / 2) < 1e-9);
});

test("match colour targets keep HDR where supported and Low renders straight to the screen", () => {
  function resolve(quality: Quality, floating: boolean) {
    const targets: (T.WebGLRenderTarget | null)[] = [];
    const output = {
      ...renderer,
      capabilities: { maxSamples: 4 },
      extensions: { has: () => floating },
      domElement: { width: 1024, height: 576 },
      getContext: () => ({ getInternalformatParameter: () => [8, 4, 2] }),
      setRenderTarget: (t: T.WebGLRenderTarget | null) => targets.push(t),
      render() {},
    } as unknown as T.WebGLRenderer;
    const lens = broadcastLens(output, new T.PerspectiveCamera(), presets[quality], { film: true, night: true, weather: "rain" });
    lens.render(new T.Scene(), "broadcast", 35, -1);
    lens.dispose();
    if (quality === "low") {
      assert.equal(output.toneMappingExposure, gradeFor(true, "rain").exposure);
      assert.deepEqual(targets, []);
    } else assert.equal(targets.at(-1), null);
    return targets[0];
  }
  resolve("low", true);
  const medium = resolve("medium", true)!;
  assert.equal(medium.texture.format, T.RGBFormat);
  assert.equal(medium.texture.type, T.UnsignedInt101111Type);
  assert.equal(medium.samples, 0);
  for (const q of ["medium", "high", "ultra"] as const) {
    const hdr = resolve(q, true)!;
    assert.equal(hdr.texture.colorSpace, T.LinearSRGBColorSpace);
    if (q !== "medium") {
      assert.equal(hdr.texture.type, T.HalfFloatType);
      assert.equal(hdr.samples, 4);
    }
    const fallback = resolve(q, false)!;
    assert.equal(fallback.texture.colorSpace, T.SRGBColorSpace);
    assert.equal(fallback.texture.type, T.UnsignedByteType);
  }
});

test("the seating rake follows the sun on replay seeks and leaves luminous panels alone", () => {
  const day = at("2026-05-02", hour(19, 45));
  const { light } = lit("medium", day);
  const fan = new T.MeshBasicMaterial();
  const screen = new T.MeshBasicMaterial({ fog: false });
  const bulb = new T.MeshStandardMaterial({ name: "Floodlight_Emissive", emissive: 0xffffff });
  const shared = new T.Mesh(new T.BoxGeometry(), [fan, fan, screen, bulb]);
  const original = screen.onBeforeCompile;
  let calls = 0;
  fan.onBeforeCompile = () => { calls++; };
  const key = fan.customProgramCacheKey();
  light.stands([shared]);
  const shader = { ...T.ShaderLib.basic, uniforms: {} } as Parameters<T.Material["onBeforeCompile"]>[0];
  fan.onBeforeCompile(shader, renderer);
  assert.equal(calls, 1);
  assert.notEqual(fan.customProgramCacheKey(), key);
  assert.equal(screen.onBeforeCompile, original);
  const night = shader.uniforms.bowlNight;
  const start = night.value;
  const power = bulb.emissiveIntensity;
  light(day.kickoff + 110);
  assert.ok(night.value > start);
  assert.ok(bulb.emissiveIntensity > power);
  light(day.kickoff);
  assert.equal(night.value, start);
  assert.equal(bulb.emissiveIntensity, power);
  shared.geometry.dispose();
});
