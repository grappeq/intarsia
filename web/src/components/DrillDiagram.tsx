// A section through one hole of a drilling, with the tool at the bottom of
// it: drawn to scale, so that the tool's width, a drill's point and the depth
// show what they give without a sentence saying so. The width of the material
// beside the hole is a sketch.

import { useId } from "react";
import type { Tool } from "../core/types";
import { drillSection, fmt, tooDeepFor } from "../state/model";

/** Which number to mark out: that of the field being typed in. */
export type DrillHot = "depth" | "start" | null;

const round2 = (v: number) => Math.round(v * 100) / 100;

/** The material's edges, the hole's axis, where the surface lies and where the tool is cut off above it, in the picture's own units. */
const [LEFT, RIGHT, AXIS, SURFACE, TOP] = [8, 196, 102, 46, 30];

/**
 * `tool` is a drill, or an end mill, which has no point. `depth` is null for
 * a hole right through the stock, which then ends in the spoilboard; with
 * `fullWidth` it is the depth of the hole at its full width, and the point
 * goes on below. `start` is how deep the holes start, where the material above
 * is gone already (dashed): the hole itself is then only what is drilled
 * below it, which is marked out beside the depth from the surface.
 */
export function DrillDiagram({
  tool,
  depth,
  fullWidth = false,
  start = 0,
  thickness,
  throughCut,
  clearance = 0,
  hot,
  blocked,
}: {
  tool: Tool;
  depth: number | null;
  fullWidth?: boolean;
  start?: number;
  thickness: number;
  throughCut: number;
  /** The plunge height: how far above where the holes start the tool begins to feed. */
  clearance?: number;
  hot: DrillHot;
  /** The holes cannot be drilled as they stand. */
  blocked: boolean;
}) {
  const clip = useId();
  const { point, bottom, full, through } = drillSection(tool, depth, thickness, throughCut, fullWidth);
  const r = tool.diameter / 2;
  // Nothing to draw to scale for a tool without a width, or with a point no real drill has: one over ten times as long as the drill is wide.
  if (!(r > 0) || !(bottom > 0) || !(point >= 0) || !Number.isFinite(bottom) || point > 20 * r) return null;
  // What of the stock is drawn: all of a hole through it and a little spoilboard, or as much as shows a blind hole's floor.
  const below = through ? bottom + Math.max(0.6, 0.12 * bottom) : Math.min(thickness, bottom + Math.max(1, 0.3 * bottom));
  const floor = Math.max(below, bottom + 0.3);
  const s = Math.min(120 / floor, 36 / r);
  const X = (mm: number) => AXIS + mm * s;
  const Y = (mm: number) => SURFACE + mm * s;
  // High enough for the labels beside a hole that is wide and shallow, which would else fall off the bottom.
  const H = Math.max(Y(floor) + 8, Y(0) + 38);
  const from = Math.min(Math.max(start, 0), bottom);
  // The hole where it begins: as wide as the tool, or as a drill's point is there.
  const mouth = point > 0 ? Math.min(r, ((bottom - from) * r) / point) : r;
  const knee = Math.max(full, from);
  // The hole's outline from its left lip down to the point, or across the flat floor, and up to the right lip.
  const hole = `${knee > from ? `V${Y(knee)}` : ""}L${X(0)} ${Y(bottom)}L${X(mouth)} ${Y(knee)}`;
  const solid = through
    ? `M${LEFT} ${Y(from)}H${X(-r)}V${Y(thickness)}H${LEFT}ZM${RIGHT} ${Y(from)}H${X(r)}V${Y(thickness)}H${RIGHT}Z`
    : `M${LEFT} ${Y(from)}H${X(-mouth)}${hole}V${Y(from)}H${RIGHT}V${Y(floor)}H${LEFT}Z`;
  const spoil = through ? `M${LEFT} ${Y(thickness)}H${X(-r)}V${Y(full)}L${X(0)} ${Y(bottom)}L${X(r)} ${Y(full)}V${Y(thickness)}H${RIGHT}V${Y(floor)}H${LEFT}Z` : null;
  const body = `M${X(0)} ${Y(bottom)}L${X(-r)} ${Y(full)}V${TOP}H${X(r)}V${Y(full)}Z`;
  // Where the cutting edges end, in a hole deeper than they reach.
  const flutes = tool.fluteLength !== undefined && tooDeepFor(tool, bottom, start, clearance) ? Math.max(Y(bottom - tool.fluteLength), TOP + 2) : null;

  const mark = (of: DrillHot | "tool", extra = "") => `ch-dim${extra}${hot === null ? "" : of === hot ? " hot" : " faint"}`;
  const across = (x0: number, x1: number, y: number) => `M${x0} ${y - 3}V${y + 3}M${x0} ${y}H${x1}M${x1} ${y - 3}V${y + 3}`;
  const upright = (x: number, y0: number, y1: number) => `M${x - 3} ${y0}H${x + 3}M${x} ${y0}V${y1}M${x - 3} ${y1}H${x + 3}`;
  // On the material left of the hole: how deep it is full width, or the stock it goes through. An end mill's hole is full width all the way.
  const beside = through ? thickness : full;
  const besideY = Math.min(Math.max((Y(0) + Y(beside)) / 2 + 4, Y(from) + 13), Y(floor) - 4);
  // Right of the material: the depth from the surface; and for holes that start below it, nearer the material, the start and the hole itself.
  const [near, far] = [RIGHT + 10, RIGHT + 80];
  const holeY = Math.min(Math.max((Y(from) + Y(bottom)) / 2 + 4, Y(0) + 22), H - 4);
  // A label with its word while there is room for both, else the number alone: about 6 units a letter.
  const fitted = (word: string, value: number, room: number) => {
    const number = fmt(round2(value));
    return (word.length + 1 + number.length) * 6 <= room ? `${word} ${number}` : number;
  };

  return (
    <figure className={`diagram${blocked ? " blocked" : ""}`}>
      <svg viewBox={`0 0 320 ${H}`} role="img" aria-label="Section through a hole, with the tool at the bottom of it">
        <defs>
          <clipPath id={clip}>
            <rect x={LEFT} y={TOP} width={RIGHT - LEFT} height={H} />
          </clipPath>
        </defs>
        {from > 0 && <rect className="ch-gone" x={LEFT} y={Y(0)} width={RIGHT - LEFT} height={Y(from) - Y(0)} />}
        {spoil && <path className="dr-spoil" d={spoil} />}
        <path className="base-body" d={solid} />
        <path className="ch-bit" clipPath={`url(#${clip})`} d={body} />
        {flutes !== null && <path className="dr-short" d={`M${X(-r) - 4} ${flutes}H${X(r) + 4}`} />}
        <g className={mark("tool")}>
          <path d={across(X(-r), X(r), 20)} />
          <text x={AXIS} y={13} textAnchor="middle">
            Ø{fmt(tool.diameter)}
          </text>
        </g>
        {from > 0 ? (
          <>
            <g className={mark("start")}>
              <path d={upright(near, Y(0), Y(from))} />
              <text x={near + 7} y={Math.min((Y(0) + Y(from)) / 2 + 4, holeY - 12)}>
                {fmt(start)} start
              </text>
            </g>
            <g className={mark("depth")}>
              <path d={upright(near, Y(from), Y(bottom))} />
              <text x={near + 7} y={holeY}>
                {fmt(round2(bottom - from))} hole
              </text>
            </g>
            <g className={mark("depth")}>
              <path d={upright(far, Y(0), Y(bottom))} />
              <text x={far + 6} y={(Y(0) + Y(bottom)) / 2 + 4}>
                {fmt(round2(bottom))}
              </text>
            </g>
          </>
        ) : (
          <g className={mark("depth")}>
            <path d={upright(near, Y(0), Y(bottom))} />
            <text x={near + 7} y={(Y(0) + Y(bottom)) / 2 + 4}>
              {fmt(round2(bottom))} deep
            </text>
          </g>
        )}
        {point > 0 && (
          <g className={mark("tool", " on-material")}>
            <path d={upright(X(r) + 9, Math.max(Y(full), TOP), Y(bottom))} />
            <text x={X(r) + 16} y={Math.min(Math.max((Y(full) + Y(bottom)) / 2 + 4, Y(from) + 13), Y(floor) - 4)}>
              {fitted("point", point, RIGHT + 14 - (X(r) + 16))}
            </text>
          </g>
        )}
        {beside > from && (through || point > 0) && (
          <g className={mark(through ? "tool" : "depth", " on-material")}>
            <path d={upright(X(-r) - 9, Y(0), Y(beside))} />
            <text x={X(-r) - 16} y={besideY} textAnchor="end">
              {fitted(through ? "stock" : "full", beside, X(-r) - 16 - LEFT)}
            </text>
          </g>
        )}
      </svg>
      {!through && point > 0 && full <= from && <figcaption>The point is {fmt(round2(point))} mm long: this hole never gets as wide as the drill.</figcaption>}
    </figure>
  );
}
