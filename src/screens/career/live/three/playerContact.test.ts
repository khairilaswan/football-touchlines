import assert from "node:assert/strict";
import test from "node:test";
import { sampleMatch } from "../matchFrame";
import { PlayerContacts } from "./playerContact";

function pair(gap: number, state = 1) {
  const pitch = { frame_len: 47, pitch_length: 105, pitch_width: 68, fps: 10, slot_players: Array.from({ length: 22 }, (_, i) => i + 1) };
  const data = new Int16Array(47).fill(-1);
  data.set([350, 300, 0]);
  data.set([350, 300], 3 + 2 * 3);
  data.set([350 + 10 * gap, 300], 3 + 2 * 16);
  return sampleMatch(pitch, data, [], [], 0, { ball_state: new Uint8Array([state]), motion: new Uint8Array(66) })!;
}

const free = () => false;
const ordinary = () => undefined;
const size = (i: number) => ({ weight_kg: i === 3 ? 90 : 60, shoulder_width: i === 3 ? 70 : 50 });

test("both opponents carry a share of contact and the lighter runner gives more ground", () => {
  const contacts = new PlayerContacts();
  const f = pair(0.4);
  const p = f.coords[3]!, q = f.coords[16]!;
  // A slow squeeze with no crossing lane.
  p.vx = 0.5;
  q.vx = -0.6;
  const tracks = structuredClone(f.coords);
  contacts.solve(f, free, size);
  const a = contacts.bodies[3], b = contacts.bodies[16];
  assert.ok(a.x < 0 && b.x > -a.x);
  assert.ok(Math.abs(90 * a.x + 60 * b.x) < 1e-6);
  assert.ok(a.nx > 0.9 && a.nx === -b.nx);
  assert.ok(b.impact > a.impact && a.impact > 0);
  assert.equal(a.high, 0);
  assert.deepEqual(f.coords, tracks);
  assert.equal(f.carrierIdx, -1);
  assert.equal(f.moves.length, 0);
  f.bz = 2;
  p.vx = -1;
  q.vx = 1;
  contacts.solve(f, free, size);
  assert.equal(a.impact, 0);
  assert.ok(a.high > 0.95 && b.high > 0.95);
});

test("a carrier or a pending ball contact reserves their own spot", () => {
  const contacts = new PlayerContacts();
  const a = contacts.bodies[3], b = contacts.bodies[16];
  contacts.solve(pair(0.4, 4 << 3), free, ordinary);
  assert.equal(a.x, 0);
  assert.ok(b.x > 0.2 && a.load > 0);
  const f = pair(0.4);
  f.moves.push({ slot: 16, frame: 1, kind: "header", contact: [3540, 3000, 186] });
  contacts.solve(f, free, ordinary);
  assert.ok(a.x < -0.2);
  assert.equal(b.x, 0);
  assert.equal(f.moves.length, 1);
});

test("a head-on crossing opens one consistent lane without reversing the runners", () => {
  const contacts = new PlayerContacts();
  for (const gap of [1.2, 0.6, 0.1, 0, -0.1, -0.3]) {
    const f = pair(gap);
    f.coords[3]!.vx = 5;
    f.coords[16]!.vx = -5;
    contacts.solve(f, free, ordinary);
    const a = contacts.bodies[3], b = contacts.bodies[16];
    assert.equal(a.x, 0);
    assert.ok(a.z < -0.14 && b.z === -a.z);
    assert.ok(Math.abs(a.z) <= 0.35);
  }
});

test("opposing pressures cancel in a crowd and overlapping tracks have finite, bounded corrections", () => {
  const f = pair(0.2);
  const contacts = new PlayerContacts();
  f.coords[17] = { ...f.coords[16]!, xm: 34.8 };
  contacts.solve(f, free, ordinary);
  const a = contacts.bodies[3];
  assert.ok(Math.abs(a.x) < 1e-6 && Math.abs(a.nx) < 1e-6);
  assert.equal(a.load, 1);
  for (let i = 12; i < 22; i++) f.coords[i] = { ...f.coords[16]!, xm: 35 };
  contacts.solve(f, free, ordinary);
  assert.ok(Math.hypot(a.x, a.z) <= 0.350001 && Math.hypot(a.nx, a.nz) <= 1.000001);
});

test("an old duel cannot leak into a restart, gesture, fall, keeper or teammate", () => {
  const contacts = new PlayerContacts();
  for (const kind of ["dead", "tackle", "contact", "gesture", "keeper", "teammate", "absent", "distant"]) {
    contacts.solve(pair(0.4), free, ordinary);
    const f = pair(kind === "distant" ? 3 : 0.4, kind === "dead" ? 2 : 1);
    if (kind === "tackle" || kind === "contact") f.moves.push({ slot: 16, frame: 0, kind, opponent: 3 });
    if (kind === "keeper" || kind === "teammate" || kind === "absent") {
      if (kind === "keeper") f.coords[11] = { ...f.coords[16]!, gk: true };
      if (kind === "teammate") f.coords[4] = { ...f.coords[16]!, team: 0 };
      f.coords[16] = null;
    }
    contacts.solve(f, i => kind === "gesture" && i === 16, ordinary);
    for (const b of contacts.bodies) {
      assert.equal(b.load, 0, kind);
      assert.equal(Math.hypot(b.x, b.z), 0, kind);
    }
  }
});
