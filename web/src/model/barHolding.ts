// How a bar on the 4th axis is held, as both 3D views draw it: the stock step by step (`Viewer3D`) and the drawing's (`Parts3D`).
// One function says it for both, so that they cannot differ. Free of the window and of three.js.

import type { JawsOnBar, MaterialHeld, Project } from "../core/types";
import { axisView, type AxisView } from "./axisView";
import type { RoundBar } from "./roundBar";

/** The stock as a view shows it: its lie (`lieShownKey`, empty as it first lay) and its depth and height as it lies, mm. */
export interface BarLying {
  lie: string;
  depth: number;
  thickness: number;
  /** A turn of the axis is open in the list: the circle swept is drawn. */
  turnOpen: boolean;
}

/** What is drawn of the holding of `project`'s bar; null on the bed, and until the core has said where no tool goes. */
export function barHolding(held: MaterialHeld | undefined, project: Pick<Project, "base" | "design">, lying: BarLying, jaws?: JawsOnBar | null): AxisView | null {
  // The answer of the core can be of the project as it was before: whether it is on the axis is the project's to say.
  if (project.base.held !== "axis") return null;
  const first = { depth: project.design ? project.design.height * project.design.scale : 0, thickness: project.base.thickness };
  return axisView(project.base.lengthNotSaid ? atThePageEnd(held) : held, first, lying.thickness, lying.turnOpen, lying.lie, lying.depth, jaws);
}

/**
 * With no length said the core says no place for what holds the far end. The bar's side picture draws it at the page's end, and so do
 * the 3D views: the holding is there to be seen, and no bar is said to be measured.
 */
function atThePageEnd(held: MaterialHeld | undefined): MaterialHeld | undefined {
  if (!held?.noToolGoes || held.length === null || held.length === undefined) return held;
  const placed = <T extends { beginsAt: number | null }>(far: T | null | undefined) => (far ? { ...far, beginsAt: far.beginsAt ?? held.length! } : null);
  const { tailstock, secondChuck } = held.noToolGoes;
  return { ...held, noToolGoes: { ...held.noToolGoes, tailstock: placed(tailstock), secondChuck: placed(secondChuck) } };
}

/** How many ways round a bar that nothing has cut is drawn. */
const ROUND_ROWS = 96;

/** A round bar that nothing has cut, `length` long and `diameter` across, as `roundStock` draws one. */
export function plainRoundBar(length: number, diameter: number): RoundBar {
  return { columns: 1, rows: ROUND_ROWS, cell: length, start: 0, reaches: diameter / 2, radii: new Float32Array(ROUND_ROWS).fill(diameter / 2), against: new Float32Array(0) };
}
