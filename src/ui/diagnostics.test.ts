import test from "node:test";
import assert from "node:assert/strict";
import { describeError } from "./diagnostics";

test("describeError names an Error and keeps the top of its stack", () => {
  const e = new Error("boom");
  const text = describeError(e);
  assert.match(text, /^Error: boom/);
  assert.ok(text.split(" | ").length <= 6);
});

test("describeError handles strings, objects and values JSON cannot write", () => {
  assert.equal(describeError("plain"), "plain");
  assert.equal(describeError({ code: 7 }), '{"code":7}');
  const loop: Record<string, unknown> = {};
  loop.self = loop;
  assert.equal(describeError(loop), "[object Object]");
  assert.equal(describeError(undefined), "undefined");
});
