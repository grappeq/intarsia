// What the 3D view of the stock draws of a bar on the 4th axis: the chuck, the tailstock, the stretch in the jaws and the circle the
// bar sweeps. Free of the window and of three.js, so that the sizes can be tested.
//
// Frame: the view's own. The stock as it lies stands with a corner at x 0, y 0, its top at z 0, so it lies in [0, length] x [0, depth] x
// [-thickness, 0]. The axis runs along X through the middle of that section, the bar's low end in X (x 0) in the chuck. The stock turns
// about the axis and the chuck and the tailstock do not: at every quarter angle the two sides of the section change places, and the axis
// stays at its middle.
//
// The chuck and the tailstock are drawn as the core says no tool goes (`MaterialHeld.noToolGoes`), so as large as they are checked. How
// far outward they reach is the page's.

import type { MaterialHeld, Project } from "../core/types";
import { AXIS_DEFAULTS } from "../state/machineAxis";

/** How far the chuck's body is drawn outward from the bar's low end, mm. */
export const CHUCK_BODY = 46;
/** How far the tailstock is drawn outward from the bar's free end, mm. */
export const TAILSTOCK_BODY = 50;
/** The band over the stretch in the jaws stands this much proud of the bar, mm, so that it lies over it. */
const PROUD = 0.1;

/** A cylinder about the axis: from x `from` to x `to`. */
export interface Span {
  from: number;
  to: number;
  radius: number;
}

export interface AxisView {
  /** Where the axis stands in the view: it runs along x at this y and z. */
  y: number;
  z: number;
  /** The chuck: its body outward from the bar's low end, and over the bar the stretch it reaches to (null where that is not said, or 0). */
  chuck: { body: Span; over: Span | null };
  tailstock: Span | null;
  /** The mark over the stretch in the chuck: a box's section for a rectangular bar, a round bar's radius. Null where there is no stretch. */
  band: ({ to: number } & ({ round: true; radius: number } | { round: false; deep: number; high: number })) | null;
  /** The circle the bar sweeps, about the axis at the bar's free end; null while no turn is open. */
  circle: { x: number; radius: number } | null;
  /** The stretch of the file's X0 along x: the Controller's point by the headstock, `jawsFace` before the jaws' face. Null where `inChuck` is not said. */
  x0: number | null;
  /** What the camera has to have in view. */
  box: { centre: [number, number, number]; size: [number, number, number] };
}

/** The bar as it lies, from how it first lay: `deep` and `high`. A quarter angle swaps them; the one that is up tells which. */
export function sectionLying(thickness: number, first: { depth: number; thickness: number }): { deep: number; high: number } {
  const swapped = Math.abs(thickness - first.depth) < 1e-6 && Math.abs(thickness - first.thickness) >= 1e-6;
  return swapped ? { deep: first.thickness, high: first.depth } : { deep: first.depth, high: first.thickness };
}

/**
 * What to draw for `held`, of a stock that stood `first.depth` deep and `first.thickness` high and is `thickness` high as it lies.
 * Null on the bed, and while the core has not said where no tool goes. `turnOpen`: a turn of the axis is open in the list.
 */
export function axisView(held: MaterialHeld | undefined, first: { depth: number; thickness: number }, thickness: number, turnOpen: boolean): AxisView | null {
  if (!held || held.held !== "axis" || !held.noToolGoes || held.length === null || held.length === undefined) return null;
  const length = held.length;
  const { deep, high } = sectionLying(thickness, first);
  const [y, z] = [deep / 2, -high / 2];
  const { chuck, tailstock } = held.noToolGoes;
  const reach = chuck.reachesTo === null || chuck.reachesTo <= 0 ? 0 : chuck.reachesTo;
  const stretch = held.inChuck === null || held.inChuck === undefined ? 0 : Math.min(held.inChuck, length);
  const tail: Span | null = tailstock && tailstock.beginsAt !== null ? { from: tailstock.beginsAt, to: tailstock.beginsAt + TAILSTOCK_BODY, radius: tailstock.diameter / 2 } : null;
  const circle = turnOpen && held.sweptDiameter ? { x: length + 0.5, radius: held.sweptDiameter / 2 } : null;
  const band: AxisView["band"] =
    stretch > 0 ? (held.bar === "round" ? { to: stretch, round: true, radius: high / 2 + PROUD } : { to: stretch, round: false, deep: deep + 2 * PROUD, high: high + 2 * PROUD }) : null;
  const from = -CHUCK_BODY;
  const to = tail ? tail.to : length;
  const across = Math.max(chuck.diameter, tail ? tail.radius * 2 : 0, circle ? circle.radius * 2 : 0, deep, high);
  return {
    y,
    z,
    chuck: {
      body: { from, to: 0, radius: chuck.diameter / 2 },
      over: reach > 0 ? { from: 0, to: reach, radius: chuck.diameter / 2 } : null,
    },
    tailstock: tail,
    band,
    circle,
    x0: axisX0(held.inChuck, held.module.jawsFace.value),
    box: { centre: [(from + to) / 2, y, z], size: [to - from, across, across] },
  };
}

/** Where the file's X0 stands along the bar, mm from its end in the jaws: the Controller's point, `jawsFace` before the jaws' face. Null where the stretch in the jaws is not said. */
export const axisX0 = (inChuck: number | null | undefined, jawsFace: number): number | null => (inChuck === null || inChuck === undefined ? null : inChuck - jawsFace);

/** `axisX0` of a project on the 4th axis: undefined on the bed, null where the place is not known. */
export function axisOriginX(project: Project): number | null | undefined {
  if (project.base.held !== "axis") return undefined;
  return axisX0(project.base.inChuck, project.machine.axis?.jawsFace ?? AXIS_DEFAULTS.jawsFace);
}

/**
 * The work origin of a bar on the axis in the 3D view's frame, on the axis, for a stock `depth` deep and `thickness` high as it lies.
 * Undefined on the bed, whose origin is the project's; null where it is not known, and then none is shown: never a corner.
 */
export function axisZero(project: Project, depth: number, thickness: number): [number, number, number] | null | undefined {
  const x = axisOriginX(project);
  return x === undefined || x === null ? x : [x, depth / 2, -thickness / 2];
}

/**
 * The work origin of a bar on the axis in the drawing from above, `depth` mm deep, in the drawing's picture (mm, y downward).
 * Undefined on the bed, null where it is not known.
 */
export function axisDrawingMark(project: Project, depth: number): [number, number] | null | undefined {
  const x = axisOriginX(project);
  if (x === undefined || x === null) return x;
  return [x, depth / 2];
}
