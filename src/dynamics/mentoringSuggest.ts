import type { DynPlayer, MentoringGroupView } from "./types";

export interface MentoringSuggestion {
  mentor: DynPlayer;
  mentees: DynPlayer[];
  rationale: string;
}

type Unit = "gk" | "def" | "mid" | "fwd";

function positionUnit(pos: string): Unit {
  const p = pos.toUpperCase();
  if (p === "GK") return "gk";
  if (p === "CB" || p === "LB" || p === "RB" || p === "LWB" || p === "RWB") return "def";
  if (p === "ST" || p === "LW" || p === "RW" || p === "CF") return "fwd";
  return "mid";
}

function unitLabel(u: Unit): string {
  switch (u) {
    case "gk":
      return "goalkeeping";
    case "def":
      return "defensive";
    case "mid":
      return "midfield";
    case "fwd":
      return "attacking";
  }
}

function mentorScore(p: DynPlayer): number {
  let score = p.influence;
  if (p.tier === "team_leader") score += 45;
  else if (p.tier === "highly_influential") score += 28;
  else if (p.tier === "influential") score += 12;
  if (p.captain) score += 18;
  if (p.age >= 28) score += 10;
  if (p.happiness >= 0) score += 8;
  else if (p.happiness <= -20) score -= 25;
  return score;
}

/**
 * Recommends an optimal senior mentor + 1–3 unmentored younger squadmates based on
 * dressing-room hierarchy, positional unit match, age gap, and fringe integration.
 */
export function suggestMentoringGroup(
  players: DynPlayer[],
  activeGroups: MentoringGroupView[] = [],
): MentoringSuggestion | null {
  const usedMentors = new Set(activeGroups.map((g) => g.mentor_id));
  const usedMentees = new Set(activeGroups.flatMap((g) => g.mentees.map(([id]) => id)));

  const eligibleMentors = players
    .filter(
      (p) =>
        !usedMentors.has(p.id) &&
        !usedMentees.has(p.id) &&
        (p.age >= 24 || p.tier === "team_leader" || p.tier === "highly_influential"),
    )
    .sort((a, b) => mentorScore(b) - mentorScore(a) || b.age - a.age || a.name.localeCompare(b.name));

  const eligibleYouths = players.filter(
    (p) => !usedMentees.has(p.id) && !usedMentors.has(p.id) && p.age <= 23,
  );

  if (eligibleMentors.length === 0 || eligibleYouths.length === 0) return null;

  let bestChoice: { mentor: DynPlayer; mentees: DynPlayer[]; total: number; sameUnitCount: number; fringeCount: number } | null = null;

  for (const mentor of eligibleMentors.slice(0, 6)) {
    const mUnit = positionUnit(mentor.position);
    const scoredYouths = eligibleYouths
      .filter((y) => y.id !== mentor.id && y.age <= mentor.age - 2)
      .map((y) => {
        const sameUnit = positionUnit(y.position) === mUnit;
        const isFringe = y.clique === null;
        const ageGap = Math.max(0, mentor.age - y.age);
        const s =
          (sameUnit ? 32 : 0) +
          (isFringe ? 14 : 4) +
          Math.min(18, ageGap * 1.5) +
          (y.age <= 20 ? 10 : 0) +
          (y.happiness < 0 ? 6 : 0);
        return { youth: y, score: s, sameUnit, isFringe };
      })
      .sort((a, b) => b.score - a.score || a.youth.age - b.youth.age);

    if (scoredYouths.length === 0) continue;
    const picked = scoredYouths.slice(0, 3);
    const total = mentorScore(mentor) + picked.reduce((acc, x) => acc + x.score, 0);
    const sameUnitCount = picked.filter((x) => x.sameUnit).length;
    const fringeCount = picked.filter((x) => x.isFringe).length;

    if (!bestChoice || total > bestChoice.total) {
      bestChoice = {
        mentor,
        mentees: picked.map((x) => x.youth),
        total,
        sameUnitCount,
        fringeCount,
      };
    }
  }

  if (!bestChoice) return null;

  const { mentor, mentees, sameUnitCount, fringeCount } = bestChoice;
  const reasons: string[] = [];
  if (mentor.tier === "team_leader") reasons.push("team-leader influence");
  else if (mentor.tier === "highly_influential") reasons.push("senior dressing-room voice");
  if (sameUnitCount > 0) reasons.push(`${unitLabel(positionUnit(mentor.position))} unit fit`);
  if (fringeCount > 0) reasons.push("helps fringe youngsters settle");
  if (reasons.length === 0) reasons.push("strong age & leadership match");

  const menteeNames = mentees.map((m) => m.name).join(", ");
  return {
    mentor,
    mentees,
    rationale: `Suggested ${mentor.name} → ${menteeNames} (${reasons.join(", ")}).`,
  };
}
