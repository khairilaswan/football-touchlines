import type { GroundPlayer, GroundSession, GroundTask, Practice, TrainingGroundView } from "../types";
import type { Programme, Role } from "./drills";
import type { Person, Show } from "./squad";

/** Each session with the ball begins with the warm-up. */
const programmes: Partial<Record<GroundSession["scene"], Programme>> = {
  ball: "warm_up",
  match: "warm_up",
  endurance: "endurance",
  speed: "speed",
  recovery: "recovery",
};

/** How tired somebody looks: 0 fresh, 1 worn out. */
export function tiredness({ player, freshness }: GroundPlayer) {
  const legs = Math.min(1, Math.max(0, (0.92 - player.condition) / 0.42));
  return Math.min(1, legs + (freshness === "jaded" ? 0.4 : freshness === "tiring" ? 0.15 : 0));
}

/** The session to open with: the one that is on at `minute`, else the next one on the pitch, or in the `gym` too, else the first one of the day. */
export function onNow({ sessions, minute: now }: TrainingGroundView, minute = now, gym = false) {
  const open = sessions.filter((s) => programmes[s.scene] || (gym && s.scene === "gym"));
  return open.find((s) => minute < s.start + 60) ?? open[0] ?? sessions[0];
}

const leads: TrainingGroundView["staff"][number]["station"][] = ["manager", "assistant", "coach"];

/** Who is on the training ground in a session, and what they do. Null when the pitch is empty. */
export function showOf(ground: TrainingGroundView, session: GroundSession, practice?: Practice): Show | null {
  const programme = programmes[session.scene];
  if (!programme) return null;
  const playing = new Set(practice?.replay.slot_players);
  // In a recovery session, light work is what the group does, and extra work what the others do.
  const group: GroundTask = session.scene === "recovery" ? "recover" : "train";
  const people = ground.players.flatMap((p, i): Person[] => {
    const [task] = session.tasks[i];
    if (task === "away" || playing.has(p.player.id)) return [];
    const role: Role = task === "physio" ? "hurt" : task !== group ? "light" : practice ? "watch" : "squad";
    const wears = role === "hurt" || role === "light" ? "tracksuit" : p.player.natural_position === "GK" ? "keeper" : "shirt";
    return [{ id: p.player.id, player: p.player, look: p.look, role, wears, tired: tiredness(p), mood: p.mood }];
  });
  const hurt = people.some((p) => p.role === "hurt");
  const staff = ground.staff
    .filter((s) => (s.station === "physio" ? hurt : leads.includes(s.station)))
    .sort((a, b) => leads.indexOf(a.station) - leads.indexOf(b.station))
    .map((s): Person => ({ id: -1000 - s.id, look: s.look, role: s.station === "physio" ? "physio" : "coach", wears: "staff", tired: 0, mood: 0 }));
  const coaches = staff.filter((s) => s.role === "coach").slice(0, 4),
    // The youngest coach has the whistle. The first one watches.
    referee = practice && coaches.length > 1 ? coaches.pop() : undefined;
  return {
    programme: practice ? "beside" : programme,
    people: [...people, ...coaches, ...staff.filter((s) => s.role === "physio").slice(0, 2)],
    practice,
    referee,
  };
}
