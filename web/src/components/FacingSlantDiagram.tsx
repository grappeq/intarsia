// A facing with the bar at a slant: the bar's section as the step stands, seen from the free end, and the levels of the facing's
// numbers across it. No sum of what comes off: the core gives none.

import { useId } from "react";
import type { Step } from "../core/types";
import { saidOfStep } from "../model/slant";
import { sidesNow } from "../model/sidesNow";
import { SECTION } from "../state/axisTurnPanel";
import { fmt } from "../state/model";
import { useApp } from "../state/store";
import { useMaterialHeld } from "../state/useMaterialHeld";
import { useStepSides } from "../state/useStepSides";
import type { FacingHot } from "./FacingDiagram";
import { facingSlantDrawing } from "./facingSlant";
import "./axisTurnPanel.css";

/** How far apart two labels on the same side are kept. */
const APART = 13;

export function FacingSlantDiagram({ step, above, start, depth, hot }: { step: Step; above: number; start: number; depth: number; hot: FacingHot }) {
  const { project } = useApp();
  const sides = useStepSides();
  const swept = useMaterialHeld()?.sweptDiameter;
  const clip = useId();
  const { angle } = saidOfStep(sidesNow(sides, project.steps).find((side) => side.stepId === step.id));
  const design = project.design;
  if (angle === null || !swept || !design) return null;
  const bar = project.base.bar === "round" ? "round" : "rectangular";
  const sizes = { bar, width: design.height * design.scale, thickness: project.base.thickness, swept } as const;
  const d = facingSlantDrawing(sizes, angle, above, start, depth);
  const { section: s } = d;
  const { cx, cy, width, height } = SECTION;
  const [left, right] = [cx - s.swept - 6, cx + s.swept + 6];
  const mark = (of: FacingHot) => `ch-dim${hot === null ? "" : of === hot ? " hot" : " faint"}`;
  const across = (y: number) => `M${left} ${y}H${right}`;
  const shape = s.corners ? <polygon points={s.corners.map((p) => p.join(",")).join(" ")} /> : <circle cx={cx} cy={cy} r={s.round!.r} />;

  return (
    <figure className="diagram">
      <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={`The bar's section turned to ${angle}°: where the facing cuts`}>
        <clipPath id={clip}>{shape}</clipPath>
        <g className="axis-bar">{shape}</g>
        {d.band && <rect className="face-cut" clipPath={`url(#${clip})`} x="0" y={d.band.top} width={width} height={Math.max(d.band.height, 1.5)} />}
        <g className="ch-dim">
          <path d={across(d.surface)} strokeDasharray="2 3" />
          <text x={left - 4} y={d.surface + 4} textAnchor="end">
            0
          </text>
        </g>
        {d.from !== null && (
          <g className={mark("start")}>
            <path d={across(d.from)} strokeDasharray="5 3" />
            <text x={left - 4} y={Math.max(d.from + 4, d.surface + APART + 4)} textAnchor="end">
              from {fmt(start)}
            </text>
          </g>
        )}
        {d.above !== null && (
          <g className={mark("above")}>
            <path d={across(d.above)} strokeDasharray="5 3" />
            <text x={left - 4} y={Math.min(d.above + 4, d.surface - APART + 4)} textAnchor="end">
              {fmt(above)} above
            </text>
          </g>
        )}
        <g className={mark("depth")}>
          <path d={across(d.cut)} />
          <text x={right + 4} y={d.cut + 4}>
            {depth >= 0 ? `${fmt(depth)} below` : `${fmt(-depth)} above`}
          </text>
        </g>
        <g className="ch-dim">
          <text x="4" y={height - 4}>
            front
          </text>
          <text x={width - 4} y={height - 4} textAnchor="end">
            back
          </text>
        </g>
      </svg>
      <figcaption>
        The bar from its free end. 0 is the highest the uncut bar reaches.
        {d.from !== null ? ` The material above ${fmt(start)} mm below it is gone already.` : ""}
      </figcaption>
    </figure>
  );
}
