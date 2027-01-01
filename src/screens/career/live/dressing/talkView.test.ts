import { expect, test } from "bun:test";
import { openingTalkView, roomFor, savedTalkView } from "./talkView";

const start = { stadium: "Old Road", home: { club_id: 4 }, away: { club_id: 9 }, visuals: { stadium_id: 77 } } as unknown as Parameters<typeof roomFor>[0];
const view = (level = 4, id: number | undefined = 77, name = "Old Road") =>
  ({ club: "United", stadium: { id, name }, facilities: [{ kind: "locker_room", level, condition: 61 }] }) as unknown as NonNullable<Parameters<typeof roomFor>[2]>;
const info = (id = 4) => ({ id, kit: { primary: "#aa0011", secondary: "#ffffff" } }) as unknown as NonNullable<Parameters<typeof roomFor>[3]>;

test("the room opens by itself only where a graphics card can draw it", () => {
  const never = () => {
    throw new Error("a saved choice needs no look at the graphics card");
  };
  expect(openingTalkView(null, () => false, false)).toBe("room");
  expect(openingTalkView(null, () => true, false)).toBe("text");
  expect(openingTalkView(null, never, true)).toBe("text");
  expect(openingTalkView("room", never, true)).toBe("room");
  expect(openingTalkView("text", never, false)).toBe("text");
  expect(savedTalkView("nonsense")).toBeNull();
});

test("at home in its own ground a team sits in its own room, as good and as worn as it is", () => {
  const room = roomFor(start, 0, view(), info());
  expect(room.club).toBe("United");
  expect(room.primary).toBe("#aa0011");
  expect(room.lots[0].row).toEqual({ kind: "locker_room", level: 4, condition: 61 });
  expect(roomFor(start, 0, view(0), info()).lots[0].row.level).toBe(1);
});

test("anywhere else it gets a plain room without a name", () => {
  const plain = [
    roomFor(start, 1, view(), info(9)),
    // A final in another ground
    roomFor(start, 0, view(4, 12, "Elsewhere"), info()),
    // A national team, or a club that the player no longer runs
    roomFor(start, 0, view(), info(5)),
    roomFor(start, 0, null, info()),
    roomFor(start, 0, view(), null),
  ];
  for (const room of plain) {
    expect(room.club).toBe("");
    expect(room).toBe(plain[0]);
  }
});
