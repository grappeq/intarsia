// "Fit stock to shapes" and what the stock's settings say of a change of the bar, for material on the 4th axis. Free of the window.

import type { BarShape, Design, Project } from "../core/types";
import { trimBoard } from "./arrange";
import { axisKept, barLength, SAME } from "./axis";
import { COLLET_DEFAULT } from "./axisScreen";
import { heldBy, inTwoChucks, lengthName } from "./barWords";
import { AXIS_DEFAULTS } from "./machineAxis";
import { fmt } from "./model";

/**
 * How near a jaw or a tailstock a part's end can be for the project's widest bit to cut round it, mm: the tool's middle stays half the
 * wider of the collet and the bit, and what is kept off, from there, and the bit reaches half itself further. The first passes of a
 * contour stay off the part by the finishing allowance besides. With no bit, what every bit needs.
 */
export function endRoom(project: Project): number {
  const collet = project.machine.holderDiameter ?? COLLET_DEFAULT.holderDiameter;
  const clearance = project.machine.axis?.clearance ?? AXIS_DEFAULTS.clearance;
  const cut = (bit: number) => Math.max(collet, bit) / 2 + clearance + bit / 2 + project.setup.finishAllowance;
  return Math.max(collet / 2 + clearance, ...project.tools.map((tool) => cut(tool.diameter)));
}

/**
 * `design` of `project` trimmed to `margin` mm round what is on it. On a bar, at a jaw or a tailstock it leaves `margin` or what the
 * widest bit needs there, whichever is more, and the margin alone at a free end; a round bar is fitted along its length only.
 */
export function fitDesign(project: Project, design: Design, margin: number): Design {
  const units = margin / design.scale;
  if (project.base.held !== "axis") return trimBoard(design, units);
  const held = Math.max(margin, endRoom(project)) / design.scale;
  const near = held;
  const far = inTwoChucks(project) || heldBy(project) !== "none" ? held : units;
  // A mirrored drawing's shapes count from the far end; its parts do not, and then both ends get the wider.
  const [left, right] = !design.mirror ? [near, far] : design.models?.length ? [Math.max(near, far), Math.max(near, far)] : [far, near];
  return trimBoard(design, units, { left, right, keepY: project.base.bar === "round" });
}

/**
 * The project with its stock fitted (`fitDesign`), or why it is not. `said` is what the fit changed of a bar on the axis, in one
 * line. Null on the bed, and where there is nothing to say.
 *
 * A fit measures nothing: the jaws are where they were. So a bar whose length it makes longer than was said is to have it typed, and
 * one not said stays so; the line then gives what the shapes need. A shorter one stays said where something holds the far end, whose
 * limit then only comes nearer. At a free end it is to be typed too: a facing comes in from past the bar's end, and a bar that is
 * really longer still has material there.
 */
export function fitStock(project: Project, margin: number): { project: Project; said: string | null } | { refused: string } {
  const design = project.design;
  if (!design) return { project, said: null };
  const made = axisKept(project, { ...project, design: fitDesign(project, design, margin) });
  if ("refused" in made || project.base.held !== "axis") return "refused" in made ? made : { project: made.project, said: null };
  const longer = barLength(made.project)! - barLength(project)!;
  const unsaid = project.base.lengthNotSaid || longer > SAME || (longer < -SAME && project.base.farEnd === undefined);
  const fitted = unsaid ? { ...made.project, base: { ...made.project.base, lengthNotSaid: true as const } } : made.project;
  const size = (p: Project) => [p.design!.width * p.design!.scale, p.design!.height * p.design!.scale].map((v) => fmt(v));
  const [long, wide] = size(fitted);
  const [wasLong, wasWide] = size(project);
  const length = unsaid ? `The shapes need ${long} mm ${lengthName(project).toLowerCase()}: type the length` : long === wasLong ? null : `${lengthName(project)} is now ${long} mm`;
  const width = wide === wasWide ? null : `${!length || unsaid ? "The" : "the"} width is now ${wide} mm`;
  const facts = [length, width].filter(Boolean);
  return { project: fitted, said: facts.length ? `${facts.join(unsaid ? ". " : ", ")}.` : null };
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
