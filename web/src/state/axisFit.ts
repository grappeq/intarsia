// "Fit stock to shapes" and what the stock's settings say of a change of the bar, for material on the 4th axis. Free of the window.

import type { BarShape, Project } from "../core/types";
import { trimBoard } from "./arrange";
import { axisKept, sticksOut } from "./axis";
import { fmt } from "./model";

/** Said by the page and to an agent (`stock_set`'s `fitToShapes`): a round bar has no page to fit. */
export const ROUND_NOT_FITTED = "A round bar's page is as deep as its diameter: it cannot be fitted to the shapes.";

/**
 * The project with its stock trimmed to `margin` mm round what is on it, or why it is not. `said` is what the fit changed of a bar on
 * the axis, in one line: what sticks out of the jaws follows the length. Null on the bed, and where no size changed.
 */
export function fitStock(project: Project, margin: number): { project: Project; said: string | null } | { refused: string } {
  const design = project.design;
  if (!design) return { project, said: null };
  const axis = project.base.held === "axis";
  if (axis && project.base.bar === "round") return { refused: ROUND_NOT_FITTED };
  const made = axisKept(project, { ...project, design: trimBoard(design, margin / design.scale) });
  if ("refused" in made || !axis) return "refused" in made ? made : { project: made.project, said: null };
  const size = (p: Project) => [p.design!.width * p.design!.scale, p.design!.height * p.design!.scale].map((v) => fmt(v));
  const [long, wide] = size(made.project);
  const [wasLong, wasWide] = size(project);
  if (long === wasLong && wide === wasWide) return { project: made.project, said: null };
  const out = sticksOut(made.project);
  return { project: made.project, said: `The bar is now ${long} mm long and ${wide} wide${out === null ? "" : `: ${fmt(out)} mm of it sticks out of the jaws`}.` };
}

/** The line of a change of the bar's shape, kept with what it was said of. */
export interface SwitchNote {
  line: string;
  bar: BarShape;
  thickness: number;
}

/** Whether the line still holds: the bar is of that shape and thickness, and as wide as it is thick, as the change left it. */
export const noteStands = (note: SwitchNote, project: Project): boolean =>
  note.bar === (project.base.bar === "round" ? "round" : "rectangular") &&
  note.thickness === project.base.thickness &&
  !!project.design &&
  Math.abs(project.design.height * project.design.scale - note.thickness) <= 0.001;

/**
 * The quiet line by the Bar switch for a change of the bar's shape: the width the bar has now, where the change to round took another
 * (a round bar is as wide as it is thick), and on the way back, where it stays at that. Null where nothing is to be said.
 */
export function barSwitchNote(before: Project, shape: BarShape): string | null {
  const design = before.design;
  if (!design || before.base.held !== "axis" || (before.base.bar === "round") === (shape === "round")) return null;
  const thickness = before.base.thickness;
  if (shape === "rectangular") return `Width is ${fmt(thickness)} mm, the round bar's diameter.`;
  const width = design.height * design.scale;
  return Math.abs(width - thickness) <= 0.001 ? null : `Width ${fmt(width)} mm is now ${fmt(thickness)} mm: a round bar's diameter is its thickness.`;
}
