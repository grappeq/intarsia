// A section through the line a V-bit or a ball end mill cuts along a contour,
// with the bit at the bottom of it (a V in a V, a ball in a round bottom): drawn to scale, so that the line's width and its depth
// show what they give each other. The width of the material beside it is a sketch.

import { useId } from "react";
import type { Tool } from "../core/types";
import { fmt, grooveReach, grooveWidth } from "../state/model";

/** Which number to mark out: that of the field being typed in. */
export type GrooveHot = "depth" | "width" | "start" | null;

const round2 = (v: number) => Math.round(v * 100) / 100;

/** The material's edges, the bit's axis, where the surface lies and where the bit is cut off above it, in the picture's own units. */
const [LEFT, RIGHT, AXIS, SURFACE, TOP] = [8, 196, 102, 46, 30];

/**
 * `depth` is how deep the bit's tip runs below the surface, and `start` how
 * deep the cut starts, where the material above is gone already (dashed): the
 * line is as wide as the bit is at that level.
 */
export function GrooveDiagram({
  bit,
  depth,
  start = 0,
  thickness,
  hot,
  blocked,
}: {
  bit: Tool;
  depth: number;
  start?: number;
  thickness: number;
  hot: GrooveHot;
  /** The line cannot be cut as it stands. */
  blocked: boolean;
}) {
  const clip = useId();
  const from = Math.min(Math.max(start, 0), depth);
  const cut = depth - from;
  const tip = (bit.tipDiameter ?? 0) / 2;
  const half = grooveWidth(bit, cut) / 2;
  const ball = bit.kind === "ball_end";
  const slope = cut > 0 ? (half - tip) / cut : 0;
  // Nothing to draw to scale for a bit without an angle, or a line without a depth.
  if (!(depth > 0) || !(cut > 0) || !(ball ? half > 0 : slope > 0) || !Number.isFinite(half) || !(bit.diameter > 0)) return null;
  const floor = Math.max(Math.min(thickness, depth + Math.max(1, 0.3 * depth)), depth + 0.3);
  const s = Math.min(120 / floor, 70 / half);
  const X = (mm: number) => AXIS + mm * s;
  const Y = (mm: number) => SURFACE + mm * s;
  // High enough for the labels beside a line that is wide and shallow.
  const H = Math.max(Y(floor) + 8, Y(0) + 38);
  // A ball's line is its round bottom, and straight walls above the ball's middle where the cut is deeper than its radius.
  const radius = bit.diameter / 2;
  const [round, middle] = [radius * s, Y(depth - radius)];
  const straight = ball && cut > radius;
  const solid = ball
    ? `M${LEFT} ${Y(from)}H${X(-half)}${straight ? `V${middle}` : ""}A${round} ${round} 0 0 0 ${X(half)} ${straight ? middle : Y(from)}${straight ? `V${Y(from)}` : ""}H${RIGHT}V${Y(floor)}H${LEFT}Z`
    : `M${LEFT} ${Y(from)}H${X(-half)}L${X(-tip)} ${Y(depth)}H${X(tip)}L${X(half)} ${Y(from)}H${RIGHT}V${Y(floor)}H${LEFT}Z`;
  // The bit: its cone up to where it is as wide as its shank end, then straight up; a ball's hemisphere and then straight up.
  const shoulder = depth - Math.max(radius - tip, 0) / slope;
  const top = (TOP - SURFACE) / s;
  const body = ball
    ? `M${X(-radius)} ${middle}A${round} ${round} 0 0 0 ${X(radius)} ${middle}V${TOP}H${X(-radius)}Z`
    : shoulder > top
      ? `M${X(-tip)} ${Y(depth)}L${X(-radius)} ${Y(shoulder)}V${TOP}H${X(radius)}V${Y(shoulder)}L${X(tip)} ${Y(depth)}Z`
      : `M${X(-tip)} ${Y(depth)}L${X(-tip - (depth - top) * slope)} ${TOP}H${X(tip + (depth - top) * slope)}L${X(tip)} ${Y(depth)}Z`;
  // Where the cutting edges end, in a line deeper than they reach.
  const reach = grooveReach(bit);
  const edges = cut > reach + 1e-9 ? Math.max(Y(depth - reach), TOP + 2) : null;

  const mark = (of: GrooveHot, extra = "") => `ch-dim${extra}${hot === null ? "" : of === hot ? " hot" : " faint"}`;
  const across = (x0: number, x1: number, y: number) => `M${x0} ${y - 3}V${y + 3}M${x0} ${y}H${x1}M${x1} ${y - 3}V${y + 3}`;
  const upright = (x: number, y0: number, y1: number) => `M${x - 3} ${y0}H${x + 3}M${x} ${y0}V${y1}M${x - 3} ${y1}H${x + 3}`;
  // Right of the material: the depth from the surface; and for a line that starts below it, nearer the material, the start and the cut itself.
  const [near, far] = [RIGHT + 10, RIGHT + 80];
  const cutY = Math.min(Math.max((Y(from) + Y(depth)) / 2 + 4, Y(0) + 22), H - 4);

  return (
    <figure className={`diagram${blocked ? " blocked" : ""}`}>
      <svg viewBox={`0 0 320 ${H}`} role="img" aria-label={`Section through the line, with the ${ball ? "ball end mill" : "V-bit"} at the bottom of it`}>
        <defs>
          <clipPath id={clip}>
            <rect x={LEFT} y={TOP} width={RIGHT - LEFT} height={H} />
          </clipPath>
        </defs>
        {from > 0 && <rect className="ch-gone" x={LEFT} y={Y(0)} width={RIGHT - LEFT} height={Y(from) - Y(0)} />}
        <path className="base-body" d={solid} />
        <path className="ch-bit" clipPath={`url(#${clip})`} d={body} />
        {edges !== null && <path className="dr-short" d={`M${LEFT + 4} ${edges}H${RIGHT - 4}`} />}
        <g className={mark("width")}>
          <path d={across(X(-half), X(half), 20)} />
          <text x={AXIS} y={13} textAnchor="middle">
            {fmt(round2(2 * half))} wide
          </text>
        </g>
        {from > 0 ? (
          <>
            <g className={mark("start")}>
              <path d={upright(near, Y(0), Y(from))} />
              <text x={near + 7} y={Math.min((Y(0) + Y(from)) / 2 + 4, cutY - 12)}>
                {fmt(start)} start
              </text>
            </g>
            <g className={mark("depth")}>
              <path d={upright(near, Y(from), Y(depth))} />
              <text x={near + 7} y={cutY}>
                {fmt(round2(cut))} cut
              </text>
            </g>
            <g className={mark("depth")}>
              <path d={upright(far, Y(0), Y(depth))} />
              <text x={far + 6} y={(Y(0) + Y(depth)) / 2 + 4}>
                {fmt(round2(depth))}
              </text>
            </g>
          </>
        ) : (
          <g className={mark("depth")}>
            <path d={upright(near, Y(0), Y(depth))} />
            <text x={near + 7} y={(Y(0) + Y(depth)) / 2 + 4}>
              {fmt(round2(depth))} deep
            </text>
          </g>
        )}
      </svg>
    </figure>
  );
}
