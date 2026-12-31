import { expect, test } from "bun:test";
import type { GroundScene } from "../facilities/types";
import { bestHours } from "./BookDialog";

test("a visit to academy training is offered once a day, with a match first and then the ball", () => {
  const hour = (date: string, minute: number, scene: GroundScene) => ({ date, minute, name: scene, scene });
  const hours = [
    hour("2026-07-01", 540, "speed"),
    hour("2026-07-01", 600, "ball"),
    hour("2026-07-01", 840, "match"),
    hour("2026-07-02", 540, "recovery"),
    hour("2026-07-02", 660, "ball"),
    hour("2026-07-04", 540, "recovery"),
    hour("2026-07-04", 600, "endurance"),
  ];
  expect(bestHours(hours)).toEqual([hours[2], hours[4], hours[5]]);
});
