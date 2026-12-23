// The front and back faces of a rectangular bar on the 4th axis as the stock view draws them: recessed where they were cut, from the
// views the core already gives (the bar seen from that face, or turned a quarter from where it lies). Here is which view a wall takes and
// the mapping of its heights onto the wall: drawing, no cutting geometry. Free of the window and of three.js.

import type { Project, SeenFrom, TimelineStep } from "../core/types";
import { barOf } from "../state/axisWords";
import { faceAt, frontOf, inverse, pointLying, sizeLying, type Rot } from "./lie";
import { lookChoices } from "./lookFaces";
import { cutAngles, type Look, type Seen } from "./lookViews";
import { coreAngle, hasSlantTurn } from "./slant";

export type WallSide = "front" | "back";

export interface WallAsk {
  side: WallSide;
  look: Look;
}

/**
 * The views to ask the core for at point `at` of the list, for a bar lying as `lie` there (null at a slant): none but for a rectangular
 * bar on the axis lying at a quarter angle. In a list of quarter angles only a face the list has cut from has a view; in a list with a
 * slant the bar is seen a quarter before and after where it lies, once anything is cut.
 */
export function wallAsks(steps: readonly TimelineStep[], at: number, project: Project, lie: Rot | null): WallAsk[] {
  if (barOf(project) !== "rectangular" || !lie) return [];
  if (hasSlantTurn(project)) {
    const angle = at > 0 ? steps[at - 1]?.side?.angle : 0;
    if (angle === undefined || cutAngles(steps, at).length === 0) return [];
    return [
      { side: "front", look: coreAngle(angle + 270) },
      { side: "back", look: coreAngle(angle + 90) },
    ];
  }
  const cut = lookChoices(steps, at, "rectangular").map((choice) => choice.face);
  const walls: WallAsk[] = [
    { side: "front", look: frontOf(lie) },
    { side: "back", look: faceAt(lie, [0, 1, 0]) },
  ];
  return walls.filter((wall) => cut.includes(wall.look as SeenFrom["face"]));
}

/** The bar as it lies at the point drawn: its lie and its size as it first lay. */
export interface Lying {
  lie: Rot;
  size: readonly [number, number, number];
}

/** One wall's view: what the core gave. */
export type WallView = Pick<Seen, "heights"> & { seen: Pick<Seen["seen"], "nx" | "ny" | "cell" | "start" | "thickness" | "rotation"> };

/**
 * How deep wall `side` is cut over a block of it, mm: `x` along the bar and `z` up from the bar's underside, each `[from, to]`, as the
 * bar lies. The deepest of the view's cells whose middles are in the block, as the stock's top takes the deepest of its block; the cell
 * the block's middle is in where none is. 0 for a view that is not of this wall.
 */
export function wallDepth(view: WallView, lying: Lying, side: WallSide, x: readonly [number, number], z: readonly [number, number]): number {
  const { nx, ny, cell, start, thickness, rotation } = view.seen;
  const [width, depth] = sizeLying(lying.lie, lying.size);
  const y = side === "front" ? 0 : depth;
  // A corner of the block on the view's page: back to how the bar first lay, then turned as the view has it.
  const onView = (px: number, pz: number): [number, number, number] =>
    pointLying(rotation, lying.size, pointLying(inverse(lying.lie), sizeLying(lying.lie, lying.size), [Math.min(width, Math.max(0, px)), y, pz]));
  const a = onView(x[0], z[0]);
  const b = onView(x[1], z[1]);
  // The wall is the face the view looks at: else this is not its view.
  if (Math.abs(a[2] - thickness) > 1e-3 || Math.abs(b[2] - thickness) > 1e-3) return 0;
  const range = (axis: 0 | 1, count: number): [number, number] => {
    const [low, high] = [Math.min(a[axis], b[axis]) - start[axis], Math.max(a[axis], b[axis]) - start[axis]];
    let first = Math.ceil(low / cell - 0.5 - 1e-6);
    let last = Math.floor(high / cell - 0.5 + 1e-6);
    if (last < first) first = last = Math.floor((low + high) / 2 / cell);
    return [Math.min(count - 1, Math.max(0, first)), Math.min(count - 1, Math.max(0, last))];
  };
  const [i0, i1] = range(0, nx);
  const [j0, j1] = range(1, ny);
  let deepest = 0;
  for (let j = j0; j <= j1; j++) {
    for (let i = i0; i <= i1; i++) {
      const h = view.heights[j * nx + i];
      if (h < deepest) deepest = h;
    }
  }
  // A hair under the face is the arithmetic of a slant list's view, not a cut.
  return deepest < -1e-3 ? -deepest : 0;
}

/** A column of a wall as drawn: where it stands along the grid, and its top and foot as the stock's surfaces have them (0 the stock's top). */
export interface WallColumn {
  x: number;
  top: number;
  foot: number;
}

export interface WallMesh {
  /** x, y, z of each vertex, in the grid's frame: z 0 at the stock's top. */
  positions: Float32Array;
  index: Uint32Array;
  /** Each vertex's depth into the wall, mm. */
  depths: Float32Array;
}

/**
 * The wall as a surface: each column runs from the surface's edge down to the foot, set in by the depth cut there. The first and the
 * last vertex of a column stay on the wall's plane `y`, so that it joins the surfaces above and below. `shiftX`: how far the grid's
 * columns are from the bar's own X; `step`: the side of a block of the grid drawn, mm; `across`: the farthest a wall may be set in.
 */
export function wallMesh(view: WallView, lying: Lying, side: WallSide, columns: readonly WallColumn[], y: number, shiftX: number, thickness: number, step: number, across: number): WallMesh {
  const rows = Math.max(1, Math.ceil(thickness / step));
  const tall = rows + 3;
  const inward = side === "front" ? 1 : -1;
  const positions = new Float32Array(columns.length * tall * 3);
  const depths = new Float32Array(columns.length * tall);
  columns.forEach(({ x, top, foot }, c) => {
    const low = Math.min(top, foot);
    const put = (row: number, z: number, deep: number) => {
      const k = c * tall + row;
      positions.set([x, y + inward * deep, z], k * 3);
      depths[k] = deep;
    };
    put(0, top, 0);
    for (let r = 0; r <= rows; r++) {
      const z = top + ((low - top) * r) / rows;
      // Only of the wall that stands here: a block reaching past its top or foot would take what is gone above for a cut into it.
      const block: [number, number] = [Math.max(low, z - step / 2) + thickness, Math.min(top, z + step / 2) + thickness];
      const deep = top - low > 1e-6 ? Math.min(across, wallDepth(view, lying, side, [x + shiftX - step / 2, x + shiftX + step / 2], block)) : 0;
      put(r + 1, z, deep);
    }
    put(rows + 2, low, 0);
  });
  const index: number[] = [];
  for (let c = 0; c + 1 < columns.length; c++) {
    for (let r = 0; r + 1 < tall; r++) {
      const a = c * tall + r;
      const b = a + tall;
      index.push(a, a + 1, b, b, a + 1, b + 1);
    }
  }
  return { positions, index: new Uint32Array(index), depths };
}

/**
 * The walls to draw from what was answered for `asks`, in their order (null where no view came), and the line that says what they are.
 * A wall with no view is drawn plain, as if nothing was cut from it, so the line says that it is not shown.
 */
export function wallsSeen(asks: readonly WallAsk[], answers: readonly (WallView | null)[]): { views: Partial<Record<WallSide, WallView>>; note: string } {
  const views: Partial<Record<WallSide, WallView>> = {};
  const arrived: WallAsk[] = [];
  const missing: WallAsk[] = [];
  asks.forEach((ask, i) => {
    const view = answers[i];
    if (!view) return void missing.push(ask);
    views[ask.side] = view;
    arrived.push(ask);
  });
  // A face's view is as that face was last up; an angle's is the bar as it stands.
  const lastSeen = arrived.some((ask) => typeof ask.look !== "number");
  const which = missing.length === 1 ? `${missing[0].side === "front" ? "Front" : "Back"} face` : "Side faces";
  const said = [
    lastSeen ? (missing.length > 0 ? `${arrived[0].side === "front" ? "Front" : "Back"} face: as last seen with it up.` : "Side faces: as last seen with them up.") : "",
    missing.length > 0 ? `${which} not shown: work the stock out again.` : "",
  ];
  return { views, note: said.filter(Boolean).join(" ") };
}

/** An answer's walls, where it is of the project, the point and the question now asked (`key`, empty where nothing is asked). */
export function wallsNow<W>(answer: { project: Project; at: number; key: string; walls: W } | null, project: Project, at: number, key: string): W | undefined {
  return key && answer && answer.project === project && answer.at === at && answer.key === key ? answer.walls : undefined;
}
