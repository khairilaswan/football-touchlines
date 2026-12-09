import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { ALL_MAPPED_FLAG_CODES, resolveFlagCode } from "./flagCodes.ts";

const FLAG_SVG_DIR = path.resolve(process.cwd(), "node_modules/flag-icons/flags/4x3");
const AVAILABLE_SVGS = new Set(
  fs.readdirSync(FLAG_SVG_DIR).filter((f) => f.endsWith(".svg")).map((f) => f.slice(0, -4)),
);

test("every mapped code in flagCodes.ts corresponds to a real bundled 4x3 SVG file", () => {
  const missing: string[] = [];
  for (const [input, target] of Object.entries(ALL_MAPPED_FLAG_CODES)) {
    if (!AVAILABLE_SVGS.has(target)) {
      missing.push(`${input} -> ${target}`);
    }
  }
  assert.deepEqual(missing, [], `Mapped flag codes missing from flag-icons: ${missing.join(", ")}`);
});

test("Malaysia, Singapore, India, USA, and UK home nations resolve accurately across FIFA, ISO-3, ISO-2, and names", () => {
  assert.equal(resolveFlagCode("MAS"), "my");
  assert.equal(resolveFlagCode("MYS"), "my");
  assert.equal(resolveFlagCode("MY"), "my");
  assert.equal(resolveFlagCode("", "Malaysia"), "my");

  assert.equal(resolveFlagCode("SIN"), "sg");
  assert.equal(resolveFlagCode("SGP"), "sg");
  assert.equal(resolveFlagCode("SG"), "sg");
  assert.equal(resolveFlagCode("", "Singapore"), "sg");

  assert.equal(resolveFlagCode("IND"), "in");
  assert.equal(resolveFlagCode("IN"), "in");
  assert.equal(resolveFlagCode("", "India"), "in");

  assert.equal(resolveFlagCode("USA"), "us");
  assert.equal(resolveFlagCode("US"), "us");

  assert.equal(resolveFlagCode("ENG"), "gb-eng");
  assert.equal(resolveFlagCode("SCO"), "gb-sct");
  assert.equal(resolveFlagCode("WAL"), "gb-wls");
  assert.equal(resolveFlagCode("NIR"), "gb-nir");
  assert.equal(resolveFlagCode("KVX"), "xk");
  assert.equal(resolveFlagCode("KOS"), "xk");
});

test("every nation in data/international/nations.json and data/packs resolves to a real bundled SVG flag", () => {
  const nationsPath = path.resolve(process.cwd(), "data/international/nations.json");
  if (!fs.existsSync(nationsPath)) return;
  const parsed = JSON.parse(fs.readFileSync(nationsPath, "utf8")) as {
    nations?: Array<{ code?: string; name?: string }>;
  };
  const nations = parsed.nations ?? [];
  assert.ok(nations.length > 50, `Expected nations.json to contain nations, found ${nations.length}`);

  const unresolved: string[] = [];
  for (const n of nations) {
    if (!n.code) continue;
    const resolved = resolveFlagCode(n.code, n.name);
    if (!resolved || !AVAILABLE_SVGS.has(resolved)) {
      unresolved.push(`${n.code} (${n.name ?? "?"}) -> ${resolved ?? "null"}`);
    }
  }

  const packsDir = path.resolve(process.cwd(), "data/packs");
  if (fs.existsSync(packsDir)) {
    for (const dir of fs.readdirSync(packsDir)) {
      const packJson = path.join(packsDir, dir, "pack.json");
      if (!fs.existsSync(packJson)) continue;
      const pack = JSON.parse(fs.readFileSync(packJson, "utf8")) as {
        nation_code?: string;
        nation?: string;
        name?: string;
      };
      const code = pack.nation_code ?? pack.nation;
      if (!code) continue;
      const resolved = resolveFlagCode(code, pack.name);
      if (!resolved || !AVAILABLE_SVGS.has(resolved)) {
        unresolved.push(`pack:${dir} ${code} -> ${resolved ?? "null"}`);
      }
    }
  }

  assert.deepEqual(unresolved, [], `Unresolved nations in game data: ${unresolved.join(", ")}`);
});

test("unknown or empty codes safely return null", () => {
  assert.equal(resolveFlagCode(""), null);
  assert.equal(resolveFlagCode(null), null);
  assert.equal(resolveFlagCode("ZZZ"), null);
});
