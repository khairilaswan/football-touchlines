import { ClubLink, PlayerLink } from "../ui/GameNav";
import { LinkNames, NameMention, nameKey, useNameIndex } from "./names";

/**
 * Renders @[Label](kind:id) mentions as chips and links known people and
 * clubs in plain text, with a quick card on hover.
 */
export default function MentionText({ text, preferred }: { text: string; preferred?: ReadonlySet<string> }) {
  const { targets } = useNameIndex();
  const parts: (string | { label: string; kind: string; id: string })[] = [];
  const re = /@\[([^\]\n]{1,80})\]\(([a-z]+):([^)\s]{1,30})\)/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    if (m.index > last) parts.push(text.slice(last, m.index));
    parts.push({ label: m[1], kind: m[2], id: m[3] });
    last = m.index + m[0].length;
  }
  if (last < text.length) parts.push(text.slice(last));
  return (
    <>
      {parts.map((p, i) => {
        if (typeof p === "string") return <LinkNames key={i} text={p} preferred={preferred} />;
        const info = targets.get(nameKey(p.kind, Number(p.id)));
        if (info) return (
          <span key={i} className="mention-chip">
            @<NameMention info={info} text={p.label} />
          </span>
        );
        return p.kind === "player" ? (
          <span key={i} className="mention-chip">
            @<PlayerLink id={Number(p.id)} name={p.label} />
          </span>
        ) : p.kind === "club" ? (
          <span key={i} className="mention-chip">
            @<ClubLink id={Number(p.id)} name={p.label} />
          </span>
        ) : (
          <span key={i} className="mention-chip" data-tip={p.kind}>
            @{p.label}
          </span>
        );
      })}
    </>
  );
}
