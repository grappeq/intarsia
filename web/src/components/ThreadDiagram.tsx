// A section through one hole of a thread step, drawn to scale from the numbers (`threadSection`): the hole as it was drilled, the
// thread's profile on both walls, the thread mill at the bottom of its climb on the last pass, how far out the teeth reach in each
// pass, and the line where the tool's reach ends. The thread is worked out from the numbers, not from the simulated stock, which
// cannot hold an undercut. The material beside the hole is a sketch.

import { useId } from "react";
import { fmt } from "../state/model";
import type { Section } from "../model/threads";

/** Which number to mark out: that of the field being typed in. */
export type ThreadHot = "length" | "start" | "hole" | null;

const round2 = (v: number) => Math.round(v * 100) / 100;

/** The picture's width, the axis, where the surface lies and where the tool is cut off above it, in the picture's own units. */
const [WIDE, AXIS, SURFACE, TOP] = [320, 160, 48, 30];

export function ThreadDiagram({ section, name, toolName, start, hot, blocked }: { section: Section; name: string; toolName?: string; start: number; hot: ThreadHot; blocked: boolean }) {
  const clip = useId();
  const { bottom, through, thickness, holeRadius, radius, floor, grooves, passes, tool, halfWidth } = section;
  if (!(radius > 0) || !(bottom > 0) || !Number.isFinite(bottom)) return null;
  // The material shown reaches to the walls with some left over, and as deep as the stock, with a little spoilboard under a hole through it.
  const s = Math.min(150 / halfWidth, 130 / floor, 60);
  const X = (mm: number) => AXIS + mm * s;
  const Y = (mm: number) => SURFACE + mm * s;
  const left = Math.max(AXIS - halfWidth * s, 4);
  const right = Math.min(AXIS + halfWidth * s, WIDE - 4);
  const H = Y(floor) + 10;
  // The hole drilled: right through, or to a little under the thread's end.
  const holeBottom = through ? thickness + 0.6 : Math.min(bottom + 0.2, thickness);
  const air = `M${X(-holeRadius)} ${Y(0)}V${Y(holeBottom)}H${X(holeRadius)}V${Y(0)}Z`;
  const wall = (g: Section["grooves"][number]) => `M${X(g.side * holeRadius)} ${Y(g.a)}L${X(g.side * radius)} ${Y(g.from)}L${X(g.side * radius)} ${Y(g.to)}L${X(g.side * holeRadius)} ${Y(g.b)}Z`;
  const body = tool ? toolOutline(section, X, Y) : null;
  const upright = (x: number, y0: number, y1: number) => `M${x - 3} ${y0}H${x + 3}M${x} ${y0}V${y1}M${x - 3} ${y1}H${x + 3}`;
  const across = (x0: number, x1: number, y: number) => `M${x0} ${y - 3}V${y + 3}M${x0} ${y}H${x1}M${x1} ${y - 3}V${y + 3}`;
  const mark = (of: ThreadHot | "tool") => `ch-dim${hot === null ? "" : of === hot ? " hot" : " faint"}`;
  const end = Math.min(bottom, thickness);

  return (
    <figure className={`diagram${blocked ? " blocked" : ""}`}>
      <svg viewBox={`0 0 ${WIDE} ${H}`} role="img" aria-label={`Section through a hole with ${name} cut in its wall, and the thread mill at the bottom`}>
        <defs>
          <clipPath id={clip}>
            <rect x={0} y={TOP} width={WIDE} height={H} />
          </clipPath>
        </defs>
        {through && <rect className="dr-spoil" x={left} y={Y(thickness)} width={right - left} height={Y(floor) - Y(thickness)} />}
        <rect className="base-body" x={left} y={Y(0)} width={right - left} height={Y(thickness) - Y(0)} />
        {start > 0 && <rect className="ch-gone" x={left} y={Y(0)} width={right - left} height={Y(start) - Y(0)} />}
        <path className="th-air" d={air} />
        {grooves.map((g, i) => (
          <path key={i} className="th-air" d={wall(g)} />
        ))}
        <path className="th-axis" d={`M${AXIS} ${TOP - 6}V${H - 4}`} />
        {passes.map((reach, i) => (
          <g key={i}>
            <path className="th-pass" d={`M${X(reach)} ${Y(start)}V${Y(end)}`} />
            {passes.length > 1 && (
              <text className="th-pass-no" x={X(reach)} y={Y(start) - 4} textAnchor="middle">
                {i + 1}
              </text>
            )}
          </g>
        ))}
        {body && <path className="ch-bit" clipPath={`url(#${clip})`} d={body} />}
        {tool?.short && tool.reachTo !== null && <path className="dr-short" d={`M${X(tool.axis - tool.shankHalf) - 4} ${Y(tool.reachTo)}H${X(tool.axis + tool.shankHalf) + 4}`} />}
        <g className={mark("tool")}>
          <path d={across(X(-radius), X(radius), 20)} />
          <text x={X(-radius)} y={13}>
            Ø{fmt(round2(2 * radius))} thread
          </text>
        </g>
        <g className={mark("hole")}>
          <path d={across(X(-holeRadius), X(holeRadius), Y(0) + 11)} />
          <text x={X(holeRadius) + 5} y={Y(0) + 15}>
            Ø{fmt(round2(2 * holeRadius))}
          </text>
        </g>
        <g className={mark("length")}>
          <path d={upright(left + 8, Y(start), Y(end))} />
          <text x={left + 15} y={(Y(start) + Y(end)) / 2 + 4}>
            {fmt(round2(bottom - start))} mm
          </text>
        </g>
        {start > 0 && (
          <g className={mark("start")}>
            <path d={upright(right - 8, Y(0), Y(start))} />
            <text x={right - 15} y={(Y(0) + Y(start)) / 2 + 4} textAnchor="end">
              {fmt(round2(start))} start
            </text>
          </g>
        )}
      </svg>
      {toolName && <figcaption>{toolName}, on its last pass.</figcaption>}
    </figure>
  );
}

/** The thread mill's outline for the picture: its shank, neck and ring of teeth with the flat on a tooth, as a path, cut off above. */
function toolOutline(section: Section, X: (mm: number) => number, Y: (mm: number) => number): string | null {
  const { tool, bottom } = section;
  if (!tool) return null;
  const top = -(SURFACE - TOP) / Math.max((Y(1) - Y(0)) || 1, 1e-9);
  const { axis, half, neckHalf, shankHalf, teethTop, middle, flat } = tool;
  // Where the neck widens to the shank, where the tool's reach is known: else the shank goes straight up from the neck.
  const widens = tool.reachTo === null ? top : Math.max(tool.reachTo, top);
  const side = (sign: 1 | -1): [number, number][] => [
    [axis + sign * shankHalf, top],
    [axis + sign * shankHalf, Math.max(widens - 0.4, top)],
    [axis + sign * neckHalf, widens],
    [axis + sign * neckHalf, teethTop],
    [axis + sign * half, middle - flat / 2],
    [axis + sign * half, middle + flat / 2],
    [axis + sign * neckHalf, bottom],
  ];
  const points = [...side(-1), ...side(1).reverse()];
  return `M${points.map(([x, z]) => `${X(x).toFixed(1)} ${Y(z).toFixed(1)}`).join("L")}Z`;
}
