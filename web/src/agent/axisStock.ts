// stock_set for a bar on the 4th axis: the whole change is put together first and checked, then made at once, so that a refusal
// leaves the project as it was. Free of the window.

import type { JawsTickedFor, Project, ToolLists } from "../core/types";
import { trimBoard } from "../state/arrange";
import { axisKept, setSticksOut } from "../state/axis";
import { HELD_ON, MOST_STEPS } from "../state/axisJaws";
import { ROUND_NOT_FITTED } from "../state/axisFit";
import { emptyDesign, pickedStockColor } from "../state/model";
import { originOf, originToKeep } from "../state/origin";
import type { Schema } from "./schema";

/** The fields stock_set takes for the axis. */
export const AXIS_STOCK_FIELDS: Record<string, Schema> = {
  held: { type: "string", enum: ["bed", "axis"], description: "How the material is held: on the bed, or as a bar on the 4th axis." },
  bar: { type: "string", enum: ["rectangular", "round"], description: "On the axis: the bar's shape." },
  diameter: { type: "number", exclusiveMinimum: 0, description: "A round bar's diameter, mm." },
  sticksOut: { type: "number", nullable: true, exclusiveMinimum: 0, description: "How far the bar sticks out of the chuck's jaws, mm; null for not said." },
  tailstock: { type: "boolean", description: "The bar's far end held by what the machine has there, its tailstock or a second chuck (true), or free (false)." },
  inFarChuck: { type: "number", nullable: true, minimum: 0, description: "How much of the bar is in the second chuck's jaws, mm from its far end; null for not said." },
  heldOn: {
    type: "string",
    enum: [...HELD_ON],
    description: "Which face of the chucks' stepped jaws holds the bar: tip (the long end, the usual way in), or with the jaws reversed inner (the riser nearest the jaw's short end), outer (the next one out) or outermost (of a jaw with four steps).",
  },
  jawsChecked: {
    type: "array",
    items: { type: "number", exclusiveMinimum: 0 },
    minItems: 1,
    maxItems: MOST_STEPS,
    nullable: true,
    description: "What the user read with a caliper across the jaws, mm, from their tips back: only numbers the user gave as read there, never the ones worked out in holding.jaws.readings. They are ticked for the jaw there now, typed or by default, the face and the bar, and any change of those takes them back. null takes them back.",
  },
};

/** Whether stock_set's input is for the path that keeps the axis: the project is on it, or the input names something of it. */
export const touchesAxis = (project: Project, input: Record<string, unknown>): boolean => project.base.held === "axis" || Object.keys(AXIS_STOCK_FIELDS).some((key) => input[key] !== undefined);

/**
 * The project stock_set's input makes of `before`, or why it is not made, in one line. `before` may have no drawing. Readings of the
 * jaws are ticked for `tickedFor`, which is the core's to say of the project so made; without it the bar is left with none ticked.
 */
export function axisStock(before: Project, input: Record<string, any>, lists: ToolLists, tickedFor?: JawsTickedFor): { project: Project } | { refused: string } {
  const held = input.held ?? (before.base.held === "axis" ? "axis" : "bed");
  const onBed = held !== "axis";
  const round = !onBed && (input.bar ?? before.base.bar) === "round";
  const named = ["bar", "diameter", "sticksOut", "tailstock", "inFarChuck", "heldOn", "jawsChecked"].filter((key) => input[key] !== undefined);
  if (onBed && named.length > 0) return { refused: "The stock is held on the bed." };
  if (input.diameter !== undefined && !round) return { refused: "Only a round bar has a diameter." };
  if (round && input.height !== undefined) return { refused: "A round bar's page is as deep as its diameter: give diameter, and leave height out." };
  if (round && input.fitToShapes !== undefined) return { refused: ROUND_NOT_FITTED };
  if (round && input.diameter !== undefined && input.thickness !== undefined && input.diameter !== input.thickness) return { refused: "A round bar's thickness is its diameter: give one of them." };
  if (!onBed && input.origin !== undefined) return { refused: "On the 4th axis X0 is by the headstock and Y0 and Z0 are on the axis: the stock has no work origin to set." };

  let design = before.design ?? emptyDesign();
  design = { ...design, ...(input.width !== undefined ? { width: input.width } : {}), ...(input.height !== undefined ? { height: input.height } : {}) };
  if (input.fitToShapes !== undefined) {
    if (design.regions.length === 0) return { refused: "There are no shapes to fit the stock to." };
    design = trimBoard(design, input.fitToShapes);
  }
  // What is set to what it already is leaves the drawing as it was, and nothing of it to undo.
  if (before.design && JSON.stringify(design) === JSON.stringify(before.design)) design = before.design;
  const thickness = (round ? (input.diameter ?? input.thickness) : input.thickness) ?? before.base.thickness;
  if (round && design.height !== thickness / design.scale) design = { ...design, height: thickness / design.scale };

  const base: Project["base"] = { ...before.base, thickness, ...(input.material !== undefined ? { material: input.material } : {}) };
  if (input.color !== undefined) {
    const picked = pickedStockColor(base.material, lists, input.color);
    if (picked) base.color = picked;
    else delete base.color;
  }
  if (onBed) {
    delete base.held;
    delete base.bar;
    delete base.inChuck;
    delete base.tailstock;
    delete base.inFarChuck;
    delete base.heldOn;
    delete base.jawsChecked;
    if (input.origin !== undefined) {
      const kept = originToKeep({ ...originOf(before.base.origin), ...input.origin });
      if (kept) base.origin = kept;
      else delete base.origin;
    }
  } else {
    base.held = "axis";
    if (round) base.bar = "round";
    else delete base.bar;
    if (input.tailstock === true) base.tailstock = true;
    else if (input.tailstock === false) delete base.tailstock;
    if (input.sticksOut === null) delete base.inChuck;
    if (input.inFarChuck === null) delete base.inFarChuck;
    else if (input.inFarChuck !== undefined) base.inFarChuck = input.inFarChuck;
    if (input.heldOn === "tip") delete base.heldOn;
    else if (input.heldOn !== undefined) base.heldOn = input.heldOn;
    if (input.jawsChecked && tickedFor) base.jawsChecked = { readings: input.jawsChecked, of: tickedFor };
    else if (input.jawsChecked !== undefined) delete base.jawsChecked;
  }
  let project: Project = { ...before, design: before.design || design.width ? design : before.design, base };
  if (typeof input.sticksOut === "number") {
    const said = setSticksOut(project, input.sticksOut);
    if ("refused" in said) return said;
    project = said.project;
  }
  return axisKept(before, project);
}
