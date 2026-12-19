import test from "node:test";
import assert from "node:assert/strict";
import {
  buildVipPhoneMessage,
  detectNewVipArrivals,
  dismissVipArrival,
  formatVipAlertCopy,
  isSignificantVip,
  isVipArrivalDismissed,
  reportVipArrivals,
  resetVipAlertState,
  subscribeVipArrival,
} from "./vipAlerts";
import type { VipArrival } from "./types";

const SAMPLE_OWNER_ARRIVAL: VipArrival = {
  id: "owner:1@training_ground",
  who: { kind: "owner", id: 1 },
  name: "Todd Boehly",
  role: "Club owner",
  place: "training_ground",
  place_title: "Training ground",
  doing: "Watching training closely",
  minute: 9 * 60 + 30,
  clock: "09:30",
  same_place: true,
  headline: "Todd Boehly (Club owner) has arrived at the training ground — Watching training closely.",
  phone_sender: "Sebastián Parrilla (Assistant Manager)",
};

test("isSignificantVip flags club owners on campus, visiting board VIPs, and agents while ignoring routine staff", () => {
  assert.equal(isSignificantVip({ kind: "owner", id: 1 }, "Club owner", "training_ground"), true);
  assert.equal(isSignificantVip({ kind: "owner", id: 1 }, "Club owner", "office"), true);
  assert.equal(isSignificantVip({ kind: "owner", id: 1 }, "Club owner", "town"), false);
  assert.equal(isSignificantVip({ kind: "staff", id: 2 }, "Vice-Chairman", "training_ground"), true);
  assert.equal(isSignificantVip({ kind: "staff", id: 3 }, "First-team coach", "training_ground"), false);
  assert.equal(isSignificantVip({ kind: "agent", id: 4 }, "Player Agent", "office"), true);
  assert.equal(isSignificantVip({ kind: "player", id: 5 }, "Midfielder", "training_ground"), false);
});

test("detectNewVipArrivals deduplicates arrivals and reportVipArrivals emits once per arrival id", () => {
  resetVipAlertState();
  const seen = new Set<string>();
  assert.equal(detectNewVipArrivals(seen, [SAMPLE_OWNER_ARRIVAL]).length, 1);
  seen.add(SAMPLE_OWNER_ARRIVAL.id);
  assert.equal(detectNewVipArrivals(seen, [SAMPLE_OWNER_ARRIVAL]).length, 0);

  const received: VipArrival[] = [];
  const unsub = subscribeVipArrival((a) => received.push(a));
  reportVipArrivals([SAMPLE_OWNER_ARRIVAL]);
  reportVipArrivals([SAMPLE_OWNER_ARRIVAL]);
  unsub();

  assert.equal(received.length, 1);
  assert.equal(received[0].name, "Todd Boehly");

  assert.equal(isVipArrivalDismissed(SAMPLE_OWNER_ARRIVAL.id), false);
  dismissVipArrival(SAMPLE_OWNER_ARRIVAL.id);
  assert.equal(isVipArrivalDismissed(SAMPLE_OWNER_ARRIVAL.id), true);
});

test("formatVipAlertCopy and buildVipPhoneMessage adapt CTA and copy for same-place vs remote arrivals", () => {
  const hereCopy = formatVipAlertCopy(SAMPLE_OWNER_ARRIVAL);
  assert.equal(hereCopy.primaryActionLabel, "Talk to Todd");
  assert.match(buildVipPhoneMessage(SAMPLE_OWNER_ARRIVAL), /just arrived at the training ground/i);

  const remoteArrival: VipArrival = { ...SAMPLE_OWNER_ARRIVAL, same_place: false };
  const remoteCopy = formatVipAlertCopy(remoteArrival);
  assert.equal(remoteCopy.primaryActionLabel, "Go to Training ground");
  assert.match(buildVipPhoneMessage(remoteArrival), /heading over to greet them/i);
});

test("date-scoped VIP arrival IDs allow the same VIP to trigger a fresh alert on a new day", () => {
  resetVipAlertState();
  const received: VipArrival[] = [];
  const unsub = subscribeVipArrival((a) => received.push(a));

  const monday: VipArrival = {
    ...SAMPLE_OWNER_ARRIVAL,
    id: "2026-07-06|owner:1@office",
    place: "office",
    place_title: "Club office",
    doing: "Visiting the club office",
    phone_sender_who: { kind: "staff", id: 102 },
  };
  const thursday: VipArrival = {
    ...monday,
    id: "2026-07-09|owner:1@office",
  };

  reportVipArrivals([monday]);
  reportVipArrivals([monday]); // duplicate same day -> ignored
  reportVipArrivals([thursday]); // new date -> emitted again
  unsub();

  assert.equal(received.length, 2);
  assert.equal(received[0].id, "2026-07-06|owner:1@office");
  assert.equal(received[1].id, "2026-07-09|owner:1@office");
  assert.deepEqual(received[1].phone_sender_who, { kind: "staff", id: 102 });
});

