// The material left on a side, as the part's card says it: where it is, and for a side with an edge up, which of it a drill's point left
// at the corner of a hole's flat floor. A side with an edge up gives its places on that edge's page, the material seen from above as it
// stands on that edge, which is the frame the part's shapes of that edge are kept in (the core's `page_point`, whatever spin the edge
// came up with), so that a place is held against a shape's outline as it is. Free of the window and of the core; `sideLeftCore.test.ts`
// holds it against the core's own places.

import type { Face, Project, Ring, SideChecked } from "../core/types";
import { drillPoint } from "../state/model";
import { faceShort } from "./lie";
import { faceOfShape, isEdgeFace } from "./shapeFaces";
import { turnedWords } from "./slant";
import { stockOf } from "./undersideThickness";

/** A hole with a flat floor that a drill cuts: its outline on the edge's page, and how long the drill's point is. */
export interface DrilledHole {
  outer: Ring;
  holes: Ring[];
  point: number;
}

/** What the material-left rows of a side with an edge up go by, besides the side's own numbers. */
export interface EdgeParts {
  outlineNotCut: boolean;
  drilled: (face: Face) => DrilledHole[];
}

/** Millimetres a place may stand over the drill's point and still be what the point left. */
const SLACK = 0.05;

/** How far the material, standing on `face`, reaches from the bottom it lies on: where a shape with no `top` begins. */
function surfaceOf(project: Pick<Project, "design" | "base">, face: Face): number {
  const [width, depth, thickness] = stockOf(project);
  return face === "front" || face === "back" ? depth : face === "left" || face === "right" ? width : thickness;
}

/**
 * The flat-floored holes of the part `modelId` on `face`'s page that a drilling of the project holds with a drill, a pointed tool: not
 * an end mill, which leaves a flat floor. A step that is left out or did not come to a file (`ran` false) drills nothing.
 *
 * Only holes where the height of what stands tells the point's material from the rest. A hole no deeper than the point is long is none:
 * a hole not drilled, or drilled short, stands no higher there either. Nor is a hole wider than the drill: the ring the drill never
 * reaches is not the point's.
 */
export function drilledHoles(project: Pick<Project, "design" | "base" | "steps" | "tools">, modelId: number, face: Face, ran: (stepId: string) => boolean): DrilledHole[] {
  const out: DrilledHole[] = [];
  for (const step of project.steps) {
    const task = step.task;
    if (task.type !== "drill" || step.suppressed || !ran(step.id)) continue;
    const tool = project.tools.find((t) => t.id === task.toolId);
    if (!tool || tool.kind !== "drill") continue;
    for (const region of project.design?.regions ?? []) {
      const feature = region.feature;
      if (!feature || feature.lost || feature.model !== modelId || feature.hole?.end !== "flat" || faceOfShape(feature) !== face || !step.regionIds.includes(region.id)) continue;
      const point = drillPoint(tool);
      const deep = (feature.top ?? surfaceOf(project, face)) - feature.floor;
      if (deep <= point + SLACK || tool.diameter < feature.hole.diameter - SLACK) continue;
      out.push({ outer: region.outer, holes: region.holes, point });
    }
  }
  return out;
}

function inRing(ring: Ring, [x, y]: readonly [number, number]): boolean {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [ax, ay] = ring[i];
    const [bx, by] = ring[j];
    if (ay > y !== by > y && x < ax + ((y - ay) / (by - ay)) * (bx - ax)) inside = !inside;
  }
  return inside;
}

/** Material left, said in one row: the most of it, in how many places, and where the most of it is where that is known. */
export interface Left {
  most: number;
  places?: number;
  at?: [number, number];
}

/** A side's material left, apart: what a drill's point left, and the rest. Null for either where there is none. */
export interface SplitLeft {
  drill: Left | null;
  rest: (Left & { deepest: boolean }) | null;
}

/**
 * The material left of a side, what a drill's point left set apart. A place is the point's where it lies in a drilled hole and stands no
 * higher than the point is long. It is not set apart where the core did not list every place, or the listed ones do not come to the
 * side's most: what is left over then could not be said.
 */
export function splitLeft(side: Pick<SideChecked, "face" | "end" | "places">, drilled: DrilledHole[]): SplitLeft {
  const left = side.end?.left;
  if (!left) return { drill: null, rest: null };
  const places = side.places;
  const whole: SplitLeft = { drill: null, rest: { most: left.most, places: places?.count, at: left.at, deepest: true } };
  if (!isEdgeFace(side.face) || drilled.length === 0 || !places || places.largest.length === 0 || places.count !== places.largest.length) return whole;
  if (Math.max(...places.largest.map((p) => p.most)) < left.most - SLACK) return whole;
  const byPoint = places.largest.filter((p) => drilled.some((h) => inRing(h.outer, p.at) && !h.holes.some((ring) => inRing(ring, p.at)) && p.most <= h.point + SLACK));
  if (byPoint.length === 0) return whole;
  const worst = (list: typeof byPoint) => list.reduce((a, b) => (b.most > a.most ? b : a));
  const others = places.largest.filter((p) => !byPoint.includes(p));
  const point = worst(byPoint);
  const rest = others.length > 0 ? worst(others) : null;
  return {
    drill: { most: point.most, places: byPoint.length, at: point.at },
    // A place's spot is the middle of it, not where it is deepest.
    rest: rest && { most: rest.most, places: others.length, at: rest.at, deepest: false },
  };
}

/** A face with an edge up, as it is said: "back edge" on the bed, "back face" for a bar on the 4th axis, whose side has an angle. */
export const sideFace = (face: Face, angle: number | undefined): string => (angle === undefined ? faceShort(face) : `${face} face`);

/**
 * Where, for the end of a hover's clause: ", deepest at X 55.0 Y 9.0 mm", and with an edge up "on the front edge as it stands" after it,
 * the place being on that edge's page, and at a slant (no face) the angle the bar is at, `angle`, its page being that of the bar as
 * it lies so. Nothing where the core gave no place.
 */
export function placeWords(at: readonly number[] | undefined, face: Face | null, deepest = true, angle?: number): string {
  const [x, y] = at ?? [];
  if (typeof x !== "number" || typeof y !== "number" || !Number.isFinite(x) || !Number.isFinite(y)) return "";
  // On the 4th axis, where the side has an angle, it is a face of the bar that is up; on the bed, an edge of the plate.
  return `, ${deepest ? "deepest " : ""}at X ${x.toFixed(1)} Y ${y.toFixed(1)} mm${isEdgeFace(face) ? ` on the ${sideFace(face, angle)} as it stands` : ""}${face === null ? ` ${turnedWords(angle)}` : ""}`;
}
