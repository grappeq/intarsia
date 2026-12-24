// The bodies of a part. A STEP file may hold several: the reader gives their
// triangles body by body, and a placed part is of all of them together or of
// one. Free of the window, the reader and the core, so that it can be tested.

import type { PlacedModel } from "../core/types";
import type { ReadPart } from "./reader";
import { stoodBoxOf } from "./stance";
import { TURN, type Up } from "./turn";

type Bodied = Pick<ReadPart, "triangles" | "starts" | "size">;

/** How many bodies of a part can be placed by themselves: those the reader told apart, or one. */
export function bodyCount(part: Pick<ReadPart, "starts">): number {
  return part.starts && part.starts.length > 1 ? part.starts.length : 1;
}

/**
 * Which of a part's triangles are of a body, counted from 0 in the file's order: from which triangle up to which, the last not
 * among them. `null` for all of the part, which is what no body means. Fails for a body the file does not have.
 */
export function bodyRange(part: Pick<ReadPart, "triangles" | "starts">, body: number | undefined): [number, number] | null {
  if (body === undefined) return null;
  const count = bodyCount(part);
  if (!Number.isInteger(body) || body < 0 || body >= count) throw new Error(count === 1 ? "This file has one body, which is all of it." : `This file has ${count} bodies, counted from 0, and no body ${body}.`);
  // One body is all of the part, whether the reader gave its start or not.
  if (!part.starts || count === 1) return null;
  return [part.starts[body], body + 1 < count ? part.starts[body + 1] : part.triangles.length / 9];
}

type P3 = [number, number, number];

/** The box round a body of a part, or round all of it, in the axes of the file: its lowest and its highest corner, mm. Null for a body without a triangle. */
export function bodyBox(part: Pick<ReadPart, "triangles" | "starts">, body: number | undefined): [P3, P3] | null {
  const range = bodyRange(part, body) ?? [0, part.triangles.length / 9];
  if (range[1] <= range[0]) return null;
  const low: P3 = [Infinity, Infinity, Infinity];
  const high: P3 = [-Infinity, -Infinity, -Infinity];
  for (let i = range[0] * 9; i < range[1] * 9; i++) {
    const value = part.triangles[i];
    if (value < low[i % 3]) low[i % 3] = value;
    if (value > high[i % 3]) high[i % 3] = value;
  }
  return [low, high];
}

/** The size of the box round a body of a part, or round all of it, along the file's x, y and z, mm. */
export function bodySize(part: Bodied, body: number | undefined): [number, number, number] {
  // All of the part: as the reader said it.
  if (!bodyRange(part, body)) return [part.size[0], part.size[1], part.size[2]];
  const box = bodyBox(part, body);
  // A body without a triangle has no size.
  return box ? [box[1][0] - box[0][0], box[1][1] - box[0][1], box[1][2] - box[0][2]] : [0, 0, 0];
}

/** A box of the file's axes as it stands with `up` up: its lowest and highest corner along x and y. */
function stoodBox([low, high]: [P3, P3], up: Up): [[number, number], [number, number]] {
  const corners = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => TURN[up]({ x: i & 1 ? high[0] : low[0], y: i & 2 ? high[1] : low[1], z: i & 4 ? high[2] : low[2] }));
  return [
    [Math.min(...corners.map((p) => p.x)), Math.min(...corners.map((p) => p.y))],
    [Math.max(...corners.map((p) => p.x)), Math.max(...corners.map((p) => p.y))],
  ];
}

/**
 * Where the corner of a body's box lies from the corner of the box of all of the part, along the stock's x and y, when the part
 * stands with `up` up, tilted by `tilt`, and is turned by `turn` degrees: by so much a part that is made to be of that body alone is moved, so that the
 * body stays where it lay among the others. Nothing for all of the part, and for a body without a triangle.
 */
export function bodyOffset(part: Pick<ReadPart, "triangles" | "starts">, body: number | undefined, up: Up, turn = 0, tilt?: PlacedModel["tilt"]): [number, number] {
  const range = bodyRange(part, body);
  if (!range) return [0, 0];
  // Tilted, the triangles are stood: the corners of their box in the file's axes would stand for more than the part.
  const stood = (which: readonly [number, number], name: number | undefined): [[number, number], [number, number]] | null => {
    if (tilt) {
      const box = stoodBoxOf(part.triangles, which, { up, tilt });
      return box && [[box[0][0], box[0][1]], [box[1][0], box[1][1]]];
    }
    const box = bodyBox(part, name);
    return box && stoodBox(box, up);
  };
  const [whole, mine] = [stood([0, part.triangles.length / 9], undefined), stood(range, body)];
  if (!whole || !mine) return [0, 0];
  const angle = (turn * Math.PI) / 180;
  const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
  // The corners of a box, counted from the lowest corner of the whole as it stands, turned about that corner: the least of them
  // along each axis is the corner of the box round the turned box, which is what a part's place names.
  const corner = ([low, high]: [[number, number], [number, number]]): [number, number] => {
    const turned = [
      [low[0], low[1]],
      [high[0], low[1]],
      [high[0], high[1]],
      [low[0], high[1]],
    ].map(([x, y]) => [(x - whole[0][0]) * cos - (y - whole[0][1]) * sin, (x - whole[0][0]) * sin + (y - whole[0][1]) * cos]);
    return [Math.min(...turned.map((p) => p[0])), Math.min(...turned.map((p) => p[1]))];
  };
  const [ofWhole, ofMine] = [corner(whole), corner(mine)];
  return [ofMine[0] - ofWhole[0], ofMine[1] - ofWhole[1]];
}

/** True for what the starts of a part's bodies can be: whole triangles, the first at 0, each later than the one before and within the part, so that every body has a triangle. */
export function areStarts(starts: unknown, triangles: number): starts is number[] {
  return Array.isArray(starts) && starts.length > 0 && starts[0] === 0 && starts.every((start, i) => Number.isInteger(start) && (i === 0 || start > starts[i - 1]) && start < triangles);
}

/**
 * The triangles a question to the core is about: all of a part's, nine numbers each, or those `range` names, from which triangle
 * up to which. A view of the same numbers, not a copy. Fails for a range that is not within the part.
 */
export function rangeOf(triangles: Float32Array, range: readonly [number, number] | null): Float32Array {
  if (!range) return triangles;
  const [from, to] = range;
  if (!Number.isInteger(from) || !Number.isInteger(to) || from < 0 || to < from || to * 9 > triangles.length) throw new Error("The part has no such triangles.");
  return triangles.subarray(from * 9, to * 9);
}
