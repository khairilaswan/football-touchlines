import test from "node:test";
import assert from "node:assert/strict";
import { cleanAssistantReply } from "./cleanReply";

test("cleanAssistantReply strips trailing leaked JSON envelope and stray quote", () => {
  const leaked =
    'Khairil Aswan is the manager. He\'s in the office today preparing for the team meeting."\n\n{"reply": "\\"Khairil Aswan is the manager. He\'s in the office today preparing for the team meeting.\\"", "command": null, "remember": null, "forget": null}';
  assert.equal(
    cleanAssistantReply(leaked),
    "Khairil Aswan is the manager. He's in the office today preparing for the team meeting.",
  );
});

test("cleanAssistantReply unwraps pure nested JSON reply objects", () => {
  const nested = '{"reply": "\\"You are the manager, boss.\\"", "command": null, "remember": null, "forget": null}';
  assert.equal(cleanAssistantReply(nested), "You are the manager, boss.");
});

test("cleanAssistantReply preserves legitimate quoted speech inside normal replies", () => {
  const normal = 'He said "we need to press higher" after the session.';
  assert.equal(cleanAssistantReply(normal), normal);
});
