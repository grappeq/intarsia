// How a part stands before it is turned about the upright axis: the side of its file that is up, and its tilt, as the core's
// `tilt::Stance` has it, and which size of it stands so. Everything that tells one standing from another asks here, so that two
// tilts, or two sizes, are never taken for one. The size is only told apart here: a part's points are of its size already.
// Free of the window and the core.

import type { PlacedModel, Up } from "../core/types";
import { scaleOf } from "./scaledPart";
import { TURN } from "./turn";

export type Stance = { up: Up; tilt?: PlacedModel["tilt"]; scale?: number };

type P3 = [number, number, number];

/** How near two angles of a tilt are the same tilt, degrees: what a sum can leave of one, far under what moves a part. */
export const SAME_TILT = 1e-9;

/**
 * How a part stands, as a text part of every key: the side up, after it the scale where the part is not of its file's size, and
 * the tilt where there is one, each to the last digit. As in its file and untilted, the side alone.
 */
export function stanceOf({ up, tilt, scale }: Stance): string {
  const sized = scaleOf({ scale }) === 1 ? up : `${up}*${scale}`;
  // Never "-0": a template writes it as "0".
  return tilt ? `${sized}~${tilt[0]}~${tilt[1]}` : sized;
}

/** Whether two placings stand the same way and are of one size, but for what a sum leaves of a tilt. */
export function sameStance(a: Stance, b: Stance): boolean {
  if (a.up !== b.up || scaleOf(a) !== scaleOf(b) || !a.tilt !== !b.tilt) return false;
  return !a.tilt || a.tilt.every((v, i) => Math.abs(v - b.tilt![i]) <= SAME_TILT);
}

/** The sine and the cosine of an angle, exact at each quarter turn, as the core's. */
function sinCos(degrees: number): [number, number] {
  if (degrees % 90 === 0) {
    const quarter = (((degrees / 90) % 4) + 4) % 4;
    return [[0, 1, 0, -1][quarter], [1, 0, -1, 0][quarter]];
  }
  const radians = (degrees * Math.PI) / 180;
  return [Math.sin(radians), Math.cos(radians)];
}

/** What takes a point of the file to where it is once the part stands: stood by `up`, then tilted about X and about Y. */
export function standingPoint({ up, tilt }: Stance): (p: P3) => P3 {
  const [sx, cx] = sinCos(tilt?.[0] ?? 0);
  const [sy, cy] = sinCos(tilt?.[1] ?? 0);
  return ([x, y, z]) => {
    const p = TURN[up]({ x, y, z });
    if (!tilt) return [p.x, p.y, p.z];
    // Ry · Rx, row by row.
    return [cy * p.x + sy * sx * p.y + sy * cx * p.z, cx * p.y - sx * p.z, -sy * p.x + cy * sx * p.y + cy * cx * p.z];
  };
}

/**
 * The box round triangles of a file, nine numbers each, as a part of them stands: its lowest and highest corner, the core's
 * `own_box`. `range` is from which triangle up to which. Null for none. A tilted box is no box, so it is the triangles that
 * are stood, not the corners of their box.
 */
export function stoodBoxOf(triangles: ArrayLike<number>, range: readonly [number, number], stance: Stance): [P3, P3] | null {
  if (range[1] <= range[0]) return null;
  const stand = standingPoint(stance);
  const low: P3 = [Infinity, Infinity, Infinity];
  const high: P3 = [-Infinity, -Infinity, -Infinity];
  for (let i = range[0] * 9; i < range[1] * 9; i += 3) {
    const p = stand([triangles[i], triangles[i + 1], triangles[i + 2]]);
    for (let k = 0; k < 3; k++) {
      if (p[k] < low[k]) low[k] = p[k];
      if (p[k] > high[k]) high[k] = p[k];
    }
  }
  return [low, high];
}
