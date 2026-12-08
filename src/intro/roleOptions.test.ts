import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_EARLY_ACCESS_ROLE,
  EARLY_ACCESS_ROLES,
  isRoleAvailable,
  roleToSeat,
  selectRole,
} from "./roleOptions";

test("only Manager is available during Early Access while Owner and Owner and manager are locked", () => {
  assert.equal(DEFAULT_EARLY_ACCESS_ROLE, "manager");
  assert.equal(isRoleAvailable("manager"), true);
  assert.equal(isRoleAvailable("owner"), false);
  assert.equal(isRoleAvailable("both"), false);
  assert.equal(isRoleAvailable("director"), false);
  assert.equal(isRoleAvailable("footballer"), false);

  const manager = EARLY_ACCESS_ROLES.find((r) => r.key === "manager");
  const owner = EARLY_ACCESS_ROLES.find((r) => r.key === "owner");
  const both = EARLY_ACCESS_ROLES.find((r) => r.key === "both");

  assert.equal(manager?.available, true);
  assert.equal(owner?.available, false);
  assert.equal(both?.available, false);
  assert.ok(owner?.badge);
  assert.ok(both?.badge);
});

test("selectRole prevents selecting locked roles and always resolves to Manager", () => {
  assert.equal(selectRole("manager", "owner"), "manager");
  assert.equal(selectRole("manager", "both"), "manager");
  assert.equal(selectRole("owner", "both"), "manager");
  assert.equal(selectRole("manager", "manager"), "manager");
});

test("roleToSeat produces a manager-only seat during Early Access", () => {
  assert.deepEqual(roleToSeat("manager"), { owner: false, manager: true });
  assert.deepEqual(roleToSeat("owner"), { owner: false, manager: true });
  assert.deepEqual(roleToSeat("both"), { owner: false, manager: true });
});
