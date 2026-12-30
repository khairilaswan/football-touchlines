import { at, featureNames, type Feature, type Pose, type Rect } from "./layout";
import type { Plan, Plot } from "./plan";
import { ways } from "./spread";
import type { FacilityKind } from "../types";

const palette: Record<Feature, string> = {
  road: "#889ca7",
  path: "#f4e1c3",
  trees: "#77a752",
  hedge: "#9ab566",
  lights: "#fff574",
  drain: "#62d8ec",
  power: "#ffab44",
  parking: "#8096ad",
};
const rect = (a: Rect) => ({ x: a.x - a.width / 2, y: a.z - a.depth / 2, width: a.width, height: a.depth });
export interface Ghost {
  box: Rect;
  invalid: boolean;
}
export type PointerTool = (x: number, z: number, apply: boolean) => Ghost | undefined;
interface Props {
  plan: Plan;
  selected?: Plot;
  choose?: (kind: FacilityKind) => void;
  edit?: PointerTool;
  ghost?: Ghost;
  leave?: () => void;
}
export function Blueprint({ plan, selected, choose, edit, ghost, leave }: Props) {
  const { x, width, z, depth } = plan.frame,
    top = z - depth / 2;
  const { X, Z } = ways(plan.spread);
  function point(e: React.PointerEvent<SVGSVGElement> | React.MouseEvent<SVGSVGElement>, apply: boolean) {
    if (!edit) return;
    const matrix = e.currentTarget.getScreenCTM();
    if (!matrix) return;
    const spot = new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse());
    edit(spot.x, spot.y, apply);
  }
  const grid = edit ? "draft-grid" : "estate-grid";
  return (
    <svg
      className="estate-plan"
      viewBox={`${x - width / 2} ${top} ${width} ${depth}`}
      aria-label={edit ? "Masterplan drawing" : "Club estate site plan"}
      onPointerMove={(e) => point(e, false)}
      onClick={(e) => point(e, true)}
      onPointerLeave={leave}
    >
      <defs>
        <pattern id={grid} width="5" height="5" patternUnits="userSpaceOnUse">
          <path d="M0 5V0H5" fill="none" stroke="#c8e2d6" strokeWidth=".24" opacity=".35" />
        </pattern>
      </defs>
      <rect x={x - width / 2} y={top} width={width} height={depth} fill={`url(#${grid})`} />
      {plan.parcels.map((a) => (
        <rect key={a.x} {...rect(a)} stroke="#91d5ba" strokeWidth=".65" fill="#8fcfa3" fillOpacity=".09" strokeDasharray="4 2" />
      ))}
      {plan.site === "home" && (
        <path
          d={`M${X(-210)} ${Z(-111)}H${X(210)}V115H${X(-210)}ZM0 ${Z(-111)}V115`}
          fill="none"
          stroke="#93ada7"
          opacity=".45"
          strokeWidth="5"
        />
      )}
      {plan.reserved.slice(1).map((a, i) => (
        <rect {...rect(a)} key={i} fill="#7b929c" fillOpacity=".55" />
      ))}
      {plan.improvements.map(({ rect: a, item }, i) => (
        <rect key={i} {...rect(a)} rx=".35" fill={palette[item.feature]}>
          <title>
            {featureNames[item.feature]} · {item.length} m
          </title>
        </rect>
      ))}
      {[...plan.lots]
        .sort((a, b) => Number(a.row.kind === "pitch") - Number(b.row.kind === "pitch"))
        .map((p) => {
          const field = p.row.kind === "pitch" || p.row.kind === "training_ground";
          const pose: Pose = { site: plan.site, x: p.x, z: p.z, turn: p.turn };
          const a = at(pose, p.width, p.depth),
            stadium = p.row.kind === "stadium";
          return (
            <g
              key={p.row.kind}
              onClick={() => choose?.(p.row.kind)}
              stroke={selected === p ? "#e7ff6c" : p.works ? "#ffbd70" : "#b8d4cc"}
              strokeWidth={selected === p ? 1.6 : 0.65}
            >
              <title>{p.row.name}</title>
              <rect
                {...rect(a)}
                rx={stadium ? 16 : 2}
                fill={!p.row.level ? "#224047" : field ? "#35775b" : "#45606a"}
                strokeDasharray={p.row.level ? undefined : "3 2"}
              />
              <g transform={`translate(${p.x} ${p.z}) rotate(${-90 * p.turn})`}>
                {field && p.row.level > 0 && (
                  <g fill="none" strokeWidth=".55">
                    <circle r="9.15" />
                    <path d={`M0 ${-p.depth / 2}v${p.depth}M${-p.width / 2} -20h16v40h-16M${p.width / 2} -20h-16v40h16`} />
                  </g>
                )}
                {edit && !field && !stadium && <path fill="#c5ecda" d={`M-3 ${p.depth / 2 - 3}h6l-3 3Z`} />}
              </g>
              {edit && (
                <text
                  stroke="none"
                  textAnchor="middle"
                  x={p.x}
                  y={stadium ? p.z - p.depth / 2 + 17 : p.z + 1.4}
                  fontWeight={650}
                  fill="white"
                  fontSize={Math.min(5.5, (a.width - 3) / (p.row.name.length * 0.56))}
                >
                  {p.row.name}
                </text>
              )}
            </g>
          );
        })}
      {ghost && (
        <rect
          {...rect(ghost.box)}
          fill={ghost.invalid ? "#e35446" : "#83f6bf"}
          fillOpacity=".55"
          stroke="white"
          strokeWidth=".75"
          pointerEvents="none"
        />
      )}
    </svg>
  );
}
