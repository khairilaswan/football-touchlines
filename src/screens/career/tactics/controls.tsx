import type { Advanced, Id, Instructions, PlayerInstructions, Position, RoleEntry, SlotPlan } from "../../../types";
import { applyPlayerInstructionChange, applyTeamInstructionChange } from "./instructionConflicts";

/** A row of choices; the active one is highlighted. */
export function Seg<T extends string | number>({
  value,
  options,
  onChange,
  disabled,
  roleDefault,
}: {
  value: T;
  options: [T, string, string?][];
  onChange: (v: T) => void;
  disabled?: boolean;
  /** Optional role built-in default value to outline so the user sees what the role naturally does. */
  roleDefault?: T;
}) {
  return (
    <span className="seg">
      {options.map(([v, text, tip]) => {
        const isRoleDef = roleDefault !== undefined && v === roleDefault;
        const cls = `${v === value ? "on" : ""}${isRoleDef ? " role-default-opt" : ""}`.trim();
        const fullTip = isRoleDef ? (tip ? `${tip} · Role default` : "Role's built-in default tendency") : tip;
        return (
          <button key={String(v)} className={cls} disabled={disabled} onClick={() => onChange(v)} data-tip={fullTip} aria-pressed={v === value}>
            {text}
          </button>
        );
      })}
    </span>
  );
}

/** Slider with named steps; `steps` are [threshold, word] pairs ascending. */
export function StepSlider({
  label,
  tip,
  value,
  lo,
  hi,
  steps,
  onChange,
  disabled,
}: {
  label: string;
  tip: string;
  value: number;
  lo: string;
  hi: string;
  steps: [number, string][];
  onChange: (v: number, commit: boolean) => void;
  disabled?: boolean;
}) {
  const word = steps.reduce((w, [t, s]) => (value >= t ? s : w), steps[0][1]);
  return (
    <label className="instr step-slider" data-tip={tip}>
      <span>
        {label}: <strong>{word}</strong>
      </span>
      <input
        type="range"
        min={0}
        max={100}
        step={5}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value), false)}
        onPointerUp={(e) => onChange(Number((e.target as HTMLInputElement).value), true)}
        onKeyUp={(e) => onChange(Number((e.target as HTMLInputElement).value), true)}
      />
      <span className="ends">
        <span>{lo}</span>
        <span>{hi}</span>
      </span>
    </label>
  );
}

const FIVE = (a: string, b: string, c: string, d: string, e: string): [number, string][] => [
  [0, a],
  [25, b],
  [45, c],
  [60, d],
  [80, e],
];

/** The seven named mentalities and the slider value each sets. */
export const MENTALITIES: [string, number][] = [
  ["Very defensive", 10],
  ["Defensive", 25],
  ["Cautious", 40],
  ["Balanced", 50],
  ["Positive", 60],
  ["Attacking", 75],
  ["Very attacking", 90],
];

/** The named mentality nearest a slider value. */
export function mentalityName(v: number) {
  return MENTALITIES.reduce((best, m) => (Math.abs(m[1] - v) < Math.abs(best[1] - v) ? m : best))[0];
}

const MENTALITY_TIPS: Record<string, string> = {
  "Very defensive": "Protect the goal above everything: deep, patient and few players forward.",
  Defensive: "Stay compact and pick moments to break.",
  Cautious: "Keep the shape and take few risks with the ball.",
  Balanced: "No lean either way.",
  Positive: "Push on a little and look to create.",
  Attacking: "Commit players forward and take risks to score.",
  "Very attacking": "All-out attack: high, quick and willing to shoot.",
};

/** Seven buttons for the named mentalities, with a fine-tune slider. */
export function MentalityPicker({ value, onChange, disabled }: { value: number; onChange: (v: number, commit: boolean) => void; disabled?: boolean }) {
  const name = mentalityName(value);
  return (
    <div className="instr mentality-pick" data-tip="How much risk the team takes: how far the shape pushes up and how keen players are to go forward and shoot.">
      <span>
        Mentality: <strong>{name}</strong>
        <span className="muted small"> ({value})</span>
      </span>
      <Seg value={name} disabled={disabled} onChange={(n) => onChange(MENTALITIES.find((m) => m[0] === n)![1], true)} options={MENTALITIES.map(([n]) => [n, n, MENTALITY_TIPS[n]] as [string, string, string])} />
      <input
        type="range"
        min={0}
        max={100}
        step={5}
        value={value}
        disabled={disabled}
        aria-label="Fine-tune mentality"
        onChange={(e) => onChange(Number(e.target.value), false)}
        onPointerUp={(e) => onChange(Number((e.target as HTMLInputElement).value), true)}
        onKeyUp={(e) => onChange(Number((e.target as HTMLInputElement).value), true)}
      />
    </div>
  );
}

type Phase = "in" | "transition" | "out";

/** The team instructions for one phase of play. */
export function TeamInstructions({
  value,
  phase,
  onChange,
  disabled,
}: {
  value: Instructions;
  phase: Phase;
  onChange: (next: Instructions, commit: boolean) => void;
  disabled?: boolean;
}) {
  const commitIns = (candidate: Instructions, commit = true) => {
    const { next } = applyTeamInstructionChange(value, candidate);
    onChange(next, commit);
  };
  const set = <K extends keyof Instructions>(k: K, v: Instructions[K], commit = true) => commitIns({ ...value, [k]: v }, commit);
  const toggle = (k: keyof Instructions, text: string, tip: string) => (
    <label className="toggle" data-tip={tip}>
      <input type="checkbox" checked={value[k] as boolean} disabled={disabled} onChange={(e) => commitIns({ ...value, [k]: e.target.checked }, true)} />
      {text}
    </label>
  );
  const choice = <K extends keyof Instructions>(k: K, label: string, options: [Instructions[K] & string, string, string?][]) => (
    <div className="instr">
      <span>{label}</span>
      <Seg value={value[k] as Instructions[K] & string} disabled={disabled} onChange={(v) => set(k, v)} options={options} />
    </div>
  );
  const adv = value.advanced;
  const setAdv = <K extends keyof Advanced>(k: K, v: Advanced[K]) => commitIns({ ...value, advanced: { ...adv, [k]: v } }, true);
  const advToggle = (k: keyof Advanced, text: string, tip: string) => (
    <label className="toggle" data-tip={tip}>
      <input type="checkbox" checked={adv[k] as boolean} disabled={disabled} onChange={(e) => setAdv(k, e.target.checked as never)} />
      {text}
    </label>
  );
  const advChoice = <K extends keyof Advanced>(k: K, label: string, options: [Advanced[K] & (string | number), string, string?][], tip?: string) => (
    <div className="instr" data-tip={tip}>
      <span>{label}</span>
      <Seg value={(adv[k] ?? (k === "energy_effort" ? "standard" : k === "own_box" ? "balanced" : adv[k])) as Advanced[K] & (string | number)} disabled={disabled} onChange={(v) => setAdv(k, v)} options={options} />
    </div>
  );
  const lean = (k: "compactness" | "vertical_compactness" | "defensive_width", label: string, less: string, more: string, tip: string) =>
    advChoice(
      k,
      label,
      [
        [-1, less],
        [0, "Standard"],
        [1, more],
      ],
      tip,
    );
  if (phase === "in")
    return (
      <>
        <MentalityPicker value={value.mentality} disabled={disabled} onChange={(v, c) => set("mentality", v, c)} />
        <h3>Build-up and passing</h3>
        <div className="instr-grid">
          <StepSlider label="Passing directness" tip="Short, patient passing at the low end; early balls forward at the high end." value={value.directness} lo="Shorter" hi="Direct" steps={FIVE("Much shorter", "Shorter", "Mixed", "More direct", "Much more direct")} disabled={disabled} onChange={(v, c) => set("directness", v, c)} />
          <StepSlider label="Tempo" tip="How quickly players move the ball on once they receive it." value={value.tempo} lo="Slower" hi="Quicker" steps={FIVE("Much slower", "Slower", "Normal", "Higher", "Much higher")} disabled={disabled} onChange={(v, c) => set("tempo", v, c)} />
          <StepSlider label="Attacking width" tip="How far apart the players spread across the pitch when you have the ball." value={value.width} lo="Narrow" hi="Wide" steps={FIVE("Very narrow", "Narrow", "Fairly wide", "Wide", "Very wide")} disabled={disabled} onChange={(v, c) => set("width", v, c)} />
          {choice("build_up", "Against a press", [
            ["balanced", "Players decide"],
            ["play_through", "Play through it", "Keep passing short from the back even when pressed"],
            ["bypass", "Go over it", "Skip the midfield with longer passes when pressed"],
          ])}
          {advChoice(
            "own_box",
            "In your own box",
            [
              ["balanced", "Players decide"],
              ["play_out", "Play it out", "Keep passing out of the box even with a man close"],
              ["clear", "Clear it", "Get it upfield or out of play when there is any danger"],
            ],
            "How players handle the ball in their own penalty area. Defenders with little composure clear more whatever you choose.",
          )}
          {choice("reception", "Passes to", [
            ["balanced", "Mixed"],
            ["feet", "Feet", "Safer passes into feet; slower attacks"],
            ["space", "Space", "Passes into space ahead of runners; quicker, riskier"],
          ])}
          {choice("focus", "Attack through", [
            ["mixed", "Mixed", "No preference"],
            ["left", "Left", "Look for passes down the left"],
            ["centre", "Centre", "Play through the middle"],
            ["right", "Right", "Look for passes down the right"],
            ["flanks", "Both flanks", "Go round the outside on both sides"],
          ])}
          {choice("support_runs", "Full-back runs", [
            ["balanced", "Players decide"],
            ["overlap_left", "Overlap left", "The left back goes round the outside of the wide player"],
            ["overlap_right", "Overlap right"],
            ["overlap_both", "Overlap both"],
            ["underlap_left", "Underlap left", "The left back runs inside the wide player"],
            ["underlap_right", "Underlap right"],
            ["underlap_both", "Underlap both"],
          ])}
        </div>
        <h3>Final third</h3>
        <div className="instr-grid">
          {choice("patience", "Final third crossing & patience", [
            ["standard", "Standard"],
            ["early_crosses", "Hit early crosses", "Whip crosses in early from deeper before the defence sets; replaces Work ball into box & Cutbacks"],
            ["work_into_box", "Work ball into box", "Keep passing until there is a clear chance; replaces Shoot on sight & Hit early crosses"],
          ])}
          {choice("shots", "Shooting", [
            ["less", "Fewer shots", "Only shoot from good positions"],
            ["standard", "Standard"],
            ["more", "Shoot on sight", "Shoot whenever there is a sight of goal, including from distance; replaces Work ball into box"],
          ])}
          {choice("dribbling", "Dribbling", [
            ["less", "Less", "Move the ball on instead"],
            ["standard", "Standard"],
            ["more", "Run at defenders", "Encourage players to carry the ball at defenders"],
          ])}
          {choice("cross_style", "Crosses", [
            ["mixed", "Mixed", "Players choose"],
            ["floated", "Floated", "High and slow; good for tall forwards, easy for keepers"],
            ["whipped", "Whipped", "Fast and curling; hard for keepers to claim"],
            ["low", "Low", "Driven across the box for a runner instead of a header"],
          ])}
          <StepSlider label="Creative freedom" tip="Disciplined players stick to the plan and their positions; expressive players drift and take more varied decisions." value={value.creative_freedom} lo="Disciplined" hi="Expressive" steps={FIVE("Very disciplined", "Disciplined", "Balanced", "Expressive", "Very expressive")} disabled={disabled} onChange={(v, c) => set("creative_freedom", v, c)} />
          <div className="instr">
            <span>Game management</span>
            {toggle("time_wasting", "Waste time when ahead", "Slow restarts and keep the ball when winning.")}
          </div>
          {advChoice("waste_level", "How much time to waste", [
            ["less", "A little", "Only small delays"],
            ["standard", "Normal"],
            ["more", "Everything", "Every restart takes an age; referees book it more"],
          ], "Only when ahead and time wasting is on.")}
        </div>
        <h3>Detailed attacking</h3>
        <div className="instr-grid">
          {advChoice("switch_play", "Switch play", [
            ["less", "Rarely", "Keep the ball on one side"],
            ["standard", "Normal"],
            ["more", "Often", "Look for long passes to the far side"],
          ])}
          {advChoice("overload", "Overload", [
            ["none", "None"],
            ["left", "Left", "Crowd the left to outnumber them there"],
            ["centre", "Centre"],
            ["right", "Right"],
          ], "Bring extra players to one area to create a spare man.")}
          {advChoice("box_presence", "Players in the box", [
            ["less", "Fewer", "Keep players outside for second balls"],
            ["standard", "Normal"],
            ["more", "More", "Fill the box when the ball goes wide"],
          ])}
          {advChoice("post_focus", "Attack the", [
            ["any", "Either post"],
            ["near_post", "Near post"],
            ["far_post", "Far post"],
          ], "Which post crosses and runners aim for.")}
          <div className="instr">
            <span>Movement and patterns</span>
            {advToggle("half_spaces", "Use the half-spaces", "Look for passes into the channels between the centre and the flanks.")}
            {advToggle("third_man_runs", "Third-man runs", "A third player runs beyond when the ball is laid off.")}
            {advToggle("late_runs", "Late runs into the box", "Midfielders arrive late instead of waiting in the box.")}
            {advToggle("cutbacks", "Look for cutbacks", "Get to the byline and pull it back instead of crossing.")}
            {advToggle("play_for_set_pieces", "Play for set pieces", "Win corners and free kicks: shoot for deflections and run at defenders.")}
          </div>
          <div className="instr">
            <span>Build-up</span>
            {advToggle("keeper_in_build_up", "Keeper joins the build-up", "The keeper acts as an extra passer. Risky against a press.")}
            {advToggle("drop_midfielder", "Midfielder drops between centre-backs", "A central midfielder drops in to make a back three on the ball.")}
          </div>
          {advChoice("rest_defence", "Kept behind the ball", [
            [0, "Players decide"],
            [2, "Two"],
            [3, "Three"],
            [4, "Four"],
            [5, "Five"],
          ], "How many players stay back to stop counters when you attack.")}
        </div>
      </>
    );
  if (phase === "transition")
    return (
      <div className="instr-grid">
        {choice("on_loss", "When the ball is lost", [
          ["balanced", "Balanced", "No special reaction"],
          ["counter_press", "Counter-press", "Swarm the ball for a few seconds to win it straight back"],
          ["regroup", "Regroup", "Drop back into shape at once"],
        ])}
        {choice("on_win", "When the ball is won", [
          ["balanced", "Balanced", "No special reaction"],
          ["counter", "Counter", "Break forward quickly with runners"],
          ["hold_shape", "Hold shape", "Settle on the ball and build again"],
        ])}
        {choice("distribution", "Goal kicks", [
          ["mixed", "Mixed", "The keeper chooses"],
          ["short", "Short", "Roll it out to the defenders and build from the back"],
          ["long", "Long", "Kick it long towards the front players"],
          ["quick_throw", "Quick throws", "The keeper throws it out fast to a free player as soon as he has it, to start a counter before they are set"],
          ["target_man", "To the target man", "Long to the tallest, strongest forward to win the header, with midfielders close for the knock-down"],
        ])}
        {choice("gk_target", "Keeper looks for", [
          ["any", "Anyone"],
          ["centre_backs", "Centre-backs"],
          ["full_backs", "Full-backs"],
          ["playmaker", "Playmaker", "Players whose role asks for the ball"],
          ["flanks", "The flanks"],
          ["target_forward", "Target forward"],
          ["over_defence", "Over the defence"],
        ])}
        {choice("gk_speed", "Keeper restarts", [
          ["slow_down", "Slow it down", "Take time over goal kicks and catches"],
          ["balanced", "Normal"],
          ["quickly", "Quickly", "Get the ball back in play at once to catch the opponent out of shape"],
        ])}
        {advChoice("counter_press_secs", "Counter-press for", [
          [0, "Usual"],
          [3, "3 s"],
          [5, "5 s"],
          [8, "8 s"],
          [12, "12 s"],
        ], "How long players hunt the ball after losing it before dropping back. Longer wins more balls high up but tires players and leaves gaps.")}
      </div>
    );
  return (
    <div className="instr-grid">
      <StepSlider label="Line of engagement" tip="Where the team starts to close down: low blocks let the opponent come to them." value={value.engagement} lo="Low block" hi="High press" steps={FIVE("Very low block", "Low block", "Mid block", "High", "Very high")} disabled={disabled} onChange={(v, c) => set("engagement", v, c)} />
      <StepSlider label="Defensive line" tip="How high the back line stands. Higher squeezes space but leaves room behind." value={value.line_height} lo="Deeper" hi="Higher" steps={FIVE("Much deeper", "Deeper", "Standard", "Higher", "Much higher")} disabled={disabled} onChange={(v, c) => set("line_height", v, c)} />
      <StepSlider label="Pressing intensity" tip="How often and how many players close the ball down. Tiring." value={value.pressing} lo="Rarely" hi="Relentless" steps={FIVE("Rarely", "Less often", "Standard", "More often", "Relentless")} disabled={disabled} onChange={(v, c) => set("pressing", v, c)} />
      {choice("line_behaviour", "Back line", [
        ["drop_off", "Drop off", "Back off runners to stop balls in behind"],
        ["balanced", "Balanced"],
        ["step_up", "Step up", "Step up together to catch runners offside"],
      ])}
      {choice("trap", "Pressing trap", [
        ["none", "None", "No trap"],
        ["inside", "Force inside", "Show the ball carrier into the crowded middle"],
        ["outside", "Force outside", "Show the ball carrier towards the touchline"],
      ])}
      {choice("tackling", "Tackling", [
        ["stay_on_feet", "Stay on feet", "Fewer tackles and fouls"],
        ["normal", "Normal", "Players choose"],
        ["get_stuck_in", "Get stuck in", "More tackles, more fouls and cards"],
      ])}
      {choice("cross_engagement", "Crosses", [
        ["stop", "Stop them", "Close down crossers; crosses are fewer and worse"],
        ["balanced", "Balanced"],
        ["invite", "Invite them", "Let them cross and win it in the box"],
      ])}
      <div className="instr">
        <span>Marking</span>
        {toggle("tight_marking", "Mark tightly", "Stay close to nearby opponents instead of guarding space.")}
        {toggle("prevent_short_gk", "Stop short goal kicks", "Forwards stand on the defenders so the keeper has to go long.")}
      </div>
      <h3 style={{ gridColumn: "1 / -1" }}>Detailed defending</h3>
      {lean("compactness", "Horizontal compactness", "Spread out", "Squeeze the middle", "How narrow the block is across the pitch.")}
      {lean("vertical_compactness", "Distance between lines", "Stretched", "Tight", "How close the defence, midfield and attack stay to each other.")}
      {lean("defensive_width", "Defensive width", "Narrow", "Wide", "How far the wide players stay out when defending.")}
      {advChoice("marking", "Marking scheme", [
        ["mixed", "Mixed"],
        ["zonal", "Zonal", "Guard areas and pass runners on"],
        ["man", "Man", "Follow an opponent each"],
      ])}
      {advChoice(
        "energy_effort",
        "Energy effort",
        [
          ["less", "Conserve", "Pace sprints, refill energy faster, and avoid overdrafting"],
          ["standard", "Auto", "Spend burst energy on decisive runs and duels, conserve in lulls"],
          ["more", "Push hard", "Spend burst energy aggressively and overdraft on empty (heavy fitness & injury cost)"],
        ],
        "Controls how aggressively the team spends its short-burst energy meter.",
      )}
      {advChoice("press_zone", "Press hardest", [
        ["everywhere", "Everywhere"],
        ["wide", "Out wide", "Trap the ball near the touchline"],
        ["central", "In the middle", "Stop passes through the centre"],
      ])}
      {advChoice("defend_zone", "Protect first", [
        ["balanced", "Balanced"],
        ["centre", "The centre"],
        ["flanks", "The flanks"],
        ["box", "The box", "Pack the penalty area"],
      ])}
      <div className="instr">
        <span>Pressing triggers</span>
        {advToggle("trigger_back_pass", "On a back pass", "Jump on the receiver when they pass backwards.")}
        {advToggle("trigger_touchline", "Near the touchline", "Close down hard when the ball goes wide.")}
        {advToggle("trigger_poor_touch", "On a heavy touch", "Pounce when a player miscontrols.")}
        {advToggle("trigger_sideways", "On a square pass", "Step in when they pass sideways across the pitch.")}
        {advToggle("trigger_full_back", "When their full-back gets it", "Press the moment the ball reaches one of their full-backs.")}
      </div>
      <div className="instr">
        <span>Defending wide and runners</span>
        {advToggle("double_wide", "Double up on wingers", "Two players go to the opposing winger.")}
        {advToggle("track_runners", "Track runners", "Follow runs into the box instead of holding the line.")}
      </div>
    </div>
  );
}

const LEANS: [keyof PlayerInstructions, string, string, string, string][] = [
  ["shooting", "shooting", "Shooting", "Shoot less", "Shoot more"],
  ["dribbling", "dribbling", "Dribbling", "Dribble less", "Dribble more"],
  ["passing", "passing", "Passing", "Shorter", "Riskier"],
  ["crossing", "crossing", "Crossing", "Cross less", "Cross more"],
  ["forward_runs", "forward_runs", "Forward runs", "Fewer", "More"],
  ["width", "width", "Position", "Sit narrower", "Stay wider"],
  ["pressing", "pressing", "Closing down", "Less", "More"],
  ["tackling", "tackling", "Tackling", "Ease off", "Harder"],
  ["through_balls", "through_balls", "Through balls", "Fewer", "More"],
  ["effort", "effort", "Energy effort", "Conserve", "Push hard"],
];

/** Areas a player can be told to stay in with the ball (own frame, x to their goal). */
const ZONES: [string, string, [number, number, number, number] | null][] = [
  ["", "Anywhere", null],
  ["left", "Left flank", [0, 1, 0, 0.3]],
  ["lhs", "Left half-space", [0, 1, 0.2, 0.45]],
  ["centre", "Centre", [0, 1, 0.33, 0.67]],
  ["rhs", "Right half-space", [0, 1, 0.55, 0.8]],
  ["right", "Right flank", [0, 1, 0.7, 1]],
  ["final", "Final third", [0.66, 1, 0, 1]],
  ["middle", "Middle third", [0.33, 0.7, 0, 1]],
];
const zoneKey = (z: PlayerInstructions["zone"]) =>
  z ? (ZONES.find(([, , v]) => v && Math.abs(v[0] - z.x0) < 0.02 && Math.abs(v[1] - z.x1) < 0.02 && Math.abs(v[2] - z.y0) < 0.02 && Math.abs(v[3] - z.y1) < 0.02)?.[0] ?? "custom") : "";

export function roleShort(name: string) {
  return name
    .split(/[\s-]+/)
    .map((w) => w[0]?.toUpperCase() ?? "")
    .join("");
}

export function fitWord(r: number) {
  return r >= 75 ? "Natural" : r >= 65 ? "Strong" : r >= 55 ? "Capable" : r >= 45 ? "Weak" : "Poor";
}

export function FitDots({ rating }: { rating: number }) {
  const n = rating >= 75 ? 5 : rating >= 65 ? 4 : rating >= 55 ? 3 : rating >= 45 ? 2 : 1;
  return (
    <span className="fit-dots" data-tip={`Role fit ${rating}: ${fitWord(rating)}`}>
      {[1, 2, 3, 4, 5].map((i) => (
        <i key={i} className={i <= n ? "on" : ""} />
      ))}
    </span>
  );
}

/** A small bar for a 0 to 1 familiarity. */
export function Familiarity({ value, label }: { value: number; label?: string }) {
  const pct = Math.round(value * 100);
  const word = pct >= 90 ? "Fluid" : pct >= 70 ? "Familiar" : pct >= 50 ? "Learning" : "New";
  return (
    <span className="familiarity" data-tip={`${label ?? "Familiarity"}: ${pct}% (${word}). Training and matches in this set-up raise it; low familiarity costs a little sharpness on the pitch.`}>
      <span className="bar">
        <i style={{ width: `${pct}%` }} />
      </span>
      <small>{word}</small>
    </span>
  );
}

function RoleButtons({
  roles,
  value,
  ratings,
  onPick,
  disabled,
  likes,
  dislikes,
}: {
  roles: RoleEntry[];
  value: string;
  ratings?: Record<string, number>;
  onPick: (r: string) => void;
  disabled?: boolean;
  likes?: string[];
  dislikes?: string[];
}) {
  return (
    <div className="role-pick">
      {roles.map((r) => (
        <button
          key={r.role}
          className={r.role === value ? "on" : ""}
          disabled={disabled}
          data-tip={`${r.description}\nOn the pitch: ${r.movement}\nKey: ${r.key.map((k) => k.replace(/_/g, " ")).join(", ")}${likes?.includes(r.role) ? "\nThe player likes this role" : ""}${dislikes?.includes(r.role) ? "\nThe player dislikes this role" : ""}`}
          onClick={() => onPick(r.role)}
        >
          <strong>
            <span>{r.name}</span>
            {likes?.includes(r.role) && <span className="pref like">♥</span>}
            {dislikes?.includes(r.role) && <span className="pref dislike">✕</span>}
          </strong>
          {ratings?.[r.role] !== undefined && (
            <small>
              <FitDots rating={ratings[r.role]} /> {fitWord(ratings[r.role])}
            </small>
          )}
        </button>
      ))}
    </div>
  );
}

/** The chosen role: what it is, what you will see, and the attributes it needs. */
function RoleSummary({ role, rating }: { role: RoleEntry; rating?: number }) {
  return (
    <div className="role-summary">
      <div className="row tight spread">
        <strong>{role.name}</strong>
        {rating !== undefined && (
          <span className="small">
            <FitDots rating={rating} /> {fitWord(rating)} fit
          </span>
        )}
      </div>
      <p>{role.description}</p>
      <p className="role-move-text">
        <span className="move-icon" aria-hidden>
          ➚
        </span>
        {role.movement}
      </p>
      <div className="key-attrs">
        {role.key.map((k, i) => (
          <span key={k} className={`key-attr ${i < 2 ? "main" : ""}`}>
            {k.replace(/_/g, " ").replace("gk ", "")}
          </span>
        ))}
      </div>
    </div>
  );
}

/** The roles for a slot in and out of possession, and the player's instructions. */
export function PlanEditor({
  plan,
  roles,
  position,
  oopPosition,
  ratings,
  onChange,
  disabled,
  opponents,
  defaults,
  teammates,
  likes,
  dislikes,
}: {
  /** Roles the player in the slot likes and dislikes. */
  likes?: string[];
  dislikes?: string[];
  plan: SlotPlan;
  /** Every role in the catalogue. */
  roles: RoleEntry[];
  /** The standard role of each position. */
  defaults: [Position, string][];
  position: Position;
  oopPosition: Position;
  /** Role fit of the player in the slot, if known. */
  ratings?: Record<string, number>;
  onChange: (p: SlotPlan) => void;
  disabled?: boolean;
  /** The next opponent's players, for marking a specific player. */
  opponents?: { id: Id; name: string; position: Position }[];
  /** The other spots in the shape, for covering a teammate. */
  teammates?: { slot: number; label: string }[];
}) {
  const ipRoles = roles.filter((r) => r.positions.includes(position) && r.phase !== "out_of_possession");
  const oopRoles = roles.filter((r) => r.positions.includes(oopPosition) && r.phase !== "in_possession");
  const ip = roles.find((r) => r.role === plan.role);
  // The in-possession role also covers the defending phase unless another is chosen.
  const oopRole = plan.oop_role ?? (ip && ip.phase === "both" && ip.positions.includes(oopPosition) ? plan.role : (defaults.find(([p]) => p === oopPosition)?.[1] ?? plan.role));
  const oop = roles.find((r) => r.role === oopRole);
  const allows = new Set([...(ip?.allows ?? []), ...(oop?.allows ?? [])]);
  const roleDefaults: Record<string, string> = { ...(ip?.defaults ?? {}), ...(oop?.defaults ?? {}) };
  const leanDefault = (key: string): number | undefined => {
    const raw = roleDefaults[key];
    return raw === "-1" ? -1 : raw === "1" ? 1 : raw === "0" ? 0 : undefined;
  };
  const setPi = <K extends keyof PlayerInstructions>(k: K, v: PlayerInstructions[K]) => {
    const { next } = applyPlayerInstructionChange(plan.instructions, { [k]: v } as Partial<PlayerInstructions>);
    onChange({ ...plan, instructions: next });
  };
  const isKeeper = position === "GK";
  const pi = plan.instructions;
  return (
    <div className="plan-editor" style={{ display: "grid", gap: 10 }}>
      <h3>With the ball</h3>
      {ip && <RoleSummary role={ip} rating={ratings?.[ip.role]} />}
      <RoleButtons roles={ipRoles} value={plan.role} ratings={ratings} likes={likes} dislikes={dislikes} disabled={disabled} onPick={(r) => onChange({ ...plan, role: r })} />
      {!isKeeper && (
        <>
          <h3>
            Without the ball{" "}
            {oopPosition !== position && (
              <span className="muted small">
                moves to <span className={`pos pos-${oopPosition}`}>{oopPosition}</span>
              </span>
            )}
          </h3>
          {oop && oop.role !== plan.role && <RoleSummary role={oop} rating={ratings?.[oop.role]} />}
          <RoleButtons roles={oopRoles} value={oopRole} ratings={ratings} likes={likes} dislikes={dislikes} disabled={disabled} onPick={(r) => onChange({ ...plan, oop_role: r })} />
        </>
      )}
      <h3>Player instructions</h3>
      <div className="instr-grid">
        {LEANS.filter(([, key]) => allows.has(key)).map(([k, key, label, less, more]) => (
          <div className="instr" key={k}>
            <span>{label}</span>
            <Seg
              value={(pi[k] as number | undefined) ?? 0}
              roleDefault={leanDefault(key)}
              disabled={disabled}
              onChange={(v) => setPi(k, v as never)}
              options={[
                [-1, less],
                [0, "Role default"],
                [1, more],
              ]}
            />
          </div>
        ))}
        {allows.has("dribble_direction") && (
          <div className="instr">
            <span>On the ball</span>
            <Seg
              value={pi.dribble_direction}
              roleDefault={(roleDefaults.dribble_direction as PlayerInstructions["dribble_direction"]) ?? "standard"}
              disabled={disabled}
              onChange={(v) => setPi("dribble_direction", v)}
              options={[
                ["standard", "Role default"],
                ["cut_inside", "Cut inside", "Carry the ball inside onto the stronger foot to shoot or pass"],
                ["run_wide", "Run wide", "Go down the outside towards the byline"],
              ]}
            />
          </div>
        )}
        {allows.has("cross_from") && (
          <div className="instr">
            <span>Cross from</span>
            <Seg
              value={pi.cross_from}
              roleDefault={(roleDefaults.cross_from as PlayerInstructions["cross_from"]) ?? "standard"}
              disabled={disabled}
              onChange={(v) => setPi("cross_from", v)}
              options={[
                ["standard", "Role default"],
                ["byline", "Byline"],
                ["deep", "Hit early crosses", "Whip crosses in early from deeper; replaces Look for cutbacks"],
              ]}
            />
          </div>
        )}
        {allows.has("cross_target") && (
          <div className="instr">
            <span>Aim crosses at</span>
            <Seg
              value={pi.cross_target}
              disabled={disabled}
              onChange={(v) => setPi("cross_target", v)}
              options={[
                ["any", "Anywhere"],
                ["near_post", "Near post"],
                ["centre", "Centre"],
                ["far_post", "Far post"],
                ["target_forward", "Target man", "Look for the best header of the ball"],
              ]}
            />
          </div>
        )}
        {!isKeeper && (
          <div className="instr">
            <span>Movement</span>
            {allows.has("freedom") && (
              <>
                <label className="toggle" data-tip="Stays in position instead of following the play.">
                  <input type="checkbox" disabled={disabled} checked={pi.hold_position} onChange={(e) => onChange({ ...plan, instructions: { ...pi, hold_position: e.target.checked, roam: e.target.checked ? false : pi.roam } })} /> Hold position
                </label>
                <label className="toggle" data-tip="Free to drift around looking for the ball.">
                  <input type="checkbox" disabled={disabled} checked={pi.roam} onChange={(e) => onChange({ ...plan, instructions: { ...pi, roam: e.target.checked, hold_position: e.target.checked ? false : pi.hold_position } })} /> Roam from position
                </label>
              </>
            )}
            {allows.has("channels") && (
              <label className="toggle" data-tip="Drifts into the gaps between full-back and centre-back.">
                <input type="checkbox" disabled={disabled} checked={pi.channels} onChange={(e) => setPi("channels", e.target.checked)} /> Move into channels
              </label>
            )}
            {allows.has("hold_up") && (
              <label className="toggle" data-tip="Shields the ball and waits for support instead of turning.">
                <input type="checkbox" disabled={disabled} checked={pi.hold_up} onChange={(e) => setPi("hold_up", e.target.checked)} /> Hold up the ball
              </label>
            )}
            {allows.has("stay_back") && (
              <label className="toggle" data-tip="Never leaves the defensive position to join attacks.">
                <input type="checkbox" disabled={disabled} checked={pi.stay_back} onChange={(e) => setPi("stay_back", e.target.checked)} /> Stay back
              </label>
            )}
            {allows.has("drop_deeper") && (
              <label className="toggle" data-tip="Comes short to get the ball, and drops off when defending.">
                <input type="checkbox" disabled={disabled} checked={pi.drop_deeper} onChange={(e) => setPi("drop_deeper", e.target.checked)} /> Drop deeper
              </label>
            )}
            {allows.has("third_man") && (
              <label className="toggle" data-tip="Runs beyond when a teammate lays the ball off.">
                <input type="checkbox" disabled={disabled} checked={pi.third_man} onChange={(e) => setPi("third_man", e.target.checked)} /> Third-man runs
              </label>
            )}
            {allows.has("weak_side") && (
              <label className="toggle" data-tip="Drifts to the side away from the ball, ready for a switch.">
                <input type="checkbox" disabled={disabled} checked={pi.weak_side} onChange={(e) => setPi("weak_side", e.target.checked)} /> Wait on the far side
              </label>
            )}
            {allows.has("cutbacks") && (
              <label className="toggle" data-tip="Pulls the ball back from the byline instead of crossing high.">
                <input type="checkbox" disabled={disabled} checked={pi.cutbacks} onChange={(e) => setPi("cutbacks", e.target.checked)} /> Cut the ball back
              </label>
            )}
            {allows.has("stay_forward") && (
              <label className="toggle" data-tip="Stays up the pitch when the ball is lost, ready for the counter.">
                <input type="checkbox" disabled={disabled} checked={pi.stay_forward} onChange={(e) => setPi("stay_forward", e.target.checked)} /> Stay forward
              </label>
            )}
          </div>
        )}
        {allows.has("attack_space") && (
          <div className="instr">
            <span>Attack the space</span>
            <Seg
              value={pi.attack_space}
              disabled={disabled}
              onChange={(v) => setPi("attack_space", v)}
              options={[
                ["auto", "Role default"],
                ["half_space", "Half-space", "Between the full-back and centre-back"],
                ["wide", "Wide"],
                ["box", "The box"],
              ]}
            />
          </div>
        )}
        {allows.has("zone") && (
          <div className="instr" data-tip="Keeps the player inside this area when the team has the ball.">
            <span>Stay in</span>
            <select
              aria-label="Movement zone"
              disabled={disabled}
              value={zoneKey(pi.zone)}
              onChange={(e) => {
                const z = ZONES.find(([k]) => k === e.target.value)?.[2];
                setPi("zone", z ? { x0: z[0], x1: z[1], y0: z[2], y1: z[3] } : null);
              }}
            >
              {ZONES.map(([k, label]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
              {zoneKey(pi.zone) === "custom" && <option value="custom">Custom area</option>}
            </select>
          </div>
        )}
        {!isKeeper && (allows.has("shadow_playmaker") || allows.has("cover_full_back") || allows.has("protect") || allows.has("press_player")) && (
          <div className="instr">
            <span>Defensive jobs</span>
            {allows.has("shadow_playmaker") && (
              <label className="toggle" data-tip="Stays close to the opponent's playmaker.">
                <input type="checkbox" disabled={disabled} checked={pi.shadow_playmaker} onChange={(e) => setPi("shadow_playmaker", e.target.checked)} /> Shadow their playmaker
              </label>
            )}
            {allows.has("cover_full_back") && (
              <label className="toggle" data-tip="Drops into the full-back's spot when they are caught up the pitch.">
                <input type="checkbox" disabled={disabled} checked={pi.cover_full_back} onChange={(e) => setPi("cover_full_back", e.target.checked)} /> Cover the full-back
              </label>
            )}
            {allows.has("protect") && teammates && (
              <select aria-label="Protect a teammate" disabled={disabled} value={pi.protect ?? ""} onChange={(e) => setPi("protect", e.target.value === "" ? null : Number(e.target.value))} data-tip="Stays near this teammate when defending to cover them.">
                <option value="">Cover nobody in particular</option>
                {teammates.map((t) => (
                  <option key={t.slot} value={t.slot}>
                    Cover {t.label}
                  </option>
                ))}
              </select>
            )}
            {allows.has("press_player") && opponents && (
              <select aria-label="Press a player" disabled={disabled} value={pi.press_player ?? ""} onChange={(e) => setPi("press_player", e.target.value === "" ? null : Number(e.target.value))} data-tip="Closes down this opponent whenever they have the ball.">
                <option value="">Press nobody in particular</option>
                {opponents.map((o) => (
                  <option key={o.id} value={o.id}>
                    Press {o.position} {o.name}
                  </option>
                ))}
              </select>
            )}
          </div>
        )}
        {allows.has("mark") && (
          <div className="instr">
            <span>Marking</span>
            <label className="toggle" data-tip="Stays close to the nearest opponent.">
              <input type="checkbox" disabled={disabled} checked={pi.mark_tightly} onChange={(e) => setPi("mark_tightly", e.target.checked)} /> Mark tightly
            </label>
            <select
              aria-label="Man-mark"
              disabled={disabled}
              value={pi.mark_player != null ? `p${pi.mark_player}` : pi.mark_position ? `s${pi.mark_position}` : ""}
              onChange={(e) => {
                const v = e.target.value;
                onChange({ ...plan, instructions: { ...pi, mark_player: v.startsWith("p") ? Number(v.slice(1)) : null, mark_position: v.startsWith("s") ? (v.slice(1) as Position) : null } });
              }}
              data-tip="Follow one opponent everywhere when you do not have the ball."
            >
              <option value="">No man-marking job</option>
              {(["ST", "AM", "LW", "RW", "CM", "DM"] as Position[]).map((p) => (
                <option key={p} value={`s${p}`}>
                  Their {p}
                </option>
              ))}
              {opponents?.map((o) => (
                <option key={o.id} value={`p${o.id}`}>
                  {o.position} {o.name}
                </option>
              ))}
            </select>
          </div>
        )}
      </div>
    </div>
  );
}
