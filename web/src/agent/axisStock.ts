// stock_set for a bar on the 4th axis: the change is put together first, by the functions the page's own controls use, and then made
// at once, so that a refusal leaves the project as it was. Free of the window.

import type { Project, ToolLists } from "../core/types";
import { trimBoard } from "../state/arrange";
import { axisKept, holdOn, setBarDiameter, setBarLength, setBarShape, setFace, setFarEnd, sized, type AxisResult } from "../state/axis";
import { farEndOf } from "../state/axisFarEnd";
import { fitStock } from "../state/axisFit";
import { HELD_ON } from "../state/axisJaws";
import { emptyDesign, pickedStockColor } from "../state/model";
import { originOf, originToKeep } from "../state/origin";
import type { Schema } from "./schema";

/** What was given before a bar had one length, and is answered with what to give. */
const GONE = ["sticksOut", "inFarChuck"];

/** The fields stock_set takes for the axis. */
export const AXIS_STOCK_FIELDS: Record<string, Schema> = {
  held: { type: "string", enum: ["bed", "axis"], description: "How the material is held: on the bed, or as a bar on the 4th axis." },
  bar: { type: "string", enum: ["rectangular", "round"], description: "On the axis: the bar's shape." },
  diameter: { type: "number", exclusiveMinimum: 0, description: "A round bar's diameter, mm." },
  tailstock: { type: "boolean", description: "The bar's far end held by what the machine has there, its tailstock or a second chuck (true), or free (false)." },
  sticksOut: { deprecated: true, description: "Not taken any more: a call that gives it is refused. Give width." },
  inFarChuck: { deprecated: true, description: "Not taken any more: a call that gives it is refused. Give width." },
  heldOn: {
    type: "string",
    enum: [...HELD_ON],
    description: "Which face of the chucks' stepped jaws holds the bar: tip (the long end, the usual way in), or with the jaws reversed inner (the riser nearest the jaw's short end), outer (the next one out) or outermost (of a jaw with four steps). Another face keeps the length, which the person is then to measure again.",
  },
};

/** Whether stock_set's input is for the path that keeps the axis: the project is on it, or the input names something of it. */
export const touchesAxis = (project: Project, input: Record<string, unknown>): boolean =>
  project.base.held === "axis" || input.width === null || Object.keys(AXIS_STOCK_FIELDS).some((key) => input[key] !== undefined);

const goneLine = (given: string[]): string =>
  `${given.join(" and ")} ${given.length > 1 ? "are" : "is"} not taken any more: give width, the bar's one length in mm (between the jaws with a second chuck, from the jaws' tips to the tailstock, or out of the jaws to the bar's end), or null for not said.`;

export type AxisStock = { project: Project; fit?: string } | { refused: string };

/**
 * The project stock_set's input makes of `before`, or why it is not made, in one line. `before` may have no drawing. `fit` is what
 * fitting the stock changed of a bar, in one line.
 */
export function axisStock(before: Project, input: Record<string, any>, lists: ToolLists): AxisStock {
  const gone = GONE.filter((key) => input[key] !== undefined);
  if (gone.length > 0) return { refused: goneLine(gone) };
  const held = input.held ?? (before.base.held === "axis" ? "axis" : "bed");
  const onBed = held !== "axis";
  const round = !onBed && (input.bar ?? before.base.bar) === "round";
  const long: number | undefined = typeof input.width === "number" ? input.width : undefined;
  const named = ["bar", "diameter", "tailstock", "heldOn"].filter((key) => input[key] !== undefined);
  if (onBed && (named.length > 0 || input.width === null)) return { refused: "The stock is held on the bed." };
  if (input.diameter !== undefined && !round) return { refused: "Only a round bar has a diameter." };
  if (round && input.height !== undefined) return { refused: "A round bar's page is as deep as its diameter: give diameter, and leave height out." };
  if (round && input.diameter !== undefined && input.thickness !== undefined && input.diameter !== input.thickness) return { refused: "A round bar's thickness is its diameter: give one of them." };
  if (!onBed && input.origin !== undefined) return { refused: "On the 4th axis X0 is by the headstock and Y0 and Z0 are on the axis: the stock has no work origin to set." };
  if (!onBed && input.width !== undefined && input.fitToShapes !== undefined) return { refused: "fitToShapes fits the bar's length: give width or fitToShapes, not both." };

  let project: Project = { ...before, design: before.design ?? emptyDesign() };
  const scale = project.design!.scale;
  let fit: string | undefined;
  const step = (made: AxisResult): string | null => {
    if ("refused" in made) return made.refused;
    project = made.project;
    return null;
  };
  // A bar newly on the axis has the length given as its page's width first, so that a wider board does not refuse it.
  if (!onBed && long !== undefined && before.base.held !== "axis") project = { ...project, design: { ...project.design!, width: long / scale } };
  const refused = step(holdOn(project, held));
  if (refused) return { refused };

  if (input.material !== undefined || input.color !== undefined) {
    const base: Project["base"] = { ...project.base, ...(input.material !== undefined ? { material: input.material } : {}) };
    if (input.color !== undefined) {
      const picked = pickedStockColor(base.material, lists, input.color);
      if (picked) base.color = picked;
      else delete base.color;
    }
    project = { ...project, base };
  }

  if (onBed) {
    let design = project.design!;
    design = { ...design, ...(long !== undefined ? { width: long } : {}), ...(input.height !== undefined ? { height: input.height } : {}) };
    if (input.fitToShapes !== undefined) {
      if (design.regions.length === 0) return { refused: "There are no shapes to fit the stock to." };
      design = trimBoard(design, input.fitToShapes);
    }
    const base = { ...project.base, ...(input.thickness !== undefined ? { thickness: input.thickness } : {}) };
    if (input.origin !== undefined) {
      const kept = originToKeep({ ...originOf(before.base.origin), ...input.origin });
      if (kept) base.origin = kept;
      else delete base.origin;
    }
    project = { ...project, design, base };
  } else {
    const diameter: number | undefined = round ? (input.diameter ?? input.thickness) : undefined;
    const size = { ...(!round && input.thickness !== undefined ? { thickness: input.thickness } : {}), ...(input.height !== undefined ? { height: input.height / scale } : {}) };
    // In this order, each as the panel makes it: the length last, so that the length given stands. A face given with a length is
    // put on with none said: the old length with what the new face takes in may be more than the axis takes, and is not what is asked for.
    // With a fit and no length, a face the old length refuses is put on after the fit, which may make the bar shorter.
    let faceAfterFit = false;
    const face = (p: Project): AxisResult => {
      const made = setFace(p, input.heldOn);
      faceAfterFit = "refused" in made && input.fitToShapes !== undefined && input.width === undefined;
      return faceAfterFit ? { project: p } : made;
    };
    const changes: ((p: Project) => AxisResult)[] = [
      ...(input.bar !== undefined ? [(p: Project) => setBarShape(p, input.bar)] : []),
      ...(diameter !== undefined ? [(p: Project) => setBarDiameter(p, diameter)] : []),
      ...(Object.keys(size).length > 0 ? [(p: Project) => sized(p, size)] : []),
      ...(input.tailstock !== undefined ? [(p: Project) => setFarEnd(p, input.tailstock)] : []),
      ...(input.heldOn !== undefined && input.width !== undefined ? [(p: Project) => setBarLength(p, undefined)] : []),
      ...(input.heldOn !== undefined ? [face] : []),
      ...(input.width !== undefined ? [(p: Project) => setBarLength(p, long)] : []),
    ];
    for (const change of changes) {
      const why = step(change(project));
      if (why) return { refused: why };
    }
    // A length typed puts the far end on what the machine has there, whatever was said of it: that is not done silently.
    if (long !== undefined && input.tailstock !== undefined && (project.base.farEnd !== undefined) !== input.tailstock) {
      return {
        refused:
          farEndOf(project.machine.axis) === "chuck"
            ? "The machine has a second chuck, and a bar whose length is said is held in it: give width without tailstock false."
            : "The machine has nothing at the bar's far end to hold it: give width without tailstock true.",
      };
    }
    if (input.fitToShapes !== undefined) {
      const { regions, models } = project.design!;
      if (regions.length === 0 && !models?.length) return { refused: "There are no shapes to fit the stock to." };
      const made = fitStock(project, input.fitToShapes);
      if ("refused" in made) return made;
      project = made.project;
      fit = made.said ?? undefined;
      const why = faceAfterFit ? step(setFace(project, input.heldOn)) : null;
      if (why) return { refused: why };
    }
  }
  // What is set to what it already is leaves the drawing as it was, and nothing of it to undo.
  if (before.design && JSON.stringify(project.design) === JSON.stringify(before.design)) project = { ...project, design: before.design };
  const kept = axisKept(before, project);
  return "refused" in kept || fit === undefined ? kept : { ...kept, fit };
}
