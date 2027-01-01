import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import test from "node:test";
import * as T from "three";
import { daylight } from "./daylight";
import { lights } from "./lighting";
import { presets } from "./quality";
import {
  applyCutaways,
  applyEmissiveProfile,
  applyShadowFlags,
  decodeSeatsBin,
  letteringWords,
  lookUp,
  rightTown,
  slugifyStadiumName,
  validateStadiumMeta,
  type StadiumMeta,
} from "./stadiumModel";

const REPO_ROOT = path.resolve(import.meta.dirname, "../../../../..");
const STADIUMS = ["stamford-bridge", "old-trafford", "emirates-stadium", "anfield", "etihad-stadium", "nou-camp", "santiago-bernabeu", "allianz-stadium", "san-siro", "allianz-arena", "signal-iduna-park", "parc-des-princes", "metropolitano", "tottenham-hotspur-stadium", "st-james-park", "elland-road", "hill-dickinson-stadium"] as const;

function readBundle(slug: string) {
  const dir = path.join(REPO_ROOT, "assets", "stadiums", slug);
  const rawMeta = JSON.parse(readFileSync(path.join(dir, "meta.json"), "utf8"));
  const seatsBuf = readFileSync(path.join(dir, "seats.bin"));
  const ab = seatsBuf.buffer.slice(seatsBuf.byteOffset, seatsBuf.byteOffset + seatsBuf.byteLength);
  return { rawMeta, seatsBuf: ab };
}

test("slugifyStadiumName folds accents, spaces, and punctuation", () => {
  assert.equal(slugifyStadiumName("Old Trafford"), "old-trafford");
  assert.equal(slugifyStadiumName("  Stamford Bridge  "), "stamford-bridge");
  assert.equal(slugifyStadiumName("Emirates Stadium"), "emirates-stadium");
  assert.equal(slugifyStadiumName("Estádio da Luz"), "estadio-da-luz");
});

test("every bundled ground has overlapping floodlights across both goals, touchlines and midfield", () => {
  const day = daylight({ visuals: { kickoff: 1200 } }, "clear");
  const renderer = { capabilities: { maxTextureSize: 4096 }, extensions: { has: () => false } } as unknown as T.WebGLRenderer;
  for (const slug of STADIUMS) {
    const meta = validateStadiumMeta(readBundle(slug).rawMeta)!;
    const { length: L, width: W } = meta.pitch;
    const points = meta.lighting!.floodlights!.map(([x, y, z]): [number, number, number] => [x + L / 2, y, z + W / 2]);
    const scene = new T.Scene();
    const rig = lights(scene, L, W, day, "clear", presets.high, renderer, points);
    const banks = scene.children.filter((o): o is T.SpotLight => o instanceof T.SpotLight);
    assert.equal(banks.length, 4);
    assert.ok(rig.state.places.every((p) => points.includes(p)), slug);
    const samples: number[] = [];
    for (let i = 0; i <= 10; i++) for (let j = 0; j <= 8; j++) {
      const ground = new T.Vector3(i * L / 10, 0, j * W / 8);
      // Three's cone attenuation times the projected area of level grass.
      const values = banks.map((lamp) => {
        const ray = lamp.position.clone().sub(ground).normalize();
        const axis = lamp.position.clone().sub(lamp.target.position).normalize();
        const cone = T.MathUtils.smoothstep(ray.dot(axis), Math.cos(lamp.angle), Math.cos(lamp.angle * (1 - lamp.penumbra)));
        return lamp.intensity * cone * ray.y;
      });
      assert.ok(values.filter((v) => v > 0.1).length >= 2, slug);
      samples.push(values.reduce((a, b) => a + b));
    }
    const mean = samples.reduce((a, b) => a + b) / samples.length;
    assert.ok(mean > 2 && mean < 2.65, `${slug} mean ${mean}`);
    assert.ok(Math.min(...samples) / mean > 0.7, `${slug} minimum ${Math.min(...samples) / mean}`);
    assert.ok(Math.max(...samples) / mean < 1.4, `${slug} maximum ${Math.max(...samples) / mean}`);
  }
});

test("all bundled stadium meta.json files validate against fsw.stadium.v1", () => {
  for (const slug of STADIUMS) {
    const { rawMeta } = readBundle(slug);
    const meta = validateStadiumMeta(rawMeta);
    assert.ok(meta, `${slug}: meta.json failed validation`);
    assert.equal(meta.slug, slug);
    assert.equal(meta.assets.model, "model.glb");
    assert.equal(meta.assets.lod_low, "lod_low.glb");
    assert.equal(meta.assets.seats, "seats.bin");
    assert.ok((meta.surfaces?.scoreboards?.length ?? 0) >= 2, `${slug}: expected >=2 scoreboard hooks`);
    assert.ok((meta.surfaces?.led_boards?.length ?? 0) >= 1, `${slug}: expected >=1 LED hook`);
    assert.ok((meta.lighting?.floodlights?.length ?? 0) >= 4, `${slug}: expected >=4 floodlight coordinates`);
    assert.ok(meta.cutaways?.groups?.near_roof?.length, `${slug}: missing near_roof cutaway`);
    assert.ok(meta.cutaways?.groups?.far_roof?.length, `${slug}: missing far_roof cutaway`);
  }

  // Malformed manifests are cleanly rejected
  assert.equal(validateStadiumMeta(null), null);
  assert.equal(validateStadiumMeta({ schema: "wrong.v1", slug: "foo", name: "Foo" }), null);
  assert.equal(validateStadiumMeta({ schema: "fsw.stadium.v1", slug: "../evil", name: "Evil", assets: { model: "m.glb" }, pitch: { length: 105, width: 68 } }), null);
  assert.equal(validateStadiumMeta({ schema: "fsw.stadium.v1", slug: "bad-pitch", name: "Bad", assets: { model: "m.glb" }, pitch: { length: 10, width: 10 } }), null);
});

test("a name that two grounds share goes to the one in the right town", () => {
  const turin = validateStadiumMeta(readBundle("allianz-stadium").rawMeta)!;
  const at = (town?: string, asset?: string) => lookUp({ name: "Allianz Stadium", town, asset });
  assert.equal(rightTown(turin, at("Turin")), true);
  assert.equal(rightTown(turin, at("Sydney")), false);
  // Older replays don't say where they were played.
  assert.equal(rightTown(turin, at()), true);
  // A ground picked by hand stays picked.
  assert.equal(rightTown(turin, at("Sydney", "allianz-stadium")), true);
  assert.equal(rightTown(validateStadiumMeta(readBundle("anfield").rawMeta)!, at("Sydney")), true);
});

/** The parts a bundle's model file names, read without a graphics card. */
function modelParts(slug: string, file: string) {
  const glb = readFileSync(path.join(REPO_ROOT, "assets", "stadiums", slug, file));
  const json = JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)).toString("utf8"));
  return {
    nodes: new Set<string>(json.nodes.map((n: { name?: string }) => n.name)),
    materials: new Set<string>(json.materials.map((m: { name?: string }) => m.name)),
  };
}

test("every part that a stadium's meta.json names is in both of its models", () => {
  for (const slug of STADIUMS) {
    const meta = validateStadiumMeta(readBundle(slug).rawMeta)!;
    for (const file of ["model.glb", "lod_low.glb"]) {
      const { nodes, materials } = modelParts(slug, file);
      const surfaces = meta.surfaces!;
      const wanted = [...surfaces.scoreboards!, ...surfaces.led_boards!, ...(surfaces.lettering ?? [])].map((entry) => entry.node);
      // The light model may leave the streets out.
      const roofs = Object.entries(meta.cutaways!.groups!).filter(([group]) => group !== "exterior_site" || file === "model.glb");
      for (const node of [...wanted, ...roofs.flatMap(([, names]) => names)]) assert.ok(nodes.has(node), `${slug}/${file}: no ${node}`);
      assert.ok(materials.has("Floodlight_Emissive"), `${slug}/${file}: no floodlights`);
    }
  }
});

test("stands and signs spell the game's own names", () => {
  const club = { name: "Riverton City", short_name: "riv" };
  assert.equal(letteringWords("club_code", club, "The Meadow"), "RIV");
  assert.equal(letteringWords("club_code", { name: "Riverton City", short_name: "Riverton & C" }, ""), "RIV");
  assert.equal(letteringWords("club_code", { name: "Riverton City", short_name: "" }, ""), "RCI");
  assert.equal(letteringWords("club_last_word", club, "The Meadow"), "CITY");
  assert.equal(letteringWords("club", club, "The Meadow"), "RIVERTON CITY");
  assert.equal(letteringWords("stadium", club, "The Meadow"), "THE MEADOW");
  assert.equal(letteringWords("stadium_first_word", club, "Meadow Park"), "MEADOW");
  assert.equal(letteringWords("stadium", club, ""), "RIVERTON CITY");
});

test("all bundled seats.bin files decode cleanly with dynamic attendance, away allocation, and pitch/dugout clearance", () => {
  const pos = new T.Vector3();
  for (const slug of STADIUMS) {
    const { rawMeta, seatsBuf } = readBundle(slug);
    const meta = validateStadiumMeta(rawMeta)!;
    const L = 105;
    const W = 68;

    const full = decodeSeatsBin(seatsBuf, {
      L,
      W,
      seed: 101,
      occupancy: 1.0,
      awayShare: 0.08,
      budgetRows: 6,
      night: false,
    });
    assert.equal(full.totalSeats, meta.seats!.count, `${slug}: seat count mismatch`);
    assert.equal(full.occupiedSeats, full.totalSeats, `${slug}: 100% occupancy should fill all seats`);
    assert.ok(full.awaySeats > 200, `${slug}: expected away allocation seats`);
    const nearCount = full.sections.reduce((acc, s) => acc + s.matrices.length, 0);
    assert.ok(nearCount > 500 && full.far.matrices.length > nearCount, `${slug}: expected both near and far crowd tiers`);

    // Verify every decoded spectator sits outside pitch interior and clear of +Z dugouts
    for (const group of [full.far, ...full.sections]) {
      assert.equal(group.data.length, group.matrices.length * 4);
      for (const mat of group.matrices) {
        pos.setFromMatrixPosition(mat);
        // The seat table stores tread heights to the centimetre. The sole
        // must stay on that grid regardless of this supporter's build.
        const soleCm = (pos.y - 0.417 * mat.elements[5]) * 100;
        assert.ok(Math.abs(soleCm - Math.round(soleCm)) < 1e-5);
        const insidePitch = pos.x > 1.5 && pos.x < L - 1.5 && pos.z > 1.5 && pos.z < W - 1.5;
        assert.ok(!insidePitch, `${slug}: spectator placed inside pitch at (${pos.x.toFixed(1)}, ${pos.z.toFixed(1)})`);
      }
    }

    // Half occupancy leaves ~half the seats empty (deterministically)
    const half = decodeSeatsBin(seatsBuf, {
      L,
      W,
      seed: 101,
      occupancy: 0.5,
      awayShare: 0.08,
      budgetRows: 6,
      night: false,
    });
    assert.ok(half.occupiedSeats > full.totalSeats * 0.45 && half.occupiedSeats < full.totalSeats * 0.55);

    // Larger cup away share spills into away overflow seats
    const cup = decodeSeatsBin(seatsBuf, {
      L,
      W,
      seed: 101,
      occupancy: 1.0,
      awayShare: 0.2,
      budgetRows: 6,
      night: false,
    });
    assert.ok(cup.awaySeats > full.awaySeats, `${slug}: cup awayShare should spill into overflow seats`);
  }

  // Corrupt magic / truncated buffer must fail cleanly
  const bad = new ArrayBuffer(16);
  assert.throws(() => decodeSeatsBin(bad, { L: 105, W: 68, seed: 1, occupancy: 1, awayShare: 0.1, budgetRows: 4, night: false }));
});

test("cutaway rules hide only occluding roofs per camera angle and restore all roofs for scenic/POV angles", () => {
  const { rawMeta } = readBundle("old-trafford");
  const meta = validateStadiumMeta(rawMeta) as StadiumMeta;
  const root = new T.Group();
  const near = new T.Group();
  near.name = "Cutaway_Near_Roof";
  const far = new T.Group();
  far.name = "Cutaway_Far_Roof";
  const left = new T.Group();
  left.name = "Cutaway_Left_Roof";
  const right = new T.Group();
  right.name = "Cutaway_Right_Roof";
  root.add(near, far, left, right);

  applyCutaways(root, meta, "broadcast");
  assert.equal(near.visible, false);
  assert.equal(far.visible, true);
  assert.equal(left.visible, true);
  assert.equal(right.visible, true);

  applyCutaways(root, meta, "coOp");
  assert.equal(near.visible, false);
  assert.equal(far.visible, true);

  applyCutaways(root, meta, "reverseBroadcast");
  assert.equal(near.visible, true);
  assert.equal(far.visible, false);

  applyCutaways(root, meta, "aerial");
  assert.equal(near.visible, false);
  assert.equal(far.visible, false);
  assert.equal(left.visible, false);
  assert.equal(right.visible, false);

  for (const fullRoofAngle of ["stadium_pan", "touchline", "managerPov", "dugoutSeat", "helicopter", "crowd", "procession"] as const) {
    applyCutaways(root, meta, fullRoofAngle);
    assert.equal(near.visible, true, `${fullRoofAngle} should show near_roof`);
    assert.equal(far.visible, true, `${fullRoofAngle} should show far_roof`);
    assert.equal(left.visible, true, `${fullRoofAngle} should show left_roof`);
    assert.equal(right.visible, true, `${fullRoofAngle} should show right_roof`);
  }
});

test("emissive and shadow profiles adjust cleanly between daylight and floodlit night", () => {
  const { rawMeta } = readBundle("stamford-bridge");
  const meta = validateStadiumMeta(rawMeta)!;
  const root = new T.Group();

  const lampMat = new T.MeshStandardMaterial({ name: "Floodlight_Emissive", emissive: 0xffffff, emissiveIntensity: 1 });
  const polyMat = new T.MeshStandardMaterial({ name: "Roof_Polycarb" });
  const solidMat = new T.MeshStandardMaterial({ name: "Roof_White_Deck" });

  const farRoof = new T.Group();
  farRoof.name = "Cutaway_Far_Roof";
  const lampMesh = new T.Mesh(new T.BoxGeometry(1, 1, 1), lampMat);
  const polyMesh = new T.Mesh(new T.BoxGeometry(1, 1, 1), polyMat);
  const deckMesh = new T.Mesh(new T.BoxGeometry(1, 1, 1), solidMat);
  farRoof.add(lampMesh, polyMesh, deckMesh);
  root.add(farRoof);

  applyEmissiveProfile(root, meta, false);
  assert.equal(lampMat.emissiveIntensity, 0.12);
  applyEmissiveProfile(root, meta, true);
  assert.equal(lampMat.emissiveIntensity, 4.5);

  applyShadowFlags(root, meta, false, true);
  assert.equal(deckMesh.castShadow, true);
  assert.equal(polyMesh.castShadow, false);
  assert.equal(lampMesh.castShadow, false);

  applyShadowFlags(root, meta, true, true);
  assert.equal(deckMesh.castShadow, false, "Roofs should not cast shadows blocking night key light");
});
