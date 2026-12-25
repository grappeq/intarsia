// The sums of the Rotate mode that the page's screens share: what may be turned and why not, the point it turns about, a selection
// turned about that point, the turn a preview shows, a part seen from above while it is turned, and the face to sit on. Free of the
// window and of three.js, so that they can be tested.

import type { Design, PlacedModel } from "../core/types";
import { moveOnBoard, placedBox } from "../state/arrange";
import { moveSelection, partBox, partsIn, selectionBox, selectionZ, turnSelection, type ZRef } from "../state/arrangeParts";
import { exactAnglesOfTurn, sitTurn, turnOfAngles, turnOfPlacing, turnedBy, type Angles, type Placing } from "./turnAngles";
import { ringRadius, rotated, type Quat, type V3 } from "./turnRings";

export type Kind = "part" | "several" | "none";

export const NOTHING_TO_TURN = "Select a part or a shape to turn";
export const SHAPES_Z_ONLY = "A drawn shape turns about Z only";
export const SEVERAL_Z_ONLY = "Several things turn about Z only";

/** What is selected, as the mode sees it: one part alone turns about all three axes, anything else about Z. */
export function kindOf(shapes: number, parts: number): Kind {
  if (parts === 1 && shapes === 0) return "part";
  return shapes + parts > 0 ? "several" : "none";
}

/** Why X, Y and "Sit on a face" are greyed, or null. */
export function xyOff(kind: Kind, parts: number): string | null {
  return kind === "part" ? null : kind === "none" ? NOTHING_TO_TURN : parts === 0 ? SHAPES_Z_ONLY : SEVERAL_Z_ONLY;
}

/**
 * The point to turn about, mm from the stock's lower left corner and above its bottom: the point `at` of the selection's box from
 * above, and `zRef` of the parts' height. Drawn shapes alone lie on the stock's top. Null for nothing selected.
 */
export function freshPivot(design: Design, shapes: readonly number[], parts: readonly number[], at: readonly [number, number], zRef: ZRef, thickness: number): V3 | null {
  const one = shapes.length === 0 && parts.length === 1 ? partsIn(design, parts)[0] : undefined;
  let box = selectionBox(design, shapes, parts);
  if (one) {
    const [x0, y0, x1, y1] = partBox(one);
    box = { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
  }
  if (!box) return null;
  const z = selectionZ(design, parts, thickness, zRef);
  return [box.x + at[0] * box.width, box.y + at[1] * box.height, z === null ? thickness : z + thickness];
}

/**
 * The radius of the rings round a selection: a little beyond its farthest corner from the middle of its box. A part alone by its
 * own size, so that the ring is as large however the part is turned about Z.
 */
export function radiusOf(design: Design, shapes: readonly number[], parts: readonly number[]): number {
  const one = shapes.length === 0 && parts.length === 1 ? partsIn(design, parts)[0] : undefined;
  if (one) return ringRadius([one.size[0] / 2, one.size[1] / 2, one.size[2] / 2]);
  const box = selectionBox(design, shapes, parts);
  const tall = Math.max(0, ...partsIn(design, parts).map((model) => model.size[2]));
  return box ? ringRadius([box.width / 2, box.height / 2, tall / 2]) : 0;
}

/** What of the drawing a turn of the selection turns, as a text: another one, and the point kept is not of it. */
export function stampOf(design: Design, shapes: readonly number[], parts: readonly number[]): string {
  const chosen = new Set(shapes);
  return JSON.stringify([partsIn(design, parts), design.regions.filter((region) => chosen.has(region.id)).map((region) => region.outer)]);
}

/** `stampOf` for one part alone. */
export const stampOfPart = (model: PlacedModel): string => JSON.stringify([[model], []]);

/**
 * The selection turned about Z by `degrees`, anticlockwise seen from above, with the point `pivot` of the stock kept where it is:
 * `turnSelection`, and then the whole of it moved back by where that took the point.
 */
export function turnAboutPivot(design: Design, shapes: readonly number[], parts: readonly number[], degrees: number, pivot: readonly [number, number, number]): Design {
  if (!Number.isFinite(degrees) || degrees % 360 === 0) return design;
  const out = turnSelection(design, shapes, parts, degrees, [0.5, 0.5]);
  if (out === design) return design;
  const middle = (d: Design): [number, number] | null => {
    const model = partsIn(d, parts)[0];
    if (model) {
      const [x0, y0, x1, y1] = partBox(model);
      return [(x0 + x1) / 2, (y0 + y1) / 2];
    }
    const box = placedBox(d, [...shapes]);
    return box && [box.x + box.width / 2, box.y + box.height / 2];
  };
  // Each part turns about its own middle and goes where the turn takes that middle; drawn shapes alone turn about the middle of
  // their box, which stays. Either way the point's new place follows from one middle's.
  const before = middle(design);
  if (!before) return out;
  const after = parts.length > 0 ? middle(out)! : before;
  const radians = (degrees * Math.PI) / 180;
  const [cos, sin] = [Math.cos(radians), Math.sin(radians)];
  const [dx, dy] = [pivot[0] - before[0], pivot[1] - before[1]];
  const [x, y] = [after[0] + dx * cos - dy * sin, after[1] + dx * sin + dy * cos];
  const [mx, my] = [pivot[0] - x, pivot[1] - y];
  if (Math.hypot(mx, my) < 1e-9) return out;
  return parts.length > 0 ? moveSelection(out, shapes, parts, mx, my) : moveOnBoard(out, [...shapes], mx, my);
}

/** The turn from how things lie at the angles `from` to the angles `to`, both about the stock's axes. */
export function turnBetween(from: Angles, to: Angles): Quat {
  const [x, y, z, w] = turnOfAngles(from);
  return turnedBy([-x, -y, -z, w], turnOfAngles(to));
}

/** The part of the turn `q` at `t` of the way, 0 to 1, gentle at both ends. */
export function turnAt(q: Quat, t: number): Quat {
  const x = Math.min(1, Math.max(0, Number.isFinite(t) ? t : 0));
  const e = x * x * (3 - 2 * x);
  const sign = q[3] < 0 ? -1 : 1;
  const half = Math.acos(Math.min(1, sign * q[3]));
  if (half < 1e-9) return [0, 0, 0, 1];
  const k = (sign * Math.sin(half * e)) / Math.sin(half);
  return [q[0] * k, q[1] * k, q[2] * k, Math.cos(half * e)];
}

/** Where a point lies once turned by `q` about `pivot`. */
export function about(q: Quat, pivot: V3, point: V3): V3 {
  const r = rotated(q, [point[0] - pivot[0], point[1] - pivot[1], point[2] - pivot[2]]);
  return [pivot[0] + r[0], pivot[1] + r[1], pivot[2] + r[2]];
}

/** Above this many triangles a part seen from above is drawn as the hull of its points. */
export const HULL_TRIANGLES = 4000;

type P2 = [number, number];
const area = (a: P2, b: P2, c: P2) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);

/** The hull of points, anticlockwise. */
export function hullOf(points: P2[]): P2[] {
  if (points.length < 3) return points;
  const sorted = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = (list: P2[]) => {
    const out: P2[] = [];
    for (const p of list) {
      while (out.length >= 2 && area(out[out.length - 2], out[out.length - 1], p) <= 0) out.pop();
      out.push(p);
    }
    out.pop();
    return out;
  };
  return [...half(sorted), ...half(sorted.reverse())];
}

/**
 * A part seen from above while it is turned, as a path of the drawing: its triangles (`at` where they lie) turned by `q` about
 * `pivot`, each wound one way so that together they fill its shadow; or for a part of many triangles the hull of its points.
 * `height` is the stock's, for the drawing's Y that runs down. With `scale` it is that many times as large, about the pivot.
 */
export function shadowPath(triangles: ArrayLike<number>, at: V3, q: Quat, pivot: V3, height: number, scale = 1): string {
  const points: P2[] = [];
  for (let i = 0; i + 2 < triangles.length; i += 3) {
    const [x, y] = about(q, pivot, [triangles[i] + at[0], triangles[i + 1] + at[1], triangles[i + 2] + at[2]]);
    points.push([pivot[0] + (x - pivot[0]) * scale, height - (pivot[1] + (y - pivot[1]) * scale)]);
  }
  const ring = (list: P2[]) => `M${list.map(([x, y]) => `${x.toFixed(2)} ${y.toFixed(2)}`).join("L")}Z`;
  if (points.length / 3 > HULL_TRIANGLES) return ring(hullOf(points));
  let d = "";
  for (let i = 0; i + 2 < points.length; i += 3) {
    const [a, b, c] = [points[i], points[i + 1], points[i + 2]];
    const twice = area(a, b, c);
    if (Math.abs(twice) < 1e-6) continue;
    d += ring(twice > 0 ? [a, b, c] : [a, c, b]);
  }
  return d;
}

/**
 * The way out of a flat face, in the stock: its plane's own normal as the file has it (`normal`), stood and turned as the part is,
 * the sense of the two that looks to `toEye`, the way the face was seen to look. The triangles of a mesh are too coarse to say it: a
 * face is level only where its angles are exact.
 */
export function faceNormal(placing: Placing, normal: V3, toEye: V3): V3 {
  const n = rotated(turnOfPlacing(placing), normal);
  return n[0] * toEye[0] + n[1] * toEye[1] + n[2] * toEye[2] < 0 ? [-n[0], -n[1], -n[2]] : n;
}

/** The angles of a part turned the shortest way that puts the face looking out along `normal` down, nearest `from`, not rounded. */
export function sitAngles(from: Angles, normal: V3): Angles {
  return exactAnglesOfTurn(turnedBy(turnOfAngles(from), sitTurn(normal)), from);
}

/** The turn by `degrees` about an axis given as a unit vector: what a handle dragged so far shows. */
export function dragged([x, y, z]: V3, degrees: number): Quat {
  const half = (degrees * Math.PI) / 360;
  const s = Math.sin(half);
  return [x * s, y * s, z * s, Math.cos(half)];
}

/** How a dragged turn is said by the handle. */
export const degreesLabel = (degrees: number): string => `${degrees > 0 ? "+" : ""}${Math.round(degrees * 100) / 100}°`;

/**
 * The way a triangle of a mesh looks in the stock, toward the eye that saw it: its `normal` is the mesh's own, so it is turned as
 * the mesh is (`mesh`) before it is held against the ray that hit it, `ray`; its winding is not trusted.
 */
export function seenNormal(normal: V3, mesh: Quat, ray: V3): V3 {
  const n = rotated(mesh, normal);
  return n[0] * ray[0] + n[1] * ray[1] + n[2] * ray[2] > 0 ? [-n[0], -n[1], -n[2]] : n;
}

const AXES = ["x", "y", "z"] as const;

/**
 * What the angle fields show: the angles of what is turned, or of the turn of it being shown, and over them those typed for it and
 * not yet made, the last of each axis.
 */
export function fieldAngles(
  turned: { key: string; part: { id: number } | null; angles: Angles } | null,
  preview: { part: number | null; angles: Angles } | null,
  asked: readonly { key: string; axis: (typeof AXES)[number]; value: number }[],
): Angles | undefined {
  if (!turned) return undefined;
  const angles: Angles = [...(preview && preview.part === (turned.part?.id ?? null) ? preview.angles : turned.angles)];
  for (const one of asked) if (one.key === turned.key) angles[AXES.indexOf(one.axis)] = one.value;
  return angles;
}
