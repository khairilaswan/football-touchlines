import test from "node:test";
import assert from "node:assert/strict";
import {
  addNamedInFull,
  createEmptyIndex,
  findNames,
  indexSlice,
  makeIndex,
  nameKey,
  namesSignature,
  prioritizeNames,
  whoByName,
  words,
  wordsUnicode,
  type NameRef,
} from "./namesCore.ts";

const sampleDirectory: NameRef[] = [
  {
    name: "Adam Smith",
    kind: "player",
    id: 10,
    detail: "striker at Swindon FC",
    aliases: ["Adam", "Smith", "A Smith"],
    code: null,
    local: true,
  },
  {
    name: "Xabi Alonso",
    kind: "staff",
    id: 20,
    detail: "head coach at Bayer Leverkusen",
    aliases: ["Xabi", "Alonso", "X Alonso"],
    code: null,
    local: false,
  },
  {
    name: "José María Giménez",
    kind: "player",
    id: 30,
    detail: "centre-back at Atletico",
    aliases: ["José", "Giménez", "J Giménez"],
    code: null,
    local: false,
  },
  {
    name: "Swindon FC",
    kind: "club",
    id: 1,
    detail: "League One · Swindon",
    aliases: ["Swindon", "The Robins", "Robins"],
    code: "SWI",
    local: true,
  },
  {
    name: "England",
    kind: "nation",
    id: 0,
    detail: "Nation",
    aliases: [],
    code: "ENG",
    local: true,
  },
];

test("ASCII fast tokenizer matches Unicode tokenizer on tricky inputs", () => {
  const cases = [
    "Adam Smith",
    "O'Connor's",
    "Jean-Luc Picard",
    "'Quoted' -leading trailing-",
    "a--b  c''d",
    "X. Alonso plays for FC 04!",
    "A-B-C's 1904",
    "Hello, world? Yes: no; (ok).",
    "",
    "   --- '''   ",
  ];
  for (const s of cases) {
    assert.deepEqual(words(s), wordsUnicode(s), `mismatch for: ${JSON.stringify(s)}`);
  }
});

test("Unicode tokenizer strips diacritics and matches accented names", () => {
  const index = makeIndex(sampleDirectory);
  const matches = findNames(index.root, "Jose Maria Gimenez won every header.");
  assert.equal(matches.length, 1);
  assert.equal(matches[0].info.id, 30);
});

test("findNames handles possessives, initial dots, club codes, and lonely-word disambiguation", () => {
  const index = makeIndex(sampleDirectory);
  const matches = findNames(index.root, "X. Alonso praised Adam Smith's finish for SWI and England.");
  assert.deepEqual(
    matches.map((m) => ({ id: m.info.id, kind: m.info.kind, text: "X. Alonso praised Adam Smith's finish for SWI and England.".slice(m.start, m.end) })),
    [
      { id: 20, kind: "staff", text: "X. Alonso" },
      { id: 10, kind: "player", text: "Adam Smith" },
      { id: 1, kind: "club", text: "SWI" },
      { id: 0, kind: "nation", text: "England" },
    ],
  );

  // Local player's surname resolves alone; remote player's surname does not unless preferred
  const localOnly = findNames(index.root, "Smith scored while Alonso watched.");
  assert.deepEqual(localOnly.map((m) => m.info.id), [10]);

  const preferred = addNamedInFull(index, new Set(), ["Xabi Alonso spoke after the match."]);
  assert.ok(preferred.has(nameKey("staff", 20)));
  const withPref = findNames(index.root, "Alonso looked pleased.", preferred);
  assert.deepEqual(withPref.map((m) => m.info.id), [20]);
});

test("whoByName resolves person speakers and rejects clubs", () => {
  const index = makeIndex(sampleDirectory);
  assert.deepEqual(whoByName(index, "Xabi Alonso · Press"), { kind: "staff", id: 20 });
  assert.equal(whoByName(index, "Swindon FC"), null);
  assert.equal(whoByName(index, ""), null);
});

test("chunked indexSlice builds an identical index to synchronous makeIndex", () => {
  const big: NameRef[] = [...sampleDirectory];
  for (let i = 0; i < 300; i++) {
    big.push({
      name: `Player${i} Surname${i}`,
      kind: "player",
      id: 1000 + i,
      detail: "midfielder",
      aliases: [`Player${i}`, `Surname${i}`],
      code: null,
      local: i === 0,
    });
  }
  const ordered = prioritizeNames(big);
  assert.ok(ordered[0].local || ordered[0].kind === "club" || ordered[0].kind === "nation");

  const chunked = createEmptyIndex();
  let cursor = 0;
  let fakeClock = 0;
  let slices = 0;
  while (cursor < ordered.length) {
    const res = indexSlice(chunked, ordered, cursor, 1, () => (fakeClock += 0.5));
    cursor = res.cursor;
    slices++;
  }
  assert.ok(slices > 1, "should split across multiple slices when budget is exceeded");
  assert.equal(chunked.targets.size, big.length);

  const sync = makeIndex(big);
  const probe = "X. Alonso met Player150 Surname150 and Adam Smith at Swindon FC.";
  assert.deepEqual(
    findNames(chunked.root, probe).map((m) => m.info.id),
    findNames(sync.root, probe).map((m) => m.info.id),
  );
});

test("namesSignature is stable for identical directories and changes on roster edits", () => {
  const sig1 = namesSignature(sampleDirectory);
  const sig2 = namesSignature(sampleDirectory.map((n) => ({ ...n, aliases: [...n.aliases] })));
  assert.equal(sig1, sig2);

  const mutated = [...sampleDirectory, { ...sampleDirectory[0], id: 999, name: "New Signing" }];
  assert.notEqual(sig1, namesSignature(mutated));
});
