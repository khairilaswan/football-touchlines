import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_MANAGER_DOB,
  DEFAULT_MANAGER_GENDER,
  PILLAR_MAX,
  PILLAR_MIN,
  PROFILES_STORAGE_KEY,
  adjustPillar,
  buildBackendProfile,
  createDefaultDna,
  deleteProfileRecord,
  distributePillars,
  listSavedProfiles,
  remainingPoints,
  renameProfileRecord,
  saveProfileRecord,
  suggestDnaForClub,
  totalPointBudget,
  usedPoints,
  type StorageLike,
} from "./managerProfile";

function memoryStorage(): StorageLike {
  const map = new Map<string, string>();
  return {
    getItem: (k) => map.get(k) ?? null,
    setItem: (k, v) => {
      map.set(k, v);
    },
  };
}

test("defaults use 1 January 1985 DOB and Male gender, and suggest realistic club DNA", () => {
  assert.equal(DEFAULT_MANAGER_DOB, "1985-01-01");
  assert.equal(DEFAULT_MANAGER_GENDER, "male");

  assert.deepEqual(suggestDnaForClub(90), { qualification: "pro", pedigree: "international" });
  assert.deepEqual(suggestDnaForClub(62), { qualification: "national", pedigree: "domestic_pro" });
  assert.deepEqual(suggestDnaForClub(35), { qualification: "none", pedigree: "outsider" });
});

test("6 Core Pillars distribution matches budget and clamps +/- adjustments safely", () => {
  const dna = createDefaultDna(75);
  const budget = totalPointBudget(dna.qualification, dna.pedigree);
  assert.equal(usedPoints(dna.pillars), budget);
  assert.equal(remainingPoints(dna), 0);

  // Decrementing frees a point and marks custom archetype
  const dec = adjustPillar(dna, "media", -2);
  assert.equal(dec.archetype, "custom");
  assert.equal(remainingPoints(dec), 2);

  // Incrementing uses freed points and never exceeds budget or PILLAR_MAX
  const inc = adjustPillar(dec, "tactics", 5);
  assert.equal(inc.pillars.tactics, Math.min(PILLAR_MAX, dec.pillars.tactics + 2));
  assert.ok(usedPoints(inc.pillars) <= budget);

  // Tactician preset puts more points into tactics than youth
  const tactician = distributePillars("continental", "domestic_pro", "tactician");
  assert.ok(tactician.tactics > tactician.youth);
  assert.ok(Object.values(tactician).every((v) => v >= PILLAR_MIN && v <= PILLAR_MAX));
});

test("saved profiles support save, load, edit/update, rename, and delete in local storage", () => {
  const storage = memoryStorage();
  assert.deepEqual(listSavedProfiles(storage), []);

  const dna = createDefaultDna(80);
  const baseDraft = {
    first_name: "Jamie",
    last_name: "Vance",
    address_as: "Gaffer",
    birth_date: DEFAULT_MANAGER_DOB,
    gender: "male" as const,
    birth_city: "Leeds",
    birth_country: "England",
    nationality: "England",
    favourite_club_id: 1,
    favourite_club_name: "Chelsea",
    appearance: {
      skin_tone: 3,
      hair_style: "Fade",
      hair_colour: "Dark brown",
      build: "athletic",
      facial_hair: "stubble",
      eyewear: "sunglasses",
      nose_width: 70,
      face_seed: 42,
      photo_data_url: null,
    },
    dna,
  };

  const first = saveProfileRecord({ ...baseDraft, label: "Jamie Vance (Main)" }, storage);
  assert.equal(first.list.length, 1);
  assert.equal(first.saved.label, "Jamie Vance (Main)");

  // Update same profile ID
  const updated = saveProfileRecord({ ...baseDraft, id: first.saved.id, label: "Jamie Vance (Main)", address_as: "Boss" }, storage);
  assert.equal(updated.list.length, 1);
  assert.equal(updated.list[0].address_as, "Boss");

  // Rename
  const renamed = renameProfileRecord(first.saved.id, "Coach Vance", storage);
  assert.equal(renamed[0].label, "Coach Vance");

  // Backend profile mapping stays compatible
  const backend = buildBackendProfile(updated.saved);
  assert.equal(backend.birth_date, "1985-01-01");
  assert.equal(backend.gender, "male");
  assert.equal(backend.background, "ex_pro");
  const { photo_data_url: _, ...look } = baseDraft.appearance;
  assert.deepEqual(backend.look, look);

  // Delete
  const afterDelete = deleteProfileRecord(first.saved.id, storage);
  assert.equal(afterDelete.length, 0);
});

test("profiles from before the appearance editor keep their beard, clothes and glasses", () => {
  const storage = memoryStorage(),
    old = { skin_tone: 3, hair_style: "Fade", hair_colour: "Black", build: "athletic", facial_hair: "full", attire: "knit", glasses: true, face_seed: 42, photo_data_url: null };
  storage.setItem(PROFILES_STORAGE_KEY, JSON.stringify([{ id: "mgr-1", label: "Old", updatedAt: 1, appearance: old }]));
  const [{ appearance }] = listSavedProfiles(storage);
  assert.equal(appearance.facial_hair, "beard");
  assert.equal(appearance.outfit?.top, "jumper");
  assert.equal(appearance.eyewear, "glasses");
  assert.ok(!("attire" in appearance) && !("glasses" in appearance));
});
