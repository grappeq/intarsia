// Whether outlines are others only moved and stretched along X and Y: the size 100 % is holds for those alone. Turned, mirrored or
// redrawn, they are another shape, and another size of it would not bring the first one back.

type Rings = readonly (readonly (readonly [number, number])[])[];

/** Of the whole's width or height: what sums and the rounding of a file leave of a difference. */
const NEAR = 1e-5;

/** Each point's place in the box round all of them, from 0 to 1 along each side. */
function placesOf(rings: Rings): number[] {
  const low = [Infinity, Infinity];
  const high = [-Infinity, -Infinity];
  for (const ring of rings)
    for (const p of ring)
      for (const i of [0, 1]) {
        low[i] = Math.min(low[i], p[i]);
        high[i] = Math.max(high[i], p[i]);
      }
  const size = [high[0] - low[0], high[1] - low[1]];
  return rings.flatMap((ring) => ring.flatMap((p) => [0, 1].map((i) => (size[i] > 1e-9 ? (p[i] - low[i]) / size[i] : 0))));
}

export function onlyStretched(was: Rings, now: Rings): boolean {
  if (was.length !== now.length || was.some((ring, i) => ring.length !== now[i].length)) return false;
  const [a, b] = [placesOf(was), placesOf(now)];
  return a.every((v, i) => Math.abs(v - b[i]) <= NEAR);
}
