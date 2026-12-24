// Where the round handles of the Rotate mode lie, in a view: each on its own ring or line, within what is seen, clear of the floating
// buttons, of the point turned about and of the other handles. It stays where it was let go when that will do; else it goes round its
// ring to the nearest place that does, and where none does, onto a smaller ring; onto a wider one where the point turned about is
// itself under the buttons or out of view. Free of the window and of three.js.

import type { Spot } from "./turnAngles";
import type { Axis } from "./turnRings";

/** A box of the view: left, top, right, bottom. */
export type Rect = readonly [number, number, number, number];

/** Whether two boxes lie over one another. */
export const overlaps = (a: Rect, b: Rect): boolean => a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];

export interface HandlePlace {
  /** Where on its ring, degrees from the ring frame's `b`. */
  degrees: number;
  /** The radius of its ring, mm. */
  radius: number;
}

/** The smaller rings tried where the full one has no place, as shares of it. */
const SMALLER = [1, 0.8, 0.65, 0.5, 0.4, 0.3];
/** The wider rings tried after those, where the point turned about lies under something that floats over the view, or past its edge. */
const WIDER = [1.25, 1.5, 2, 2.5, 3, 4];
/** How far from where it lies a handle is moved at a time, degrees. */
const STEP = 5;
/** A handle moves at least this share of its ring's radius on the screen for each radian, so that a drag along a line turns it. */
const LEAST_PACE = 0.35;

export function placeHandles(view: {
  axes: readonly Axis[];
  /** Where each handle was let go. */
  prefer: Record<Axis, number>;
  /** The radius of the rings, mm. */
  radius: number;
  /** The point turned about, on the screen. */
  dot: Spot;
  /** Where on the screen a handle is. */
  spot(axis: Axis, degrees: number, radius: number): Spot;
  inside: Rect;
  blocked: readonly Rect[];
  /** How far round its middle a handle is taken hold of. */
  reach: number;
}): Record<Axis, HandlePlace> {
  const { axes, prefer, radius, dot, spot, inside, blocked, reach } = view;
  const apart = 2 * reach;
  const far = (a: Spot, b: Spot) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  const seen = ([x, y]: Spot) => x >= inside[0] + reach && x <= inside[2] - reach && y >= inside[1] + reach && y <= inside[3] - reach;
  const clear = ([x, y]: Spot) => blocked.every(([x0, y0, x1, y1]) => x < x0 - reach || x > x1 + reach || y < y0 - reach || y > y1 + reach);
  const taken: Spot[] = [dot];
  const places = {} as Record<Axis, HandlePlace>;
  for (const axis of axes) {
    /** The first place that passes, the nearest to where it was let go on the largest ring that has one. */
    const first = (passes: (p: Spot) => boolean, shares = SMALLER): HandlePlace | null => {
      for (const share of shares) {
        const r = radius * share;
        const size = Math.max(...[0, 45, 90, 135, 180, 225, 270, 315].map((d) => far(spot(axis, d, r), dot)));
        for (let off = 0; off <= 180; off += STEP) {
          for (const degrees of off === 0 || off === 180 ? [prefer[axis] + off] : [prefer[axis] + off, prefer[axis] - off]) {
            const p = spot(axis, degrees, r);
            const pace = far(spot(axis, degrees + 1, r), spot(axis, degrees - 1, r)) / ((2 * Math.PI) / 180);
            if (seen(p) && pace >= LEAST_PACE * size && passes(p)) return { degrees, radius: r };
          }
        }
      }
      return null;
    };
    // With no room for all of it, within the view comes before clear of the buttons and the others.
    const spaced = (p: Spot) => taken.every((t) => far(p, t) >= apart);
    const both = (p: Spot) => clear(p) && spaced(p);
    const place = first(both) ?? first(both, WIDER) ?? first(clear) ?? first(clear, WIDER) ?? first(spaced) ?? first(() => true) ?? { degrees: prefer[axis], radius };
    places[axis] = place;
    taken.push(spot(axis, place.degrees, place.radius));
  }
  return places;
}
